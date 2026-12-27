//! Which guns to keep. Three copies of a gun at most: a perfect one, a PvE one and a PvP one.
use crate::community::{base_name, Community, MODES, PVE, PVP};
use crate::defs::{Defs, ARMOR, EXOTIC, WEAPON};
use crate::judge::{judge, Level, Score, Verdict, PARTS};
use crate::memory::Memory;
use crate::profile::{Item, Profile};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Mark {
    /// Five out of five for PvE and for PvP, with the most popular masterwork.
    Perfect,
    /// The best copy owned for PvE: a god roll if there is one, or else the closest.
    Pve,
    /// The same for PvP.
    Pvp,
    /// Armor that no other piece beats.
    Best,
    Shard,
    /// Kept whatever its roll: exotic, equipped, in a loadout or build, crafted, or tagged keep.
    InUse,
    /// The usage database has no data on it.
    Unknown,
    /// One gun is the best copy for PvE and for PvP. Last, because the window knows marks by number.
    Both,
}
impl Mark {
    /// Does it belong in this mark's list? A gun that's best for both is in the PvE and the PvP one.
    pub fn is_in(self, list: Mark) -> bool {
        self == list || self == Mark::Both && matches!(list, Mark::Pve | Mark::Pvp)
    }
}

pub const MARKS: [(Mark, &str, &str); 8] = [
    (Mark::Perfect, "perfect", "Perfect 5/5"),
    (Mark::Pve, "pve", "PvE"),
    (Mark::Pvp, "pvp", "PvP"),
    (Mark::Best, "best", "Best armor"),
    (Mark::Shard, "shard", "Shard"),
    (Mark::InUse, "inuse", "Kept for you"),
    (Mark::Unknown, "unknown", "No data"),
    (Mark::Both, "both", "PvE and PvP"),
];

pub struct Row<'a> {
    pub item: &'a Item,
    pub mark: Mark,
    pub why: String,
    pub verdict: Verdict,
    /// How many of this gun are owned, all versions. 0 for armor.
    pub copies: usize,
}

fn protection(i: &Item, m: &Memory, used: &HashSet<&str>) -> Option<&'static str> {
    if i.tier == EXOTIC {
        Some("Exotic")
    } else if m.tag(&i.id) == Some("keep") {
        Some("You marked it keep")
    } else if i.equipped {
        Some("Equipped")
    } else if used.contains(i.id.as_str()) {
        Some("In a loadout or build")
    } else if i.crafted {
        Some("Crafted")
    } else {
        None
    }
}

