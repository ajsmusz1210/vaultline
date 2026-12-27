//! Game changes. `plan` works everything out and writes nothing; `run` carries out one approved plan.
use crate::defs::{self, Col, Defs, ARMOR, EXOTIC, SUBCLASS, WEAPON};
use crate::http::ApiErr;
use crate::memory::Memory;
use crate::profile::{Item, Loc, Profile};
use crate::util::{norm, Res};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// A character holds ten of each kind of gear, counting the one equipped.
pub const SLOTS: usize = 10;
pub const PLAN_LIFE: Duration = Duration::from_secs(15 * 60);

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Ask {
    #[serde(rename = "do")]
    pub what: String,
    pub item: String,
    pub character: String,
    pub to: String,
    pub perk: String,
    pub build: String,
    pub slot: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ref {
    pub id: String,
    pub hash: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Move { it: Ref, ch: usize, vault: bool },
    Pull { it: Ref, ch: usize },
    Equip { ch: usize, its: Vec<Ref> },
    Lock { it: Ref, ch: usize, on: bool },
    Perk { it: Ref, ch: usize, socket: usize, plug: u32, name: String },
    LoadoutOn { ch: usize, slot: usize },
    LoadoutSave { ch: usize, slot: usize },
}

pub struct Plan {
    pub steps: Vec<Step>,
    pub notes: Vec<String>,
    /// Where everything was when the plan was made.
    pub expect: Vec<(String, Loc, bool)>,
    pub born: Instant,
}

fn rf(i: &Item) -> Ref {
    Ref { id: i.id.clone(), hash: i.hash, name: i.name.clone() }
}

struct Sim<'a> {
    p: &'a Profile,
    m: &'a Memory,
    at: HashMap<&'a str, (Loc, bool)>,
    wanted: HashSet<&'a str>,
    steps: Vec<Step>,
    equips: Vec<(usize, Vec<&'a Item>)>,
    late: Vec<Step>,
    notes: Vec<String>,
}

impl<'a> Sim<'a> {
    fn loc(&self, i: &Item) -> (Loc, bool) {
        self.at[i.id.as_str()]
    }
    fn held(&self, c: usize, bucket: u32) -> usize {
        self.p.items.iter().filter(|i| i.bucket == bucket && self.loc(i).0 == Loc::Char(c)).count()
    }
    fn room(&mut self, c: usize, bucket: u32) -> Res<()> {
        if self.held(c, bucket) < SLOTS {
            return Ok(());
        }
        let out = self
            .p
            .items
            .iter()
            .filter(|i| i.bucket == bucket && self.loc(i) == (Loc::Char(c), false) && i.transferable && !self.wanted.contains(i.id.as_str()))
            .min_by_key(|i| (i.locked, self.m.tag(&i.id) == Some("keep"), i.power, i.id.clone()));
        let who = &self.p.chars[c].label;
        let Some(i) = out else {
            return Err(format!("Your {who}'s {} slot is full and nothing there can be moved.", defs::slot(bucket)));
        };
        self.notes.push(format!("Your {who}'s {} slot is full, so {} goes to the vault to make room.", defs::slot(bucket), i.name));
        self.steps.push(Step::Move { it: rf(i), ch: c, vault: true });
        self.at.insert(&i.id, (Loc::Vault, false));
        Ok(())
    }
    fn stow(&mut self, i: &'a Item) -> Res<()> {
        match self.loc(i) {
            (Loc::Vault, _) => return Ok(()),
            (l, true) => return Err(format!("{} is equipped on your {}. Equip something else there first.", i.name, self.p.place(l))),
            (Loc::Postmaster(c), _) => {
                self.pull(i, c)?;
                return self.stow(i);
            }
            (Loc::Char(c), false) => {
                self.movable(i)?;
                self.steps.push(Step::Move { it: rf(i), ch: c, vault: true });
            }
        }
        self.at.insert(&i.id, (Loc::Vault, false));
        Ok(())
    }
    fn pull(&mut self, i: &'a Item, c: usize) -> Res<()> {
        self.room(c, i.bucket)?;
        self.steps.push(Step::Pull { it: rf(i), ch: c });
        self.at.insert(&i.id, (Loc::Char(c), false));
        Ok(())
    }
    fn movable(&self, i: &Item) -> Res<()> {
        if i.kind == SUBCLASS || !i.transferable {
            return Err(format!("{} can't be moved between characters.", i.name));
        }
        Ok(())
    }
    fn bring(&mut self, i: &'a Item, c: usize) -> Res<()> {
        match self.loc(i) {
            (Loc::Char(x), _) if x == c => return Ok(()),
            (Loc::Postmaster(x), _) if x == c => return self.pull(i, c),
            (Loc::Vault, _) => {}
            _ => self.stow(i)?,
        }
        self.movable(i)?;
        self.room(c, i.bucket)?;
        self.steps.push(Step::Move { it: rf(i), ch: c, vault: false });
        self.at.insert(&i.id, (Loc::Char(c), false));
        Ok(())
    }
    fn equip(&mut self, i: &'a Item, c: usize) -> Res<()> {
        let ch = &self.p.chars[c];
        if matches!(i.kind, ARMOR | SUBCLASS) && i.class < 3 && i.class != ch.class {
            return Err(format!("{} is {} gear, so your {} can't wear it.", i.name, defs::class(i.class), ch.label));
        }
        if let Some((_, l)) = self.equips.iter().find(|e| e.0 == c) {
            if let Some(o) = l.iter().find(|o| o.bucket == i.bucket && o.id != i.id) {
                return Err(format!("{} and {} go in the same slot.", o.name, i.name));
            }
        }
        if self.loc(i) == (Loc::Char(c), true) {
            self.notes.push(format!("{} is already equipped.", i.name));
            return Ok(());
        }
        self.bring(i, c)?;
        let old = self.p.items.iter().find(|o| o.bucket == i.bucket && self.loc(o) == (Loc::Char(c), true));
        if let Some(o) = old {
            self.at.insert(&o.id, (Loc::Char(c), false));
        }
        self.at.insert(&i.id, (Loc::Char(c), true));
        match self.equips.iter_mut().find(|e| e.0 == c) {
            Some(e) => e.1.push(i),
            None => self.equips.push((c, vec![i])),
        }
        Ok(())
    }
}

/// `junk` is the purge list, in the order it should be brought over.
pub fn plan(asks: &[Ask], p: &Profile, d: &Defs, m: &Memory, junk: &[String]) -> Res<Plan> {
    if asks.is_empty() {
        return Err("Say what to change.".into());
    }
    let mut s = Sim {
        p,
        m,
        at: p.items.iter().map(|i| (i.id.as_str(), (i.loc, i.equipped))).collect(),
        wanted: HashSet::new(),
        steps: vec![],
        equips: vec![],
        late: vec![],
        notes: vec![],
    };
    // Know every item in the request first, so making room never moves one of them.
    let mut named: Vec<Vec<&Item>> = vec![];
    for a in asks {
        named.push(match a.what.as_str() {
            "equip" | "move" | "lock" | "unlock" | "set_perk" => vec![p.find(&a.item)?],
            "equip_build" => {
                let b = m.builds.iter().find(|b| b.name.eq_ignore_ascii_case(a.build.trim())).ok_or(format!("There's no saved build called \"{}\".", a.build))?;
                let mut v = vec![];
                for i in &b.items {
                    match p.items.iter().find(|x| x.id == i.id) {
                        Some(x) => v.push(x),
                        None => s.notes.push(format!("{} from this build is no longer in your inventory, so it's skipped.", i.name)),
                    }
                }
                if v.is_empty() {
                    return Err("None of that build's gear is in your inventory any more.".into());
                }
                v
            }
            _ => vec![],
        });
        s.wanted.extend(named.last().unwrap().iter().map(|i| i.id.as_str()));
    }
    for (a, its) in asks.iter().zip(&named) {
        match a.what.as_str() {
            "equip" => {
                // Without a character named: whoever holds it, or whoever can wear it.
                let c = match (a.character.trim(), its[0].loc) {
                    ("", Loc::Char(c) | Loc::Postmaster(c)) => c,
                    ("", Loc::Vault) if its[0].class < 3 => p.char(defs::class(its[0].class))?,
                    (k, _) => p.char(k)?,
                };
                s.equip(its[0], c)?
            }
            "equip_build" => {
                let b = m.builds.iter().find(|b| b.name.eq_ignore_ascii_case(a.build.trim())).unwrap();
                let c = p.char(if a.character.is_empty() { &b.class } else { &a.character })?;
                for i in its {
                    s.equip(i, c)?;
                }
            }
            "move" => {
                let to = if a.to.is_empty() { a.character.trim() } else { a.to.trim() };
                if to.eq_ignore_ascii_case("vault") {
                    s.stow(its[0])?
                } else if to.is_empty() {
                    return Err(format!("Say where to move {}: a character or the vault.", its[0].name));
                } else {
                    s.bring(its[0], p.char(to)?)?
                }
            }
            "lock" | "unlock" => {
                let on = a.what == "lock";
                if its[0].locked == on {
                    s.notes.push(format!("{} is already {}ed.", its[0].name, a.what));
                } else {
                    s.late.push(Step::Lock { it: rf(its[0]), ch: 0, on });
                }
            }
            "set_perk" => {
                let (i, want) = (its[0], norm(&a.perk));
                if want.is_empty() {
                    return Err(format!("Say which perk to select on {}.", i.name));
                }
                let hit = i.cols.iter().filter(|c| matches!(c.kind, Col::Trait | Col::Barrel | Col::Mag | Col::Stock | Col::Grip | Col::Origin)).find_map(|c| {
                    let h = c.options.iter().find(|h| norm(d.name(**h)) == want)?;
                    Some((c, *h))
                });
                let Some((c, h)) = hit else {
                    return Err(format!("This {} doesn't have {}.", i.name, a.perk));
                };
                if c.active == h {
                    s.notes.push(format!("{} is already selected on {}.", d.name(h), i.name));
                } else {
                    s.late.push(Step::Perk { it: rf(i), ch: 0, socket: c.socket, plug: h, name: d.name(h).into() });
                }
            }
            "equip_loadout" | "save_loadout" => {
                let c = p.char(&a.character)?;
                let have = p.chars[c].loadouts.len();
                if a.slot == 0 || a.slot > have {
                    return Err(format!("Your {} has loadout slots 1 to {have}.", p.chars[c].label));
                }
                let full = !p.chars[c].loadouts[a.slot - 1].is_empty();
                if a.what == "equip_loadout" {
                    if !full {
                        return Err(format!("Loadout slot {} on your {} is empty.", a.slot, p.chars[c].label));
                    }
                    s.late.push(Step::LoadoutOn { ch: c, slot: a.slot - 1 });
                } else {
                    if full {
                        s.notes.push(format!("This replaces what's saved in loadout slot {} now.", a.slot));
                    }
                    s.late.push(Step::LoadoutSave { ch: c, slot: a.slot - 1 });
                }
            }
            "gather_junk" => {
                let c = p.char(&a.character)?;
                let mut n = 0;
                for id in junk {
                    let Some(i) = p.items.iter().find(|i| &i.id == id) else { continue };
                    if s.loc(i).0 == Loc::Vault && i.transferable && (i.class == 3 || i.class == p.chars[c].class || i.kind == WEAPON) && s.held(c, i.bucket) < SLOTS {
                        s.bring(i, c)?;
                        n += 1;
                    }
                }
                if n == 0 {
                    return Err(format!("Nothing to bring over: either no junk is left in the vault for your {0}, or your {0}'s slots are full.", p.chars[c].label));
                }
                s.notes.push(format!("{n} items to dismantle in game on your {}.", p.chars[c].label));
            }
            o => return Err(format!("\"{o}\" isn't something I can do. Use equip, equip_build, move, lock, unlock, set_perk, equip_loadout, save_loadout or gather_junk.")),
        }
    }
    for (c, l) in &s.equips {
        for (kind, word) in [(WEAPON, "weapon"), (ARMOR, "armor piece")] {
            let ex: Vec<&str> = p.items.iter().filter(|i| i.kind == kind && i.tier == EXOTIC && s.loc(i) == (Loc::Char(*c), true)).map(|i| i.name.as_str()).collect();
            if ex.len() > 1 {
                return Err(format!("Only one exotic {word} can be equipped, and this would leave {}. Pick a legendary for one of those slots.", ex.join(" and ")));
            }
        }
        // Legendaries first, so an old exotic is off before the new one goes on.
        let mut l = l.clone();
        l.sort_by_key(|i| i.tier == EXOTIC);
        s.steps.push(Step::Equip { ch: *c, its: l.into_iter().map(rf).collect() });
    }
    s.steps.append(&mut s.late);
    if s.steps.is_empty() {
        return Err(if s.notes.is_empty() { "Nothing needs to change.".into() } else { format!("Nothing needs to change. {}", s.notes.join(" ")) });
    }
    // Perk and lock changes name the character holding the item by then, or the last one played.
    let at = s.at.clone();
    for st in &mut s.steps {
        if let Step::Perk { it, ch, .. } | Step::Lock { it, ch, .. } = st {
            if let (Loc::Char(c) | Loc::Postmaster(c), _) = at[it.id.as_str()] {
                *ch = c;
            }
        }
    }
    let ids: HashSet<&str> = s.steps.iter().flat_map(refs).map(|r| r.id.as_str()).collect();
    let expect = p.items.iter().filter(|i| ids.contains(i.id.as_str())).map(|i| (i.id.clone(), i.loc, i.equipped)).collect();
    Ok(Plan { steps: s.steps, notes: s.notes, expect, born: Instant::now() })
}

fn refs(s: &Step) -> Vec<&Ref> {
    match s {
        Step::Move { it, .. } | Step::Pull { it, .. } | Step::Lock { it, .. } | Step::Perk { it, .. } => vec![it],
        Step::Equip { its, .. } => its.iter().collect(),
        _ => vec![],
    }
}

pub fn text(s: &Step, p: &Profile) -> String {
    let who = |c: &usize| &p.chars[*c].label;
    match s {
        Step::Move { it, ch, vault: true } => format!("Move {} from {} to the vault", it.name, who(ch)),
        Step::Move { it, ch, vault: false } => format!("Move {} from the vault to {}", it.name, who(ch)),
        Step::Pull { it, ch } => format!("Take {} out of {}'s postmaster", it.name, who(ch)),
        Step::Equip { ch, its } => format!("Equip on {}: {}", who(ch), its.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ")),
        Step::Lock { it, on, .. } => format!("{} {}", if *on { "Lock" } else { "Unlock" }, it.name),
        Step::Perk { it, name, .. } => format!("Select {name} on {}", it.name),
        Step::LoadoutOn { ch, slot } => format!("Equip in-game loadout {} on {}", slot + 1, who(ch)),
        Step::LoadoutSave { ch, slot } => format!("Save what {} is wearing to in-game loadout {}", who(ch), slot + 1),
    }
}

/// The gear as it is after `done` steps, so the next click doesn't have to wait for Bungie.
pub fn after(p: &Profile, steps: &[Step]) -> Profile {
    let mut p = p.clone();
    let to = |p: &mut Profile, id: &str, l: Loc| {
        let mut change = 0i64;
        if let Some(i) = p.items.iter_mut().find(|i| i.id == id) {
            change = (l == Loc::Vault) as i64 - (i.loc == Loc::Vault) as i64;
            i.loc = l;
            i.equipped = false;
        }
        p.vault_count = (p.vault_count as i64 + change).max(0) as usize;
    };
    for s in steps {
        match s {
            Step::Move { it, ch, vault } => to(&mut p, &it.id, if *vault { Loc::Vault } else { Loc::Char(*ch) }),
            Step::Pull { it, ch } => to(&mut p, &it.id, Loc::Char(*ch)),
            Step::Equip { ch, its } => {
                for it in its {
                    let Some(b) = p.items.iter().find(|i| i.id == it.id).map(|i| i.bucket) else { continue };
                    p.items.iter_mut().filter(|i| i.bucket == b && i.loc == Loc::Char(*ch)).for_each(|i| i.equipped = i.id == it.id);
                }
            }
            Step::Lock { it, on, .. } => p.items.iter_mut().filter(|i| i.id == it.id).for_each(|i| i.locked = *on),
            Step::Perk { it, socket, plug, .. } => {
                p.items.iter_mut().filter(|i| i.id == it.id).flat_map(|i| &mut i.cols).filter(|c| c.socket == *socket).for_each(|c| c.active = *plug)
            }
            Step::LoadoutOn { .. } | Step::LoadoutSave { .. } => {}
        }
    }
    p
}

/// Nothing in the plan may have moved since it was shown.
pub fn still_true(plan: &Plan, p: &Profile) -> Res<()> {
    if plan.born.elapsed() > PLAN_LIFE {
        return Err("That plan is more than 15 minutes old. Make a new one.".into());
    }
    for (id, loc, eq) in &plan.expect {
        match p.items.iter().find(|i| &i.id == id) {
            None => return Err("An item in that plan is gone. Make a new plan.".into()),
            Some(i) if (i.loc, i.equipped) != (*loc, *eq) => {
                return Err(format!("{} has moved since the plan was made. Nothing was changed. Make a new plan.", i.name))
            }
            _ => {}
        }
    }
    Ok(())
}

/// Runs steps in order and stops at the first problem. Returns (step text, outcome) for each step reached.
pub fn run(plan: &Plan, p: &Profile, mtype: i64, mut post: impl FnMut(&str, &Value) -> Result<Value, ApiErr>) -> Vec<(String, Res<()>)> {
    let mut out = vec![];
    for (n, s) in plan.steps.iter().enumerate() {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(if cfg!(test) { 0 } else { 120 }));
        }
        let cid = |c: &usize| p.chars[*c].id.as_str();
        let (path, body) = match s {
            Step::Move { it, ch, vault } => (
                "/Destiny2/Actions/Items/TransferItem/",
                json!({"itemReferenceHash": it.hash, "stackSize": 1, "transferToVault": vault, "itemId": it.id, "characterId": cid(ch), "membershipType": mtype}),
            ),
            Step::Pull { it, ch } => (
                "/Destiny2/Actions/Items/PullFromPostmaster/",
                json!({"itemReferenceHash": it.hash, "stackSize": 1, "itemId": it.id, "characterId": cid(ch), "membershipType": mtype}),
            ),
            Step::Equip { ch, its } => (
                "/Destiny2/Actions/Items/EquipItems/",
                json!({"itemIds": its.iter().map(|i| &i.id).collect::<Vec<_>>(), "characterId": cid(ch), "membershipType": mtype}),
            ),
            Step::Lock { it, ch, on } => {
                ("/Destiny2/Actions/Items/SetLockState/", json!({"state": on, "itemId": it.id, "characterId": cid(ch), "membershipType": mtype}))
            }
            Step::Perk { it, ch, socket, plug, .. } => (
                "/Destiny2/Actions/Items/InsertSocketPlugFree/",
                json!({"plug": {"socketIndex": socket, "socketArrayType": 0, "plugItemHash": plug}, "itemId": it.id, "characterId": cid(ch), "membershipType": mtype}),
            ),
            Step::LoadoutOn { ch, slot } => ("/Destiny2/Actions/Loadouts/EquipLoadout/", json!({"loadoutIndex": slot, "characterId": cid(ch), "membershipType": mtype})),
            Step::LoadoutSave { ch, slot } => ("/Destiny2/Actions/Loadouts/SnapshotLoadout/", json!({"loadoutIndex": slot, "characterId": cid(ch), "membershipType": mtype})),
        };
        let r = match post(path, &body) {
            Ok(v) => match s {
                Step::Equip { its, .. } => {
                    let bad: Vec<String> = v["equipResults"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|e| e["equipStatus"].as_i64() != Some(1))
                        .map(|e| {
                            let id = e["itemInstanceId"].as_str().unwrap_or("");
                            let name = its.iter().find(|i| i.id == id).map_or("an item", |i| i.name.as_str());
                            format!("{name}: {}", reason(e["equipStatus"].as_i64().unwrap_or(0)))
                        })
                        .collect();
                    if bad.is_empty() { Ok(()) } else { Err(format!("Not equipped - {}", bad.join("; "))) }
                }
                _ => Ok(()),
            },
            Err(ApiErr::Refused(c @ (1634 | 1671), ..)) => Err(reason(c)),
            Err(e @ (ApiErr::Refused(..) | ApiErr::Site(_))) => Err(e.to_string()),
            Err(ApiErr::NoAnswer(m)) => Err(format!("Bungie didn't answer ({m}), so this step may or may not have happened. Check in game before trying again.")),
        };
        let stop = r.is_err();
        out.push((text(s, p), r));
        if stop {
            break;
        }
    }
    out
}

