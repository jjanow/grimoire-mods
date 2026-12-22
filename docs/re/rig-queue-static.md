# Rig queue, settled from data and code (s70, lane static, item 2.58)

The guide's rig-check rows (`guide/checks/*.md`) that the data or the exe could answer without a game run. This
file holds the engine facts those answers rest on (addresses in build 3.0.0.0-R) and, per region, a line per row
settled. Record layout and the act switch: scene-script.md (action n = case n − 1 of 0x57C620; the jump table at
0x58498C). Nothing here was seen on the rig.

## What runs a map record (callers of 0x584E80(cell, tag, kind, value))

| Kind | Runs when | Where |
| --- | --- | --- |
| 9 | tag 33 after every step onto the cell (0x58ADE0 at 0x58AE54, also 0x5A3E70 at 0x5A40DF); any tag that another record queues (`{tag, 9}` through 0x5B3C00); the tag of a clicked object (below) | |
| 1..4, 5 | a click on an object: slot 0 = the floor object (kind 5) of the party's own cell, slot 1 = the wall object (kind facing + 1) on the side the party faces (slots filled at 0x58A0A0..0x58A5E9: record +7 & 0x7F is the slot's tag). 0x59A110 runs {that kind, tag} (the object's own record, e.g. BUTTONWALL, FOUNTAIN, CHEST) and then {9, tag} on the party's cell | 0x59A185, 0x59A19B |
| 11 | LOOK with empty hands, by the chosen character (capability 1); nothing found: "nothing" message | 0x590A80 at 0x590C91 |
| 13 | a held item used on the cell, tag passed in (0x58F4A0) `[?]` which screen action | 0x58F4D2 |
| 16 | tag 33 when a REST on the cell ends: by time, by a key, or after a wandering fight that the party survives (not when a timer of kind 23 cut it short) | 0x5883A0 at 0x58887C |
| 17 | USEITEM with the wrong item on the pointer: `{17, D3}` | 0x57E396 |
| 20 | tag 33 at every entry into the game (new game, load) on the party's cell | 0x5A3E70 at 0x5A4085 |
| 23 | tag 33 on the cell of an EVENT timer when it runs out | 0x5A0E20 at 0x5A0F11 (during REST: the rest stops, then 0x5883A0 at 0x588833) |

**EVENT (68, case 0x57E913)** starts a timer: clock object +0x20 + 4i (ten slots; 0x4967E0) = D1, cell = the
party's cell (D2/D3, "X, Y of link" in LOGFLAGS, are not read). Each clock tick (0x496920: 6 ticks × 10 × 24 hours;
one tick per step or action, 0x5A0E20 on screen +0x2E5) counts the slots down (0x496850); at 0 the kind-23
records of that cell run.

## Actions decoded for the guide

- **USEITEM (11, 0x57E37A):** right item on the pointer → 0x56D700(D2), then tag D3 queued, returns 1. D2 0 = keep
  the item; 1 = one off the stack's quantity (gone at 0, 0x53F540); 2 = one charge off: an item with 0 charges
  loses nothing (0x56D700 returns early) and the event still runs; at 0 charges an item whose definition has word
  +0 bit 6 is used up. The Key Of The Exemplar (item 73) has charges 0..0, no bit 6, and all five seals that take
  it ((174, 8), (63, 51), (36, 69), (124, 98), (171, 106)) use D2 = 2: **the key is never used up**.
- **FOUNTAIN (27, 0x57E4D7):** the player picks the drinker (0x56C550(0x13)); capability 2 must pass; then
  0x576EF0(character, D1 flags, D2, D3 word). **MAGICPOOL (103, 0x58321F):** the same routine for every party
  member in the party (no word). 0x576EF0: for each of the 15 `@WATEREFX` bits, m = D2 d6 (0x569CD0(D2, 6), rolled
  per bit) and 0x5F17E0 changes conditions by ±m: 0 +HP, 1 +Vitality, 2 +Magic, 3..5 the same negative; 6 cures
  mind = −m Insane, Charm, Fear, Confusion, Silence, Berserk; 7 holy purify = +m Spirit, −m Poison, Blindness,
  Paralysis, Petrification, Curse, Disease, Lycanthropy; 8 cures light = −m Nausea, Blindness, Irritation;
  9 −m Poison; 10 +m Disease; 11 +m Morphed; 12 +m Poison; 13 +m Paralysis; 14 +m Petrification. All 48 fountain
  and 16 pool records are repeatable (none one-shot); every pool is a kind-9 tag-33 record (step in).
  0x576EF0 is thiscall, `ret 0x10`, with an SEH prologue. **game-fixes `fountain_fill` (s106, 2.119, on):** water
  whose flags hold only helpful bits (0, 1, 2, 6, 7, 8, 9) and at least one of them is drunk again with word 0
  until the drinker's 32 conditions stop changing (at most 1000 times), then once more with flags 0 and the
  record's word for the message: one drink fills up. Water with any harmful bit (3..5, 10..14) acts as before.
  Rig :106: WARP 16 14 (the Shrine Subterranea pool: cures mind, holy purify, cures poison, 2d6), every
  character's Poison (condition 17) set to 90; one step off and back on left all eight at 0. The Vault of the
  Exemplar fountain (WARP 176 5, turn right, click it, then a portrait): Spirit 1 went to 100 (its maximum, so the
  fill stops at the cap), Magic 1 to 4/4, Poison 90 to 0 in one drink; with `fountain_fill=false` the same drink
  gave Spirit 30. The message box stayed blank both ways at this fountain.
