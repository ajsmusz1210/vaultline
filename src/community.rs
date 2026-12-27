//! God rolls (48klocs/voltron), perk popularity (devinamar) and tested perk numbers (Clarity).
use crate::defs::{Col, Defs, WEAPON};
use crate::http::Http;
use crate::util::{clip, now, write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::path::Path;

pub const PVE: usize = 0;
pub const PVP: usize = 1;
pub const MODES: [&str; 2] = ["PvE", "PvP"];

#[derive(Clone, Debug)]
pub struct GodRoll {
    pub traits: Vec<u32>,
    pub barrels: Vec<u32>,
    pub mags: Vec<u32>,
    pub modes: [bool; 2],
    pub god: bool,
    pub note: u32,
    /// Only used where there's nothing better: written only for the input the player doesn't use, or it doesn't say whether it's for PvE or PvP.
    pub weak: bool,
}

/// What players run on one gun in one mode, straight from the usage database.
#[derive(Clone, Debug, Default)]
pub struct Pop {
    pub rank: u32,
    pub of: u32,
    pub copies: u32,
    /// The database's own grade for these numbers is high or medium, and the gun was used in the last 30 days.
    pub trusted: bool,
    pub stale: bool,
    /// Trait pairs, first trait first.
    pub pairs: Vec<(Vec<u32>, f32)>,
    /// Barrels and magazines.
    pub cols: [Vec<(u32, f32)>; 2],
    /// Origin traits, where the gun has a choice of them.
    pub origin: Vec<(u32, f32)>,
}

#[derive(Default)]
pub struct Community {
    pub rolls: HashMap<u32, Vec<GodRoll>>,
    pub notes: Vec<String>,
    pub pop: [HashMap<u32, Pop>; 2],
    pub clarity: HashMap<u32, String>,
    pub pop_date: String,
    /// How popular each masterwork is on the guns the player owns, from light.gg, most popular first. Filled in while running.
    pub light: std::sync::RwLock<HashMap<u32, Vec<(&'static str, f32)>>>,
    /// Other versions of the same gun that have curated rolls.
    pub kin: HashMap<u32, Vec<u32>>,
    /// The masterworks curators ask for on each gun, most wanted first, for [PvE, PvP].
    pub input: Input,
    pub want: HashMap<u32, [Vec<&'static str>; 2]>,
    /// Perk names in the usage numbers that match no perk, and listed perks that aren't read, with how often. For `audit`.
    pub unread: std::collections::BTreeSet<String>,
    pub odd: std::collections::BTreeMap<u32, u32>,
    /// How often each was asked for.
    pub asked: HashMap<u32, [HashMap<&'static str, u32>; 2]>,
}

/// Masterwork stats as writers and the game name them, longest first.
const STATS: [(&str, &str); 18] = [
    ("shield duration", "Shield Duration"),
    ("projectile speed", "Velocity"),
    ("blast radius", "Blast Radius"),
    ("reload speed", "Reload Speed"),
    ("charge time", "Charge Time"),
    ("charge rate", "Charge Rate"),
    ("draw time", "Draw Time"),
    ("persistence", "Persistence"),
    ("stability", "Stability"),
    ("handling", "Handling"),
    ("accuracy", "Accuracy"),
    ("velocity", "Velocity"),
    ("magazine", "Magazine"),
    ("cooling", "Cooling"),
    ("reload", "Reload Speed"),
    ("impact", "Impact"),
    ("range", "Range"),
    ("heat", "Cooling"),
];
/// The stat at the start of `s`, and how long its name is.
fn stat_at(s: &str) -> Option<(&'static str, usize)> {
    let (k, v) = STATS.iter().find(|x| s.starts_with(x.0))?;
    (!s[k.len()..].starts_with(|c: char| c.is_ascii_alphanumeric())).then_some((*v, k.len()))
}
/// The stat a gun's masterwork raises, from a plug name such as "Tier 5: Range", "Tier4 Stability" or "Masterworked Handling".
pub fn masterwork_stat(plug: &str) -> Option<&'static str> {
    let t = plug.to_lowercase();
    let t = t.strip_prefix("masterworked").or_else(|| t.strip_prefix("masterwork")).or_else(|| t.strip_prefix("tier"))?;
    stat_at(t.trim_start_matches(|c: char| c == ':' || c == ' ' || c.is_ascii_digit())).map(|x| x.0)
}
/// light.gg names a masterwork by its stat alone.
pub fn stat_named(n: &str) -> Option<&'static str> {
    stat_at(&n.trim().to_lowercase()).map(|x| x.0)
}
/// Which masterworks a curator's note asks for: "[MW: Range/Handling]", "Recommended MW: Stability or Reload."
fn wanted_in(note: &str) -> Vec<&'static str> {
    let t = note.to_lowercase();
    let mut out = vec![];
    for key in ["mw", "masterwork"] {
        for (i, _) in t.match_indices(key) {
            if t[..i].ends_with(|c: char| c.is_alphanumeric()) {
                continue;
            }
            let mut s = t[i + key.len()..].trim_start_matches([' ', ':', '-', '=']);
            s = s.strip_prefix("is ").unwrap_or(s).trim_start();
            while let Some((v, n)) = stat_at(s) {
                if !out.contains(&v) {
                    out.push(v);
                }
                s = s[n..].trim_start_matches([' ', '/', ',', '>', '&']);
                for w in ["or ", "and ", "then "] {
                    s = s.strip_prefix(w).unwrap_or(s).trim_start();
                }
            }
        }
    }
    out
}

fn modes_from(text: &str) -> ([bool; 2], bool) {
    let t = text.to_lowercase();
    (([t.contains("pve"), t.contains("pvp")]), t.contains("god"))
}

/// What the player plays on. Kept in settings.json, so every copy of the program agrees.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Input {
    #[default]
    Mouse,
    Controller,
    Both,
}
impl Input {
    pub const NAMES: [(Input, &'static str); 3] = [(Input::Mouse, "mouse"), (Input::Controller, "controller"), (Input::Both, "both")];
    pub fn name(self) -> &'static str {
        Self::NAMES.iter().find(|n| n.0 == self).map_or("mouse", |n| n.1)
    }
    pub fn read(dir: &Path) -> Input {
        let v: serde_json::Value = std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self::NAMES.iter().find(|n| v["input"] == n.1).map_or(Input::default(), |n| n.0)
    }
    pub fn save(dir: &Path, name: &str) -> Res<()> {
        if !Self::NAMES.iter().any(|n| n.1 == name) {
            return Err("Unknown setting.".into());
        }
        crate::util::write_atomic(&dir.join("settings.json"), serde_json::json!({"input": name}).to_string().as_bytes())
    }
}

/// Advice only for the input the player doesn't use.
fn other_input(raw: &str, mine: Input) -> bool {
    let tags = raw.find("tags:").map_or("", |i| &raw[i..]);
    let t = format!("{} {tags}", raw.chars().take(200).collect::<String>()).to_lowercase();
    let (pad, mouse) = (t.contains("controller"), ["m+kb", "mkb", "m&kb", "mnk", "mouse", "keyboard"].iter().any(|k| t.contains(k)));
    match mine {
        Input::Mouse => pad && !mouse,
        Input::Controller => mouse && !pad,
        Input::Both => false,
    }
}

/// Notes look like `//notes: text|tags:pve,god` and apply until the next blank line.
fn note(raw: &str) -> (String, [bool; 2], bool) {
    let (body, tags) = match raw.find("tags:") {
        Some(i) => (&raw[..i], &raw[i + 5..]),
        None => (raw, ""),
    };
    let body = body.trim().trim_end_matches(['|', '(']).trim();
    let (mut m, god) = modes_from(tags);
    if m == [false; 2] {
        // Writers put it in brackets, often after a long credit line: "with @Someone (PvE / PvE-Boss / M+KB)".
        m = body.split('(').skip(1).map(|s| modes_from(s.split(')').next().unwrap_or("")).0).find(|m| *m != [false; 2]).unwrap_or_default();
    }
    if m == [false; 2] {
        let head: String = body.chars().take(160).collect();
        m = modes_from(&head).0;
    }
    if m == [false; 2] {
        // Further down, only if it's about one of them.
        m = Some(modes_from(body).0).filter(|m| *m != [true; 2]).unwrap_or_default();
    }
    (clip(body, 260), m, god)
}

/// Hashes whole numbers cheaply. Only for lookups by game hash, which are well spread already.
#[derive(Default, Clone)]
struct Quick(u64);
impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|x| self.write_u32(*x as u32));
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
type ByHash<V> = HashMap<u32, V, std::hash::BuildHasherDefault<Quick>>;

