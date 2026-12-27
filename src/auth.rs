//! Bungie sign-in. The browser returns to a short-lived page on this PC; tokens are stored encrypted.
use crate::http::{ApiErr, Http};
use crate::util::{file_lock, now, random_hex, write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u16 = 48127;
pub const NOT_SIGNED_IN: &str = "You're not signed in to Bungie yet. Use the sign_in command first.";
const WINDOW: Duration = Duration::from_secs(600);

#[derive(Clone, Default)]
pub struct Creds {
    pub client_id: String,
    pub client_secret: String,
    /// The invite website that holds the secret instead, and the code for it.
    pub invite: Option<(String, String)>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Tokens {
    access: String,
    refresh: String,
    access_until: i64,
    refresh_until: i64,
}

#[derive(Default)]
struct Pending {
    url: String,
    until: Option<Instant>,
    outcome: String,
    state: String,
    done: Arc<Mutex<Option<String>>>,
}

#[derive(Clone)]
pub struct Auth {
    dir: PathBuf,
    http: Http,
    creds: Creds,
    port: u16,
    pending: Arc<Mutex<Pending>>,
}

impl Auth {
    pub fn new(dir: &Path, http: Http, creds: Creds) -> Self {
        Auth { dir: dir.into(), http, creds, port: PORT, pending: Default::default() }
    }
    fn path(&self) -> PathBuf {
        self.dir.join("session.bin")
    }
    fn read(&self) -> Option<Tokens> {
        serde_json::from_slice(&seal::open(&std::fs::read(self.path()).ok()?).ok()?).ok()
    }
    fn save(&self, v: &serde_json::Value) -> Res<Tokens> {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let t = Tokens {
            access: s("access_token"),
            refresh: s("refresh_token"),
            access_until: now() + v["expires_in"].as_i64().unwrap_or(0),
            refresh_until: now() + v["refresh_expires_in"].as_i64().unwrap_or(0),
        };
        write_atomic(&self.path(), &seal::close(&serde_json::to_vec(&t).map_err(|e| e.to_string())?)?)?;
        Ok(t)
    }
    pub fn invited(&self) -> bool {
        self.creds.invite.is_some()
    }
    pub fn signed_in(&self) -> bool {
        self.read().is_some_and(|t| t.access_until > now() || (!t.refresh.is_empty() && t.refresh_until > now()))
    }
    /// The last sign-in attempt, in words, if there was one in this session.
    pub fn outcome(&self) -> String {
        self.pending.lock().unwrap().outcome.clone()
    }

    /// A working access token. Pass the token Bungie just refused to force a new one.
    pub fn token(&self, refused: Option<&str>) -> Res<String> {
        let good = |t: &Tokens| t.access_until > now() + 60 && refused != Some(t.access.as_str());
        match self.read() {
            Some(t) if good(&t) => return Ok(t.access),
            None => return Err(NOT_SIGNED_IN.into()),
            _ => {}
        }
        // Another chat may be renewing right now; after the lock, look again before asking Bungie.
        let _l = file_lock(&self.dir, "session.lock")?;
        let t = self.read().ok_or(NOT_SIGNED_IN)?;
        if good(&t) {
            return Ok(t.access);
        }
        if t.refresh.is_empty() || t.refresh_until <= now() {
            return Err("Your Bungie sign-in has expired. Use sign_in again.".into());
        }
        let r = self.exchange("refresh_token", "refresh_token", &t.refresh);
        match r {
            Ok(v) => Ok(self.save(&v)?.access),
            Err(ApiErr::Refused(-401, m, _)) if self.creds.invite.is_some() => Err(format!("Your sign-in couldn't be renewed: {m}. Use sign_in again.")),
            Err(ApiErr::Refused(_, m, _)) => Err(format!("Bungie wouldn't renew the sign-in ({m}). Use sign_in again.")),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Trades a code or an old token for new tokens, through the invite website if there is one.
    fn exchange(&self, grant: &str, name: &str, value: &str) -> Result<serde_json::Value, ApiErr> {
        let Some((site, code)) = &self.creds.invite else {
            return self.http.token(&[("grant_type", grant), (name, value), ("client_id", &self.creds.client_id), ("client_secret", &self.creds.client_secret)]);
        };
        let v = self.http.site(site, "/api/token", code, Some(&serde_json::json!({"grant_type": grant, name: value})))?;
        if v["access_token"].is_string() { Ok(v) } else { Err(ApiErr::Site("the invite website sent no sign-in".into())) }
    }

    /// Starts listening and returns the address to open. A second call reuses a sign-in already waiting.
    pub fn begin(&self) -> Res<String> {
        let mut p = self.pending.lock().unwrap();
        if p.until.is_some_and(|u| u > Instant::now()) {
            return Ok(p.url.clone());
        }
        let l = TcpListener::bind(("127.0.0.1", self.port))
            .map_err(|e| format!("Couldn't open the sign-in page on this PC (port {}): {e}. Another chat may have a sign-in open.", self.port))?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let state = random_hex(24)?;
        // Bungie only returns to https pages. The invite website is one and passes the answer on, so no certificate is needed here.
        let tls = if self.creds.invite.is_some() { None } else { Some(tls_config()?) };
        let done = Arc::new(Mutex::new(None::<String>));
        let url = format!("{}/en/OAuth/Authorize?client_id={}&response_type=code&state={state}", self.http.bungie, self.creds.client_id);
        *p = Pending { url: url.clone(), until: Some(Instant::now() + WINDOW), outcome: "Waiting for you to approve in the browser.".into(), state: state.clone(), done: done.clone() };
        drop(p);
        let me = self.clone();
        std::thread::spawn(move || me.listen(l, tls, state, done));
        Ok(url)
    }

    fn listen(&self, l: TcpListener, tls: Option<Arc<rustls::ServerConfig>>, state: String, done: Arc<Mutex<Option<String>>>) {
        let end = Instant::now() + WINDOW;
        while Instant::now() < end {
            if done.lock().unwrap().is_some() {
                break;
            }
            match l.accept() {
                Ok((s, _)) => {
                    let (me, tls, state, done) = (self.clone(), tls.clone(), state.clone(), done.clone());
                    std::thread::spawn(move || me.visit(s, tls, &state, &done));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(60)),
            }
        }
        let mut p = self.pending.lock().unwrap();
        p.until = None;
        p.outcome = done.lock().unwrap().take().unwrap_or("The sign-in page timed out. Use sign_in to try again.".into());
        drop(p);
        if crate::phone::on() {
            crate::phone::tell("SIGNIN done");
        }
    }

    /// One visit finishes the sign-in, even if the browser loads the page twice.
    fn approve(&self, query: &str, done: &Mutex<Option<String>>) -> String {
        let code = field(query, "code");
        let mut d = done.lock().unwrap();
        d.get_or_insert_with(|| {
            let r = if code.is_empty() { Err("Bungie sent no approval. You may have pressed Cancel.".into()) } else { self.finish(&code) };
            r.map_or_else(|e| format!("Sign-in failed: {e}"), |()| "Signed in.".into())
        })
        .clone()
    }

    /// Finishes a sign-in from the address the browser ended up on, for a browser that won't open a page on this phone.
    pub fn paste(&self, address: &str) -> Res<()> {
        let (state, done) = {
            let p = self.pending.lock().unwrap();
            if p.until.is_none_or(|u| u <= Instant::now()) {
                return Err("That sign-in has timed out. Press Sign in to Bungie again.".into());
            }
            (p.state.clone(), p.done.clone())
        };
        let a = address.trim();
        let q = a.split_once("/callback?").map(|x| x.1).ok_or("That's not the right address. It has 127.0.0.1:48127/callback in it.")?;
        let q = q.split(['#', ' ', '\n']).next().unwrap_or("");
        if !same(&field(q, "state"), &state) {
            return Err("That address is from an older sign-in. Press Sign in to Bungie again.".into());
        }
        match self.approve(q, &done).as_str() {
            "Signed in." => Ok(()),
            m => Err(m.into()),
        }
    }

    fn visit(&self, mut s: TcpStream, tls: Option<Arc<rustls::ServerConfig>>, state: &str, done: &Mutex<Option<String>>) {
        let t = Some(Duration::from_secs(20));
        let _ = (s.set_nonblocking(false), s.set_read_timeout(t), s.set_write_timeout(t));
        let Some(tls) = tls else { return self.answer(&mut s, state, done) };
        let Ok(c) = rustls::ServerConnection::new(tls) else { return };
        let mut st = rustls::StreamOwned::new(c, s);
        self.answer(&mut st, state, done);
        st.conn.send_close_notify();
        let _ = st.flush();
    }

    fn answer(&self, st: &mut (impl Read + Write), state: &str, done: &Mutex<Option<String>>) {
        let mut b = Vec::new();
        let mut buf = [0u8; 2048];
        while !b.windows(4).any(|w| w == b"\r\n\r\n") && b.len() < 16384 {
            match st.read(&mut buf) {
                Ok(n) if n > 0 => b.extend_from_slice(&buf[..n]),
                _ => return,
            }
        }
        let head = String::from_utf8_lossy(&b);
        let target = head.split_whitespace().nth(1).unwrap_or("");
        let (code, title, text) = match target.strip_prefix("/callback?") {
            None => (404, "Nothing here", "This page only finishes a Bungie sign-in.".to_string()),
            Some(q) => {
                if !same(&field(q, "state"), state) {
                    (400, "That link is out of date", "Start the sign-in again from Vaultline.".to_string())
                } else {
                    match self.approve(q, done).as_str() {
                        "Signed in." => (200, "You're signed in", if crate::phone::on() { "Go back to Vaultline." } else { "Close this tab and go back to Vaultline." }.to_string()),
                        m => (400, "That didn't work", m.to_string()),
                    }
                }
            }
        };
        let back = if crate::phone::on() { "<p><a href='vaultline://back'>Go back to Vaultline</a></p>" } else { "" };
        let page = format!("<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>Vaultline</title><style>body{{font:18px/1.5 system-ui;background:#11151b;color:#e8ecf1;display:grid;place-content:center;height:90vh;text-align:center}}h1{{font-size:28px;margin:0}}a{{color:#fff;display:inline-block;padding:14px 22px;border:1px solid #fff;text-decoration:none}}</style><h1>{title}</h1><p>{}</p>{back}", esc(&text));
        let _ = write!(st, "HTTP/1.1 {code} X\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}", page.len());
        let _ = st.flush();
    }

    #[cfg(test)]
    pub fn plant(&self) {
        let v = serde_json::json!({"access_token":"T1","expires_in":999999,"refresh_token":"R","refresh_expires_in":999999});
        self.save(&v).unwrap();
    }

    fn finish(&self, code: &str) -> Res<()> {
        if !code.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%".contains(&b)) {
            return Err("the approval code looked wrong".into());
        }
        let v = self.exchange("authorization_code", "code", code).map_err(|e| e.to_string())?;
        let _l = file_lock(&self.dir, "session.lock")?;
        self.save(&v).map(|_| ())
    }
}

/// One value from an address, as it was written.
fn field(q: &str, k: &str) -> String {
    q.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").to_string()
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (p, q)| x | (p ^ q)) == 0
}

// This certificate only serves the player's own browser on this PC, so post-quantum key exchange adds nothing.
#[allow(deprecated)]
fn tls_config() -> Res<Arc<rustls::ServerConfig>> {
    let e = |e: &dyn std::fmt::Display| format!("Couldn't prepare the secure sign-in page: {e}");
    let c = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into(), "localhost".into()]).map_err(|x| e(&x))?;
    let key = rustls::pki_types::PrivateKeyDer::try_from(c.key_pair.serialize_der()).map_err(|x| e(&x))?;
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|x| e(&x))?
        .with_no_client_auth()
        .with_single_cert(vec![c.cert.der().clone()], key)
        .map_err(|x| e(&x))?;
    Ok(Arc::new(cfg))
}