- **BUTTONWALL (48, 0x57DDE0):** works on the party's cell and facing only (D1, D2 not read): finds the wall object
  on the faced side (0x40833C), threads it (0x4049E9 with D3), clears that record's +1 and zeroes the cell's side
  picture: **the wall the button is on vanishes**, opening the way to the neighbour on that side.
- **Random numbers:** 0x496450(n) = 1..n (0 for n < 1); 0x4FDFA0 = 0x496450(100).
- **HOARD (46) chances:** TREASURE.DBS rolls (0x4FD180) keep item i when random(1..100) < chance i: a chance of
  101 or more is certain (100 is 99 %), up to the table's number of picks (byte +0, max 20).
- **BRUTEFORCE (87, case 0x56):** opens the FORCE OPEN window 0x573ED0 with difficulty D2 × 8: the player picks up
  to two characters (capability 6); each push (up to three per window) sums random(strike force) of both (strike
  force = Strength × current Vitality / 100, clamped 10..200, combat.md) and costs each 10 Vitality; success when
  the sum beats twice the difficulty. A failed attempt can jam the window (no more pushes then). Success queues D3;
  leaving without it queues D3 + 1 and the record stays, so **the feat can be tried again** later.
- **ASCENT / DESCENT (72/73, 113/114; 0x578820):** every party member climbs (capability 0x19 for each, or the
  climb is refused); any member's failure fails the climb (score per wiki-checks-followup.md). A fall (0x586400):
  **every party member** takes D3 d6, each rolled apart, unless they make a save 0x5F0F10(1, 100, FF): random(1..
  System resistance + FF) ≥ 100, FF = Feather Fall (party effect 4); the damage is also cut by FF percent. A
  successful climb lowers the record's difficulty by one (record +5 = D2 − 1) and the first one gives D2 × 25 ×
  living members experience `[?]` (0x576A30 not read).
- **Saves (0x5F0F10(resistance, mark, bonus)):** resistance value ≥ 240 always saves; else saved when random(1..
  resistance + bonus) ≥ mark.
- **EXESKILCHEK (8, case 7) / ATTRIBTEST (55, case 0x36):** the player picks the character (0x56C550(0x13)), who
  becomes the focus PC (screen +0x2A6); capability 6. EXESKILCHEK passes when random(1..skill) ≥ D1 high byte
  (0x5F1150): skill 0 always fails; chance = (skill − mark + 1) / skill. The act returns 1 only on a pass, so a one-shot check stays after a
  failure and can be tried again. Pass → D3, fail → D2.
- **SVSSUBCND (54, case 0x35):** record byte +1 = 0: the player picks the character; otherwise the last focus PC. A
  failed save (0x5F0F10(D2 resistance, D3)) takes (D1 high byte) d6 off condition D1 low byte.
- **ADDSKILL (82) / MODIFYATT (83):** byte +1 = 0: the player picks the character, else the focus PC. ADDSKILL:
  skill D2 + D3 d6 (1 if D3 = 0), only while below the limit D1 (0 = 100) and capped there (0x5790B0).
- **CHKPTTHIEF (104, 0x5F7400):** true when any party member carries, or the party's shared items hold, an item
  marked as taken in area D1 (item flags bits 8..9 = 1 and low byte = the area).
- **EXTORTION (121, case 0x78):** price = 5,000 if the party has less, else 70 % of its gold + random(20 %). A
  three-way prompt (0x5DDFB0, `@GUI`-like texts 0x69, 0x6C, 0x6D) asks; agreeing with too little gold or refusing
  runs D3, paying takes the price (not all the gold) and runs D2.

## Rows settled, by file

Each settled row's Status in `guide/checks/<file>.md` carries its one-line evidence ("answered (s70 static): ...");
the answer itself is in the guide page with `[d]`. Extra facts used there:

- **Click slots need a picture:** a wall or floor object is clickable only while its picture's byte +9 (facing
  mask) is non-zero and the cell's picture byte for that layer is set (0x58A0A0..): a plain wall (picture 3) is not
  clickable, which is why many niches appear only after an ALTERCGX. Picture entry (map +0x279C + 12 p): +0 flags,
  **+6 data value** (what EXECGXSTATE adds to its tag, 0x57C620 case 6), **+7 next picture** (what CGXTHREAD steps
  to, 0x570EB0). The common dial is pictures 65 → 66 → 67 → 68 → 65 = values 0, 1, 2, 3; the switch pair 62/63 =
  values 0/1; the crystal sphere 90/91 = dark/lit (values 0/1, the Fluoroscopy texts).
