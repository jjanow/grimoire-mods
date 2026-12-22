# Wiki checks, lane world2 (s68): quests, puzzles, walkthrough and eleven region pages

Static checks against build 3.0.0.0-R and its data pack (no game run). Helpers: `tools/re/world2_dump.py`
(decoded pack entries to a scratch folder) and `tools/re/world2_map.py` (GLOBAL.MAP event walker: `ev`, `cell`,
`tag`, `area`, `links`, `text`, `grep`).

## How the map's events read (adds to docs/re/scene-script.md)

- **Action numbers = LOGFLAGS.TXT order.** `LOGFLAGS.TXT` (TXT entry) documents each event action as `@NAME`
  plus D1..D3 lines; action n is the n-th `@` entry (1 TEXTMSG, 2 ENCOUNTER, 45 PASSWORD, 50 NARRATIVE, 53
  MULTICHOICE, 58 ENDGAME, 59 CACHECHEK, 60 CACHEROB, 61 MEET, 76 CLEARNPCENC, 89 SUMMONNPC, 117 MODIFYNPC ...).
  This matches every action decoded in scene-script.md. D1 = word +3, D2 = byte +5, D3 = byte +6.
- **Byte packs** (MOVEXY and the like): x = low byte, y = high byte (37002 = (138, 144)).
- **Cell specials** (cell +0xB, docs/re/crashes.md): entry 0x100 + special of the 12-byte table at map +0x279C;
  flags +0, destination x +3, y +4 (special 120 = (18, 132), as crashes.md found in play).
- **PASSWORD (action 45, case 0x2C of 0x57C620 → 0x577310(D1, D2)):** D1, if set, is shown as a text panel (the
  question); the typed word is compared with each comma-separated field of string D2 of a MASTER.TXT list (the
  code's list number 0x2B, field separator ','; that 0x2B is `@PASSWORDS` is inferred from the matches below,
  the code's list numbering was not traced `[?]`); a match queues tag D3, otherwise D3 + 1. The list is `@PASSWORDS`
  (29 entries): its indices match every door whose answer the guides give (Expedition 1, Cenotaph 2, Catacombs 5,
  Waterport 6, Axis Gaol 7 and 8, sphinxes 9..12, 15, 16, Celestian 13, Upper Pyramid 14, Oblivion 17..19,
  Acme 21, Daemongate 22). So the alternatives in an entry are all accepted.
- **MULTICHOICE (action 53):** `@MULTICHOICE` entries are title, options, and for button puzzles a digit string:
  the option numbers (1-based) in the right order. Checked against five answers the guides give (Seven Virtues,
  Nautilus mosaic, Vanguard vault, both Owl chests, the Phoenix Cage = Samhain Underworld skull door).
- **Caches (CACHECHEK 59, CACHEROB 60; 0x57C620 cases 0x3A, 0x3B; 0x5E9350):** the world's cache table (world
  +0x236, 0xE bytes per cache, item word +0xB & 0xFFF, bit 12 = taken) is built at 0x56B0B3.. from `CHKPOINT.DBS`
  (0xFCBD bytes held at world +0x232): checkpoint k's record at k × 0x111, its cache item the word at +0x10D. So
  a cache number is an area number. Non-empty caches: 26 Vault of the Exemplar Lachesis, 30 Barrow Arbor Atropos,
  43 Saltwyrm Caves Scylla, 56 Throne of the Skald Maestro Pipes Majestyk, 60 Megalith Spire Gorgon, 67 Cathedral
  Vault Megaera, 80 Shrine of the Psychopomp Arachne, 87 Domain of Grendel Nemesis, 113 Daemongate Thanatos (no
  CACHEROB event reads 113).
- **Hoards (HOARD 46):** D2 = `TREASURE.DBS` table (docs/re/items.md). Table 73 "Daemongate Safekeep" holds
  Thanatos (100 %): HOARD at Oblivion (23, 126), tag 66.
- **Items on the floor** are kind-10 records: D1 item, D2 count, tag = the event tag that loads them (LOADITEM).
- **Other event kinds.** Records of kinds 11, 13, 16, 17, 20 and 23 carry the same action byte (+2) as kind 9:
  e.g. kind 11 mostly TEXTMSG + LOADITEM pairs, kind 20 GETITEM (the Key of the Ancients at the Wilderness start
  (1, 17)). What triggers each kind is not traced `[?]`. Kinds 1..5 are wall/cell features (byte +2 a feature
  number, not an action). All negative checks below were rerun over these kinds.

