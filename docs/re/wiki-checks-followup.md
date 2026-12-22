# Wiki checks, lane followup (s68): twelve markers the first four lanes left open

Static checks against build 3.0.0.0-R and its data pack (no game run). Helper: `tools/re/followup_enc.py`
(random-encounter monsters and their levels per area or per wiki region).

## Random encounters by area (0x587D30, 0x58CE90)

- The wandering-monster roll 0x587D30(cell): zone z = map cell byte +7 (map +0x3FA3 + cell × 12; cells of 12 bytes
  at +0x3F9C); world +0x4F1 (0x71D bytes, saved with the game) maps z to a table t at +0x1D + z × 7; t = 0 means
  no encounters. A new game fills it with t = z (loop at 0x58CE90). The tables are world +0x1EA = resource
  (0x12, 1) = `RANDENC.DBS` (4 080 bytes, 16 per table): monster groups at +0..+3 and +4..+7, d100 thresholds at
  +8..+11 and +12..+15, one half by day and one by night (0x496B70 picks the half). The loop keeps the last slot
  whose threshold is ≥ the roll, so a slot with threshold 0, or not above every later slot's, is never rolled.
  Groups flagged water (MONSTERS.DBS +0x98 bit 6) only come while the party is in water.
- A group is a `MONSTERS.DBS` record (0xAA bytes, names `@MONSTERS` in the same order); its level range is the
  (min, max) short pair at +0x2A/+0x2C (pair 9 of the +6 + 4k list in npcs.md). Check: the Wildes of Bahomet table
  gives exactly the guide's enemy list there (Flesh Grubs, Toxic Amoeba, Glowmoth, Blood Leech, Monarch Nettle,
  Marshlight), and its placed ENCOUNTER is group 225 Trog Warrior, the guide's ambush.
- Placed fights: map event actions 2 (ENCOUNTER) and 61 (prepare a fight), group = byte +3.
- These are monster levels, not a recommended party level. Region-wide spans are mostly 1..12 because weak
  plants and insects turn up nearly everywhere, so world.md's "Roughly" column was left as it is.

## Destiny at creation (0x550790)

0x550790 (thiscall, called once from creation 0x4EB450 at 0x4EB754): copies the race's ten attributes (GPC race
record +2 + i) into the character (+0x199 + 4i), then sets Destiny (+0x1C1) to 10 and adds 10 when race +0x2A
is 5 (Feyfolk), 8 (Drake) or 12 (Durendil). The NPC join (0x5E5DC4) uses 20 only for races 8 and 12, so a
Feyfolk NPC would get 10.

## Review-screen CHANGE PROFESSION (0x4F5761)

The review screen builds the button at panel +0x19D and calls its vtable +0x100 with 1 (the same call that
greys CHANGE PORTRAIT +0x199 for NPCs, seen greyed on the s46 rig) when the character is an NPC (+0x18 bits
4..5 = 3) or its level (+0x2E) is 3 or less (0x4F5767..0x4F57AE). The click handler at 0x4F78EF only fires for
a live button. So NPCs can't change class on either route, and the level-4 gate is this same test.

## Vending machines (0x572F70, from 0x580D86)

Using an identified item of type ';' (definition byte +7, item flags bit 25) on the machine adds the held
item's quantity (record byte +3, hand item at +0x28) to the credit, caps the credit at 0x7E = 126, then clears
the hand item whole (0x53F540). The credit lives in the machine's map event record byte +6 (written at
0x580DE4). REFUND (result 2) calls 0x404F25(0x4F, 1, area, credit, 1) and zeroes the credit (read as handing back a
stack of item 0x4F Vending Token; 0x404F25 itself not read `[?]`). So a stack never gets cut to 99; credit
above 126 is lost. Items of type ';': 79 Vending Token, 797 Acme Slugs; the Slugs have definition word +0
bit 12, so 0x4FDFA0 (d100) must be ≤ byte +0x1A = 50 or the stack is rejected and cleared all the same.

## Wandering-monster option (0x675F50)

The option table entries are (field, value list, label); WANDERING MONSTERS is field 4 → game.cfg +0x10, value
list 0x6B3550: 0x44-byte records (value, next value, label): 0 NEVER?, 1 RARE, 2 FREQUENT, 3 ONSLAUGHT, end −1.
0x587F30 indexes the rate arrays with +0x10, so the label order is the rate order.

## Save games (0x5FAB00, 0x5F9F40, 0x58D220)

