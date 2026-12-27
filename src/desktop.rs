//! Opening Vaultline from its own icon, with or without Claude running.
use crate::app::App;
use crate::auth::{seal, Creds};
use crate::util::{write_atomic, Res};
use crate::update::{self, exe};
use crate::{native, util, window};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// With no window asking for anything this long, the program closes itself.
const IDLE: i64 = 3600;
/// Where the extension passes the player's Bungie keys.
const KEYS: [&str; 3] = ["BUNGIE_API_KEY", "BUNGIE_CLIENT_ID", "BUNGIE_CLIENT_SECRET"];

/// Written the moment the app starts, so Claude can tell that Explorer really opened it.
const STARTED: &str = "started.txt";

fn keys_file(dir: &Path) -> PathBuf {
    dir.join("keys.bin")
}

/// Keeps the Bungie keys, encrypted for this Windows user, so the icon works without Claude.
pub fn save_keys(dir: &Path, api: &str, c: &Creds) -> Res<()> {
    let v = [api, c.client_id.as_str(), c.client_secret.as_str()].map(|s| s.trim().to_string());
    if v.iter().any(|s| s.is_empty() || s.contains("${")) || keys(dir).as_ref() == Some(&v) {
        return Ok(());
    }
    write_atomic(&keys_file(dir), &seal::close(&serde_json::to_vec(&v).map_err(|e| e.to_string())?)?)
}
pub fn keys(dir: &Path) -> Option<[String; 3]> {
    serde_json::from_slice(&seal::open(&std::fs::read(keys_file(dir)).ok()?).ok()?).ok()
}

/// How this copy was set up: the player's own keys, someone's invite, or not yet.
pub fn saved(dir: &Path) -> (String, Creds) {
    match (keys(dir), crate::invite::saved(dir)) {
        (Some([api, client_id, client_secret]), _) => (api, Creds { client_id, client_secret, invite: None }),
        (None, Some(i)) => (i.api_key, Creds { client_id: i.client_id, client_secret: String::new(), invite: Some((i.site, i.code)) }),
        _ => Default::default(),
    }
}
/// Removes the keys, the invite and the sign-in from this device. Marks and notes stay.
pub fn forget(dir: &Path) -> Res<()> {
    for f in ["keys.bin", "invite.bin", "session.bin", "last-view.json"] {
        match std::fs::remove_file(dir.join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Couldn't remove {f}: {e}")),
            _ => {}
        }
    }
    Ok(())
}

/// Did Claude start this program? It talks through a pipe and passes the keys along. A double-click does neither.
pub fn from_claude() -> bool {
    #[cfg(windows)]
    let piped = {
        use windows::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE};
        use windows::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE};
        // SAFETY: asks about this program's own input; a missing handle is an answer, not a fault.
        unsafe { GetStdHandle(STD_INPUT_HANDLE).is_ok_and(|h| !h.is_invalid() && GetFileType(h) == FILE_TYPE_PIPE) }
    };
    #[cfg(not(windows))]
    let piped = !std::io::IsTerminal::is_terminal(&std::io::stdin());
    piped || std::env::var_os(KEYS[0]).is_some()
}

/// The .exe by itself, from anywhere. The copy that updates itself lives in one place, so hand over to that.
pub fn double_clicked(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(STARTED), util::now().to_string());
    if native::focus_open() {
        return;
    }
    let to = exe(&dir);
    let _ = std::fs::create_dir_all(&dir);
    if place(&dir).is_ok() && std::env::current_exe().is_ok_and(|me| me != to) && spawn(&dir, &[]) {
        return;
    }
    run(dir, false, false)
}
fn spawn(dir: &Path, more: &[&str]) -> bool {
    std::process::Command::new(exe(dir)).arg("--window").args(more).current_dir(dir).spawn().is_ok()
}

/// Opens the app from Claude. Explorer starts it, so it stays open when Claude closes.
pub fn open_from_claude(app: &App) -> bool {
    if cfg!(test) || !cfg!(windows) || std::env::var_os("VAULTLINE_NO_BROWSER").is_some() || place(&app.dir).is_err() || !exe(&app.dir).exists() {
        return false;
    }
    let mut c = std::process::Command::new("explorer.exe");
    // Without Claude's pipes and keys, so the new copy knows it's the app and not Claude's.
    c.arg(exe(&app.dir)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for k in KEYS.iter().chain(&["VAULTLINE_SWAPPED"]) {
        c.env_remove(k);
    }
    let sign = app.dir.join(STARTED);
    let _ = std::fs::remove_file(&sign);
    c.spawn().is_ok()
        && (0..80).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            sign.exists()
        })
}

