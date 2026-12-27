//! The whole program against a stand-in for Bungie and GitHub.
use crate::app::App;
use crate::auth::{tests::server, Creds};
use crate::http::Http;
use crate::mcp::answer;
use crate::profile::tests::raw;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const MANIFEST: [&str; 8] = ["DestinyBreakerTypeDefinition", "DestinyDamageTypeDefinition", "DestinyInventoryItemDefinition", "DestinyPlugSetDefinition", "DestinyCollectibleDefinition", "DestinySandboxPerkDefinition", "DestinyStatDefinition", "DestinyEquipableItemSetDefinition"];

fn ok(v: Value) -> (u16, String) {
    (200, json!({"ErrorCode": 1, "ThrottleSeconds": 0, "Message": "Ok", "Response": v}).to_string())
}

pub type Log = Arc<Mutex<Vec<(String, String)>>>;

pub fn world(name: &str) -> (Arc<App>, Log, Arc<Mutex<Value>>) {
    let log: Log = Default::default();
    let prof = Arc::new(Mutex::new(raw()));
    let (l, pr) = (log.clone(), prof.clone());
    let base = server(move |path, body| {
        l.lock().unwrap().push((path.into(), body.into()));
        let p = path.split(' ').nth(1).unwrap();
        if p.ends_with("solar.png") {
            return (200, "\u{89}PNG\u{ff}".into());
        }
        if let Some(t) = p.strip_prefix("/common/") {
            return (200, String::from_utf8(crate::defs::tests::table(t).unwrap().to_vec()).unwrap());
        }
        match p {
            "/Platform/Destiny2/Manifest/" => {
                let paths: serde_json::Map<String, Value> = MANIFEST.iter().map(|t| (t.to_string(), json!(format!("/common/{t}")))).collect();
                ok(json!({"version": "v1", "jsonWorldComponentContentPaths": {"en": paths}}))
            }
            "/Platform/User/GetMembershipsForCurrentUser/" => ok(json!({"destinyMemberships":[{"membershipType":2,"membershipId":"8"},{"membershipType":3,"membershipId":"9"}],"primaryMembershipId":"9"})),
            _ if p.starts_with("/Platform/Destiny2/3/Profile/9/") => ok(pr.lock().unwrap().clone()),
            _ if p.starts_with("/Platform/Destiny2/Actions/") => ok(json!(0)),
            "/Platform/App/OAuth/Token/" => (200, json!({"access_token":"T2","expires_in":3600,"refresh_token":"R","refresh_expires_in":999999}).to_string()),
            _ if p.contains("voltron") => {
                let mut s = String::from("//notes:Duel|tags:pvp,god\ndimwishlist:item=10&perks=401,411,201,301\n\n");
                s.push_str(&"// padding\n".repeat(200));
                (200, s)
            }
            _ if p.contains("perk_scores") => {
                let w = json!({"item_hash":10,"rank":1,"players":500,"columns":[{"kind":"traits","confidence":"high","perks":[{"perk":"Alpha Trait + Delta Trait","share":0.4}]},{"kind":"trait1","perks":[{"perk":"Alpha Trait","share":0.95},{"perk":"Beta Trait","share":0.05}]},{"kind":"trait2","perks":[{"perk":"Delta Trait","share":0.95},{"perk":"Epsilon Trait","share":0.05}]}]});
                (200, json!({"schema_version":1,"generated_at":"2026-12-21","pve":[w],"pvp":[w],"pad":"x".repeat(1200)}).to_string())
            }
            _ if p.contains("clarity") => (200, json!({"201":{"descriptions":{"en":[{"linesContent":[{"text":"Adds 10."}]}]}},"0":{"pad":"x".repeat(1200)}}).to_string()),
            _ => (404, "{}".into()),
        }
    });
    let dir = std::env::temp_dir().join(format!("vl-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut http = Http::new("KEY".into());
    http.bungie = base.clone();
    http.github = base;
    let app = App::with(dir, http, Creds { client_id: "1".into(), client_secret: "2".into(), invite: None }, None);
    app.auth.plant();
    assert!(app.sync(), "{:?}", app.status().1);
    (app, log, prof)
}

fn tool(app: &App, name: &str, args: Value) -> (String, bool) {
    let r = answer(app, &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})).unwrap();
    (r["result"]["content"][0]["text"].as_str().unwrap().to_string(), r["result"]["isError"].as_bool().unwrap())
}
fn good(app: &App, name: &str, args: Value) -> String {
    let (t, bad) = tool(app, name, args);
    assert!(!bad, "{name}: {t}");
    t
}

