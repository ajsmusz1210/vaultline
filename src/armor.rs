//! Armor 3.0: what kind of piece each one is (its archetype and which stats it leans on), and the build finder that
//! picks the best five pieces for the stats the player wants. Reads only; it never changes gear.
use crate::defs::{Defs, ARMOR, EXOTIC};
use crate::profile::{Item, Profile};
use std::collections::HashMap;

/// The six armor stats, in the game's order.
pub const STATS: [u32; 6] = [2996146975, 392767087, 1943323491, 1735777505, 144602215, 4244567218];
pub const STAT_NAMES: [&str; 6] = ["Weapons", "Health", "Class", "Grenade", "Super", "Melee"];
const WEAPONS: usize = 0;
const HEALTH: usize = 1;
const CLASS: usize = 2;
const GRENADE: usize = 3;
const SUPER: usize = 4;
const MELEE: usize = 5;

/// Every archetype and the two stats it rolls highest. Six came with The Edge of Fate, six with Monument of Triumph.
/// Which of the two is higher on a piece is read from the piece itself.
pub const ARCHETYPES: [(&str, [usize; 2]); 12] = [
    ("Grenadier", [GRENADE, SUPER]),
    ("Paragon", [SUPER, MELEE]),
    ("Brawler", [MELEE, HEALTH]),
    ("Bulwark", [HEALTH, CLASS]),
    ("Specialist", [CLASS, WEAPONS]),
    ("Gunner", [WEAPONS, GRENADE]),
    ("Powerhouse", [WEAPONS, SUPER]),
    ("Siegebreaker", [HEALTH, GRENADE]),
    ("Skirmisher", [MELEE, WEAPONS]),
    ("Demolitionist", [GRENADE, CLASS]),
    ("Colossus", [SUPER, HEALTH]),
    ("Reaver", [CLASS, MELEE]),
];

/// The five armor slots by bucket, in the game's order.
pub const SLOTS: [u32; 5] = [3448274439, 3551918588, 14239492, 20886954, 1585787867];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// Index into `ARCHETYPES`. None for older armor.
    pub arch: Option<usize>,
    /// The piece's stats by role: highest of the pair, the other of the pair, then the third stat.
    pub roles: Vec<usize>,
    /// The stat a Tier 5 piece's tuning mods raise.
    pub tuned: Option<usize>,
    /// The six stats without mods, in `STATS` order.
    pub stats: [i64; 6],
}

impl Info {
    pub fn name(&self) -> &'static str {
        self.arch.map_or("", |a| ARCHETYPES[a].0)
    }
}

pub fn six(i: &Item) -> [i64; 6] {
    std::array::from_fn(|n| i.stats.iter().find(|s| s.0 == STATS[n]).map_or(0, |s| s.1))
}

/// Bungie puts the archetype on the piece as a hidden plug named after it.
fn arch_plug(i: &Item, d: &Defs) -> Option<usize> {
    i.cols.iter().flat_map(|c| std::iter::once(c.active).chain(c.options.iter().copied())).find_map(|h| {
        let p = d.items.get(&h)?;
        ARCHETYPES.iter().position(|a| a.0 == p.name)
    })
}

/// What the tuning mods in the piece's tuning socket raise: the stat every +5 option shares.
fn tuned(i: &Item, d: &Defs) -> Option<usize> {
    let mut n = [0u32; 6];
    for c in i.cols.iter().filter(|c| c.options.iter().any(|h| crate::purge::tuning(d, *h))) {
        for p in c.options.iter().filter_map(|h| d.items.get(h)) {
            for (h, v) in &p.stats {
                if let Some(k) = STATS.iter().position(|s| s == h).filter(|_| *v >= 5) {
                    n[k] += 1;
                }
            }
        }
    }
    let best = *n.iter().max()?;
    // Balanced tuning raises three stats by one, so it never reaches here. Two stats tied means it isn't readable.
    (best > 1 && n.iter().filter(|x| **x == best).count() == 1).then(|| n.iter().position(|x| *x == best).unwrap())
}

