//! Using Vaultline without your own Bungie keys. An invite link names a small website that holds the secret part, and
//! the code that lets you use it. The website also has new versions.
use crate::auth::seal;
use crate::http::Http;
use crate::update::{self, Head};
use crate::util::{write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

/// Where new versions come from for players who use their own keys instead of an invite.
pub const HOME: &str = "https://vaultline-d2.netlify.app";
/// Only updates signed with the matching private key are taken from a website. It isn't on the website.
const SIGNER: [u8; 32] = *include_bytes!("../assets/update-signer.pub");

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Invite {
    /// Such as "https://vaultline-friends.netlify.app", without a slash at the end.
    pub site: String,
    pub code: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub client_id: String,
}

fn file(dir: &Path) -> std::path::PathBuf {
    dir.join("invite.bin")
}
pub fn saved(dir: &Path) -> Option<Invite> {
    serde_json::from_slice(&seal::open(&std::fs::read(file(dir)).ok()?).ok()?).ok()
}
fn save(dir: &Path, i: &Invite) -> Res<()> {
    write_atomic(&file(dir), &seal::close(&serde_json::to_vec(i).map_err(|e| e.to_string())?)?)
}

/// Reads "https://site/#code", however it was pasted.
pub fn parse(link: &str) -> Res<Invite> {
    let bad = "That doesn't look like an invite link. It starts with https:// and has a # near the end. Copy the whole thing.";
    let l = link.trim().trim_matches(['<', '>', '"', '\'']).trim();
    let (site, code) = l.split_once('#').ok_or(bad)?;
    let host = site.strip_prefix("https://").or_else(|| site.strip_prefix("http://127.0.0.1:").filter(|_| cfg!(test)).map(|_| "localhost")).ok_or(bad)?;
    let host = host.split(['/', '?']).next().unwrap_or("");
    let ok = !host.is_empty() && host.len() < 200 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    if !ok || code.len() < 8 || code.len() > 100 || !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(bad.into());
    }
    let site = if cfg!(test) && site.starts_with("http://") { site.trim_end_matches('/').to_string() } else { format!("https://{}", host.to_ascii_lowercase()) };
    Ok(Invite { site, code: code.into(), ..Default::default() })
}

/// Asks the website for what this app needs to talk to Bungie, and keeps it.
pub fn join(dir: &Path, http: &Http, link: &str) -> Res<Invite> {
    let mut i = parse(link)?;
    fill(http, &mut i)?;
    save(dir, &i)?;
    Ok(i)
}
fn fill(http: &Http, i: &mut Invite) -> Res<()> {
    let v = http.site(&i.site, "/api/join", &i.code, None).map_err(|e| {
        let m = e.to_string();
        m[..1].to_uppercase() + &m[1..]
    })?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let (key, id) = (s("api_key"), s("client_id"));
    if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The invite website isn't set up right yet. Tell whoever sent you the link.".into());
    }
    (i.api_key, i.client_id) = (key, id);
    Ok(())
}
/// Picks up a changed key for the next start. A failure changes nothing.
pub fn refresh(dir: &Path, http: &Http, i: &Invite) {
    let mut new = i.clone();
    if fill(http, &mut new).is_ok() && new != *i {
        let _ = save(dir, &new);
    }
}

/// Each kind of device has its own files on the website, and one kind's update is never taken for the other's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Windows,
    Android,
}
impl Kind {
    fn here() -> Kind {
        if crate::phone::on() { Kind::Android } else { Kind::Windows }
    }
    fn latest(self) -> &'static str {
        if self == Kind::Android { "latest-android.json" } else { "latest.json" }
    }
    fn file(self, v: &str) -> String {
        format!("Vaultline-{}{v}.update", if self == Kind::Android { "android-" } else { "" })
    }
}

/// What the signature covers.
fn signed(k: Kind, h: &Head) -> String {
    format!("vaultline{} {} {} {}", if k == Kind::Android { "-android" } else { "" }, h.version, h.size, h.sha256)
}
/// Is this really from Vaultline's maker, for this kind of device?
pub fn genuine_here(h: &Head) -> bool {
    genuine(Kind::here(), h, &SIGNER)
}
fn genuine(k: Kind, h: &Head, key: &[u8]) -> bool {
    let Some(sig) = unhex(&h.sig) else { return false };
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key).verify(signed(k, h).as_bytes(), &sig).is_ok()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len().is_multiple_of(2) && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())?
}

