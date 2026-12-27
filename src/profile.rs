//! Turns Bungie's profile answer into a flat list of gear.
use crate::defs::{self, Col, Defs, ARMOR, SUBCLASS, WEAPON};
use crate::util::{parse_ts, Res};
use serde_json::Value;
use std::collections::HashMap;

pub const COMPONENTS: &str = "100,102,200,201,205,206,300,304,305,310";
const VAULT_BUCKET: u32 = 138197802;
const POSTMASTER: u32 = 215593132;
const ATTACK: u32 = 1480404414;
pub const EMPTY: u32 = 2166136261;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loc {
    Vault,
    Char(usize),
    Postmaster(usize),
}

#[derive(Clone, Debug)]
pub struct Column {
    pub socket: usize,
    pub kind: Col,
    pub active: u32,
    pub options: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    /// Shortest ending of `id` that is unique on this account.
    pub short: String,
    pub hash: u32,
    /// The ornament it's wearing, or 0.
    pub look: u32,
    pub name: String,
    pub ty: String,
    pub kind: u8,
    pub tier: u8,
    pub class: u8,
    pub dmg: u8,
    pub ammo: u8,
    pub bucket: u32,
    pub power: i64,
    pub gear_tier: i64,
    pub loc: Loc,
    pub equipped: bool,
    pub locked: bool,
    pub masterworked: bool,
    pub crafted: bool,
    pub transferable: bool,
    pub set: u32,
    pub stats: Vec<(u32, i64)>,
    pub cols: Vec<Column>,
}

#[derive(Clone, Debug)]
pub struct Char {
    pub id: String,
    pub class: u8,
    pub label: String,
    pub power: i64,
    pub stats: Vec<(u32, i64)>,
    pub last_played: i64,
    /// In-game loadout slots: item ids, empty when the slot is unused.
    pub loadouts: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub minted: i64,
    pub chars: Vec<Char>,
    pub items: Vec<Item>,
    pub vault_count: usize,
    pub missing: usize,
}

fn u(v: &Value) -> u32 {
    v.as_u64().unwrap_or(0) as u32
}
fn stat_list(v: &Value, nested: bool) -> Vec<(u32, i64)> {
    let mut l: Vec<(u32, i64)> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.parse().ok()?, if nested { v["value"].as_i64()? } else { v.as_i64()? })))
        .collect();
    l.sort_unstable();
    l
}

