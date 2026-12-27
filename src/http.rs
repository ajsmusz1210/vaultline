//! The only place that talks to the network.
use crate::util::Res;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

pub const BUNGIE: &str = "https://www.bungie.net";
pub const LIGHT: &str = "https://www.light.gg";
const GITHUB: &str = "https://raw.githubusercontent.com";

#[derive(Clone)]
pub struct Http {
    agent: ureq::Agent,
    pub bungie: String,
    pub github: String,
    pub light: String,
    pub api_key: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ApiErr {
    /// Bungie answered and said no. (code, message, seconds to wait)
    Refused(i64, String, u64),
    /// No usable answer. For a write, the outcome is unknown.
    NoAnswer(String),
    /// The invite website couldn't help.
    Site(String),
}

impl std::fmt::Display for ApiErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiErr::Refused(5, ..) => write!(f, "Bungie's servers are down for maintenance right now."),
            ApiErr::Refused(c, m, _) => write!(f, "Bungie said no: {m} (code {c})"),
            ApiErr::NoAnswer(m) => write!(f, "No answer from Bungie: {m}"),
            ApiErr::Site(m) => write!(f, "{m}."),
        }
    }
}

impl ApiErr {
    pub fn is_auth(&self) -> bool {
        matches!(self, ApiErr::Refused(99 | 2111 | 2115 | -401, ..))
    }
    pub fn is_throttle(&self) -> bool {
        matches!(self, ApiErr::Refused(31 | 35 | 36 | 37 | 51 | 54 | 55 | 56 | 57 | 1672, ..))
    }
}

/// Every copy keeps well inside Bungie's limits on its own, so a busy moment never gets the app or the player throttled.
/// Bungie allows about 25 calls a second per player and 2 gear or perk changes a second; this uses at most 10 and
/// fewer than 2. Shared by every thread in this copy.
pub mod pace {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    pub const CALL: Duration = Duration::from_millis(100);
    pub const CHANGE: Duration = Duration::from_millis(550);
    static LAST: Mutex<Option<(Instant, Option<Instant>)>> = Mutex::new(None);
    /// How long to wait before the next call, and books it.
    pub fn book(now: Instant, change: bool, last: &mut Option<(Instant, Option<Instant>)>) -> Duration {
        let (call, ch) = last.unwrap_or((now - CALL, None));
        let mut at = (call + CALL).max(now);
        if change {
            if let Some(c) = ch {
                at = at.max(c + CHANGE);
            }
        }
        *last = Some((at, if change { Some(at) } else { ch }));
        at - now
    }
    /// Waits for this call's turn. `change` is for anything that moves, equips or changes gear.
    pub fn wait(change: bool) {
        if cfg!(test) {
            return;
        }
        let d = book(Instant::now(), change, &mut LAST.lock().unwrap());
        if !d.is_zero() {
            std::thread::sleep(d);
        }
    }
}

pub struct Fetched {
    pub etag: String,
    pub reader: Box<dyn Read + Send>,
}