pub fn info(i: &Item, d: &Defs) -> Info {
    let stats = six(i);
    let mut arch = arch_plug(i, d);
    // Newer pieces without a readable plug: the two highest stats name the archetype, if they're a real pair.
    if arch.is_none() && i.gear_tier > 0 {
        let mut o: Vec<usize> = (0..6).collect();
        o.sort_by_key(|k| std::cmp::Reverse(stats[*k]));
        if stats[o[1]] > stats[o[2]] {
            arch = ARCHETYPES.iter().position(|a| a.1.contains(&o[0]) && a.1.contains(&o[1]));
        }
    }
    let mut roles = vec![];
    if let Some(a) = arch {
        let [x, y] = ARCHETYPES[a].1;
        roles = if stats[y] > stats[x] { vec![y, x] } else { vec![x, y] };
        // The third stat is the highest of the other four. A masterwork lifts the lowest three alike, so it stays on top.
        let rest: Vec<usize> = (0..6).filter(|k| !roles.contains(k)).collect();
        let top = rest.iter().map(|k| stats[*k]).max().unwrap_or(0);
        if top > 0 && rest.iter().filter(|k| stats[**k] == top).count() == 1 {
            roles.push(*rest.iter().find(|k| stats[**k] == top).unwrap());
        }
    }
    Info { arch, roles, tuned: if i.gear_tier >= 5 { tuned(i, d) } else { None }, stats }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Exotic {
    /// Whatever scores best, with or without one.
    #[default]
    Any,
    None,
    /// This exotic, by item hash.
    This(u32),
}

#[derive(Clone, Debug, Default)]
pub struct Want {
    pub class: u8,
    /// Up to three stats, most wanted first.
    pub focus: Vec<usize>,
    pub exotic: Exotic,
    /// An armor set and how many of its pieces, for its bonus.
    pub set: Option<(u32, u8)>,
}

#[derive(Clone, Debug)]
pub struct Build<'a> {
    pub pieces: Vec<&'a Item>,
    pub totals: [i64; 6],
    pub score: i64,
}

/// A stat stops counting at 200.
const CAP: i64 = 200;
const WEIGHTS: [i64; 3] = [6, 3, 2];

fn score(t: &[i64; 6], focus: &[usize]) -> i64 {
    let total: i64 = t.iter().map(|v| (*v).min(CAP)).sum();
    focus.iter().zip(WEIGHTS).map(|(k, w)| t[*k].min(CAP) * w).sum::<i64>() * 100 + total
}
fn piece_score(s: &[i64; 6], focus: &[usize]) -> i64 {
    focus.iter().zip(WEIGHTS).map(|(k, w)| s[*k] * w).sum::<i64>() * 100 + s.iter().sum::<i64>()
}

/// One piece that can go in a slot: its stats, and whether it's exotic and of the wanted set.
#[derive(Clone)]
struct Choice<'a> {
    item: &'a Item,
    stats: [i64; 6],
    exotic: bool,
    in_set: bool,
}

struct Search<'a> {
    pools: Vec<Vec<Choice<'a>>>,
    focus: Vec<usize>,
    need_set: usize,
    need_exotic: bool,
    how_many: usize,
    pick: Vec<Option<usize>>,
    best: Vec<Build<'a>>,
}

impl<'a> Search<'a> {
    fn walk(&mut self, n: usize, t: [i64; 6], exotics: u8, set: usize) {
        if n == self.pools.len() {
            if set < self.need_set || (self.need_exotic && exotics == 0) || self.pick.iter().all(|x| x.is_none()) {
                return;
            }
            let s = score(&t, &self.focus);
            if self.best.len() >= self.how_many && self.best.last().is_some_and(|b| b.score >= s) {
                return;
            }
            let pieces = self.pick.iter().enumerate().filter_map(|(k, x)| x.map(|x| self.pools[k][x].item)).collect();
            self.best.push(Build { pieces, totals: t, score: s });
            self.best.sort_by_key(|b| std::cmp::Reverse(b.score));
            self.best.truncate(self.how_many);
            return;
        }
        // A slot with nothing to wear is left empty; a slot with something is always filled.
        if self.pools[n].is_empty() {
            self.pick[n] = None;
            return self.walk(n + 1, t, exotics, set);
        }
        for k in 0..self.pools[n].len() {
            let (s, x, inset) = (self.pools[n][k].stats, self.pools[n][k].exotic, self.pools[n][k].in_set);
            if x && exotics > 0 {
                continue;
            }
            self.pick[n] = Some(k);
            self.walk(n + 1, std::array::from_fn(|i| t[i] + s[i]), exotics + x as u8, set + inset as usize);
        }
        self.pick[n] = None;
    }
}