pub fn parse(r: &Value, defs: &Defs) -> Res<Profile> {
    let chars = r["characters"]["data"].as_object().ok_or("Bungie didn't send your characters.")?;
    if !r["profileInventory"]["data"].is_object() {
        return Err("Bungie didn't send your vault. The sign-in may be missing the inventory permission.".into());
    }
    let mut p = Profile {
        name: {
            let i = &r["profile"]["data"]["userInfo"];
            let n = i["bungieGlobalDisplayName"].as_str().filter(|s| !s.is_empty()).or(i["displayName"].as_str());
            n.unwrap_or("Guardian").trim().to_string()
        },
        minted: r["responseMintedTimestamp"].as_str().and_then(parse_ts).unwrap_or(0),
        ..Default::default()
    };
    for (id, c) in chars {
        p.chars.push(Char {
            id: id.clone(),
            class: c["classType"].as_u64().unwrap_or(3) as u8,
            label: String::new(),
            power: c["light"].as_i64().unwrap_or(0),
            stats: stat_list(&c["stats"], false),
            last_played: c["dateLastPlayed"].as_str().and_then(parse_ts).unwrap_or(0),
            loadouts: r["characterLoadouts"]["data"][id]["loadouts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| {
                    let ids = l["items"].as_array().into_iter().flatten().filter_map(|i| i["itemInstanceId"].as_str());
                    ids.filter(|i| *i != "0").map(String::from).collect()
                })
                .collect(),
        });
    }
    p.chars.sort_by_key(|c| std::cmp::Reverse(c.last_played));
    let mut n = HashMap::new();
    for i in 0..p.chars.len() {
        let c = p.chars[i].class;
        let k = n.entry(c).or_insert(0);
        *k += 1;
        let base = defs::class(c);
        p.chars[i].label = if *k == 1 { base.into() } else { format!("{base} {k}") };
    }

    let comp = &r["itemComponents"];
    let mut add = |v: &Value, owner: Option<usize>, equipped: bool| {
        for raw in v.as_array().into_iter().flatten() {
            let Some(id) = raw["itemInstanceId"].as_str() else { continue };
            let hash = u(&raw["itemHash"]);
            let Some(d) = defs.items.get(&hash) else {
                p.missing += 1;
                continue;
            };
            let here = u(&raw["bucketHash"]);
            let loc = match owner {
                Some(c) if here == POSTMASTER => Loc::Postmaster(c),
                Some(c) => Loc::Char(c),
                None => Loc::Vault,
            };
            if here == VAULT_BUCKET {
                p.vault_count += 1;
            }
            if !matches!(d.kind, WEAPON | ARMOR | SUBCLASS) {
                continue;
            }
            let inst = &comp["instances"]["data"][id];
            let plugs = &comp["reusablePlugs"]["data"][id]["plugs"];
            let mut cols = vec![];
            for (n, s) in comp["sockets"]["data"][id]["sockets"].as_array().into_iter().flatten().enumerate() {
                let active = u(&s["plugHash"]);
                let mut options: Vec<u32> = plugs[n.to_string()]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|o| o["canInsert"].as_bool().unwrap_or(true) || u(&o["plugItemHash"]) == active)
                    .map(|o| u(&o["plugItemHash"]))
                    .collect();
                if active != 0 && !options.contains(&active) {
                    options.insert(0, active);
                }
                options.retain(|h| *h != 0 && *h != EMPTY);
                if let Some(first) = options.first() {
                    let k = defs.col(if active != 0 { active } else { *first });
                    cols.push(Column { socket: n, kind: k, active, options });
                }
            }
            let state = raw["state"].as_u64().unwrap_or(0);
            let ps = &inst["primaryStat"];
            p.items.push(Item {
                id: id.into(),
                short: String::new(),
                hash,
                look: u(&raw["overrideStyleItemHash"]),
                name: d.name.clone(),
                ty: d.ty.clone(),
                kind: d.kind,
                tier: d.tier,
                class: d.class,
                dmg: inst["damageType"].as_u64().filter(|x| *x != 0).map(|x| x as u8).unwrap_or(d.dmg),
                ammo: d.ammo,
                bucket: d.bucket,
                power: ps["value"].as_i64().filter(|_| d.kind == ARMOR || u(&ps["statHash"]) == ATTACK).unwrap_or(0),
                gear_tier: inst["gearTier"].as_i64().unwrap_or(0),
                loc,
                equipped,
                locked: state & 1 != 0,
                masterworked: state & 4 != 0,
                crafted: state & 8 != 0,
                transferable: raw["transferStatus"].as_u64().unwrap_or(0) & 2 == 0,
                set: d.set,
                stats: {
                    let mut l = stat_list(&comp["stats"]["data"][id]["stats"], true);
                    // Armor is compared without the mods that happen to be in it.
                    if d.kind == ARMOR {
                        for (h, v) in cols.iter().filter_map(|c| defs.items.get(&c.active)).filter(|m| defs::col(&m.cat) == Col::Mod || m.cat.contains("tuning")).flat_map(|m| &m.stats) {
                            if let Some(x) = l.iter_mut().find(|x| x.0 == *h) {
                                x.1 -= *v as i64;
                            }
                        }
                    }
                    l
                },
                cols,
            });
        }
    };
    add(&r["profileInventory"]["data"]["items"], None, false);
    let ids: Vec<String> = chars.keys().cloned().collect();
    let order: HashMap<String, usize> = {
        let mut v: Vec<(&String, i64)> =
            ids.iter().map(|i| (i, chars[i]["dateLastPlayed"].as_str().and_then(parse_ts).unwrap_or(0))).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        v.into_iter().enumerate().map(|(n, (i, _))| (i.clone(), n)).collect()
    };
    for id in &ids {
        add(&r["characterInventories"]["data"][id]["items"], Some(order[id]), false);
        add(&r["characterEquipment"]["data"][id]["items"], Some(order[id]), true);
    }
    shorten(&mut p.items);
    Ok(p)
}

