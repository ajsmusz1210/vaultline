//! The commands Claude sees. Answers are compact text.
use crate::actions::{self, Ask};
use crate::app::{App, Data};
use crate::auth;
use crate::community::{MODES, PVE, PVP};
use crate::defs::{self, Col, Def, Defs, ARMOR, SUBCLASS, WEAPON};
use crate::judge::{self, judge, names, Level, Verdict};
use crate::memory::{Build, BuildItem, Farm, Memory, Note, Tag};
use crate::profile::{Item, Loc, Profile, EMPTY};
use crate::purge::{self, MARKS};
use crate::update;
use crate::window;
use crate::util::{clip, date, norm, now, random_hex, Res};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt::Write;

pub const INSTRUCTIONS: &str = "Vaultline is the player's live Destiny 2 gear plus god rolls, perk numbers and popularity, all stored on their PC. Prefer it to web searches or DIM for anything about their gear.
- Start buildcraft with `recall` (their taste, builds, farm list) and `equipped`, then `guide` for the topics you need. Check every link in a build with `perks`. Don't answer from memory: numbers changed often.
- Items are written #12345. Use that as `item` anywhere.
- In perk lists * marks the selected perk; the others in that column can be selected for free.
- Never call `apply_change` until the player has seen the plan from `plan_change` and said yes to it.
- Save what you learn with `remember`: lasting tastes as playstyle, and which suggestions they liked or turned down as feedback.
- Grades come straight from live numbers, never from an opinion. Five parts per mode: barrel, magazine, slot 3, slot 4, masterwork. A barrel, magazine or masterwork counts when it's one of the two most used on that gun; slots 3 and 4 count together when the pair is one of the two most used pairs. 5/5 for a mode is that mode's god roll. 5/5 for both with the most popular masterwork is perfect. The player keeps up to three copies of a gun: a perfect one, a PvE one and a PvP one; without a 5/5, the closest copy for each mode stays (a whole top pair comes first, then the number of parts). The PvE and PvP marks mean the best copy owned for that mode, whether it's 5/5 or not; `item` says how many parts it has. Don't grade rolls yourself: use `item` or `weapon`.
- For purging, offer `open_app`: the player goes through marked guns one by one and dismantles them in game. Bungie allows no app to dismantle, claim bounties or turn in quests. Use `gather_junk` in `plan_change` only if they ask for a batch.
- The usage numbers are republished weekly from the last 30 days of play and checked at every start. Masterwork popularity comes from light.gg, which mixes PvE and PvP. Expert picks in `weapon` are for reading, not for grades. Say so when a gun has no data, and don't fill the gap by guessing.";

type S = &'static str;

fn tool(name: S, read_only: bool, desc: S, props: Value, req: &[&str]) -> Value {
    json!({"name": name, "description": desc,
        "annotations": {"title": name.replace('_', " "), "readOnlyHint": read_only, "destructiveHint": name == "apply_change", "openWorldHint": false},
        "inputSchema": {"type": "object", "properties": props, "required": req, "additionalProperties": false}})
}

pub fn list() -> Value {
    let s = |d: S| json!({"type": "string", "description": d});
    let n = |d: S| json!({"type": "integer", "minimum": 0, "description": d});
    let strs = |d: S| json!({"type": "array", "items": {"type": "string"}, "description": d});
    let marks: Vec<S> = MARKS.iter().map(|p| p.1).collect();
    json!([
        tool("status", true, "Is Vaultline set up, signed in and up to date?", json!({}), &[]),
        tool("sign_in", false, "Open Bungie's sign-in page in the player's browser. They approve it themselves; check with `status` afterwards.", json!({}), &[]),
        tool("equipped", true, "What a character is wearing: weapons, armor with mods, subclass setup, stats and set bonuses. Defaults to the last one played.", json!({"character": s("Titan, Hunter or Warlock")}), &[]),
        tool("find_gear", true, "Search everything the player owns. All filters combine. Weapons show their perk columns.", json!({
            "text": s("Part of a name or type, such as 'hand cannon'"), "slot": s("kinetic, energy, power, helmet, gauntlets, chest, legs, class item"),
            "element": s("kinetic, arc, solar, void, stasis or strand"), "rarity": s("exotic or legendary"), "class": s("Armor for this class"),
            "where": s("vault, postmaster, or a character"), "perks": strs("Weapons that can have all of these at once"),
            "min_tier": n("Gear tier 1-5"), "ammo": s("primary, special or heavy"), "champion": s("barrier, overload or unstoppable: guns that stop that Champion"), "set": s("Armor set name"),
            "archetype": s("Armor archetype, such as Grenadier, Paragon or Siegebreaker"),
            "good_for": {"type": "string", "enum": ["pve", "pvp"], "description": "Only god rolls for this"},
            "limit": n("Default 40, up to 200"), "skip": n("For the next page")}), &[]),
        tool("item", true, "Everything about up to 12 owned items: perks, stats, masterwork, how it compares with what players run now, other copies.", json!({"items": strs("#ids, or names owned once")}), &["items"]),
        tool("weapon", true, "A weapon whether owned or not: perk pool, best PvE and PvP rolls, what players use, where it drops, and the player's copies.", json!({"name": s("Weapon name")}), &["name"]),
        tool("search_items", true, "Search every gun or armor set in the game, owned or not: by what it can roll, type, element and so on, with how to get each one. Use it for 'which guns can roll X' and 'what should I farm'.", json!({
            "kind": {"type": "string", "enum": ["weapons", "armor"]}, "text": s("Part of a name or a source; for armor also what a set or Exotic does"), "perks": strs("Perks the gun must be able to roll together"),
            "type": s("Such as hand cannon"), "element": s("Such as void"), "ammo": s("primary, special or heavy"), "champion": s("barrier, overload or unstoppable"), "frame": s("Such as adaptive"), "class": s("For Exotic armor"),
            "mode": {"type": "string", "enum": ["pve", "pvp"]}, "include_unobtainable": {"type": "boolean"}, "limit": {"type": "integer"}}), &[]),
        tool("perks", true, "What perks, mods or exotic traits really do, with tested numbers from Clarity.", json!({"names": strs("Up to 12 names")}), &["names"]),
        tool("vault_purge", true, "Which guns to keep and which to shard. At most three copies of a gun stay: a perfect one, a PvE one and a PvP one. Without `mark` it gives the counts.", json!({
            "mark": {"type": "string", "enum": marks}, "type": s("Only this item type, such as 'auto rifle'"),
            "limit": n("Default 40, up to 200"), "skip": n("For the next page")}), &[]),
        tool("armor_builds", true, "The best five armor pieces the player owns for the stats they want, with stat totals and set bonuses. Stats without mods, as they are now. Equip one with plan_change.", json!({
            "character": s("Titan, Hunter or Warlock. Defaults to the last one played"), "stats": strs("Up to three of Weapons, Health, Class, Grenade, Super, Melee, most wanted first"),
            "exotic": s("An exotic armor name to build around, or 'none'. Default: whatever scores best"), "set": s("An armor set whose bonus is wanted"),
            "set_pieces": n("2 or 4. Default 2")}), &[]),
        tool("open_app", true, "Open the Vaultline window on the player's PC: their whole inventory with a switchable overlay that marks PvE, PvP and shard, and buttons to send a gun to a character.", json!({}), &[]),
        tool("add_icon", false, "Put a Vaultline icon on the player's desktop, only when they ask for one. It opens the window even when Claude is closed, and they can pin it to the taskbar.", json!({}), &[]),
        tool("install_update", false, "Install the update waiting in Vaultline's updates folder and restart it. Only when the player says so; they can also press Update in the window.", json!({}), &[]),
        tool("guide", true, "Buildcraft fundamentals as of the final sandbox, and the full parts list of any subclass. Read the topics you need before suggesting a build.", json!({
            "topic": s("stats, armor, mods, weapons, ammo, perks, damage, boss, champions, verbs, classes, building, masterworks, origins, pvp or sources; or a class with an element such as 'warlock void'; or 'warlock exotics'")}), &["topic"]),
        tool("plan_change", true, "Work out a gear change and list every step. Changes nothing. Show the steps to the player and wait for a yes before `apply_change`.", json!({
            "changes": {"type": "array", "minItems": 1, "items": {"type": "object", "additionalProperties": false, "required": ["do"], "properties": {
                "do": {"type": "string", "enum": ["equip", "equip_build", "move", "lock", "unlock", "set_perk", "equip_loadout", "save_loadout", "gather_junk"]},
                "item": s("#id, or a name owned once"), "character": s("Which character"), "to": s("For move: vault or a character"),
                "perk": s("For set_perk"), "build": s("For equip_build: the saved build's name"), "slot": n("For in-game loadouts, starting at 1")}}}}), &["changes"]),
        tool("apply_change", false, "Carry out a plan the player has just approved. Works once.", json!({"plan": s("The plan code from plan_change")}), &["plan"]),
        tool("recall", true, "What Vaultline remembers: playstyle, saved builds, farm list (and whether it has dropped), tags and past feedback.", json!({}), &[]),
        tool("remember", false, "Save something for later chats.", json!({
            "kind": {"type": "string", "enum": ["playstyle", "feedback", "build", "farm", "tag"]},
            "text": s("The note itself, or notes for a build, farm entry or tag"), "name": s("Build name, or the weapon to farm"),
            "class": s("For a build"), "activity": s("For a build"), "items": strs("For a build or tag: #ids"), "perks": strs("For farm: the perks wanted"),
            "tag": {"type": "string", "enum": ["keep", "junk"]}}), &["kind"]),
        tool("forget", false, "Delete something remembered.", json!({
            "kind": {"type": "string", "enum": ["playstyle", "feedback", "build", "farm", "tag"]},
            "what": s("Build name, farm weapon, #id of a tagged item, or the number shown by recall")}), &["kind", "what"]),
    ])
}