pub fn parse_rolls(mut r: impl BufRead, defs: &Defs, out: &mut Community) -> Res<usize> {
    type Key = (u32, Vec<u32>, [bool; 2], bool, bool);
    let mut seen: HashMap<Key, usize> = HashMap::new();
    let mut title = String::new();
    let mut ctx = (0u32, [false; 2], false);
    let mut n = 0;
    // One note counts once per gun, however many rolls it covers.
    let mut counted: std::collections::HashSet<(u32, u32)> = Default::default();
    let mut mw: Vec<&'static str> = vec![];
    let mut pad = false;
    out.notes = vec![String::new()];
    // The list repeats itself a lot: the same perks everywhere, and long runs that differ only in barrel and magazine.
    let mut known: ByHash<(Col, u32)> = Default::default();
    let mut last: Option<(Key, usize)> = None;
    let (mut tr, mut ba, mut ma): (Vec<u32>, Vec<u32>, Vec<u32>) = Default::default();
    let mut line = String::new();
    loop {
        line.clear();
        if r.read_line(&mut line).map_err(|e| format!("God-roll list unreadable: {e}"))? == 0 {
            break;
        }
        let l = line.trim();
        if l.is_empty() {
            let m = modes_from(&title).0;
            ctx = (0, m, false);
            mw.clear();
            pad = false;
        } else if let Some(t) = l.strip_prefix("title:") {
            title = t.to_string();
            ctx = (0, modes_from(&title).0, false);
        } else if let Some(t) = l.strip_prefix("//notes:") {
            let (b, mut m, g) = note(t);
            if m == [false; 2] {
                m = modes_from(&title).0;
            }
            out.notes.push(b);
            mw = wanted_in(t);
            pad = other_input(t, out.input);
            ctx = (out.notes.len() as u32 - 1, m, g);
        } else if let Some(t) = l.strip_prefix("dimwishlist:item=") {
            let (roll, own) = match t.split_once('#') {
                Some((a, b)) => (a, b.strip_prefix("notes:")),
                None => (t, None),
            };
            let Some((item, perks)) = roll.split_once("&perks=") else { continue };
            let Ok(item) = item.trim().parse::<u32>() else { continue };
            let mut c = ctx;
            let mut ask = mw.clone();
            let mut pad = pad;
            if let Some(t) = own {
                let (b, m, g) = note(t);
                if out.notes.last() != Some(&b) {
                    out.notes.push(b);
                }
                ask = wanted_in(t);
                pad = other_input(t, out.input);
                c = (out.notes.len() as u32 - 1, if m == [false; 2] { ctx.1 } else { m }, g);
            }
            [&mut tr, &mut ba, &mut ma].into_iter().for_each(Vec::clear);
            for h in perks.split(',').filter_map(|p| p.trim().parse::<u32>().ok()) {
                let (k, h) = *known.entry(h).or_insert_with(|| (defs.col(h), defs.canon(h)));
                match k {
                    Col::Trait => tr.push(h),
                    Col::Barrel => ba.push(h),
                    Col::Mag => ma.push(h),
                    Col::Origin | Col::Frame | Col::Stock | Col::Grip | Col::Mod | Col::Masterwork => {}
                    _ => *out.odd.entry(h).or_default() += 1,
                }
            }
            tr.sort_unstable();
            tr.dedup();
            if tr.is_empty() {
                continue;
            }
            n += 1;
            let weak = pad || c.1 == [false; 2];
            let modes = if c.1 == [false; 2] { [true; 2] } else { c.1 };
            if !weak && !ask.is_empty() && counted.insert((item, c.0)) {
                let a = out.asked.entry(item).or_default();
                for m in (0..2).filter(|m| modes[*m]) {
                    ask.iter().for_each(|s| *a[m].entry(s).or_default() += 1);
                }
            }
            let list = out.rolls.entry(item).or_default();
            let i = match &last {
                Some((k, i)) if k.0 == item && k.1 == tr && k.2 == modes && k.3 == c.2 && k.4 == weak => *i,
                _ => {
                    let key: Key = (item, tr.clone(), modes, c.2, weak);
                    let i = *seen.entry(key.clone()).or_insert_with(|| {
                        list.push(GodRoll { traits: tr.clone(), barrels: vec![], mags: vec![], modes, god: c.2, note: c.0, weak });
                        list.len() - 1
                    });
                    last = Some((key, i));
                    i
                }
            };
            let g = &mut list[i];
            for (v, add) in [(&mut g.barrels, &ba), (&mut g.mags, &ma)] {
                for h in add.iter().copied() {
                    if !v.contains(&h) {
                        v.push(h);
                    }
                }
            }
        }
    }
    Ok(n)
}

