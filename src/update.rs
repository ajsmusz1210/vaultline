//! Updates: Claude drops one file in the updates folder, the player presses Update, and every running copy restarts.
use crate::util::{write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// "Start me again, from the newest copy."
pub const AGAIN: i32 = 75;
pub const MAX: u64 = 64 << 20;

/// The first line of an update file. The program follows it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Head {
    pub vaultline: u32,
    pub version: String,
    pub sha256: String,
    pub size: usize,
    #[serde(default)]
    pub notes: String,
    /// Proves who made it. Needed when it comes from a website.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig: String,
}

fn num(v: &str) -> Option<[u32; 3]> {
    let mut p = v.trim().split('.').map(|x| x.parse().ok());
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}
pub fn newer(a: &str, b: &str) -> bool {
    matches!((num(a), num(b)), (Some(a), Some(b)) if a > b)
}

/// Where updates may arrive, the best place first. Claude can't be given access to AppData, so there's one in the
/// player's own folder too.
pub fn folders(dir: &Path) -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty() && dir == crate::util::data_dir());
    home.map(|h| PathBuf::from(h).join("Vaultline updates")).into_iter().chain([dir.join("updates")]).collect()
}
pub fn exe(dir: &Path) -> PathBuf {
    dir.join("Vaultline.exe")
}

fn head(f: &Path) -> Option<Head> {
    use std::io::BufRead;
    let len = std::fs::metadata(f).ok()?.len();
    let mut l = String::new();
    std::io::BufReader::new(std::io::Read::take(std::fs::File::open(f).ok()?, 65536)).read_line(&mut l).ok()?;
    let h: Head = serde_json::from_str(l.trim_end()).ok()?;
    // A file still being copied is shorter than it says it is.
    (h.vaultline == 1 && num(&h.version).is_some() && len <= MAX && len == (l.len() + h.size) as u64).then_some(h)
}

/// The newest complete update that's newer than this program.
pub fn ready(dir: &Path) -> Option<(Head, PathBuf)> {
    let mut best: Option<(Head, PathBuf)> = None;
    for e in folders(dir).iter().filter_map(|f| std::fs::read_dir(f).ok()).flat_map(|d| d.flatten()) {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "update") {
            continue;
        }
        if let Some(h) = head(&p).filter(|h| newer(&h.version, VERSION) && best.as_ref().is_none_or(|b| newer(&h.version, &b.0.version))) {
            best = Some((h, p));
        }
    }
    best
}

pub fn hash(b: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, b).as_ref().iter().map(|x| format!("{x:02x}")).collect()
}

