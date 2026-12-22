# Wiki checks, lane world1 (s68): NPCs, world, eleven regions

Static checks of the wiki's hedged claims against build 3.0.0.0-R (exe sha256 85889efb…16e8) and its data pack.
Readers: `tools/re/world1_npc.py` (NPCDAT.DBS table, NPC script dump to scratch) and `tools/re/world1_map.py`
(GLOBAL.MAP event records by word, cell or area). Ghidra: a Ghidra project of Grimoire.exe, program
`Grimoire.exe` (another project, with its default program `image.bin`, showed a 1,104-byte DOS-style image, probably
the exe's stub; its other programs were not tried). No script text or map dump is kept here.

## Evidence

**Map records.** Word +3 often packs a cell: low byte x, high byte y (action 12 at the Temple of Hathor-Sogg pedestal
(112, 175) names (111, 175); every monolith's action 106 names its partner monolith's cell).
- **Action 11, use a held item here** (case 0x57E37A of 0x57C620; locals: byte +1 at [ebp-0xBC], word +3 [ebp-0xC4],
  byte +5 [ebp-0xCC], byte +6 [ebp-0xD4]): when the item on the pointer (screen word +0x28) is word +3: sound byte +1
  (0x609710), 0x56D700(byte +5) (byte +5 = 1: one of the held stack used up; 0: kept), queue {tag byte +6, kind 9},
  return 1. Otherwise queue {tag byte +6, kind 0x11} and return 0 (the kind-17 records are the "wrong item" replies
  `[?]` not read one by one).
- **Action 90** (case 0x5821F4): on the cell word +3, the kind-0x16 record's tag (+7, low 7 bits) is set to
  0x569C80(byte +5, byte +6) = a uniform roll in byte +5..byte +6.
- **Action 91** (case 0x5822ED): finds the kind-0x16 record on cell word +3 and the one on the party's cell (game
  +0xA37F) and compares their tags; equal and not equal branch to the tags in bytes +5 / +6 (branch bytes read from
  the data, the compare from the code).
- **Action 106** (case 0x583457): splits word +3 into x, y and calls 0x5796C0 with them (a move of the party, as the
  data shows; 0x5796C0 not decompiled `[?]`).
- Kind 0xE lock records: word +3 = the key item (docs/re/items.md); kind 10 = an item lying on the cell (word +3 the id).
- Kind 11 records run on LOOK (0x590A80 → 0x584E80(party cell, 33, 0xB, character) at 0x590C91); kind 20 at every
  entry into the game (0x5A3E70 at 0x5A4085), e.g. the Eerie Wastes arrival text 326. Action 66 is not decoded `[?]`
  (it carries a text id). Warps between maps are not among the decoded records `[?]`.

**NPC code.**
- `EgoRecruitExists` (wrapper 0x4D7850 → 0x596650): returns the NPC number of the first party member that is an NPC
  (char +0x18 bits 4..5 = 3, bit 1 in use) whose NPCDAT flags have bit 14, else −1. Bit 14 in the shipped table:
  Sir Coffergus (5, 0x0603D207), Sword Ego (57) and Axe Ego (58) (0x0000439B). Only NPC57.CS and NPC58.CS call it
  (their `OnRecruit` refuses when it is > −1).
- `Amicable()` (0x4D5090): Enmity towards party 1 (0x5DA470(npc, 1, 1)) is 0, or below Amity (0x5DA470(npc, 1, 0)),
  and below 0x5DA850(npc) and NPC value 7 (0x5DA890(npc, 7)) where those are non-zero.
- `SecretPage()` (0x4D7690): sets character flag +0x18 bit 22 for every party slot with bits 0 and 1 set, sound
  0x17; bit 22 enables the twelfth school, ELDRITCH, called ELIKI in older notes (docs/re/spell-window.md, +0x50). Called by the ELDRITCH topic of
  NPC 3, 36, 39, 48 (once each) and the Djinn's ALAVANZOO wish.
- RECRUIT's stat gate in 0x5E52F0 (0x5E545F..0x5E5473): the asker's attribute 8 (0x408846(8, 0); +0x195 + 4 × 8 =
  +0x1B5, FEL) must be ≥ NPC byte +6. Non-zero in the table: Krellspar 50, Philchit 33, Morraha 30.
- `OnRecruit` refusals in the scripts: Gorlo (not Amicable or Tome not returned), Sir Coffergus (Amulet not given),
  Raghilda (asks a yes/no question until her sister's fate is known), Philchit (not Amicable), Morraha (no food or
  drink given; any non-critical food or drink, OnGiveItem), Renfeeld and Lilith (`cGLOBAL_DEFEATED_SHELACH`),
  Dahlia (only when `Checkpoint()` is the Shrine of the Psychopomp), the Egos (above); Shrike, Green Mandarin, White
  Owl and the Djinn always refuse. Shrike's first task, when Elias is handed over: `SetNPCHome(Axis Gaol)`,
  `Discharge`, `SetActive(false)`, `SetRecruitable(false)` (NPC20.CS; the only `SetRecruitable` call). `SetActive`
  (0x4D5B80 → 0x5DAFF0) sets the dormant bit 7 (false) or clears it (true) for an alive NPC not in the party. Dormant,
  Elias never ticks; his one meeting event is the one-shot 89 at (48, 151) in the cabin. The load refresh 0x5DE8B0
  gives the join bit 1 back, but nothing meets him again.