fn shorten(items: &mut [Item]) {
    let mut len = 5;
    let mut todo: Vec<usize> = (0..items.len()).collect();
    while !todo.is_empty() {
        let end = |i: &Item| i.id[i.id.len().saturating_sub(len)..].to_string();
        let mut n: HashMap<String, u32> = HashMap::new();
        for i in items.iter() {
            *n.entry(end(i)).or_default() += 1;
        }
        todo.retain(|&i| {
            let e = end(&items[i]);
            let done = n[&e] == 1 || len >= items[i].id.len();
            if done {
                items[i].short = e;
            }
            !done
        });
        len += 1;
    }
}

impl Item {
    /// Barrier, Overload, Unstoppable, or nothing.
    pub fn champ(&self, d: &Defs) -> &'static str {
        let frame = self.cols.iter().find(|c| c.kind == Col::Frame).map_or(0, |c| c.active);
        if self.kind == WEAPON { d.champ(self.hash, frame) } else { "" }
    }
}

impl Profile {
    pub fn place(&self, l: Loc) -> String {
        match l {
            Loc::Vault => "Vault".into(),
            Loc::Char(c) => self.chars[c].label.clone(),
            Loc::Postmaster(c) => format!("{} postmaster", self.chars[c].label),
        }
    }

    /// Finds one item from an id, the end of an id, or an exact name owned only once.
    pub fn find(&self, key: &str) -> Res<&Item> {
        let k = key.trim().trim_start_matches('#');
        if k.len() >= 4 && k.bytes().all(|b| b.is_ascii_digit()) {
            let v: Vec<&Item> = self.items.iter().filter(|i| i.id.ends_with(k)).collect();
            return match v.len() {
                1 => Ok(v[0]),
                0 => Err(format!("You don't have an item #{k} any more.")),
                n => Err(format!("#{k} fits {n} items. Use a longer id.")),
            };
        }
        let v: Vec<&Item> = self.items.iter().filter(|i| i.name.eq_ignore_ascii_case(k)).collect();
        match v.len() {
            1 => Ok(v[0]),
            0 => Err(format!("You don't own anything called \"{k}\".")),
            n => {
                let ids: Vec<String> = v.iter().take(12).map(|i| format!("#{} ({})", i.short, self.place(i.loc))).collect();
                Err(format!("You own {n} copies of {k}. Pick one by id: {}", ids.join(", ")))
            }
        }
    }

