//! Vaultline's own window. The page is drawn by WebView2, the web view that comes with Windows.
//! If it can't start, `show` says why and the caller opens the page in the browser's app window instead.
use std::path::Path;

/// How the window's life ended.
#[derive(Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Ended {
    Closed,
    /// A new version is in place. Open the window again from that.
    Again,
    Failed(String),
}

/// After this many starts in a row that never got as far as showing the page, this version stops trying.
const TRIES: u32 = 2;

/// Counts a start before it happens, so a crash inside Windows' web view can't lock the player out for good.
fn count_try(dir: &Path) -> bool {
    let f = dir.join("window.try");
    let now = std::fs::read_to_string(&f).ok().and_then(|s| s.strip_prefix(crate::update::VERSION)?.trim().parse::<u32>().ok()).unwrap_or(0);
    let _ = std::fs::write(&f, format!("{} {}", crate::update::VERSION, now + 1));
    now < TRIES
}
#[cfg_attr(not(windows), allow(dead_code))]
fn worked(dir: &Path) {
    let _ = std::fs::remove_file(dir.join("window.try"));
    let _ = std::fs::write(dir.join("window.txt"), "its own window");
}
/// The kind of window opened last, for `status`.
pub fn last(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("window.txt")).unwrap_or_else(|_| "not opened yet".into())
}

pub fn show(dir: &Path, url: &str) -> Ended {
    let r = if count_try(dir) { win::show(dir, url) } else { Ended::Failed("it closed unexpectedly the last times it opened".into()) };
    if let Ended::Failed(e) = &r {
        if !e.contains("in time") && !e.contains("unexpectedly") {
            // It failed cleanly, so it's safe to try again next time.
            let _ = std::fs::remove_file(dir.join("window.try"));
        }
        let _ = std::fs::write(dir.join("window.txt"), format!("a browser window, because its own couldn't open: {e}"));
    }
    r
}
pub use win::{focus_open, restart, wait_gone};

