//! Checks that every perk in the game is read as what it is, on every gun, in all three sources: Bungie's own data, the
//! usage numbers and the god-roll lists. It then builds the most used pair of every gun and has it judged.
use crate::community::{Community, MODES};
use crate::defs::{Col, Def, Defs, EXOTIC, WEAPON};
use crate::judge::{all_rolls, judge, pairs};
use crate::profile::{Column, Item, Loc};
use crate::util::{clip, norm};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write;

const PERKS: [Col; 6] = [Col::Barrel, Col::Mag, Col::Stock, Col::Grip, Col::Trait, Col::Origin];

/// A made-up copy of a gun with just these perks, given as the game lists them on the gun.
fn copy(g: &Def, perks: &[(usize, u32, Col)]) -> Item {
    Item {
        id: "1".into(), short: "1".into(), hash: g.hash, look: 0, name: g.name.clone(), ty: g.ty.clone(), kind: g.kind, tier: g.tier, class: 3, dmg: g.dmg, ammo: g.ammo, bucket: g.bucket,
        power: 0, gear_tier: 5, loc: Loc::Vault, equipped: false, locked: false, masterworked: false, crafted: false, transferable: true, set: 0, stats: vec![],
        cols: perks.iter().map(|(socket, h, kind)| Column { socket: *socket, kind: *kind, active: *h, options: vec![*h] }).collect(),
    }
}