- **Floors:** cell byte +5 is the floor; its picture flags give the terrain (0x5199F0): no floor = 0, flag 8 =
  water (2), flag 0x10 = lava (3), else land (1). Entering a cell (0x586CB0): its special first (flags 0x10 move at
  once; 4 move with facing; 8 a pit: unless the cell's floor object has a non-zero data value, fall to the
  special's destination and take special +5 d6 each, 0x586700 / 0x586400); then the terrain: **no floor** = the
  fall animation 0x586AA0 and every living member's hit points set to 0 (0x570170 → 0x5F00C0(1)); **lava** without
  Fire Walking (party effect 5) = per member a Fire save (resistance 9, 0x5F0F10(9, 100, ...)) or picture +9 d6
  damage (0x586170); **water** without a boat or Water Walking (effect 6) = vitality loss eased by Swimming, and a
  member asleep or at 0 vitality drowns. ALTERCGX / CGXTHREAD on layer 6 change the floor byte (layer 5 is the
  floor object byte +4).
  **Rig (s70 r2):** the no-floor rule holds: a step from (167, 96) east into (168, 96) (Path of the Elders, floor 0)
  ended the game, "YOU PLUNGED TO YOUR DEATH", every member's hit points (+0x4B, 540..575 before) at 0, with
  SUPACHEETA and ZEUS on. Lava: in the Mystic Forge's north room (floor 0x54) every member lost 25..30 a step;
  Firewalkers worn (feet slot, not used) did not stop it (K17). A WARP does not refill the click slots: step onto
  the cell for wall objects to answer a click.
- **Resistances** are counted from 1 in code (1 System ... 9 Fire, 10 Cold), one more than the `@RESISTANCES`
  line index.
- **SARCOPHAGUS (109):** DISMISS FOREVER (0x595B70) of a created character copies the record into a free slot and
  writes it into the first free SARCOPHAGUS record (0x57A620; the map has eight, all at the Shrine of the Raptor,
  (19..21, 0..2)); with none free the character is not kept. A click on a filled one (D1 = slot + 1) runs
  0x57A7C0 and empties it. Joined NPCs go through 0x5DBC30 (home) instead.
- **Raise Dead (spell 187) → 0x5BF290:** with a dead party member it raises that member; otherwise it takes the held
  item (or one picked from the item bar): an item of class '8' (Ancient Bones) names a monster group (+0xC) whose
  record +0xA4 is the NPC; a test 0x5F1260(3, item +0x1A, power × 14) decides; failure keeps the bones; success
  uses them up, sets the NPC alive (and awake if bit 8), area = here, and opens the meeting. This is how Mistral,
  Xerxes, Paladar, Medea and the Codex Troll are raised.
- **VENDOR (77, 0x572F70):** a token is an identified item of class ';' (Vending Token 79; Acme Slugs 797 too, but
  slugs carry word +0 bit 12 and are refused, and lost, unless random(1..100) ≤ 50 (+0x1A)); its quantity is
  added to the credit (max 126). Price of item i = TREASURE.DBS table D2 byte +0x51 + i (0x4FD4A0); D1 bit i =
  in stock; a bought item leaves the stock.
- **EVENT** timers count clock steps (one per step or action, one per minute of rest).

## Codex Troll's home after dismissal (2.57, s70 look)

Searched for a place that names him: NPC59.CS (header "CODEX TROLL", no place constants), his 34 lines in
NPC059.TXT (no place; on parting he speaks of going back to a prison and of wishing to travel instead), NPCDAT 59 (area, second area and home all 0), the bones item 840 (only the Dominion Caverns, (154, 115)),
and every map record and script (none names NPC 59 or group 98 apart from the bones). No home, first-meeting place
or area for him exists in the data besides the cave where his bones lie. Recommendation: keep the Dominion Caverns
(game-fixes `npcs.rs`, 2.57); no code change.
- **Area marks on items (CHKPTTHIEF):** 0x5711B0 writes the current area (game +0xA387) into a copy's flag low
  byte and 1 into bits 8..9; it is called (through 0x5713C0) for hoard items (0x571D50), 0x571F00, vending
  purchases (0x572F70) and fight loot (0x5C4FF0), and also for floor items: the floor button
  (0x599E90, at 0x59A067) and LOADITEM (0x5719F0, at 0x571BB1) (s103, item-marks.md "The floor keeps the flags").
- **Party moves onto floorless cells:** the forward move calls the passability check 0x519700 with flags 0
  (0x589F1E, 0x589FFC), so the land-only test (flag bit 1) does not apply to the party; the death on entering a
  floorless cell (0x586CB0) is therefore reachable. Not yet seen on the rig.
- **Workshop stations (SETCRAFT 122):** D1 per bench cell: forges 1, hearths 2, shrines 3, alchemy benches and
  cauldrons 4.