    pub fn char(&self, key: &str) -> Res<usize> {
        let k = key.trim();
        if k.is_empty() {
            return if self.chars.is_empty() { Err("There are no characters on this account.".into()) } else { Ok(0) };
        }
        self.chars.iter().position(|c| c.label.eq_ignore_ascii_case(k) || c.id == k).ok_or_else(|| {
            let have: Vec<&str> = self.chars.iter().map(|c| c.label.as_str()).collect();
            format!("There's no character \"{k}\". You have: {}.", have.join(", "))
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::defs::tests::mini;
    use serde_json::json;

    /// Warlock (played last) and Titan. Ids end in the item's hash for readability.
    pub fn raw() -> Value {
        let it = |id: &str, hash: u32, bucket: u32| json!({"itemInstanceId": id, "itemHash": hash, "bucketHash": bucket, "state": 0, "transferStatus": 0});
        let (k, e, p, h) = (1498876634u32, 2465295065u32, 953998645u32, 3448274439u32);
        let soc = |t1: u32, t2: u32| json!({"sockets":[{"plugHash":100},{"plugHash":401},{"plugHash":411},{"plugHash":t1},{"plugHash":t2},{"plugHash":501}]});
        let inst = |t: i64| json!({"damageType":3,"primaryStat":{"statHash":ATTACK,"value":550},"gearTier":t});
        json!({
          "responseMintedTimestamp":"2026-12-22T09:00:00Z",
          "profile":{"data":{"userInfo":{"bungieGlobalDisplayName":"Tester"}}},
          "characters":{"data":{
            "1":{"classType":0,"light":540,"dateLastPlayed":"2026-12-01T00:00:00Z","stats":{}},
            "2":{"classType":2,"light":550,"dateLastPlayed":"2026-12-20T00:00:00Z","stats":{"144602215":70}}}},
          "characterLoadouts":{"data":{"2":{"loadouts":[{"items":[{"itemInstanceId":"900000000011"}]},{"items":[{"itemInstanceId":"0"}]}]}}},
          "profileInventory":{"data":{"items":[it("900000000010",10,VAULT_BUCKET),it("910000000010",10,VAULT_BUCKET),it("900000000013",13,VAULT_BUCKET),it("900000000020",20,VAULT_BUCKET),{"itemHash":5,"quantity":3,"bucketHash":VAULT_BUCKET}]}},
          "characterInventories":{"data":{"1":{"items":[it("920000000010",10,e)]},"2":{"items":[it("930000000010",10,POSTMASTER),it("930000000014",14,p)]}}},
          "characterEquipment":{"data":{"1":{"items":[it("920000000011",11,k)]},"2":{"items":[it("900000000012",12,k),it("940000000010",10,e),it("900000000014",14,p),it("900000000021",21,h)]}}},
          "itemComponents":{
            "instances":{"data":{"900000000010":inst(5),"910000000010":inst(2)}},
            "stats":{"data":{"900000000010":{"stats":{"1240592695":{"value":49}}}}},
            "sockets":{"data":{"900000000010":soc(202,301),"910000000010":soc(202,302)}},
            "reusablePlugs":{"data":{"900000000010":{"plugs":{"3":[{"plugItemHash":211,"canInsert":true,"enabled":true},{"plugItemHash":202,"canInsert":true,"enabled":true}]}}}}}})
    }
    pub fn mini_profile() -> Profile {
        parse(&raw(), &mini()).unwrap()
    }

    #[test]
    fn joins_items() {
        let p = mini_profile();
        assert_eq!((p.name.as_str(), p.chars[0].label.as_str(), p.chars[1].label.as_str()), ("Tester", "Warlock", "Titan"));
        let i = p.find("900000000010").unwrap();
        assert_eq!((i.power, i.gear_tier, i.loc, i.stats[0].1), (550, 5, Loc::Vault, 49));
        let t = i.cols.iter().find(|c| c.socket == 3).unwrap();
        assert_eq!((t.kind, t.active, t.options.clone()), (Col::Trait, 202, vec![211, 202]));
        assert_eq!(p.find("930000000010").unwrap().loc, Loc::Postmaster(0));
        assert_eq!(p.chars[0].loadouts, vec![vec!["900000000011".to_string()], vec![]]);
        assert_eq!(p.vault_count, 4);
    }
    #[test]
    fn short_ids_are_unique_and_resolve() {
        let p = mini_profile();
        for i in &p.items {
            assert_eq!(p.find(&format!("#{}", i.short)).unwrap().id, i.id);
        }
        assert!(p.find("Test Pistol").unwrap_err().contains("copies"));
        assert_eq!(p.find("exotic rifle").unwrap().hash, 12);
        assert!(p.char("hunter").unwrap_err().contains("Warlock, Titan"));
    }
    #[test]
    fn missing_vault_is_reported() {
        let mut r = raw();
        r["profileInventory"] = json!({"privacy": 2});
        assert!(parse(&r, &mini()).unwrap_err().contains("vault"));
    }
}