## Ledger

| File:line (before edits) | Outcome | Reason |
| --- | --- | --- |
| puzzles.md:12 | confirmed | all typed answers and combination codes match `@PASSWORDS` / `@MULTICHOICE` and their doors |
| puzzles.md:41 | corrected | event traps go off at the first PICK LOCK before the puzzle (skills.md, 0x591FA0); not a rare misfire |
| puzzles.md:106 | still open | strikes = max(1, level/3) (skills.md); the stars drawn need play |
| puzzles.md:203 | corrected | V2.0 words found: ATMA VIDYA, ZURGGOTH (+ VERMIS MYSTERIIS), CUCARACHA; ZORB, SWOLE SUPREME added |
| puzzles.md:232 | corrected | Pendulum Hall USEITEMs take items 1..8 only; Thanatos (403) is used at Daemongate (29, 138) |
| puzzles.md:245 | corrected | Thanatos: hoard table 73 at Oblivion (23, 126) |
| puzzles.md:246 | corrected | Gorgon: cache 60, CACHEROB at (89, 86), serpent-nest MULTICHOICE 9 at (88, 86) |
| puzzles.md:288 | corrected | kind-10 lines 924 at Hall of Commerce (7, 45), Crow's Nest L2 (15, 42), Loch Titan (74, 51), Sargasso (94, 47); hook 928 Sargasso (105, 39) |
| quests.md:12 | confirmed | spot checks: tablet caches, NPC07.CS potion, `@MINIQUEST` events |
| quests.md:39 | corrected | Gorgon and Thanatos places as above |
| quests.md:88 | confirmed | NPC07.CS: herbs 28/33/39 + Neutral Medium 749 → Stone-To-Flesh 77, 1,200 gold barter, free after the broach |
| quests.md:109 | corrected | MINIQUEST 10 at Daemongate (30, 137): Demonhead Coin 706 then Crown of Gorgon 539, 10,000 exp |
| quests.md:(table) | corrected | quilt cover 1,000 not 100 (MINIQUEST at (33, 131)); four missing mini-quests added |
| quests.md:115 | partly confirmed | milk/jelly beans = NPC50.CS mini-quest; Boondoggle per npcs.md; rest still open (play) |
| walkthrough.md:9 | kept | a policy sentence (marks guesses), not a claim |
| walkthrough.md:40 | still open | no sequence gate in the map (only keys, passwords, events); fit to party strength needs play |
| walkthrough.md:57 | corrected | endings traced from the ENDGAME events (below); which is the "true" one needs play |
| oblivion.md:10 | confirmed | ways in/out traced (below) |
| oblivion.md:16 | corrected | second way in: the Entity (NPC55.CS) teleports to (31, 127) too |
| oblivion.md:23 | corrected | Daemongate (24, 132): USEITEM 711 Pearl of Evil (kind-10 at (29, 126)) → CRUMBLECGX of the west gate; (23, 132) step-on MOVEXY → (22, 128); faces → Daemongate with Thanatos |
| lochs.md:9 | still open | no special or move event into Loch Lalain except MOVEXY from the Intrepid (boarded by MOVESCENE from the loch); a walk analysis was not reliable (water, area-0 cells) |
| lochs.md:37 | corrected | Boondoggle: script joins, data refuses (npcs.md B25 row), `boondoggle_joins` |
| lochs.md:48 | corrected | NPC29.CS: Shellhorn Salepsis given when friendly, crab restored and Nick healed (globals) |
| lochs.md:84 | corrected | NPC61.CS: ANASHSANSAR = ConditionMax Food, Vitality, Magic; no STR (also puzzles.md Djinn list) |
| midknight.md:9 | confirmed | exits (specials 205/206, 209/210, 229/230), Mistral, sword, library |
| midknight.md:78 | confirmed | NPC48.CS `OnSubject_ELDRITCH` → SecretPage once |
| midknight.md:88 | confirmed | text 501 (prop sword); item 217 Caliburnus at Samhain Mausoleum (137, 141) |
| midknight.md:105 | corrected | LACHESIS = tablet 1 (cache 26); not in `@PASSWORDS` |
| midknight.md:128 | confirmed | Sky Barge library is TEXTMSG 109 only; no skill-test event in the area |
| moravia.md:12 | confirmed | links and the two gates below |
| moravia.md:18 | corrected | Ramparts (38, 166): USEITEM Moongate Crystal 783 → MOONGATE, no orb check; Great Hall (125, 143) checks five CGX states first |
| moravia.md:26 | confirmed | (50, 166) USEITEM Moravia Key 676 → GATERAISE; the key lies in Crowl Prison (179, 152) |
| nerukzan.md:9 | still open | no level per area in the data; links added |
| nerukzan.md:26 | confirmed | (112, 175) USEITEM Skull 675 → platform (text 1602); no `@NPCS` Hathor-Sogg; bones shelf holds item 213 |
| nerukzan.md:51 | kept open | the guide's own unfinished map labels, not a game question |
| nerukzan.md:61 | corrected | step (117, 30) raises gate (117, 29); behind: ORACLE (117, 28) 254 charges, two SUPERMIX chests |
| raven-wildes.md:12 | confirmed | MOONGATE pair (10, 126) ↔ Dominion (169, 119); Moravia corridor (19, 123) ↔ (50, 164) behind the key gate; Tabernacle specials 119/120; scripts asking for Pipes |
| royal-aviary.md:11 | confirmed | specials 87/88, 127..130, 175/176, 21; PASSWORD 13 at (17, 154); cache 67 |
| royal-aviary.md:109 | still open | Level III fully joined with doors open; Level IV via special 50/51 (144, 160); which door stopped the author needs play |
| samhain.md:9 | confirmed | specials 143/144, 246..249, 147/148; MULTICHOICE 3 and 19 |
| samhain.md:20 | still open | a wall-walk of the Gorge was inconclusive (water, pits, stepping stones) |
| samhain.md:122 | confirmed | no Alonzo in `@NPCS`; only item records |
| skulheim.md:11 | confirmed | specials 158..161, 169/170, 217/220, 225/226; cache 80 |
| skulheim.md:77 | confirmed | Skull Belfry (24, 51) SETGLOBAL 36 SIGNALED_KING; read only by NPC38.CS (a remark) |
| skulheim.md:138 | still open | NPC44.CS has no combat-order code; initiative not traced |
| skull-wilderness.md:11 | confirmed | specials 172/171, 226/225, 200/199; MOVEXY (132, 65) ↔ Farulosonoth (101, 101) |
| skull-wilderness.md:(cauldron) | corrected | (51, 36) ADDSKILL skill 1 Alchemistry, 2D6, one-shot |
| skull-wilderness.md:71 | confirmed | Necropolix special 198 → Cankerstone (48, 34) (USEITEM 702 there) |
| waterport.md:9 | still open | no level per area |
| waterport.md:59 | still open | only gate event = entrance (25, 25) VERIFYEQUIP 142, 369, 681; one SUPERMIX chest (22, 28), lock 7; which gate the guide meant needs play |
| waterport.md:109 | corrected | Saltwyrm (66, 47) VERIFYEQUIP 378 Deep One Totem skips the ambush (also puzzles.md "hardest puzzles") |

