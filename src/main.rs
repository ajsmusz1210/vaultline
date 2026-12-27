// No black console window behind the app. Claude talks to it through pipes, which still work.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod actions;
mod armor;
mod app;
mod audit;
mod auth;
mod community;
mod defs;
mod desktop;
mod http;
mod judge;
mod lightgg;
mod lookup;
mod mcp;
mod invite;
mod memory;
mod native;
mod phone;
mod profile;
mod purge;
mod tools;
mod update;
mod util;
mod window;

#[cfg(test)]
mod e2e;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("vaultline {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let dir = util::data_dir();
    let mode = std::env::args().nth(1);
    match mode.as_deref() {
        Some("--window") => {
            let has = |k: &str| std::env::args().any(|a| a == k);
            return desktop::run(dir, has("--quiet"), has("--again"));
        }
        Some("--phone") => return phone::run(),
        Some("--serve") => {}
        _ if !desktop::from_claude() => return desktop::double_clicked(dir),
        _ => update::keep_running(&dir),
    }
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let creds = auth::Creds { client_id: env("BUNGIE_CLIENT_ID"), client_secret: env("BUNGIE_CLIENT_SECRET"), invite: None };
    let _ = desktop::save_keys(&dir, &env("BUNGIE_API_KEY"), &creds);
    desktop::follow(&dir);
    // Without keys in its settings, the extension uses what this PC was set up with (own keys or the free sign-in).
    let (api, creds) = if env("BUNGIE_API_KEY").is_empty() { desktop::saved(&dir) } else { (env("BUNGIE_API_KEY"), creds) };
    let app = app::App::new(dir.clone(), api, creds);
    app.start();
    window::start(&app, || {});
    // Only a copy that will be started again may stop for an update.
    if mode.as_deref() == Some("--serve") {
        update::watch(dir, || std::process::exit(update::AGAIN));
    }
    mcp::serve(app, std::io::stdin().lock(), std::io::stdout(), std::env::var_os("VAULTLINE_SWAPPED").is_some());
}