pub fn call(app: &App, name: &str, a: &Value) -> Res<String> {
    match name {
        "status" => status(app),
        "sign_in" => sign_in(app),
        "equipped" => equipped(app, a),
        "find_gear" => find_gear(app, a),
        "item" => item(app, a),
        "weapon" => weapon(app, a),
        "perks" => perks(app, a),
        "search_items" => crate::lookup::search(&*app.data()?, a),
        "vault_purge" => vault_purge(app, a),
        "armor_builds" => armor_builds(app, a),
        "open_app" => open_app(app),
        "guide" => guide(app, a),
        "install_update" => update::install(&app.dir, update::version_of).map(|v| format!("Vaultline {v} is installed and restarts in a few seconds. Open windows reload by themselves.")),
        "add_icon" => crate::desktop::add_icon(&app.dir).map(|p| format!("The icon is at {}. To pin it, the player right-clicks it and chooses Pin to taskbar (on Windows 11 that may be under Show more options). Windows doesn't let programs pin themselves.", p.display())),
        "plan_change" => plan_change(app, a),
        "apply_change" => apply_change(app, a),
        "recall" => recall(app),
        "remember" => remember(app, a),
        "forget" => forget(app, a),
        _ => Err(format!("There's no command called {name}.")),
    }
}

fn st<'a>(a: &'a Value, k: &str) -> &'a str {
    a[k].as_str().unwrap_or("").trim()
}
fn strs(a: &Value, k: &str) -> Vec<String> {
    a[k].as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
fn page(a: &Value) -> (usize, usize) {
    ((a["limit"].as_u64().unwrap_or(40) as usize).clamp(1, 200), a["skip"].as_u64().unwrap_or(0) as usize)
}

fn status(app: &App) -> Res<String> {
    let mut o = String::new();
    if let Some(s) = &app.setup {
        writeln!(o, "Setup: {s}").unwrap();
    }
    let (word, bad, data) = app.status();
    let signed = app.auth.signed_in();
    writeln!(o, "Bungie sign-in: {}", if signed { "signed in" } else { "not signed in" }).unwrap();
    let last = app.auth.outcome();
    if !last.is_empty() && !(signed && last == "Signed in.") {
        writeln!(o, "Last sign-in: {last}").unwrap();
    }
    writeln!(o, "Game data: {word}").unwrap();
    if let Some(d) = data {
        let r: usize = d.comm.rolls.values().map(|v| v.len()).sum();
        writeln!(o, "Items {} (version {}), expert rolls {r}, usage numbers from {}, tested perk notes {}", d.defs.items.len(), d.defs.version, d.comm.pop_date, d.comm.clarity.len()).unwrap();
    }
    for b in bad {
        writeln!(o, "Problem: {b}").unwrap();
    }
    writeln!(o, "Vaultline {}. Files are in {}", env!("CARGO_PKG_VERSION"), app.dir.display()).unwrap();
    writeln!(o, "Last opened as: {}", crate::native::last(&app.dir)).unwrap();
    match update::ready(&app.dir) {
        Some((h, _)) => writeln!(o, "Update ready: {} - {}", h.version, h.notes).unwrap(),
        None => writeln!(o, "No update waiting. New versions go in {}", update::folders(&app.dir)[0].display()).unwrap(),
    }
    let (n, at, bad) = crate::lightgg::state(&app.dir);
    write!(o, "Masterwork popularity: {n} guns").unwrap();
    if at > 0 {
        write!(o, ", oldest reading {} days old", (now() - at) / 86400).unwrap();
    }
    writeln!(o, "{}", if bad.is_empty() { ".".into() } else { format!(". Stopped early because {bad}; it tries again in a day, and expert picks stand in.") }).unwrap();
    o += "Data: Bungie.net; god rolls from 48klocs' DIM wish list; tested perk numbers from Clarity (d2clarity.com); usage from devinamar/d2-perk-popularity; masterwork popularity from light.gg; missing drop sources from DestinyItemManager/d2-additional-info (MIT).";
    Ok(o)
}

fn sign_in(app: &App) -> Res<String> {
    if let Some(s) = &app.setup {
        return Err(s.clone());
    }
    let url = app.auth.begin()?;
    let how = if window::open(&url) { "Bungie's sign-in page is opening in the browser." } else { "Open this address on the PC running Vaultline:" };
    Ok(format!(
        "{how}\n{url}\n\nThe player approves it there. The browser will then warn that the connection isn't private, because the last page is served by Vaultline on this PC (https://127.0.0.1:{}). They choose Advanced, then Continue to 127.0.0.1. It stays open for 10 minutes. Check with `status`.",
        auth::PORT
    ))
}

fn stat_order(h: u32) -> usize {
    [2996146975, 392767087, 1943323491, 1735777505, 144602215, 4244567218, 4043523819, 1240592695, 155624089, 943549884, 4188031367, 1345609583]
        .iter()
        .position(|x| *x == h)
        .unwrap_or(99)
}
/// Bungie's hidden or duplicate numbers that only add noise.
const HIDDEN: [u32; 3] = [1935470627, 1480404414, 3897883278];

fn stats(l: &[(u32, i64)], d: &Defs) -> String {
    let mut v: Vec<_> = l.iter().filter(|(h, x)| !HIDDEN.contains(h) && *x != 0).filter_map(|(h, x)| Some((stat_order(*h), d.stats.get(h)?, x))).collect();
    v.sort();
    v.iter().map(|(_, n, x)| format!("{n} {x}")).collect::<Vec<_>>().join(", ")
}

fn col_text(c: &crate::profile::Column, d: &Defs) -> String {
    let mut v: Vec<String> = c.options.iter().map(|h| format!("{}{}", d.name(*h), if *h == c.active && c.options.len() > 1 { "*" } else { "" })).collect();
    v.dedup();
    v.join("/")
}

fn head(i: &Item, p: &Profile) -> String {
    let mut v = vec![];
    let ty = format!("{} {} {}", if i.tier == 6 { "Exotic" } else { "" }, if i.kind == WEAPON { defs::element(i.dmg) } else { "" }, i.ty);
    v.push(ty.split_whitespace().collect::<Vec<_>>().join(" "));
    if i.gear_tier > 0 {
        v.push(format!("T{}", i.gear_tier));
    }
    if i.power > 0 {
        v.push(i.power.to_string());
    }
    v.push(if i.equipped { format!("on {}", p.place(i.loc)) } else { p.place(i.loc) });
    for (on, w) in [(i.locked, "locked"), (i.crafted, "crafted"), (i.masterworked, "masterworked")] {
        if on {
            v.push(w.into());
        }
    }
    format!("#{} {} ({})", i.short, i.name, v.join(", "))
}

fn traits(i: &Item, d: &Defs) -> String {
    i.cols.iter().filter(|c| c.kind == Col::Trait).map(|c| col_text(c, d)).collect::<Vec<_>>().join(" | ")
}

fn short_verdict(v: &Verdict) -> String {
    if !v.known {
        return "no data".into();
    }
    [PVE, PVP].iter().filter(|m| v.modes[**m].ranked).map(|m| format!("{} {}/5{}", MODES[*m], v.modes[*m].count(), if v.modes[*m].level == Level::God { " god roll" } else { "" })).collect::<Vec<_>>().join(", ")
}

fn line(i: &Item, p: &Profile, x: &Data) -> String {
    let mut s = head(i, p);
    if i.kind == WEAPON {
        write!(s, " | {} [{}]", traits(i, &x.defs), short_verdict(&judge(i, &x.defs, &x.comm))).unwrap();
        if !i.champ(&x.defs).is_empty() {
            write!(s, " | stops {}", i.champ(&x.defs)).unwrap();
        }
    } else if i.kind == ARMOR {
        let a = armor_text(i, &x.defs);
        if !a.is_empty() {
            write!(s, " | {a}").unwrap();
        }
        if let Some(b) = x.defs.sets.get(&i.set) {
            write!(s, " | {}", b.name).unwrap();
        }
        write!(s, " | {}", stats(&i.stats, &x.defs)).unwrap();
    }
    s
}

fn equipped(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let p = app.gear(&x, false)?;
    let d = &x.defs;
    let c = p.char(st(a, "character"))?;
    let ch = &p.chars[c];
    let mut o = format!("{} - {}, power {}\nStats: {}\n", p.name, ch.label, ch.power, stats(&ch.stats, d));
    let mut on: Vec<&Item> = p.items.iter().filter(|i| i.loc == Loc::Char(c) && i.equipped).collect();
    let order = ["Subclass", "Kinetic", "Energy", "Power", "Helmet", "Gauntlets", "Chest", "Legs", "Class item"];
    on.sort_by_key(|i| order.iter().position(|s| *s == defs::slot(i.bucket)));
    let mut sets: BTreeMap<u32, u8> = BTreeMap::new();
    for i in on {
        writeln!(o, "\n{}", line(i, &p, &x)).unwrap();
        let extra: Vec<&str> = i
            .cols
            .iter()
            .filter(|c| c.active != 0 && c.active != EMPTY && (i.kind != WEAPON || !matches!(c.kind, Col::Trait | Col::Other)))
            .filter_map(|c| d.items.get(&c.active))
            .filter(|q| !cosmetic(q))
            .map(|q| q.name.as_str())
            .collect();
        if !extra.is_empty() {
            writeln!(o, "  {}", extra.join(", ")).unwrap();
        }
        if i.kind == ARMOR && i.set != 0 {
            *sets.entry(i.set).or_default() += 1;
        }
    }
    for (h, n) in sets {
        if let Some(s) = d.sets.get(&h) {
            for (need, name, text) in s.perks.iter().filter(|b| b.0 <= n) {
                writeln!(o, "\nSet bonus {} {need}-piece - {name}: {}", s.name, one_line(text)).unwrap();
            }
        }
    }
    let used: Vec<String> = ch.loadouts.iter().enumerate().filter(|(_, l)| !l.is_empty()).map(|(n, _)| (n + 1).to_string()).collect();
    if !used.is_empty() {
        writeln!(o, "\nIn-game loadouts saved in slots {}.", used.join(", ")).unwrap();
    }
    Ok(o)
}

fn cosmetic(q: &Def) -> bool {
    q.name.is_empty()
        || q.name.starts_with("Empty ")
        || q.name.starts_with("Default ")
        || ["shader", "skins", "ornament", "tracker", "memento", "kill_vfx", "spawnfx", "tiering"].iter().any(|w| q.cat.contains(w))
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_gear(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let p = app.gear(&x, false)?;
    let d = &x.defs;
    let low = |k: &str| st(a, k).to_lowercase();
    let (text, slot, elem, rar, class, wh, ammo, set) = (low("text"), low("slot"), low("element"), low("rarity"), low("class"), low("where"), low("ammo"), low("set"));
    let champ = low("champion");
    let arch = low("archetype");
    if !arch.is_empty() && !crate::armor::ARCHETYPES.iter().any(|a| a.0.eq_ignore_ascii_case(&arch)) {
        return Err(format!("\"{arch}\" isn't an archetype. Use one of: {}.", crate::armor::ARCHETYPES.iter().map(|a| a.0).collect::<Vec<_>>().join(", ")));
    }
    for (k, v, ok) in [
        ("slot", &slot, vec!["kinetic", "energy", "power", "helmet", "gauntlets", "chest", "legs", "class item"]),
        ("element", &elem, vec!["kinetic", "arc", "solar", "void", "stasis", "strand"]),
        ("rarity", &rar, vec!["exotic", "legendary", "rare", "uncommon", "common"]),
        ("class", &class, vec!["titan", "hunter", "warlock"]),
        ("ammo", &ammo, vec!["primary", "special", "heavy"]),
        ("champion", &champ, vec!["barrier", "overload", "unstoppable"]),
    ] {
        if !v.is_empty() && !ok.contains(&v.as_str()) {
            return Err(format!("\"{v}\" isn't a {k}. Use one of: {}.", ok.join(", ")));
        }
    }
    let mut want = vec![];
    for n in strs(a, "perks") {
        want.push(d.perk_by_name(&n).ok_or_else(|| unknown_perk(&n, d))?);
    }
    let place = match wh.as_str() {
        "" | "vault" | "postmaster" => None,
        w => Some(p.char(w)?),
    };
    let good = match low("good_for").as_str() {
        "pve" => Some(PVE),
        "pvp" => Some(PVP),
        _ => None,
    };
    let min = a["min_tier"].as_i64().unwrap_or(0);
    let mut v: Vec<&Item> = p
        .items
        .iter()
        .filter(|i| i.kind != SUBCLASS)
        .filter(|i| text.is_empty() || i.name.to_lowercase().contains(&text) || i.ty.to_lowercase().contains(&text))
        .filter(|i| slot.is_empty() || defs::slot(i.bucket).to_lowercase() == slot)
        .filter(|i| elem.is_empty() || (i.kind == WEAPON && defs::element(i.dmg).to_lowercase() == elem))
        .filter(|i| rar.is_empty() || defs::tier(i.tier).to_lowercase() == rar)
        .filter(|i| class.is_empty() || (i.kind == ARMOR && defs::class(i.class).to_lowercase() == class))
        .filter(|i| ammo.is_empty() || (i.kind == WEAPON && defs::ammo(i.ammo).to_lowercase() == ammo))
        .filter(|i| champ.is_empty() || i.champ(d).to_lowercase() == champ)
        .filter(|i| set.is_empty() || d.sets.get(&i.set).is_some_and(|s| s.name.to_lowercase().contains(&set)))
        .filter(|i| match wh.as_str() {
            "" => true,
            "vault" => i.loc == Loc::Vault,
            "postmaster" => matches!(i.loc, Loc::Postmaster(_)),
            _ => Some(i.loc) == place.map(Loc::Char),
        })
        .filter(|i| i.gear_tier >= min)
        .filter(|i| arch.is_empty() || (i.kind == ARMOR && crate::armor::info(i, d).name().eq_ignore_ascii_case(&arch)))
        .filter(|i| {
            want.is_empty() || {
                let all: Vec<Vec<u32>> = i
                    .cols
                    .iter()
                    .filter(|c| matches!(c.kind, Col::Trait | Col::Barrel | Col::Mag | Col::Stock | Col::Grip | Col::Origin))
                    .map(|c| c.options.iter().map(|h| d.canon(*h)).collect())
                    .collect();
                i.kind == WEAPON && judge::can_make(&want, &all)
            }
        })
        .filter(|i| good.is_none_or(|m| i.kind == WEAPON && judge(i, d, &x.comm).modes[m].level == Level::God))
        .collect();
    if v.is_empty() {
        return Ok("Nothing you own matches that.".into());
    }
    v.sort_by(|a, b| (b.kind, &a.ty, &a.name, b.gear_tier, b.power, &a.id).cmp(&(a.kind, &b.ty, &b.name, a.gear_tier, a.power, &b.id)));
    let (lim, skip) = page(a);
    let total = v.len();
    let mut o = String::new();
    for i in v.iter().skip(skip).take(lim) {
        writeln!(o, "{}", line(i, &p, &x)).unwrap();
    }
    o += &more(total, skip, lim);
    Ok(o)
}

fn more(total: usize, skip: usize, lim: usize) -> String {
    let end = (skip + lim).min(total);
    if skip >= total {
        format!("There are only {total}.")
    } else if end < total {
        format!("Showing {}-{end} of {total}. Use skip {end} for more.", skip + 1)
    } else {
        format!("{total} in total.")
    }
}

fn unknown_perk(n: &str, d: &Defs) -> String {
    let k = norm(n);
    let mut near: Vec<&str> = d.perk_names().filter(|(x, _)| x.contains(&k) || k.contains(x.as_str())).map(|(_, h)| d.name(*h)).collect();
    near.sort();
    near.truncate(6);
    format!("There's no weapon perk called \"{n}\".{}", if near.is_empty() { String::new() } else { format!(" Did you mean {}?", near.join(", ")) })
}

fn item(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let p = app.gear(&x, false)?;
    let d = &x.defs;
    let keys = strs(a, "items");
    if keys.is_empty() {
        return Err("Say which item.".into());
    }
    let mut o = String::new();
    for k in keys.iter().take(12) {
        let i = match p.find(k) {
            Ok(i) => i,
            Err(e) => {
                writeln!(o, "{e}\n").unwrap();
                continue;
            }
        };
        writeln!(o, "{}", head(i, &p)).unwrap();
        if i.kind == ARMOR {
            let a = armor_text(i, d);
            writeln!(o, "  Archetype: {}", if a.is_empty() { "none, older armor".into() } else { a }).unwrap();
        }
        if !i.champ(d).is_empty() {
            writeln!(o, "  Stops Champions: {}", i.champ(d)).unwrap();
        }
        for c in &i.cols {
            let shown = match c.kind {
                Col::Other => i.kind == SUBCLASS && d.items.get(&c.active).is_some_and(|q| !cosmetic(q)),
                _ => d.items.get(&c.active).is_none_or(|q| !cosmetic(q)),
            };
            if i.kind == ARMOR && c.options.iter().any(|h| purge::tuning(d, *h)) {
                writeln!(o, "  Tuning: {}", col_text(c, d)).unwrap();
            } else if shown {
                let label = match c.kind {
                    Col::Frame => "Frame",
                    Col::Barrel => "Barrel",
                    Col::Mag => "Magazine",
                    Col::Stock => "Stock",
                    Col::Grip => "Grip",
                    Col::Trait => "Trait",
                    Col::Origin => "Origin",
                    Col::Masterwork => "Masterwork",
                    Col::Mod => "Mod",
                    Col::Other => "",
                };
                writeln!(o, "  {label}{}{}", if label.is_empty() { "" } else { ": " }, col_text(c, d)).unwrap();
            }
        }
        let s = stats(&i.stats, d);
        if !s.is_empty() {
            writeln!(o, "  {}: {s}", if i.kind == ARMOR { "Stats without mods" } else { "Stats as selected now" }).unwrap();
        }
        if i.kind == WEAPON {
            let v = judge(i, d, &x.comm);
            for m in [PVE, PVP] {
                writeln!(o, "  {}", judge::line(m, &v.modes[m], d)).unwrap();
            }
            if v.perfect() {
                writeln!(o, "  Perfect: 5/5 for both, with the most popular masterwork.").unwrap();
            }
            writeln!(o, "  https://www.light.gg/db/items/{}/", i.hash).unwrap();
        }
        if let Some(b) = d.sets.get(&i.set) {
            for (n, name, t) in &b.perks {
                writeln!(o, "  {} {n}-piece - {name}: {}", b.name, one_line(t)).unwrap();
            }
        }
        let twins: Vec<String> = p.items.iter().filter(|q| q.name == i.name && q.dmg == i.dmg && q.id != i.id).map(|q| format!("#{}", q.short)).collect();
        if !twins.is_empty() {
            writeln!(o, "  Other copies: {}", twins.join(", ")).unwrap();
        }
        o.push('\n');
    }
    Ok(o.trim_end().into())
}

fn weapon(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let d = &x.defs;
    let q = st(a, "name").to_lowercase();
    if q.is_empty() {
        return Err("Say which weapon.".into());
    }
    let all: Vec<&Def> = d.items.values().filter(|i| i.kind == WEAPON && i.tier >= 4 && !i.sockets.is_empty()).collect();
    let mut v: Vec<&Def> = all.iter().copied().filter(|i| i.name.to_lowercase() == q).collect();
    if v.is_empty() {
        let mut names: Vec<&str> = all.iter().filter(|i| i.name.to_lowercase().contains(&q)).map(|i| i.name.as_str()).collect();
        names.sort();
        names.dedup();
        match names.len() {
            0 => return Err(format!("There's no weapon called \"{}\".", st(a, "name"))),
            1 => v = all.iter().copied().filter(|i| i.name == names[0]).collect(),
            _ => return Ok(format!("Which one? {}", clip(&names.join(", "), 900))),
        }
    }
    let p = app.gear(&x, false);
    let mine = |h: u32| p.as_ref().map(|p| p.items.iter().filter(|i| i.hash == h).count()).unwrap_or(0);
    let used = |h: &u32| (0..2).filter_map(|m| x.comm.pop[m].get(h)).map(|p| p.copies).max().unwrap_or(0);
    // The version people use now comes first; dummy copies without a perk pool are noise.
    v.sort_by_key(|i| (std::cmp::Reverse(used(&i.hash)), std::cmp::Reverse(mine(i.hash)), i.hash));
    let live: Vec<&Def> = v.iter().copied().filter(|i| used(&i.hash) > 0 || mine(i.hash) > 0 || x.comm.rolls.contains_key(&i.hash)).collect();
    let v = if live.is_empty() { v } else { live };
    let mut o = String::new();
    let mut seen: Vec<String> = vec![];
    for i in &v {
        let mut pool = String::new();
        let mut order: Vec<Vec<u32>> = vec![];
        for s in &i.sockets {
            let plugs = d.plug_sets.get(&s.random).or_else(|| d.plug_sets.get(&s.reuse));
            let kind = plugs.and_then(|l| l.first()).map_or(d.col(s.init), |f| d.col(f.0));
            if !matches!(kind, Col::Trait | Col::Origin | Col::Frame) {
                continue;
            }
            let mut n: Vec<&str> = match plugs {
                Some(l) => l.iter().filter(|q| q.1).map(|q| q.0).filter(|h| crate::lookup::real_perk(d, *h)).map(|h| d.name(d.canon(h))).collect(),
                None => vec![d.name(s.init)],
            };
            n.sort();
            n.dedup();
            if kind == Col::Trait {
                order.push(plugs.into_iter().flatten().map(|q| d.canon(q.0)).collect());
            }
            if !n.is_empty() && n != ["?"] {
                writeln!(pool, "  {}: {}", match kind { Col::Trait => "Trait", Col::Origin => "Origin", _ => "Frame" }, n.join(", ")).unwrap();
            }
        }
        // Holofoil and other twins have the same pool and data.
        let key = format!("{pool}{}", used(&i.hash));
        if seen.contains(&key) || seen.len() == 3 {
            continue;
        }
        seen.push(key);
        writeln!(o, "{} - {} {} {}, {} ammo, {} slot", i.name, defs::tier(i.tier), defs::element(i.dmg), i.ty, defs::ammo(i.ammo).to_lowercase(), defs::slot(i.bucket).to_lowercase()).unwrap();
        o += &crate::lookup::how(&x, i.hash);
        o += &pool;
        for m in [PVE, PVP] {
            let mut r: Vec<_> = x.comm.advice(i.hash, m).into_iter().filter(|r| r.traits.len() > 1).collect();
            let pop = x.comm.pop[m].get(&i.hash);
            let share = |t: &[u32]| {
                let hit = pop.and_then(|p| p.pairs.iter().find(|(q, _)| q.len() == t.len() && q.iter().all(|h| t.contains(h))));
                hit.map_or(0.0, |h| h.1)
            };
            r.sort_by(|a, b| b.god.cmp(&a.god).then(share(&b.traits).total_cmp(&share(&a.traits))).then(a.traits.cmp(&b.traits)));
            r.dedup_by(|a, b| a.traits == b.traits);
            for g in r.iter().take(5) {
                let mut t = g.traits.clone();
                t.sort_by_key(|h| order.iter().position(|c| c.contains(h)));
                writeln!(o, "  {} {}: {}{}", MODES[m], if g.god { "expert pick" } else { "expert suggestion" }, names(d, &t), parts(d, &g.barrels, &g.mags)).unwrap();
            }
            if let Some(t) = r.first().and_then(|g| x.comm.notes.get(g.note as usize)).filter(|t| !t.is_empty()) {
                writeln!(o, "    {t}").unwrap();
            }
            if let Some(q) = pop {
                let l: Vec<String> = q.pairs.iter().take(5).map(|(t, s)| format!("{} {:.0}%", names(d, t), s * 100.0)).collect();
                writeln!(o, "  {} use: #{} of {} weapons, {} copies seen{}. {}", MODES[m], q.rank, q.of, q.copies, if q.stale { ", not used lately" } else if !q.trusted { ", too few to grade by" } else { "" }, l.join("; ")).unwrap();
            }
        }
        for m in [PVE, PVP] {
            let (l, light) = x.comm.masterworks(i.hash, m);
            if light {
                writeln!(o, "  Masterworks on light.gg (PvE and PvP together): {}", l.iter().map(|(n, x)| format!("{n} {:.0}%", x * 100.0)).collect::<Vec<_>>().join(", ")).unwrap();
                break;
            } else if !l.is_empty() {
                writeln!(o, "  Masterwork experts ask for in {}: {}", MODES[m], l.iter().map(|x| x.0).collect::<Vec<_>>().join(" or ")).unwrap();
            }
        }
        writeln!(o, "  https://www.light.gg/db/items/{}/\n", i.hash).unwrap();
    }
    match &p {
        Ok(p) => {
            let own: Vec<String> = p.items.iter().filter(|i| i.kind == WEAPON && i.name == v[0].name).map(|i| line(i, p, &x)).collect();
            o += &if own.is_empty() { "You don't own one.".into() } else { format!("Your copies:\n{}", own.join("\n")) };
        }
        Err(e) => write!(o, "Your copies: {e}").unwrap(),
    }
    Ok(o)
}

fn parts(d: &Defs, b: &[u32], m: &[u32]) -> String {
    let f = |l: &[u32]| l.iter().take(3).map(|h| d.name(*h)).collect::<Vec<_>>().join("/");
    let v: Vec<String> = [b, m].iter().filter(|l| !l.is_empty()).map(|l| f(l)).collect();
    if v.is_empty() { String::new() } else { format!(" ({})", v.join(", ")) }
}

fn perks(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let d = &x.defs;
    let mut o = String::new();
    for n in strs(a, "names").iter().take(12) {
        let k = norm(n);
        let mut v: Vec<&Def> = d.items.values().filter(|i| !i.cat.is_empty() && norm(&i.name) == k).collect();
        // Prefer the version with a description, then a stable choice.
        v.sort_by_key(|i| (i.desc.is_empty(), matches!(defs::col(&i.cat), Col::Other), d.canon(i.hash), i.hash));
        let Some(f) = v.first() else {
            writeln!(o, "{}\n", unknown_perk(n, d)).unwrap();
            continue;
        };
        writeln!(o, "{} ({})", f.name, if f.ty.is_empty() { "perk" } else { &f.ty }).unwrap();
        writeln!(o, "  In game: {}", if f.desc.is_empty() { "no description".into() } else { one_line(&f.desc) }).unwrap();
        // Clarity may be filed under the normal or the enhanced version.
        let mut seen = vec![];
        for i in &v {
            if let Some(t) = x.comm.clarity.get(&i.hash) {
                if !seen.contains(&t) {
                    seen.push(t);
                    writeln!(o, "  Tested{}: {}", if i.ty.contains("Enhanced") { " (enhanced)" } else { "" }, t.replace('\n', "\n    ")).unwrap();
                }
            }
        }
        if seen.is_empty() {
            writeln!(o, "  Clarity has no tested numbers for this one.").unwrap();
        }
        o.push('\n');
    }
    if o.is_empty() {
        return Err("Say which perk.".into());
    }
    Ok(o.trim_end().into())
}

fn vault_purge(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    if x.comm.rolls.is_empty() || x.comm.pop.iter().any(|p| p.is_empty()) {
        return Err("The usage numbers haven't finished downloading, so nothing can be judged safely yet. Check `status`.".into());
    }
    let p = app.gear(&x, false)?;
    let ty = st(a, "type").to_lowercase();
    let rows = purge::sort(&p, &x.defs, &x.comm, &app.store.read()?);
    let rows: Vec<_> = rows.into_iter().filter(|r| ty.is_empty() || r.item.ty.to_lowercase().contains(&ty)).collect();
    let mut o = String::new();
    let Some(want) = MARKS.iter().find(|q| q.1 == st(a, "mark")) else {
        writeln!(o, "Vault: {} items.", p.vault_count).unwrap();
        for (k, id, label) in MARKS {
            let (w, r) = rows.iter().filter(|r| r.mark.is_in(k)).fold((0, 0), |(w, r), x| if x.item.kind == WEAPON { (w + 1, r) } else { (w, r + 1) });
            if w + r > 0 {
                writeln!(o, "{label} ({id}): {w} weapons, {r} armor").unwrap();
            }
        }
        o += "A gun that's the best copy for both is counted under PvE and under PvP; `both` has just those. ";
        o += "Ask for a mark to see its items, or use open_app so the player can go through them.";
        return Ok(o);
    };
    let v: Vec<_> = rows.iter().filter(|r| r.mark.is_in(want.0)).collect();
    if v.is_empty() {
        return Ok(format!("{}: none.", want.2));
    }
    let (lim, skip) = page(a);
    writeln!(o, "{}:", want.2).unwrap();
    for r in v.iter().skip(skip).take(lim) {
        write!(o, "{} - {}", line(r.item, &p, &x), r.why).unwrap();
        if r.copies > 0 {
            write!(o, " ({})", if r.copies == 1 { "only copy".into() } else { format!("{} copies", r.copies) }).unwrap();
        }
        o.push('\n');
    }
    o += &more(v.len(), skip, lim);
    Ok(o)
}

fn open_app(app: &App) -> Res<String> {
    let url = window::address(app)?;
    if crate::desktop::open_from_claude(app) {
        return Ok("Vaultline is opening in its own window. It stays open when Claude closes.".into());
    }
    Ok(if window::open_window(&url) { "The Vaultline window is opening. It keeps working while Claude or the desktop icon's copy is running.".into() } else { format!("Open this on the PC running Vaultline: {url}") })
}

/// Fundamentals by topic, or the live list of a subclass's parts or a class's exotic armor.
fn guide(app: &App, a: &Value) -> Res<String> {
    let t = st(a, "topic").to_lowercase();
    // For finding bugs in Vaultline itself.
    if t == "check perks" {
        return app.data().map(|x| crate::audit::report(&x.defs, &x.comm));
    }
    let parts: Vec<(&str, &str)> = include_str!("guide.md").split("## ").filter_map(|s| s.split_once('\n')).map(|(h, b)| (h.trim(), b.trim())).collect();
    if let Some((_, b)) = parts.iter().find(|p| p.0 == t) {
        return Ok(b.to_string());
    }
    let class = ["titan", "hunter", "warlock"].into_iter().find(|c| t.contains(c));
    let el = [("prism", "prism"), ("arc", "arc"), ("solar", "solar"), ("void", "void"), ("stasis", "stasis"), ("strand", "strand")].into_iter().find(|e| t.split_whitespace().any(|w| w.starts_with(e.0)));
    let x = app.data()?;
    let d = &x.defs;
    let text = |i: &Def, max: usize| {
        let s = x.comm.clarity.get(&i.hash).map(|t| one_line(t)).unwrap_or_else(|| one_line(&i.desc));
        clip(&s, max)
    };
    let mut o = String::new();
    if let (Some(c), true) = (class, t.contains("exotic")) {
        let mut v: Vec<&Def> = d.items.values().filter(|i| i.kind == ARMOR && i.tier == defs::EXOTIC && defs::class(i.class).eq_ignore_ascii_case(c)).collect();
        v.sort_by_key(|i| (&i.name, i.sockets.is_empty(), i.hash));
        v.dedup_by_key(|i| &i.name);
        for i in v {
            let tr = i.sockets.iter().filter_map(|s| d.items.get(&s.init)).find(|q| defs::col(&q.cat) == Col::Frame && !q.name.is_empty());
            writeln!(o, "{} ({}){}", i.name, defs::slot(i.bucket), tr.map_or(String::new(), |q| format!(" - {}: {}", q.name, text(q, 330)))).unwrap();
        }
    } else if let (Some(c), Some(e)) = (class, el) {
        for (kind, label) in [("supers", "Supers"), ("aspects", "Aspects"), ("totems", "Aspects"), ("fragments", "Fragments"), ("trinkets", "Fragments"), ("grenades", "Grenades"), ("melee", "Melee"), ("class_abilities", "Class ability")] {
            let mut v: Vec<&Def> = d.items.values().filter(|i| {
                let mut w = i.cat.split('.');
                let (who, what, k) = (w.next().unwrap_or(""), w.next().unwrap_or(""), w.next().unwrap_or(""));
                (who == c || who == "shared") && what.starts_with(e.1) && k == kind && !cosmetic(i) && !i.desc.is_empty()
            }).collect();
            v.sort_by_key(|i| (&i.name, !x.comm.clarity.contains_key(&i.hash), i.hash));
            v.dedup_by_key(|i| &i.name);
            if !v.is_empty() {
                writeln!(o, "{label}:").unwrap();
                for i in v {
                    writeln!(o, "- {}: {}", i.name, text(i, 300)).unwrap();
                }
            }
        }
    }
    if o.is_empty() {
        return Err(format!("Topics: {}. Or a class with an element (\"warlock void\"), or \"warlock exotics\".", parts.iter().map(|p| p.0).collect::<Vec<_>>().join(", ")));
    }
    Ok(o + "Texts are shortened. Use `perks` for a full one.")
}

/// "Grenadier: Grenade, Super, third Melee, tuning raises Melee", or empty for older armor.
fn armor_text(i: &Item, d: &Defs) -> String {
    let a = crate::armor::info(i, d);
    if a.arch.is_none() {
        return String::new();
    }
    let n = |k: &usize| crate::armor::STAT_NAMES[*k];
    let mut s = format!("{}: {}", a.name(), a.roles.iter().take(2).map(n).collect::<Vec<_>>().join(", "));
    if let Some(t) = a.roles.get(2) {
        write!(s, ", third {}", n(t)).unwrap();
    }
    if let Some(t) = &a.tuned {
        write!(s, ", tuning raises {}", n(t)).unwrap();
    }
    s
}

fn armor_builds(app: &App, a: &Value) -> Res<String> {
    let x = app.data()?;
    let p = app.gear(&x, false)?;
    let d = &x.defs;
    let c = p.char(st(a, "character"))?;
    let mut focus = vec![];
    for s in strs(a, "stats") {
        focus.push(crate::armor::stat_by_name(&s).ok_or(format!("\"{s}\" isn't an armor stat. Use Weapons, Health, Class, Grenade, Super or Melee."))?);
    }
    let ex = st(a, "exotic");
    let exotic = if ex.is_empty() {
        crate::armor::Exotic::Any
    } else if ex.eq_ignore_ascii_case("none") {
        crate::armor::Exotic::None
    } else {
        let h = p.items.iter().find(|i| i.kind == ARMOR && i.tier == defs::EXOTIC && i.class == p.chars[c].class && i.name.eq_ignore_ascii_case(ex)).ok_or(format!("Your {} has no exotic armor called {ex}.", p.chars[c].label))?;
        crate::armor::Exotic::This(h.hash)
    };
    let sn = st(a, "set").to_lowercase();
    let set = if sn.is_empty() {
        None
    } else {
        let h = p.items.iter().filter(|i| i.kind == ARMOR && i.class == p.chars[c].class).map(|i| i.set).find(|h| d.sets.get(h).is_some_and(|s| s.name.to_lowercase().contains(&sn))).ok_or(format!("Your {} has no armor from a set called {sn}.", p.chars[c].label))?;
        Some((h, (a["set_pieces"].as_u64().unwrap_or(2)).clamp(1, 5) as u8))
    };
    let list = crate::armor::find(&p, &crate::armor::Want { class: p.chars[c].class, focus, exotic, set }, 5);
    if list.is_empty() {
        return Err(format!("No armor fits that for your {}. Try without the exotic or the set.", p.chars[c].label));
    }
    let mut o = format!("Best armor for your {} (stats without mods):\n", p.chars[c].label);
    for (n, b) in list.iter().enumerate() {
        let t: Vec<String> = crate::armor::STAT_NAMES.iter().zip(b.totals).map(|(s, v)| format!("{s} {v}")).collect();
        writeln!(o, "\n{}. {}", n + 1, t.join(", ")).unwrap();
        for i in &b.pieces {
            let a = armor_text(i, d);
            writeln!(o, "  {} {}{}", defs::slot(i.bucket), head(i, &p), if a.is_empty() { String::new() } else { format!(" | {a}") }).unwrap();
        }
        for (h, k) in crate::armor::sets(b) {
            if let Some(s) = d.sets.get(&h) {
                for (need, name, _) in s.perks.iter().filter(|x| x.0 <= k) {
                    writeln!(o, "  Set bonus {} {need}-piece: {name}", s.name).unwrap();
                }
            }
        }
    }
    Ok(o + "\nMods, tuning and the subclass add to these.")
}

/// Visible stats in the game's order, for the window.
pub fn stat_list(l: &[(u32, i64)], d: &Defs) -> Vec<(String, i64)> {
    let mut v: Vec<_> = l.iter().filter(|(h, x)| !HIDDEN.contains(h) && *x != 0).filter_map(|(h, x)| Some((stat_order(*h), d.stats.get(h)?.clone(), *x))).collect();
    v.sort();
    v.into_iter().map(|x| (x.1, x.2)).collect()
}

fn plan_change(app: &App, a: &Value) -> Res<String> {
    let asks: Vec<Ask> = serde_json::from_value(a["changes"].clone()).map_err(|e| format!("That change isn't filled in right: {e}"))?;
    let x = app.data()?;
    let p = app.gear(&x, true)?;
    let m = app.store.read()?;
    let junk: Vec<String> = if asks.iter().any(|a| a.what == "gather_junk") {
        purge::batch(&purge::sort(&p, &x.defs, &x.comm, &m)).map(|r| r.item.id.clone()).collect()
    } else {
        vec![]
    };
    let pl = actions::plan(&asks, &p, &x.defs, &m, &junk)?;
    let code = random_hex(4)?;
    let mut o = format!("Plan {code} - nothing has changed yet.\n");
    for (n, s) in pl.steps.iter().enumerate() {
        writeln!(o, "{}. {}", n + 1, actions::text(s, &p)).unwrap();
    }
    for n in &pl.notes {
        writeln!(o, "Note: {n}").unwrap();
    }
    if pl.steps.iter().any(|s| !matches!(s, actions::Step::Move { .. } | actions::Step::Pull { .. } | actions::Step::Lock { .. })) {
        o += "Equipping and perk changes need the character in orbit, in a social space, or the game closed.\n";
    }
    o += "Show this to the player. After a yes, call apply_change with the plan code within 15 minutes.";
    let mut l = app.plans.lock().unwrap();
    l.retain(|_, p| p.born.elapsed() < actions::PLAN_LIFE);
    l.insert(code, pl);
    Ok(o)
}

fn apply_change(app: &App, a: &Value) -> Res<String> {
    // Taken out before anything runs, so one plan can never run twice.
    let _one = app.acting.lock().unwrap_or_else(|e| e.into_inner());
    let pl = app.plans.lock().unwrap().remove(st(a, "plan")).ok_or("That plan has expired, already ran, or was made in another chat. Make a new one with plan_change.")?;
    let x = app.data()?;
    let p = app.gear(&x, true)?;
    actions::still_true(&pl, &p)?;
    let r = app.carry_out(&pl, &p)?;
    let good = r.iter().filter(|s| s.1.is_ok()).count();
    let mut o = if good == pl.steps.len() { format!("Done: all {good} steps.\n") } else { format!("Stopped after {good} of {} steps.\n", pl.steps.len()) };
    for (t, r) in &r {
        match r {
            Ok(()) => writeln!(o, "ok - {t}").unwrap(),
            Err(e) => writeln!(o, "FAILED - {t}: {e}").unwrap(),
        }
    }
    for s in pl.steps.iter().skip(r.len()) {
        writeln!(o, "not tried - {}", actions::text(s, &p)).unwrap();
    }
    let worn: Vec<String> = r
        .iter()
        .zip(&pl.steps)
        .filter(|((_, r), _)| r.is_ok())
        .filter_map(|(_, s)| if let actions::Step::Equip { its, .. } = s { Some(its.iter().map(|i| i.name.clone())) } else { None })
        .flatten()
        .collect();
    if !worn.is_empty() {
        // Learning is a bonus; a failure here must not hide that the change worked.
        let _ = app.store.edit(|m| {
            m.log(format!("Equipped {}", worn.join(", ")));
            Ok(())
        });
    }
    Ok(o.trim_end().into())
}

fn recall(app: &App) -> Res<String> {
    let m = app.store.read()?;
    if m == Memory::default() {
        return Ok("Nothing saved yet.".into());
    }
    let x = app.data().ok();
    let p = x.as_ref().and_then(|x| app.gear(x, false).ok());
    let mut o = String::new();
    let mut sect = |t: &str, l: Vec<String>| {
        if !l.is_empty() {
            writeln!(o, "{t}:\n{}\n", l.join("\n")).unwrap();
        }
    };
    let numbered = |l: &[Note], from: usize| -> Vec<String> { l.iter().enumerate().skip(from).map(|(n, i)| format!("{}. {} ({})", n + 1, i.text, date(i.at))).collect() };
    sect("Playstyle", numbered(&m.playstyle, 0));
    sect(
        "Builds",
        m.builds
            .iter()
            .map(|b| {
                let gear: Vec<String> = b
                    .items
                    .iter()
                    .map(|i| match p.as_ref().map(|p| p.items.iter().find(|q| q.id == i.id)) {
                        Some(None) => format!("{} (gone)", i.name),
                        Some(Some(q)) => format!("{} #{}", i.name, q.short),
                        None => i.name.clone(),
                    })
                    .collect();
                format!("- {} ({}{}{}): {}. {}", b.name, b.class, if b.activity.is_empty() { "" } else { ", " }, b.activity, gear.join(", "), b.notes)
            })
            .collect(),
    );
    sect(
        "Farm list",
        m.farm
            .iter()
            .map(|f| {
                let got = match (&x, &p) {
                    (Some(x), Some(p)) => farm_hit(f, p, &x.defs).map(|i| format!(" - DROPPED: #{}", i.short)).unwrap_or(" - still looking".into()),
                    _ => String::new(),
                };
                format!("- {}: {}{got}{}", f.weapon, if f.perks.is_empty() { "any".into() } else { f.perks.join(" + ") }, if f.note.is_empty() { String::new() } else { format!(". {}", f.note) })
            })
            .collect(),
    );
    let tag = |t: &str| m.tags.values().filter(|x| x.tag == t).count();
    if !m.tags.is_empty() {
        sect("Tags", vec![format!("{} keep, {} junk", tag("keep"), tag("junk"))]);
    }
    sect("Recent feedback and gear use", numbered(&m.feedback, m.feedback.len().saturating_sub(25)));
    Ok(o.trim_end().into())
}

/// Copies of a gun on the farm list that have the perks wanted.
pub fn farm_fits<'a>(f: &Farm, p: &'a Profile, d: &Defs) -> Vec<&'a Item> {
    let want: Vec<u32> = f.perks.iter().filter_map(|n| d.perk_by_name(n)).collect();
    if want.len() != f.perks.len() {
        return vec![];
    }
    let made = |i: &Item| judge::can_make(&want, &i.cols.iter().map(|c| c.options.iter().map(|h| d.canon(*h)).collect()).collect::<Vec<_>>());
    p.items.iter().filter(|i| i.kind == WEAPON && i.name.eq_ignore_ascii_case(&f.weapon) && made(i)).collect()
}
pub fn farm_hit<'a>(f: &Farm, p: &'a Profile, d: &Defs) -> Option<&'a Item> {
    farm_fits(f, p, d).into_iter().find(|i| !f.had.contains(&i.id))
}