The save/load screen has 12 slots; slot n's file name is `sprintf("%03i", n)` + `.SVG` (0x4FC170, string at
0x68402C), opened with a bare relative path (`fopen(name, "wb+")`, 0x4B71F0), so the files sit in the folder
the game runs from: the game folder (the test rig's first save is `game/001.SVG`, tools/test/README.md). Each
file starts with a 0x4063-byte header (+0x10 file name, +0x24 party name, default "HERALDS", +0x34 date) that
the slot list reads. QUICKSAVE (0x5A3250) saves to the last name the save screen used (0x6C3530, cleared when a
world is made at 0x56B4B1) with the comment "QUICKSAVE"; with none, it opens the save screen.

## Monster weapons (0x54A480, called by the monster build 0x549BD0 at 0x54A230)

A monster record holds ten item words at +0x84 + 2i; 0x54A480 equips each non-zero one into the slot its
definition byte +0xA names (character +0x2DD + slot × 12, flags bit 25 set). Trog Warrior and Trog Shaman: 310
Harpoon; Naga Warrior and Scavenger: 143 Cutlass; Naga Firstborn: 319 Sabre Cutlass; Naga Imperial Guard: 352
Wakizashi; all carry definition word +0 bit 15 (lethal). Lethal Blow also needs the attacker's skill 27 > 0
(combat.md); 0x549BD0 writes no skill bytes (+0x209 + 4k) and where a monster's skills come from was not traced.

## Climbing (ASCENT 72, ASCENDSCENE 113; 0x578820, 0x495460)

Map actions 72 and 113 (0x57C620 cases 0x47/0x70) call 0x578820: each party member is tested with 0x5F3EC0(0x19)
(what that tests `[?]`; a failure cancels the climb), then the climb object 0x495320 gets the difficulty D2 (1..10) and the party's SPIDERSCALE
effect 0x5BD9E0(7, 0). 0x495460: per character, score = Climbing/10 + AGI/20 + rand(Climbing) + rand(AGI) +
SpiderScale; below 6 × difficulty is a failure (the climb succeeds only with no failure; learning checks on both
branches). SpiderScale (099.SPL) is PERSIST(SPIDERSCALE, POWER × SLICE × 2) = 196 at power 7, in effect ticks
(1 off per move outside combat; spell-scripts.md). Kind-9 climb records in the map: (92, 13) difficulty 3, (163, 111) 6,
(160, 112) 9 (other record kinds not listed `[?]`).

## Codex Troll after a dismissal

NPCDAT 59: flags 0x0E00039A (dormant, wakes when met, comes back), area, second area and home all 0, behaviour
kind 1 with item 0. Dismissal 0x5DBC30 sets area = home = 0 and bit 31; the tick clears bit 31 later, but area 0
has no spot cells (0 of the 1 433 spot cells in GLOBAL.MAP's bitset at +0xFD2) and CHKPOINT record 0 has no
neighbours; the behaviour step 0x5DD670 (kinds 0, 1 TABLETHUNTER, 6, 9) moves only through 0x5DD150 /
0x5DD330, which need a current area above 0 and a neighbour link (the special branch 0x5DDCE0 / 0x5DDE00
was not read `[?]`); no map record of any kind with action 61, 76, 89 or 117 names NPC 59 and no script calls
him; and the bones meeting
0x5BF290 consumes the Codexian Bones on success (0x53F540 / 0x56D580). So he can't be met again.

**Fixed (s69, game-fixes `npcs.rs`, outright, 2.57).** The Codexian Bones (item 840) lie at (154, 115) in the
Dominion Caverns (`@CHKPOINTS` 97, 14 spot cells). Bones and homes of the other raised NPCs: Xerxes's bones in the
Haunted Wastes, his home; Mistral's (Monk's Bones) in the Inner Sanctum (0 spot cells), home the Crypt of Monks;
Paladar's in the Skull Belfry (0), home Kublai Axis; Medea's in the Barrow Arbor, home the Hecatombs (owners from
each bones item's definition +0xC, the NPC's group: 840 → 98, 48 → 252, 390 → 249, 753 → 171, 755 → 40; floor
records kind 10 with word +3 = the item). So the troll's
live home +0x5A becomes 97 (the tick hook 0x5E5000, while NPCDAT still holds 0x0E00039A and home 0): a dismissal
then sets area 97 and the game prints "GOES TO" it (only when the home is set), and a troll already alive,
out of the party and in area 0 is moved to 97. The load refresh 0x5DE8B0 copies neither +0x58 nor +0x5A. The
choice of area is ours (the data has none).
Rig s69 (Quick Start, scratch copy, NPC table poked with tools/test/npc.py): (1) the troll put in the state an
unfixed dismissal leaves (flags 0x8E00033B: alive, awake, roaming, away; area 0, home 0, countdown 3): at the
next step area and home became 97 (loader: "was left in area 0; now in area 97"), and at the end of the
countdown bit 31 cleared (0x0E00033B, countdown back at 1500). (2) Second run, troll alive and not away in area 97,
`WARP` into the Dominion Caverns: stepping onto the spot cell (150, 115) met him ("I am grateful to you ..."),
RECRUIT joined him (flags 0xCE00033B, home 97 already set by the tick), DISMISS FOREVER printed "CODEX TROLL
LEAVES PARTY AND GOES TO DOMINION CAVERNS", flags 0x8E00033B, area 97, home 97; countdown poked to 1, the next
step cleared bit 31. A second meeting was not reached (the party died in the lava around that cell). Unfixed,
the same dismissal sets area = home = 0 (static: 0x5DBC30 and NPCDAT home 0).

## Aurora (item 7)

No TREASURE.DBS table holds item 7 (so no monster drop: the "MONSTER WARCHEST" dump 0x59BF40 lists monsters by
their +0x9C table, 0x5B4400), and world2 found it in no cache, hoard or floor record. NPCDAT records carry a
starting stock list of item words from +0x60 (The White Owl: 379, 397..400, 368, the items its script hands
out); Knorlos Knossos's (NPC 49) list is the single word 7. NPC38.CS (Lord Ahriman) takes tablets
(ACTION_TAKE). How a defeated NPC's stock reaches the party was not traced.

## Dial puzzles (EXECGXSTATE chains)

- Deepsink Project, lever (20, 21): tag 63 checks the dial at (19, 21) layer 3 and runs tag 48 + value; only 49
  continues: layer 4 → 51 + value, only 52 continues: layer 1 → 56 + value, only 57 runs GATERAISE (32, 16).
  So all three dials must hold data value 1.
- Kublai Cathedral, lever (18, 77): dial (18, 79) → tag 65 + value, only 67 continues; dial (18, 78) → 69 +
  value, only 71 runs GATERAISE. Both must hold value 2. Which picture each value shows was not read.

## Walkability (item 11)

Not attempted in this lane (time box; world2's wall walk was inconclusive for water and pit cells):
Loch Lalain access, the Samhain pit ring and the Smuggler's Hideout chest stay open.

## Ledger

| Marker | Outcome | Reason |
|---|---|---|
| regions/harradan.md:9 level range | corrected | encounter tables: Groves 1..8, Zandrithar 5..9 |
| regions/nerukruel.md:9 level range | corrected | 2..8, Domain 1..6; Mystic Priests 3..4, Grendel 8..12 |
| regions/bahomet.md:9 level range | corrected | per area from the tables; set fights listed |
| regions/waterport.md:9 level range | corrected | per area; "no level per area" was wrong |
| regions/nerukzan.md:9 level range | corrected | per area; Rhattu Rangers set fight |
| regions/lochs.md:9 level range | corrected | per area; set fights listed |
| world.md:15 level column | kept | region spans 1..12 say little; per-area figures on the region pages |
| races.md:41 DES column | corrected | 0x550790: 10, Feyfolk/Drake/Durendil 20; Feyfolk was 10 |
| classes.md:173 review-screen button | confirmed closed | 0x4F5767: greyed for NPCs and level ≤ 3 |
| bugs.md:24 token stack | corrected | whole stack taken, credit capped at 126, excess lost |
| monsters.md:28 NEVER? row | confirmed | value list 0x6B3550: NEVER? = 0 = rate index 0 |
| running-the-game.md:35 save folder | corrected | 001.SVG..012.SVG in the game folder |
| docs/re/npcs.md join Destiny | corrected | "classes 8 and 12" are races (+0x2A) |
| regions/bahomet.md:9 kill outright | partly | lethal weapons in the data; monster Lethal Blow skill not traced |
| regions/blackspike.md:17 SpiderClimb | confirmed | SpiderScale time adds to every climber's score |
| npcs.md:192 Codex Troll after dismissal | corrected | area 0: no spot cells, no links, bones used up |
| quests.md:39 Aurora source | confirmed | Knorlos's NPCDAT stock is item 7; no other source |
| puzzles.md:171 Deepsink dials | partly | same value on all three checked; picture = Bolt not read |
| puzzles.md:199 Cathedral dials | partly | same value on both checked; picture = Moon not read |
| lochs.md:9, samhain.md:20, waterport.md:59 walks | still open | no reliable wall reading; not attempted |
