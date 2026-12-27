# Vaultline

Live Destiny 2 gear, god rolls, builds and vault purge. One Windows program, `Vaultline.exe`, that works by itself with its own window. The same program is an extension for the Claude desktop app, so Claude can use your gear too.

## Get it
1. Download `Vaultline.exe` from the [latest release](../../releases/latest) (Windows 10 or 11).
2. Open it. Windows may warn about an unknown app: choose **More info**, then **Run anyway**.
3. On the welcome screen, leave the invite link empty and press **Continue**.
4. Press **Sign in to Bungie** and approve on Bungie's website. That's it: no keys, no account with us.

Vaultline only ever talks to Bungie, the public god-roll and usage lists, light.gg and its own website. Your sign-in stays encrypted on your PC. It's free and always will be.

### Using your own Bungie keys instead
If you'd rather not use Vaultline's sign-in, make your own app at https://www.bungie.net/en/Application (**Create New App**):
- Application name: anything, such as `Vaultline`. Status: **Private**
- OAuth client type: **Confidential**
- Redirect URL: `https://127.0.0.1:48127/callback`
- Scope: tick reading your Destiny 2 information (vault, inventory and vendors), and moving or equipping Destiny gear
- Origin header: leave empty

Then choose **I have my own Bungie keys** on the welcome screen and paste the API key, client ID and client secret. Never paste them into a chat. After you approve the sign-in, the browser warns about a private connection to 127.0.0.1. That is this program on your own PC: choose Advanced, then Continue.

## The window
Double-click `Vaultline.exe`, use its icon, or ask Claude to open it. The first start copies it to `%LOCALAPPDATA%\Vaultline`, where it keeps itself up to date; the file you started from can go anywhere. It draws with WebView2, which is part of Windows; if that's missing it opens in an Edge app window instead. It shows characters and vault as icons, with marks you can switch on and off. Click a gun to see its perks and send it to a character. Ask for an icon and it puts one on your desktop, which you can pin to the taskbar; the icon works without Claude. The window can only be reached from this PC.

Grades are looked up, not made up. Every start, Vaultline checks the live usage database for what players ran in the last 30 days, split into PvE and PvP. A gun has five parts per mode: barrel, magazine, slot 3, slot 4 and masterwork. A barrel, magazine or masterwork counts when it's one of the two most used on that gun. Slots 3 and 4 count together, when the pair is one of the two most used. All five is that mode's god roll. All five for both modes, with the most popular masterwork, is perfect. At most three copies are kept: a perfect one, a PvE one and a PvP one. The PvE and PvP marks show the best copy for each: the god roll, or else the closest one (a whole top pair comes first, then the number of parts). A gun that's best for both is in both lists. One always stays, so the last copy of a gun is never marked to shard. Guns the database has too little data on are kept and marked "No data".

The database doesn't cover masterworks, so those come from light.gg's item pages: only guns you own, one page every two seconds, each once a week, and it stops for a day if light.gg says no. Until then, the experts' picks stand in. Exotic, equipped, crafted, tagged and loadout gear is never marked to shard.

## Updates
Claude can put a new version in `Vaultline updates` in your user folder. The window then shows an Update button; one press checks the file, installs it and restarts Vaultline. The old version stays if anything is wrong with the new one. To make an update file: `tools_dev/make_update.py`.

## Friends

Nobody needs Bungie keys. An empty invite link uses the public code `everyone` on Vaultline's website; a pasted link uses that website and code instead. The link names a small website (the `site` folder, made for Netlify) that adds the secret part when they sign in, and offers new versions.

1. Make a second app on bungie.net/en/Application: Confidential, redirect URL `https://YOUR-SITE/callback`, no Origin Header.
2. Put the `site` folder online and set `BUNGIE_API_KEY`, `BUNGIE_CLIENT_ID`, `BUNGIE_CLIENT_SECRET` and `INVITE_CODES` (commas between codes, at least 8 characters each) in its environment variables.
3. The invite link is `https://YOUR-SITE/#THE-CODE`. Removing a code from `INVITE_CODES` stops everyone who uses it.
4. `OPEN_TO_EVERYONE=1` also lets in the public code `everyone`. Remove it (and redeploy) to go back to invites only.

`python3 tools_dev/release.py Vaultline.exe 1.2.3 "What's new" key.pem` signs a version and fills `site/public`. The app only takes website updates signed with that key, so keep the key off the website.

## What it can't do
Bungie lets no app dismantle gear, claim bounties, turn in quests or buy from vendors. Equipping and changing perks needs the character in orbit, in a social space, or the game closed.

## Your data
Everything is in `%LOCALAPPDATA%\Vaultline`. The sign-in and your Bungie keys are encrypted for your Windows account. `memory.json` holds your builds, tags, farm list and notes. It connects to bungie.net, raw.githubusercontent.com, light.gg and the Vaultline website (sign-in for friends, and updates).

## Credits
Bungie.net API. God rolls: 48klocs/dim-wish-list-sources and its curators. Tested perk numbers: Clarity, https://www.d2clarity.com. Usage: devinamar/d2-perk-popularity. Masterwork popularity: light.gg. Missing drop sources and season stamps: DestinyItemManager/d2-additional-info (MIT). Drop sources from players: blueberries.gg, shatteredvault.com, loot.report. Window: Microsoft Edge WebView2 loader. Font: Inter, SIL Open Font License (`assets/inter-LICENSE.txt`). Item pictures load from bungie.net.

## Build
`cargo test`, then `cargo build --release --target x86_64-pc-windows-gnu`.
Start with `HANDOFF.md`. The first plan is `docs/design.md`; parts of it are out of date. Next up: mods in the window. Keep `purge.rs`, `judge.rs` and `actions.rs` as the only places that decide and change things.
