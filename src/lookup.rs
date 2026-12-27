//! Every gun and armor set in the game, whether the player owns it or not: what it can roll, what players run on it and
//! how to get it. The window's Search page and Claude's `search_items` both read from here.
use crate::app::Data;
use crate::community::{PVE, PVP};
use crate::defs::{self, Col, Def, Defs, ARMOR, WEAPON};
use crate::judge::can_make;
use crate::util::Res;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

/// One way to get something. `now` is 1 when it drops today, 0 when it can't be got, -1 when nobody has confirmed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub id: &'static str,
    pub now: i8,
    pub title: String,
    pub text: String,
}

/// The farming file, read once.
struct Farming {
    /// Gun name -> (how, needs a Cipher)
    pools: HashMap<&'static str, Vec<(&'static str, bool)>>,
    /// Gun name -> (how, what to call the source), from players' lists.
    community: HashMap<&'static str, Vec<(&'static str, &'static str)>>,
    /// Guns whose note from Bungie is out of date or wrong, going by those lists.
    stale: HashSet<&'static str>,
    /// Versions sold in the Tower's archive.
    legacy: HashSet<u32>,
    xur: HashMap<u32, &'static str>,
    sets: HashMap<u32, Vec<&'static str>>,
    how: HashMap<&'static str, (i8, &'static str, &'static str)>,
    rules: Vec<(&'static str, &'static str)>,
    /// Item -> (how, what to call the source)
    tags: HashMap<u32, (&'static str, &'static str)>,
    seasons: HashMap<String, u32>,
}

fn farming() -> &'static Farming {
    static F: OnceLock<Farming> = OnceLock::new();
    F.get_or_init(|| {
        let (mut pools, mut xur, mut sets, mut how, mut rules) = (HashMap::<_, Vec<_>>::new(), HashMap::new(), HashMap::<_, Vec<_>>::new(), HashMap::new(), vec![]);
        let mut community = HashMap::<_, Vec<_>>::new();
        let (mut stale, mut legacy) = (HashSet::new(), HashSet::new());
        let mut named = HashMap::new();
        let mut part = "";
        for l in include_str!("../assets/farm.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            match part {
                _ if l.starts_with('[') => part = l,
                "[pools]" => {
                    let (id, l) = l.split_once(": ").expect("a pool");
                    for n in l.split("; ") {
                        pools.entry(n.trim_end_matches('*')).or_default().push((id, n.ends_with('*')));
                    }
                }
                "[community]" => {
                    // A source can have a colon of its own, so the names start after the last one.
                    let (id, l) = l.rsplit_once(": ").expect("a list");
                    if id.starts_with('=') || id.is_empty() {
                        stale.extend(l.split("; "));
                    }
                    let id = id.trim_start_matches('=');
                    for n in l.split("; ").filter(|_| !id.is_empty()) {
                        community.entry(n).or_default().push(id.split_once('|').unwrap_or((id, "")));
                    }
                }
                "[legacy]" => legacy.extend(l.split(' ').filter_map(|h| u32::from_str_radix(h, 36).ok())),
                "[xur]" => xur.extend(l.split(' ').filter_map(|x| x.split_once('=')).filter_map(|(h, c)| Some((u32::from_str_radix(h, 36).ok()?, c)))),
                "[sets]" => {
                    let (id, l) = l.split_once(": ").expect("a set list");
                    for h in l.split(' ').filter_map(|h| h.parse::<u32>().ok()) {
                        sets.entry(h).or_default().push(id);
                    }
                }
                "[how]" => {
                    let mut p = l.splitn(4, '|');
                    let (id, now, title, text) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
                    how.insert(id, (match now { "1" => 1, "0" => 0, _ => -1 }, title, text));
                }
                "[match]" => rules.push(l.rsplit_once('=').expect("a rule")),
                _ => {
                    let (t, h) = l.split_once('=').expect("a tag");
                    named.insert(t, h.split_once(':').unwrap_or((h, "")));
                }
            }
        }
        let mut tags = HashMap::new();
        for l in include_str!("../assets/sources.txt").lines() {
            let mut p = l.split(' ');
            let Some(t) = p.next().and_then(|t| named.get(t)) else { continue };
            for h in p.filter_map(|h| h.parse::<u32>().ok()) {
                tags.entry(h).or_insert(*t);
            }
        }
        Farming { pools, community, stale, legacy, xur, sets, how, rules, tags, seasons: serde_json::from_str(include_str!("../assets/seasons.json")).unwrap_or_default() }
    })
}

fn way(id: &str, s: &str) -> Way {
    let (id, (now, title, text)) = farming().how.get_key_value(id).map(|(k, v)| (*k, *v)).unwrap_or(("bungie", farming().how["bungie"]));
    Way { id, now, title: title.replace("{s}", s), text: text.replace("{n}", s).replace("{s}", s) }
}

/// Bungie's own line about where something comes from, without the parts that say nothing.
fn told(d: &Defs, h: u32) -> Option<&str> {
    let s = d.sources.get(&h)?;
    let s = s.strip_prefix("Source: ").unwrap_or(s).trim();
    (!s.is_empty() && !s.starts_with("Random Perks")).then_some(s)
}
fn by_source(s: &str) -> Way {
    let id = farming().rules.iter().find(|r| s.contains(r.0)).map_or("bungie", |r| r.1);
    way(id, s.trim_end_matches('.'))
}

