## stats
Armor stats run 0-200, every point counts. 0-100 gives the first effect, 101-200 the second. Update 9.7.0 (June 2026) cut passive cooldown bonuses about 20% and capped active ability energy bonuses at 125% (was 190%), so older guides overstate ability builds.
- Weapons: reload, handling, damage to minors and majors (up to 100). Past 100: more ammo per brick, damage to bosses and Guardians. The Guardian bonus tops out at 5%.
- Health: flinch resistance and healing per orb. Past 100: faster shield recharge, extra shield in PvE only.
- Class: class ability cooldown. Past 100: overshield on class ability use, smaller in PvP.
- Grenade / Melee: that ability's cooldown and energy gains. Past 100: more damage, much smaller in PvP.
- Super: Super energy from damage and other sources. It isn't a cooldown. Past 100: up to 45% Super damage in PvE, 15% in PvP.
Armor pieces have an archetype: a main stat, a second stat and a random third. Tier 5 armor adds 5 to one fixed tuned stat by taking 5 from another. A masterwork adds 5 to each of the three stats the piece doesn't roll. So compare pieces by total build, not by a single stat.

## damage
Bonuses multiply across groups, but within a group only the strongest counts:
1. Weapon perks (Kill Clip, Frenzy, Bait and Switch). Different perks on one gun multiply each other.
2. Empowering buffs: Radiant, Well of Radiance, Empowering Rift, Ward of Dawn and similar. One at a time.
3. Weapon surges, from armor mods, artifact or exotics. One source per element. `perks` lists each tier's PvE and PvP values.
4. Debuffs on the target: weaken and similar. The strongest one.
5. The Weapons stat, and a few exotics whose text says they stack with everything.
So never pair two sources from one group. A build with an Empowering exotic gets nothing extra from Radiant damage.
Always read the exact number with `perks`. [PvP] values are often far lower.

## champions
Since 9.7.0 every weapon stuns by its frame. Artifacts no longer have anti-Champion mods.
- Unstoppable: Aggressive, High-Impact, Heavy Burst pulses and hand cannons, rocket sidearms and rocket pulses, Wave-Frame swords.
- Barrier: Precision, Adaptive, Disruption snipers, Caster swords.
- Overload: Lightweight, Rapid-Fire, Support auto rifles, Area Denial grenade launchers, Vortex swords.
- Exotics each have their own. `find_gear`, `item` and `equipped` say what every gun stops, from Bungie's own data. Go by that, not by the frame's name, and filter with `champion`.
Abilities also stun. Overload: jolt, suppression, slow. Unstoppable: ignition, blind, shatter, suspend. Radiant, volatile and unraveling rounds used to pierce Barrier; reports disagree since 9.7.0, so rely on the weapon frame for Barrier.

## verbs
Arc: Amplified (speed and handling), Jolt (chains damage), Blind, Bolt Charge (stacks to 10, then an ability strikes with lightning), Ionic Traces (ability energy).
Solar: Scorch (burns, ignites at 100), Ignition (explosion), Radiant (weapon damage), Cure (instant heal), Restoration (steady heal), Firesprites (grenade energy).
Void: Devour (kills heal and give grenade energy), Volatile (explodes when damaged), Weaken (takes more damage), Suppress (no abilities), Invisible, Overshield, Void Breaches (class energy).
Stasis: Slow (stacks into Freeze), Freeze, Shatter (burst damage), Frost Armor (damage resistance that stacks), Stasis Shards (melee energy), crystals.
Strand: Unravel (damage spreads through threads), Suspend, Sever (deals less damage), Woven Mail (damage resistance), Tangles (throwable burst), Threadlings.
Prismatic: mixes one kit from all five. Dealing Light damage fills one meter and Darkness the other; kinetic fills both slowly. When both are full, Transcendence gives instant grenade and melee, faster regeneration, more weapon damage, damage resistance and a special grenade. So a Prismatic build wants both a Light and a Darkness damage source.

## classes
Titan: close range and staying power. Barricade or Thruster. Striker (Arc), Sunbreaker (Solar), Sentinel (Void), Behemoth (Stasis), Berserker (Strand).
Hunter: precision, mobility, invisibility, dodge that refunds melee or reloads. Arcstrider, Gunslinger, Nightstalker, Revenant, Threadrunner.
Warlock: grenades, healing and support, rifts or Phoenix Dive. Stormcaller (Arc), Dawnblade (Solar), Voidwalker (Void), Shadebinder (Stasis), Broodweaver (Strand).
For the real parts of any subclass call `guide` with the class and element, for example "warlock void". For exotic armor use "warlock exotics".