#[test]
fn handshake_and_tool_list() {
    let (app, ..) = world("hs");
    let r = answer(&app, &json!({"id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}})).unwrap();
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert!(answer(&app, &json!({"method":"notifications/initialized"})).is_none());
    let t = answer(&app, &json!({"id":1,"method":"tools/list"})).unwrap();
    for x in t["result"]["tools"].as_array().unwrap() {
        let (r, _) = tool(&app, x["name"].as_str().unwrap(), json!({}));
        assert!(!r.is_empty() && !r.contains("no command called") && !r.contains("went wrong inside"), "{}: {r}", x["name"]);
    }
    assert_eq!(answer(&app, &json!({"id":1,"method":"nope"})).unwrap()["error"]["code"], -32601);
}

#[test]
fn everyday_questions() {
    let (app, log, _) = world("ask");
    let t = good(&app, "find_gear", json!({"perks":["alpha trait","Delta Trait"]}));
    assert!(t.contains("Test Pistol (Solar Hand Cannon, T5, 550, Vault)") && t.contains("Alpha Trait/Beta Trait* | Delta Trait") && t.contains("PvP 5/5 god roll") && t.contains("1 in total"), "{t}");
    assert!(tool(&app, "find_gear", json!({"perks":["alpa"]})).1);
    assert!(tool(&app, "find_gear", json!({"slot":"feet"})).0.contains("isn't a slot"));
    assert!(good(&app, "find_gear", json!({"where":"titan"})).contains("Kinetic Rifle"));
    let t = good(&app, "find_gear", json!({"champion":"Barrier"}));
    assert!(t.contains("Test Pistol") && t.contains("| stops Barrier") && !t.contains("Titan Helm"), "{t}");
    assert!(good(&app, "find_gear", json!({"champion":"overload"})).contains("Nothing you own"));
    assert!(tool(&app, "find_gear", json!({"champion":"big"})).0.contains("isn't a champion"));
    let t = good(&app, "item", json!({"items":["900000000010","nope"]}));
    assert!(t.contains("Range 49") && t.contains("Stops Champions: Barrier") && t.contains("PvE: 5/5, god roll - Alpha Trait + Delta Trait, 40% of players run that pair") && t.contains("Tier 10: Range") && t.contains("don't own anything called \"nope\""), "{t}");
    let t = good(&app, "weapon", json!({"name":"test pistol"}));
    assert!(t.contains("Get it: Sunset. It came from: Testing.") && t.contains("PvP expert pick: Alpha Trait + Delta Trait (Smallbore, Ricochet Rounds)") && t.contains("Trait: Alpha Trait\n"), "{t}");
    assert!(good(&app, "perks", json!({"names":["Alpha Trait"]})).contains("Tested: Adds 10."));
    assert!(good(&app, "equipped", json!({})).starts_with("Tester - Warlock, power 550"));
    let n = log.lock().unwrap().iter().filter(|l| l.0.contains("/Profile/")).count();
    assert_eq!(n, 1, "one fetch served every question");
}

#[test]
fn purge_window_and_guide() {
    let (app, ..) = world("purge");
    let t = good(&app, "vault_purge", json!({}));
    assert!(t.contains("PvE (pve): 1 weapons") && t.contains("PvP (pvp): 1 weapons") && !t.contains("(perfect)"), "{t}");
    good(&app, "remember", json!({"kind":"tag","tag":"junk","items":["910000000010"]}));
    let t = good(&app, "vault_purge", json!({"mark":"shard"}));
    assert!(t.contains("copies)") && t.contains("Test Pistol"), "{t}");
    assert!(good(&app, "open_app", json!({})).contains("http://127.0.0.1:48128/?k="));
    assert!(good(&app, "guide", json!({"topic":"champions"})).contains("Unstoppable: Aggressive"));
    for (t, has) in [("armor", "Powerhouse Weapons+Super"), ("mods", "Armor Charge"), ("weapons", "Tier 5"), ("ammo", "Heavy Ammo Finder"), ("boss", "final blows"), ("stats", "+45% Super damage")] {
        assert!(good(&app, "guide", json!({"topic": t})).contains(has), "{t}");
    }
    assert!(tool(&app, "guide", json!({"topic":"cooking"})).0.contains("Topics: stats"));
}

#[test]
fn the_app_by_itself_asks_for_keys_once() {
    let dir = std::env::temp_dir().join(format!("vl-alone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let good = ["0123456789abcdef0123456789ABCDEF", "57", "a-secret.that_is-long-enough"];
    let app = App::new(dir.clone(), String::new(), Default::default());
    assert!(app.set_keys(good[0], good[1], good[2]).is_err(), "Claude's copy never takes keys from the window");
    *app.alone.lock().unwrap() = true;
    for bad in [["", good[1], good[2]], ["not a key", good[1], good[2]], [good[0], "12a", good[2]], [good[0], "", good[2]], [good[0], good[1], "short"], [good[0], good[1], "a secret with spaces in it"]] {
        assert!(app.set_keys(bad[0], bad[1], bad[2]).unwrap_err().contains("doesn't look right"));
    }
    assert!(crate::desktop::keys(&dir).is_none() && app.current().setup.is_some());
    app.set_keys(&format!(" {}\n", good[0]), good[1], good[2]).unwrap();
    let now = app.current();
    assert!(now.setup.is_none() && now.http.api_key == good[0] && *now.alone.lock().unwrap());
    assert_eq!(crate::desktop::keys(&dir).unwrap(), good.map(String::from));
    assert!(now.set_keys(good[0], good[1], good[2]).unwrap_err().contains("already set"));
}

#[test]
fn an_invite_link_replaces_the_keys() {
    let site = crate::auth::tests::server(|r, _| match r {
        "GET /api/join" => (200, r#"{"api_key":"0123456789abcdef0123456789abcdef","client_id":"57"}"#.into()),
        _ => (404, String::new()),
    });
    let dir = std::env::temp_dir().join(format!("vl-joined-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = App::new(dir.clone(), String::new(), Default::default());
    let link = format!("{site}/#code-1234");
    assert!(app.join(&link).is_err(), "Claude's copy never takes an invite from the window");
    *app.alone.lock().unwrap() = true;
    assert!(app.join("hello").unwrap_err().contains("invite link"));
    assert!(app.join("http://127.0.0.1:9/#code-1234").unwrap_err().starts_with("Couldn't reach"));
    assert!(crate::invite::saved(&dir).is_none());
    app.join(&link).unwrap();
    let now = app.current();
    assert!(now.setup.is_none() && now.auth.invited() && now.http.api_key.len() == 32);
    let i = crate::invite::saved(&dir).unwrap();
    assert_eq!((i.site, i.code.as_str(), i.client_id.as_str()), (site, "code-1234", "57"));
    now.join(&link).unwrap();
    assert!(now.set_keys("", "", "").is_err());
    let own = App::new(dir, "k".into(), Creds { client_id: "1".into(), client_secret: "2".into(), invite: None });
    *own.alone.lock().unwrap() = true;
    assert!(own.join(&link).unwrap_err().contains("your own keys"));
}

#[test]
fn changing_mouse_or_controller_sorts_the_rolls_again() {
    let (app, ..) = world("input");
    use crate::community::Input;
    assert_eq!(app.data().unwrap().comm.input, Input::Mouse);
    assert!(Input::save(&app.dir, "banana").is_err());
    for (n, want) in [("controller", Input::Controller), ("both", Input::Both), ("mouse", Input::Mouse)] {
        Input::save(&app.dir, n).unwrap();
        assert_eq!(app.data().unwrap().comm.input, want);
    }
}

#[test]
fn damage_icons_are_fetched_once_and_kept() {
    let (app, log, _) = world("icons");
    let want = "data:image/png;base64,iVBOR/8=".to_string();
    let n = || log.lock().unwrap().iter().filter(|l| l.0.contains("solar.png")).count();
    assert_eq!((app.icons.lock().unwrap().get("/common/solar.png").cloned(), n()), (Some(want.clone()), 1));
    app.sync();
    assert_eq!(n(), 1);
    app.icons.lock().unwrap().clear();
    app.sync();
    assert_eq!((app.icons.lock().unwrap()["/common/solar.png"].clone(), n()), (want, 1), "read back from disk");
}

#[test]
fn a_change_needs_a_plan_and_runs_once() {
    let (app, log, prof) = world("act");
    let writes = |l: &Log| l.lock().unwrap().iter().filter(|x| x.0.contains("/Actions/")).count();
    let t = good(&app, "plan_change", json!({"changes":[{"do":"equip","item":"920000000010","character":"warlock"}]}));
    assert_eq!(writes(&log), 0, "planning changes nothing");
    let code = t.split_whitespace().nth(1).unwrap().to_string();
    assert!(tool(&app, "apply_change", json!({"plan":"zzz"})).1);
    let t = good(&app, "apply_change", json!({"plan":code}));
    assert!(t.starts_with("Done: all 3 steps."), "{t}");
    assert_eq!(writes(&log), 3);
    assert!(tool(&app, "apply_change", json!({"plan":code})).1 && writes(&log) == 3, "a plan runs once");
    // Gear that moved after the plan was shown cancels it.
    prof.lock().unwrap()["responseMintedTimestamp"] = json!("2099-01-01T00:00:00Z");
    let t = good(&app, "plan_change", json!({"changes":[{"do":"move","item":"900000000010","to":"titan"}]}));
    let code = t.split_whitespace().nth(1).unwrap().to_string();
    let it = prof.lock().unwrap()["profileInventory"]["data"]["items"].as_array_mut().unwrap().remove(0);
    prof.lock().unwrap()["characterInventories"]["data"]["2"]["items"].as_array_mut().unwrap().push({
        let mut i = it;
        i["bucketHash"] = json!(2465295065u32);
        i
    });
    let (t, bad) = tool(&app, "apply_change", json!({"plan":code}));
    assert!(bad && t.contains("has moved") && writes(&log) == 3, "{t}");
}

#[test]
fn remembers_builds_farm_and_tags() {
    let (app, ..) = world("mem");
    good(&app, "remember", json!({"kind":"playstyle","text":"Likes solar"}));
    good(&app, "remember", json!({"kind":"build","name":"Duel","class":"warlock","items":["900000000010"],"text":"n"}));
    good(&app, "remember", json!({"kind":"farm","name":"test pistol","perks":["alpha trait","epsilon trait"]}));
    good(&app, "remember", json!({"kind":"farm","name":"test pistol","perks":["alpha trait","delta trait"]}));
    good(&app, "remember", json!({"kind":"tag","tag":"junk","items":["910000000010"]}));
    let t = good(&app, "recall", json!({}));
    assert!(t.contains("Likes solar") && t.contains("Duel (Warlock)") && t.contains("Epsilon Trait - still looking") && t.contains("Delta Trait - still looking"), "a copy they had already isn't a drop: {t}");
    app.store.edit(|m| { m.farm.iter_mut().for_each(|f| f.had.clear()); Ok(()) }).unwrap();
    let t = good(&app, "recall", json!({}));
    assert!(t.contains("Epsilon Trait - still looking") && t.contains("Delta Trait - DROPPED: #"), "{t}");
    assert!(good(&app, "vault_purge", json!({"mark":"shard"})).contains("You marked it junk"));
    assert!(good(&app, "plan_change", json!({"changes":[{"do":"equip_build","build":"duel"}]})).contains("Equip on Warlock: Test Pistol"));
    good(&app, "forget", json!({"kind":"tag","what":"910000000010"}));
    good(&app, "forget", json!({"kind":"playstyle","what":"1"}));
    assert!(tool(&app, "forget", json!({"kind":"build","what":"x"})).1);
}

#[test]
fn setup_and_restart() {
    let (app, log, _) = world("again");
    let before = log.lock().unwrap().len();
    let again = App::with(app.dir.clone(), app.http.clone(), Creds::default(), None);
    assert!(again.sync());
    let l = log.lock().unwrap();
    assert!(l[before..].iter().all(|x| x.0.contains("/Manifest/")), "a restart downloads nothing it already has");
    drop(l);
    let dir = std::env::temp_dir().join(format!("vl-e2e-none-{}", std::process::id()));
    let none = App::new(dir, "${user_config.api_key}".into(), Creds { client_id: "1".into(), client_secret: "".into(), invite: None });
    assert!(tool(&none, "status", json!({})).0.contains("needs your Bungie API key, OAuth client secret"));
    assert!(tool(&none, "find_gear", json!({})).1);
}

/// Real community data and a real, public player profile. Needs `fixtures/`, which isn't shipped.
#[test]
#[ignore]
fn real_data() {
    use crate::{community, defs, memory::Memory, profile, purge, window};
    use std::time::Instant;
    let f = std::path::Path::new("fixtures");
    let t = Instant::now();
    let mk = |t: &str| -> crate::util::Res<Box<dyn std::io::Read>> {
        Ok(if t == "DestinyInventoryItemDefinition" { Box::new(std::io::BufReader::new(std::fs::File::open("fixtures/items.json").unwrap())) } else { Box::new(&b"{}"[..]) })
    };
    let d = defs::build("real", mk).unwrap();
    println!("item index: {} items in {:?}", d.items.len(), t.elapsed());
    d.save(&f.join("items.bin")).unwrap();
    let t = Instant::now();
    let d = defs::Defs::load(&f.join("items.bin")).unwrap();
    println!("item index from cache: {:?}, {} KB", t.elapsed(), std::fs::metadata(f.join("items.bin")).unwrap().len() / 1024);
    let t = Instant::now();
    let (c, bad) = community::load(&f.join("gh"), &d);
    println!("community data: {:?} {bad:?} weapons with rolls {}, rolls {}, pop {}/{}, clarity {}", t.elapsed(), c.rolls.len(), c.rolls.values().map(|v| v.len()).sum::<usize>(), c.pop[0].len(), c.pop[1].len(), c.clarity.len());
    let raw = std::fs::read(f.join("profile.json")).unwrap();
    let t = Instant::now();
    let v: Value = serde_json::from_slice(&raw).unwrap();
    let p = profile::parse(&v, &d).unwrap();
    println!("profile: {} items, vault {}, unknown {} in {:?}", p.items.len(), p.vault_count, p.missing, t.elapsed());
    let t = Instant::now();
    let rows = purge::sort(&p, &d, &c, &Memory::default());
    println!("purge: {:?}", t.elapsed());
    for (k, id, _) in purge::MARKS {
        let l: Vec<_> = rows.iter().filter(|r| r.mark == k).collect();
        println!("== {id}: {}", l.len());
        for r in l.iter().filter(|r| r.item.kind == 3).take(12) {
            let tr: Vec<String> = crate::judge::trait_cols(r.item, &d).iter().map(|c| c.iter().map(|h| d.name(*h)).collect::<Vec<_>>().join("/")).collect();
            println!("   {} T{} [{}] {} | {} | {}", r.item.name, r.item.gear_tier, tr.join(" | "), r.why, crate::judge::line(0, &r.verdict.modes[0], &d), crate::judge::line(1, &r.verdict.modes[1], &d));
        }
    }
    let guns: Vec<_> = rows.iter().filter(|r| r.item.kind == 3 && r.item.tier != crate::defs::EXOTIC).collect();
    for m in 0..2 {
        let mut n = [0; 6];
        guns.iter().filter(|r| r.verdict.modes[m].ranked).for_each(|r| n[r.verdict.modes[m].count()] += 1);
        println!("{}: guns by parts that are best in slot, 0 to 5: {n:?}", community::MODES[m]);
    }
    let mut ty: std::collections::BTreeMap<(String, usize), std::collections::HashMap<&str, u32>> = Default::default();
    for (h, a) in &c.asked {
        let Some(i) = d.items.get(h) else { continue };
        for (m, a) in a.iter().enumerate() {
            a.iter().for_each(|(s, n)| *ty.entry((i.ty.clone(), m)).or_default().entry(s).or_default() += n);
        }
    }
    for ((t, m), v) in ty {
        let mut v: Vec<_> = v.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("mw {t} {}: {:?}", community::MODES[m], &v[..v.len().min(3)]);
    }
    let x = crate::app::Data::new(d, c);
    let t = Instant::now();
    let j = window::view(&p, &x, &Memory::default()).to_string();
    println!("window data: {} KB in {:?}", j.len() / 1024, t.elapsed());
    std::fs::write(f.join("state.json"), j).unwrap();
}

/// Page data with a full armor vault, for trying the armor screens: `cargo test armor_preview -- --ignored`.
/// The public profile's armor has archetypes but no stats, so each piece gets stats like a real drop of its tier.
#[test]
#[ignore]
fn armor_preview() {
    use crate::armor::{ARCHETYPES, SLOTS, STATS};
    use crate::{community, defs, memory::Memory, profile, window};
    let f = std::path::Path::new("fixtures");
    let mut d = defs::Defs::load(&f.join("items.bin")).expect("run real_data first");
    let (c, _) = community::load(&f.join("gh"), &d);
    let v: Value = serde_json::from_slice(&std::fs::read(f.join("profile.json")).unwrap()).unwrap();
    let mut p = profile::parse(&v, &d).unwrap();
    let plug = |n: &str| d.items.values().find(|i| i.name == n && !i.cat.is_empty()).map(|i| i.hash).unwrap();
    let plugs: Vec<u32> = ARCHETYPES.iter().map(|a| plug(a.0)).collect();
    for (h, n) in [(91, "Techsec"), (92, "Collective Psyche"), (93, "Bushido")] {
        d.sets.insert(h, defs::SetBonus { name: n.into(), perks: vec![(2, format!("{n} 2"), "Two-piece bonus text.".into()), (4, format!("{n} 4"), "Four-piece bonus text.".into())] });
    }
    let mut r = 11u64;
    let mut roll = |m: u64| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (r >> 33) % m
    };
    let base: Vec<profile::Item> = p.items.iter().filter(|i| i.kind == defs::ARMOR).cloned().collect();
    let mut more = vec![];
    for (n, b) in base.iter().enumerate() {
        for k in 0..6 {
            let mut i = b.clone();
            i.id = format!("{}{k}{n:03}", &b.id[..b.id.len() - 4]);
            i.bucket = SLOTS[(n + k) % 5];
            i.class = (k % 3) as u8;
            i.equipped = false;
            i.loc = profile::Loc::Vault;
            more.push(i);
        }
    }
    p.items.retain(|i| i.kind != defs::ARMOR);
    p.items.extend(base.into_iter().chain(more));
    for i in p.items.iter_mut().filter(|i| i.kind == defs::ARMOR) {
        i.cols.clear();
        let legacy = roll(7) == 0 && i.tier != defs::EXOTIC;
        i.gear_tier = if legacy { 0 } else if i.tier == defs::EXOTIC { 5 } else { [2, 3, 4, 5, 5][roll(5) as usize] as i64 };
        let mut s = [0i64; 6];
        if legacy {
            s = std::array::from_fn(|_| 2 + roll(20) as i64);
        } else {
            let a = roll(12) as usize;
            i.cols.push(profile::Column { socket: 6, kind: defs::Col::Other, active: plugs[a], options: vec![plugs[a]] });
            let [x, y] = ARCHETYPES[a].1;
            let third = (0..6).filter(|k| *k != x && *k != y).nth(roll(4) as usize).unwrap();
            let t = i.gear_tier;
            let (hi, lo) = if roll(2) == 0 { (x, y) } else { (y, x) };
            s[hi] = 10 + t * 4;
            s[lo] = 7 + t * 3 + roll(3) as i64;
            s[third] = 4 + t * 3 - roll(3) as i64;
            i.masterworked = roll(3) == 0;
            if i.masterworked {
                (0..6).filter(|k| *k != hi && *k != lo && *k != third).for_each(|k| s[k] += 5);
            }
            i.set = if i.tier == defs::EXOTIC { 0 } else { [0, 91, 92, 93][roll(4) as usize] };
        }
        i.stats = STATS.iter().zip(s).filter(|x| x.1 != 0).map(|(h, v)| (*h, v)).collect();
    }
    let x = crate::app::Data::new(d, c);
    let mut v = window::view(&p, &x, &Memory::default());
    v["rev"] = json!("preview");
    let warlock = p.chars.iter().find(|c| c.class == 2).map_or(String::new(), |c| c.label.clone());
    let b = window::builds(&p, &format!("c={warlock}&f=3,4&x=any"));
    let n = b["builds"].as_array().unwrap().len();
    println!("armor pieces: {}, builds for {warlock}: {n}", p.items.iter().filter(|i| i.kind == defs::ARMOR).count());
    assert!(n > 0);
    std::fs::write(f.join("armor-state.json"), v.to_string()).unwrap();
    std::fs::write(f.join("armor-builds.json"), b.to_string()).unwrap();
}

/// The real GitHub files over real TLS, then again to prove nothing is downloaded twice.
#[test]
#[ignore]
fn live_download() {
    let dir = std::path::Path::new("fixtures/live");
    let _ = std::fs::remove_dir_all(dir);
    let t = std::time::Instant::now();
    let (c, bad) = crate::community::update(&Http::new(String::new()), dir, |s| println!("{s}"));
    println!("first: changed {c} {bad:?} {:?}", t.elapsed());
    assert!(c && bad.is_empty());
    let t = std::time::Instant::now();
    let (c, bad) = crate::community::update(&Http::new(String::new()), dir, |_| ());
    println!("second: changed {c} {bad:?} {:?}", t.elapsed());
    assert!(!c && bad.is_empty());
}

#[test]
#[ignore]
fn timing() {
    use crate::{community::*, defs};
    let f = std::path::Path::new("fixtures");
    let d = defs::Defs::load(&f.join("items.bin")).unwrap();
    for _ in 0..3 {
        let open = |n: &str| std::io::BufReader::new(std::fs::File::open(f.join("gh").join(n)).unwrap());
        let mut c = Community::default();
        let t = std::time::Instant::now();
        parse_rolls(open("godrolls.txt"), &d, &mut c).unwrap();
        let a = t.elapsed();
        parse_pop(open("popularity.json"), &d, &mut c).unwrap();
        let b = t.elapsed();
        parse_clarity(open("clarity.json"), &mut c).unwrap();
        let e = t.elapsed();
        c.link(&d);
        println!("rolls {a:?} pop {:?} clarity {:?} link {:?}", b - a, e - b, t.elapsed() - e);
        let t = std::time::Instant::now();
        load(&f.join("gh"), &d);
        println!("all together {:?}", t.elapsed());
    }
}

/// Every curated roll as text, to compare two versions of the reader.
#[test]
#[ignore]
fn dump_rolls() {
    let d = crate::defs::Defs::load(std::path::Path::new("fixtures/items.bin")).unwrap();
    let (c, _) = crate::community::load(std::path::Path::new("fixtures/gh"), &d);
    let mut v: Vec<String> = c.rolls.iter().map(|(h, l)| format!("{h} {l:?} {:?}", c.want.get(h))).collect();
    v.sort();
    std::fs::write("/tmp/rolls.txt", v.join("\n")).unwrap();
}

/// The app against the real website code: `node tools_dev/site_test.mjs serve 48300`, then
/// `VL_SITE=http://127.0.0.1:48300 cargo test website -- --ignored`.
#[test]
#[ignore]
fn website() {
    let site = std::env::var("VL_SITE").unwrap();
    let dir = std::env::temp_dir().join(format!("vl-website-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = App::new(dir.clone(), String::new(), Default::default());
    *app.alone.lock().unwrap() = true;
    let e = app.join(&format!("{site}/#wrongcode-9")).unwrap_err();
    assert!(e.to_lowercase().contains("invite code"), "{e}");
    app.join(&format!("  {site}/#goodcode-1 ")).unwrap();
    let now = app.current();
    let url = now.auth.begin().unwrap();
    assert!(url.contains("client_id=555"), "{url}");
    let state = url.split("state=").nth(1).unwrap();
    let a: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut r = a.get(&format!("http://127.0.0.1:48127/callback?code=c1&state={state}")).call().unwrap();
    assert_eq!(r.status().as_u16(), 200, "{}", r.body_mut().read_to_string().unwrap());
    assert_eq!(now.auth.token(None).unwrap(), "A-c1");
    assert_eq!(now.auth.token(Some("A-c1")).unwrap(), "A-R2");
    // The version waiting on the website is signed with the real key.
    match std::env::var("VL_EXPECT") {
        Ok(v) => {
            now.online().unwrap();
            let (h, at) = crate::update::ready(&dir).expect("an update is waiting");
            assert_eq!(h.version, v);
            println!("update {} waiting in {at:?}", h.version);
        }
        Err(_) => now.online().unwrap(),
    }
    println!("website ok");
}

/// Every gun's mark, to compare two versions of the rules: `VL_DUMP=out.txt cargo test dump_marks -- --ignored`.
#[test]
#[ignore]
fn dump_marks() {
    use crate::{community, defs, memory::Memory, profile, purge};
    let f = std::path::Path::new("fixtures");
    let mk = |t: &str| -> crate::util::Res<Box<dyn std::io::Read>> { Ok(if t == "DestinyInventoryItemDefinition" { Box::new(std::io::BufReader::new(std::fs::File::open("fixtures/items.json").unwrap())) } else { Box::new(&b"{}"[..]) }) };
    let d = defs::build("real", mk).unwrap();
    let (c, _) = community::load(&f.join("gh"), &d);
    let p = profile::parse(&serde_json::from_slice(&std::fs::read(f.join("profile.json")).unwrap()).unwrap(), &d).unwrap();
    let mut o = String::new();
    for r in purge::sort(&p, &d, &c, &Memory::default()).iter().filter(|r| r.item.kind == 3) {
        let tr: Vec<String> = crate::judge::trait_cols(r.item, &d).iter().map(|c| c.iter().map(|h| d.name(*h)).collect::<Vec<_>>().join("/")).collect();
        o += &format!("{}\t{} T{}\t{}\t{:?}\t{} || {}\n", r.item.id, r.item.name, r.item.gear_tier, tr.join(" | "), r.mark, crate::judge::line(0, &r.verdict.modes[0], &d), crate::judge::line(1, &r.verdict.modes[1], &d));
    }
    std::fs::write(std::env::var("VL_DUMP").unwrap(), o).unwrap();
}

/// The Search page's data from real guns, for trying the page: `cargo test lookup_dump -- --ignored`.
#[test]
#[ignore]
fn lookup_dump() {
    let dir = std::path::Path::new("fixtures/live");
    let mut d = crate::defs::Defs::load(std::path::Path::new("fixtures/items.bin")).unwrap();
    let (c, _) = crate::community::load(dir, &d);
    // The saved items have no perk pools, so what players run stands in for them.
    for (h, p) in c.pop.iter().flatten() {
        let traits = |n: usize| p.pairs.iter().filter_map(|q| q.0.get(n)).copied().collect::<Vec<u32>>();
        for (n, l) in [p.cols[0].iter().map(|q| q.0).collect(), p.cols[1].iter().map(|q| q.0).collect(), traits(0), traits(1), p.origin.iter().map(|q| q.0).collect::<Vec<u32>>()].into_iter().enumerate() {
            let set = h.wrapping_mul(8).wrapping_add(n as u32) | 1 << 31;
            let e = d.plug_sets.entry(set).or_default();
            for x in l {
                if !e.contains(&(x, true)) {
                    e.push((x, true));
                }
            }
            if let Some(i) = d.items.get_mut(h).filter(|i| i.sockets.len() <= n) {
                i.sockets.push(crate::defs::Socket { init: 0, reuse: 0, random: set });
            }
        }
    }
    let x = crate::app::Data::new(d, c);
    let t = std::time::Instant::now();
    let l = x.look();
    println!("{} guns, {} sets, {} KB in {:?}", l.guns.len(), l.sets.len(), l.list.len() / 1024, t.elapsed());
    std::fs::write("/tmp/mob/lookup.json", &l.list).unwrap();
    let t = std::time::Instant::now();
    let all: serde_json::Map<String, Value> = l.guns.iter().map(|g| (g.hash.to_string(), crate::lookup::gun(&x, g.hash).unwrap())).collect();
    println!("all pages {:?}", t.elapsed());
    std::fs::write("/tmp/mob/guns.json", Value::Object(all).to_string()).unwrap();
    for a in [json!({"perks": ["Slideshot", "Precision Instrument"], "mode": "pvp", "limit": 4}), json!({"type": "submachine", "element": "arc", "perks": ["Jolting Feedback"], "limit": 4}), json!({"text": "rose"})] {
        println!("{}", crate::lookup::search(&x, &a).unwrap());
    }
}

/// Nonsense from the page or from Claude gets an answer, never a crash, and never moves gear.
#[test]
fn junk_never_breaks_anything() {
    let (app, log, _) = world("junk");
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let a = app.clone();
    std::thread::spawn(move || crate::window::serve(&a, l));
    let k = crate::window::key(&app).unwrap();
    let host = format!("127.0.0.1:{port}");
    let writes = |l: &Log| l.lock().unwrap().iter().filter(|x| x.0.contains("/Actions/")).count();
    let before = writes(&log);
    let odd = ["", "0", "-1", "99999999999999999999", "x", "%00", "\u{1F600}", "a b", "../../x", "null", "4294967295", "900000000010"];
    for p in ["/gun", "/perk", "/state", "/lookup", "/update", "/nope", "/act"] {
        for q in odd.iter().filter(|q| !q.contains(' ')) {
            let (code, body) = crate::window::tests::ask(port, "GET", &format!("{p}?{q}"), &host, &k, "");
            assert!(code > 0 && !body.contains("panicked"), "{p}?{q}");
        }
    }
    let wild = [json!(null), json!(5), json!(""), json!([]), json!({}), json!([null, 3, "x"]), json!("\u{1F600}\u{0}"), json!("x".repeat(2000)), json!(-1), json!(1e300), json!(true)];
    for what in ["send", "equip", "lock", "unlock", "tag", "set_perk", "farm", "unfarm", "farm_told", "", "nope"] {
        for w in &wild {
            let b = json!({"do": what, "id": w, "to": w, "tag": w, "perk": w, "perks": w, "name": w}).to_string();
            let (_, r) = crate::window::tests::ask(port, "POST", "/act", &host, &k, &b);
            assert!(serde_json::from_str::<Value>(&r).is_ok(), "{what} {w}: {r}");
        }
    }
    for b in ["", "{", "[]", "null", "{\"do\":5}", "\u{0}"] {
        crate::window::tests::ask(port, "POST", "/act", &host, &k, b);
    }
    let names: Vec<String> = crate::tools::list().as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).filter(|n| !["sign_in", "open_app", "add_icon", "install_update"].contains(&n.as_str())).collect();
    assert!(names.len() > 12, "{names:?}");
    for n in &names {
        for w in &wild {
            let a = json!({"name": w, "names": w, "items": w, "perks": w, "text": w, "query": w, "plan": w, "changes": w, "kind": w, "what": w, "mark": w, "champion": w, "element": w, "type": w, "limit": w, "mode": w, "topics": w, "topic": w, "slot": w, "class": w, "frame": w, "ammo": w});
            tool(&app, n, a);
        }
        for w in &wild {
            tool(&app, n, w.clone());
        }
    }
    assert_eq!(writes(&log), before, "nothing moved");
    assert_eq!(crate::window::tests::ask(port, "GET", "/lookup", &host, &k, "").0, 200, "still answering");
}

/// The live website lets anyone in with the public code: `cargo test public_site -- --ignored`.
#[test]
#[ignore]
fn public_site() {
    let dir = std::env::temp_dir().join(format!("vl-public-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let app = App::new(dir.clone(), String::new(), Default::default());
    *app.alone.lock().unwrap() = true;
    assert!(app.join(&format!("{}/#not-a-real-code", crate::invite::HOME)).is_err());
    app.join(&format!("{}/#everyone", crate::invite::HOME)).unwrap();
    let url = app.current().auth.begin().unwrap();
    assert!(url.starts_with("https://www.bungie.net/en/OAuth/Authorize?client_id="), "sign-in goes to Bungie");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The website's big downloads come from GitHub and still arrive whole: `cargo test big_downloads -- --ignored`.
#[test]
#[ignore]
fn big_downloads() {
    let http = crate::http::Http::new(String::new());
    let v: serde_json::Value = serde_json::from_reader(http.download(&format!("{}/latest.json", crate::invite::HOME), "").unwrap().unwrap().reader).unwrap();
    let mut b = vec![];
    http.download(&format!("{}/Vaultline-{}.update", crate::invite::HOME, v["version"].as_str().unwrap()), "").unwrap().unwrap().reader.read_to_end(&mut b).unwrap();
    let at = b.iter().position(|c| *c == b'\n').unwrap() + 1;
    assert_eq!(crate::update::hash(&b[at..]), v["sha256"].as_str().unwrap());
}
