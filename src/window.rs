//! The app window: a page served only to this PC, opened in its own window.
use crate::actions::{self, Ask, Step};
use crate::app::{App, Data};
use crate::community::Community;
use crate::defs::{self, Col, Defs, ARMOR, WEAPON};
use crate::judge::Verdict;
use crate::memory::Tag;
use crate::profile::{Item, Loc, Profile};
use crate::purge::{self, MARKS};
use crate::update;
use crate::util::{clip, random_hex, write_atomic, Res};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

pub const PORT: u16 = 48128;

static USED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
pub fn touch() {
    USED.store(crate::util::now(), std::sync::atomic::Ordering::Relaxed);
}
/// When a window last asked this copy for anything.
pub fn last_used() -> i64 {
    USED.load(std::sync::atomic::Ordering::Relaxed)
}
/// Is any copy of Vaultline serving the window?
pub fn up() -> bool {
    TcpStream::connect_timeout(&([127, 0, 0, 1], PORT).into(), Duration::from_millis(300)).is_ok()
}

/// Opens a file or address the way double-clicking would.
pub fn open(target: &str) -> bool {
    if cfg!(test) || std::env::var_os("VAULTLINE_NO_BROWSER").is_some() {
        return false;
    }
    if crate::phone::on() {
        crate::phone::tell(&format!("OPEN {target}"));
        return true;
    }
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", target]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(target).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    r.is_ok()
}

/// Edge without tabs or an address bar looks like an app. Any other browser still works.
pub fn open_window(url: &str) -> bool {
    #[cfg(windows)]
    if std::env::var_os("VAULTLINE_NO_BROWSER").is_none() {
        for root in ["ProgramFiles(x86)", "ProgramFiles"] {
            let Some(r) = std::env::var_os(root) else { continue };
            let exe = std::path::Path::new(&r).join("Microsoft/Edge/Application/msedge.exe");
            if exe.exists() && std::process::Command::new(exe).args([&format!("--app={url}"), "--window-size=1720,980"]).spawn().is_ok() {
                return true;
            }
        }
    }
    open(url)
}

/// A secret kept on this PC, so no website or other user can use the window's address.
pub fn key(app: &App) -> Res<String> {
    let f = app.dir.join("window.key");
    if let Ok(k) = std::fs::read_to_string(&f) {
        if k.len() == 48 && k.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(k);
        }
    }
    let _l = crate::util::file_lock(&app.dir, "window.lock")?;
    if let Some(k) = std::fs::read_to_string(&f).ok().filter(|k| k.len() == 48) {
        return Ok(k);
    }
    let k = random_hex(24)?;
    write_atomic(&f, k.as_bytes())?;
    Ok(k)
}

pub fn address(app: &App) -> Res<String> {
    Ok(format!("http://127.0.0.1:{PORT}/?k={}", key(app)?))
}

/// Serves the window. If another copy of Vaultline already does, waits to take over.
/// `serving` runs each time this copy becomes the one that does.
pub fn start(app: &Arc<App>, serving: impl Fn() + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", PORT)) {
            serving();
            serve(&app, l);
        }
        std::thread::sleep(Duration::from_secs(3));
    });
}

pub fn serve(app: &Arc<App>, l: TcpListener) {
    let port = l.local_addr().map_or(PORT, |a| a.port());
    for s in l.incoming().flatten() {
        let app = app.current();
        std::thread::spawn(move || {
            let _ = visit(&app, s, port);
        });
    }
}

fn page(k: &str) -> String {
    let html = include_str!("window.html");
    let html = if crate::phone::on() {
        // The same page, with the phone's own layout on top.
        html.replace("<body>", "<body class=\"phone\">").replace("width=device-width,initial-scale=1", "width=device-width,initial-scale=1,viewport-fit=cover,interactive-widget=resizes-content").replace("/*CSS*/", concat!(include_str!("window.css"), include_str!("lookup.css"), include_str!("phone.css"))).replace("/*JS*/", concat!(include_str!("phone.js"), include_str!("window.js"), include_str!("lookup.js")))
    } else {
        html.to_string()
    };
    html.replace("/*CSS*/", concat!(include_str!("window.css"), include_str!("lookup.css"))).replace("/*JS*/", concat!(include_str!("window.js"), include_str!("lookup.js"))).replace("__FONT__", include_str!("../assets/inter.b64").trim()).replace("__KEY__", k)
}

