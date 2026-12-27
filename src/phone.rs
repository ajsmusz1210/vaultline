//! Vaultline on an Android phone. The Android app starts this program, passes it what a phone program can't find by
//! itself (a way onto the internet, and the key for its files), and shows the window's page.
//!
//! The Android app writes one line first: the key for the files, as 64 hex digits. This program writes
//! `READY <address>` once the page can be opened, `OPEN <address>` for the browser, `SIGNIN done` when a sign-in ends, and
//! `INSTALL <file>` for a new version the player asked for.
//! When the Android app goes away its end of the pipe closes, and this program ends with it.
use crate::app::App;
use crate::util::Res;
use crate::{desktop, update, util, window};
use std::io::{BufRead, Read, Write};
use std::sync::OnceLock;
use std::time::Duration;

static KEY: OnceLock<[u8; 32]> = OnceLock::new();

/// Is this the phone app?
pub fn on() -> bool {
    KEY.get().is_some()
}
pub fn key() -> Option<&'static [u8; 32]> {
    KEY.get()
}
/// The Android app's own way onto the internet. This program can't look up website names on a phone by itself.
pub fn proxy() -> Option<String> {
    std::env::var("VAULTLINE_PROXY").ok().filter(|p| on() && !p.is_empty())
}

pub fn tell(line: &str) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{line}");
    let _ = o.flush();
}

fn read_key(line: &str) -> Res<[u8; 32]> {
    let l = line.trim();
    let bad = || "The phone app sent no key for its files.".to_string();
    if l.len() != 64 || !l.is_ascii() {
        return Err(bad());
    }
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&l[i * 2..i * 2 + 2], 16).map_err(|_| bad())?;
    }
    Ok(k)
}

pub fn run() {
    let mut line = String::new();
    let mut input = std::io::stdin().lock();
    let _ = input.read_line(&mut line);
    match read_key(&line) {
        Ok(k) => drop(KEY.set(k)),
        Err(e) => return tell(&format!("FAILED {e}")),
    }
    let dir = util::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    update::tidy(&dir);
    let (api, creds) = desktop::saved(&dir);
    let app = App::new(dir, api, creds);
    *app.alone.lock().unwrap() = true;
    let me = app.clone();
    window::start(&app, move || me.start());
    std::thread::spawn(move || {
        for _ in 0..600 {
            if window::up() {
                match window::address(&app) {
                    Ok(u) => return tell(&format!("READY {u}")),
                    Err(e) => return tell(&format!("FAILED {e}")),
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        tell("FAILED Vaultline couldn't open its page.");
    });
    // Nothing more is sent, so this waits until the Android app has gone.
    let _ = input.read_to_end(&mut vec![]);
    update::settle(Duration::from_secs(10));
}

pub mod seal {
    //! The files with the keys and the sign-in, locked with a key that Android's own key store looks after.
    use crate::util::random_bytes;
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
    fn lock(k: &[u8; 32]) -> Result<LessSafeKey, String> {
        UnboundKey::new(&AES_256_GCM, k).map(LessSafeKey::new).map_err(|_| "The file key can't be used.".into())
    }
    pub fn close(k: &[u8; 32], b: &[u8]) -> Result<Vec<u8>, String> {
        let n: [u8; NONCE_LEN] = random_bytes()?;
        let mut v = b.to_vec();
        lock(k)?.seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::empty(), &mut v).map_err(|_| "The file couldn't be locked.")?;
        Ok([&n[..], &v].concat())
    }
    pub fn open(k: &[u8; 32], b: &[u8]) -> Result<Vec<u8>, String> {
        let bad = "This file was locked with another key.";
        let (n, v) = b.split_at_checked(NONCE_LEN).ok_or(bad)?;
        let mut v = v.to_vec();
        let n = Nonce::try_assume_unique_for_key(n).map_err(|_| bad)?;
        lock(k)?.open_in_place(n, Aad::empty(), &mut v).map(|p| p.to_vec()).map_err(|_| bad.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_open_only_with_their_key() {
        let (a, b) = ([7u8; 32], [8u8; 32]);
        let x = seal::close(&a, b"secret words").unwrap();
        assert!(!x.windows(6).any(|w| w == b"secret"));
        assert_ne!(x, seal::close(&a, b"secret words").unwrap(), "never the same twice");
        assert_eq!(seal::open(&a, &x).unwrap(), b"secret words");
        assert!(seal::open(&b, &x).is_err());
        let mut y = x.clone();
        *y.last_mut().unwrap() ^= 1;
        assert!(seal::open(&a, &y).is_err() && seal::open(&a, b"short").is_err() && seal::open(&a, b"").is_err());
    }
    #[test]
    fn the_key_line_is_checked() {
        assert_eq!(read_key(&format!("{}\n", "0f".repeat(32))).unwrap(), [15; 32]);
        for l in ["", "0f", &"zz".repeat(32), &"0f".repeat(33)] {
            assert!(read_key(l).is_err());
        }
    }
}