#[derive(Deserialize)]
struct PFile {
    schema_version: u32,
    #[serde(default)]
    generated_at: String,
    pve: Vec<PWeapon>,
    pvp: Vec<PWeapon>,
}
#[derive(Deserialize)]
struct PWeapon {
    #[serde(default)]
    item_hashes: Vec<u32>,
    item_hash: u32,
    rank: u32,
    #[serde(default)]
    players: u32,
    #[serde(default)]
    stale: bool,
    #[serde(default)]
    columns: Vec<PCol>,
}
#[derive(Deserialize)]
struct PCol {
    kind: String,
    #[serde(default)]
    confidence: String,
    #[serde(default)]
    perks: Vec<PPerk>,
}
#[derive(Deserialize)]
struct PPerk {
    perk: String,
    share: f32,
}

pub fn parse_pop(r: impl Read, defs: &Defs, out: &mut Community) -> Res<()> {
    let f: PFile = serde_json::from_reader(r).map_err(|e| format!("Popularity data unreadable: {e}"))?;
    if f.schema_version != 1 {
        return Err(format!("The popularity data changed format (version {})", f.schema_version));
    }
    out.pop_date = f.generated_at.chars().take(10).collect();
    for (m, list) in [(PVE, f.pve), (PVP, f.pvp)] {
        let of = list.len() as u32;
        for w in list {
            for n in w.columns.iter().flat_map(|c| &c.perks).flat_map(|x| x.perk.split(" + ")).filter(|n| defs.perk_by_name(n).is_none()) {
                out.unread.insert(n.to_string());
            }
            let mut p = Pop { rank: w.rank, of, copies: w.players, stale: w.stale, ..Default::default() };
            for c in w.columns {
                if c.kind == "traits" {
                    p.trusted = !w.stale && matches!(c.confidence.as_str(), "high" | "medium");
                    p.pairs = c
                        .perks
                        .iter()
                        .filter_map(|x| Some((x.perk.split(" + ").map(|n| defs.perk_by_name(n)).collect::<Option<Vec<_>>>()?, x.share)))
                        .collect();
                } else if c.kind == "origin" {
                    p.origin = c.perks.iter().filter_map(|x| Some((defs.perk_by_name(&x.perk)?, x.share))).collect();
                } else if let Some(n) = ["barrel", "magazine"].iter().position(|k| *k == c.kind) {
                    p.cols[n] = c.perks.iter().filter_map(|x| Some((defs.perk_by_name(&x.perk)?, x.share))).collect();
                }
            }
            for h in w.item_hashes.iter().chain([&w.item_hash]) {
                out.pop[m].insert(*h, p.clone());
            }
        }
    }
    Ok(())
}