fn remember(app: &App, a: &Value) -> Res<String> {
    let (text, name) = (clip(st(a, "text"), 1500), clip(st(a, "name"), 80));
    let need = |s: &str, w: &str| if s.is_empty() { Err(format!("Say {w}.")) } else { Ok(()) };
    match st(a, "kind") {
        "playstyle" => {
            need(&text, "what to remember")?;
            app.store.edit(|m| {
                if !m.playstyle.iter().any(|n| n.text.eq_ignore_ascii_case(&text)) {
                    m.playstyle.push(Note { text, at: now() });
                }
                Ok("Saved.".into())
            })
        }
        "feedback" => {
            need(&text, "what to remember")?;
            app.store.edit(|m| {
                m.log(text);
                Ok("Saved.".into())
            })
        }
        "build" => {
            need(&name, "what to call the build")?;
            let x = app.data()?;
            let p = app.gear(&x, false)?;
            let mut items = vec![];
            for k in strs(a, "items") {
                let i = p.find(&k)?;
                items.push(BuildItem { id: i.id.clone(), name: i.name.clone() });
            }
            if items.is_empty() {
                return Err("A build needs at least one item.".into());
            }
            let class = p.chars[p.char(st(a, "class"))?].label.clone();
            app.store.edit(|m| {
                let had = m.builds.len();
                m.builds.retain(|b| !b.name.eq_ignore_ascii_case(&name));
                let new = had == m.builds.len();
                m.builds.push(Build { name: name.clone(), class, activity: clip(st(a, "activity"), 80), items, notes: text, at: now() });
                Ok(format!("{} {name}.", if new { "Saved" } else { "Updated" }))
            })
        }
        "farm" => {
            need(&name, "which weapon to farm")?;
            let x = app.data()?;
            let Some(w) = x.defs.items.values().find(|i| i.kind == WEAPON && i.name.eq_ignore_ascii_case(&name)) else {
                return Err(format!("There's no weapon called \"{name}\"."));
            };
            let mut perks = vec![];
            for n in strs(a, "perks") {
                perks.push(x.defs.name(x.defs.perk_by_name(&n).ok_or_else(|| unknown_perk(&n, &x.defs))?).to_string());
            }
            let mut f = Farm { weapon: w.name.clone(), perks: perks.clone(), note: text, at: now(), ..Default::default() };
            // What they own already isn't a drop.
            let p = app.gear(&x, false)?;
            f.had = farm_fits(&f, &p, &x.defs).iter().map(|i| i.id.clone()).collect();
            let had = f.had.len();
            app.store.edit(|m| {
                m.farm.retain(|f| !(f.weapon == w.name && f.perks == perks));
                m.farm.push(f);
                Ok(format!("{} is on the farm list.{}", w.name, if had > 0 { format!(" They already own {had} like that; only a new one counts.") } else { String::new() }))
            })
        }
        "tag" => {
            let t = st(a, "tag");
            if !["keep", "junk"].contains(&t) {
                return Err("Tag it keep or junk.".into());
            }
            let x = app.data()?;
            let p = app.gear(&x, false)?;
            let ids = strs(a, "items").iter().map(|k| p.find(k).map(|i| i.id.clone())).collect::<Res<Vec<_>>>()?;
            if ids.is_empty() {
                return Err("Say which items to tag.".into());
            }
            app.store.edit(|m| {
                for i in &ids {
                    m.tags.insert(i.clone(), Tag { tag: t.into(), note: text.clone() });
                }
                Ok(format!("Tagged {} as {t}.", ids.len()))
            })
        }
        k => Err(format!("\"{k}\" isn't something to remember.")),
    }
}

