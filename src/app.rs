//! Shared state: data loaded in the background, live gear cached briefly.
use crate::actions::{self, Plan};
use crate::auth::{Auth, Creds, NOT_SIGNED_IN};
use crate::community::{self, Community};
use crate::defs::{self, Defs};
use crate::http::{ApiErr, Http};
use crate::memory::Store;
use crate::profile::{self, Profile};
use crate::util::{file_lock, now, Res};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{OnceLock, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub struct Data {
    pub defs: Defs,
    pub comm: Community,
    look: OnceLock<crate::lookup::Look>,
}
impl Data {
    pub fn new(defs: Defs, comm: Community) -> Data {
        Data { defs, comm, look: OnceLock::new() }
    }
    /// The whole game's guns and armor, made the first time someone searches.
    pub fn look(&self) -> &crate::lookup::Look {
        self.look.get_or_init(|| crate::lookup::build(self))
    }
}

#[derive(Default)]
struct Slot {
    data: Option<Arc<Data>>,
    status: String,
    problems: Vec<String>,
}

pub struct App {
    pub http: Http,
    pub auth: Auth,
    pub store: Store,
    pub dir: PathBuf,
    pub setup: Option<String>,
    /// Running as its own app, not for Claude, so the window may ask for the Bungie keys.
    pub alone: Mutex<bool>,
    /// Set once keys are typed in: the copy that has them and answers from then on.
    next: Mutex<Option<Arc<App>>>,
    slot: Mutex<Slot>,
    ready: Condvar,
    live: Mutex<Option<(Arc<Profile>, Instant)>>,
    /// The damage type icons themselves, by path. Bungie's are colorless, and a window can only color a picture it holds.
    pub icons: Mutex<HashMap<String, String>>,
    member: Mutex<Option<(i64, String)>>,
    pub plans: Mutex<HashMap<String, Plan>>,
    /// Held through one change, so two quick clicks can't work from the same old picture.
    pub acting: Mutex<()>,
    last_write: AtomicI64,
    /// The community data has been checked since this program started.
    checked: std::sync::atomic::AtomicBool,
    /// Which saved light.gg numbers are in use.
    light_at: Mutex<Option<std::time::SystemTime>>,
}

/// Gear this fresh is reused; anything older is fetched again.
const LIVE_FOR: Duration = Duration::from_secs(45);
const COMMUNITY_EVERY: i64 = 12 * 3600;

impl App {
    pub fn new(dir: PathBuf, api_key: String, creds: Creds) -> Arc<App> {
        // An unfilled extension setting arrives as "${user_config.name}".
        let gap = |s: &str| s.trim().is_empty() || s.contains("${");
        let mut missing = vec![];
        let secret = if creds.invite.is_some() { &creds.client_id } else { &creds.client_secret };
        for (v, n) in [(&api_key, "API key"), (&creds.client_id, "OAuth client ID"), (secret, "OAuth client secret")] {
            if gap(v) {
                missing.push(n);
            }
        }
        let setup = (!missing.is_empty()).then(|| {
            format!("Vaultline needs your Bungie {}. Add it in the Claude desktop app's settings for the Vaultline extension, not in chat.", missing.join(", "))
        });
        let creds = Creds { client_id: creds.client_id.trim().into(), client_secret: creds.client_secret.trim().into(), invite: creds.invite };
        let http = Http::new(if gap(&api_key) { String::new() } else { api_key.trim().into() });
        Self::with(dir, http, creds, setup)
    }

    pub fn with(dir: PathBuf, http: Http, creds: Creds, setup: Option<String>) -> Arc<App> {
        Arc::new(App {
            auth: Auth::new(&dir, http.clone(), creds),
            store: Store::new(&dir),
            http,
            dir,
            setup,
            slot: Mutex::new(Slot { status: "starting".into(), ..Default::default() }),
            ready: Condvar::new(),
            live: Mutex::new(None),
            member: Mutex::new(None),
            plans: Default::default(),
            acting: Default::default(),
            last_write: AtomicI64::new(0),
            checked: Default::default(),
            light_at: Default::default(),
            icons: Default::default(),
            alone: Default::default(),
            next: Default::default(),
        })
    }

    pub fn current(self: &Arc<Self>) -> Arc<App> {
        // Keys can be changed more than once, so follow to the newest copy.
        let next = self.next.lock().unwrap().clone();
        next.map_or_else(|| self.clone(), |n| n.current())
    }
    /// Keeps the Bungie keys typed into the window and starts using them.
    pub fn set_keys(&self, api: &str, id: &str, secret: &str) -> Res<()> {
        let [api, id, secret] = [api, id, secret].map(|s| s.trim().to_string());
        if self.setup.is_none() || !*self.alone.lock().unwrap() {
            return Err("The keys are already set.".into());
        }
        if api.len() != 32 || !api.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("That API key doesn't look right. It's 32 letters and numbers.".into());
        }
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err("That client ID doesn't look right. It's only numbers.".into());
        }
        if secret.len() < 20 || secret.contains(char::is_whitespace) {
            return Err("That client secret doesn't look right. If Bungie shows none, set the OAuth client type to Confidential.".into());
        }
        let creds = Creds { client_id: id, client_secret: secret, invite: None };
        crate::desktop::save_keys(&self.dir, &api, &creds)?;
        self.hand_over(api, creds);
        Ok(())
    }
    /// Starts using someone's invite link instead of keys. Also how to change to a new link.
    pub fn join(&self, link: &str) -> Res<()> {
        if !*self.alone.lock().unwrap() || (self.setup.is_none() && !self.auth.invited()) {
            return Err("Vaultline is already set up with your own keys.".into());
        }
        let i = crate::invite::join(&self.dir, &self.http, link)?;
        self.hand_over(i.api_key, Creds { client_id: i.client_id, client_secret: String::new(), invite: Some((i.site, i.code)) });
        Ok(())
    }
    /// Back to the first screen: no keys and no sign-in on this phone. Only the phone app asks for this.
    pub fn forget(&self) -> Res<()> {
        if !crate::phone::on() && !cfg!(test) {
            return Err("Only the phone app can do that.".into());
        }
        crate::desktop::forget(&self.dir)?;
        self.hand_over(String::new(), Creds::default());
        Ok(())
    }
    fn hand_over(&self, api: String, creds: Creds) {
        let app = App::new(self.dir.clone(), api, creds);
        *app.alone.lock().unwrap() = true;
        if !cfg!(test) {
            app.start();
        }
        *self.next.lock().unwrap() = Some(app);
    }

    /// Whatever the invite website has for this player: a newer version, or a changed key.
    pub fn online(&self) -> Res<()> {
        let site = match self.auth.invited().then(|| crate::invite::saved(&self.dir)).flatten() {
            Some(i) => {
                crate::invite::refresh(&self.dir, &self.http, &i);
                i.site
            }
            None if cfg!(test) => return Ok(()),
            None => crate::invite::HOME.into(),
        };
        crate::invite::fetch_update(&self.dir, &self.http, &site)
    }
    /// Reads the masterwork numbers that are due on light.gg, for the guns the player owns. Runs in the background.
    fn masterworks(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let Ok(x) = me.data() else { return };
            let Ok(p) = me.gear(&x, false) else { return };
            let mut l: Vec<u32> = p.items.iter().filter(|i| i.kind == defs::WEAPON && i.tier == 5).map(|i| i.hash).collect();
            l.sort_unstable();
            l.dedup();
            let _ = crate::lightgg::update(&me.http, &me.dir, &l, Duration::from_millis(2000), || ());
        });
    }
    /// Takes over new light.gg numbers as soon as any copy of the program has saved them.
    fn follow_light(&self, d: &Data) {
        let at = std::fs::metadata(self.dir.join("lightgg.json")).and_then(|m| m.modified()).ok();
        let mut last = self.light_at.lock().unwrap();
        if at.is_some() && *last != at {
            crate::lightgg::load(&self.dir, &d.comm);
            *last = at;
        }
    }
    /// Sorts the god rolls again after the player's input setting changed, here or in another copy.
    fn follow_input(&self, d: Arc<Data>) -> Arc<Data> {
        static ONE: Mutex<()> = Mutex::new(());
        let mine = community::Input::read(&self.dir);
        if d.comm.input == mine {
            return d;
        }
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(now) = self.status().2.filter(|n| n.comm.input == mine) {
            return now;
        }
        let Some(defs) = Defs::load(&self.dir.join("items.bin")) else { return d };
        let (comm, _) = community::load(&self.dir, &defs);
        self.publish(Data::new(defs, comm));
        self.status().2.unwrap_or(d)
    }

    fn say(&self, s: &str) {
        self.slot.lock().unwrap().status = s.into();
    }
    pub fn status(&self) -> (String, Vec<String>, Option<Arc<Data>>) {
        let s = self.slot.lock().unwrap();
        (s.status.clone(), s.problems.clone(), s.data.clone())
    }
    fn publish(&self, d: Data) {
        self.slot.lock().unwrap().data = Some(Arc::new(d));
        self.ready.notify_all();
        // Gear is joined to the item data, so read it again.
        *self.live.lock().unwrap() = None;
    }

    /// Loads what's on disk, then keeps it current.
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || loop {
            let ok = me.sync();
            let _ = me.online();
            if ok {
                me.masterworks();
            }
            std::thread::sleep(if ok { Duration::from_secs(6 * 3600) } else { Duration::from_secs(120) });
        });
    }

    pub fn sync(&self) -> bool {
        let file = self.dir.join("items.bin");
        if self.status().2.is_none() {
            self.say("loading saved item data");
            if let Some(defs) = Defs::load(&file) {
                let (comm, _) = community::load(&self.dir, &defs);
                self.publish(Data::new(defs, comm));
            }
        }
        self.load_icons();
        if self.setup.is_some() {
            self.say("waiting for setup");
            return false;
        }
        let mut bad = vec![];
        let r = (|| -> Res<()> {
            // One copy downloads; any other waits here and then finds the finished files.
            let _l = file_lock(&self.dir, "data.lock")?;
            self.say("checking for new game data");
            let have = |s: &Self| s.status().2.map(|d| d.defs.version.clone());
            let (ver, paths) = defs::latest(&self.http)?;
            let mut fresh: Option<Defs> = None;
            if have(self).as_deref() != Some(&ver) {
                let d = match Defs::load(&file).filter(|d| d.version == ver) {
                    Some(d) => d,
                    None => {
                        let d = defs::fetch(&self.http, &ver, &paths, |s| self.say(s))?;
                        d.save(&file)?;
                        d
                    }
                };
                fresh = Some(d);
            }
            let meta: community::Meta = std::fs::read(self.dir.join("community.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            let mut changed = false;
            // Every start asks what changed, and a program that stays open asks twice a day. Unchanged files aren't sent again.
            let first = !self.checked.swap(true, Ordering::Relaxed) && now() - meta.checked > 600;
            if first || now() - meta.checked > COMMUNITY_EVERY {
                let (c, b) = community::update(&self.http, &self.dir, |s| self.say(s));
                changed = c;
                bad.extend(b);
            }
            if changed || fresh.is_some() {
                self.say("sorting god rolls");
                let defs = match fresh {
                    Some(d) => d,
                    None => Defs::load(&file).ok_or("The saved item data disappeared")?,
                };
                let (comm, b) = community::load(&self.dir, &defs);
                bad.extend(b);
                self.publish(Data::new(defs, comm));
            }
            Ok(())
        })();
        if let Err(e) = r {
            bad.push(e);
        }
        self.load_icons();
        bad.sort();
        bad.dedup();
        let ok = bad.is_empty();
        let mut s = self.slot.lock().unwrap();
        s.status = if s.data.is_some() { "ready".into() } else { "not ready".into() };
        s.problems = bad;
        drop(s);
        self.ready.notify_all();
        ok
    }

    /// Gets the damage type icons once and keeps them. Without them the window shows Bungie's plain ones, so a failure can wait.
    fn load_icons(&self) {
        let file = self.dir.join("icons.json");
        let Some(d) = self.status().2 else { return };
        let mut have = self.icons.lock().unwrap().clone();
        if have.is_empty() {
            have = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        }
        let mut new = false;
        for path in d.defs.elements.values().filter(|p| p.starts_with('/')) {
            if self.setup.is_some() || have.contains_key(path) {
                continue;
            }
            let mut b = vec![];
            let got = self.http.download(&format!("{}{path}", self.http.bungie), "").ok().flatten().is_some_and(|f| f.reader.take(200_000).read_to_end(&mut b).is_ok());
            if got && b.starts_with(b"\x89PNG") {
                have.insert(path.clone(), format!("data:image/png;base64,{}", crate::util::base64(&b)));
                new = true;
            }
        }
        if new {
            let _ = serde_json::to_vec(&have).map_err(|e| e.to_string()).and_then(|b| crate::util::write_atomic(&file, &b));
        }
        *self.icons.lock().unwrap() = have;
    }

    /// Item data, waiting a while if the first download is still running.
    pub fn data(&self) -> Res<Arc<Data>> {
        let end = Instant::now() + Duration::from_secs(if cfg!(test) { 1 } else { 45 });
        let mut s = self.slot.lock().unwrap();
        loop {
            if let Some(d) = s.data.clone() {
                drop(s);
                self.follow_light(&d);
                return Ok(self.follow_input(d));
            }
            if let Some(m) = &self.setup {
                return Err(m.clone());
            }
            if s.status == "not ready" {
                return Err(format!("The game data couldn't be downloaded: {}. It tries again every two minutes.", s.problems.join("; ")));
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("Still setting up for the first time ({}). Try again in a moment.", s.status));
            }
            s = self.ready.wait_timeout(s, left).unwrap().0;
        }
    }

    /// Calls Bungie signed in. Only answers that mean "nothing happened" are tried again.
    fn call(&self, f: impl Fn(&str) -> Result<Value, ApiErr>) -> Result<Value, ApiErr> {
        let auth = |e| ApiErr::Refused(-401, e, 0);
        let mut tok = self.auth.token(None).map_err(auth)?;
        let mut renewed = false;
        let mut waits = 0;
        loop {
            match f(&tok) {
                Err(e) if e.is_auth() && !renewed => {
                    renewed = true;
                    tok = self.auth.token(Some(&tok)).map_err(auth)?;
                }
                // Bungie says how long to wait. A long wait is passed on rather than slept through.
                Err(ApiErr::Refused(c, m, s)) if ApiErr::Refused(c, m.clone(), s).is_throttle() && waits < 3 && s <= 10 => {
                    waits += 1;
                    std::thread::sleep(Duration::from_millis((s * 1000).max(1000) << (waits - 1)));
                }
                r => return r,
            }
        }
    }
    fn say_err(e: ApiErr) -> String {
        match e {
            ApiErr::Refused(-401, m, _) => m,
            e => e.to_string(),
        }
    }

    fn member(&self) -> Res<(i64, String)> {
        if let Some(m) = self.member.lock().unwrap().clone() {
            return Ok(m);
        }
        let v = self.call(|t| self.http.get("/User/GetMembershipsForCurrentUser/", Some(t))).map_err(Self::say_err)?;
        let list: Vec<(i64, String)> = v["destinyMemberships"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| Some((m["membershipType"].as_i64()?, m["membershipId"].as_str()?.to_string())))
            .collect();
        let main = v["primaryMembershipId"].as_str().unwrap_or("");
        let pick = match list.iter().find(|m| m.1 == main) {
            Some(m) => m.clone(),
            None if list.len() == 1 => list[0].clone(),
            None => {
                let mut best = None;
                for m in &list {
                    let r = self.call(|t| self.http.get(&format!("/Destiny2/{}/Profile/{}/?components=100", m.0, m.1), Some(t)));
                    let at = r.ok().and_then(|r| r["profile"]["data"]["dateLastPlayed"].as_str().map(String::from)).unwrap_or_default();
                    if best.as_ref().is_none_or(|(b, _)| at > *b) {
                        best = Some((at, m.clone()));
                    }
                }
                best.map(|b| b.1).ok_or("This Bungie account has no Destiny 2 characters.")?
            }
        };
        *self.member.lock().unwrap() = Some(pick.clone());
        Ok(pick)
    }

    pub fn gear(&self, d: &Data, fresh: bool) -> Res<Arc<Profile>> {
        if let Some(s) = &self.setup {
            return Err(s.clone());
        }
        let mut live = self.live.lock().unwrap();
        if let Some((p, at)) = live.as_ref() {
            if !fresh && at.elapsed() < LIVE_FOR {
                return Ok(p.clone());
            }
        }
        if !self.auth.signed_in() {
            return Err(NOT_SIGNED_IN.into());
        }
        let (t, id) = self.member()?;
        let path = format!("/Destiny2/{t}/Profile/{id}/?components={}", profile::COMPONENTS);
        let mut p = None;
        // Right after a change, Bungie can answer with the old state for a moment.
        for n in 0..3 {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(1200));
            }
            let v = self.call(|t| self.http.get(&path, Some(t))).map_err(Self::say_err)?;
            let q = profile::parse(&v, &d.defs)?;
            // The same second isn't enough: the answer may have been made just before the change.
            let done = q.minted == 0 || q.minted > self.last_write.load(Ordering::Relaxed);
            p = Some(Arc::new(q));
            if done {
                break;
            }
            if n == 2 && now() - self.last_write.load(Ordering::Relaxed) < 60 {
                // Bungie is still behind. What we know we changed is truer than its old answer.
                if let Some((mine, at)) = live.as_mut() {
                    *at = Instant::now();
                    return Ok(mine.clone());
                }
            }
        }
        let p = p.unwrap();
        *live = Some((p.clone(), Instant::now()));
        Ok(p)
    }

    pub fn carry_out(&self, plan: &Plan, p: &Profile) -> Res<Vec<(String, Res<()>)>> {
        let (mt, _) = self.member()?;
        let r = actions::run(plan, p, mt, |path, b| self.call(|t| self.http.post(path, t, b)));
        self.last_write.store(now(), Ordering::Relaxed);
        // A step whose outcome is unknown means asking Bungie. Otherwise the new state is known already.
        let ran = r.iter().take_while(|s| s.1.is_ok()).count();
        let sure = r.last().is_none_or(|s| s.1.is_ok());
        *self.live.lock().unwrap() = sure.then(|| (Arc::new(actions::after(p, &plan.steps[..ran])), Instant::now()));
        Ok(r)
    }
}
