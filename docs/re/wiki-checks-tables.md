# Wiki checks, lane "tables" (s68, 2026-12-10)

Tables in `wiki/content/crafting.md`, `spells.md` and `items.md` regenerated from the data pack of build 3.0.0.0-R
with `tools/re/tables_wiki.py GAME {recipes|spells|classes|weapons}`. Evidence for each fact is in the note named
on its line.

## Ledger

- crafting.md "Known recipes" (old-wiki table, "not complete"): **corrected**, replaced by all 98 recipes (114
  stored slots, 12 dead slots). Wrong in the old table: Centaur Bane + Dracaena Petals (data: + Wolfsbane),
  Whiterot + Peckle Plantain (data: + Toadweed), Vial of Night Mists + Pipes Majestyk (no such recipe); names
  spelled as the game does (Lethe Liqeur, Poison Dagger, Dragonic Bile, Stone-To-Flesh). skills.md "Recipe count".
- crafting.md "Spelling follows the old wiki ... may differ [?]": **corrected**, names now from `@ITEMS`.
- crafting.md "Order matters" (first-picked list searched first): **corrected**, slot-by-slot search; no pair's
  product depends on the order. skills.md "Recipe count".
- crafting.md "114 recipes, Alchemistry 63 ...": **corrected**, those were slots; 98 recipes, 61/13/2/1/21.
- crafting.md Bench bonuses "whether the bonus changes craft levels is not traced [?]": **confirmed no**, the
  bonus routine is never called by the crafts. skills.md "Recipe count".
- crafting.md POISON "one other kind of bench [?]": **still open**, station 4 is not tied to a named bench;
  the six-name list `@GENERAL` 144 (FORGE, WHETSTONE, ASSASSIN, SHRINE, HEARTH, ALCHEMY) does not map onto the
  station numbers 1..4 in an obvious way, and the opener's station argument comes from callers not traced
  (0x597210 ← 0x594B16, 0x5976D1).
- crafting.md MegaBrew and Fishing Line same-item recipes: **confirmed** (MegaBrew I..IV + itself, Alchemistry
  30/40/50/60; lines 25+25 → 50, 50+50 and 75+75 → 100, plus mixed lengths).
- spells.md schools "the game spells them Psychic, Arcane, Eliki": **corrected**, `@PAGES` has the community
  names. spell-window.md "School names and the class lists".
- spells.md class table: **corrected** from GPC (+0x677 mask, +0x67A first level): Warrior learns the
  Thaumaturge list (guide: Wizard), Assassin from level 4 (guide: 3); pick cap column added. spell-window.md.
- spells.md "placements unconfirmed [?]" (Direction, Detect Secret in two schools): **corrected**, one school
  each from SPELLDAT +8 (Direction Earth, Detect Secret Psyche).
- spells.md spell tables (old-wiki per-class lists): **corrected and completed** from SPELLDAT +2..+6, +7, +1,
  +8: 142 learnable spells with circle per class list, cost, save. Changed rows include Paralysis (Sag 5, not 7),
  Deep Freeze (+ Nec 9), Freezing Sphere (Nec 9, not 8), Suffocate (Thau 9, not 11); names as the game spells
  them (Dancing Lights, Hold Monsters, Fizzle Field, Devil Wind, Cure Light Cond); Sonic Barrier and Detect Magic
  are not learnable spells (Sonic Shield is).
- spells.md Fire Walking "level not known [?]": **confirmed** Holy circle 26 (Cleric level 26; no circle cap in
  0x552C90). spell-window.md.
- spells.md Holy Word "level not known [?]": **confirmed** Holy circle 26; effect from 103.SPL. spell-window.md.
- spells.md Detect Secret "(Astral for Wiz [?])": **corrected**, Psyche for every list.
- spells.md "Ward Undead / Undead Ward ... both names [?]": **corrected**, the game's name is Undead Ward.
- spells.md Sound Mind "probably the Sane Mind [?]" (table and scribing bullet): **confirmed**, 093.SPL cures
  Insanity and seven other mind conditions; no "Sane Mind" in `@SPELLS`.
- spells.md Time Stop "[?]": **confirmed**, docs/re/spells.md "Time Stop" (trace and rig s29).
- spells.md Recharge "unclear to use [?]": **confirmed**, takes the held item; docs/re/spells.md "Recharge".
- spells.md Astral Travel "one fixed place [?]": **confirmed** chance and fixed target (0x5BFE00); which place
  **still open** (needs a run).
- spells.md Eldritch "not sure that is intended [?]": **still open**, developer intent; which other books are
  held back not traced.
- items.md best weapons (2019 dice, "Stormbringer: Bards [?]"): **corrected**, table regenerated from item
  definitions (+0x2B/+0x2C dice, +8 skill, word +0 bits 15/2, word +4 classes, +0x24 curse, +0xC..+0xE bane with
  short +0x29, spells +0x5B..+0x64; on-hit slots per docs/re/combat.md step 16). Stormbringer has no Bard bit;
  Stone Fists cast Flesh to Stone on a hit (no poison), +25 Death resistance; Nevermiss is barred only to
  Thaumaturge and Necromancer; Farulosonoth's Staff is Wiz, Cle, Thau, Nec, Bard, Sag; Umbilica is also Lethal
  (curse 4, Vitality −1 per tick from +0x67 = 0x44); "Stinger" is Stingor, "Daguero" Daguerro, "Mjolner"
  Mjolnir. Added rows: Retribution, Muon Beamgun, Scattergun, Star Gauntlet, the 5d8 and 6d6 weapons.
- items.md spoiler "Mjolner and Purifier ... resistance against Infernal": **corrected**, they are banes
  against Infernal (+20 / +30 to hit), no resistance field.
- items.md "The Burial Mask is cursed": **corrected**, curse byte 0, no effects (value 1000).
- items.md weapon rows "who can use": **completed** with race limits (word +2; 27 of the 47 rows bar some races,
  mostly Aeorb and Durendil).
- items.md containers: **confirmed** all 15 container items (+9 ≠ 0) are listed; **corrected** names Ivory
  Scrollcase (page: Scroll Case) and Huntsman Quarrel (page: Huntsman's Quarrel). Locations not checked.
- crafting.md "20 or more Poisoned Arrows": **confirmed and narrowed**, Poison Arrow's new-item count is 12..36
  (+0x65/+0x66).
- spells.md "Not learnable": Detect Magic, Polymorph, Protect Vs Beasts are cast by items instead (Detect Magic
  item INCANT, Ring Of Polymorph EQUIP, Centaur Bane INCANT); Invisible Stalker and Weapon Rot by nothing found.
- Fire Walking / Holy Word circle 26: the circle check 0x60D210 has no clamp either (book circle ≤ circle).

Elsewhere (not this lane's pages): classes.md lines 100 and 105 still say Assassin from level 3 and Warrior on the
Wizard list; monsters.md line 119 spells "Daguero".