fn forget(app: &App, a: &Value) -> Res<String> {
    let w = st(a, "what").to_string();
    let gone = |n: bool| if n { Ok("Forgotten.".to_string()) } else { Err(format!("Nothing saved matches \"{w}\".")) };
    let nth = |l: &mut Vec<Note>| {
        let n = w.parse::<usize>().ok().filter(|n| (1..=l.len()).contains(n)).or_else(|| l.iter().position(|x| x.text.eq_ignore_ascii_case(&w)).map(|n| n + 1));
        n.map(|n| l.remove(n - 1)).is_some()
    };
    let cut = |b: usize, a: usize| b != a;
    match st(a, "kind") {
        "playstyle" => app.store.edit(|m| gone(nth(&mut m.playstyle))),
        "feedback" => app.store.edit(|m| gone(nth(&mut m.feedback))),
        "build" => app.store.edit(|m| {
            let n = m.builds.len();
            m.builds.retain(|b| !b.name.eq_ignore_ascii_case(&w));
            gone(cut(n, m.builds.len()))
        }),
        "farm" => app.store.edit(|m| {
            let n = m.farm.len();
            m.farm.retain(|f| !f.weapon.eq_ignore_ascii_case(&w));
            gone(cut(n, m.farm.len()))
        }),
        "tag" => {
            let k = w.trim_start_matches('#').to_string();
            app.store.edit(|m| {
                let hit: Vec<String> = m.tags.keys().filter(|i| k.len() >= 4 && i.ends_with(&k)).cloned().collect();
                if hit.len() > 1 {
                    return Err("That fits more than one tagged item. Use a longer id.".into());
                }
                gone(hit.first().map(|i| m.tags.remove(i)).is_some())
            })
        }
        k => Err(format!("\"{k}\" isn't something I remember.")),
    }
}