## Traces behind the corrections

- **V2.0 doors.** Hedgemaze of Gideon (16, 144): knocker texts 9421/9422, PASSWORD 25 ATMA VIDYA → MOVEXY (138, 144)
  into the Theosophy Lodge; the word is QUESTLOG 9802 at the Tomb of Doom (42, 162). Raven Wildes (5, 132):
  VERIFYTIME 3 (midnight), PASSWORD 26 ZURGGOTH → MOVEXY (89, 161) Accursed Church; the runes are QUESTLOG 9804 in
  the Necropolix (58, 35). Evil Undercroft (81, 160): "name of the wyrm" (9363), PASSWORD 28 VERMIS MYSTERIIS →
  GATERAISE. Tattletale Circus (107, 132): PASSWORD 27 CUCARACHA, given in journal text 9992 (Khan Raji, NPC37.CS).
  Vault of Terror (81, 166): PASSWORD 20 ZORB (shouted in text 8230, (77, 175)). Mass Gainers Spa (38, 160):
  PASSWORD 29 SWOLE SUPREME. Sanctuary terminals: PASSWORD 24 ABEND (skeleton text 1680, (154, 146)).
- **Oblivion and Daemongate.** Entry by script Teleport to (31, 127): NPC38.CS (Ahriman, after
  `cGLOBAL_SAVED_BALDERDASH`) and NPC55.CS (the Entity, after it gave the party its Bling Ring (`Flag_Gave_Bling_Ring`
  is set where the script hands item 799 over), greeting counter 8, not in area 189). East side
  (from (31, 127)) and west side are not walk-connected (wall walk, doors open). Daemongate (23, 132) step-on, one-shot:
  MOVEXY (22, 128) (text 7410). Faces (20, 126), (26, 126), (19, 135): PASSWORD 17..19, counter compare, then
  VERIFYITEM 403 → MOVEXY (23, 132). N-Space Grid falls (tag 52) → Daemongate (29, 132) (PASSWORD 22). Window
  (29, 138): USEITEM 403 → texts 7480..7500, SETGLOBAL 15 ESCAPED_DEMON_DIMENSION, MOVEXY (117, 104) N-Space; the
  same cell's chain (30, 137) is the demon-horde mini-quest (USEITEM 706, then 539). Bed (33, 131): MINIQUEST 8,
  1,000 exp. Orb (35, 127): GODIMDOOR (back to the buffered dimension door).
