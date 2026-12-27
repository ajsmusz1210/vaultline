//! How does this roll compare with what players run right now? Nothing here is a rating of its own: every answer is a
//! place in the live usage numbers (`community::Pop`), or on light.gg's masterwork numbers.
//!
//! Five parts per mode: barrel, magazine, slot 3, slot 4, masterwork. A barrel, magazine or masterwork counts when it's one
//! of the two most used on that gun. Slots 3 and 4 count together, when the pair is one of the two most used pairs.
use crate::community::{masterwork_stat, Community, Pop, MODES, PVE, PVP};
use crate::defs::{Col, Defs};
use crate::profile::Item;

/// How many of the most used count as best in slot. The player's choice.
const BEST: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Level {
    /// Neither trait is part of one of the two most used pairs.
    #[default]
    None,
    /// At least one is.
    Half,
    /// All five parts are best in slot.
    God,
}

/// Compared left to right: a whole top pair (the player's choice: the right perks matter more than the right barrel), parts
/// that are best in slot, share of the pair, share of the other parts, then the gear itself.
pub type Score = [f32; 5];

#[derive(Clone, Debug, Default)]
pub struct Mode {
    pub level: Level,
    /// Which of the five parts are best in slot.
    pub got: [bool; 5],
    /// The two most used barrels and magazines this gun can have, with their share of players.
    pub best: [Vec<(u32, f32)>; 2],
    /// The two most used pairs this gun can have.
    pub pairs: Vec<(Vec<u32>, f32)>,
    /// The traits to select on this copy: a whole top pair, or the one part of a pair it has.
    pub pick: Vec<u32>,
    /// Share of players running exactly the picked pair.
    pub share: Option<f32>,
    pub score: Score,
    /// The database has enough copies of this gun in this mode.
    pub ranked: bool,
    /// The origin traits most used, where the gun has a choice. For information only.
    pub origin: Vec<u32>,
    /// The masterworks that count, most used first.
    pub mw: Vec<(&'static str, f32)>,
}
impl Mode {
    pub fn count(&self) -> usize {
        self.got.iter().filter(|x| **x).count()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Verdict {
    pub modes: [Mode; 2],
    /// The stats its masterwork can raise. Only crafted guns have more than one.
    pub mw: Vec<&'static str>,
    /// It has the single most used masterwork for a mode.
    pub top_mw: bool,
    /// The database covers this gun in at least one mode.
    pub known: bool,
}
impl Verdict {
    /// Best in slot in all five parts for PvE and PvP, with the most popular masterwork.
    pub fn perfect(&self) -> bool {
        self.top_mw && self.modes.iter().all(|m| m.level == Level::God)
    }
}

pub fn trait_cols(i: &Item, d: &Defs) -> Vec<Vec<u32>> {
    i.cols.iter().filter(|c| c.kind == Col::Trait).map(|c| c.options.iter().map(|h| d.canon(*h)).collect()).collect()
}

/// Can all these perks be active at once, each from its own column?
pub fn can_make(want: &[u32], cols: &[Vec<u32>]) -> bool {
    fn go(w: &[u32], cols: &[Vec<u32>], used: u32) -> bool {
        let Some((f, rest)) = w.split_first() else { return true };
        cols.iter().enumerate().any(|(n, c)| used >> n & 1 == 0 && c.contains(f) && go(rest, cols, used | 1 << n))
    }
    want.len() <= cols.len() && cols.len() < 32 && go(want, cols, 0)
}

/// What this copy offers in each of the four slots.
pub fn four(i: &Item, d: &Defs) -> Option<[Vec<u32>; 4]> {
    let all = |k: Col| -> Vec<Vec<u32>> { i.cols.iter().filter(|c| c.kind == k).map(|c| c.options.iter().map(|h| d.canon(*h)).collect()).collect() };
    let mut t = trait_cols(i, d).into_iter();
    let (a, b, more) = (t.next()?, t.next()?, t.next());
    if more.is_some() {
        return None;
    }
    let first = |k: Col| all(k).into_iter().next().unwrap_or_default();
    Some([first(Col::Barrel), first(Col::Mag), a, b])
}

/// Which traits this gun can roll in each of its two trait slots.
fn pool(i: &Item, d: &Defs) -> Option<[Vec<u32>; 2]> {
    let mut v = d.items.get(&i.hash)?.sockets.iter().filter_map(|s| d.plug_sets.get(&s.random).or_else(|| d.plug_sets.get(&s.reuse))).filter(|l| l.first().is_some_and(|f| d.col(f.0) == Col::Trait)).map(|l| l.iter().map(|p| d.canon(p.0)).collect());
    let r = [v.next()?, v.next()?];
    v.next().is_none().then_some(r)
}

/// Everything of one kind this version of the gun can roll. Empty when Bungie's data doesn't say.
fn can_roll(i: &Item, d: &Defs, k: Col) -> Vec<u32> {
    let Some(q) = d.items.get(&i.hash) else { return vec![] };
    q.sockets.iter().flat_map(|s| [d.plug_sets.get(&s.random), d.plug_sets.get(&s.reuse)]).flatten().flatten().filter(|p| d.col(p.0) == k).map(|p| d.canon(p.0)).collect()
}

/// The pairs players run that this version can have, most used first. `all` is what each slot can roll.
pub fn pairs<'a>(p: &'a Pop, all: &[Vec<u32>; 4]) -> Vec<(&'a [u32], f32)> {
    let fits = |t: &[u32]| t.len() == 2 && (0..2).all(|n| all[n + 2].is_empty() || all[n + 2].contains(&t[n]));
    let mut l: Vec<_> = p.pairs.iter().filter(|x| fits(&x.0)).map(|x| (x.0.as_slice(), x.1)).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l
}
pub fn all_rolls(i: &Item, d: &Defs) -> [Vec<u32>; 4] {
    let (a, b) = pool(i, d).map_or_else(Default::default, |[a, b]| (a, b));
    [can_roll(i, d, Col::Barrel), can_roll(i, d, Col::Mag), a, b]
}

pub fn judge(i: &Item, d: &Defs, c: &Community) -> Verdict {
    let mut v = Verdict::default();
    let Some(own) = four(i, d) else { return v };
    let all = all_rolls(i, d);
    for h in i.cols.iter().filter(|c| c.kind == Col::Masterwork).flat_map(|c| &c.options) {
        if let Some(s) = masterwork_stat(d.name(*h)).filter(|s| !v.mw.contains(s)) {
            v.mw.push(s);
        }
    }
    let origins: Vec<u32> = i.cols.iter().filter(|c| c.kind == Col::Origin).flat_map(|c| &c.options).map(|h| d.canon(*h)).collect();
    for m in [PVE, PVP] {
        let o = &mut v.modes[m];
        // The database grades its own numbers. Its two lowest grades mean fewer than 30 independent copies.
        let Some(p) = c.pop[m].get(&i.hash).filter(|p| p.trusted) else { continue };
        // The numbers cover every version of a gun, so parts this version can't have are left out.
        o.pairs = pairs(p, &all).into_iter().take(BEST).map(|(t, x)| (t.to_vec(), x)).collect();
        if o.pairs.is_empty() {
            continue;
        }
        o.ranked = true;
        let mut other = 0.0;
        for n in 0..2 {
            let mut l: Vec<(u32, f32)> = p.cols[n].iter().copied().filter(|x| all[n].is_empty() || all[n].contains(&x.0) || own[n].contains(&x.0)).collect();
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            l.truncate(BEST);
            let hit = l.iter().find(|x| own[n].contains(&x.0));
            // A part the gun doesn't have, or that nobody has numbers on, can't be wrong.
            o.got[n] = hit.is_some() || l.is_empty() || own[n].is_empty();
            other += hit.map_or(0.0, |x| x.1);
            o.best[n] = l;
        }
        let whole = o.pairs.iter().find(|(t, _)| own[2].contains(&t[0]) && own[3].contains(&t[1]));
        if let Some((t, x)) = whole {
            (o.got[2], o.got[3], o.pick, o.share) = (true, true, t.clone(), Some(*x));
        } else if let Some((n, h)) = o.pairs.iter().flat_map(|(t, _)| [(0, t[0]), (1, t[1])]).find(|(n, h)| own[n + 2].contains(h)) {
            // Half of a top pair. The other half would have to be part of the same pair, so only one counts.
            o.got[n + 2] = true;
            o.pick = vec![h];
        }
        let (mw, _) = c.masterworks(i.hash, m);
        let hit = mw.iter().take(BEST).position(|x| v.mw.contains(&x.0));
        o.got[4] = hit.is_some() || mw.is_empty();
        other += hit.map_or(0.0, |n| mw[n].1);
        v.top_mw |= hit == Some(0);
        o.mw = mw.into_iter().take(BEST).collect();
        o.level = if o.got == [true; 5] { Level::God } else if o.got[2] || o.got[3] { Level::Half } else { Level::None };
        // Trait shares also break ties between two copies that each have half of a pair.
        let half = o.pick.first().filter(|_| o.share.is_none()).map_or(0.0, |h| o.pairs.iter().filter(|(t, _)| t.contains(h)).map(|x| x.1).fold(0.0, f32::max) / 100.0);
        o.score = [o.share.is_some() as u8 as f32, o.count() as f32, o.share.unwrap_or(half), other, i.gear_tier as f32 + if i.masterworked { 0.5 } else { 0.0 }];
        if p.origin.len() > 1 {
            let mut l = p.origin.clone();
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            o.origin = l.iter().map(|x| x.0).filter(|h| origins.contains(h)).take(1).collect();
        }
        v.known = true;
    }
    v
}

pub const PARTS: [&str; 5] = ["barrel", "magazine", "slot 3", "slot 4", "masterwork"];

pub fn names(d: &Defs, h: &[u32]) -> String {
    h.iter().map(|x| d.name(*x)).collect::<Vec<_>>().join(" + ")
}

fn pct(x: f32) -> String {
    if x < 0.01 { "under 1%".into() } else { format!("{:.0}%", x * 100.0) }
}

/// One line per mode, for text output.
pub fn line(m: usize, v: &Mode, d: &Defs) -> String {
    if !v.ranked {
        return format!("{}: no data", MODES[m]);
    }
    let mut s = format!("{}: {}/5{}", MODES[m], v.count(), if v.level == Level::God { ", god roll" } else { "" });
    if let Some(x) = v.share {
        s += &format!(" - {}, {} of players run that pair", names(d, &v.pick), pct(x));
    } else if !v.pick.is_empty() {
        s += &format!(" - has {}, half of a top pair", names(d, &v.pick));
    }
    let miss: Vec<&str> = PARTS.into_iter().zip(v.got).filter(|x| !x.1).map(|x| x.0).collect();
    if !miss.is_empty() {
        s += &format!("; missing {}", miss.join(", "));
    }
    let one = |l: &[(u32, f32)]| l.iter().map(|(h, x)| format!("{} {}", d.name(*h), pct(*x))).collect::<Vec<_>>().join(" or ");
    s += &format!("\n    Most used: {}", v.pairs.iter().map(|(t, x)| format!("{} {}", names(d, t), pct(*x))).collect::<Vec<_>>().join("; "));
    for l in v.best.iter().filter(|l| !l.is_empty()) {
        s += &format!("; {}", one(l));
    }
    if !v.mw.is_empty() {
        s += &format!("; masterwork {}", v.mw.iter().map(|(n, x)| if *x > 0.0 { format!("{n} {}", pct(*x)) } else { n.to_string() }).collect::<Vec<_>>().join(" or "));
    }
    s
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::defs::tests::mini;
    use crate::profile::tests::mini_profile;

    pub const GOOD: &str = "900000000010"; // Alpha or Beta | Delta
    pub const BAD: &str = "910000000010"; // Beta | Epsilon

    /// On the test pistol players run Alpha + Delta most, then Gamma + Delta.
    pub fn usage() -> Pop {
        Pop { rank: 1, of: 9, copies: 500, trusted: true, stale: false, pairs: vec![(vec![201, 301], 0.6), (vec![203, 301], 0.3), (vec![202, 302], 0.1)], cols: [vec![(401, 0.7), (402, 0.3)], vec![(411, 1.0)]], origin: vec![] }
    }
    pub fn both() -> Community {
        let mut c = Community::default();
        c.pop[PVE].insert(10, usage());
        c.pop[PVP].insert(10, usage());
        c
    }
    /// The same, with light.gg saying which masterworks are popular.
    pub fn with_mw(l: &[(&'static str, f32)]) -> Community {
        let c = both();
        c.light.write().unwrap().insert(10, l.to_vec());
        c
    }
    fn set(i: &mut Item, socket: usize, o: Vec<u32>) {
        i.cols.iter_mut().find(|c| c.socket == socket).unwrap().options = o;
    }

    #[test]
    fn needs_separate_columns() {
        assert!(can_make(&[1, 2], &[vec![1, 3], vec![2]]));
        assert!(can_make(&[1, 2], &[vec![1, 2], vec![1]]), "tries every assignment");
        assert!(!can_make(&[1, 2], &[vec![1, 2], vec![3]]), "both perks share one column");
        assert!(!can_make(&[1, 2], &[vec![1]]));
    }
    #[test]
    fn all_five_make_a_god_roll_and_the_top_masterwork_makes_it_gold() {
        let (d, p) = (mini(), mini_profile());
        let i = p.find(GOOD).unwrap(); // its masterwork is Range
        let v = judge(i, &d, &with_mw(&[("Range", 0.4), ("Handling", 0.3), ("Stability", 0.2)]));
        assert!(v.perfect() && v.modes[PVE].got == [true; 5] && v.mw == ["Range"]);
        assert_eq!((names(&d, &v.modes[PVE].pick), v.modes[PVE].share), ("Alpha Trait + Delta Trait".into(), Some(0.6)));
        let v = judge(i, &d, &with_mw(&[("Handling", 0.4), ("Range", 0.3), ("Stability", 0.2)]));
        assert!(v.modes.iter().all(|m| m.level == Level::God) && !v.perfect(), "2nd most popular: both god rolls, not gold");
        let v = judge(i, &d, &with_mw(&[("Handling", 0.4), ("Stability", 0.3), ("Range", 0.2)]));
        assert!(v.modes[PVE].level == Level::Half && v.modes[PVE].got == [true, true, true, true, false]);
        assert!(line(PVE, &v.modes[PVE], &d).starts_with("PvE: 4/5 - Alpha Trait + Delta Trait, 60% of players run that pair; missing masterwork\n"));
    }
    #[test]
    fn one_side_only() {
        let (d, p) = (mini(), mini_profile());
        let mut c = both();
        c.pop[PVP].get_mut(&10).unwrap().pairs = vec![(vec![202, 302], 0.6), (vec![201, 302], 0.3)];
        let v = judge(p.find(GOOD).unwrap(), &d, &c);
        assert_eq!((v.modes[PVE].level, v.modes[PVP].level, v.modes[PVP].got), (Level::God, Level::Half, [true, true, true, false, true]));
    }
    #[test]
    fn traits_count_as_a_pair() {
        let (d, p) = (mini(), mini_profile());
        let mut i = p.find(GOOD).unwrap().clone();
        let mut c = both();
        // Alpha is in the top pair and Epsilon in the second, but nobody pairs Alpha with Epsilon.
        c.pop[PVE].get_mut(&10).unwrap().pairs = vec![(vec![201, 301], 0.6), (vec![202, 302], 0.3), (vec![201, 302], 0.01)];
        set(&mut i, 3, vec![201]);
        set(&mut i, 4, vec![302]);
        let v = judge(&i, &d, &c);
        assert_eq!((v.modes[PVE].level, v.modes[PVE].got[2], v.modes[PVE].got[3]), (Level::Half, true, false), "two good perks that don't go together count as one");
        set(&mut i, 3, vec![201, 202]);
        assert_eq!(judge(&i, &d, &c).modes[PVE].pick, [202, 302], "both perks to choose from: the pair that works");
        let v = judge(p.find(BAD).unwrap(), &d, &both());
        assert!(v.known && v.modes.iter().all(|m| m.level == Level::None), "third most used");
    }
    #[test]
    fn parts_this_version_cant_have_are_skipped() {
        let (d, p) = (mini(), mini_profile());
        let mut c = both();
        c.pop[PVE].get_mut(&10).unwrap().pairs = vec![(vec![301, 201], 0.5), (vec![201, 301], 0.3), (vec![203, 301], 0.1)];
        assert_eq!(judge(p.find(GOOD).unwrap(), &d, &c).modes[PVE].share, Some(0.3), "301 can't roll in slot 3");
    }
    #[test]
    fn no_data_is_never_a_bad_roll() {
        let (d, p) = (mini(), mini_profile());
        let i = p.find(BAD).unwrap();
        assert!(!judge(i, &d, &Community::default()).known);
        let mut c = both();
        c.pop[PVE].get_mut(&10).unwrap().trusted = false;
        let v = judge(i, &d, &c);
        assert!(v.known && !v.modes[PVE].ranked && v.modes[PVP].ranked);
        c.pop[PVP].get_mut(&10).unwrap().trusted = false;
        assert!(!judge(i, &d, &c).known);
        let mut one = i.clone();
        one.cols.retain(|c| c.socket != 4);
        assert!(!judge(&one, &d, &both()).known, "a perk slot that couldn't be read");
    }
    #[test]
    fn a_change_in_the_numbers_changes_the_grade() {
        let (d, p) = (mini(), mini_profile());
        let i = p.find(BAD).unwrap();
        let mut c = both();
        assert_eq!(judge(i, &d, &c).modes[PVE].level, Level::None);
        c.pop[PVE].get_mut(&10).unwrap().pairs = vec![(vec![202, 302], 0.7), (vec![201, 301], 0.2)];
        assert!(judge(i, &d, &c).modes[PVE].got[2..4] == [true, true], "the meta moved");
    }
}