- NPCDAT joinable (flag bit 1), 30: Junga Din, Little Rosy, Gorlo, Sir Coffergus, Raghilda, Krellspar, Philchit,
  Elias, Greech, Medea, Drak Serat, GlibGlub, Paladar, Little Daisy, Olaf, Chuckles, Morraha, Balderdash, Snivels,
  Renfeeld, Dahlia, Orloch, Lilith, Mistral, Kroondergraf, Xerxes, Sword Ego, Axe Ego, Codex Troll, Parasmus. No
  Hathor Sogg, ghoul or pirate among the 63 `@NPCS`. Codex Troll (59) is the only joinable one with home byte +0x5A = 0.
- Summoning items (class 0xF, NPC group at item +0xC): Entropy Sword 751 → group 96 (Sword Ego), Entropy Axe 752 →
  144 (Axe Ego), Methuselah Egg 224 → 173 (Parasmus); the egg is a kind-10 item at (88, 86), Megalith Spire.
- Q'orl (NPC18.CS): Dragon Key 190 given → 2,000 exp bonus constant, talk allowed; on exit after that `MoveNPCTo(Astral
  Plane)`, active, journal `LOG_ASTRAL_PLANE_INVITATION`. Bottle Djinn (NPC61.CS): name topic AGDULHANISH sets the
  flag the eight magic words need; each word works once (`Flag_Wish_Granted + n`; no count of three in the script,
  the lamp's own charges not checked);
  ABBAKOOKOO moves the party to (134, 177), the Astral Plane monolith. Green Mandarin (NPC36.CS): TABERNACLE, MUSIC
  and PIPES give the Moongate Crystal from his stock once, only if Amicable. Morgana (NPC17.CS): a Tablet 1..8 given
  → Druid's Burnoose, Amity +1, the grove entrance revealed; without the Burnoose she fights. White Owl (NPC50.CS):
  Bottle of Milk 174 + Pack of Jelly Beans 175 → mini-quest 3 (`@MINIQUEST`), 1,000 exp.

**Items and places.**
- Skull of Hathor-Sogg 675: kind 10 at (132, 16) Eerie Wastes; action 11 (used up) at (112, 175) Temple of
  Hathor-Sogg → text 1602 (a platform rises in the shaft to the west), action 12 at (111, 175), action 78.
- Xenoform Passcard 677: the key word of vault lock ('V', level 15) at (57, 78), Alien Barracks (text 7128 there).
- Talenton 375: action 11 (used up) at (75, 70), White Cliffs → two texts (2283, 2284); nothing else queued.
- Snakeskin Pouch 386: kind 10 at (126, 122), 3rd Coil; item class ',' with container kind byte +9 = 4 (the class
  of the Canvas Sack, Magic Sack, Ring Pouch, Wizard Bag; docs/re/items.md containers); no event or script names it.
- Cockatrice Feather 221: kind 10 at (168, 43), Bestiary Underground; use kinds 2/2, INCANT spell 208 (`@SPELLS`
  Serpent Bane), power 3, charges 1..1; no event or script names it. Talisman of SpiderClimb 712: use kind 2 outside
  combat, INCANT SpiderScale power 7.
- Tablets: action 11 (used up) in the Pendulum Hall: (126, 96) Lachesis, (128, 96) Atropos, (130, 96) Nemesis,
  (132, 97) Megaera, (132, 99) Aurora, (126, 100) Arachne, (128, 100) Gorgon, (130, 100) Scylla; Thanatos 403 at
  (29, 138) Daemongate. None of the nine is a kind-10 item anywhere. TREASURE.DBS: Thanatos is in table 73 (chance
  100); no MONSTERS.DBS group has table 73 (+0x9C), the hoard that rolls it not traced. Gorgon (8) and the other
  tablets are in no table.
- Moongates: action 11 Moongate Crystal 783 (kept) then action 106 on each monolith: MidKnight (16, 23) → Nerukzan
  (140, 72) → Zephyr (153, 61) → Royal Aviary (4, 152) → MidKnight; Dominion Exemplar (169, 119) ↔ Raven Wildes
  (10, 126); Great Hall of Samhain (125, 143) ↔ Ramparts of Moravia (38/40, 166); Astral Plane (134, 177) →
  Dominion Exemplar with no crystal test.
- Astral Plane: chest lock (126, 169) level 12; one-shot fight with group 89 (Earth Titan) at (128, 169).
- Dragon Cauldrons, Donjon of the Mandarin: the four cells (77, 158), (79, 158), (77, 160), (79, 160) run identical
  events; each has a kind-0x16 record tagged 49, 50, 52, 51; action 91 compares with the record at (78, 158), whose
  tag action 90 at (78, 157) rolls in 49..52. So the right cauldron is random. Each cauldron's kind-11 (LOOK) record
  runs the same compare and, when equal, text 8220 (a character senses the pearl may lie there): the hint.
- Bahomet set fights: 6th Coil group 141 (Medusa); Megalith Spire Methuselah and group 158 (Naga Imperial Guard).
- Desolation of Gideon: no lock record and no action-11 event.

## Ledger (marker → outcome)

| Marker (file:line before edits) | Outcome | Reason |
| --- | --- | --- |
| npcs.md:15 Egos refuse with other NPCs | corrected | only the three flag-14 NPCs block an Ego |
| npcs.md:37 Krellspar high DEV | corrected | the gate is the asker's FEL ≥ 50 |
| npcs.md:56 wiki's extra recruits | corrected | Parasmus, Xerxes join; no Hathor Sogg or ghoul NPC; Pierre, Nefarge not joinable |
| npcs.md (no marker) who leaves where | added | home table from NPCDAT +0x5A |
| npcs.md:61 "said to" (bones NPCs) | open, reworded | guide's wording, attributed |
| npcs.md:144 Codex Troll no destination | confirmed | home 0; where he is met again stays `[?]` |
| npcs.md (no marker) recruit conditions | added | Gorlo, Coffergus, Raghilda, Philchit, Dahlia, Renfeeld, Lilith, Morraha, Elias |
| world.md:15 level column guess | open | data could answer (encounter tables), not done |
| world.md:59 Mandarin gives crystal | confirmed | NPC36 TabernacleQuest |
| world.md:88 Thanatos | partly | used at the Daemongate; table 73, which hoard not traced (data could answer) |
| world.md:89 Gorgon | open | socket known; not placed, in no treasure table (data could answer: scripts/events) |
| world.md:126 unassigned maps | open | data doesn't group areas into regions |
| astral-plane.md:10 check 3.0 | confirmed | wish, monolith, Titan, chest level |
| astral-plane.md:23 Djinn's name | confirmed | AGDULHANISH |
| bahomet.md:9 kill outright | open | data could answer (monster abilities), not done |
| bahomet.md:27 Talenton text | confirmed (lore only) | socket queues nothing else |
| bahomet.md:67 Snakeskin Pouch | corrected | a container, no use |
| bahomet.md:91 Medusae, Gorgon'Ra, Parasmus | confirmed | set fights; Methuselah Egg summons Parasmus |
| blackspike.md:11 check 3.0 | replaced | spot checks listed |
| blackspike.md:16 SpiderClimb | partly | casts SpiderScale 7; climb roll not traced |
| blackspike.md:66 dark squares | open | needs play |
| blackspike.md:83 Milk and Jelly Beans joke | corrected | a real mini-quest, 1,000 exp |
| blackspike.md:95 nine hints, eight chests | confirmed | Thanatos goes to the Daemongate |
| briarpatch.md:9 numbers may differ | replaced | Rosy's rule checked |
| briarpatch.md:35 win condition | partly | sockets known; the result needs play |
| crowl.md:11 random stock | reworded | stock rolled at run time |
| crowl.md:48 Xenoform Passcard | confirmed | vault key, Alien Barracks |
| crowl.md:60 Eldritch | corrected | Eliki school for the whole party |
| eerie-wastes.md:9 may differ | replaced | skull checked |
| eerie-wastes.md:13 skull use | confirmed | Temple of Hathor-Sogg lift; can't-return stays `[?]` |
| eerie-wastes.md:16 map thin | confirmed | two text events only |
| fertile-crescent.md:11 connections | open | map links not read by our tools |
| fertile-crescent.md:42 Q'orl | corrected | he moves to the Astral Plane |
| fertile-crescent.md:47 Feather | corrected | Serpent Bane, one charge |
| fertile-crescent.md:75 no sleep | open | needs play |
| fertile-crescent.md:83 side with druids | corrected | no such option; Burnoose trade only |
| fertile-crescent.md:94 Deathstone crash | open | needs a live test |
| gideon.md:16 Skull Gate | partly | no lock or item event; a lever needs play |
| gideon.md:14 (no marker) Krellspar DEV | corrected | FEL 50 |
| gideon.md:103 Sprout effect on Knossos | open | needs play |
| gideon.md:9 how to reach Gideon | open | map links not decoded |
| harradan.md:9 level range | open | data could answer (encounter tables), not done |
| harradan.md:26 Elias bug | corrected | returns on a timer and roams; Shrike removes him for good |
| kublai-axis.md:13 check 3.0 | replaced | spot checks listed |
| kublai-axis.md:98 WIP map | open | needs play |
| kublai-axis.md:113 cauldron | corrected | random each time; LOOK gives the hint |
| kublai-axis.md:130 clock hint | open | dialogue only |
| nerukruel.md:9 level | open | data could answer (encounter tables), not done |
