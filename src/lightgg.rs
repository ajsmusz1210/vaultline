//! How popular each masterwork is, from light.gg's public item pages. The usage database has everything else but not this.
//! It asks politely: only for guns the player owns, one page every couple of seconds, each at most once a week, and it
//! stops at the first sign that light.gg doesn't want to answer.
use crate::community::{stat_named, Community};
use crate::http::Http;
use crate::util::{file_lock, now, write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

const WEEK: i64 = 7 * 24 * 3600;
const FILE: &str = "lightgg.json";

#[derive(Serialize, Deserialize, Default, Clone)]
struct Page {
    /// When it was read.
    at: i64,
    mw: Vec<(String, f32)>,
}
#[derive(Serialize, Deserialize, Default)]
struct Saved {
    pages: HashMap<u32, Page>,
    /// Why the last round stopped early.
    #[serde(default)]
    problem: String,
    /// Don't ask again before this.
    #[serde(default)]
    rest: i64,
}

fn read(dir: &Path) -> Saved {
    std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save(dir: &Path, s: &Saved) {
    if let Ok(b) = serde_json::to_vec(s) {
        let _ = write_atomic(&dir.join(FILE), &b);
    }
}

/// Puts what's saved where the judging finds it.
pub fn load(dir: &Path, c: &Community) {
    let m = read(dir).pages.into_iter().map(|(h, p)| (h, p.mw.iter().filter_map(|(n, x)| Some((stat_named(n)?, *x))).collect())).collect();
    *c.light.write().unwrap_or_else(|e| e.into_inner()) = m;
}

/// For `status`: how many guns have numbers, the oldest reading, and why it stopped, if it did.
pub fn state(dir: &Path) -> (usize, i64, String) {
    let s = read(dir);
    (s.pages.values().filter(|p| !p.mw.is_empty()).count(), s.pages.values().map(|p| p.at).min().unwrap_or(0), s.problem)
}

/// The masterwork list out of an item page. `None` means it isn't an item page as we know it.
fn parse(html: &str) -> Option<Vec<(String, f32)>> {
    let Some(start) = html.find("id=\"masterwork-stats\"") else {
        // Guns nobody has rolled, or with a fixed roll, have no such part. That's an answer too.
        return html.contains("id=\"my-rolls").then(Vec::new);
    };
    let part = &html[start..];
    let end = part.find("id=\"my-rolls").unwrap_or(part.len()).min(60_000);
    let part = &part[..(0..=end).rev().find(|n| part.is_char_boundary(*n)).unwrap_or(0)];
    let after = |s: &str, a: &str, b: &str| -> Option<String> {
        let s = &s[s.find(a)? + a.len()..];
        Some(s[..s.find(b)?].trim().to_string())
    };
    let mut out: Vec<(String, f32)> = part.split("class=\"perk-names\"").skip(1).filter_map(|x| {
        let n = after(x, "<div>", "</div>")?;
        let p: f32 = after(x, "class=\"combo-percent\">", "%")?.parse().ok()?;
        (stat_named(&n).is_some() && (0.0..=100.0).contains(&p)).then_some((n, p / 100.0))
    }).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    Some(out)
}

/// Reads the pages that are due. `fresh` is called now and then, so new numbers count without waiting for the end.
pub fn update(http: &Http, dir: &Path, owned: &[u32], pause: Duration, fresh: impl Fn()) -> Res<usize> {
    // One copy of the program asks; another waits here and then finds nothing due.
    let _one = file_lock(dir, "lightgg.lock")?;
    let mut s = read(dir);
    if s.rest > now() {
        return Ok(0);
    }
    let due: Vec<u32> = owned.iter().copied().filter(|h| s.pages.get(h).is_none_or(|p| now() - p.at >= WEEK)).collect();
    s.problem.clear();
    let mut n = 0;
    for h in due {
        if n > 0 {
            std::thread::sleep(pause);
        }
        match http.page(&format!("{}/db/items/{h}/", http.light)).and_then(|t| parse(&t).ok_or_else(|| "its page looks different now".to_string())) {
            Ok(mw) => {
                s.pages.insert(h, Page { at: now(), mw });
                n += 1;
                if n % 20 == 0 {
                    save(dir, &s);
                    fresh();
                }
            }
            Err(e) => {
                s.problem = e;
                s.rest = now() + 24 * 3600;
                break;
            }
        }
    }
    save(dir, &s);
    fresh();
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn html(l: &[(&str, f32)]) -> String {
        let row = |(n, p): &(&str, f32)| format!("<div>\n<div class=\"perk-container clearfix\"><img alt=\"{n}\"></div><div class=\"perk-names\">\n  <div>{n}</div>\n</div><div class=\"combo-percent\">\n   {p}% of Rolls\n</div></div>");
        format!("<html><div id=\"trait-combos\"><div class=\"perk-names\"><div>Range</div></div><div class=\"combo-percent\">99% of Rolls</div></div><div id=\"masterwork-stats\">{}</div><div id=\"my-rolls\"></div></html>", l.iter().map(row).collect::<String>())
    }

    #[test]
    fn reads_the_masterwork_list() {
        let l = parse(&html(&[("Reload Speed", 23.9), ("Range", 27.1), ("Handling", 25.0), ("Mystery", 1.0)])).unwrap();
        assert_eq!(l, [("Range".to_string(), 0.271), ("Handling".to_string(), 0.25), ("Reload Speed".to_string(), 0.239)]);
        assert_eq!(parse(&html(&[])), Some(vec![]), "a gun without numbers");
        assert_eq!(parse("<html>Just a moment...</html>"), None);
        assert_eq!(parse("<html><title>Lumina</title><div id=\"my-rolls\"></div></html>"), Some(vec![]), "a gun without a masterwork part doesn't end the round");
        assert_eq!(parse(&format!("<div id=\"masterwork-stats\">{}", "\u{fb}".repeat(40_000))), Some(vec![]), "a cut in the middle of a letter");
    }
    #[test]
    fn asks_once_a_week_and_stops_when_turned_away() {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let base = crate::auth::tests::server(move |r, _| {
            log.lock().unwrap().push(r.to_string());
            if r.contains("/13/") { (403, "Just a moment...".into()) } else { (200, html(&[("Range", 40.0), ("Handling", 30.0)])) }
        });
        let dir = std::env::temp_dir().join(format!("vl-light-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut http = Http::new("KEY".into());
        http.light = base;
        let go = |l: &[u32]| update(&http, &dir, l, Duration::ZERO, || ()).unwrap();
        assert_eq!((go(&[10, 11]), go(&[10, 11])), (2, 0), "the second time nothing is due");
        let c = Community::default();
        load(&dir, &c);
        assert_eq!(c.masterworks(10, 0), (vec![("Range", 0.4), ("Handling", 0.3)], true));
        let mut s = read(&dir);
        s.pages.get_mut(&10).unwrap().at -= WEEK;
        save(&dir, &s);
        assert_eq!(go(&[10, 11]), 1, "a week later only the old one is read again");
        assert_eq!(go(&[13, 14, 15]), 0);
        assert_eq!(seen.lock().unwrap().len(), 4, "turned away at 13, so 14 and 15 aren't tried");
        assert!(state(&dir).2.contains("403"));
        assert_eq!(go(&[14]), 0, "and it rests for a day");
        assert_eq!(state(&dir).0, 2, "what was read stays");
    }
}