/// The best few ways to wear five pieces for what's wanted. Uses the stats without mods, as they are now.
pub fn find<'a>(p: &'a Profile, w: &Want, how_many: usize) -> Vec<Build<'a>> {
    let focus: Vec<usize> = w.focus.iter().copied().filter(|k| *k < 6).take(3).collect();
    let mut pools = vec![];
    for slot in SLOTS {
        let mut all: Vec<Choice> = p
            .items
            .iter()
            .filter(|i| i.kind == ARMOR && i.bucket == slot && i.class == w.class)
            .map(|i| Choice { item: i, stats: six(i), exotic: i.tier == EXOTIC, in_set: w.set.is_some_and(|s| s.0 != 0 && i.set == s.0) })
            .filter(|x| match w.exotic {
                Exotic::None => !x.exotic,
                Exotic::This(h) => !x.exotic || x.item.hash == h,
                Exotic::Any => true,
            })
            .collect();
        // The same stats on two copies of the same thing: keep one, the one that's easiest to put on.
        all.sort_by_key(|x| (std::cmp::Reverse(piece_score(&x.stats, &focus)), !x.item.equipped, x.item.loc == crate::profile::Loc::Vault, x.item.id.clone()));
        let mut seen = std::collections::HashSet::new();
        all.retain(|x| seen.insert((x.stats, x.item.set, if x.exotic { x.item.hash } else { 0 })));
        // The few best of each kind are enough: legendary, exotic, and of the wanted set.
        let mut keep: Vec<Choice> = all.iter().filter(|x| !x.exotic && !x.in_set).take(10).cloned().collect();
        keep.extend(all.iter().filter(|x| x.exotic).take(4).cloned());
        keep.extend(all.iter().filter(|x| x.in_set).take(8).cloned());
        pools.push(keep);
    }
    let mut s = Search {
        pools,
        focus,
        need_set: w.set.map_or(0, |s| s.1 as usize),
        need_exotic: matches!(w.exotic, Exotic::This(_)),
        how_many,
        pick: vec![None; SLOTS.len()],
        best: vec![],
    };
    s.walk(0, [0; 6], 0, 0);
    s.best
}
/// Each set worn and how many pieces of it.
pub fn sets(b: &Build) -> Vec<(u32, u8)> {
    let mut m: HashMap<u32, u8> = HashMap::new();
    for i in b.pieces.iter().filter(|i| i.set != 0) {
        *m.entry(i.set).or_default() += 1;
    }
    let mut v: Vec<(u32, u8)> = m.into_iter().collect();
    v.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    v
}