fn order(a: &Score, b: &Score) -> std::cmp::Ordering {
    a.iter().zip(b).map(|(x, y)| x.total_cmp(y)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
}
fn add(a: Score, b: Score) -> Score {
    std::array::from_fn(|n| a[n] + b[n])
}

pub fn sort<'a>(p: &'a Profile, d: &Defs, c: &Community, m: &Memory) -> Vec<Row<'a>> {
    let mut used: HashSet<&str> = p.chars.iter().flat_map(|c| c.loadouts.iter().flatten()).map(|s| s.as_str()).collect();
    used.extend(m.builds.iter().flat_map(|b| b.items.iter()).map(|i| i.id.as_str()));
    let mut out = vec![];

    let mut guns: HashMap<_, Vec<(&Item, Verdict)>> = HashMap::new();
    for i in p.items.iter().filter(|i| i.kind == WEAPON) {
        guns.entry((base_name(&i.name), i.ty.as_str(), i.dmg)).or_default().push((i, judge(i, d, c)));
    }
    for (_, g) in guns {
        let junk = |i: &Item| m.tag(&i.id) == Some("junk");
        let god = |v: &Verdict, n: usize| v.modes[n].level == Level::God;
        // Higher is better. Among equals, one that stays anyway, then power, then a fixed order so it never flips.
        let better = |(a, x): &(&Item, Score), (b, y): &(&Item, Score)| {
            let used = |i: &Item| protection(i, m, &used).is_some();
            order(x, y).then(used(a).cmp(&used(b))).then(a.power.cmp(&b.power)).then(b.id.cmp(&a.id))
        };
        let live: Vec<&(&Item, Verdict)> = g.iter().filter(|(i, _)| !junk(i)).collect();
        let mut role: HashMap<&str, (Mark, String)> = HashMap::new();
        // Which kept copies cover each mode.
        let mut covers: [Vec<&Item>; 2] = Default::default();

        // 1. The best perfect gun.
        let both = live.iter().filter(|(_, v)| v.perfect()).map(|(i, v)| (*i, add(v.modes[PVE].score, v.modes[PVP].score))).max_by(better).map(|x| x.0);
        if let Some(i) = both {
            role.insert(&i.id, (Mark::Perfect, "5/5 for PvE and PvP, with the most popular masterwork".into()));
            covers.iter_mut().for_each(|c| c.push(i));
        }
        // 2. A different gun for PvE and another for PvP. Filling both places comes first, then the scores.
        let rest = |n: usize| -> Vec<(&Item, Score)> {
            let mut l: Vec<_> = live.iter().filter(|(i, v)| god(v, n) && both.is_none_or(|b| b.id != i.id)).map(|(i, v)| (*i, v.modes[n].score)).collect();
            l.sort_by(|a, b| better(b, a));
            l
        };
        let (e, p2) = (rest(PVE), rest(PVP));
        let two = |a: Option<&(&Item, Score)>, b: Option<&(&Item, Score)>| (a.is_some() as u8 + b.is_some() as u8, add(a.map_or([0.0; 5], |x| x.1), b.map_or([0.0; 5], |x| x.1)));
        let mut pair = (None, None);
        for a in e.iter().map(Some).chain([None]) {
            for b in p2.iter().map(Some).chain([None]) {
                let same = matches!((a, b), (Some(a), Some(b)) if a.0.id == b.0.id);
                let (x, y) = (two(a, b), two(pair.0, pair.1));
                if !same && (x.0 > y.0 || (x.0 == y.0 && order(&x.1, &y.1).is_gt())) {
                    pair = (a, b);
                }
            }
        }
        for (n, x) in [(PVE, pair.0), (PVP, pair.1)] {
            if let Some((i, _)) = x {
                role.insert(&i.id, ([Mark::Pve, Mark::Pvp][n], format!("{} god roll, 5/5{}", MODES[n], if live.iter().any(|(q, v)| q.id == i.id && god(v, 1 - n)) { format!(". 5/5 for {} too", MODES[1 - n]) } else { String::new() })));
                covers[n].push(i);
            }
        }
        // One gun can hold both god rolls without being perfect. It covers the other mode too.
        for n in [PVE, PVP] {
            if covers[n].is_empty() {
                covers[n].extend([pair.0, pair.1].into_iter().flatten().map(|x| x.0).filter(|i| live.iter().any(|(q, v)| q.id == i.id && god(v, n))));
            }
        }
        for r in role.values_mut().filter(|r| matches!(r.0, Mark::Pve | Mark::Pvp)) {
            if covers.iter().all(|c| c.len() == 1) && covers[PVE][0].id == covers[PVP][0].id {
                r.0 = Mark::Both;
            }
        }
        // 3. The closest copy stands in while a mode has no god roll at all, if it has any part of a top pair.
        for n in [PVE, PVP] {
            if !covers[n].is_empty() {
                continue;
            }
            let half = live.iter().filter(|(_, v)| v.modes[n].level == Level::Half).map(|(i, v)| (*i, v.modes[n].score)).max_by(better);
            if let Some((i, _)) = half {
                covers[n].push(i);
                let v = &g.iter().find(|(q, _)| q.id == i.id).unwrap().1.modes[n];
                let miss: Vec<&str> = PARTS.into_iter().zip(v.got).filter(|x| !x.1).map(|x| x.0).collect();
                let say = format!("Best {} copy, {}/5, missing {}", MODES[n], v.count(), miss.join(", "));
                role.entry(&i.id)
                    .and_modify(|r| {
                        // Already the best for the other mode, so it's both.
                        r.0 = Mark::Both;
                        r.1 += &format!(". {say}");
                    })
                    .or_insert(([Mark::Pve, Mark::Pvp][n], say));
            }
        }

        // 4. If that leaves nothing at all, the closest copy stays anyway: the player asked never to lose the last one.
        if role.is_empty() && !live.iter().any(|(i, _)| protection(i, m, &used).is_some()) {
            let total = |v: &Verdict| [PVE, PVP].map(|n| v.modes[n].score).into_iter().max_by(order).unwrap_or_default();
            if let Some((i, _)) = live.iter().filter(|(_, v)| v.known).map(|(i, v)| (*i, total(v))).max_by(better) {
                let v = &g.iter().find(|(q, _)| q.id == i.id).unwrap().1;
                let n: Vec<String> = [PVE, PVP].iter().filter(|n| v.modes[**n].ranked).map(|n| format!("{}/5 for {}", v.modes[*n].count(), MODES[*n])).collect();
                // It goes with the mode it has more parts for. A mode without data has none.
                let mark = match v.modes[PVE].count().cmp(&v.modes[PVP].count()) {
                    std::cmp::Ordering::Greater => Mark::Pve,
                    std::cmp::Ordering::Less => Mark::Pvp,
                    _ => Mark::Both,
                };
                role.insert(&i.id, (mark, format!("Your best copy: {}. Neither trait is part of a top pair, so look for a new one", n.join(", "))));
            }
        }

        let copies = g.len();
        for (i, v) in &g {
            let (mark, why) = if junk(i) {
                (Mark::Shard, "You marked it junk".to_string())
            } else if let Some(r) = role.remove(i.id.as_str()) {
                r
            } else if let Some(w) = protection(i, m, &used) {
                (Mark::InUse, w.to_string())
            } else if !v.known {
                (Mark::Unknown, "No data: too few players use this gun right now".to_string())
            } else {
                let mut l: Vec<&str> = [PVE, PVP].iter().filter(|n| v.modes[**n].level > Level::None).flat_map(|n| &covers[*n]).map(|i| i.short.as_str()).collect();
                l.sort_unstable();
                l.dedup();
                let n: Vec<String> = [PVE, PVP].iter().filter(|n| v.modes[**n].ranked).map(|n| format!("{}/5 {}", v.modes[*n].count(), MODES[*n])).collect();
                let n = n.join(", ");
                // Say so when the pair is what decided, or a 4/5 that loses to a 3/5 looks like a mistake.
                let paired = |i: &Item, n: usize| g.iter().any(|(q, v)| q.id == i.id && v.modes[n].share.is_some());
                let lost: Vec<usize> = [PVE, PVP].into_iter().filter(|n| v.modes[*n].level > Level::None).collect();
                let lacks = !lost.is_empty() && lost.iter().all(|n| v.modes[*n].share.is_none() && covers[*n].iter().any(|i| paired(i, *n)));
                let what = if v.modes.iter().all(|m| m.level == Level::None) {
                    format!("{n}. Neither trait is part of a top pair")
                } else {
                    format!("{n}. You keep {}{}: {}", if l.len() == 1 { "a better copy" } else { "better copies" }, if lacks { " with a top perk pair" } else { "" }, l.iter().map(|s| format!("#{s}")).collect::<Vec<_>>().join(", "))
                };
                (Mark::Shard, what)
            };
            out.push(Row { item: i, mark, why, verdict: v.clone(), copies });
        }
    }

    // Armor: only pieces beaten on every stat by the same kind of piece.
    let mut groups: HashMap<_, Vec<&Item>> = HashMap::new();
    for i in p.items.iter().filter(|i| i.kind == ARMOR) {
        groups.entry((i.class, i.bucket, i.set, if i.tier == EXOTIC { i.hash } else { 0 }, i.tier)).or_default().push(i);
    }
    for (_, mut g) in groups {
        g.sort_by_key(|i| (Reverse(i.gear_tier), Reverse(i.stats.iter().map(|s| s.1).sum::<i64>()), Reverse(i.masterworked), i.id.clone()));
        let mut kept: Vec<&Item> = g.iter().copied().filter(|i| protection(i, m, &used).is_some()).collect();
        for i in g {
            let beats = |k: &&&Item| {
                k.id != i.id
                    && k.gear_tier >= i.gear_tier
                    && !i.stats.is_empty()
                    && same_tuning(k, i, d)
                    // A masterwork raises stats, so it can't be what makes the other piece win.
                    && (!k.masterworked || i.masterworked)
                    && i.stats.iter().all(|(s, v)| k.stats.iter().any(|(ks, kv)| ks == s && kv >= v))
            };
            let (mark, why) = if m.tag(&i.id) == Some("junk") {
                (Mark::Shard, "You marked it junk".into())
            } else if let Some(w) = protection(i, m, &used) {
                (Mark::InUse, w.to_string())
            } else if let Some(k) = kept.iter().find(beats) {
                (Mark::Shard, format!("#{} matches or beats it on every stat", k.short))
            } else {
                kept.push(i);
                (Mark::Best, "No other piece of this set beats it on every stat".into())
            };
            out.push(Row { item: i, mark, why, verdict: Verdict::default(), copies: 0 });
        }
    }
    out.sort_by(|a, b| (a.item.kind != WEAPON, &a.item.name, a.mark, &a.item.id).cmp(&(b.item.kind != WEAPON, &b.item.name, b.mark, &b.item.id)));
    out
}

