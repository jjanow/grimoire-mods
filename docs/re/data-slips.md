# Data slips found by the guide's reference tables (item 2.64, s70 static lane)

Four oddities the s69 reference lane found in the shipped data. For each: what the data and code say, and whether
it is a developer slip that misleads players badly (fixed in game-fixes: only (a)) or unfinished content to
leave. Fountain mechanics: docs/re/rig-queue-static.md (0x576EF0).

## (a) Moravia Level VI fountain: "ENERGIZING!" that gives disease and poison

- Record 5321 of `GLOBAL.MAP` (cell (75, 78), Moravia Level VI): kind 1 (north wall object), action 27 FOUNTAIN,
  D1 = 5120 (`@WATEREFX` bits 10 and 12: disease, poison), D2 = 32 (32d6 per effect), D3 = 11 (`@FOUNTAIN` 11
  "ENERGIZING!"), tag 83. Bytes `01 4b 1b 00 14 20 0b 53 dd c8 00 00`, file offset 0x824E8 in `GLOBAL.MAP`
  (records at +0x72B7C, 12 bytes each).
- Its twin one level up, record at (175, 17) in Moravia Level VII, has the same tag 83, the same 32 dice and the
  same word 11, but D1 = 967 (+HP, +vitality, +magic, cures mind, holy purify, cures light conditions, cures
  poison).
- The drinker gains 32d6 Disease (cured only by holy purify) and 32d6 Poison. Every other harmful fountain in the
  game warns with its word (BAD WATERS!, TOXIC!, STRANGE!, BIZARRE!, UNUSUAL!, DRAINING!); this is the only one
  that promises good and does harm.
- **Fixed (s70 r2):** game-fixes `fountains.rs`, outright: at every game start (0x5A3E70, screen from 0x6C36B8, map at
  screen + 0x4E9) record 5321 is rewritten from ENERGIZING! to BAD WATERS! (byte +6 0x0B → 0x03, `@FOUNTAIN` 3)
  when its first seven bytes are still the shipped ones. The effect is unchanged.
- **Verdict: a slip that misleads badly** (a player trusts the word and ends up diseased for good unless they find
  a purifying water). Whether the effect or the word is the slip can't be told from the data (a deliberate trap is
  possible). **Fix chosen (game-fixes, outright, the smallest honest change):** keep the
  effect, make the word honest: at load, if the live map record 5321 (map object + 0x72B7C + 5321 × 12) still
  reads `01 4b 1b 00 14 20 0b`, write byte +6 = 0x03 (`@FOUNTAIN` 3 "BAD WATERS!"). The same check-then-write
  pattern as the quest-slip fixes (`mods/game-fixes/src/quests.rs`, cell_records). Alternative if the user prefers
  the restoring reading: D1 = 967 (bytes +3/+4 = `c7 03`), making both Moravia fountains alike. The guide already
  says never to drink there.

## (b) Vault of the Exemplar fountain: "REFRESHING!" that restores only hit points

- Record 363 at (172, 5): kind 4 (west wall object), FOUNTAIN, D1 = 1 (+HP), D2 = 10, D3 = 1 "REFRESHING!". Its
  partner at (176, 5) also says REFRESHING! and gives +magic, cures mind, holy purify, light conditions and poison.
- Elsewhere REFRESHING! fountains give vitality (Shrine of the Raptor, Catacombs, Ukluk mines) or all three
  points. Here the word is loose but the water helps (10d6 hit points).
- **Verdict: leave.** A loose word on a helpful fountain misleads nobody into harm; the guide's table lists what it
  does.

## (c) Weapon Rot: on no class list and in no book

- Spell 183 (`183.SPL`: ROTWEAPONS(CASTEE, POWER), texts 61/62) is in no class's list (SPELLDAT +2..+6) and in no
  item's spell slots (RPGITEMS +0x5B..+0x5F; scan of all items), so a party can never learn it.
- Monsters cast it: the bestiary pages list it among the spells of several monsters (from MONSTERS.DBS spell
  lists).
- **Verdict: leave; by design.** It is a monster spell, like other foe-only effects. The guide's spells page
  already says no list or book teaches it.

## (d) Seven monsters in no encounter table

Groups 50 Behemoth, 74 Crusher Brother, 93 Evilspeak, 138 Magic Statue, 142 Megalon, 148 Moonbeast, 155
Mythcreant (`@MONSTERS` numbering as map ENCOUNTER uses it).

- Searched: map records whose ENCOUNTER / MEET name the group (D1 low byte), the companion bytes +0x3A / +0x3D of
  every MONSTERS.DBS record ("calls for help"), NPCDAT +0 (an NPC's group), RPGITEMS +0xC of summoning and bones
  items (classes 15 and 56), and every `.SPL` and `.CS` script (numbers and names). None names any of the seven.
- SUMMON spells pick by monster type among records with the summonable flag (MONSTERS +0x98 bit 13,
  docs/re/spell-scripts.md). Only the Behemoth (flags 0x2880) has it; its type byte (9) was not matched to a SUMMON kind, so whether any spell
  actually calls it is not traced `[?]`.
- **Verdict: leave; unfinished content.** Six are never met, and adding them to the world would be new content,
  not a fix. The guide's bestiary says so (X3).
- **The lost-monsters mod (2.142, off by default)** hooks the wandering roll 0x587D30 (called only at 0x588020 and 0x5880EF) and
  swaps a rolled group for the area's unused monster. Areas (`@CHKPOINTS`): 50 in 99, 100, 101; 74 in 96, 97; 93 in 33, 158; 138 in
  126, 60; 142 in 117, 118, 119; 148 in 109, 110; 155 in 115, 114. All seven have their pictures and fight (rig s129).

## Summary

| Slip | Verdict | Change |
| --- | --- | --- |
| (a) Moravia VI ENERGIZING! fountain | misleading slip: **fixed** (s70, `fountains.rs`) | record 5321 byte +6: 0x0B → 0x03 (BAD WATERS!), guarded by the shipped bytes |
| (b) Vault REFRESHING! (HP only) | leave | none |
| (c) Weapon Rot | leave (monster spell) | none |
| (d) seven unmet monsters | leave (unfinished) | none; an optional mod places them |