## building
A build is a loop: something starts it, something pays off, and the payoff restarts it. Work in this order.
1. The activity: PvE clears want area damage and survival. Bosses want burst with the weapon's damage perk active for the whole window. Champions need the right frames. PvP wants range, easy handling and flinch resistance.
2. One centre: an exotic armor piece, an exotic weapon or an aspect. One exotic armor and one exotic weapon at most.
3. Two aspects, then fragments up to the slots those aspects give. Fragments also add or remove stats.
4. Survival: a heal or damage resistance that the loop triggers by itself.
5. Weapons that feed the loop: elements matching the fragments and surges, one weapon per ammo job, frames covering the Champions.
6. Stats: put points in what the loop spends, not in everything.
7. Mods last: surges in legs, reserves for the damage weapon, then what makes orbs.
Then check each link by reading both perks with `perks`: does A really trigger B, in this mode, with this element? If a link isn't confirmed by the text, don't claim it.

## perks
Trait slot 3 is usually the "keep it going" perk (reload, ammo, handling, energy) and slot 4 the damage or effect perk. Newer guns mix them. A pair is good when the first perk makes the second active more often:
- Reload with a reload-triggered damage perk (Kill Clip).
- Ammo or auto-reload with Bait and Switch, so the buff is spent firing.
- An energy perk with an energy-spending perk (Demolitionist and Adrenaline Junkie, Pugilist and Swashbuckler).
- A verb perk with a perk that needs that verb (Repulsor Brace needs a Void debuff, so Destabilizing Rounds).
A pair is bad when the two fight: both want different things at once, both cover the same moment, or one needs a condition the other removes.
Vaultline doesn't rate perks. It looks up which pairs players run most on that gun right now, and one of the top two counts as best in slot. Never call a pair a god roll from the names alone: use `weapon` or `item`.
PvP: consistency beats kill-triggered bonuses. Range, stability, aim assist and opening-shot effects work in every duel; Kill Clip-style perks only after the first win.
PvE: kill-triggered area damage and ammo perks win on primaries; damage perks you can turn on without kills win against bosses.

## masterworks
A weapon's masterwork raises one stat by up to 10. The stat is rolled with the gun and can't be changed on a normal drop, so it's part of the roll. Tiered guns also get a bonus to every stat equal to their gear tier once fully masterworked (Bungie, July 2025). Crafted guns can pick the stat.
Grades use how popular each masterwork is on that gun on light.gg, read once a week for guns the player owns. light.gg doesn't split PvE from PvP. Until its number for a gun is in, the masterwork experts ask for in their notes stands in. `weapon` says which it is.
Why: Range decides who wins at distance in PvP. Handling is swap and aim speed, worth most on guns you pull out for one shot. Reload Speed fits perks that need a reload. Stability helps anything held on target.
A 5/5 for a mode means a top-two barrel, magazine and masterwork plus a top-two trait pair. Perfect means 5/5 for PvE and PvP with the single most popular masterwork.

## origins
Origin traits come from where a gun drops, not from luck, so they rarely separate two copies. Many current guns have two and the player can switch freely. Tier 5 enhances them. `item` and the window show which one players use more, where that's known. They don't count in the grade. Always read the text with `perks`; some numbers are still untested.
Good in duels, because they work without a kill: Alacrity (stats when teammates are down), Search Party (faster aiming alone), Ambush (range and handling on the first engagement), One Quiet Moment (reload out of combat), Suros Synergy (handling and flinch resistance after a reload), Right Hook (range and aim assist after a melee), Hot Swap (handling after taking damage), Tex Balanced Stock (hip fire).
Good over a life: Field-Tested (hits and kills build range, reload and more until you die).
Good in PvE: Hakke Breach Armaments (vehicles, turrets, constructs), Vanguard's Vindication, Souldrinker and Extrovert (healing), Land Tank (damage resistance), Veist Stinger and Rasputin's Arsenal (ammo into the magazine), Nanotech Tracer Missiles, Tenacity and Contending Cascade (reward a streak), Indomitability and Bray Inheritance (ability energy), Psychohack (weakens what a boss or player deals).
Skulking Wolf only works at low health after a kill, so it's survival, not damage.
Several raid and event origins get stronger with more guns from the same place equipped.

## pvp
Artifact perks are off in competitive modes. Abilities with several charges start with one. Special ammo is earned, and 9.7.0 made it slower. Most PvE bonuses are smaller: use the [PvP] number.
Pick two weapons for two distances that swap cleanly, then build stats around surviving and handling. Weapons past 100 adds little against Guardians; Health and Class matter more often.
For Iron Banner and other capture modes, zone holding makes rifts, barricades and Class worth more.

## sources
Bungie's 9.0.0.4 and 9.7.0 patch notes (read in part through masterworked.gg), Destructoid's Champion frame table, shatteredvault.com's subclass page, thegamer.com on stacking, fuxology.com on armor stats, destiny2hub.com on masterworks, counts from the god-roll notes, and Clarity's tested descriptions. Checked 2026-12-22. Destiny 2 has had its last major update, so this should change little, but check `perks` for exact numbers.