fn season(i: &Def) -> u32 {
    let f = i.mark.rsplit('/').next().unwrap_or("");
    farming().seasons.get(f.split('.').next().unwrap_or("")).copied().unwrap_or(0)
}

fn uniq(l: &mut Vec<Way>) {
    let mut seen = HashSet::new();
    l.retain(|w| seen.insert(w.title.clone()));
    // What works today comes first, and drops come before vendors, in the order they were found.
    l.sort_by_key(|w| -w.now.max(if w.now == 0 { -2 } else { w.now }));
}

/// How to get a gun. `hashes` are its twins, such as the Holofoil copy.
fn gun_ways(d: &Defs, name: &str, hashes: &[u32], newest: bool, exotic: bool) -> Vec<Way> {
    let f = farming();
    let mut l = vec![];
    if newest {
        for (id, cipher) in f.pools.get(name).into_iter().flatten() {
            let key = format!("{id}*");
            if *cipher && *id == "shaxx" {
                l.push(way("comp", ""));
            }
            l.push(way(if *cipher && f.how.contains_key(key.as_str()) { &key } else { id }, ""));
        }
    }
    if let Some(c) = hashes.iter().find_map(|h| f.xur.get(h)) {
        l.push(way("xur", c));
    }
    if hashes.iter().any(|h| f.legacy.contains(h)) {
        l.push(way("legacy", ""));
    }
    let players: Vec<Way> = f.community.get(name).into_iter().flatten().filter(|_| newest).map(|c| way(c.0, c.1)).collect();
    if players.iter().any(|w| w.now == -1) && l.is_empty() {
        return players;
    }
    l.extend(players);
    let said: Vec<Way> = hashes.iter().filter(|_| !(newest && f.stale.contains(name))).filter_map(|h| told(d, *h)).map(by_source).collect();
    let said = if said.is_empty() && l.is_empty() { hashes.iter().filter_map(|h| f.tags.get(h)).map(|t| way(t.0, t.1)).collect() } else { said };
    // The current menus and lists are newer than the source line, so an old "rank-up packages" note only confuses. The
    // yearly events don't run anymore, so a note that only names one proves nothing.
    let said = said.into_iter().map(|w| if w.id == "events" && l.is_empty() { way("maybe", "") } else { w });
    let said: Vec<Way> = said.filter(|w| w.now == 1 || l.is_empty()).filter(|w| newest || w.now != 1 || matches!(w.id, "archive" | "engram" | "quest")).collect();
    l.extend(said);
    if !newest && l.iter().all(|w| w.now != 1) {
        l = vec![way("older", "")];
    }
    if l.is_empty() {
        l.push(way("none", ""));
    }
    // Bungie's note names something that isn't in any current list: the content is gone.
    for w in l.iter_mut().filter(|w| w.id == "bungie" && !exotic) {
        *w = way("gone", &w.title);
    }
    uniq(&mut l);
    l
}

pub struct Gun {
    pub hash: u32,
    /// Every version with the same perks, this one first.
    pub twins: Vec<u32>,
    pub season: u32,
    pub newest: bool,
    pub frame: u32,
    /// What each column can roll, by canonical perk.
    pub cols: Vec<(Col, Vec<u32>)>,
    pub ways: Vec<Way>,
}
pub struct Set {
    pub id: String,
    pub name: String,
    /// 3 for a set, which has all classes.
    pub class: u8,
    pub exotic: bool,
    pub icon: String,
    pub mark: String,
    pub ty: String,
    /// (pieces needed, name, what it does)
    pub perks: Vec<(u8, String, String)>,
    pub names: Vec<String>,
    pub season: u32,
    pub ways: Vec<Way>,
}
#[derive(Default)]
pub struct Look {
    pub guns: Vec<Gun>,
    pub sets: Vec<Set>,
    at: HashMap<u32, usize>,
    /// Tested numbers by canonical perk. They may be filed under its normal or its enhanced copy.
    clarity: HashMap<u32, String>,
    /// The page's list, ready to send.
    pub list: String,
}

fn state(w: &[Way]) -> i8 {
    if w.iter().any(|w| w.now == 1) { 1 } else if w.iter().any(|w| w.now == -1) { -1 } else { 0 }
}

/// Guns from yearly events have a stamp without a season. Bungie numbers items in the order they're added, so the closest
/// gun with a known season has the same one.
struct Seasons(Vec<(u32, u32)>);
impl Seasons {
    fn new(d: &Defs) -> Seasons {
        let mut l: Vec<_> = d.items.values().filter(|i| i.kind == WEAPON && i.index > 0).map(|i| (i.index, season(i))).filter(|s| s.1 > 0).collect();
        l.sort();
        Seasons(l)
    }
    fn of(&self, i: &Def) -> u32 {
        let s = season(i);
        if s > 0 || i.index == 0 {
            return s;
        }
        let n = self.0.partition_point(|x| x.0 < i.index);
        [n.checked_sub(1), Some(n)].into_iter().flatten().filter_map(|n| self.0.get(n)).min_by_key(|x| x.0.abs_diff(i.index)).map_or(0, |x| x.1)
    }
}

/// The game fills some columns with an "Empty Traits Socket", which isn't a perk.
pub fn real_perk(d: &Defs, h: u32) -> bool {
    let n = d.name(h);
    n != "?" && !(n.starts_with("Empty ") && n.ends_with("Socket"))
}