fn visit(app: &App, mut s: TcpStream, port: u16) -> std::io::Result<()> {
    let t = Some(Duration::from_secs(20));
    s.set_read_timeout(t)?;
    s.set_write_timeout(t)?;
    let mut b = vec![];
    let mut buf = [0u8; 4096];
    let end = loop {
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = s.read(&mut buf)?;
        if n == 0 || b.len() > 16384 {
            return Ok(());
        }
        b.extend_from_slice(&buf[..n]);
    };
    let head = String::from_utf8_lossy(&b[..end]).to_string();
    let header = |k: &str| head.lines().skip(1).find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.trim().to_string())).unwrap_or_default();
    let len = header("content-length").parse::<usize>().unwrap_or(0);
    let mut body = b[end..].to_vec();
    if len > 16384 {
        return Ok(());
    }
    while body.len() < len {
        let n = s.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        body.extend_from_slice(&buf[..n]);
    }
    let mut w = head.split_whitespace();
    let (method, target) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query = query.to_string();
    let mut reply = |code: u16, kind: &str, text: &str| {
        let policy = "default-src 'none'; img-src https://www.bungie.net data:; style-src 'unsafe-inline'; font-src data:; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
        write!(s, "HTTP/1.1 {code} X\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {policy}\r\nConnection: close\r\n\r\n", text.len())?;
        s.write_all(text.as_bytes())?;
        s.flush()
    };
    // The host check stops a website from reaching this page through a name that points here.
    let host = header("host");
    let k = key(app).unwrap_or_default();
    if host != format!("127.0.0.1:{port}") || k.is_empty() {
        return reply(403, "text/plain", "Not allowed.");
    }
    if (method, path) == ("GET", "/") {
        if query.strip_prefix("k=") != Some(k.as_str()) {
            return reply(403, "text/plain", "Open Vaultline from its icon. This address is missing its key.");
        }
        return reply(200, "text/html", &page(&k));
    }
    if header("x-vaultline") != k {
        return reply(403, "text/plain", "Not allowed.");
    }
    touch();
    let _work = update::Work::start();
    let r = match (method, path) {
        ("GET", "/ping") => Ok(json!({"version": update::VERSION})),
        ("GET", "/update") => {
            let r = app.online();
            match (waiting(app), r) {
                (Value::Null, Err(e)) => Err(e),
                (u, _) => Ok(json!({"version": update::VERSION, "update": u})),
            }
        }
        ("GET", "/state") => state(app, &query),
        ("GET", "/lookup") => match app.data() {
            Ok(x) => return reply(200, "application/json", &x.look().list),
            Err(e) => Err(e),
        },
        ("GET", "/perk") => app.data().and_then(|x| crate::lookup::perk(&x, query.parse().map_err(|_| "Which perk?")?)),
        ("GET", "/armor") => app.data().and_then(|x| app.gear(&x, false).map(|p| builds(&p, &query))),
        ("GET", "/gun") =>app.data().and_then(|x| crate::lookup::gun(&x, query.parse().map_err(|_| "Which gun?")?)),
        ("POST", "/act") => serde_json::from_slice(&body).map_err(|_| "That request couldn't be read.".to_string()).and_then(|v| act(app, &v)),
        _ => return reply(404, "text/plain", "Nothing here."),
    };
    match r {
        Ok(v) => reply(200, "application/json", &v.to_string()),
        Err(e) => reply(200, "application/json", &json!({"error": e}).to_string()),
    }
}

fn loc(l: Loc) -> Value {
    match l {
        Loc::Vault => json!("v"),
        Loc::Char(c) => json!(c),
        Loc::Postmaster(c) => json!(format!("p{c}")),
    }
}

fn modes(v: &Verdict, light: bool) -> Value {
    let pct = |x: f32| (x * 100.0).round() as i64;
    let list = |l: &[(u32, f32)]| l.iter().map(|(h, x)| json!([h, pct(*x)])).collect::<Vec<_>>();
    v.modes
        .iter()
        .map(|m| {
            json!({"l": m.level as u8, "got": m.got, "n": m.count(), "ranked": m.ranked, "pick": m.pick, "or": m.origin, "ba": list(&m.best[0]), "ma": list(&m.best[1]),
                "pairs": m.pairs.iter().map(|(t, x)| json!([t, pct(*x)])).collect::<Vec<_>>(), "mw": m.mw.iter().map(|(n, x)| json!([n, if light { json!(pct(*x)) } else { Value::Null }])).collect::<Vec<_>>()})
        })
        .collect()
}