pub fn parse_clarity(r: impl Read, out: &mut Community) -> Res<()> {
    let v: HashMap<String, serde_json::Value> = serde_json::from_reader(r).map_err(|e| format!("Clarity data unreadable: {e}"))?;
    for (k, e) in v {
        let Ok(h) = k.parse::<u32>() else { continue };
        let mut lines: Vec<String> = vec![];
        for l in e["descriptions"]["en"].as_array().into_iter().flatten() {
            let mut s = String::new();
            for part in l["linesContent"].as_array().into_iter().flatten() {
                for c in part["classNames"].as_array().into_iter().flatten().filter_map(|c| c.as_str()) {
                    match c {
                        "pve" => s.push_str("[PvE] "),
                        "pvp" => s.push_str("[PvP] "),
                        _ => {}
                    }
                }
                s.push_str(part["text"].as_str().unwrap_or(""));
            }
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            if !s.is_empty() && !s.starts_with("Clarity tooltip editor's note") {
                lines.push(s);
            }
        }
        if !lines.is_empty() {
            out.clarity.insert(h, lines.join("\n"));
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Default)]
pub struct Meta {
    pub etags: HashMap<String, String>,
    pub checked: i64,
}

pub const FILES: [(&str, &str); 3] = [
    ("godrolls.txt", "/48klocs/dim-wish-list-sources/master/voltron.txt"),
    ("popularity.json", "/devinamar/d2-perk-popularity/data/perk_scores.json"),
    ("clarity.json", "/Database-Clarity/Live-Clarity-Database/live/descriptions/clarity.json"),
];

fn whole(file: &str, b: &[u8]) -> bool {
    if file.ends_with(".json") {
        serde_json::from_slice::<serde::de::IgnoredAny>(b).is_ok()
    } else {
        b.windows(18).any(|w| w == b"dimwishlist:item=1" || w == b"dimwishlist:item=2" || w == b"dimwishlist:item=3")
    }
}

/// Downloads only what changed. Returns whether anything did, plus problems that didn't stop it.
pub fn update(http: &Http, dir: &Path, say: impl Fn(&str)) -> (bool, Vec<String>) {
    let mp = dir.join("community.json");
    let mut meta: Meta = std::fs::read(&mp).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let (mut changed, mut bad) = (false, vec![]);
    for (file, path) in FILES {
        let p = dir.join(file);
        let etag = if p.exists() { meta.etags.get(file).cloned().unwrap_or_default() } else { String::new() };
        say(&format!("checking {file}"));
        let r = http.download(&format!("{}{path}", http.github), &etag).and_then(|f| {
            let Some(mut f) = f else { return Ok(false) };
            let mut b = Vec::new();
            f.reader.read_to_end(&mut b).map_err(|e| format!("Download was cut off: {e}"))?;
            if b.len() < 1000 {
                return Err("the file was unexpectedly small".into());
            }
            if !whole(file, &b) {
                return Err("the new file is damaged, so the last good one stays".into());
            }
            write_atomic(&p, &b)?;
            meta.etags.insert(file.into(), f.etag);
            Ok(true)
        });
        match r {
            Ok(c) => changed |= c,
            Err(e) => bad.push(format!("{file}: {e}")),
        }
    }
    if bad.is_empty() {
        meta.checked = now();
    }
    if let Ok(b) = serde_json::to_vec(&meta) {
        let _ = write_atomic(&mp, &b);
    }
    (changed, bad)
}

/// Reads whatever is on disk, all three files at once. A missing or broken file costs only its own feature.
pub fn load(dir: &Path, defs: &Defs) -> (Community, Vec<String>) {
    let input = Input::read(dir);
    let read = |file: &str| -> (Community, Res<()>) {
        let mut c = Community { input, ..Default::default() };
        let r = std::fs::File::open(dir.join(file)).map_err(|_| "not downloaded yet".to_string()).and_then(|f| {
            let r = std::io::BufReader::with_capacity(1 << 17, f);
            match file {
                "godrolls.txt" => parse_rolls(r, defs, &mut c).map(|_| ()),
                "popularity.json" => parse_pop(r, defs, &mut c),
                _ => parse_clarity(r, &mut c),
            }
        });
        (c, r)
    };
    let [rolls, pop, clarity] = std::thread::scope(|s| {
        FILES.map(|(f, _)| s.spawn({
            let read = &read;
            move || read(f)
        })).map(|t| t.join().unwrap_or_else(|_| (Community::default(), Err("couldn't be read".into()))))
    });
    let bad = FILES.iter().zip([&rolls.1, &pop.1, &clarity.1]).filter_map(|(f, r)| Some(format!("{}: {}", f.0, r.as_ref().err()?))).collect();
    let mut c = Community { pop: pop.0.pop, pop_date: pop.0.pop_date, clarity: clarity.0.clarity, ..rolls.0 };
    c.link(defs);
    crate::lightgg::load(dir, &c);
    (c, bad)
}

/// The same gun across seasons and adept, timelost or harrowed versions.
pub fn base_name(n: &str) -> String {
    let mut n = n.trim();
    for v in ["(Adept)", "(Timelost)", "(Harrowed)", "(Brave)"] {
        n = n.strip_suffix(v).unwrap_or(n).trim_end();
    }
    n.to_lowercase()
}

type Asked = [HashMap<&'static str, u32>; 2];
fn add(to: &mut Asked, from: &Asked) {
    for (t, f) in to.iter_mut().zip(from) {
        f.iter().for_each(|(s, n)| *t.entry(s).or_default() += n);
    }
}

impl Community {
    /// The curated rolls to go by for one gun and mode.
    pub fn advice(&self, item: u32, mode: usize) -> Vec<&GodRoll> {
        let all = || self.rolls.get(&item).into_iter().flatten().filter(move |r| r.modes[mode]);
        let good = all().any(|r| !r.weak);
        all().filter(|r| !(good && r.weak)).collect()
    }
    /// The masterworks for one gun, best first, and whether they come from light.gg. Its numbers don't tell PvE from PvP.
    /// Without them, the experts' notes stand in, which have an order but no shares.
    pub fn masterworks(&self, item: u32, mode: usize) -> (Vec<(&'static str, f32)>, bool) {
        let l = self.light.read().unwrap_or_else(|e| e.into_inner());
        match l.get(&item).filter(|v| !v.is_empty()) {
            Some(v) => (v.clone(), true),
            None => (self.want.get(&item).map(|w| w[mode].iter().map(|n| (*n, 0.0)).collect()).unwrap_or_default(), false),
        }
    }
    /// The masterworks wanted on each gun: from its own notes, else its other versions', else guns of its type.
    fn wish(&mut self, defs: &Defs) {
        let mut types: HashMap<&str, Asked> = HashMap::new();
        for (h, a) in &self.asked {
            if let Some(i) = defs.items.get(h) {
                add(types.entry(i.ty.as_str()).or_default(), a);
            }
        }
        let top = |c: &HashMap<&'static str, u32>| -> Vec<&'static str> {
            let max = c.values().copied().max().unwrap_or(0);
            // Writers often name two that are equally good. A clear second choice doesn't count.
            let mut v: Vec<_> = c.iter().filter(|(_, n)| **n * 4 >= max * 3).collect();
            v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            v.into_iter().take(2).map(|x| *x.0).collect()
        };
        self.want = defs.items.values().filter(|i| i.kind == WEAPON).map(|i| {
            let mut kin = Asked::default();
            for k in self.kin.get(&i.hash).into_iter().flatten() {
                self.asked.get(k).into_iter().for_each(|a| add(&mut kin, a));
            }
            let own = self.asked.get(&i.hash);
            let w = [PVE, PVP].map(|m| [own, Some(&kin), types.get(i.ty.as_str())].into_iter().flatten().map(|a| top(&a[m])).find(|v| !v.is_empty()).unwrap_or_default());
            (i.hash, w)
        }).collect();
    }

    pub fn link(&mut self, defs: &Defs) {
        let mut by: HashMap<(String, &str), Vec<u32>> = HashMap::new();
        for i in defs.items.values().filter(|i| i.kind == WEAPON) {
            by.entry((base_name(&i.name), i.ty.as_str())).or_default().push(i.hash);
        }
        for v in by.values().filter(|v| v.len() > 1) {
            let have: Vec<u32> = v.iter().copied().filter(|h| self.rolls.contains_key(h)).collect();
            for h in v {
                let k: Vec<u32> = have.iter().copied().filter(|x| x != h).collect();
                if !k.is_empty() {
                    self.kin.insert(*h, k);
                }
            }
        }
        self.wish(defs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::tests::mini;

    const LIST: &str = "title:PvP picks\n//notes:Great duel gun|tags:pvp,god\ndimwishlist:item=10&perks=401,411,211,301\ndimwishlist:item=10&perks=402,411,201,301\n\ndimwishlist:item=10&perks=202,302#notes:Add clear|tags:pve\ndimwishlist:item=-69420&perks=202\ndimwishlist:item=10&perks=401\n";

    #[test]
    fn reads_masterworks_out_of_notes() {
        assert_eq!(wanted_in("[YeezyGT's S16] [MW: Range/Handling] \"A favourite\""), ["Range", "Handling"]);
        assert_eq!(wanted_in("Good. Recommended MW: Stability or Reload Speed, with your preferred mod."), ["Stability", "Reload Speed"]);
        assert_eq!(wanted_in("Recommended MW - Reload."), ["Reload Speed"]);
        assert_eq!(wanted_in("Masterwork: Blast Radius > Velocity"), ["Blast Radius", "Velocity"]);
        assert!(wanted_in("Masterworked, Synergy to create traces. Range matters. Any MW works; rangefinder").is_empty());
        assert_eq!([masterwork_stat("Tier 5: Stability"), masterwork_stat("Masterworked: Reload Speed"), masterwork_stat("Tier4 Blast Radius"), masterwork_stat("Tier1 Target Acquisition"), masterwork_stat("Masterworked Handling")], [Some("Stability"), Some("Reload Speed"), Some("Blast Radius"), None, Some("Handling")]);
        let (d, mut c) = (mini(), Community::default());
        parse_rolls("//notes:Nice [MW: Range]|tags:pvp\ndimwishlist:item=10&perks=201,301\ndimwishlist:item=10&perks=202,301\n\n//notes:MW: Handling|tags:pvp\ndimwishlist:item=10&perks=201,302\n\n//notes:MW: Range|tags:pvp\ndimwishlist:item=10&perks=202,302\n".as_bytes(), &d, &mut c).unwrap();
        c.link(&d);
        assert_eq!(c.want[&10], [vec![], vec!["Range"]], "two notes beat one");
    }
    #[test]
    fn finds_the_mode_wherever_the_writer_put_it() {
        let long = "Inspired by @PodvsEnemies episode 111 from 30 July 2024 (https://open.spotify.com/episode/4KO3Yr8AkPRBgKlNmacrGS?si=6dfa9e466dde41a0) with @Saint_Kabr, @ImpetusAlways and @CourtProjects ";
        let m = |t: &str| note(t).1;
        assert_eq!(m(&format!("{long}(PvE / PvE-Boss / M+KB): great, but not in PvP")), [true, false]);
        assert_eq!(m("someone (PvP / Controller): fine in PvE too"), [false, true]);
        assert_eq!(m("Good for PvE and PvP"), [true, true]);
        assert_eq!(m(&format!("{long}{long}: a PvE pick")), [true, false]);
        assert_eq!(m(&format!("{long}{long}: PvE or PvP")), [false, false], "too vague that far down");
        assert_eq!(m("x|tags:pvp"), [false, true]);
        let (d, mut c) = (mini(), Community::default());
        parse_rolls("dimwishlist:item=10&perks=202,302\n\n//notes:x|tags:pve\ndimwishlist:item=10&perks=201,301\n".as_bytes(), &d, &mut c).unwrap();
        assert_eq!([PVE, PVP].map(|m| c.advice(10, m).iter().map(|r| r.traits.clone()).collect::<Vec<_>>()), [vec![vec![201, 301]], vec![vec![202, 302]]], "unlabelled only where nothing is labelled");
    }
    #[test]
    fn versions_and_damaged_files() {
        assert!(["Fatebringer (Timelost)", "FATEBRINGER", " Fatebringer (Adept)"].iter().all(|n| base_name(n) == "fatebringer"));
        assert!(whole("a.json", b"{\"a\":1}") && !whole("a.json", b"{\"a\":1") && whole("godrolls.txt", b"x\ndimwishlist:item=12&perks=1") && !whole("godrolls.txt", b"<html>"));
    }
    #[test]
    fn rolls_merge_across_barrels_and_enhanced() {
        let (d, mut c) = (mini(), Community::default());
        assert_eq!(parse_rolls(LIST.as_bytes(), &d, &mut c).unwrap(), 3);
        let r = &c.rolls[&10];
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].traits.clone(), r[0].barrels.clone(), r[0].modes, r[0].god), (vec![201, 301], vec![401, 402], [false, true], true));
        assert_eq!(c.notes[r[0].note as usize], "Great duel gun");
        assert_eq!((r[1].modes, r[1].god), ([true, false], false));
        assert_eq!(c.notes[r[1].note as usize], "Add clear");
    }
    #[test]
    fn popularity_maps_names() {
        let (d, mut c) = (mini(), Community::default());
        let j = r#"{"schema_version":1,"generated_at":"2026-12-21T08:31:40Z","pve":[],"pvp":[{"item_hash":10,"item_hashes":[10,11],"rank":3,"players":500,"columns":[{"kind":"traits","perks":[{"perk":"Alpha Trait + Delta Trait","share":0.4},{"perk":"Unknown + Delta Trait","share":0.1}]},{"kind":"trait1","perks":[{"perk":"Alpha Trait","share":0.6},{"perk":"Beta Trait","share":0.001}]}]}]}"#;
        parse_pop(j.as_bytes(), &d, &mut c).unwrap();
        let p = &c.pop[PVP][&11];
        assert_eq!((p.pairs.len(), &p.pairs[0].0, p.trusted), (1, &vec![201, 301], false));
        for (word, ok) in [("high", true), ("medium", true), ("low", false), ("very low", false)] {
            parse_pop(j.replace(r#""kind":"traits""#, &format!(r#""kind":"traits","confidence":"{word}""#)).as_bytes(), &d, &mut c).unwrap();
            assert_eq!(c.pop[PVP][&11].trusted, ok, "{word}");
        }
        assert!(parse_pop(&br#"{"schema_version":2,"pve":[],"pvp":[]}"#[..], &d, &mut c).is_err());
    }
    #[test]
    fn clarity_flattens() {
        let mut c = Community::default();
        let j = r#"{"201":{"descriptions":{"en":[{"linesContent":[{"text":"Grants "},{"classNames":["pvp"]},{"text":"10%"}]},{"classNames":["spacer"]}]}},"9":{}}"#;
        parse_clarity(j.as_bytes(), &mut c).unwrap();
        assert_eq!(c.clarity[&201], "Grants [PvP] 10%");
        assert!(!c.clarity.contains_key(&9));
    }
}