/// The app itself. `quiet` only serves windows that are already open; `again` opens the window after an update.
pub fn run(dir: PathBuf, quiet: bool, again: bool) {
    if again {
        native::wait_gone();
    } else if !quiet && native::focus_open() {
        return;
    }
    let (api, creds) = saved(&dir);
    let app = App::new(dir, api, creds);
    *app.alone.lock().unwrap() = true;
    let _ = std::fs::create_dir_all(&app.dir);
    let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(app.dir.join("launcher.lock"));
    // After an update the old copy needs a moment to let go.
    let tries = if quiet { 50 } else { 1 };
    let first = (0..tries).any(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        lock.as_ref().is_ok_and(|f| f.try_lock().is_ok())
    });
    if quiet && !first {
        return;
    }
    // Claude's copy may serve the page already. This one takes over if that closes, and loads its data only then.
    let me = app.clone();
    window::start(&app, move || me.start());
    let next = app.dir.clone();
    update::watch(app.dir.clone(), move || {
        if !native::restart() {
            spawn(&next, &["--quiet"]);
            std::process::exit(0);
        }
        // The window closes itself and starts the new version. If it can't, end here.
        std::thread::sleep(Duration::from_secs(20));
        std::process::exit(0);
    });
    for _ in 0..50 {
        if window::up() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !quiet {
        if let Ok(u) = window::address(&app) {
            match native::show(&app.dir, &u) {
                native::Ended::Failed(_) => drop(window::open_window(&u)),
                end => {
                    // Never cut a gear move off halfway.
                    update::settle(Duration::from_secs(20));
                    if end == native::Ended::Again {
                        drop(lock);
                        spawn(&app.dir, &["--again"]);
                    }
                    return;
                }
            }
        }
    }
    window::touch();
    while first && util::now() - window::last_used() < IDLE {
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Copies this version to where the icon points, unless a newer one is there already.
fn place(dir: &Path) -> Res<()> {
    let to = exe(dir);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if me == to || update::version_of(&to).is_some_and(|v| !update::newer(update::VERSION, &v)) {
        return Ok(());
    }
    update::put(dir, &std::fs::read(&me).map_err(|e| e.to_string())?)?;
    // Any older copy still running, such as an open window, restarts as this one.
    util::write_atomic(&dir.join("installed.txt"), update::VERSION.as_bytes())
}

/// After the extension itself is updated, the icon should open the new version too.
pub fn follow(dir: &Path) {
    if exe(dir).exists() {
        let _ = place(dir);
    }
}

pub fn add_icon(dir: &Path) -> Res<PathBuf> {
    if !cfg!(windows) {
        return Err("The desktop icon only works on Windows.".into());
    }
    place(dir)?;
    shortcut(&exe(dir))
}

#[cfg(not(windows))]
fn shortcut(_: &Path) -> Res<PathBuf> {
    Err("The desktop icon only works on Windows.".into())
}

/// Writes Vaultline.lnk on the desktop through Windows' own shortcut object.
#[cfg(windows)]
fn shortcut(exe: &Path) -> Res<PathBuf> {
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};
    const LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const ISHELLLINKW: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const IPERSISTFILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    type Obj = *mut *const [*const c_void; 21];
    type Text = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
    type Icon = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
    type Save = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let ok = |r: i32, what: &str| if r < 0 { Err(format!("Windows couldn't {what} (code {r:#x})")) } else { Ok(()) };
    let path = wide(exe.as_os_str());
    let go = || -> Res<PathBuf> {
        // SAFETY: each method number is that method's fixed place in the documented IShellLinkW and IPersistFile
        // tables, every string is zero-terminated and outlives its call, and each object is released once.
        unsafe {
            let mut p: *mut u16 = std::ptr::null_mut();
            let r = SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut p);
            let desk = if r >= 0 && !p.is_null() {
                let n = (0..).take_while(|i| *p.add(*i) != 0).count();
                Some(PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n))))
            } else {
                None
            };
            CoTaskMemFree(p as _);
            let to = desk.ok_or("Windows didn't say where your desktop is.")?.join("Vaultline.lnk");
            let mut link: *mut c_void = std::ptr::null_mut();
            ok(CoCreateInstance(&LINK, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &ISHELLLINKW, &mut link), "make a shortcut")?;
            let m = |o: *mut c_void, n: usize| (**(o as Obj))[n];
            let text = |n: usize, s: &[u16]| std::mem::transmute::<*const c_void, Text>(m(link, n))(link, s.as_ptr());
            let mut file: *mut c_void = std::ptr::null_mut();
            let done = ok(text(20, &path), "set the shortcut")
                .and_then(|_| ok(text(11, &wide("--window".as_ref())), "set the shortcut"))
                .and_then(|_| ok(text(7, &wide("Your Destiny 2 vault".as_ref())), "set the shortcut"))
                .and_then(|_| ok(text(9, &wide(exe.parent().unwrap_or(exe).as_os_str())), "set the shortcut"))
                .and_then(|_| ok(std::mem::transmute::<*const c_void, Icon>(m(link, 17))(link, path.as_ptr(), 0), "set the icon"))
                .and_then(|_| ok(std::mem::transmute::<*const c_void, Query>(m(link, 0))(link, &IPERSISTFILE, &mut file), "save the shortcut"))
                .and_then(|_| {
                    let r = std::mem::transmute::<*const c_void, Save>((**(file as *mut *const [*const c_void; 9]))[6])(file, wide(to.as_os_str()).as_ptr(), 1);
                    std::mem::transmute::<*const c_void, Release>((**(file as *mut *const [*const c_void; 9]))[2])(file);
                    ok(r, "save the shortcut")
                });
            std::mem::transmute::<*const c_void, Release>(m(link, 2))(link);
            done.map(|_| to)
        }
    };
    // SAFETY: matched with CoUninitialize below when it succeeds.
    let init = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let r = go();
    if init >= 0 {
        unsafe { CoUninitialize() };
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_kept_and_gaps_are_ignored() {
        let dir = std::env::temp_dir().join(format!("vl-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let c = |s: &str| Creds { client_id: "1".into(), client_secret: s.into(), invite: None };
        save_keys(&dir, "a", &c("")).unwrap();
        save_keys(&dir, "${user_config.api_key}", &c("s")).unwrap();
        assert!(keys(&dir).is_none());
        save_keys(&dir, " a ", &c("s")).unwrap();
        save_keys(&dir, "a", &c("${x}")).unwrap();
        assert_eq!(keys(&dir).unwrap(), ["a", "1", "s"].map(String::from));
        if cfg!(windows) {
            assert!(!std::fs::read(keys_file(&dir)).unwrap().windows(3).any(|w| w == b"\"a\""), "never stored readable");
        }
    }
}