fn reason(c: i64) -> String {
    match c {
        1634 | 1671 => "that only works in orbit, in a social space, or with the game closed".into(),
        1641 => "another exotic is already equipped".into(),
        1642 => "there's no room".into(),
        1640 => "this character can't equip it".into(),
        1623 => "Bungie couldn't find the item".into(),
        c => format!("Bungie code {c}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::tests::mini;
    use crate::profile::tests::mini_profile;

    fn ask(v: Value) -> Vec<Ask> {
        serde_json::from_value(v).unwrap()
    }
    fn go(v: Value, p: &Profile) -> Res<Vec<String>> {
        let junk = vec!["910000000010".to_string()];
        plan(&ask(v), p, &mini(), &Memory::default(), &junk).map(|x| x.steps.iter().map(|s| text(s, p)).collect())
    }

    #[test]
    fn equip_from_other_places() {
        let p = mini_profile();
        assert_eq!(
            go(json!([{"do":"equip","item":"920000000010","character":"warlock"}]), &p).unwrap(),
            ["Move Test Pistol from Titan to the vault", "Move Test Pistol from the vault to Warlock", "Equip on Warlock: Test Pistol"]
        );
        assert_eq!(go(json!([{"do":"equip","item":"930000000010"}]), &p).unwrap()[0], "Take Test Pistol out of Warlock's postmaster");
        assert_eq!(go(json!([{"do":"equip","item":"Titan Helm"}]), &p).unwrap()[1], "Equip on Titan: Titan Helm");
    }
    #[test]
    fn refuses_what_cannot_work() {
        let p = mini_profile();
        let e = |v| go(v, &p).unwrap_err();
        assert!(e(json!([{"do":"equip","item":"900000000013","character":"warlock"}])).contains("Only one exotic weapon"));
        assert!(e(json!([{"do":"equip","item":"Titan Helm","character":"warlock"}])).contains("Titan gear"));
        assert!(e(json!([{"do":"move","item":"900000000012","to":"vault"}])).contains("equipped on your Warlock"));
        assert!(e(json!([{"do":"set_perk","item":"900000000010","perk":"Kill Clip"}])).contains("doesn't have"));
        assert!(e(json!([{"do":"equip_loadout","character":"warlock","slot":2}])).contains("empty"));
        assert!(e(json!([{"do":"equip_loadout","character":"warlock","slot":0}])).contains("slots 1 to 2"));
        assert!(e(json!([{"do":"dismantle","item":"900000000010"}])).contains("isn't something"));
        assert!(e(json!([{"do":"equip","item":"900000000012"}])).contains("already equipped"));
        assert!(serde_json::from_value::<Vec<Ask>>(json!([{"do":"move","itm":"1"}])).is_err(), "typos are rejected");
    }
    #[test]
    fn exotic_swap_orders_legendary_first() {
        let p = mini_profile();
        let s = go(json!([{"do":"equip","item":"900000000013","character":"warlock"},{"do":"equip","item":"920000000010","character":"warlock"}]), &p);
        assert!(s.is_err(), "the kinetic exotic is still on");
        let mut p = mini_profile();
        p.items.iter_mut().find(|i| i.id == "920000000011").unwrap().equipped = false;
        let s = go(json!([{"do":"equip","item":"900000000013","character":"warlock"},{"do":"equip","item":"920000000011","character":"warlock"}]), &p).unwrap();
        assert_eq!(s.last().unwrap(), "Equip on Warlock: Kinetic Rifle, Exotic Launcher");
    }
    #[test]
    fn makes_room_and_says_so() {
        let mut p = mini_profile();
        let base = p.find("920000000010").unwrap().clone();
        for n in 0..9 {
            let mut i = base.clone();
            i.id = format!("97000000{n:04}");
            i.short = i.id.clone();
            i.loc = Loc::Char(0);
            i.power = 500 + n;
            i.name = format!("Filler {n}");
            i.locked = n == 0;
            p.items.push(i);
        }
        let pl = plan(&ask(json!([{"do":"move","item":"900000000010","to":"warlock"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        assert_eq!(text(&pl.steps[0], &p), "Move Filler 1 from Warlock to the vault", "the lowest unlocked spare goes");
        assert!(pl.notes[0].contains("Filler 1"));
        assert!(go(json!([{"do":"gather_junk","character":"warlock"}]), &p).unwrap_err().contains("slots are full"), "gathering junk never pushes gear out");
    }
    #[test]
    fn gathers_junk() {
        assert_eq!(go(json!([{"do":"gather_junk","character":"titan"}]), &mini_profile()).unwrap(), ["Move Test Pistol from the vault to Titan"]);
    }
    #[test]
    fn perk_picks_enhanced_by_name_on_right_socket() {
        let p = mini_profile();
        let pl = plan(&ask(json!([{"do":"set_perk","item":"900000000010","perk":"alpha trait"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        assert!(matches!(&pl.steps[0], Step::Perk { socket: 3, plug: 211, .. }));
    }
    #[test]
    fn stops_at_first_failure_and_sends_exact_bodies() {
        let p = mini_profile();
        let pl = plan(&ask(json!([{"do":"equip","item":"920000000010","character":"warlock"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        let mut sent = vec![];
        let r = run(&pl, &p, 3, |path, b| {
            sent.push((path.to_string(), b.clone()));
            if sent.len() == 2 { Err(ApiErr::Refused(1642, "No room".into(), 0)) } else { Ok(json!(0)) }
        });
        assert_eq!((r.len(), sent.len()), (2, 2));
        assert!(r[0].1.is_ok() && r[1].1.is_err());
        assert_eq!(sent[0].1, json!({"itemReferenceHash":10,"stackSize":1,"transferToVault":true,"itemId":"920000000010","characterId":"1","membershipType":3}));
        assert_eq!(sent[1].1["characterId"], "2");
    }
    #[test]
    fn unknown_outcome_and_partial_equip_are_reported() {
        let p = mini_profile();
        let pl = plan(&ask(json!([{"do":"lock","item":"900000000010"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        assert!(run(&pl, &p, 3, |_, _| Err(ApiErr::NoAnswer("timeout".into())))[0].1.as_ref().unwrap_err().contains("may or may not"));
        let pl = plan(&ask(json!([{"do":"equip","item":"930000000014"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        let r = run(&pl, &p, 3, |_, _| Ok(json!({"equipResults":[{"itemInstanceId":"930000000014","equipStatus":1671}]})));
        assert!(r[0].1.as_ref().unwrap_err().contains("Plain Launcher: that only works in orbit"));
    }
    #[test]
    fn gear_after_a_change_matches_the_change() {
        let p = mini_profile();
        let pl = plan(&ask(json!([{"do":"equip","item":"900000000010","character":"titan"},{"do":"lock","item":"910000000010"},{"do":"set_perk","item":"900000000010","perk":"alpha trait"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        let q = after(&p, &pl.steps);
        let i = q.find("900000000010").unwrap();
        assert_eq!((i.loc, i.equipped, i.cols.iter().find(|c| c.socket == 3).unwrap().active), (Loc::Char(1), true, 211));
        assert!(q.find("910000000010").unwrap().locked && !q.find("920000000010").unwrap().equipped);
        assert_eq!(q.vault_count, p.vault_count - 1);
        assert_eq!(after(&p, &pl.steps[..0]).vault_count, p.vault_count, "steps that didn't run change nothing");
    }
    #[test]
    fn moved_gear_cancels_the_plan() {
        let mut p = mini_profile();
        let pl = plan(&ask(json!([{"do":"move","item":"900000000010","to":"titan"}])), &p, &mini(), &Memory::default(), &[]).unwrap();
        assert!(still_true(&pl, &p).is_ok());
        p.items.iter_mut().find(|i| i.id == "900000000010").unwrap().loc = Loc::Char(0);
        assert!(still_true(&pl, &p).unwrap_err().contains("has moved"));
    }
}