fn perk(h: u32, d: &Defs, c: &Community) -> Value {
    let i = d.items.get(&h);
    let tested = c.clarity.get(&h).or_else(|| c.clarity.get(&d.canon(h)));
    json!({"n": d.name(h), "i": i.map_or("", |i| &i.icon), "d": i.map_or(String::new(), |i| i.desc.trim().into()), "t": tested.map(|t| clip(t, 900)),
        "c": d.canon(h), "e": i.is_some_and(|i| i.ty.contains("Enhanced"))})
}

pub fn view(p: &Profile, x: &Data, m: &crate::memory::Memory) -> Value {
    let d = &x.defs;
    let mut perks = Map::new();
    let judged = x.comm.pop.iter().all(|p| !p.is_empty());
    let items: Vec<Value> = purge::sort(p, d, &x.comm, m)
        .iter()
        .map(|r| {
            let i = r.item;
            let mut cols = vec![];
            if i.kind == WEAPON {
                for c in i.cols.iter().filter(|c| matches!(c.kind, Col::Barrel | Col::Mag | Col::Stock | Col::Grip | Col::Trait | Col::Origin) && !c.options.is_empty()) {
                    // Crafted guns list a perk and its enhanced version. Show one, the selected one if possible.
                    let mut o: Vec<u32> = vec![];
                    for h in &c.options {
                        match o.iter_mut().find(|q| d.canon(**q) == d.canon(*h)) {
                            Some(q) if *h == c.active => *q = *h,
                            Some(_) => {}
                            None => o.push(*h),
                        }
                    }
                    cols.push(json!({"k": c.kind as u8, "a": c.active, "o": o}));
                    for h in o.iter().chain(r.verdict.modes.iter().flat_map(|m| m.best.iter().flatten().map(|x| &x.0).chain(m.pairs.iter().flat_map(|x| &x.0)).chain(&m.origin))) {
                        perks.entry(h.to_string()).or_insert_with(|| perk(*h, d, &x.comm));
                    }
                }
            }
            let q = d.items.get(&i.hash);
            let mut extra = Map::new();
            if i.kind == ARMOR {
                let a = crate::armor::info(i, d);
                extra.insert("ar".into(), json!(a.name()));
                extra.insert("ps".into(), json!(a.roles.iter().map(|k| crate::armor::STAT_NAMES[*k]).collect::<Vec<_>>()));
                extra.insert("tu".into(), json!(a.tuned.map_or("", |k| crate::armor::STAT_NAMES[k])));
                extra.insert("s6".into(), json!(a.stats));
                extra.insert("sh".into(), json!(i.set));
            }
            let mut v = json!({"id": i.id, "s": i.short, "h": i.hash, "n": i.name, "u": d.items.get(&i.look).map(|q| &q.icon).filter(|s| !s.is_empty()).or(q.map(|q| &q.icon)), "wm": q.map(|q| &q.mark), "rt": i.tier, "ty": i.ty, "w": i.kind == WEAPON, "x": i.tier == defs::EXOTIC,
                "el": if i.kind == WEAPON { defs::element(i.dmg) } else { "" }, "am": if i.kind == WEAPON { defs::ammo(i.ammo) } else { "" }, "ch": i.champ(d), "cl": if i.kind == ARMOR { defs::class(i.class) } else { "" },
                "sl": defs::slot(i.bucket), "g": i.gear_tier, "p": i.power, "l": loc(i.loc), "eq": i.equipped, "lk": i.locked, "mw": i.masterworked, "cr": i.crafted, "mv": i.transferable,
                "m": if judged || r.why == "You marked it junk" { r.mark } else { purge::Mark::Unknown } as u8, "why": if judged { r.why.as_str() } else { "The usage numbers are still downloading" }, "tag": m.tag(&i.id),
                "set": d.sets.get(&i.set).map(|s| &s.name), "cols": cols, "modes": if i.kind == WEAPON { modes(&r.verdict, x.comm.masterworks(i.hash, 0).1) } else { json!([]) }, "mws": r.verdict.mw, "st": crate::tools::stat_list(&i.stats, d)});
            v.as_object_mut().unwrap().extend(extra);
            v
        })
        .collect();
    // Set bonuses once each, for the sets the player has pieces of.
    let sets: Map<String, Value> = p
        .items
        .iter()
        .filter(|i| i.kind == ARMOR && i.set != 0)
        .filter_map(|i| Some((i.set.to_string(), d.sets.get(&i.set)?)))
        .map(|(h, s)| (h, json!({"n": s.name, "b": s.perks.iter().map(|b| json!([b.0, b.1, clip(b.2.trim(), 400)])).collect::<Vec<_>>()})))
        .collect();
    json!({"name": p.name, "vault": p.vault_count, "chars": p.chars.iter().map(|c| json!({"n": c.label, "p": c.power, "c": defs::class(c.class)})).collect::<Vec<_>>(), "sets": sets, "stats": crate::armor::STAT_NAMES, "archs": crate::armor::ARCHETYPES.iter().map(|a| json!([a.0, a.1.map(|k| crate::armor::STAT_NAMES[k])])).collect::<Vec<_>>(),
        "els": d.elements.iter().map(|(k, v)| (defs::element(*k).to_string(), json!(v))).collect::<Map<_, _>>(), "champs": d.champs.iter().map(|(k, v)| (defs::champion(*k).to_string(), json!(v))).collect::<Map<_, _>>(), "marks": MARKS.iter().map(|m| json!([m.1, m.2])).collect::<Vec<_>>(), "items": items, "perks": perks, "pop": x.comm.pop_date})
}

