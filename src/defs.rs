//! Bungie's item database, streamed into a small index.
use crate::http::Http;
use crate::util::{norm, write_atomic, Res};
use serde::de::{DeserializeOwned, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

const FORMAT: u32 = 4;

pub const WEAPON: u8 = 3;
pub const ARMOR: u8 = 2;
pub const SUBCLASS: u8 = 16;
pub const EXOTIC: u8 = 6;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Def {
    pub hash: u32,
    /// Bungie's running number, higher for newer items.
    pub index: u32,
    pub name: String,
    pub ty: String,
    pub desc: String,
    pub icon: String,
    /// The season mark the game lays over the icon.
    pub mark: String,
    pub kind: u8,
    pub sub: u8,
    pub class: u8,
    pub tier: u8,
    pub dmg: u8,
    pub ammo: u8,
    /// Which Champion this gun or frame stops, by Bungie's number. 0 when none is listed.
    pub champ: u8,
    pub bucket: u32,
    pub set: u32,
    pub cat: String,
    pub stats: Vec<(u32, i32)>,
    pub sockets: Vec<Socket>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Socket {
    pub init: u32,
    pub reuse: u32,
    pub random: u32,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct SetBonus {
    pub name: String,
    pub perks: Vec<(u8, String, String)>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Defs {
    pub format: u32,
    pub version: String,
    pub items: HashMap<u32, Def>,
    pub plug_sets: HashMap<u32, Vec<(u32, bool)>>,
    pub sources: HashMap<u32, String>,
    pub stats: HashMap<u32, String>,
    pub sets: HashMap<u32, SetBonus>,
    /// The game's own element symbols, by damage type number.
    pub elements: HashMap<u8, String>,
    /// The game's Champion symbols, by the same numbers as `Def::champ`.
    pub champs: HashMap<u8, String>,
    #[serde(skip)]
    canon: HashMap<u32, u32>,
    #[serde(skip)]
    by_perk: HashMap<String, u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[derive(Hash)]
pub enum Col {
    Frame,
    Barrel,
    Mag,
    Stock,
    Grip,
    Trait,
    Origin,
    Masterwork,
    Mod,
    Other,
}

/// What a plug is, from Bungie's plug category name.
pub fn col(cat: &str) -> Col {
    match cat {
        "intrinsics" => Col::Frame,
        "frames" => Col::Trait,
        "origins" => Col::Origin,
        "barrels" | "tubes" | "bowstrings" | "blades" | "hafts" | "scopes" | "rails" | "bolts" => Col::Barrel,
        "magazines" | "magazines_gl" | "batteries" | "arrows" | "guards" => Col::Mag,
        "stocks" => Col::Stock,
        "grips" => Col::Grip,
        c if c.contains("masterworks.stat") => Col::Masterwork,
        c if c.contains("weapon.mod_") || c.starts_with("enhancements.") => Col::Mod,
        _ => Col::Other,
    }
}

fn nz<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RDisp {
    #[serde(deserialize_with = "nz")]
    name: String,
    #[serde(deserialize_with = "nz")]
    description: String,
    #[serde(deserialize_with = "nz")]
    icon: String,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RInv {
    tier_type: i32,
    bucket_type_hash: u32,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct REquip {
    ammo_type: i32,
    #[serde(deserialize_with = "nz")]
    equipable_item_set_hash: u32,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RStat {
    stat_type_hash: u32,
    value: i32,
    is_conditionally_active: bool,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RSocket {
    #[serde(deserialize_with = "nz")]
    single_initial_item_hash: u32,
    #[serde(deserialize_with = "nz")]
    reusable_plug_set_hash: u32,
    #[serde(deserialize_with = "nz")]
    randomized_plug_set_hash: u32,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RSockets {
    #[serde(deserialize_with = "nz")]
    socket_entries: Vec<RSocket>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RPlug {
    #[serde(deserialize_with = "nz")]
    plug_category_identifier: String,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RPerk {
    perk_hash: u32,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RItem {
    hash: u32,
    index: u32,
    #[serde(deserialize_with = "nz")]
    display_properties: RDisp,
    #[serde(deserialize_with = "nz")]
    icon_watermark: String,
    #[serde(deserialize_with = "nz")]
    item_type_display_name: String,
    item_type: i32,
    item_sub_type: i32,
    class_type: i32,
    default_damage_type: i32,
    #[serde(deserialize_with = "nz")]
    breaker_type: i32,
    #[serde(deserialize_with = "nz")]
    inventory: RInv,
    #[serde(deserialize_with = "nz")]
    equipping_block: REquip,
    #[serde(deserialize_with = "nz")]
    investment_stats: Vec<RStat>,
    #[serde(deserialize_with = "nz")]
    sockets: RSockets,
    plug: Option<RPlug>,
    #[serde(deserialize_with = "nz")]
    perks: Vec<RPerk>,
    redacted: bool,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RNamed {
    hash: u32,
    #[serde(deserialize_with = "nz")]
    display_properties: RDisp,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RDmg {
    enum_value: i32,
    #[serde(deserialize_with = "nz")]
    transparent_icon_path: String,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RIcon {
    enum_value: i32,
    #[serde(deserialize_with = "nz")]
    display_properties: RDisp,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RColl {
    item_hash: u32,
    #[serde(deserialize_with = "nz")]
    source_string: String,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RPsItem {
    plug_item_hash: u32,
    currently_can_roll: bool,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RPs {
    hash: u32,
    #[serde(deserialize_with = "nz")]
    reusable_plug_items: Vec<RPsItem>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RSetPerk {
    required_set_count: u8,
    sandbox_perk_hash: u32,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RSet {
    hash: u32,
    #[serde(deserialize_with = "nz")]
    display_properties: RDisp,
    #[serde(deserialize_with = "nz")]
    set_perks: Vec<RSetPerk>,
}

/// Feeds each row of a `{"hash": row}` table to `f` without holding the whole table.
fn rows<T: DeserializeOwned>(r: impl Read, f: impl FnMut(T)) -> Res<usize> {
    struct V<T, F>(F, std::marker::PhantomData<T>);
    impl<'de, T: DeserializeOwned, F: FnMut(T)> Visitor<'de> for V<T, F> {
        type Value = usize;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a table")
        }
        fn visit_map<M: MapAccess<'de>>(mut self, mut m: M) -> Result<usize, M::Error> {
            let mut n = 0;
            while m.next_key::<serde::de::IgnoredAny>()?.is_some() {
                (self.0)(m.next_value::<T>()?);
                n += 1;
            }
            Ok(n)
        }
    }
    let mut d = serde_json::Deserializer::from_reader(r);
    let n = d.deserialize_map(V(f, std::marker::PhantomData)).map_err(|e| format!("Item data was unreadable: {e}"))?;
    d.end().map_err(|e| format!("Item data was cut off: {e}"))?;
    Ok(n)
}

/// `open(table)` returns a reader for one manifest table.
pub fn build<R: Read>(version: &str, mut open: impl FnMut(&str) -> Res<R>) -> Res<Defs> {
    let mut d = Defs { format: FORMAT, version: version.into(), ..Default::default() };
    let mut perks: HashMap<u32, (String, String)> = HashMap::new();
    rows(open("DestinySandboxPerkDefinition")?, |p: RNamed| {
        perks.insert(p.hash, (p.display_properties.name, p.display_properties.description));
    })?;
    rows(open("DestinyStatDefinition")?, |s: RNamed| {
        if !s.display_properties.name.is_empty() {
            d.stats.insert(s.hash, s.display_properties.name);
        }
    })?;
    rows(open("DestinyDamageTypeDefinition")?, |t: RDmg| {
        if !t.transparent_icon_path.is_empty() {
            d.elements.insert(t.enum_value.clamp(0, 255) as u8, t.transparent_icon_path);
        }
    })?;
    rows(open("DestinyBreakerTypeDefinition")?, |t: RIcon| {
        if !t.display_properties.icon.is_empty() {
            d.champs.insert(t.enum_value.clamp(0, 255) as u8, t.display_properties.icon);
        }
    })?;
    rows(open("DestinyEquipableItemSetDefinition")?, |s: RSet| {
        let list = s
            .set_perks
            .iter()
            .map(|p| {
                let (n, t) = perks.get(&p.sandbox_perk_hash).cloned().unwrap_or_default();
                (p.required_set_count, n, t)
            })
            .collect();
        d.sets.insert(s.hash, SetBonus { name: s.display_properties.name, perks: list });
    })?;
    let mut items = HashMap::new();
    let n = rows(open("DestinyInventoryItemDefinition")?, |r: RItem| {
        let plug = r.plug.is_some();
        if r.redacted || (r.display_properties.name.is_empty() && !plug) {
            return;
        }
        let kind = r.item_type.clamp(0, 255) as u8;
        let gear = matches!(kind, WEAPON | ARMOR | SUBCLASS);
        // Since 9.7.0 the frame says which Champion a gun stops, in the name of a hidden perk. A few exotics also have
        // Bungie's older field for it.
        let frame = r.plug.as_ref().is_some_and(|p| p.plug_category_identifier == "intrinsics");
        let hidden = if frame { r.perks.iter().filter_map(|p| perks.get(&p.perk_hash)).map(|p| breaker(&p.0)).find(|b| *b != 0) } else { None };
        let champ = hidden.unwrap_or(if kind == WEAPON { r.breaker_type.clamp(0, 3) as u8 } else { 0 });
        let mut desc = String::new();
        if plug {
            desc = r.display_properties.description;
            if desc.trim().is_empty() {
                let parts: Vec<&str> =
                    r.perks.iter().filter_map(|p| perks.get(&p.perk_hash)).map(|p| p.1.trim()).filter(|t| !t.is_empty()).collect();
                desc = parts.join("\n");
            }
        }
        items.insert(
            r.hash,
            Def {
                hash: r.hash,
                index: r.index,
                name: r.display_properties.name,
                ty: r.item_type_display_name,
                desc,
                icon: r.display_properties.icon,
                mark: if matches!(kind, WEAPON | ARMOR) { r.icon_watermark } else { String::new() },
                kind,
                sub: r.item_sub_type.clamp(0, 255) as u8,
                class: r.class_type.clamp(0, 3) as u8,
                tier: r.inventory.tier_type.clamp(0, 255) as u8,
                dmg: r.default_damage_type.clamp(0, 255) as u8,
                ammo: r.equipping_block.ammo_type.clamp(0, 255) as u8,
                champ,
                bucket: r.inventory.bucket_type_hash,
                set: r.equipping_block.equipable_item_set_hash,
                cat: r.plug.map(|p| p.plug_category_identifier).unwrap_or_default(),
                stats: if gear || plug {
                    r.investment_stats.iter().filter(|s| !s.is_conditionally_active && s.value != 0).map(|s| (s.stat_type_hash, s.value)).collect()
                } else {
                    vec![]
                },
                sockets: if gear {
                    r.sockets
                        .socket_entries
                        .iter()
                        .map(|s| Socket {
                            init: s.single_initial_item_hash,
                            reuse: s.reusable_plug_set_hash,
                            random: s.randomized_plug_set_hash,
                        })
                        .collect()
                } else {
                    vec![]
                },
            },
        );
    })?;
    if n == 0 {
        return Err("Bungie's item table was empty".into());
    }
    d.items = items;
    let used: std::collections::HashSet<u32> =
        d.items.values().flat_map(|i| i.sockets.iter().flat_map(|s| [s.reuse, s.random])).filter(|h| *h != 0).collect();
    rows(open("DestinyPlugSetDefinition")?, |p: RPs| {
        if used.contains(&p.hash) {
            d.plug_sets.insert(p.hash, p.reusable_plug_items.iter().map(|i| (i.plug_item_hash, i.currently_can_roll)).collect());
        }
    })?;
    rows(open("DestinyCollectibleDefinition")?, |c: RColl| {
        if !c.source_string.is_empty() {
            d.sources.insert(c.item_hash, c.source_string);
        }
    })?;
    d.index();
    Ok(d)
}

impl Defs {
    /// Normal and enhanced versions of a perk, and reissues of it, share one canonical hash.
    pub fn index(&mut self) {
        // Bungie files an old copy of Trench Barrel and of Disruption Break under barrels. They're traits, and data that
        // goes by name, or by the old copy's number, must land on the trait.
        let traits: std::collections::HashSet<String> = self.items.values().filter(|i| i.name.len() > 1 && col(&i.cat) == Col::Trait).map(|i| norm(&i.name)).collect();
        for i in self.items.values_mut().filter(|i| col(&i.cat) == Col::Barrel) {
            if traits.contains(&norm(&i.name)) {
                i.cat = "frames".into();
            }
        }
        let mut best: HashMap<(Col, String), u32> = HashMap::new();
        for i in self.items.values().filter(|i| !i.cat.is_empty() && !i.name.is_empty()) {
            let e = best.entry((col(&i.cat), norm(&i.name))).or_insert(i.hash);
            *e = (*e).min(i.hash);
        }
        self.canon =
            self.items.values().filter(|i| !i.cat.is_empty()).filter_map(|i| Some((i.hash, *best.get(&(col(&i.cat), norm(&i.name)))?))).collect();
        self.by_perk = best
            .into_iter()
            .filter(|((c, _), _)| matches!(c, Col::Barrel | Col::Mag | Col::Stock | Col::Grip | Col::Trait | Col::Origin))
            .map(|((_, n), h)| (n, h))
            .collect();
    }

    pub fn canon(&self, h: u32) -> u32 {
        self.canon.get(&h).copied().unwrap_or(h)
    }
    pub fn perk_by_name(&self, n: &str) -> Option<u32> {
        self.by_perk.get(&norm(n)).copied()
    }
    pub fn perk_names(&self) -> impl Iterator<Item = (&String, &u32)> {
        self.by_perk.iter()
    }
    pub fn name(&self, h: u32) -> &str {
        self.items.get(&h).map(|i| i.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("?")
    }
    /// The Champion a gun stops, going by the frame it has now, then the one it comes with.
    pub fn champ(&self, gun: u32, frame: u32) -> &'static str {
        let of = |h: u32| self.items.get(&h).map_or(0, |i| i.champ);
        let own = self.items.get(&gun).and_then(|i| i.sockets.iter().map(|s| of(s.init)).find(|c| *c != 0)).unwrap_or(0);
        champion([of(frame), own, of(gun)].into_iter().find(|c| *c != 0).unwrap_or(0))
    }
    pub fn col(&self, h: u32) -> Col {
        self.items.get(&h).map(|i| col(&i.cat)).unwrap_or(Col::Other)
    }

    pub fn load(path: &Path) -> Option<Defs> {
        let b = std::fs::read(path).ok()?;
        let mut d: Defs = postcard::from_bytes(&b).ok()?;
        if d.format != FORMAT {
            return None;
        }
        d.index();
        Some(d)
    }
    pub fn save(&self, path: &Path) -> Res<()> {
        write_atomic(path, &postcard::to_stdvec(self).map_err(|e| e.to_string())?)
    }
}

pub fn latest(http: &Http) -> Res<(String, serde_json::Value)> {
    let r = http.get("/Destiny2/Manifest/", None).map_err(|e| e.to_string())?;
    let v = r["version"].as_str().ok_or("Bungie's manifest answer had no version")?.to_string();
    Ok((v, r["jsonWorldComponentContentPaths"]["en"].clone()))
}

pub fn fetch(http: &Http, version: &str, paths: &serde_json::Value, say: impl Fn(&str)) -> Res<Defs> {
    let mut last = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2 * attempt));
        }
        let r = build(version, |t| {
            let what = match t {
                "DestinyInventoryItemDefinition" => "every item in the game",
                "DestinyPlugSetDefinition" => "perk pools",
                "DestinyCollectibleDefinition" => "item sources",
                _ => "game data",
            };
            say(&format!("downloading {what}"));
            let p = paths[t].as_str().ok_or(format!("Bungie's manifest has no {t}"))?;
            http.download(&format!("{}{p}", http.bungie), "")?.map(|f| f.reader).ok_or("empty download".to_string())
        });
        match r {
            Ok(d) => return Ok(d),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub fn element(d: u8) -> &'static str {
    match d {
        1 => "Kinetic",
        2 => "Arc",
        3 => "Solar",
        4 => "Void",
        6 => "Stasis",
        7 => "Strand",
        _ => "",
    }
}
/// Reads Bungie's mark out of a perk name such as "[Stagger] Unstoppable".
fn breaker(name: &str) -> u8 {
    ["[Shield-Piercing]", "[Disruption]", "[Stagger]"].iter().position(|m| name.contains(m)).map_or(0, |n| n as u8 + 1)
}
pub fn champion(b: u8) -> &'static str {
    ["", "Barrier", "Overload", "Unstoppable"].get(b as usize).copied().unwrap_or("")
}
pub fn ammo(a: u8) -> &'static str {
    ["", "Primary", "Special", "Heavy"].get(a as usize).copied().unwrap_or("")
}
pub fn class(c: u8) -> &'static str {
    ["Titan", "Hunter", "Warlock"].get(c as usize).copied().unwrap_or("")
}
pub fn tier(t: u8) -> &'static str {
    match t {
        6 => "Exotic",
        5 => "Legendary",
        4 => "Rare",
        3 => "Uncommon",
        2 => "Common",
        _ => "",
    }
}
pub fn slot(b: u32) -> &'static str {
    match b {
        1498876634 => "Kinetic",
        2465295065 => "Energy",
        953998645 => "Power",
        3448274439 => "Helmet",
        3551918588 => "Gauntlets",
        14239492 => "Chest",
        20886954 => "Legs",
        1585787867 => "Class item",
        4023194814 => "Ghost",
        2025709351 => "Sparrow",
        284967655 => "Ship",
        3284755031 => "Subclass",
        _ => "",
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn table(t: &str) -> Res<&'static [u8]> {
        Ok(match t {
            "DestinyInventoryItemDefinition" => include_bytes!("../tests/mini/items.json"),
            "DestinyPlugSetDefinition" => br#"{"900":{"hash":900,"reusablePlugItems":[{"plugItemHash":201,"currentlyCanRoll":true},{"plugItemHash":202,"currentlyCanRoll":false}]},"901":{"hash":901,"reusablePlugItems":[{"plugItemHash":301,"currentlyCanRoll":true},{"plugItemHash":302,"currentlyCanRoll":true}]},"999":{"hash":999,"reusablePlugItems":[]}}"#,
            "DestinyCollectibleDefinition" => br#"{"1":{"itemHash":10,"sourceString":"Source: Testing"}}"#,
            "DestinySandboxPerkDefinition" => br#"{"70":{"hash":70,"displayProperties":{"name":"P","description":"From the perk table."}},"71":{"hash":71,"displayProperties":{"name":"Two Piece","description":"Set text."}},"72":{"hash":72,"displayProperties":{"name":"[Shield-Piercing] Barrier"}}}"#,
            "DestinyBreakerTypeDefinition" => br#"{"1":{"enumValue":1,"displayProperties":{"icon":"/common/barrier.png"}},"2":{"enumValue":2}}"#,
            "DestinyDamageTypeDefinition" => br#"{"1":{"enumValue":3,"transparentIconPath":"/common/solar.png"},"2":{"enumValue":5}}"#,
            "DestinyStatDefinition" => br#"{"1240592695":{"hash":1240592695,"displayProperties":{"name":"Range"}},"155624089":{"hash":155624089,"displayProperties":{"name":"Stability"}}}"#,
            "DestinyEquipableItemSetDefinition" => br#"{"50":{"hash":50,"displayProperties":{"name":"Test Set"},"setPerks":[{"requiredSetCount":2,"sandboxPerkHash":71}]}}"#,
            _ => return Err(format!("no {t}")),
        })
    }
    pub fn mini() -> Defs {
        let mut d = build("v1", table).unwrap();
        // The third perk in each trait slot of the test pistol.
        d.plug_sets.get_mut(&900).unwrap().push((203, true));
        d.plug_sets.get_mut(&901).unwrap().push((999, true));
        d
    }

    #[test]
    fn builds_compact_index() {
        let d = mini();
        assert_eq!(d.items[&10].name, "Test Pistol");
        assert_eq!(d.sources[&10], "Source: Testing");
        assert_eq!((d.elements.len(), d.elements[&3].as_str()), (1, "/common/solar.png"));
        assert!(!d.items.contains_key(&99), "redacted items are dropped");
        assert_eq!(d.items[&203].desc, "From the perk table.");
        assert!(!d.plug_sets.contains_key(&999), "unused plug sets are dropped");
        assert_eq!(d.sets[&50].perks[0], (2, "Two Piece".into(), "Set text.".into()));
    }
    #[test]
    fn champions_come_from_the_frame() {
        let mut d = mini();
        assert_eq!((d.champ(10, 100), d.champ(10, 0), d.champ(20, 0), d.champ(1, 1)), ("Barrier", "Barrier", "", ""));
        assert_eq!((d.champs.len(), d.champs[&1].as_str()), (1, "/common/barrier.png"));
        d.items.get_mut(&401).unwrap().champ = 3;
        assert_eq!(d.champ(10, 401), "Unstoppable", "the frame it has now counts first");
        d.items.get_mut(&100).unwrap().champ = 0;
        d.items.get_mut(&401).unwrap().champ = 0;
        d.items.get_mut(&10).unwrap().champ = 2;
        assert_eq!(d.champ(10, 100), "Overload", "then Bungie's older field");
        assert_eq!(["[Stagger] Unstoppable", "[Disruption] Overload", "Disruption Weapon [Shield-Piercing]", "Disruption Break", ""].map(breaker), [3, 2, 1, 0, 0]);
    }
    #[test]
    fn a_trait_filed_under_barrels_is_still_a_trait() {
        // As Bungie files an old Trench Barrel. Before, which one a name led to was down to chance.
        for _ in 0..20 {
            let mut d = mini();
            let old = Def { hash: 5, name: "Alpha Trait".into(), cat: "barrels".into(), ..Default::default() };
            d.items.insert(5, old);
            d.index();
            assert_eq!((d.col(5), d.canon(5), d.canon(211)), (Col::Trait, 5, 5));
            assert_eq!(d.perk_by_name("Alpha Trait"), Some(5));
        }
    }
    #[test]
    fn enhanced_perks_share_a_canonical_hash() {
        let d = mini();
        assert_eq!(d.canon(211), d.canon(201));
        assert_eq!(d.perk_by_name("alpha trait enhanced"), Some(201));
        assert_ne!(d.canon(201), d.canon(202));
    }
    #[test]
    fn cache_round_trip_and_corruption() {
        let p = std::env::temp_dir().join(format!("vl-defs-{}", std::process::id()));
        mini().save(&p).unwrap();
        assert_eq!(Defs::load(&p).unwrap().canon(211), 201);
        std::fs::write(&p, b"junk").unwrap();
        assert!(Defs::load(&p).is_none());
        let _ = std::fs::remove_file(p);
    }
    #[test]
    fn cut_off_table_is_an_error() {
        let r = build("v", |t| table(t).map(|b| if t.contains("InventoryItem") { &b[..b.len() / 2] } else { b }));
        assert!(r.is_err());
    }
}