/// Tier 5 armor can raise one particular stat, fixed per piece. Unless that's readable and equal, the pieces differ.
fn same_tuning(a: &Item, b: &Item, d: &Defs) -> bool {
    let t = |i: &Item| -> Vec<u32> {
        let mut v: Vec<u32> = i.cols.iter().filter(|c| c.options.iter().any(|h| tuning(d, *h))).flat_map(|c| c.options.clone()).collect();
        v.sort_unstable();
        v
    };
    b.gear_tier < 5 || {
        let x = t(a);
        x.len() > 1 && x == t(b)
    }
}

pub fn tuning(d: &Defs, h: u32) -> bool {
    d.items.get(&h).is_some_and(|i| i.cat.contains("tuning"))
}

/// What "send me a batch" may bring over: unlocked guns and armor marked for sharding.
pub fn batch<'a>(rows: &'a [Row<'a>]) -> impl Iterator<Item = &'a Row<'a>> {
    rows.iter().filter(|r| r.mark == Mark::Shard && !r.item.locked && r.item.loc == crate::profile::Loc::Vault)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::community::Pop;
    use crate::defs::tests::mini;
    use crate::judge::tests::{both, usage, with_mw, BAD, GOOD};
    use crate::memory::{Build, BuildItem, Tag};
    use crate::profile::tests::mini_profile;
    use crate::profile::Loc;

    /// Only the two vault pistols, so nothing else competes.
    fn two() -> Profile {
        let mut p = mini_profile();
        p.items.retain(|i| i.hash != 10 || i.id == GOOD || i.id == BAD);
        p
    }
    /// Every gun here has the most popular masterwork.
    fn best_mw() -> Community {
        with_mw(&[("Range", 0.6), ("Handling", 0.3)])
    }
    /// Every gun here has the second most popular one.
    fn second_mw() -> Community {
        with_mw(&[("Handling", 0.6), ("Range", 0.3)])
    }
    fn mark(p: &Profile, c: &Community, m: &Memory, id: &str) -> (Mark, String) {
        let r = sort(p, &mini(), c, m);
        assert_eq!(r.len(), p.items.iter().filter(|i| i.kind == WEAPON || i.kind == ARMOR).count(), "every item gets exactly one mark");
        let x = r.iter().find(|r| r.item.id == id).unwrap();
        (x.mark, x.why.clone())
    }
    fn at<'a>(p: &'a mut Profile, id: &str) -> &'a mut Item {
        p.items.iter_mut().find(|i| i.id == id).unwrap()
    }
    fn none() -> Memory {
        Memory::default()
    }

    #[test]
    fn keeps_one_with_both_one_for_pve_and_one_for_pvp() {
        let mut p = two();
        for n in 0..6 {
            let mut i = p.find(GOOD).unwrap().clone();
            i.id = format!("98000000{n:04}");
            i.gear_tier = n;
            p.items.push(i);
        }
        let d = mini();
        let c = best_mw();
        let r = sort(&p, &d, &c, &none());
        let kept: Vec<_> = r.iter().filter(|r| r.item.hash == 10 && r.mark != Mark::Shard).collect();
        let mut marks: Vec<Mark> = kept.iter().map(|r| r.mark).collect();
        marks.sort();
        assert_eq!(marks, [Mark::Perfect, Mark::Pve, Mark::Pvp], "seven good copies: one of each stays");
        assert_eq!(kept.iter().find(|r| r.mark == Mark::Perfect).unwrap().item.gear_tier, 5, "the best one is the gold one");
        // Now players run something else in PvP: the PvP copy is a different gun, and exactly two stay.
        let mut c = best_mw();
        let mut u = usage();
        u.pairs = vec![(vec![202, 302], 0.6)];
        c.pop[PVP].insert(10, u);
        let r = sort(&p, &d, &c, &none());
        let kept: Vec<_> = r.iter().filter(|r| r.item.hash == 10 && r.mark != Mark::Shard).map(|r| (r.item.id.as_str(), r.mark)).collect();
        assert_eq!(kept.len(), 2);
        assert!(kept.contains(&(BAD, Mark::Pvp)));
        assert_eq!(kept.iter().filter(|k| k.1 == Mark::Pve).count(), 1);
    }
    #[test]
    fn between_two_god_rolls_the_pair_more_players_run_wins() {
        let mut p = two();
        let mut other = p.find(GOOD).unwrap().clone();
        other.id = "990000000010".into();
        other.gear_tier = 5;
        other.masterworked = true;
        other.cols.iter_mut().find(|c| c.socket == 3).unwrap().options = vec![203];
        p.items.push(other);
        assert_eq!(mark(&p, &best_mw(), &none(), GOOD).0, Mark::Perfect, "60% against 30%, whatever the tier");
        assert_ne!(mark(&p, &best_mw(), &none(), "990000000010").0, Mark::Perfect);
    }
    #[test]
    fn without_a_perfect_copy_only_two_stay() {
        let mut p = two();
        for n in 0..4 {
            let mut i = p.find(GOOD).unwrap().clone();
            i.id = format!("98000000{n:04}");
            p.items.push(i);
        }
        let d = mini();
        let count = |c: &Community, m: Mark| sort(&p, &d, c, &none()).iter().filter(|r| r.item.hash == 10 && r.mark == m).count();
        let (yes, no) = (best_mw(), second_mw());
        assert_eq!([Mark::Perfect, Mark::Pve, Mark::Pvp, Mark::Shard].map(|m| count(&no, m)), [0, 1, 1, 4], "five with both god rolls, but not the most popular masterwork");
        assert_eq!([Mark::Perfect, Mark::Pve, Mark::Pvp, Mark::Shard].map(|m| count(&yes, m)), [1, 1, 1, 3]);
    }
    #[test]
    fn three_places_are_filled_as_well_as_they_can_be() {
        // Every mix of up to six copies: good at both, PvE only, PvP only, or neither.
        let d = mini();
        let mut c = both();
        let mut u = usage();
        u.pairs = vec![(vec![201, 302], 0.4), (vec![202, 302], 0.4)];
        c.pop[PVP].insert(10, u);
        let base = two();
        let make = |kind: usize, n: usize| {
            let mut i = base.find(GOOD).unwrap().clone();
            i.id = format!("99{n:010}");
            i.short = i.id.clone();
            i.power = 500 + n as i64;
            let set = |i: &mut Item, s: usize, o: Vec<u32>| i.cols.iter_mut().find(|c| c.socket == s).unwrap().options = o;
            set(&mut i, 3, if kind == 3 { vec![777] } else { vec![201] });
            set(&mut i, 4, [vec![301, 302], vec![301], vec![302], vec![778]][kind].clone());
            i
        };
        // With the right masterwork, a gun that's good at both is perfect. Without it, it's a PvE or PvP copy.
        for (mix, five) in (0..4usize.pow(6)).flat_map(|m| [(m, true), (m, false)]) {
            c.light = if five { best_mw() } else { second_mw() }.light;
            let kinds: Vec<usize> = (0..6).map(|k| mix / 4usize.pow(k) % 4).collect();
            let mut p = base.clone();
            p.items = kinds.iter().enumerate().map(|(n, k)| make(*k, n)).collect();
            let r = sort(&p, &d, &c, &none());
            let n = |m: Mark| r.iter().filter(|r| r.mark == m).count();
            let have = |k: usize| kinds.iter().filter(|x| **x == k).count();
            let (g, e, v) = (have(0), have(1), have(2));
            let spare = if five { g.saturating_sub(1) } else { g };
            let gold = if five { g.min(1) } else { 0 };
            let blue_and_red = (e.min(1) + v.min(1) + spare.min(2 - e.min(1) - v.min(1))).min(2);
            assert_eq!(n(Mark::Perfect), gold, "{kinds:?}");
            let last = (g + e + v == 0) as usize;
            assert_eq!(n(Mark::Pve) + n(Mark::Pvp) + n(Mark::Both), blue_and_red + last, "{kinds:?}");
            assert!(n(Mark::Pve) <= 1 && n(Mark::Pvp) <= 1 && (n(Mark::Both) == 0 || n(Mark::Pve) + n(Mark::Pvp) == 0), "{kinds:?}: a gun for both stands alone");
            assert_eq!(n(Mark::Shard), 6 - n(Mark::Perfect) - blue_and_red - last, "{kinds:?}");
        }
    }
    #[test]
    fn another_damage_type_is_another_gun() {
        let mut p = two();
        let mut i = p.find(GOOD).unwrap().clone();
        i.id = "970000000001".into();
        p.items = vec![p.find(GOOD).unwrap().clone(), i.clone(), { i.id = "970000000002".into(); i.clone() }];
        let marks = |p: &Profile| sort(p, &mini(), &best_mw(), &none()).iter().map(|r| (r.mark, r.copies)).collect::<Vec<_>>();
        assert_eq!(marks(&p).iter().filter(|m| m.0 == Mark::Perfect).count(), 1);
        p.items[2].dmg = p.items[0].dmg + 1;
        let m = marks(&p);
        assert_eq!((m.iter().filter(|m| m.0 == Mark::Perfect).count(), m.iter().map(|m| m.1).sum::<usize>()), (2, 5), "one perfect copy of each");
    }
    #[test]
    fn the_last_copy_never_goes() {
        let mut p = two();
        assert_eq!(mark(&p, &both(), &none(), BAD), (Mark::Shard, "3/5 PvE, 3/5 PvP. Neither trait is part of a top pair".into()));
        p.items.retain(|i| i.id != GOOD);
        for n in 0..3 {
            let mut i = p.find(BAD).unwrap().clone();
            i.id = format!("98000000{n:04}");
            p.items.push(i);
        }
        let r = sort(&p, &mini(), &both(), &none()).iter().filter(|r| r.item.hash == 10).map(|r| (r.mark, r.why.clone())).collect::<Vec<_>>();
        assert_eq!([Mark::Both, Mark::Shard].map(|m| r.iter().filter(|x| x.0 == m).count()), [1, 3], "exactly one of four stays");
        assert!(r.iter().any(|x| x.1.starts_with("Your best copy: 3/5 for PvE, 3/5 for PvP. Neither")));
    }
    #[test]
    fn the_closest_copy_stays_only_without_something_better() {
        let mut p = two();
        at(&mut p, BAD).cols.iter_mut().find(|c| c.socket == 3).unwrap().options = vec![203];
        let (m, why) = mark(&p, &both(), &none(), BAD);
        assert!(m == Mark::Shard && why.starts_with("4/5 PvE, 4/5 PvP. You keep a better copy with a top perk pair: #") && why.contains(&p.find(GOOD).unwrap().short), "{why}");
        p.items.retain(|i| i.id != GOOD);
        assert_eq!(mark(&p, &both(), &none(), BAD), (Mark::Both, "Best PvE copy, 4/5, missing slot 4. Best PvP copy, 4/5, missing slot 4".into()));
    }
    #[test]
    fn the_right_pair_beats_more_parts() {
        let mut p = two();
        // A whole top pair but the wrong barrel and masterwork, against everything right except the pair.
        at(&mut p, GOOD).cols.iter_mut().find(|c| c.kind == crate::defs::Col::Barrel).unwrap().options = vec![999];
        at(&mut p, BAD).cols.iter_mut().find(|c| c.socket == 3).unwrap().options = vec![203];
        let mut c = both();
        for m in [PVE, PVP] {
            c.pop[m].get_mut(&10).unwrap().cols[1] = vec![(999, 0.9)];
        }
        at(&mut p, BAD).cols.iter_mut().find(|c| c.kind == crate::defs::Col::Mag).unwrap().options = vec![999];
        let r = sort(&p, &mini(), &c, &none()).iter().filter(|r| r.item.hash == 10).map(|r| (r.item.id.clone(), r.mark, r.verdict.modes[PVE].count())).collect::<Vec<_>>();
        assert!(r.contains(&(GOOD.into(), Mark::Both, 3)) && r.contains(&(BAD.into(), Mark::Shard, 4)), "{r:?}");
        let why = mark(&p, &c, &none(), BAD).1;
        assert!(why.contains("4/5 PvE") && why.contains("a better copy with a top perk pair"), "{why}");
    }
    #[test]
    fn closest_copies_are_split_by_mode() {
        let mut p = two();
        p.items.retain(|i| i.id != BAD);
        let mut c = both();
        // The good pistol has half of a PvE pair and nothing of the PvP ones, then the other way round, then both.
        let half = |a: &[u32]| Pop { pairs: vec![(a.to_vec(), 0.6)], ..usage() };
        for (e, v, want) in [([201, 302], [203, 302], Mark::Pve), ([203, 302], [201, 302], Mark::Pvp), ([201, 302], [201, 302], Mark::Both)] {
            c.pop[PVE].insert(10, half(&e));
            c.pop[PVP].insert(10, half(&v));
            assert_eq!(mark(&p, &c, &none(), GOOD).0, want);
        }
        assert!(Mark::Both.is_in(Mark::Pve) && Mark::Both.is_in(Mark::Pvp) && !Mark::Both.is_in(Mark::Shard) && !Mark::Pve.is_in(Mark::Pvp));
        // A god roll for one side that's also the closest for the other is one gun for both.
        c.pop[PVE].insert(10, usage());
        let (m, why) = mark(&p, &c, &none(), GOOD);
        assert_eq!((m, why.as_str()), (Mark::Both, "PvE god roll, 5/5. Best PvP copy, 4/5, missing slot 4"));
    }
    #[test]
    fn protected_guns_are_never_marked_shard() {
        let mut p = two();
        assert_eq!(mark(&p, &both(), &none(), "900000000013").0, Mark::InUse, "exotic");
        let mut m = none();
        m.tags.insert(BAD.into(), Tag { tag: "keep".into(), note: String::new() });
        assert_eq!(mark(&p, &both(), &m, BAD).0, Mark::InUse);
        m = none();
        m.builds.push(Build { name: "b".into(), items: vec![BuildItem { id: BAD.into(), name: String::new() }], ..Default::default() });
        assert_eq!(mark(&p, &both(), &m, BAD).0, Mark::InUse);
        p.chars[0].loadouts.push(vec![BAD.into()]);
        assert_eq!(mark(&p, &both(), &none(), BAD).0, Mark::InUse);
        p.chars[0].loadouts.clear();
        at(&mut p, BAD).crafted = true;
        assert_eq!(mark(&p, &both(), &none(), BAD).0, Mark::InUse);
        at(&mut p, BAD).crafted = false;
        at(&mut p, BAD).equipped = true;
        assert_eq!(mark(&p, &both(), &none(), BAD).0, Mark::InUse);
    }
    #[test]
    fn junk_tag_wins_and_frees_the_place() {
        let p = two();
        let mut m = none();
        m.tags.insert(GOOD.into(), Tag { tag: "junk".into(), note: String::new() });
        let r = sort(&p, &mini(), &both(), &m).iter().map(|r| (r.item.id.clone(), r.mark)).collect::<Vec<_>>();
        assert!(r.contains(&(GOOD.to_string(), Mark::Shard)));
    }
    #[test]
    fn no_evidence_means_no_shard() {
        let p = two();
        assert!(!sort(&p, &mini(), &Community::default(), &none()).iter().any(|r| r.mark == Mark::Shard), "nothing can be called bad");
    }
    #[test]
    fn a_batch_never_includes_locked_or_carried_guns() {
        let mut p = two();
        let n = |p: &Profile| batch(&sort(p, &mini(), &both(), &none())).count();
        assert_eq!(n(&p), 1);
        at(&mut p, BAD).locked = true;
        assert_eq!(n(&p), 0);
        at(&mut p, BAD).locked = false;
        at(&mut p, BAD).loc = Loc::Char(0);
        assert_eq!(n(&p), 0);
    }
    #[test]
    fn armor_goes_only_when_beaten_everywhere() {
        let mut p = mini_profile();
        let mut a = p.find("900000000020").unwrap().clone();
        a.stats = vec![(1, 20), (2, 10)];
        let (mut b, mut c) = (a.clone(), a.clone());
        b.id = "950000000020".into();
        b.stats = vec![(1, 25), (2, 10)];
        c.id = "960000000020".into();
        c.stats = vec![(1, 5), (2, 30)];
        p.items.retain(|i| i.id != a.id);
        p.items.extend([a.clone(), b, c]);
        assert_eq!(mark(&p, &both(), &none(), &a.id).0, Mark::Shard);
        assert_eq!(mark(&p, &both(), &none(), "950000000020").0, Mark::Best);
        assert_eq!(mark(&p, &both(), &none(), "960000000020").0, Mark::Best);
        for i in p.items.iter_mut().filter(|i| i.kind == ARMOR) {
            i.gear_tier = 5;
        }
        assert_eq!(mark(&p, &both(), &none(), &a.id).0, Mark::Best, "tier 5 pieces can be tuned differently");
    }
}
