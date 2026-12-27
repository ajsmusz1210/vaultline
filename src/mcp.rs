//! Model Context Protocol over stdin and stdout, one JSON message per line.
use crate::app::App;
use crate::tools;
use crate::update::Work;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn answer(app: &App, m: &Value) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null())?.clone();
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    let fail = |c: i64, t: &str| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": t}}));
    match m["method"].as_str() {
        Some("initialize") => {
            let v = m["params"]["protocolVersion"].as_str().unwrap_or("");
            ok(json!({
                "protocolVersion": if VERSIONS.contains(&v) { v } else { VERSIONS[0] },
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": {"name": "vaultline", "title": "Vaultline", "version": env!("CARGO_PKG_VERSION")},
                "instructions": tools::INSTRUCTIONS
            }))
        }
        Some("ping") => ok(json!({})),
        Some("tools/list") => ok(json!({"tools": tools::list()})),
        Some("tools/call") => {
            let p = &m["params"];
            let r = catch_unwind(AssertUnwindSafe(|| tools::call(app, p["name"].as_str().unwrap_or(""), &p["arguments"])))
                .unwrap_or_else(|_| Err("Something went wrong inside Vaultline. Nothing more was changed. Please report what you asked for.".into()));
            let (t, bad) = match r {
                Ok(t) => (t, false),
                Err(t) => (t, true),
            };
            ok(json!({"content": [{"type": "text", "text": t}], "isError": bad}))
        }
        Some(_) => fail(-32601, "Unknown method"),
        None => None,
    }
}

fn send(o: &Mutex<impl Write>, v: Value) {
    let mut w = o.lock().unwrap();
    let _ = writeln!(w, "{v}").and_then(|_| w.flush());
}

/// `swapped`: this copy just took over from an older version, so the commands may be different.
pub fn serve(app: Arc<App>, input: impl BufRead, out: impl Write + Send + 'static, swapped: bool) {
    let out = Arc::new(Mutex::new(out));
    if swapped {
        send(&out, json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}));
    }
    let mut jobs: Vec<std::thread::JoinHandle<()>> = vec![];
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            send(&out, json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Unreadable message"}}));
            continue;
        };
        // Each request gets its own thread, so a slow answer never blocks a quick one.
        let (app, out) = (app.clone(), out.clone());
        jobs.retain(|j| !j.is_finished());
        let work = Work::start();
        jobs.push(std::thread::spawn(move || {
            let _work = work;
            if let Some(r) = answer(&app, &m) {
                send(&out, r);
            }
        }));
    }
    // Claude closed the connection: let a change that's under way finish.
    for j in jobs {
        let _ = j.join();
    }
}