#[cfg(windows)]
pub(crate) mod seal {
    //! Windows DPAPI: only this Windows user on this PC can read the file.
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    fn run(b: &[u8], lock: bool) -> Result<Vec<u8>, String> {
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let (n, f) = (std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN);
        // SAFETY: `i` points at `b`, which outlives the call; `o` is allocated by Windows, copied, then freed once.
        unsafe {
            let ok = if lock {
                CryptProtectData(&i, n, std::ptr::null(), std::ptr::null(), std::ptr::null(), f, &mut o)
            } else {
                CryptUnprotectData(&i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), f, &mut o)
            };
            if ok == 0 || o.pbData.is_null() {
                return Err(format!("Windows couldn't protect the sign-in: {}", std::io::Error::last_os_error()));
            }
            let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
            LocalFree(o.pbData as _);
            Ok(v)
        }
    }
    pub fn close(b: &[u8]) -> Result<Vec<u8>, String> {
        run(b, true)
    }
    pub fn open(b: &[u8]) -> Result<Vec<u8>, String> {
        run(b, false)
    }
}
#[cfg(not(windows))]
pub(crate) mod seal {
    use crate::phone;
    pub fn close(b: &[u8]) -> Result<Vec<u8>, String> {
        phone::key().map_or_else(|| Ok(b.to_vec()), |k| phone::seal::close(k, b))
    }
    pub fn open(b: &[u8]) -> Result<Vec<u8>, String> {
        phone::key().map_or_else(|| Ok(b.to_vec()), |k| phone::seal::open(k, b))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A tiny Bungie stand-in: answers each request with `f(method+path, body)`.
    pub fn server(f: impl Fn(&str, &str) -> (u16, String) + Send + Sync + 'static) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let f = Arc::new(f);
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, f) = (s.unwrap(), f.clone());
                std::thread::spawn(move || {
                    let mut b = Vec::new();
                    let mut buf = [0u8; 4096];
                    loop {
                        let n = s.read(&mut buf).unwrap_or(0);
                        b.extend_from_slice(&buf[..n]);
                        let t = String::from_utf8_lossy(&b).to_string();
                        if let Some((h, body)) = t.split_once("\r\n\r\n") {
                            let want = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|v| v.parse::<usize>().ok())).unwrap_or(0);
                            if body.len() >= want {
                                let line: Vec<&str> = h.split(' ').take(2).collect();
                                let (c, r) = f(&line.join(" "), body);
                                // A picture isn't text: one char is one byte.
                                let r = if r.starts_with('\u{89}') { r.chars().map(|c| c as u8).collect() } else { r.into_bytes() };
                                let _ = write!(s, "HTTP/1.1 {c} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", r.len());
                                let _ = s.write_all(&r);
                                return;
                            }
                        }
                        if n == 0 {
                            return;
                        }
                    }
                });
            }
        });
        url
    }

    fn auth(base: String, name: &str, port: u16) -> Auth {
        let dir = std::env::temp_dir().join(format!("vl-auth-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut http = Http::new("k".into());
        http.bungie = base;
        let mut a = Auth::new(&dir, http, Creds { client_id: "7".into(), client_secret: "s3cret".into(), invite: None });
        a.port = port;
        a
    }
    fn browse(url: &str) -> (u16, String) {
        let a: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
            .build()
            .into();
        let mut r = a.get(url).call().unwrap();
        (r.status().as_u16(), r.body_mut().read_to_string().unwrap())
    }

    #[test]
    fn full_sign_in_then_renewal() {
        let seen = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        let base = server(move |_, b| {
            s2.lock().unwrap().push(b.to_string());
            let n = s2.lock().unwrap().len();
            (200, format!(r#"{{"access_token":"A{n}","expires_in":3600,"refresh_token":"R{n}","refresh_expires_in":7776000}}"#))
        });
        let a = auth(base, "full", 48231);
        assert_eq!(a.token(None).unwrap_err(), NOT_SIGNED_IN);
        let url = a.begin().unwrap();
        assert_eq!(a.begin().unwrap(), url, "a second click reuses the same sign-in");
        let state = url.split("state=").nth(1).unwrap();
        assert_eq!(browse("https://127.0.0.1:48231/favicon.ico").0, 404);
        assert_eq!(browse("https://127.0.0.1:48231/callback?code=abc&state=wrong").0, 400);
        assert!(!a.signed_in());
        let (c, page) = browse(&format!("https://127.0.0.1:48231/callback?code=abc&state={state}"));
        assert_eq!(c, 200, "{page}");
        assert_eq!(a.token(None).unwrap(), "A1");
        assert_eq!(a.token(Some("A1")).unwrap(), "A2", "a refused token is replaced");
        let s = seen.lock().unwrap();
        assert!(s[0].contains("grant_type=authorization_code") && s[0].contains("code=abc"));
        assert!(s[1].contains("refresh_token=R1"));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(a.outcome(), "Signed in.");
    }
    #[test]
    fn a_pasted_address_finishes_the_sign_in() {
        let a = auth(server(|_, _| (200, r#"{"access_token":"P1","expires_in":3600,"refresh_token":"R","refresh_expires_in":7776000}"#.into())), "paste", 48234);
        assert!(a.paste("https://127.0.0.1:48127/callback?code=abc&state=x").unwrap_err().contains("timed out"), "nothing is waiting");
        let url = a.begin().unwrap();
        let state = url.split("state=").nth(1).unwrap().to_string();
        assert!(a.paste("https://www.bungie.net/").unwrap_err().contains("right address"));
        assert!(a.paste("https://127.0.0.1:48127/callback?code=abc&state=wrong").unwrap_err().contains("older"));
        a.paste(&format!(" https://127.0.0.1:48127/callback?code=abc&state={state}#x\n")).unwrap();
        assert_eq!(a.token(None).unwrap(), "P1");
        // The page in the browser agrees, and doesn't use the code twice.
        a.paste(&format!("https://127.0.0.1:48127/callback?code=other&state={state}")).ok();
        assert_eq!(a.token(None).unwrap(), "P1");
    }
    #[test]
    fn an_invited_player_signs_in_through_the_website() {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let site = server(move |r, b| {
            log.lock().unwrap().push(format!("{r} {b}"));
            let n = log.lock().unwrap().len();
            if n == 3 {
                return (401, r#"{"error":"this invite code doesn't work"}"#.into());
            }
            (200, format!(r#"{{"access_token":"S{n}","expires_in":3600,"refresh_token":"R{n}","refresh_expires_in":7776000}}"#))
        });
        let mut a = auth("http://127.0.0.1:9".into(), "invited", 48233);
        a.creds = Creds { client_id: "7".into(), client_secret: String::new(), invite: Some((site, "code-1234".into())) };
        let url = a.begin().unwrap();
        let state = url.split("state=").nth(1).unwrap();
        assert_eq!(browse("http://127.0.0.1:48233/callback?code=abc&state=wrong").0, 400);
        let (c, page) = browse(&format!("http://127.0.0.1:48233/callback?code=abc&state={state}"));
        assert!(c == 200 && page.contains("signed in"), "{page}");
        assert_eq!((a.token(None).unwrap(), a.token(Some("S1")).unwrap()), ("S1".to_string(), "S2".to_string()));
        let e = a.token(Some("S2")).unwrap_err();
        assert!(e.contains("invite code doesn't work") && e.contains("sign_in again"), "{e}");
        let s = seen.lock().unwrap();
        assert!(s[0].starts_with("POST /api/token ") && s[0].contains(r#""code": "abc""#) && s[1].contains(r#""refresh_token": "R1""#), "{s:?}");
        assert!(!s.iter().any(|x| x.contains("client")), "the website adds those");
    }
    #[test]
    fn dead_renewal_asks_for_sign_in_without_leaking() {
        let a = auth(server(|_, _| (400, r#"{"error":"invalid_grant","error_description":"expired"}"#.into())), "dead", 48232);
        std::fs::create_dir_all(&a.dir).unwrap();
        a.save(&serde_json::json!({"access_token":"OLD","expires_in":0,"refresh_token":"SECRETR","refresh_expires_in":99999})).unwrap();
        let e = a.token(None).unwrap_err();
        assert!(e.contains("sign_in again") && !e.contains("SECRETR") && !e.contains("s3cret"), "{e}");
    }
}