/// What a gun can roll, in the game's order.
fn columns(d: &Defs, i: &Def) -> (u32, Vec<(Col, Vec<u32>)>) {
    let (mut frame, mut l) = (0, vec![]);
    for s in &i.sockets {
        let set = d.plug_sets.get(&s.random).or_else(|| d.plug_sets.get(&s.reuse)).filter(|l| !l.is_empty());
        let kind = set.and_then(|l| l.first()).map_or(d.col(s.init), |f| d.col(f.0));
        if kind == Col::Frame {
            if frame == 0 {
                frame = if s.init != 0 { s.init } else { set.and_then(|l| l.first()).map_or(0, |f| f.0) };
            }
            continue;
        }
        if !matches!(kind, Col::Barrel | Col::Mag | Col::Stock | Col::Grip | Col::Trait | Col::Origin) {
            continue;
        }
        let pick = |all: bool| -> Vec<u32> {
            let mut seen = HashSet::new();
            set.into_iter().flatten().filter(|q| all || q.1).map(|q| d.canon(q.0)).filter(|h| real_perk(d, *h) && seen.insert(*h)).collect()
        };
        let mut o = pick(false);
        if o.is_empty() {
            o = pick(true);
        }
        if o.is_empty() && real_perk(d, s.init) {
            o.push(d.canon(s.init));
        }
        if !o.is_empty() {
            l.push((kind, o));
        }
    }
    (frame, l)
}

pub fn build(x: &Data) -> Look {
    let d = &x.defs;
    let used = |h: u32| [PVE, PVP].iter().filter_map(|m| x.comm.pop[*m].get(&h)).map(|p| p.copies).max().unwrap_or(0);
    type Version<'a> = (&'a Def, u32, Vec<(Col, Vec<u32>)>);
    let mut names: BTreeMap<&str, Vec<Version>> = BTreeMap::new();
    for i in d.items.values().filter(|i| i.kind == WEAPON && i.tier >= 5 && !i.sockets.is_empty() && !i.name.is_empty()) {
        let (frame, cols) = columns(d, i);
        names.entry(&i.name).or_default().push((i, frame, cols));
    }
    let mut look = Look { clarity: x.comm.clarity.iter().map(|(h, t)| (d.canon(*h), t.clone())).collect(), ..Default::default() };
    let seasons = Seasons::new(d);
    for (name, mut v) in names {
        // The game's data has empty copies of many guns. Without a choice of traits it's one of those, unless every
        // copy is like that: then it's an old gun with a fixed roll.
        let real = |x: &Version| x.0.tier == 6 || x.2.iter().any(|c| c.0 == Col::Trait && c.1.len() > 1);
        if v.iter().any(real) {
            v.retain(real);
        } else {
            v.retain(|x| x.2.iter().any(|c| c.0 == Col::Trait));
        }
        // The copy people use stands for its twins.
        v.sort_by_key(|(i, ..)| (std::cmp::Reverse(used(i.hash)), told(d, i.hash).is_none(), i.hash));
        let top = v.iter().map(|x| seasons.of(x.0)).max().unwrap_or(0);
        let mut groups: Vec<Gun> = vec![];
        let mut keys: Vec<Vec<Vec<u32>>> = vec![];
        for (i, frame, cols) in v {
            let mut key: Vec<Vec<u32>> = cols.iter().filter(|c| c.0 == Col::Trait).map(|c| { let mut o = c.1.clone(); o.sort(); o }).collect();
            key.push(vec![d.canon(frame), i.dmg as u32]);
            let s = seasons.of(i);
            // An Exotic is one gun, however many entries the game has for it.
            if let Some(n) = keys.iter().position(|k| *k == key).or((i.tier == 6 && !groups.is_empty()).then_some(0)) {
                groups[n].twins.push(i.hash);
                groups[n].season = groups[n].season.max(s);
                continue;
            }
            keys.push(key);
            groups.push(Gun { hash: i.hash, twins: vec![i.hash], season: s, newest: true, frame, cols, ways: vec![] });
        }
        for g in groups.iter_mut() {
            g.newest = g.season >= top;
            g.ways = gun_ways(d, name, &g.twins, g.newest, d.items[&g.hash].tier == 6);
        }
        // A raid or dungeon still drops its own version of a gun that came back somewhere else.
        let now: HashSet<String> = groups.iter().filter(|g| g.newest).flat_map(|g| g.ways.iter().map(|w| w.title.clone())).collect();
        for g in groups.iter_mut().filter(|g| g.ways[0].id == "older" && !farming().stale.contains(name)) {
            let own: Vec<Way> = g.twins.iter().filter_map(|h| told(d, *h)).map(by_source).filter(|w| matches!(w.id, "raid" | "dungeon") && !now.contains(&w.title)).collect();
            if !own.is_empty() {
                g.ways = own;
                uniq(&mut g.ways);
            }
        }
        // "A newer one drops instead" is only true when it does.
        let gone = !groups.iter().any(|g| g.newest && state(&g.ways) == 1);
        for g in groups.iter_mut().filter(|g| gone && g.ways[0].id == "older") {
            let s = g.twins.iter().find_map(|h| told(d, *h));
            g.ways = vec![s.map_or_else(|| way("dead", ""), |s| way("gone", s.trim_end_matches('.')))];
        }
        look.guns.extend(groups);
    }
    look.sets = armor(d);
    for (n, g) in look.guns.iter().enumerate() {
        look.at.extend(g.twins.iter().map(|h| (*h, n)));
    }
    look.list = page(x, &look).to_string();
    look
}

