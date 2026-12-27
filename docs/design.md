# Vaultline - design (approved 2026-12-22)

**Why:** one simple, fast Destiny 2 tool instead of several slow ones, that Claude can use directly for buildcraft.
**For:** one player, on their own Windows PC.

## Goals
- Claude reads live gear directly: characters, vault, postmaster, perks, masterworks, stats.
- Judge rolls, find gear, know what to farm, save builds, learn the player's taste over time.
- Move, equip, lock, swap perks, use in-game loadouts - only after the player says yes.
- Item data, god rolls, perk numbers and popularity live on the PC. No lookups for normal questions.
- A clean app window in stage 2, with its own look (mockups first).

## Not possible / not goals
- Claiming bounties, turning in quests, buying, dismantling: Bungie's API has no such action.
- No scraping of light.gg (no official API). Links only.
- No public release, no hosting.

## Failure if
- it is slow or laggy, cluttered, or gives wrong perk information.

## Approaches considered
- **One Rust program (picked):** light, fast, serves both Claude and the later window.
- Electron: quicker, heavier. - Forking DIM: features on day one, inherits its size.

## Stages
1. Claude's access, plus the vault purge and its page (moved up at the player's request).
2. The window: Gear with the purge overlay (done, 0.2.0), then Builds, armor optimizer, mods. 3. Farm and Quests screens.

## Data sources
Bungie API + manifest; 48klocs/dim-wish-list-sources (god rolls); Database-Clarity (perk numbers);
devinamar/d2-perk-popularity (what players use).