impl Http {
    pub fn new(api_key: String) -> Self {
        // A phone has no certificate store this program can read, so it brings its own list.
        let roots = if crate::phone::on() { ureq::tls::RootCerts::WebPki } else { ureq::tls::RootCerts::PlatformVerifier };
        let mut c = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent(concat!("Vaultline/", env!("CARGO_PKG_VERSION"), " (personal use)"))
            // Windows' own certificate store, so antivirus web filters don't break downloads.
            .tls_config(ureq::tls::TlsConfig::builder().root_certs(roots).build())
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(45)))
            .timeout_recv_body(Some(Duration::from_secs(600)));
        if let Some(p) = crate::phone::proxy().and_then(|p| ureq::Proxy::new(&p).ok()) {
            c = c.proxy(Some(p));
        }
        let agent = c.build().into();
        Http { agent, bungie: BUNGIE.into(), github: GITHUB.into(), light: LIGHT.into(), api_key }
    }

    /// Large download as a stream. `None` means "not changed since `etag`".
    pub fn download(&self, url: &str, etag: &str) -> Res<Option<Fetched>> {
        let mut rq = self.agent.get(url);
        if url.starts_with(&self.bungie) && !self.api_key.is_empty() {
            rq = rq.header("X-API-Key", &self.api_key);
            pace::wait(false);
        }
        if !etag.is_empty() {
            rq = rq.header("If-None-Match", etag);
        }
        let r = rq.call().map_err(|e| format!("Download failed: {e}"))?;
        match r.status().as_u16() {
            304 => return Ok(None),
            200 => {}
            s => return Err(format!("Download failed: the server answered {s}")),
        }
        let etag = r.headers().get("etag").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let reader = r.into_body().into_with_config().limit(2 << 30).reader();
        Ok(Some(Fetched { etag, reader: Box::new(std::io::BufReader::with_capacity(1 << 16, reader)) }))
    }

    /// A public web page as text, asked for under our own name.
    pub fn page(&self, url: &str) -> Res<String> {
        let mut r = self.agent.get(url).header("User-Agent", concat!("Vaultline/", env!("CARGO_PKG_VERSION"), " (Destiny 2 vault tool)")).header("Accept", "text/html").call().map_err(|_| "it couldn't be reached".to_string())?;
        match r.status().as_u16() {
            200 => r.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|_| "its page couldn't be read".into()),
            s => Err(format!("it answered {s}")),
        }
    }

    pub fn get(&self, path: &str, token: Option<&str>) -> Result<Value, ApiErr> {
        let mut rq = self.agent.get(format!("{}/Platform{path}", self.bungie)).header("X-API-Key", &self.api_key);
        if let Some(t) = token {
            rq = rq.header("Authorization", &format!("Bearer {t}"));
        }
        pace::wait(false);
        Self::envelope(rq.call())
    }

    pub fn post(&self, path: &str, token: &str, body: &Value) -> Result<Value, ApiErr> {
        let rq = self
            .agent
            .post(format!("{}/Platform{path}", self.bungie))
            .header("X-API-Key", &self.api_key)
            .header("Authorization", &format!("Bearer {token}"));
        pace::wait(path.contains("/Actions/"));
        Self::envelope(rq.send_json(body))
    }

    /// One call to an invite website. It answers with plain JSON, or `{"error": "..."}`.
    pub fn site(&self, site: &str, path: &str, code: &str, body: Option<&Value>) -> Result<Value, ApiErr> {
        let url = format!("{site}{path}");
        let r = match body {
            Some(b) => self.agent.post(url).header("X-Invite", code).send_json(b),
            None => self.agent.get(url).header("X-Invite", code).call(),
        };
        let mut r = r.map_err(|_| ApiErr::Site("couldn't reach the invite website. Check your internet connection, and that the link is right".into()))?;
        let st = r.status().as_u16();
        let v: Value = r.body_mut().with_config().limit(65536).read_json().map_err(|_| ApiErr::Site(format!("the invite website sent something unreadable (status {st})")))?;
        match (st, v["error"].as_str()) {
            (200, None) => Ok(v),
            (500.., e) | (200, e) => Err(ApiErr::Site(e.unwrap_or("the invite website has a problem").into())),
            (429, _) => Err(ApiErr::Site("too many tries. Wait a minute".into())),
            (_, e) => Err(ApiErr::Refused(-(st as i64), e.unwrap_or("the invite website said no").into(), 0)),
        }
    }

    /// OAuth token exchange. Never includes the server's raw body in an error.
    pub fn token(&self, form: &[(&str, &str)]) -> Result<Value, ApiErr> {
        let r = self
            .agent
            .post(format!("{}/Platform/App/OAuth/Token/", self.bungie))
            .header("X-API-Key", &self.api_key)
            .send_form(form.iter().copied());
        let mut r = r.map_err(|e| ApiErr::NoAnswer(e.to_string()))?;
        let st = r.status().as_u16();
        let v: Value = r
            .body_mut()
            .read_json()
            .map_err(|_| ApiErr::NoAnswer(format!("unreadable sign-in answer (status {st})")))?;
        if st == 200 && v["access_token"].is_string() {
            return Ok(v);
        }
        let why = v["error_description"].as_str().or(v["error"].as_str()).or(v["Message"].as_str()).unwrap_or("unknown reason");
        if st >= 500 {
            return Err(ApiErr::NoAnswer(format!("sign-in server problem: {why}")));
        }
        Err(ApiErr::Refused(-(st as i64), why.to_string(), 0))
    }

    fn envelope(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, ApiErr> {
        let r = r.map_err(|e| ApiErr::NoAnswer(e.to_string()))?;
        let st = r.status().as_u16();
        let rd = r.into_body().into_with_config().limit(256 << 20).reader();
        let v: Result<Value, _> = serde_json::from_reader(std::io::BufReader::with_capacity(1 << 16, rd));
        let mut v = match v {
            Ok(v) => v,
            Err(_) if st == 401 => return Err(ApiErr::Refused(-401, "the sign-in was not accepted".into(), 0)),
            Err(_) => return Err(ApiErr::NoAnswer(format!("unreadable answer (status {st})"))),
        };
        let code = v["ErrorCode"].as_i64().unwrap_or(if st == 200 { 1 } else { -(st as i64) });
        if code == 1 && st == 200 {
            return Ok(v["Response"].take());
        }
        Err(ApiErr::Refused(
            code,
            v["Message"].as_str().unwrap_or("no reason given").to_string(),
            v["ThrottleSeconds"].as_u64().unwrap_or(0),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::pace::{book, CALL, CHANGE};
    use std::time::{Duration, Instant};

    #[test]
    fn calls_stay_inside_bungies_limits() {
        let t = Instant::now();
        let mut last = None;
        // Thirty reads asked for at once go out at most ten a second.
        let at: Vec<Duration> = (0..30).map(|_| book(t, false, &mut last)).collect();
        assert_eq!(at[0], Duration::ZERO);
        assert!(at.windows(2).all(|w| w[1] - w[0] >= CALL));
        assert!(at.iter().filter(|d| **d < Duration::from_secs(1)).count() <= 10);
        // Changes asked for at once go out fewer than two a second, and reads still fit between them.
        let mut last = None;
        let ch: Vec<Duration> = (0..6).map(|_| book(t, true, &mut last)).collect();
        assert!(ch.windows(2).all(|w| w[1] - w[0] >= CHANGE));
        let read = book(t, false, &mut last);
        assert!(read >= *ch.last().unwrap() + CALL && read < *ch.last().unwrap() + CHANGE);
        // After a quiet spell nothing waits.
        let later = t + Duration::from_secs(60);
        assert_eq!(book(later, true, &mut last), Duration::ZERO);
    }
}