/// What a copy of the program says its version is. None if it won't run.
pub fn version_of(p: &Path) -> Option<String> {
    let mut c = Command::new(p).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let end = Instant::now() + Duration::from_secs(8);
    while c.try_wait().ok()?.is_none() {
        if Instant::now() > end {
            let _ = c.kill();
            let _ = c.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let mut s = String::new();
    std::io::Read::read_to_string(&mut c.stdout.take()?, &mut s).ok()?;
    let v = s.trim().strip_prefix("vaultline ")?.to_string();
    num(&v).map(|_| v)
}

/// Swaps in a new program. A running copy can't be overwritten, but it can be renamed.
pub fn put(dir: &Path, new: &[u8]) -> Res<()> {
    let (to, old) = (exe(dir), dir.join(format!("Vaultline-old-{}.exe", crate::util::now())));
    // Earlier copies that were still running last time can go now.
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("Vaultline-old-") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let had = to.exists();
    if had {
        std::fs::rename(&to, &old).map_err(|e| format!("Couldn't move the old version aside: {e}"))?;
    }
    write_atomic(&to, new).inspect_err(|_| {
        if had {
            let _ = std::fs::rename(&old, &to);
        }
    })
}

/// Where a phone's checked update waits for Android's installer.
pub fn package(dir: &Path) -> PathBuf {
    dir.join("Vaultline-new.apk")
}
/// Checks the waiting update and leaves it for Android's installer, which asks the player.
pub fn unpack(dir: &Path) -> Res<(String, PathBuf)> {
    let _l = crate::util::file_lock(dir, "update.lock")?;
    let (h, f) = ready(dir).ok_or("There's no newer version waiting.")?;
    let b = std::fs::read(&f).map_err(|e| format!("Couldn't read the update: {e}"))?;
    let at = b.iter().position(|c| *c == b'\n').ok_or("The update file is damaged.")? + 1;
    if b[at..].len() != h.size || hash(&b[at..]) != h.sha256 || !crate::invite::genuine_here(&h) {
        let _ = std::fs::remove_file(&f);
        return Err("The update file is damaged, so nothing was changed. Check for updates again.".into());
    }
    let to = package(dir);
    write_atomic(&to, &b[at..])?;
    Ok((h.version, to))
}
/// Removes updates this version already has, and the file the installer used.
pub fn tidy(dir: &Path) {
    let _ = std::fs::remove_file(package(dir));
    for e in std::fs::read_dir(dir.join("updates")).into_iter().flatten().flatten() {
        if head(&e.path()).is_none_or(|h| !newer(&h.version, VERSION)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Checks the waiting update and installs it. `test` proves the new program starts before it's used.
pub fn install(dir: &Path, test: impl Fn(&Path) -> Option<String>) -> Res<String> {
    let _l = crate::util::file_lock(dir, "update.lock")?;
    let (h, f) = ready(dir).ok_or("There's no newer version waiting.")?;
    let b = std::fs::read(&f).map_err(|e| format!("Couldn't read the update: {e}"))?;
    let at = b.iter().position(|c| *c == b'\n').ok_or("The update file is damaged.")? + 1;
    if b[at..].len() != h.size || hash(&b[at..]) != h.sha256 {
        return Err("The update file is damaged, so nothing was changed. Check for updates again.".into());
    }
    let try_it = dir.join("Vaultline-new.exe");
    write_atomic(&try_it, &b[at..])?;
    let says = test(&try_it);
    let _ = std::fs::remove_file(&try_it);
    if says.as_deref() != Some(&h.version) {
        return Err("The new version didn't start on this PC, so the current one stays.".into());
    }
    put(dir, &b[at..])?;
    write_atomic(&dir.join("installed.txt"), h.version.as_bytes())?;
    let _ = std::fs::remove_file(&f);
    Ok(h.version)
}

/// Waits until nothing is being answered.
pub fn settle(most: Duration) {
    let end = Instant::now() + most;
    while BUSY.load(Ordering::SeqCst) != 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
}

static BUSY: AtomicUsize = AtomicUsize::new(0);
/// Held while something is being answered, so a restart never cuts it off.
pub struct Work;
impl Work {
    pub fn start() -> Work {
        BUSY.fetch_add(1, Ordering::SeqCst);
        Work
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Waits for a newer version to be installed by any copy, then calls `restart` at a quiet moment.
pub fn watch(dir: PathBuf, restart: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        folders(&dir).iter().for_each(|f| drop(std::fs::create_dir_all(f)));
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if !std::fs::read_to_string(dir.join("installed.txt")).is_ok_and(|v| newer(&v, VERSION)) {
                continue;
            }
            let mut quiet = 0;
            while quiet < 8 {
                std::thread::sleep(Duration::from_millis(100));
                quiet = if BUSY.load(Ordering::SeqCst) == 0 { quiet + 1 } else { 0 };
            }
            restart();
        }
    });
}

/// What Claude starts. It runs the newest copy and starts it again after an update, on the same connection.
/// Returns only if no copy could be started.
pub fn keep_running(dir: &Path) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut swapped = false;
    let mut distrust: Option<String> = None;
    loop {
        let other = exe(dir);
        let theirs = if other.exists() && other != me { version_of(&other) } else { None };
        let use_other = theirs.as_ref().is_some_and(|v| newer(v, VERSION) && distrust.as_ref() != Some(v));
        if swapped && !use_other {
            // The new version can't be used after all. Forget it, or every copy would keep restarting for it.
            let _ = std::fs::remove_file(dir.join("installed.txt"));
            if other.exists() {
                let _ = std::fs::read(&me).map(|b| put(dir, &b));
            }
        }
        let born = Instant::now();
        let mut c = Command::new(if use_other { &other } else { &me });
        c.arg("--serve");
        if swapped {
            c.env("VAULTLINE_SWAPPED", "1");
        }
        match c.status() {
            Ok(s) if s.code() == Some(AGAIN) => swapped = true,
            // An update that falls over at once is not used again; the version that came with the extension is.
            Ok(s) if use_other && !s.success() && born.elapsed() < Duration::from_secs(20) => {
                distrust = theirs;
                swapped = true;
            }
            Ok(s) => std::process::exit(s.code().unwrap_or(1)),
            Err(_) if use_other => distrust = theirs,
            Err(_) => return,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn pack(v: &str, body: &[u8]) -> Vec<u8> {
        let h = Head { vaultline: 1, version: v.into(), sha256: hash(body), size: body.len(), notes: "n".into(), sig: String::new() };
        [serde_json::to_vec(&h).unwrap(), b"\n".to_vec(), body.to_vec()].concat()
    }
    #[test]
    fn installs_only_a_whole_newer_version_that_starts() {
        let dir = std::env::temp_dir().join(format!("vl-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = |d: &Path| folders(d).pop().unwrap();
        std::fs::create_dir_all(folder(&dir)).unwrap();
        let put_file = |n: &str, b: &[u8]| std::fs::write(folder(&dir).join(n), b).unwrap();
        let says = |v: &'static str| move |_: &Path| Some(v.to_string());
        assert!(ready(&dir).is_none());
        put_file("a.update", &pack("0.0.1", b"old"));
        put_file("b.update", &pack("99.0.0", b"new program")[..40]);
        put_file("c.update", b"not an update");
        put_file("d.exe", &pack("99.9.9", b"x"));
        assert!(ready(&dir).is_none(), "older, half-copied, junk and other files are ignored");
        let mut bad = pack("99.0.0", b"new program");
        *bad.last_mut().unwrap() = b'X';
        put_file("b.update", &bad);
        assert!(install(&dir, says("99.0.0")).unwrap_err().contains("damaged"));
        assert!(!exe(&dir).exists());
        put_file("b.update", &pack("99.0.0", b"new program"));
        put_file("e.update", &pack("98.0.0", b"less new"));
        assert!(install(&dir, |_| None).unwrap_err().contains("didn't start"));
        std::fs::write(exe(&dir), b"running").unwrap();
        assert_eq!(install(&dir, says("99.0.0")).unwrap(), "99.0.0");
        assert_eq!(std::fs::read(exe(&dir)).unwrap(), b"new program");
        assert_eq!(std::fs::read_to_string(dir.join("installed.txt")).unwrap(), "99.0.0");
    }
    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9") && !newer("0.3.0", "0.3.0") && !newer("abc", "0.0.1") && !newer("1.2", "0.1.0"));
    }
}