- **Endings.** ENDGAME events: Mountain Plateau (64, 130) ending 1 (VERIFYITEM 381 Havoc Seed), Moon Abyss
  (176, 93) ending 2 (USEITEM 396 Eldritch Puzzle Box, COMBOLOCK 13, MULTICHOICE 12 crate, VERIFYITEM 381), Spring of
  EverLife (167, 131) ending 4 (VERIFYITEM 381), Endworld Cabin (146, 126) ending 6 (MULTICHOICE 29 hourglass up;
  down → MOVEXY (176, 173) Periwinkle Hostel); scripts NPC53/NPC54.CS `EndTheGame(3)` after the Havoc Seed (25,000
  gold). Havoc Seed: kind-10 item 381 at Haunted Wastes (143, 166), loaded by the dig event there. Clock of Fate at
  Cromlech of the Clock (41, 132): touching runs the tag held by the cell's controller (kind 22, 49..). State 50
  (set by the magic window (44, 129): VERIFYEQUIP 186 Chromatic Visor, MULTICHOICE 11 option 3 EMERGENCY LOCKDOWN →
  INCCTRLID (41, 132)): USEITEM 256 Pipes Majestyk → SETGLOBAL 50 REWOUND_THE_CLOCK, 9,000 exp, state 51. State 51:
  USEITEM 381 → CRUMBLECGX, SETGLOBAL 1 DESTROYED_CLOCK (texts 7138..7145). Zorb Key 553 (from the well, (81, 166))
  opens gate (84, 172) → special 22 at (82, 172) into the Cromlech. Cromlech links: specials 82/83, 115/116,
  150/151, 152/153, 22 (Vault of Terror, one way), 84. No ending 5 event or script call was found.
- **Mini-quests.** `@MINIQUEST` 1..10 and MINIQUEST events (D1 exp, D2 index): crab (38, 176) 1,000; Sky Barge
  (134, 6) 1,000; milk and jelly beans NPC50.CS 1,000; coast (70, 78) 2,000; rare fish (131, 59), (162, 116),
  (22, 139) 1,000; light switch (38, 44) 1,000; Eye (161, 107) 3,000; quilt (33, 131) 1,000; golden armour NPC11.CS
  1,000; demon horde (30, 137) 10,000.
- **Moongate network** (MOONGATE events, D1 byte pack): Gardens (16, 23) → Nerukzan (140, 72) → Zephyr Isles
  (153, 61) → Royal Aviary Park (4, 152) → Gardens; Dominion Exemplar (169, 119) ↔ Raven Wildes (10, 126); Great
  Hall of Samhain (125, 143) ↔ Ramparts (38, 166); Astral Plane (134, 177) → Dominion Exemplar.
- **Aurora:** not in any cache, hoard table or kind-10 item record; the guide's claim of a drop from Knorlos Knossos (NPC49)
  was left as it stands `[?]` (NPC carried items not searched).
