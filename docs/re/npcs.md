# NPCs: the table, meetings, joining, leaving (s44)

Community report B25 (research/community-issues.md): recruitable NPCs who can't be found again after Exit or
Dismiss, Little Rosy lost in the Crowl Supply Store, Black Pierre gone, Boondoggle and Nefarge unrecruitable.
Static analysis of the current build plus the shipped data (NPCDAT.DBS, the NPC scripts `NPCnn.CS`, GLOBAL.MAP);
numbers below are the shipped data. Names: MASTER.TXT `@NPCS` (index = NPC number), areas `@CHKPOINTS`.

## The NPC table

64 records of 0x94 bytes (NPCDAT.DBS, data type 0xD entry 9), copied into the world object at +0x222 when the
world is made (0x56A390) and saved with the game. Record 0 is empty. Fields used here:

- byte +0: the NPC's `MONSTERS.DBS` group (what a meeting fights or talks to).
- dword +1: flags. Bits read by the code below:
  - 0 alive; 1 can join (0x5E52F0 refuses without it); 2 `[?]` (0x5E7C60, NPC-to-NPC events); 5 roams (set at a
    meeting when bit 9 is set; behaviour 0 then walks); 7 **dormant** (NPCCHECK prints it as ACTIVE=N); 8 **wakes
    when met** (a meeting clears bit 7); 9 starts roaming when met; 11 met by day/night only (0x5DBA40, game
    +0xA39F); 13 own feelings table; 24 may use neighbour slot 0 (0x5DD150/0x5DD330 start their neighbour loop at 1 without it; slot 0 is empty in the Crowl rows read on the rig, what it is for `[?]`);
    15 may walk into any area (s70: 0x5E8E20, the roam step's test of a neighbour, otherwise wants the area-state
    byte at world +0x236 + area·0xE set and the NPC in that record's NPC bitset; 0x5DD4C0, the move, then sets that
    byte; only The Entity, the two Reality Hijinx agents, Little Rosy, Sir Coffergus, Mordecai, Philchit, Lord
    Ahriman and Balderdash have it; what else reads the byte `[?]`);
    26 **comes back by itself** (the tick below clears bit 31); 30 in the party; 31 **away** (can't be met).
- byte +5: the portrait, copied to the character that joins (+0x3EC; `NPnnn.BMP`, rig s46); not a join marker (Magus 3, Smithers 4 and The Entity 32 can't join).
- bytes +0x4C..+0x57: behaviour programs (two of 6 bytes, +0x4C/+0x52 kind, +0x4E word, +0x50/+0x51 bytes,
  +0x53 a countdown that picks the second); kinds 0 (roam when bit 5), 1 ("TABLETHUNTER", hunt an item),
  6 (walk home), 9 (walk between +0x59 and +0x5A), others `[?]`.
- byte +0x58 the area it is in; +0x59 a second area (patrol end); +0x5A **home**; +0x5B the patrol target.
- word +0x5C a countdown, word +0x5E its period (100..3500).

## The tick (0x5E5000)

Called from the move/turn routine at 0x5A0F3F (when game +0x4C10 is 0; also runs 0x5789F0 and 0x578DC0).
For each NPC that is alive, not dormant (bit 7 clear) and not in the party: +0x5C −1; the Enmity and Amity
drifts (+0x12, +0x13 × 1000 turns); when it reaches 0: **if bit 7 is clear and bit 26 set, bit 31 is cleared**
(the NPC is back), then 0x5E7C60 (NPC-to-NPC events at the same area `[?]`) and the behaviour 0x5DD670 (moves
the NPC one area along the area graph at world +0x232: 0x111 bytes per area, neighbours at +7..+0xD, distances
at +0x1D), and +0x5C = +0x5E. A dormant NPC never ticks: nothing brings it back but a map event.

At a new game (0x5DBDC0) every non-dormant NPC with a countdown starts away (bit 31) and comes in at its first
tick.

## How an NPC is met

1. **Map events** (scene-script action 76 = enable: clear bit 31; 89 = meet, docs/re/scene-script.md). 89 needs
   alive, not in the party, bit 31 clear, the day/night test; it doesn't look at bit 7. It returns 1 whether or
   not the meeting happened, so a one-shot 89 is used up even when the NPC was away.
2. **Spot cells** (0x5E4E10, from the random-encounter roll 0x587F30): if the party's cell is set in the
   bitset at map +0xFD2 (one bit per cell, y·180 + x), the first NPC whose area is the party's area, alive, not
   dormant, not in the party, not away and passing the day/night test is met. Most areas have 2..22 such cells;
   the Crowl Supply Store, Inner Sanctum and Crowl Archives have none.
3. **Bones** (0x5BF290; callers 0x4D7838, a script function, and 0x5C1295; what triggers it in play `[?]`, presumably raising an NPC's remains, item class `Ancient Bones`): alive, bit 7 cleared if bit 8,
   area = here, meeting. Xerxes, Paladar, Mistral, Medea start dead.
4. **Summoning items** (0x56E380, item class 0xF with a group of an NPC): bit 31 cleared, area = here, meeting
   (the Sword and Axe Egos).

**Every meeting sets bit 31** (0x5DF470, the talk set-up: also marks the NPC met in the bitset at game +0x8C82,
sets bit 5 if bit 9, clears bit 7 if bit 8). So after any meeting that ends without joining ("Exit"), the NPC
is away until the tick (bits 26 + not dormant) or a map 76 brings it back.

## Joining and leaving

- **Join** 0x5E52F0 (from the talk menu 0x593360): refuses unless flag bit 1 (-4) and the speaker's FEL is at
  least the NPC's value 0 (-1); a full party asks whom to dismiss (0x595B70). Makes the character, sets bit 30.
- **Dismiss** 0x595B70 (action menu entry 0x38, the script function at 0x4D5BA0, or a full party when someone
  joins): asks "DISMISS FOREVER" / "NO, I CHANGED MY MIND". For an NPC (character flags bits 4..5 = 3) it calls
  0x5DBC30: clear bit 30, **set bit 31**, alive bit from the character, area +0x58 = home +0x5A, countdown +0x5C =
  +0x5E; then, if alive and the home is set, the message "[sub] LEAVES PARTY" / "AND GOES TO <home>". A party
  member who isn't an NPC goes to a tomb instead (below). Nothing else takes an NPC out of the party (0x5F5660
  has this one caller).
- **What an NPC keeps across a dismissal (s66).** The dismissal's copy-back 0x5DC5E0 stores eight values into
  the live record (world +0x22E + n × 0x1F0): INT (+0x8F ← char +0x199), level (+0x8E ← +0x2E), HP cur/max
  (+0/+2 ← +0x4B/+0x4F), magic (+8/+0xA ← +0x6C/+0x70), vitality (+4/+6 ← +0x61/+0x65). A rejoin (0x5E52F0)
  builds a fresh 0x43C character from the meeting's combatant (0x56BFD0, made from the NPC's `MONSTERS.DBS` type
  and given those eight values by 0x5DC4D0), sets the known-spell set (+0x35D) only from the type's own list
  (0x5B9740, entries of kind 5..13), resets experience to its level's threshold (+0x404 = 0x550600(level − 1)),
  and gives the live record's items (+0x150, 20 × 8 bytes). So everything else the NPC gained in the party is
  lost: the player report "her spellbook was reset". Rig s66 (fix off): Kroondergraf with spell 40 (+0x362 bit
  0), skill 20 at 55 (flags 1), attribute 3 at 77 and 300,000 experience poked in, dismissed and recruited again:
  spell gone, skill 0/0, attribute 96 (the type's roll), experience 264,756. Fixed by game-fixes
  `npc_keeps_learning` (below).
- **The live record has no room for more** (s66, every `0x1F0`-stride access in the 41 functions that read world
  +0x22E, decompiled): +0..+0xB HP/vitality/magic, +0xC 64 shorts (topics, 0x5D9D10), +0x8C/+0x8D (0x5E9070),
  +0x8E level, +0x8F INT, +0x90..+0xA2 the script flag bitset, +0xA3 the join id, +0xA7 (0x5E0A20, 0x5E9070),
  +0xA8/+0xAC (0x5DA360, two bytes read), +0xB0 and +0x150 two lists of 20 items × 8 bytes; the 64 records are
  saved as one 0x7C00 block. The spare script bits (85..151, 8 bytes) are too few for the spell set (25 bytes).
- **Dismissed created characters: the roster and the tombs** (s66). The roster at world +0x21E: 8 records of
  0x43C (0x21E0 bytes, allocated and zeroed with the world at 0x56AD8E, saved at 0x58D450 and loaded at 0x58DB16
  as one block); a slot is in use when its flag bit 1 is set. Readers: only the free-slot finder 0x57A5C0 (first
  slot with bit 1 clear), the dismissal 0x595B70 (memcpy of the whole record, dword 0 cleared) and the pick-up
  0x57A7C0 (slot from the tomb's record; re-adds the character, a full party asks whom to dismiss, then zeroes
  the slot). The dismissal turns the first free tomb (cell action 0xA1, found by 0x57A620 scanning every cell)
  into 0xA2 with the slot + 1 in the record's word +3; the pick-up's caller (0x583713) turns it back into 0xA1.
  Quick Start's map has exactly 8 tombs, at cells (19..21, 0..2), the bull tombs of the Shrine of the Raptor (rig s66; the developer
  said in 2019: "retrieve a character you have dismissed by going back to the Raptor Shrine and looking into the
  bull tombs"). With all 8 roster slots or tombs taken the dismissal stores nothing (no else branch), so a ninth
  created character dismissed at once would be lost; tombs and slots are freed together, so it takes 9 dismissed
  characters waiting at once (not fixed: the game's own limit, not reached in play). A dismissed character's
  items, worn ones included, are dropped as a pile (TAKE ALL ITEMS); an NPC's too. A party of one can't dismiss
  (`@GENERAL` 0x6B). Rig s66: Lucia dismissed into slot 0, tomb (19, 0) "holds"; `WARP 19 1`, face north, step onto
  (19, 0), click the remains in the alcove: her sheet with ADD TO PARTY, ACCEPT: she is back, slot 0 zeroed, the
  tomb free again (and a stash in slot 7 byte-identical through it).
- **`npc_keeps_learning`** (s66, game-fixes `npcs.rs`): a hook at the dismissal of an NPC 0x5DBC30 (thiscall,
  ECX = world; the character, the NPC; prologue `55 8B EC 51 56`) copies the whole character into a roster
  slot, last slot first, with flag bit 1 cleared (free to the game) and the marker "grimoire-mods NPC" at +0x41E
  (where the join writes "GRIMOIRE 1.0"). Its slot: its own old stash, else the last free slot that isn't another
  NPC's stash, else the last free one. At the rejoin, in the existing hook at 0x5E5FFD (after the game filled
  the new record, before the id and version string), the stash is found by marker and +0x3F7 and the allow-list
  copied back: attribute bases +0x195 + 4n (n 0..11), skill bases and flags +0x209/+0x20C + 4n (n 0..49), +0x3F8
  (spells left to scribe), +0x404..+0x40F (experience, next level, kills), +0x414..+0x41D (BONUS and skill pools);
  the spell set, crafts (+0x18 bits 24..29) and former classes (+0x3FC) are ORed in; then the slot is zeroed.
  Item bonuses, conditions and equipment stay as the game rebuilt them. A created character dismissed later may
  take the slot (the game sees it free): the NPC then rejoins as the game has it. Rig s66 (fix on): stash in
  slot 7 (flags 0x31), in the save file, back after QUIT and LOAD GAME; at the rejoin spell 40, skill 55/1,
  attribute 77 and 300,000 experience back, slot 7 cleared, no asserts in grimoire.log; again with a full party
  (Lucia picked up from her tomb first, then removed for him: she took slot 0, the stash in 7 untouched). The
  class (+0x2C) is restored too: a class change (0x5F5020, the one writer of +0x3FC) sets it, level 1 and the
  next threshold, and the dismissal keeps the level. Rig tools: `tools/test/npcroster.py`, `npckeep.sh`.
- **On loading a save** (0x58DA30) the game runs 0x5DE8B0: copies these flag bits from NPCDAT into the saved
  table: 1 (only adds), 3, 4, 5, 8, 10, 12, 15, 16, 20, 21, 22, 23, 25, 27, the bytes +6..+0x1D, the behaviour
  bytes and +0x5E. When bit 8 is new for an NPC that is away, it also clears bit 7 (and starts the countdown).
  It doesn't copy bit 26. The developer's own save repair for a data change like the one below.

## B25 item by item

| NPC | Flags | Met by | After Exit / Dismiss |
| --- | --- | --- | --- |
| Xerxes 52, Paladar 24 | 0x06000386 | bones | bit 8 wakes them, bit 26 brings them back after the period (1500, 2200 turns), then they roam (bit 9) from where they were / from home |
| Parasmus 62 | 0x0600038B | the Methuselah Egg (item 224, a summoning item for group 173, lying at (88, 86) in the Megalith Spire; s68, docs/re/wiki-checks-world1.md) | same |
| Balderdash 39 | 0x0702838F | one-shot 89 in Kublai Cathedral | same; home Kublai Axis |
| **Mistral 48** | 0x06000286 | bones | **lost for good**: bit 8 missing, so she stays dormant; away and dormant, nothing brings her back, though the game says she "GOES TO Crypt of Monks" |
| **Medea 19** | 0x06000282 | bones | **lost for good**, same (home Hecatombs of the Sphinx) |
| **Kroondergraf 51** | 0x0300009F | repeatable 89 at (94, 147) (tag 69, queued by the cell's step-on record) | **lost for good**: dormant without bit 8 or 26, and he is the only NPC with a repeatable 89 and no 76 to re-enable him (every shopkeeper has a 76 next to the 89). His script trains skills and expects return visits |
| Little Rosy 2 | 0x06008247 | spot cells (not dormant) | behaviour 9 once she roams (bit 5, set at her first meeting by bit 9): walks between the Crowl Supply Store (+0x59 = 11) and the Village (home 6), one area per period (1500 turns). The store has no spot cells, so while she is there (half the time) she can't be met; she does walk out again (rig s44). Not lost for good |
| Black Pierre 32 | 0x0A032485 | three one-shot 89s ((122, 46) tag 33, the trapped door (122, 47), (124, 47) tag 49) | a repeatable 76 at (121, 46) but no repeatable 89: met at most those times |
| Prophetess 26 | 0x02000085 | one one-shot 89 | met once (the report "vanishes after the first meeting") |
| Boondoggle 33 | 0x02000085 | 76 (119, 58) + 89 (118, 58) on the Intrepid (repeatable, tag 33) | **couldn't join**: bit 1 clear, so RECRUIT said "NO ROOM IN PARTY FOR ADMIRAL BOONDOGGLE" (`@GENERAL` 0x6A, the −4 refusal) though his script's `OnRecruit` has join lines ("Providence be praised! I'm saved!! Let's get out of here!", label 18; 46 the second time). Fixed: game-fixes `boondoggle_joins` (s45). Dismissed: home H.M.S. Intrepid (48), met again by the same 76 + 89 |
| Nefarge 23 | 0x0A0404C5 | 76 (21, 25) + 89 (29, 24) in the Smuggler's Hideout (repeatable, tag 33) | couldn't join: bit 1 clear, no `OnRecruit`; his text sends you to Pierre's crew tests. Joinable since s45 (user's decision after the stat comparison, game-fixes `nefarge_joins`). Dismissed: home Smuggler's Hideout (42), dormant and away until the 76, met again at the 89 (rig s45) |

Why the reporter saw Balderdash and Paladar "vanish on Exit": after a meeting they are away until their
countdown (2250, 2200 turns) and then roam to neighbouring areas; after Dismiss they are put in Kublai Axis
(20 spot cells) and come back there. Working as coded (rig s44: Balderdash poked into his post-Exit state 0x8702832F with countdown 2 came back and moved on to the Cathedral Vault, an area without spot cells).

Kroondergraf's own farewell after an Exit is "Until we meet again." (rig s44).

## Rig checks (s44, Quick Start, scratch copy)

- One NPC tick per step: a countdown poked to 2 reached 0 two steps later.
- Real meeting with Kroondergraf (WARP 94 146, then step south onto (94, 147) facing 2: the cell's action 21 queues
  tag 69 only when the party faces 2): talk opened, his flags went 0x0300009F → 0x8300009F (away) and his met bit
  was set; bit 7 stayed (no bit 8). EXIT, step off and on again in his Hollow: no meeting. Without the fix he
  stays away for good (also checked with his flags poked to 0x8300009F and the party elsewhere: unchanged).
- With `npc_return`: once the party stood in another area for one step, bit 31 was cleared; back at (94, 147)
  facing 2 he was met again.
- Mistral poked into the state a dismissal leaves (0x860002A7: alive, dormant, away, roaming; area 157 Crypt of
  Monks, countdown 2, met): without the fix nothing changes (countdown frozen, she never ticks). With it: bit 8
  added and bit 7 cleared at the next step, bit 31 cleared at the end of the countdown (flags 0x06000327), countdown
  restarted at 2000; Xerxes poked into his post-dismissal state (0x86000327) came back the same way with or without
  the fix (the game's own path). Medea gains bit 8 at the first step.
- Little Rosy with bit 5 set and her countdown poked: Village → Supply Store → Village → Supply Store.
- Area graph rows (world +0x232) on the rig: Supply Store neighbours 0, 6; Village 0, 1, 0x13, 7, 8, 9, 0xB; Bronze Cauldron 0, 6, 0xA.
- Not done on the rig: saving and loading for `npc_return` (that 0x5DE8B0 strips the added bit 8 on load and the next step restores it is read statically). A real recruit and dismissal: s45, below.

The Codex Troll (59) has home 0: dismissed, it has no area at all; fixed s69 (home the Dominion Caverns, wiki-checks-followup.md). It joins through RECRUIT like
every NPC: no script function joins anyone (docs/re/difficulty.md, s53).
The Sword and Axe Egos have no bit 26 but come back through their summoning item.

## Recruiting in detail (s45)

- The meeting's RECRUIT action (mode 3 list entry 7, action 15: 0x594370 case 0xF → 0x593360 → 0x5E52F0). The
  talk menu offers RECRUIT whatever the NPC's flags: nothing before 0x5E52F0 reads bit 1 (rig: bit 1 poked in
  with the meeting already open joined the NPC). 0x593360 shows `@GENERAL` 0x6B..0x67 for the results −5..−1:
  −4 (no bit 1) is "NO ROOM IN PARTY FOR <npc>", so the refusal reads like a full party.
- 0x5E52F0: bit 1, the speaker's FEL ≥ NPC byte +6, then the script's `OnRecruit` (0x5D8350(4, −1); a non-zero
  answer refuses, −2). A full party asks "REMOVE WHO FROM PARTY?" (0x595B70; −5 for the recruiter or a cancel).
  The character is the meeting's combatant (0x56BFD0(world +0x29E), made by 0x549BD0 from the NPC's
  `MONSTERS.DBS` record: for an NPC record (+0xA4 ≠ 0) every value is drawn uniformly from the record's
  (min, max) short pairs at +6 + 4k / +8 + 4k: k 0 INT and WIS, 0xC WIL, 1 STR, 4 CON, 2 SPE, 3 AGI, 5 MET,
  9 level, 7 HP, 6 Magic, 10 Vitality; Spirit 100). The join then sets FEL (+0x1B5) from NPC byte +0x1C and
  DEV (+0x1B9) from NPC byte +0x11, DES 20 for races 8 and 12 (Drake, Durendil; character +0x2A at 0x5E5DCA) else 10, copies byte +5 to +0x3EC (the
  portrait; rig s46: a joined NPC's +0x3EC n shows `NPnnn.BMP`, a player character's `MPnnn` / `FPnnn` by its sex
  +0x2B, so Tryst and Robin Hood both hold 28), writes the NPC number to +0x3F7, sets bit 30 and moves the NPC's stock
  (world +0x22E record, 20 items at +0x150) to the party (Boondoggle: his diving helmet and chart).
- An NPC without `OnRecruit` (Nefarge on the rig; Little Rosy's script has none either) joins without any line; `[npc] Joins Party` (`@NPCTAGS`
  area) is not shown on that path on the rig `[?]` where it is used.
- Boondoggle and Nefarge have FEL and DEV bytes 0 (every other joinable NPC has them), so the game joins both with
  FEL 0 and DEV 0; Nefarge's byte +5 is 0, so he shows the empty portrait frame. Every one of NP001..NP033 belongs
  to an NPC (+5 = 1..33; Magus and Mistral share 3; Smithers 4 and The Entity 32 can't join). CHANGE NAME and
  CHANGE PORTRAIT are greyed for a joined NPC (+0x3F7 set; rig s46), so the player can't give him one. Both fixed
  since s46, below. FEL and DEV are read through 0x5DA890(npc, k) = NPC byte +6 + k (k 0x16 FEL, 0xB DEV, 0 the
  recruiting FEL needed), which some 20 routines call: the fix changes the new character, not the NPC table.
- Joining Boondoggle on the Intrepid ends the meeting and the party is back exploring on the deck; his script
  has no rescue event of its own beyond the join lines (`Flag_Recruited_Into_Party`), and no other map event names
  him as an NPC. The Green Mandarin's script (NPC36.CS) has a line for him in the party ("I see you have taken
  Boondoggle into your ranks. ..."): the game expected him to join.
- Script refusals, the FEL gate (Krellspar 50, Philchit 33, Morraha 30), `EgoRecruitExists` (NPC flag bit 14: Sir
  Coffergus and the two Egos) and `Amicable()`: docs/re/wiki-checks-world1.md (s68).
- Map action 70: 0x5D8590(byte +5, byte +6 ≠ 0) sets or clears world flag n (1..57) in the bitset at world +0x226.

## The fix (game-fixes `npc_return`, `mods/game-fixes/src/npcs.rs`)

A hook on the NPC tick 0x5E5000 (prologue `55 8B EC 83 EC 0C`), before the game's own pass. Each part runs only
while the NPC's NPCDAT.DBS record (0x566340(0xD, 9, 0x94, n)) still holds the shipped flags.
- Mistral (48, 0x06000286) and Medea (19, 0x06000282): bit 8 in the live flags, as Xerxes and Paladar have it
  (the save refresh 0x5DE8B0 takes it away again on loading; the next step puts it back). One met, alive, not in
  the party, dormant and away (left behind before the fix, in a saved game) is woken: bit 7 cleared, countdown
  restarted from its period if it stood at 0 (what 0x5DE8B0 does when the data gains bit 8).
- Kroondergraf (51, 0x0300009F): bit 31 cleared while he is alive, not in the party, away, and the party is in
  another area than his +0x58: the 76 his Hollow lacks. He stays dormant.

## The join fix (game-fixes `boondoggle_joins`, `nefarge_joins`, s45)

A hook on 0x5E52F0 (prologue `55 8B EC 6A FF`): when the NPC being recruited (world +0x27E) is Boondoggle (33)
or Nefarge (23), its key is on and its NPCDAT.DBS record still holds the shipped flags, bit 1 is added to its live
flags before the game's test. Works in any saved game (rig s45: a save made with the fix off next to Boondoggle,
loaded with it on, recruited); the bit stays in the save. Rig s45 (Quick Start, full party): fix off: "NO ROOM IN
PARTY FOR ..." for both; on: Boondoggle says "Providence be praised! ..." and asks whom to dismiss, joins at
level 4 (wounded, HP 50/100), dismissed "GOES TO H.M.S. INTREPID", met again through 76 + 89 and says line 46;
Nefarge joins silently (level 6, HP 300), dismissed "GOES TO SMUGGLER'S HIDEOUT", met again after the 76.
Boondoggle's dismissal, second meeting and line 46 were run with bit 1 poked by hand (old DLL), the same state.

**FEL, DEV and Nefarge's portrait (s46, user decision; same two keys).** A second hook in 0x5E52F0 at 0x5E5FFD
(`push 0x6872D8`, before "GRIMOIRE 1.0" is copied into the new record): the new character ([ebp-0x428]) of NPC
33 or 23 (world [ebp-0x14] +0x27E), its key on and its NPCDAT flags the shipped ones, gets FEL +0x1B5 and DEV
+0x1B9 raised to 10 where they are 0, and Nefarge his portrait +0x3EC = 27 (`NP027.BMP`, the bearded swashbuckler,
also the Sword Ego's face) where it is 0. Only new joins: a character who joined under the s45 build keeps FEL 0
and DEV 0. Rig s46 (Quick Start, full party, scratch copy): Nefarge recruited (Lucia dismissed): loader "NPC 23
joins with FEL 10, DEV 10, portrait 27", sheet FEL 10, DEV 10, the swashbuckler's portrait on the panel and the
sheet; Boondoggle then (Tryst dismissed): FEL 10, DEV 10, his own portrait 33; the other members unchanged. Without
it: FEL 0 and DEV 0 (s45 rig), and portrait 0 shows the empty frame (s46 rig, the first build had 0).


## Mr. Zyrinx and Mr. Nebulon (s70)

NPCDAT 53 and 54: flags 0x07008535 (alive, roams with bit 5, wakes, bit 15, comes back by itself; not dormant),
behaviour kind 0, area +0x58 = second area = 0, home 121 (Mountain Plateau, 23 spot cells; its only graph
neighbour is the Cromlech of the Clock 120, whose neighbours are the Singularity 118 and 121). Kind 0 roams through
0x5DD150, which returns -1 at once for an area below 1 (0x5DB090), so they never left area 0; the tick still ran
their countdown and cleared bit 31. No map event, script or item places them. Their scripts (NPC53.CS, NPC54.CS)
retire the agent at the hand-over with `SetActive(SELF, false)` (bit 7) and `MoveNPCTo(0, SELF)` before
`EndTheGame(3)`; a refusal (`TakeItem` returns false) is a fight.

**Fixed (s70, game-fixes `npcs.rs`, outright).** In the tick hook 0x5E5000: while NPCDAT still holds flags
0x07008535, area 0 and home 121, an agent alive, not dormant, not in the party and in area 0 gets area 121 (+0x58
written directly, as the Codex Troll fix: the area-state byte of 121 stays as it was). Rig s70 r7: both placed at
the first step; with the countdown run out (poked to 1) Zyrinx walked 121, 120, 118, 117, 175, 152, 175, bit 31
cleared each time; Nebulon met on the plateau spot cell (63, 130); the seed handed over: 25,000 gold, 8,000
experience each, the Xenozoid Diplomatic Ending; afterwards flags 0x870085B5, area 0 (left alone).

What else changes once they stand in a real area: the tick's 0x5E7C60 (before the roam step) is a news exchange,
not a fight. World +0x23E holds 30 news records of 0xE bytes (kind, word, three bytes, then a bitset of the NPCs who
know it); for every live NPC in the same area 0x5E9AA0 makes both NPCs know every record either knows, and for one
with flag bit 2 and awake 0x5E97D0 adds (or marks known) a kind-2 record "met there" (the table shifts the oldest
out when full). No flags, areas or hit points are touched, so an agent sharing an area with the other (both at
the plateau at the start) only trades news. What the news records are read by `[?]`.
