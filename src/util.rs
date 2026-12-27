use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Res<T> = Result<T, String>;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn parse_ts(s: &str) -> Option<i64> {
    time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok().map(|t| t.unix_timestamp())
}

pub fn date(ts: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(ts).map(|t| t.date().to_string()).unwrap_or_default()
}

/// Comparison key for a perk name: lower case, without an "Enhanced" suffix or curly quotes.
pub fn norm(s: &str) -> String {
    let l = s.trim().to_lowercase().replace('\u{2019}', "'");
    match l.strip_suffix(" enhanced") {
        Some(b) if !b.is_empty() => b.to_string(),
        _ => l,
    }
}

pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.truncate(t.trim_end().len());
    t.push('\u{2026}');
    t
}

/// Where everything is kept. Worked out once, because every part of the program must agree on it.
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(d) = std::env::var_os("VAULTLINE_DATA") {
            return d.into();
        }
        if let Some(d) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            return true_dir(&d);
        }
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).unwrap_or_else(std::env::temp_dir);
        base.join("Vaultline")
    })
    .clone()
}

/// The Claude app from the Microsoft installer is a packaged app: Windows quietly puts what it and its extensions
/// write to AppData\Local into the package's own folder. Nothing outside Claude sees those files at the usual place, so
/// the icon, and Explorer opening the app, need the true one. It works from inside the package too.
fn true_dir(local: &Path) -> PathBuf {
    let plain = local.join("Vaultline");
    let kept: Vec<PathBuf> = std::fs::read_dir(local.join("Packages")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Claude_")).map(|e| e.path().join("LocalCache").join("Local").join("Vaultline")).collect();
    if kept.is_empty() {
        return plain;
    }
    // Written the usual way. If it turns up in the package, that's where this program's files go.
    let name = format!("where{}.txt", std::process::id());
    let _ = std::fs::create_dir_all(&plain);
    let _ = std::fs::write(plain.join(&name), "");
    let inside = kept.iter().find(|d| d.join(&name).exists()).cloned();
    let _ = std::fs::remove_file(plain.join(&name));
    let has = |d: &Path, f: &[&str]| f.iter().any(|f| d.join(f).exists());
    // Started from outside: use the copy Claude set up, unless this one was set up by itself.
    inside.or_else(|| (!has(&plain, &["keys.bin", "invite.bin"])).then(|| kept.into_iter().find(|d| has(d, &["keys.bin", "invite.bin"]))).flatten()).unwrap_or(plain)
}

/// Write to a temporary file next to the target, then rename, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Res<()> {
    use std::io::Write;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("Couldn't create {}: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let go = || -> std::io::Result<()> {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    go().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Couldn't save {}: {e}", path.display())
    })
}

/// Holds an exclusive lock, shared between every running copy of the program, until dropped.
pub fn file_lock(dir: &Path, name: &str) -> Res<std::fs::File> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't create {}: {e}", dir.display()))?;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(name))
        .map_err(|e| format!("Couldn't open the {name} lock: {e}"))?;
    f.lock().map_err(|e| format!("Couldn't take the {name} lock: {e}"))?;
    Ok(f)
}

pub fn random_bytes<const N: usize>() -> Res<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("No secure random numbers available: {e}"))?;
    Ok(b)
}

pub fn random_hex(bytes: usize) -> Res<String> {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).map_err(|e| format!("No secure random numbers available: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_packaged_claude_keeps_the_files_elsewhere() {
        let l = std::env::temp_dir().join(format!("vl-local-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&l);
        let (plain, pkg) = (l.join("Vaultline"), l.join("Packages/Claude_abc/LocalCache/Local/Vaultline"));
        assert_eq!(super::true_dir(&l), plain, "no Claude package");
        std::fs::create_dir_all(l.join("Packages/Claude_abc")).unwrap();
        assert_eq!(super::true_dir(&l), plain, "Claude without Vaultline");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("keys.bin"), "x").unwrap();
        assert_eq!(super::true_dir(&l), pkg, "opened from the icon");
        assert_eq!(std::fs::read_dir(&plain).unwrap().count(), 0, "leaves nothing behind");
        std::fs::write(plain.join("invite.bin"), "x").unwrap();
        assert_eq!(super::true_dir(&l), plain, "set up by itself");
        #[cfg(unix)]
        {
            // Inside the package both paths lead to the same files.
            std::fs::remove_dir_all(&plain).unwrap();
            std::os::unix::fs::symlink(&pkg, &plain).unwrap();
            assert_eq!(super::true_dir(&l), pkg, "started by Claude");
        }
        let _ = std::fs::remove_dir_all(&l);
    }

    use super::*;
    #[test]
    fn norm_strips_enhanced() {
        assert_eq!(norm("Golden Tricorn Enhanced"), "golden tricorn");
        assert_eq!(norm("Enhanced Battery"), "enhanced battery");
        assert_eq!(norm("Fourth Time\u{2019}s the Charm"), "fourth time's the charm");
    }
    #[test]
    fn clip_is_char_safe() {
        assert_eq!(clip("héllo wörld", 6), "héllo\u{2026}");
        assert_eq!(clip("short", 10), "short");
    }
    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(["", "f", "fo", "foo", "foob", "fooba", "foobar"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"]);
        assert_eq!(base64(&[0xff, 0xfe, 0xfb]), "//77");
    }
    #[test]
    fn timestamps() {
        assert_eq!(parse_ts("1970-01-02T00:00:00.5Z"), Some(86400));
        assert_eq!(date(0), "1970-01-01");
    }
}