/// Undoes the browser's %XX escapes, such as a space in "Warlock 2".
fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut n = 0;
    while n < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[n], b.get(n + 1).and_then(|c| hex(*c)), b.get(n + 2).and_then(|c| hex(*c))) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                n += 3;
            }
            (b'+', ..) => {
                out.push(b' ');
                n += 1;
            }
            (c, ..) => {
                out.push(c);
                n += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The build finder. `c` is the character, `f` the wanted stats by number, most wanted first, `x` any, none or an
/// exotic's hash, `s` a set's hash and the pieces wanted of it, as `hash:count`.
pub fn builds(p: &Profile, query: &str) -> Value {
    let get = |k: &str| query.split('&').find_map(|q| q.strip_prefix(k)?.strip_prefix('=')).unwrap_or("");
    let c = p.chars.iter().find(|c| c.label == unpercent(get("c"))).or(p.chars.first());
    let Some(c) = c else { return json!({"builds": []}) };
    let focus = get("f").split(',').filter_map(|s| s.parse().ok()).collect();
    let exotic = match get("x") {
        "none" => crate::armor::Exotic::None,
        h => h.parse().map(crate::armor::Exotic::This).unwrap_or_default(),
    };
    let set = get("s").split_once(':').and_then(|(h, n)| Some((h.parse().ok()?, n.parse::<u8>().ok()?.clamp(1, 5))));
    let want = crate::armor::Want { class: c.class, focus, exotic, set };
    let list = crate::armor::find(p, &want, 5);
    json!({"char": c.label, "builds": list.iter().map(|b| json!({"ids": b.pieces.iter().map(|i| &i.id).collect::<Vec<_>>(), "t": b.totals,
        "sets": crate::armor::sets(b).iter().map(|(h, n)| json!([h.to_string(), n])).collect::<Vec<_>>()})).collect::<Vec<_>>()})
}

/// The newer version waiting to be installed, if there is one.
fn waiting(app: &App) -> Value {
    update::ready(&app.dir).map(|u| json!({"version": u.0.version, "notes": u.0.notes})).unwrap_or_default()
}

/// `fresh` asks Bungie again. `fresh=N` is the Refresh button, where N is how old the data on screen is.
/// `rev` is what the window already shows; when nothing changed, only that is said.
/// What the window showed last, from disk, so it opens with something to look at while Bungie answers.
/// Only for looking: every click is still checked against live gear.
fn saved(app: &App) -> Value {
    let v: Value = std::fs::read(app.dir.join("last-view.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let usable = v["version"] == update::VERSION && v["items"].is_array() && app.auth.signed_in() && app.setup.is_none();
    if usable { v } else { json!({"none": true}) }
}
fn save(app: &App, v: &Value, rev: &str) {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = format!("{} {rev}", app.dir.display());
    if *last != now {
        *last = now;
        let _ = write_atomic(&app.dir.join("last-view.json"), v.to_string().as_bytes());
    }
}

fn state(app: &App, query: &str) -> Res<Value> {
    if query == "saved" {
        return Ok(saved(app));
    }
    if let Some(s) = &app.setup {
        // Claude's copy gets its keys from the extension's settings. The app by itself asks for them.
        return if *app.alone.lock().unwrap() { Ok(json!({"keys": true, "version": crate::update::VERSION, "input": crate::community::Input::read(&app.dir).name()})) } else { Err(s.clone()) };
    }
    let signin = || json!({"signin": true, "invited": app.auth.invited(), "said": app.auth.outcome(), "input": crate::community::Input::read(&app.dir).name(), "version": update::VERSION});
    if !app.auth.signed_in() {
        return Ok(signin());
    }
    let (word, _, data) = app.status();
    if data.is_none() && word != "not ready" {
        return Ok(json!({"loading": word}));
    }
    let get = |k: &str| query.split('&').find_map(|p| if p == k { Some("") } else { p.strip_prefix(k)?.strip_prefix('=') });
    let x = app.data()?;
    // A sign-in Bungie no longer accepts gets the sign-in button, not a dead end.
    let gear = |f: bool| match app.gear(&x, f) {
        Err(e) if e.contains("sign_in") => Err(None),
        r => r.map_err(Some),
    };
    let mut p = match gear(get("fresh").is_some()) {
        Ok(p) => p,
        Err(None) => return Ok(signin()),
        Err(Some(e)) => return Err(e),
    };
    if let Some(seen) = get("fresh").and_then(|n| n.parse::<i64>().ok()) {
        // Bungie sometimes repeats its last answer for a while. Give it two more chances.
        for _ in 0..2 {
            if p.minted > seen {
                break;
            }
            std::thread::sleep(Duration::from_millis(if cfg!(test) { 1 } else { 1500 }));
            if let Ok(q) = gear(true) {
                p = q;
            }
        }
    }
    let mem = app.store.read()?;
    let mut v = view(&p, &x, &mem);
    v["farm"] = mem.farm.iter().map(|f| {
        let hit = crate::tools::farm_hit(f, &p, &x.defs);
        json!({"n": f.weapon, "p": f.perks, "hit": hit.map(|i| &i.id), "told": hit.is_some_and(|i| i.id == f.told)})
    }).collect();
    v["input"] = json!(x.comm.input.name());
    // The icons themselves where they're saved, so the window can color them.
    let icons = app.icons.lock().unwrap().clone();
    for e in v["els"].as_object_mut().into_iter().flat_map(|m| m.values_mut()) {
        if let Some(i) = e.as_str().and_then(|p| icons.get(p)) {
            *e = json!(i);
        }
    }
    let rev = {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        v.to_string().hash(&mut h);
        format!("{:x}", h.finish())
    };
    let same = get("rev") == Some(&rev);
    v["rev"] = json!(rev);
    v["minted"] = json!(p.minted);
    v["version"] = json!(update::VERSION);
    save(app, &v, &rev);
    if same {
        v = json!({"same": true, "rev": rev, "minted": p.minted});
    }
    v["age"] = json!(crate::util::now() - p.minted);
    v["update"] = waiting(app);
    v["version"] = json!(update::VERSION);
    Ok(v)
}

/// One click on one item. The click is the player's go-ahead, so there's no second question.
fn act(app: &App, v: &Value) -> Res<Value> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let what = s("do");
    if what == "keys" {
        return app.set_keys(&s("api"), &s("id"), &s("secret")).map(|_| json!({"ok": true}));
    }
    if what == "join" {
        app.join(&s("link"))?;
        // Nice to have. The setup itself is done.
        let icon = s("icon") == "yes" && crate::desktop::add_icon(&app.dir).is_ok();
        return Ok(json!({"ok": true, "icon": icon}));
    }
    if what == "paste" {
        app.auth.paste(&s("address"))?;
        return Ok(json!({"ok": true}));
    }
    if what == "forget" {
        return app.forget().map(|_| json!({"ok": true}));
    }
    if what == "input" {
        crate::community::Input::save(&app.dir, &s("input"))?;
        return Ok(json!({"ok": true}));
    }
    if what == "signin" {
        let url = app.auth.begin()?;
        open(&url);
        return Ok(json!({"url": url}));
    }
    if what == "update" && crate::phone::on() {
        let (v, file) = update::unpack(&app.dir)?;
        crate::phone::tell(&format!("INSTALL {}", file.display()));
        return Ok(json!({"version": v}));
    }
    if what == "update" {
        return Ok(json!({"version": update::install(&app.dir, update::version_of)?}));
    }
    if what == "farm" || what == "unfarm" || what == "farm_told" {
        let x = app.data()?;
        let name = s("name");
        let perks: Vec<String> = v["perks"].as_array().into_iter().flatten().filter_map(|p| p.as_str()).map(String::from).collect();
        let same = |f: &crate::memory::Farm| f.weapon.eq_ignore_ascii_case(&name) && f.perks == perks;
        if what == "farm" {
            let known = x.look().guns.iter().any(|g| x.defs.name(g.hash) == name) && perks.iter().all(|p| x.defs.perk_by_name(p).is_some());
            if !known || perks.len() > 6 {
                return Err("That gun or perk isn't in the game's data.".into());
            }
            let p = app.gear(&x, false)?;
            let mut f = crate::memory::Farm { weapon: name.clone(), perks: perks.clone(), at: crate::util::now(), ..Default::default() };
            f.had = crate::tools::farm_fits(&f, &p, &x.defs).iter().map(|i| i.id.clone()).collect();
            let had = f.had.len();
            app.store.edit(|m| {
                m.farm.retain(|f| !same(f));
                m.farm.push(f);
                Ok(())
            })?;
            return Ok(json!({"ok": true, "had": had}));
        }
        let id = s("id");
        app.store.edit(|m| {
            if what == "unfarm" {
                m.farm.retain(|f| !same(f));
            } else if let Some(f) = m.farm.iter_mut().find(|f| same(f)) {
                f.told = id;
            }
            Ok(())
        })?;
        return Ok(json!({"ok": true}));
    }
    let _one = app.acting.lock().unwrap_or_else(|e| e.into_inner());
    let x = app.data()?;
    let p = app.gear(&x, false)?;
    if what == "equip_set" {
        // A whole build from the build finder, pressed by the player: every piece onto one character in one plan.
        let ids: Vec<&str> = v["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str()).collect();
        if ids.is_empty() || ids.len() > 5 {
            return Err("Pick a build first.".into());
        }
        let c = p.char(&s("to"))?;
        let mut asks = vec![];
        for id in ids {
            let i = p.items.iter().find(|i| i.id == id && i.kind == ARMOR).ok_or("A piece of that build isn't in your inventory any more. Refresh and find builds again.")?;
            if i.loc == Loc::Char(c) && i.equipped {
                continue;
            }
            asks.push(Ask { what: "equip".into(), item: i.id.clone(), character: p.chars[c].label.clone(), ..Default::default() });
        }
        if asks.is_empty() {
            return Ok(json!({"ok": true, "moved": [], "notes": ["All of it is already on"]}));
        }
        return done(app, &p, &x.defs, &asks);
    }
    let it: &Item = p.items.iter().find(|i| i.id == s("id")).ok_or("That item isn't in your inventory any more.")?;
    if what == "tag" {
        let t = s("tag");
        if !["keep", "junk", ""].contains(&t.as_str()) {
            return Err("Unknown mark.".into());
        }
        app.store.edit(|m| {
            if t.is_empty() {
                m.tags.remove(&it.id);
            } else {
                m.tags.insert(it.id.clone(), Tag { tag: t.clone(), note: String::new() });
            }
            Ok(())
        })?;
        return Ok(json!({"ok": true}));
    }
    let to = s("to");
    if !["send", "equip", "lock", "unlock", "set_perk"].contains(&what.as_str()) {
        return Err("Unknown action.".into());
    }
    if what == "send" && to != "vault" {
        // Never push other gear out of the way for something that's only passing through.
        let c = p.char(&to)?;
        if it.loc != Loc::Char(c) && p.items.iter().filter(|i| i.bucket == it.bucket && i.loc == Loc::Char(c)).count() >= actions::SLOTS {
            return Err(format!("Your {}'s {} slot is full. Shard or move something first.", p.chars[c].label, defs::slot(it.bucket).to_lowercase()));
        }
    }
    let ask = Ask {
        what: if what == "send" { "move".into() } else { what.clone() },
        item: it.id.clone(),
        character: if what == "equip" { to.clone() } else { String::new() },
        to: if what == "send" { to } else { String::new() },
        perk: s("perk"),
        ..Default::default()
    };
    done(app, &p, &x.defs, &[ask])
}

/// Plans and carries out what one click asked for, and says what moved.
fn done(app: &App, p: &Profile, d: &Defs, asks: &[Ask]) -> Res<Value> {
    let plan = actions::plan(asks, p, d, &app.store.read()?, &[])?;
    let done = app.carry_out(&plan, p)?;
    if let Some((step, Err(e))) = done.last() {
        let before = if done.len() > 1 { format!(" Already done: {}.", done[..done.len() - 1].iter().map(|d| d.0.as_str()).collect::<Vec<_>>().join("; ")) } else { String::new() };
        return Err(format!("{step} didn't work: {e}.{before}"));
    }
    let moved: Vec<Value> = plan.steps.iter().filter_map(|s| match s {
        Step::Move { it, ch, vault } => Some(json!([it.id, if *vault { json!("v") } else { json!(ch) }])),
        Step::Pull { it, ch } => Some(json!([it.id, ch])),
        _ => None,
    }).collect();
    Ok(json!({"ok": true, "moved": moved, "notes": plan.notes}))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A bare request, so the checks are tested exactly as a browser would send them.
    pub fn ask(port: u16, method: &str, path: &str, host: &str, key: &str, body: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nX-Vaultline: {key}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut o = String::new();
        s.read_to_string(&mut o).unwrap();
        (o.split(' ').nth(1).unwrap().parse().unwrap(), o.split_once("\r\n\r\n").unwrap().1.to_string())
    }

    #[test]
    fn character_names_are_decoded() {
        assert_eq!([unpercent("Warlock%202"), unpercent("a+b"), unpercent("%E2%9C%93"), unpercent("50%"), unpercent("%zz")], ["Warlock 2", "a b", "\u{2713}", "50%", "%zz"]);
    }
    #[test]
    fn only_this_pc_with_the_key_gets_in_and_clicks_work() {
        let (app, log, _) = crate::e2e::world("window");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let a = app.clone();
        std::thread::spawn(move || serve(&a, l));
        let k = key(&app).unwrap();
        assert_eq!(k, key(&app).unwrap(), "the address stays the same");
        let host = format!("127.0.0.1:{port}");
        assert_eq!(ask(port, "GET", "/", &host, "", "").0, 403);
        assert_eq!(ask(port, "GET", &format!("/?k={k}"), "evil.example", "", "").0, 403);
        assert_eq!(ask(port, "GET", "/state", &host, "wrong", "").0, 403);
        let page = ask(port, "GET", &format!("/?k={k}"), &host, "", "");
        assert!(page.0 == 200 && page.1.contains(&k) && !page.1.contains("__KEY__"));
        let get = || serde_json::from_str::<Value>(&ask(port, "GET", "/state", &host, &k, "").1).unwrap();
        let st = get();
        let fresh = App::with(app.dir.join("new"), app.http.clone(), Default::default(), None);
        fresh.auth.plant();
        assert_eq!(state(&fresh, "").unwrap()["loading"], "starting", "a first start says what it's doing");
        let same: Value = serde_json::from_str(&ask(port, "GET", &format!("/state?rev={}", st["rev"].as_str().unwrap()), &host, &k, "").1).unwrap();
        assert!(same["same"] == true && same["items"].is_null() && same["rev"] == st["rev"], "nothing new, nothing sent");
        assert_eq!((st["name"].as_str(), st["chars"][0]["n"].as_str()), (Some("Tester"), Some("Warlock")));
        let find = |st: &Value, id: &str| st["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap().clone();
        assert_eq!(find(&st, "900000000010")["n"], "Test Pistol");
        let read = |p: &str| serde_json::from_str::<Value>(&ask(port, "GET", p, &host, &k, "").1).unwrap();
        assert_eq!(ask(port, "GET", "/lookup", &host, "wrong", "").0, 403);
        let all = read("/lookup");
        let gun = all["guns"].as_array().unwrap().iter().find(|g| g["n"] == "Test Pistol").expect("in the list").clone();
        let one = read(&format!("/gun?{}", gun["h"]));
        assert!(!one["cols"][0]["o"].as_array().unwrap().is_empty() && !one["ways"].as_array().unwrap().is_empty(), "{one}");
        assert!(read(&format!("/perk?{}", one["cols"][0]["o"][0]["h"]))["n"].is_string());
        assert!(read("/gun?5")["error"].is_string() && read("/gun?x")["error"].is_string() && read("/perk?1")["error"].is_string());
        let farm = |what: &str, body: Value| serde_json::from_str::<Value>(&ask(port, "POST", "/act", &host, &k, &{ let mut b = body; b["do"] = json!(what); b.to_string() }).1).unwrap();
        let had = farm("farm", json!({"name": "Test Pistol", "perks": []}))["had"].as_u64().unwrap();
        assert!(had > 0, "a copy they already have");
        assert_eq!(get()["farm"], json!([{"n": "Test Pistol", "p": [], "hit": null, "told": false}]), "isn't a drop");
        app.store.edit(|m| { m.farm[0].had.clear(); Ok(()) }).unwrap();
        let hit = get()["farm"][0]["hit"].clone();
        assert!(hit.is_string(), "a new one is");
        farm("farm_told", json!({"name": "Test Pistol", "perks": [], "id": hit}));
        assert_eq!(get()["farm"][0]["told"], true);
        assert!(farm("farm", json!({"name": "Nope", "perks": []}))["error"].is_string() && farm("farm", json!({"name": "Test Pistol", "perks": ["Nope"]}))["error"].is_string());
        farm("unfarm", json!({"name": "Test Pistol", "perks": []}));
        assert_eq!(get()["farm"], json!([]));
        let st = get();
        let old: Value = serde_json::from_str(&ask(port, "GET", "/state?saved", &host, &k, "").1).unwrap();
        assert_eq!((&old["items"], &old["rev"], &old["els"]), (&st["items"], &st["rev"], &st["els"]), "the same view, straight from disk");
        assert!(state(&fresh, "saved").unwrap()["none"] == true);
        assert_eq!((find(&st, "900000000010")["el"].as_str().is_some_and(|e| !e.is_empty()), st["els"]["Solar"].as_str()), (true, Some("data:image/png;base64,iVBOR/8=")));
        let check = || serde_json::from_str::<Value>(&ask(port, "GET", "/update", &host, &k, "").1).unwrap();
        assert!(check()["update"].is_null() && check()["version"] == update::VERSION);
        let inbox = update::folders(&app.dir).pop().unwrap();
        std::fs::create_dir_all(&inbox).unwrap();
        std::fs::write(inbox.join("n.update"), update::tests::pack("99.0.0", b"x")).unwrap();
        assert_eq!((check()["update"]["version"].as_str(), get()["update"]["version"].as_str()), (Some("99.0.0"), Some("99.0.0")));
        std::fs::remove_file(inbox.join("n.update")).unwrap();
        assert_eq!(ask(port, "GET", "/update", &host, "wrong", "").0, 403);
        let act = |v: Value| serde_json::from_str::<Value>(&ask(port, "POST", "/act", &host, &k, &v.to_string()).1).unwrap();
        let writes = || log.lock().unwrap().iter().filter(|x| x.0.contains("/Actions/")).count();
        let r = act(json!({"do": "send", "id": "900000000010", "to": "Titan"}));
        assert_eq!((r["ok"].as_bool(), writes()), (Some(true), 1), "{r}");
        let fetched = || log.lock().unwrap().iter().filter(|x| x.0.contains("/Profile/")).count();
        let n = fetched();
        assert_eq!(find(&get(), "900000000010")["l"], 1, "the move shows at once");
        assert_eq!(fetched(), n, "without asking Bungie again");
        assert!(act(json!({"do": "dismantle", "id": "900000000010"}))["error"].is_string());
        assert!(act(json!({"do": "send", "id": "1", "to": "Titan"}))["error"].is_string());
        assert_eq!(writes(), 1);
        act(json!({"do": "tag", "id": "900000000010", "tag": "junk"}));
        assert_eq!(find(&get(), "900000000010")["m"], purge::Mark::Shard as u8);
        act(json!({"do": "tag", "id": "900000000010", "tag": ""}));
        assert_ne!(find(&get(), "900000000010")["m"], purge::Mark::Shard as u8);
        // Armor: its kind and six stats in the view, and the build finder.
        let st = get();
        let hood = find(&st, "900000000021");
        assert!(hood["ar"].is_string() && hood["s6"].as_array().is_some_and(|s| s.len() == 6) && st["archs"].as_array().unwrap().len() == 12, "{hood}");
        assert_eq!(read("/armor?c=Warlock&f=1")["builds"][0]["ids"], json!(["900000000021"]));
        let titan = read("/armor?c=Titan&f=1,9&x=none");
        assert_eq!((titan["char"].as_str(), &titan["builds"][0]["ids"]), (Some("Titan"), &json!(["900000000020"])));
        assert!(read("/armor?c=Titan&s=55:4")["builds"].as_array().unwrap().is_empty(), "no piece of that set");
        let before = writes();
        let r = act(json!({"do": "equip_set", "ids": ["900000000020"], "to": "Titan"}));
        assert!(r["ok"] == true && writes() > before, "{r}");
        assert_eq!(act(json!({"do": "equip_set", "ids": ["900000000021"], "to": "Warlock"}))["notes"][0], "All of it is already on");
        assert!(act(json!({"do": "equip_set", "ids": ["900000000010"], "to": "Titan"}))["error"].is_string(), "only armor");
        assert!(act(json!({"do": "equip_set", "ids": [], "to": "Titan"}))["error"].is_string());
    }
}