pub fn stat_by_name(s: &str) -> Option<usize> {
    let s = s.trim().to_lowercase();
    // The names from before The Edge of Fate still work.
    let old = ["mobility", "resilience", "recovery", "discipline", "intellect", "strength"];
    STAT_NAMES.iter().position(|n| n.to_lowercase() == s || (s.len() > 2 && n.to_lowercase().starts_with(&s))).or_else(|| old.iter().position(|n| *n == s))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::defs::Def;
    use crate::profile::{Column, Loc};

    pub fn piece(id: &str, slot: usize, stats: [i64; 6], extra: impl FnOnce(&mut Item)) -> Item {
        let mut i = Item {
            id: id.into(),
            short: id.into(),
            hash: 7000 + slot as u32,
            look: 0,
            name: format!("Piece {id}"),
            ty: "Helmet".into(),
            kind: ARMOR,
            tier: 5,
            class: 2,
            dmg: 0,
            ammo: 0,
            bucket: SLOTS[slot],
            power: 300,
            gear_tier: 5,
            loc: Loc::Vault,
            equipped: false,
            locked: false,
            masterworked: false,
            crafted: false,
            transferable: true,
            set: 0,
            stats: STATS.iter().zip(stats).filter(|x| x.1 != 0).map(|(h, v)| (*h, v)).collect(),
            cols: vec![],
        };
        extra(&mut i);
        i
    }
    fn defs() -> Defs {
        let mut d = Defs::default();
        for (n, (name, _)) in ARCHETYPES.iter().enumerate() {
            d.items.insert(9000 + n as u32, Def { hash: 9000 + n as u32, name: name.to_string(), cat: "armor_archetypes".into(), ..Default::default() });
        }
        for (n, h) in STATS.iter().enumerate() {
            // A tuning mod: +5 to the tuned stat, -5 to another.
            d.items.insert(8000 + n as u32, Def { hash: 8000 + n as u32, name: "Tuning".into(), cat: "v900.tuning.mods".into(), stats: vec![(STATS[MELEE], 5), (*h, -5)], ..Default::default() });
        }
        d.items.insert(8100, Def { hash: 8100, name: "Balanced Tuning".into(), cat: "v900.tuning.mods".into(), stats: vec![(STATS[0], 1), (STATS[1], 1), (STATS[2], 1)], ..Default::default() });
        d
    }
    fn plug(i: &mut Item, h: u32) {
        i.cols.push(Column { socket: i.cols.len(), kind: crate::defs::Col::Other, active: h, options: vec![h] });
    }

    #[test]
    fn archetype_comes_from_the_plug() {
        let d = defs();
        // Grenadier, Super above Grenade on this one, Melee as its third stat.
        let i = piece("1", 0, [0, 0, 0, 25, 30, 20], |i| plug(i, 9000));
        let f = info(&i, &d);
        assert_eq!((f.name(), f.roles.clone()), ("Grenadier", vec![SUPER, GRENADE, MELEE]));
        // A masterwork adds to the three lowest stats alike; the third stat stays on top of them.
        let mw = piece("2", 0, [5, 5, 5, 30, 25, 20], |i| plug(i, 9000));
        assert_eq!(info(&mw, &d).roles, vec![GRENADE, SUPER, MELEE]);
    }
    #[test]
    fn without_a_plug_the_stats_tell() {
        let d = defs();
        let i = piece("1", 0, [0, 28, 0, 22, 0, 9], |_| {});
        assert_eq!(info(&i, &d).name(), "Siegebreaker");
        // Older armor has no archetype, and isn't guessed.
        let old = piece("2", 0, [10, 20, 12, 8, 6, 2], |i| i.gear_tier = 0);
        assert_eq!(info(&old, &d), Info { stats: [10, 20, 12, 8, 6, 2], ..Default::default() });
        // Two stats that aren't a pair aren't an archetype.
        assert_eq!(info(&piece("3", 0, [25, 30, 0, 0, 0, 5], |_| {}), &d).arch, None);
    }
    #[test]
    fn tuned_stat_is_read_from_the_tuning_socket() {
        let d = defs();
        let i = piece("1", 0, [0, 0, 0, 30, 25, 20], |i| {
            plug(i, 9000);
            i.cols.push(Column { socket: 9, kind: crate::defs::Col::Mod, active: 0, options: vec![8000, 8001, 8002, 8003, 8004, 8100] });
        });
        assert_eq!(info(&i, &d).tuned, Some(MELEE));
        let mut t4 = i.clone();
        t4.gear_tier = 4;
        assert_eq!(info(&t4, &d).tuned, None, "only Tier 5 has a tuned stat");
    }
    #[test]
    fn stat_names_old_and_new() {
        assert_eq!([stat_by_name("grenade"), stat_by_name("Discipline"), stat_by_name("sup"), stat_by_name("x")], [Some(GRENADE), Some(GRENADE), Some(SUPER), None]);
    }

    fn profile(items: Vec<Item>) -> Profile {
        Profile { items, ..Default::default() }
    }

    #[test]
    fn finds_the_best_five_for_the_focus() {
        let mut v = vec![];
        for s in 0..5 {
            v.push(piece(&format!("g{s}"), s, [0, 0, 0, 30, 25, 20], |_| {}));
            v.push(piece(&format!("w{s}"), s, [30, 25, 20, 0, 0, 0], |_| {}));
        }
        let p = profile(v);
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], ..Default::default() }, 3);
        assert_eq!(b[0].pieces.len(), 5);
        assert!(b[0].pieces.iter().all(|i| i.id.starts_with('g')));
        assert_eq!(b[0].totals, [0, 0, 0, 150, 125, 100]);
        let b = find(&p, &Want { class: 2, focus: vec![WEAPONS], ..Default::default() }, 3);
        assert_eq!(b[0].totals[WEAPONS], 150);
        // Another class wears none of it.
        assert!(find(&p, &Want { class: 0, focus: vec![WEAPONS], ..Default::default() }, 3).is_empty());
    }
    #[test]
    fn one_exotic_at_most_and_the_one_asked_for() {
        let mut v = vec![];
        for s in 0..5 {
            v.push(piece(&format!("l{s}"), s, [0, 0, 0, 20, 15, 10], |_| {}));
            v.push(piece(&format!("x{s}"), s, [0, 0, 0, 30, 25, 20], |i| {
                i.tier = EXOTIC;
                i.hash = 100 + s as u32;
            }));
        }
        let p = profile(v);
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], ..Default::default() }, 5);
        assert!(b.iter().all(|b| b.pieces.iter().filter(|i| i.tier == EXOTIC).count() == 1));
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], exotic: Exotic::This(102), ..Default::default() }, 5);
        assert!(b.iter().all(|b| b.pieces.iter().any(|i| i.hash == 102)));
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], exotic: Exotic::None, ..Default::default() }, 5);
        assert!(b.iter().all(|b| b.pieces.iter().all(|i| i.tier != EXOTIC)));
    }
    #[test]
    fn a_set_bonus_can_be_required() {
        let mut v = vec![];
        for s in 0..5 {
            v.push(piece(&format!("b{s}"), s, [0, 0, 0, 30, 25, 20], |_| {}));
            v.push(piece(&format!("s{s}"), s, [0, 0, 0, 20, 15, 10], |i| i.set = 55));
        }
        let p = profile(v);
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], set: Some((55, 4)), ..Default::default() }, 3);
        assert_eq!(b[0].pieces.iter().filter(|i| i.set == 55).count(), 4, "exactly what the bonus needs, the best in the last slot");
        assert_eq!(sets(&b[0]), vec![(55, 4)]);
    }
    #[test]
    fn copies_with_the_same_stats_count_once_and_equipped_wins() {
        let mut v = vec![piece("a", 0, [0, 0, 0, 30, 25, 20], |_| {}), piece("b", 0, [0, 0, 0, 30, 25, 20], |i| i.equipped = true)];
        v.push(piece("c", 1, [0, 0, 0, 30, 25, 20], |_| {}));
        let p = profile(v);
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE], ..Default::default() }, 5);
        assert_eq!(b.len(), 1, "a slot with nothing is left empty, and duplicates aren't separate builds");
        assert_eq!(b[0].pieces.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["b", "c"]);
    }
    #[test]
    fn many_pieces_stay_fast() {
        let mut v = vec![];
        let mut r = 7u64;
        for s in 0..5 {
            for n in 0..120 {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let st: [i64; 6] = std::array::from_fn(|k| ((r >> (k * 8)) % 31) as i64);
                v.push(piece(&format!("{s}-{n}"), s, st, |i| {
                    i.set = n % 4;
                    if n % 9 == 0 {
                        i.tier = EXOTIC;
                        i.hash = 500 + n;
                    }
                }));
            }
        }
        let p = profile(v);
        let t = std::time::Instant::now();
        let b = find(&p, &Want { class: 2, focus: vec![GRENADE, SUPER, CLASS], set: Some((2, 2)), ..Default::default() }, 5);
        assert_eq!(b.len(), 5);
        assert!(t.elapsed().as_secs_f32() < 3.0, "took {:?}", t.elapsed());
        assert!(b.windows(2).all(|w| w[0].score >= w[1].score));
    }
}