#[derive(Default)]
struct Found(BTreeMap<&'static str, BTreeSet<String>>);
impl Found {
    fn add(&mut self, k: &'static str, what: String) {
        self.0.entry(k).or_default().insert(what);
    }
}

pub fn report(d: &Defs, c: &Community) -> String {
    let mut f = Found::default();
    let mut o = String::new();

    // 1. Every perk by name: one kind, and one number that all its versions share.
    let mut names: BTreeMap<String, BTreeSet<(String, u32)>> = BTreeMap::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for i in d.items.values().filter(|i| !i.name.is_empty() && PERKS.contains(&d.col(i.hash))) {
        let k = format!("{:?}", d.col(i.hash));
        if names.entry(norm(&i.name)).or_default().insert((k.clone(), d.canon(i.hash))) {
            *kinds.entry(k).or_default() += 1;
        }
    }
    for (n, k) in names.iter().filter(|x| x.1.len() > 1) {
        f.add("Same name, read as different perks", format!("{n} {k:?}"));
    }

    // 2. Every perk on every gun.
    let guns: Vec<&Def> = d.items.values().filter(|i| i.kind == WEAPON && !i.sockets.is_empty()).collect();
    let mut rolled: HashSet<u32> = HashSet::new();
    for g in &guns {
        for s in &g.sockets {
            let Some(l) = d.plug_sets.get(&s.random).or_else(|| d.plug_sets.get(&s.reuse)) else { continue };
            let mut n: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for (h, _) in l {
                n.entry(format!("{:?}", d.col(*h))).or_default().push(*h);
            }
            if !l.iter().any(|x| PERKS.contains(&d.col(x.0))) {
                continue;
            }
            rolled.extend(l.iter().map(|x| x.0));
            let main = n.iter().max_by_key(|x| x.1.len()).map(|x| x.0.clone()).unwrap_or_default();
            for (k, l) in n.iter().filter(|x| *x.0 != main) {
                for h in l.iter().filter(|h| d.items.get(h).is_some_and(|i| !i.name.is_empty() && !i.name.starts_with("Empty"))) {
                    f.add("Read as another kind than its column", format!("{} is {k} among {main} ({})", d.name(*h), d.items[h].cat));
                }
            }
        }
    }

    // 3. Every perk in the usage numbers must be one the gun can have in that column.
    let (mut shares, mut lost) = (0u32, 0u32);
    for (m, pop) in c.pop.iter().enumerate() {
        for g in &guns {
            let Some(p) = pop.get(&g.hash) else { continue };
            let all = all_rolls(&copy(g, &[]), d);
            // Numbers are shared by every version of a gun, so a perk only has to fit one of them.
            let kin = || guns.iter().filter(|q| q.name == g.name || pop.get(&q.hash).is_some_and(|q| q.rank == p.rank));
            let traits = |n: usize| p.pairs.iter().filter(|x| x.0.len() == 2).map(|x| (x.0[n], x.1)).collect::<Vec<_>>();
            for (n, word, want, l) in [(0, "barrel", Col::Barrel, p.cols[0].clone()), (1, "magazine", Col::Mag, p.cols[1].clone()), (2, "slot 3", Col::Trait, traits(0)), (3, "slot 4", Col::Trait, traits(1))] {
                for (h, x) in &l {
                    shares += 1;
                    if d.col(*h) != want && d.col(*h) != Col::Frame {
                        lost += 1;
                        f.add("Usage lands on the wrong kind of perk", format!("{} {} {word}: {} is {:?}", g.name, MODES[m], d.name(*h), d.col(*h)));
                    } else if *x >= 0.1 && !all[n].is_empty() && !all[n].contains(h) && !kin().any(|q| all_rolls(&copy(q, &[]), d)[n].contains(h)) {
                        lost += 1;
                        f.add("Used by 10% or more, but not in that column on any version", format!("{} {word}: {}", g.name, d.name(*h)));
                    }
                }
            }
        }
    }
    for n in &c.unread {
        f.add("Perk names in the usage numbers that match nothing", n.clone());
    }

    // 4. Every perk in the god-roll lists.
    for (h, n) in &c.odd {
        let k = d.items.get(h).map(|i| format!("{} ({})", i.name, i.cat)).unwrap_or_else(|| format!("#{h}, gone from the game"));
        f.add("Perks in the god-roll lists that aren't read", format!("{k} x{n}"));
    }

    // 5. The most used pair of every gun, built from the gun's own perks, must count as best in slot in both trait slots.
    let (mut tried, mut good) = (0, 0);
    for (m, pop) in c.pop.iter().enumerate() {
        for g in guns.iter().filter(|g| g.tier != EXOTIC) {
            let Some(p) = pop.get(&g.hash) else { continue };
            let all = all_rolls(&copy(g, &[]), d);
            let Some((t, x)) = pairs(p, &all).first().copied().filter(|_| !all[2].is_empty() && !all[3].is_empty()) else { continue };
            let sockets: Vec<(usize, &Vec<(u32, bool)>)> = g.sockets.iter().enumerate().filter_map(|(n, s)| Some((n, d.plug_sets.get(&s.random).or_else(|| d.plug_sets.get(&s.reuse))?))).filter(|(_, l)| l.first().is_some_and(|q| d.col(q.0) == Col::Trait)).collect();
            if sockets.len() != 2 {
                continue;
            }
            // Every version of both perks: normal and enhanced.
            let raw = |n: usize| sockets[n].1.iter().map(|q| q.0).filter(|h| d.canon(*h) == t[n]).collect::<Vec<_>>();
            for a in raw(0) {
                for b in raw(1) {
                    let v = judge(&copy(g, &[(sockets[0].0, a, d.col(a)), (sockets[1].0, b, d.col(b))]), d, c);
                    if !v.modes[m].ranked {
                        continue;
                    }
                    tried += 1;
                    if v.modes[m].got[2] && v.modes[m].got[3] {
                        good += 1;
                    } else {
                        f.add("Most used pair not counted as best in slot", format!("{} {}: {} + {} ({:.0}%)", g.name, MODES[m], d.name(a), d.name(b), x * 100.0));
                    }
                }
            }
        }
    }

    writeln!(o, "Perks read: {} ({}). On guns: {} perks across {} guns.", names.len(), kinds.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "), rolled.len(), guns.len()).unwrap();
    writeln!(o, "Usage numbers checked: {shares}, {lost} not matched. God-roll lists: {} rolls.", c.rolls.values().map(|v| v.len()).sum::<usize>()).unwrap();
    writeln!(o, "Most used pairs counted as best in slot: {good} of {tried}.").unwrap();
    if f.0.is_empty() {
        o += "No problems found.";
    }
    for (k, l) in &f.0 {
        writeln!(o, "\n{k}: {}", l.len()).unwrap();
        for x in l.iter().take(40) {
            writeln!(o, "  {}", clip(x, 200)).unwrap();
        }
    }
    o
}