/// Looks for a newer version on the website and puts it with the other updates. It isn't installed until the player
/// presses Update.
pub fn fetch_update(dir: &Path, http: &Http, site: &str) -> Res<()> {
    fetch(dir, http, site, Kind::here(), &SIGNER)
}
fn fetch(dir: &Path, http: &Http, site: &str, kind: Kind, key: &[u8]) -> Res<()> {
    let get = |name: &str, most: u64| -> Res<Vec<u8>> {
        let f = http.download(&format!("{site}/{name}"), "")?.ok_or("The website sent nothing.")?;
        let mut b = vec![];
        f.reader.take(most + 1).read_to_end(&mut b).map_err(|e| format!("Download failed: {e}"))?;
        if b.len() as u64 > most { Err("The download is too big.".into()) } else { Ok(b) }
    };
    let h: Head = serde_json::from_slice(&get(kind.latest(), 65536)?).map_err(|_| "The website's version file can't be read.")?;
    if !update::newer(&h.version, update::VERSION) || update::ready(dir).is_some_and(|r| !update::newer(&h.version, &r.0.version)) {
        return Ok(());
    }
    if !genuine(kind, &h, key) {
        return Err("The website has an update that isn't signed by Vaultline's maker, so it was ignored.".into());
    }
    let b = get(&kind.file(&h.version), update::MAX)?;
    let at = b.iter().position(|c| *c == b'\n').ok_or("The update is damaged.")? + 1;
    // The signed description decides, not the one inside the file.
    if b[at..].len() != h.size || update::hash(&b[at..]) != h.sha256 {
        return Err("The update didn't arrive whole. It will be tried again later.".into());
    }
    let mut whole = serde_json::to_vec(&h).map_err(|e| e.to_string())?;
    whole.push(b'\n');
    whole.extend_from_slice(&b[at..]);
    let folder = dir.join("updates");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    write_atomic(&folder.join(format!("Vaultline-{}.update", h.version)), &whole)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::sync::{Arc, Mutex};

    #[test]
    fn reads_invite_links_as_people_paste_them() {
        for l in ["https://a-b.netlify.app/#abcd-1234-efgh", " <https://A-B.netlify.app#abcd-1234-efgh>\n", "\"https://a-b.netlify.app/?x=1#abcd-1234-efgh\""] {
            let i = parse(l).unwrap();
            assert_eq!((i.site.as_str(), i.code.as_str()), ("https://a-b.netlify.app", "abcd-1234-efgh"), "{l}");
        }
        for l in ["", "abcd-1234-efgh", "http://a.netlify.app/#abcd-1234", "https://#abcd-1234", "https://a.app/#", "https://a.app/#short", "https://user@evil.app/#abcd-1234", "https://a.app:99/#abcd-1234", "https://a.app/#ab cd 1234", "javascript:x#abcd-1234"] {
            assert!(parse(l).is_err(), "{l}");
        }
    }

    #[test]
    fn only_signed_whole_and_newer_updates_arrive() {
        let dir = std::env::temp_dir().join(format!("vl-inv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let make_for = |kind: Kind, v: &str, body: &[u8]| {
            let mut h = Head { vaultline: 1, version: v.into(), sha256: update::hash(body), size: body.len(), notes: "n".into(), sig: String::new() };
            h.sig = hex(pair.sign(signed(kind, &h).as_bytes()).as_ref());
            h
        };
        let make = |v: &str, body: &[u8]| make_for(Kind::Windows, v, body);
        let site = Arc::new(Mutex::new((String::new(), String::new())));
        let s = site.clone();
        let url = crate::auth::tests::server(move |r, _| {
            let s = s.lock().unwrap();
            if r == "GET /latest.json" || r == "GET /latest-android.json" { (200, s.0.clone()) } else if r.starts_with("GET /Vaultline-") { (200, s.1.clone()) } else { (404, String::new()) }
        });
        let http = Http::new(String::new());
        let key = pair.public_key().as_ref().to_vec();
        let go = |h: &Head, file: &str| {
            *site.lock().unwrap() = (serde_json::to_string(h).unwrap(), file.into());
            let r = fetch(&dir, &http, &url, Kind::Windows, &key);
            (r, update::ready(&dir).map(|u| u.0.version))
        };
        let good = make("99.0.0", b"new program");
        assert_eq!(go(&make("0.0.1", b"old"), "{}\nold"), (Ok(()), None));
        for bad in [Head { sig: String::new(), ..good.clone() }, Head { sig: "zz".into(), ..good.clone() }, Head { version: "99.0.1".into(), ..good.clone() }, Head { sha256: update::hash(b"evil"), size: 4, ..good.clone() }] {
            let (r, w) = go(&bad, "{}\nevil");
            assert!(r.unwrap_err().contains("isn't signed") && w.is_none());
        }
        // A phone's update isn't taken by a PC, or the other way round.
        assert!(go(&make_for(Kind::Android, "99.0.0", b"new program"), "{}\nnew program").0.unwrap_err().contains("isn't signed"));
        *site.lock().unwrap() = (serde_json::to_string(&good).unwrap(), "{}\nnew program".into());
        assert!(fetch(&dir, &http, &url, Kind::Android, &key).unwrap_err().contains("isn't signed") && update::ready(&dir).is_none());
        assert_eq!((Kind::Android.file("1.2.3"), Kind::Windows.file("1.2.3")), ("Vaultline-android-1.2.3.update".into(), "Vaultline-1.2.3.update".into()));
        assert!(go(&good, "{}\nnew prog").0.unwrap_err().contains("whole"));
        assert!(go(&good, "{}\nevil program").0.is_err() && update::ready(&dir).is_none());
        assert_eq!(go(&good, "{\"version\":\"1.0.0\"}\nnew program"), (Ok(()), Some("99.0.0".into())));
        assert_eq!(update::install(&dir, |_| Some("99.0.0".into())).unwrap(), "99.0.0");
        assert_eq!(std::fs::read(update::exe(&dir)).unwrap(), b"new program");
    }
}