fn armor(d: &Defs) -> Vec<Set> {
    let f = farming();
    let mut sets: BTreeMap<u32, Vec<&Def>> = BTreeMap::new();
    let mut exotics: BTreeMap<(&str, u8), Vec<&Def>> = BTreeMap::new();
    for i in d.items.values().filter(|i| i.kind == ARMOR && !i.name.is_empty()) {
        if i.tier == 5 && i.set != 0 && d.sets.contains_key(&i.set) {
            sets.entry(i.set).or_default().push(i);
        } else if i.tier == 6 && !i.sockets.is_empty() {
            exotics.entry((&i.name, i.class)).or_default().push(i);
        }
    }
    let ways = |v: &[&Def], extra: &[&'static str]| {
        let mut l: Vec<Way> = extra.iter().map(|id| way(id, "")).collect();
        let mut said: Vec<&str> = v.iter().filter_map(|i| told(d, i.hash)).collect();
        said.sort();
        said.dedup();
        l.extend(said.iter().map(|s| by_source(s)).filter(|w| w.now == 1 || extra.is_empty()).collect::<Vec<_>>());
        if said.is_empty() && l.is_empty() {
            l.extend(v.iter().filter_map(|i| f.tags.get(&i.hash)).map(|t| way(t.0, t.1)));
        }
        if l.is_empty() {
            l.push(way("none", ""));
        }
        uniq(&mut l);
        l
    };
    let mut out = vec![];
    for (h, mut v) in sets {
        v.sort_by_key(|i| (i.class, defs::slot(i.bucket) != "Helmet", i.hash));
        let b = &d.sets[&h];
        let mut names: Vec<String> = v.iter().map(|i| i.name.clone()).collect();
        names.sort();
        names.dedup();
        let vendors = f.sets.get(&h).cloned().unwrap_or_default();
        out.push(Set {
            id: format!("s{h}"), name: b.name.clone(), class: 3, exotic: false, icon: v[0].icon.clone(), mark: v[0].mark.clone(), ty: "Armor set".into(),
            perks: b.perks.clone(), names, season: v.iter().map(|i| season(i)).max().unwrap_or(0), ways: ways(&v, &vendors),
        });
    }
    for ((name, class), mut v) in exotics {
        v.sort_by_key(|i| (told(d, i.hash).is_none(), i.hash));
        let own = v.iter().flat_map(|i| &i.sockets).map(|s| s.init).filter_map(|h| d.items.get(&h)).find(|p| p.cat == "intrinsics" && !p.desc.is_empty());
        out.push(Set {
            id: format!("x{}", v[0].hash), name: name.into(), class, exotic: true, icon: v[0].icon.clone(), mark: v[0].mark.clone(), ty: v[0].ty.clone(),
            perks: own.map(|p| (0, p.name.clone(), p.desc.clone())).into_iter().collect(), names: vec![], season: v.iter().map(|i| season(i)).max().unwrap_or(0), ways: ways(&v, &[]),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn letter(c: Col) -> &'static str {
    match c {
        Col::Barrel => "b",
        Col::Mag => "m",
        Col::Trait => "t",
        Col::Origin => "o",
        _ => "g",
    }
}

fn page(x: &Data, l: &Look) -> Value {
    let d = &x.defs;
    let mut perks: Vec<Value> = vec![];
    let mut at: HashMap<u32, usize> = HashMap::new();
    let mut idx = |h: u32, k: &str| *at.entry(h).or_insert_with(|| { perks.push(json!([d.name(h), d.items.get(&h).map_or("", |i| &i.icon), k, h])); perks.len() - 1 });
    let (mut froms, mut from_at): (Vec<String>, HashMap<String, usize>) = Default::default();
    let guns: Vec<Value> = l.guns.iter().map(|g| {
        let i = &d.items[&g.hash];
        // Rank, copies counted, then the pair of traits seen most and its share.
        let pop: Vec<Value> = [PVE, PVP].iter().map(|m| x.comm.pop[*m].get(&g.hash).filter(|p| !p.stale && p.copies > 0).map_or(Value::Null, |p| {
            let top = p.pairs.first().filter(|_| p.trusted);
            json!([p.rank, p.copies, top.map(|t| pct(t.1)), top.map(|t| t.0.iter().map(|h| idx(d.canon(*h), "t")).collect::<Vec<_>>())])
        })).collect();
        let from: Vec<usize> = g.ways.iter().map(|w| { let n = froms.len(); *from_at.entry(w.title.clone()).or_insert_with(|| { froms.push(w.title.clone()); n }) }).collect();
        json!({"h": g.hash, "n": i.name, "t": i.ty, "e": defs::element(i.dmg), "a": defs::ammo(i.ammo), "s": defs::slot(i.bucket), "x": i.tier == 6, "c": d.champ(i.hash, g.frame),
            "se": g.season, "u": i.icon, "w": i.mark, "f": if g.frame == 0 { "" } else { d.name(g.frame) }, "k": g.cols.iter().map(|c| letter(c.0)).collect::<String>(),
            "p": g.cols.iter().map(|c| c.1.iter().map(|h| idx(*h, letter(c.0))).collect::<Vec<_>>()).collect::<Vec<_>>(), "r": pop, "o": state(&g.ways), "y": from, "l": !g.newest, "tw": g.twins})
    }).collect();
    let sets: Vec<Value> = l.sets.iter().map(|s| json!({"h": s.id, "n": s.name, "t": s.ty, "cl": if s.class > 2 { "" } else { defs::class(s.class) }, "x": s.exotic, "se": s.season, "u": s.icon, "w": s.mark,
        "b": s.perks, "ns": s.names, "o": state(&s.ways), "ways": says(&s.ways)})).collect();
    json!({"perks": perks, "from": froms, "guns": guns, "armor": sets, "date": x.comm.pop_date})
}

fn says(w: &[Way]) -> Vec<Value> {
    w.iter().map(|w| { let (a, b) = w.text.split_once(" ~").or_else(|| w.text.strip_prefix('~').map(|t| ("", t))).unwrap_or((&w.text, "")); json!({"t": w.title, "d": a, "p": b, "now": w.now}) }).collect()
}

fn pct(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 10.0
}

/// Everything about one gun for its page.
pub fn gun(x: &Data, h: u32) -> Res<Value> {
    let l = x.look();
    let g = l.at.get(&h).map(|n| &l.guns[*n]).ok_or("That gun isn't in the game's data.")?;
    let d = &x.defs;
    let i = &d.items[&g.hash];
    let pop: Vec<_> = [PVE, PVP].iter().map(|m| x.comm.pop[*m].get(&g.hash).filter(|p| p.copies > 0)).collect();
    // The numbers for each perk on its own: how many of the counted copies have it.
    let share = |m: usize, k: Col, n: usize, h: u32| -> Option<f64> {
        let p = pop[m]?;
        let has = |l: &[(u32, f32)]| (!l.is_empty()).then(|| l.iter().find(|q| q.0 == h).map_or(0.0, |q| pct(q.1)));
        match k {
            Col::Barrel => has(&p.cols[0]),
            Col::Mag => has(&p.cols[1]),
            Col::Origin => has(&p.origin),
            Col::Trait if !p.pairs.is_empty() => Some(pct(p.pairs.iter().filter(|q| q.0.get(n) == Some(&h) || q.0.len() == 1 && q.0[0] == h).map(|q| q.1).sum())),
            _ => None,
        }
    };
    let mut traits = 0;
    let cols: Vec<Value> = g.cols.iter().map(|(k, o)| {
        let n = traits;
        traits += (*k == Col::Trait) as usize;
        let mut v: Vec<(Value, f64)> = o.iter().map(|h| {
            let s = [share(0, *k, n, *h), share(1, *k, n, *h)];
            let p = &d.items[h];
            (json!({"h": h, "n": p.name, "i": p.icon, "d": p.desc, "t": l.clarity.get(h).cloned().unwrap_or_default(), "v": s}), s.iter().flatten().fold(0.0, |a: f64, b| a.max(*b)))
        }).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0["n"].as_str().cmp(&b.0["n"].as_str())));
        let title = match k { Col::Barrel => "Barrel".into(), Col::Mag => "Magazine".into(), Col::Origin => "Origin trait".into(), Col::Trait => format!("Trait {}", n + 1), Col::Grip => "Grip".into(), _ => "Stock".to_string() };
        json!({"k": letter(*k), "t": title, "o": v.into_iter().map(|v| v.0).collect::<Vec<_>>()})
    }).collect();
    let modes: Vec<Value> = [PVE, PVP].iter().zip(&pop).map(|(m, p)| {
        let (mw, light) = x.comm.masterworks(g.hash, *m);
        json!({"rank": p.map(|p| p.rank), "of": p.map(|p| p.of), "copies": p.map(|p| p.copies), "ok": p.is_some_and(|p| p.trusted), "stale": p.is_some_and(|p| p.stale),
            "pairs": p.iter().flat_map(|p| p.pairs.iter().take(5)).map(|(t, s)| json!([t.iter().map(|h| d.name(*h)).collect::<Vec<_>>(), pct(*s)])).collect::<Vec<_>>(),
            "mw": mw.iter().take(3).map(|(n, s)| json!([n, light.then(|| pct(*s))])).collect::<Vec<_>>()})
    }).collect();
    let stats: Vec<Value> = i.stats.iter().filter_map(|(h, v)| Some(json!([d.stats.get(h)?, v]))).collect();
    let f = d.items.get(&g.frame);
    Ok(json!({"h": g.hash, "all": g.twins, "cols": cols, "modes": modes, "ways": says(&g.ways), "stats": stats, "date": x.comm.pop_date,
        "frame": f.map(|f| json!({"n": f.name, "i": f.icon, "d": f.desc, "t": l.clarity.get(&d.canon(g.frame)).cloned().unwrap_or_default()}))}))
}

/// What a perk does, in the game's words and in tested numbers.
pub fn perk(x: &Data, h: u32) -> Res<Value> {
    let p = x.defs.items.get(&h).filter(|p| !p.cat.is_empty()).ok_or("That perk isn't in the game's data.")?;
    Ok(json!({"h": h, "n": p.name, "i": p.icon, "d": p.desc, "t": x.look().clarity.get(&x.defs.canon(h))}))
}

/// Claude's search. Every filter given must fit.
pub fn search(x: &Data, a: &Value) -> Res<String> {
    let d = &x.defs;
    let l = x.look();
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_lowercase();
    let has = |w: &str, v: &str| w.is_empty() || v.to_lowercase().contains(w);
    let any = a["include_unobtainable"].as_bool().unwrap_or(false);
    let most = a["limit"].as_u64().unwrap_or(15).clamp(1, 40) as usize;
    let text = s("text");
    if s("kind") == "armor" {
        let v: Vec<&Set> = l.sets.iter().filter(|e| any || state(&e.ways) != 0)
            .filter(|e| has(&s("class"), if e.class > 2 { "titan hunter warlock" } else { defs::class(e.class) }))
            .filter(|e| text.is_empty() || std::iter::once(&e.name).chain(&e.names).chain(e.perks.iter().flat_map(|p| [&p.1, &p.2])).any(|t| has(&text, t))).collect();
        let mut o = format!("{} found.\n", v.len());
        for e in v.iter().take(most) {
            o += &format!("{} ({}{})\n", e.name, if e.exotic { "Exotic " } else { "" }, e.ty);
            for p in &e.perks {
                o += &format!("  {}{}: {}\n", if p.0 > 0 { format!("{} pieces, ", p.0) } else { String::new() }, p.1, p.2.replace('\n', " "));
            }
            o += &lines(&e.ways);
        }
        return Ok(o);
    }
    let mut want = vec![];
    for n in a["perks"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
        want.push(d.perk_by_name(n).ok_or_else(|| format!("There's no gun perk called \"{n}\"."))?);
    }
    let m = if s("mode") == "pvp" { PVP } else { PVE };
    let rank = |g: &Gun| x.comm.pop[m].get(&g.hash).filter(|p| !p.stale && p.copies > 0).map_or(u32::MAX, |p| p.rank);
    let mut v: Vec<&Gun> = l.guns.iter().filter(|g| any || state(&g.ways) != 0).filter(|g| {
        let i = &d.items[&g.hash];
        has(&s("type"), &i.ty) && has(&s("element"), defs::element(i.dmg)) && has(&s("ammo"), defs::ammo(i.ammo)) && has(&s("champion"), d.champ(i.hash, g.frame)) && has(&s("frame"), d.name(g.frame))
            && (text.is_empty() || has(&text, &i.name) || g.ways.iter().any(|w| has(&text, &w.title)))
            && can_make(&want, &g.cols.iter().map(|c| c.1.clone()).collect::<Vec<_>>())
    }).collect();
    v.sort_by_key(|g| (rank(g), &d.items[&g.hash].name));
    let mut o = format!("{} guns found, most used in {} first.\n", v.len(), if m == PVP { "PvP" } else { "PvE" });
    for g in v.iter().take(most) {
        let i = &d.items[&g.hash];
        let r = rank(g);
        o += &format!("{}{} - {} {}, {}, {} ammo{}\n", if r == u32::MAX { String::new() } else { format!("#{r} ") }, i.name, defs::element(i.dmg), i.ty, d.name(g.frame), defs::ammo(i.ammo).to_lowercase(), match d.champ(i.hash, g.frame) { "" => String::new(), c => format!(", stops {c}") });
        if let Some(p) = x.comm.pop[m].get(&g.hash).and_then(|p| p.pairs.iter().filter(|q| want.iter().all(|w| d.col(*w) != Col::Trait || q.0.contains(w))).max_by(|a, b| a.1.total_cmp(&b.1))) {
            o += &format!("  Most used{}: {} {:.0}%\n", if want.is_empty() { "" } else { " with that" }, p.0.iter().map(|h| d.name(*h)).collect::<Vec<_>>().join(" + "), p.1 * 100.0);
        }
        o += &lines(&g.ways);
    }
    Ok(o)
}
fn lines(w: &[Way]) -> String {
    w.iter().map(|w| format!("  Get it: {}{}. {}\n", w.title, match w.now { 1 => "", 0 if !w.title.starts_with("Sunset") => " (sunset)", 0 => "", _ if w.id == "none" => "", _ => " (not confirmed)" }, w.text.replace('~', "Players report: "))).collect()
}
/// How to get a gun, for Claude's `weapon`.
pub fn how(x: &Data, h: u32) -> String {
    let l = x.look();
    l.at.get(&h).map(|n| lines(&l.guns[*n].ways)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_farming_file_is_whole() {
        let f = farming();
        assert!(f.pools.len() > 200 && f.xur.len() > 90 && f.sets.len() > 15 && f.tags.len() > 1500 && f.seasons.len() > 25, "{} {} {} {} {}", f.pools.len(), f.xur.len(), f.sets.len(), f.tags.len(), f.seasons.len());
        let ids = f.pools.values().flatten().map(|p| p.0).chain(f.sets.values().flatten().copied()).chain(f.rules.iter().map(|r| r.1)).chain(f.tags.values().map(|t| t.0)).chain(f.community.values().flatten().map(|t| t.0));
        for id in ids {
            assert!(f.how.contains_key(id), "no instructions for {id}");
        }
        assert!(f.how.values().all(|h| !h.2.is_empty()));
        assert_eq!(f.pools["Rose"], [("shaxx", true)]);
        assert_eq!(f.pools["Whatchamacallit"], [("pinn", false), ("zavala", true)]);
    }
    #[test]
    fn source_lines_find_their_instructions() {
        for (s, id, now) in [
            ("\"Vault of Glass\" Raid", "raid", 1), ("Last Wish raid.", "raid", 1), ("Leviathan raid.", "gone", 0), ("The Derelict Leviathan", "haunted", 1), ("Vesper's Host", "dungeon", 1),
            ("Dungeon \"Duality\"", "dungeon", 1), ("Season of the Risen", "risen", 1), ("Episode: Echoes Activities", "echoes", 1), ("Guardian Games 2025", "events", 1), ("Exploring the Moon", "moon", 1),
            ("Complete activities and earn rank-up packages on Saturn's Moon, Titan.", "gone", 0), ("Complete Gambit Prime matches and increase your rank.", "gone", 0), ("Earn rank-up packages from Lakshmi-2.", "gone", 0),
            ("Season Pass Reward", "bungie", -1), ("Complete Crucible matches and earn rank-up packages from Lord Shaxx.", "gone", 0), ("Xûr's Treasure Hoard in Eternity", "dares", 1), ("Exotic engrams; extremely rare world drops.", "engram", 1),
        ] {
            let w = by_source(s);
            assert_eq!((w.id, w.now), (id, now), "{s}");
        }
        assert_eq!(by_source("\"Vault of Glass\" Raid").title, "\"Vault of Glass\" Raid");
        let of = |n: &str| gun_ways(&Defs::default(), n, &[1], true, false).iter().map(|w| (w.id, w.now)).collect::<Vec<_>>();
        assert_eq!((of("Subzero Salvo"), of("Cull's Shadow"), of("Zephyr"), of("Avalanche")), (vec![("europa", 1)], vec![("oblation", 1)], vec![("events", 1)], vec![("maybe", -1)]));
        // Every one of these was wrong once, or is easy to get wrong. The notes are Bungie's own.
        let mut d = Defs::default();
        for (n, note, exotic, id, title) in [
            ("Gjallarhorn", "\"And Out Fly the Wolves\" Quest", true, "dquest", "\"Grasp of Avarice\" Dungeon"), ("Forerunner", "\"Magnum Opus\" Quest", true, "quest", "Quest from Xûr"),
            ("Unsworn", "Guardian Games 2025", false, "dungeon", "Sundered Doctrine"), ("Hawkmoon", "Acquired from Xûr", true, "xurs", ""), ("Heir Apparent", "Guardian Games", true, "tenet", ""),
            ("Osteo Striga", "\"Vox Obscura\" Exotic Quest", true, "quest", "The Witch Queen campaign"), ("Dead Man's Tale", "\"Presage\" Exotic Quest", true, "mission", "Presage mission"), ("Revision Zero", "\"Operation Seraph's Shield\" Mission", true, "mission", "Operation: Seraph's Shield mission"),
            ("Retrofit Escapade", "Season Pass Reward", false, "seraph", ""), ("Piece of Mind", "Season Pass Reward", false, "risen", ""), ("Firefright", "Season Pass Reward", false, "haunted", ""), ("Scalar Potential", "Season Pass Reward", false, "wish", ""),
            ("Duty Bound (Adept)", "Season of the Risen Nightfall Grandmaster", false, "gone", ""), ("Hung Jury SR4 (Adept)", "Season of the Seraph Grandmaster Nightfall", false, "gone", ""), ("Hoosegow", "\"Prophecy\" Dungeon", false, "xurs", ""),
            ("Judgment", "\"Prophecy\" Dungeon", false, "dungeon", ""), ("IKELOS_SG_v1.0.2", "\"Prophecy\" Dungeon", false, "dead", ""), ("Forensic Nightmare", "\"Chief Investigator\" Triumph", false, "throne", ""), ("Whisper of the Worm", "Exotic Archive at the Tower", true, "mission", ""),
            ("Ace of Spades", "Exotic Archive at the Tower", true, "archive", ""), ("Sunshot", "Exotic engrams; extremely rare world drops.", true, "engram", ""), ("Heartshadow", "Dungeon \"Duality\"", true, "dungeon", ""), ("Vex Mythoclast", "\"Vault of Glass\" Raid", true, "raid", ""), ("Khvostov 7G-0X", "Exploring the Pale Heart", true, "quest", ""),
            ("Someday", "Exploring the Pale Heart", false, "ghost", ""), ("Raconteur", "Season of Defiance", false, "defiance", ""), ("Disparity", "Season of the Seraph Activities", false, "seraph", ""), ("Royal Entry", "Complete strikes and earn rank-up packages from Commander Zavala.", false, "legacyz", ""),
            ("New Exotic", "Something new", true, "bungie", "Something new"), ("Bad Reputation", "Open Legendary engrams and earn faction rank-up packages.", false, "gone", ""),
        ] {
            d.sources.insert(7, format!("Source: {note}"));
            let w = gun_ways(&d, n, &[7], true, exotic);
            assert_eq!(w[0].id, id, "{n}: {w:?}");
            assert!(title.is_empty() || w[0].title == title, "{n}: {w:?}");
        }
        let sold = u32::from_str_radix("atqj8o", 36).unwrap();
        assert_eq!((gun_ways(&d, "Revoker", &[sold], true, false)[0].id, gun_ways(&d, "Luna's Howl", &[u32::from_str_radix("2job9g", 36).unwrap()], false, false)[0].id), ("legacy", "legacy"));
        d.sources.insert(1, "Source: Complete Nightfall strike \"Lake of Shadows.\"".into());
        d.sources.insert(2, "Source: Something nobody has heard of".into());
        d.sources.insert(3, "Source: \"Vault of Glass\" Raid".into());
        let of = |n: &str, h: u32| gun_ways(&d, n, &[h], true, false).remove(0);
        assert_eq!((of("X", 1).now, of("X", 2).now, of("X", 2).title.as_str()), (0, 0, "Sunset"));
        assert!(of("X", 2).text.contains("It came from: Something nobody has heard of. No"));
        assert_eq!(of("Found Verdict", 3).title, "\"Vault of Glass\" Raid");
        assert!(way("xur", "17").text.contains("17 Strange Coins"));
    }
    #[test]
    fn versions_twins_and_empty_copies() {
        let mut d = Defs::default();
        for (h, n, c) in [(1, "Alpha", "frames"), (2, "Beta", "frames"), (3, "Gamma", "frames"), (9, "Adaptive Frame", "intrinsics")] {
            d.items.insert(h, Def { hash: h, name: n.into(), cat: c.into(), ..Default::default() });
        }
        d.plug_sets.insert(50, vec![(1, true), (2, true)]);
        d.plug_sets.insert(51, vec![(2, true), (3, true), (1, false)]);
        let s28 = farming().seasons.iter().find(|s| *s.1 == 28).unwrap().0.clone();
        let s5 = farming().seasons.iter().find(|s| *s.1 == 5).unwrap().0.clone();
        let mut gun = |h: u32, name: &str, index: u32, mark: &str, sets: &[u32]| {
            let sockets = sets.iter().map(|r| crate::defs::Socket { random: *r, ..Default::default() }).collect();
            d.items.insert(h, Def { hash: h, name: name.into(), index, kind: WEAPON, tier: 5, mark: format!("/x/{mark}.png"), sockets, ..Default::default() });
        };
        gun(100, "Rose", 500, &s5, &[50, 51]);
        gun(101, "Rose", 9000, &s28, &[51, 50]);
        gun(102, "Rose", 9001, &s28, &[51, 50]);
        gun(103, "Rose", 9002, &s28, &[]);
        gun(110, "Zephyr", 510, "event", &[50, 51]);
        gun(111, "Zephyr", 8990, "event", &[51, 51]);
        gun(140, "Succession", 530, &s5, &[50, 51]);
        gun(141, "Succession", 9200, &s28, &[51, 50]);
        gun(130, "Lost", 520, &s5, &[50, 51]);
        gun(131, "Lost", 9100, &s28, &[51, 50]);
        gun(120, "Old Faithful", 1, &s5, &[60]);
        d.sources.insert(140, "Source: \"Deep Stone Crypt\" Raid".into());
        d.sources.insert(131, "Source: Grandmaster Nightfall".into());
        d.items.insert(4, Def { hash: 4, name: "Empty Traits Socket".into(), cat: "frames".into(), ..Default::default() });
        d.plug_sets.get_mut(&51).unwrap().push((4, true));
        d.plug_sets.insert(60, vec![(1, true)]);
        d.index();
        let x = Data::new(d, Default::default());
        let l = x.look();
        let of = |n: &str| l.guns.iter().filter(|g| x.defs.name(g.hash) == n).map(|g| (g.hash, g.twins.len(), g.season, g.newest)).collect::<Vec<_>>();
        assert_eq!(of("Rose"), [(100, 1, 5, false), (101, 2, 28, true)], "two versions, the reissue's twin folded in, the empty copy gone");
        assert_eq!(of("Zephyr"), [(110, 1, 5, false), (111, 1, 28, true)], "event guns are dated by their neighbors");
        assert_eq!(of("Old Faithful"), [(120, 1, 5, true)], "a fixed roll stays");
        let rose = |h| &l.guns[l.at[&h]];
        assert_eq!(rose(102).ways.iter().map(|w| w.id).collect::<Vec<_>>(), ["comp", "shaxx*"]);
        assert_eq!(rose(100).ways[0].id, "older", "an old version doesn't borrow the new one's source");
        assert_eq!((l.guns[l.at[&140]].ways[0].title.as_str(), l.guns[l.at[&141]].ways[0].id), ("\"Deep Stone Crypt\" Raid", "ons"), "the raid still drops its own version");
        assert_eq!(l.guns[l.at[&131]].ways[0].id, "gone", "both versions are gone, so there's no newer one to point at");
        assert_eq!(l.guns[l.at[&130]].ways[0].id, "dead");
        assert_eq!(rose(101).cols[0].1, [2, 3], "a perk that can't roll anymore isn't offered");
        let find = |p: &[&str]| search(&x, &json!({"perks": p, "text": "rose", "include_unobtainable": true})).unwrap();
        assert!(find(&["Gamma", "Alpha"]).starts_with("2 guns") && find(&["Beta"]).starts_with("2 guns"));
        assert!(search(&x, &json!({"perks": ["Gamma", "Gamma"], "text": "rose"})).unwrap().starts_with("0 guns"), "one column can't hold two perks");
        assert!(search(&x, &json!({"perks": ["Nope"]})).unwrap_err().contains("Nope"));
    }
    /// Prints what each note becomes, to read through: `cargo test every_note -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn every_note() {
        for l in std::fs::read_to_string("fixtures/notes.txt").unwrap().lines() {
            let w = by_source(l);
            println!("{:>2} {:<10} {l}", w.now, w.id);
        }
    }
}