#[cfg(not(windows))]
mod win {
    use super::*;
    pub fn show(_: &Path, _: &str) -> Ended {
        Ended::Failed("only Windows has one".into())
    }
    pub fn focus_open() -> bool {
        false
    }
    pub fn wait_gone() {}
    pub fn restart() -> bool {
        false
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::time::{Duration, Instant};
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{take_pwstr, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler};
    use windows::core::{s, w, Interface, BOOL, HRESULT, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// Microsoft's own loader for the web view (WebView2 SDK).
    const LOADER: &[u8] = include_bytes!("../assets/WebView2Loader.dll");
    const CLASS: PCWSTR = w!("VaultlineWindow");
    const RESTART: u32 = WM_APP + 1;
    /// The page's own dark top bar, as 0x00BBGGRR.
    const DARK: COLORREF = COLORREF(0x00171212);
    const GIVE_UP: usize = 1;
    const RETRY: usize = 2;
    type Start = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut std::ffi::c_void, *mut std::ffi::c_void) -> HRESULT;

    #[derive(Default)]
    struct State {
        ctl: Option<ICoreWebView2Controller>,
        web: Option<ICoreWebView2>,
        url: String,
        home: String,
        dir: std::path::PathBuf,
        shown: bool,
        retries: u32,
        end: Option<Ended>,
    }
    thread_local!(static STATE: RefCell<State> = RefCell::default());
    static OPEN: AtomicIsize = AtomicIsize::new(0);

    fn ctl() -> Option<ICoreWebView2Controller> {
        STATE.with(|s| s.try_borrow().ok()?.ctl.clone())
    }
    fn hwnd() -> HWND {
        HWND(OPEN.load(Ordering::SeqCst) as _)
    }
    /// Ends the window. The first reason given is the one that counts.
    fn finish(e: Ended) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if s.end.is_none() {
                s.end = Some(e);
            }
        });
        // SAFETY: the window belongs to this thread; a stale handle is refused, not followed.
        let _ = unsafe { DestroyWindow(hwnd()) };
    }

    fn find() -> Option<HWND> {
        // SAFETY: only looks a window up by name.
        unsafe { FindWindowW(CLASS, None) }.ok().filter(|h| !h.is_invalid())
    }
    /// Brings an open Vaultline window to the front, if there is one.
    pub fn focus_open() -> bool {
        let Some(h) = find() else { return false };
        // SAFETY: plain calls on a window handle, which Windows checks.
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
        true
    }
    pub fn wait_gone() {
        let end = Instant::now() + Duration::from_secs(6);
        while find().is_some() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    /// Asks this program's window to close and open again. False if it has none.
    pub fn restart() -> bool {
        // SAFETY: posting to a handle Windows checks; the message carries no pointers.
        OPEN.load(Ordering::SeqCst) != 0 && unsafe { PostMessageW(Some(hwnd()), RESTART, WPARAM(0), LPARAM(0)) }.is_ok()
    }

    fn fit() {
        let Some(c) = ctl() else { return };
        let mut r = RECT::default();
        // SAFETY: both objects belong to this thread.
        unsafe {
            if GetClientRect(hwnd(), &mut r).is_ok() && r.right > 0 {
                let _ = c.SetBounds(r);
            }
        }
    }

    unsafe extern "system" fn on(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_SIZE => {
                if let Some(c) = ctl() {
                    // A minimized window stops drawing.
                    let _ = c.SetIsVisible(w.0 as u32 != SIZE_MINIMIZED);
                }
                fit();
            }
            WM_MOVE => drop(ctl().map(|c| c.NotifyParentWindowPositionChanged())),
            WM_SETFOCUS => drop(ctl().map(|c| c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC))),
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(h).max(96) as i32;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 900 * k / 96, y: 560 * k / 96 };
            }
            WM_TIMER if w.0 == GIVE_UP => {
                let _ = KillTimer(Some(h), GIVE_UP);
                if !STATE.with(|s| s.borrow().shown) {
                    finish(Ended::Failed("the page didn't appear in time".into()));
                }
            }
            WM_TIMER if w.0 == RETRY => {
                let _ = KillTimer(Some(h), RETRY);
                go_home();
            }
            RESTART => finish(Ended::Again),
            WM_CLOSE => finish(Ended::Closed),
            WM_DESTROY => {
                keep_place(h);
                let c = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.web = None;
                    s.ctl.take()
                });
                if let Some(c) = c {
                    let _ = c.Close();
                }
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }

    fn go_home() {
        let (web, url) = STATE.with(|s| (s.borrow().web.clone(), s.borrow().url.clone()));
        if let Some(w) = web {
            // SAFETY: the web view belongs to this thread and the text outlives the call.
            let _ = unsafe { w.Navigate(&HSTRING::from(url)) };
        }
    }

    /// Size and place, as left, top, right, bottom and whether it filled the screen.
    fn keep_place(h: HWND) {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: `p` says its own size, as Windows asks.
        if unsafe { GetWindowPlacement(h, &mut p) }.is_ok() {
            let r = p.rcNormalPosition;
            let big = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || (p.showCmd == SW_SHOWMINIMIZED.0 as u32 && p.flags.contains(WPF_RESTORETOMAXIMIZED));
            let f = STATE.with(|s| s.borrow().dir.join("window.json"));
            let _ = std::fs::write(f, serde_json::json!([r.left, r.top, r.right, r.bottom, big as i32]).to_string());
        }
    }
    fn place(h: HWND, dir: &Path) {
        let old: Option<[i32; 5]> = std::fs::read(dir.join("window.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let old = old.filter(|r| r[2].saturating_sub(r[0]) >= 300 && r[3].saturating_sub(r[1]) >= 200);
        // SAFETY: plain calls with structures that say their own size.
        unsafe {
            let (r, big) = match old {
                Some(r) => (RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }, r[4] != 0),
                None => {
                    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut m);
                    let (a, k) = (m.rcWork, GetDpiForSystem().max(96) as i32);
                    let (sw, sh) = ((a.right - a.left).max(640), (a.bottom - a.top).max(480));
                    let (x, y) = ((1720 * k / 96).min(sw * 94 / 100), (1000 * k / 96).min(sh * 94 / 100));
                    // Placement counts from the corner of the work area.
                    let (l, t) = ((sw - x) / 2, (sh - y) / 2);
                    (RECT { left: l, top: t, right: l + x, bottom: t + y }, false)
                }
            };
            // Windows moves a window back into view if its screen is gone.
            let p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: if big { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }.0 as u32, rcNormalPosition: r, ..Default::default() };
            let _ = SetWindowPlacement(h, &p);
            let _ = SetForegroundWindow(h);
        }
    }

    pub fn show(dir: &Path, url: &str) -> Ended {
        let home = url.split_inclusive('/').take(3).collect::<String>();
        STATE.with(|s| *s.borrow_mut() = State { url: url.into(), home, dir: dir.into(), ..Default::default() });
        let r = open(dir);
        if let Err(e) = &r {
            finish(Ended::Failed(e.clone()));
        }
        let mut m = MSG::default();
        // SAFETY: the usual message loop on the thread that made the window. It ends after WM_DESTROY.
        unsafe {
            while hwnd().0 as isize != 0 && GetMessageW(&mut m, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        OPEN.store(0, Ordering::SeqCst);
        STATE.with(|s| s.borrow_mut().end.take()).unwrap_or(Ended::Closed)
    }

    fn open(dir: &Path) -> Result<(), String> {
        let say = |what: &'static str| move |e: windows::core::Error| format!("{what} (code {:#x})", e.code().0);
        // SAFETY: documented Win32 calls; every string and structure outlives its call.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(say("Windows refused to start"))?;
            let me = HINSTANCE(GetModuleHandleW(None).map_err(say("no program handle"))?.0);
            let icon = |x, y| LoadImageW(Some(me), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(x), GetSystemMetrics(y), LR_DEFAULTCOLOR).map(|i| HICON(i.0)).unwrap_or_default();
            let c = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(on),
                hInstance: me,
                hIcon: icon(SM_CXICON, SM_CYICON),
                hIconSm: icon(SM_CXSMICON, SM_CYSMICON),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hbrBackground: CreateSolidBrush(DARK),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&c);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("Vaultline"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0, 0, 1280, 800, None, None, Some(me), None).map_err(say("no window"))?;
            OPEN.store(h.0 as isize, Ordering::SeqCst);
            SendMessageW(h, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(c.hIcon.0 as isize)));
            SendMessageW(h, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(c.hIconSm.0 as isize)));
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &DARK as *const _ as _, 4);

            let file = dir.join("WebView2Loader.dll");
            if std::fs::read(&file).ok().as_deref() != Some(LOADER) {
                crate::util::write_atomic(&file, LOADER)?;
            }
            let lib = LoadLibraryW(&HSTRING::from(file.as_os_str())).map_err(say("the web view's loader didn't start"))?;
            let f = GetProcAddress(lib, s!("CreateCoreWebView2EnvironmentWithOptions")).ok_or("the web view's loader is incomplete")?;
            let start: Start = std::mem::transmute(f);
            let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, env| {
                let go = || -> windows::core::Result<()> {
                    r?;
                    let env = env.ok_or(E_POINTER)?;
                    let ready = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|r, c| {
                        if let Err(e) = r.and_then(|_| c.ok_or(E_POINTER.into())).and_then(ready) {
                            finish(Ended::Failed(format!("the web view didn't open (code {:#x})", e.code().0)));
                        }
                        Ok(())
                    }));
                    env.CreateCoreWebView2Controller(hwnd(), &ready)
                };
                if let Err(e) = go() {
                    finish(Ended::Failed(format!("the web view didn't start (code {:#x})", e.code().0)));
                }
                Ok(())
            }));
            let data = HSTRING::from(dir.join("webview").as_os_str());
            start(PCWSTR::null(), PCWSTR(data.as_ptr()), std::ptr::null_mut(), done.as_raw()).ok().map_err(say("this PC's web view is missing"))?;
            place(h, dir);
            SetTimer(Some(h), GIVE_UP, 25_000, None);
        }
        Ok(())
    }

    fn text(get: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
        let mut p = PWSTR::null();
        if get(&mut p).is_ok() {
            take_pwstr(p)
        } else {
            String::new()
        }
    }

    /// The web view exists. Sets it up and loads the page.
    fn ready(c: ICoreWebView2Controller) -> windows::core::Result<()> {
        // SAFETY: called by the web view on the window's own thread with live objects.
        unsafe {
            let web = c.CoreWebView2()?;
            let s = web.Settings()?;
            s.SetAreDefaultContextMenusEnabled(false)?;
            s.SetAreDevToolsEnabled(false)?;
            s.SetIsStatusBarEnabled(false)?;
            if let Ok(c) = c.cast::<ICoreWebView2Controller2>() {
                let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0x12, G: 0x12, B: 0x17 });
            }
            let mut t = 0;
            // The window only ever shows Vaultline. Anything else opens in the player's browser.
            web.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(|_, a| {
                    if let Some(a) = a {
                        let to = text(|p| a.Uri(p));
                        if !to.starts_with(&STATE.with(|s| s.borrow().home.clone())) {
                            a.SetCancel(true)?;
                            outside(&to);
                        }
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            web.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
                    if let Some(a) = a {
                        a.SetHandled(true)?;
                        outside(&text(|p| a.Uri(p)));
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(|_, a| {
                    let mut ok = BOOL(0);
                    if let Some(a) = a {
                        a.IsSuccess(&mut ok)?;
                    }
                    let (first, dir, tries) = STATE.with(|s| {
                        let mut s = s.borrow_mut();
                        let first = ok.as_bool() && !s.shown;
                        s.shown |= first;
                        s.retries += !ok.as_bool() as u32;
                        (first, s.dir.clone(), s.retries)
                    });
                    if first {
                        worked(&dir);
                    } else if !ok.as_bool() && tries < 40 {
                        // The other copy that served the page may just be restarting.
                        SetTimer(Some(hwnd()), RETRY, 500, None);
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            web.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(|_, a| {
                    let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
                    if let Some(a) = a {
                        a.ProcessFailedKind(&mut k)?;
                    }
                    if k == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                        restart();
                    } else if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                        SetTimer(Some(hwnd()), RETRY, 500, None);
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.web = Some(web);
                s.ctl = Some(c.clone());
            });
            fit();
            c.SetIsVisible(true)?;
            let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
        go_home();
        Ok(())
    }
    fn outside(u: &str) {
        if u.starts_with("https://") {
            crate::window::open(u);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_that_keeps_crashing_is_given_up_on() {
        let dir = std::env::temp_dir().join(format!("vl-win-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!([count_try(&dir), count_try(&dir), count_try(&dir)], [true, true, false]);
        worked(&dir);
        assert!(count_try(&dir) && last(&dir) == "its own window");
        std::fs::write(dir.join("window.try"), "0.0.1 9").unwrap();
        assert!(count_try(&dir), "a new version tries again");
    }
}
