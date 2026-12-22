# Map event records and the scene-script actions (s40)

Map records live in the map object (`GLOBAL.MAP` in the data pack is that object as stored: 617 340 bytes = per
cell heads at +0x62E5C, 180 × 180 words, then 0x3000 records of 12 bytes at +0x72B7C; the screen holds it at
+0x4E9). Record layout: +0 kind, +1 for kinds 1..8 the value of a cell byte ("What a save keeps"; for other kinds the action's
own argument, e.g. a sound), +2 action (kind 9) or other
kind-specific bytes, word +3 and bytes +5, +6 the arguments, +7 tag (low 7 bits; bit 7 = one-shot, see below),
word +8 previous record (negative: minus the cell index, the record is the cell's first), word +10 next record.
Static scanner for the trapped locks and their events: `tools/test/locks.py` (live game, sudo); the same walk works
on the data pack's `GLOBAL.MAP`.

## What a save keeps, and the cells made from records

Found by Paul (GitHub `gith-pb1981`); the code and the counts were checked here.

- **A save stores changed records, not cells.** The writer 0x58D220 compares records 1..0x2FFF with the shipped map and writes, for each
  that differs, its number (2 bytes) and then the 12 bytes, or a single 0 when its tag (+7 low 7 bits) is 0 (a removed record). The
  reader 0x58DA30 puts them back and calls 0x5701B0.
- **0x5701B0 rebuilds the map from the records:** it clears the cell heads, takes every record with a tag and a negative +8 as the first
  of cell −(+8), walks that chain, and for each record of **kind 1..8 writes +1 into byte kind − 1 of the cell**: 1..4 the sides N E S W, 5 the
  object, 6 the floor, 7 the ceiling, 8 the encounter zone. The action byte plays no part. So a lasting change to a cell needs a
  record of that kind on it; the area (+8) and bytes +9..+0xB have none. Also called at 0x597B0F, 0x597C7A and 0x5D8F10 (after a
  record was changed in play).
- **The shipped map is not quite its own rebuild:** 2 684 writes, 1 625 of them from records with action 0, change 29 bytes in 28 cells, e.g.
  the object of (89, 80) from 4 to 53. **A new game has the stored cells, a loaded one the rebuilt cells** (rig,
  s121: (89, 80) +4 is 4 in a new game and 53 after a save and a load; (101, 62) +3 is 75, then 0). `tools/re/world2_map.py` and `tools/test/area_gaps.py` read the rebuilt cells.
- **Example, Aquavia's archway:** record 308 at (74, 4), action 25 (set byte +5 of cell (+3, +4) to +6), names (73, 6), 6, 48; record 305 on (73, 6) is
  kind 6 with +1 = 18 (water). In two of Paul's saves 305 holds 48 (a brown floor). That 308 is what changed it fits the bytes but
  was not seen running `[?]`.

## Running events

- 0x584E80(cell, tag, kind, value) (thiscall on the screen): stores value at screen +0x2A6, then, if the cell has
  records, queues the request {tag, kind} and 0x584D60 runs the queue until it is empty.
- 0x584BE0 runs one request: for each record of that kind and tag on the cell (0x55FCF0 finds the first, 0x55FDD0
  the next), 0x584B90 = test 0x57C3D0 and, if that passes, act 0x57C620. When the act returns 1, a bit is set in
  the bit set at screen +0x2B9 `[?]` (index taken from the request's kind bytes) and, if the record is one-shot
  (+7 bit 7), 0x5602F0 unlinks it from the cell, so it never runs again. An act that returns 0 leaves the record.
- An act can queue more requests (`{byte +6, 9}` through 0x5B3C00): that is how a won fight goes on with the next
  event set (actions 2, 62 below).
- **Action numbers:** byte +2; the decompiled switch in 0x57C620 is on action − 1 (Ghidra's `case 0x4b` is action
  76). The test 0x57C3D0 switches on the action itself.

## Test side (0x57C3D0)

Most actions pass. Action 1, 34, 50, 66, 111: fail when word +3 is 0; with byte +6 set, they also need
0x419750(game +0xA37D) & byte +6 `[?]` (a party/time mask). Action 11: needs word +3. Action 16: needs byte +6.
Action 49: byte +6, if set, must equal game +0xA37D + 1. Action 77: fails with a message (`@GENERAL` 0x26) when
screen +0x28 is 0 and byte +6 is 0. Action 108: needs word +3, byte +5 and byte +6.

## Actions decoded (act side, 0x57C620)

- **1** message: sound byte +5 (if set), then the text with id word +3 in a message box (0x5707E0 on the text
  object at [0x6C34AC]; ids are the `@0NNNN` labels of `GAMETEXT.TXT`).
- **2** fight a monster group: 0x5C4FF0(0, group = low byte of word +3, high byte, byte +5, 0) — the encounter
  loop (0x5C5780 sets it up with 0x5C57E0, then the meeting/fight). Returns 0 (fled or lost) or 1 (won: experience,
  the group's treasure table at `MONSTERS.DBS` record +0x9C, etc.). Won and byte +6 set: queue tag byte +6.
- **11** use a held item here: the item on the pointer (screen word +0x28) must be word +3; then sound byte +1,
  byte +5 of the stack used up (0x56D700), tag byte +6 queued. Wrong item: kind 0x11 with tag byte +6 instead. Keys,
  Tablets, the Moongate Crystal (s68, docs/re/wiki-checks-world1.md).
- **90** / **91** roll / compare the tag of a kind-0x16 record (a random choice, e.g. the Dragon Cauldrons); **106**
  moves the party to the cell in word +3 (low byte x, high byte y; the monoliths). Details: docs/re/wiki-checks-world1.md.
- **40** `[?]` an effect object in slot byte +6 (0..5) of screen +0x31E: the old one is freed, a new one made
  (0x5F5E90) and started by 0x617BD0 → 0x41CAC0(object, 0x11 or 0x10 by byte +1, word +3, …, byte +5, …).
  Looks like a picture/animation or sound effect on the cell; no state of the story.
- **42** `[?]` 0x55FC50/0x55FCF0/0x570EB0 on a map record found by tag byte +5 at cell (word +3 = 0: the party's
  cell game +0xA37F): changes a record on the map (seen as the lock's own "open" event). Not on any trap.
- **50** text page: sound byte +5, then the text id word +3 as a full text panel (0x5709C0).
- **61** prepare a fight: 0x5C57E0(group word +3, byte +5, level byte +6, 0): sets the encounter level (screen
  +0x2AA = byte +6 − 1), the group (screen +0x286), prints the encounter line. Returns 1. The fight itself is
  action 62.
- **62** start the prepared fight: screen +0x2B2 = (byte +5 ≠ 0) `[?]` (the same flag 0x5C57E0 sets from its
  fourth argument and from 0x5D8100; looks like "the party is surprised"), then 0x5C4FF0(1, …) fights the
  prepared group. Won and byte +6 set: queue tag byte +6; lost/fled: returns 0.
- **76** enable an NPC: clears bit 31 of the NPC's flags (NPC table at screen +0x222, 0x94 bytes each, flags dword
  at +1; NPC number byte +5). Action 89 needs that bit clear.
- **89** meet an NPC: NPC word +3; only if 0x5DADF0 says it can be met (flags bit 0, not in the party), not
  0x5DBA40 `[?]` and flag bits 30 and 31 clear. Clears flag bit 7 when bit 8 is set `[?]`, copies game +0xA387 to
  NPC +0x58 `[?]`, then 0x5C4FF0(0, NPC byte +0 (its `MONSTERS.DBS` group), byte +5, −1, byte +6): the meeting.
  Byte +6 goes to 0x5C57E0's fourth argument (the screen +0x2B2 flag, above).
- **117** change an NPC's feelings: NPC word +3 (1..254); 0x5DA5A0(npc, 1, 0, byte +5) adds byte +5 to its Amity
  towards party 1 and 0x5DA5A0(npc, 1, 1, byte +6) adds byte +6 to its Enmity towards party 1 (NPC +0x2C + p and
  +0x3C + p, clamped 0..10; with NPC flag bit 13 the same change goes to the table at screen +0x242). Party 1 is
  `@PARTIES` 1, "Agents of the Owl" (the script constant `cPARTY_AGENTSOFWHITEOWL`): the player's party. Scripts
  read these with `GetEnmity()` / `GetAmity()`; NEGOTIATE (docs/re/skills.md, Diplomacy) moves the same two bytes.

## The lock traps (PICK LOCK, 0x591FA0)

A trapped lock's byte +6 is a tag; PICK LOCK runs the kind-9 records with that tag on the lock's cell (0x584E80,
value −1) and clears +6 whatever they did. The only other caller that passes a lock's trap tag is 0x573B40
(FORCE OPEN of a vault, record +2 'V', on the party's cell), which does the same.

**The vault bump (0x598350 → 0x573B40).** The move handler 0x598350 tries the move (0x5982C0); when that
succeeds it zeroes screen +0x2AE. Otherwise 0x5980A0 handles the blocked move: only a forward move whose way
0x519AC0 finds closed by a locked door (its out flag set; sound 0x48) adds 1 to +0x2AE; a plain wall (sound 0x45
or 0x2A) doesn't. When the count passes 2, 0x598350 calls 0x573B40 (fastcall, ECX the screen, no arguments) and
zeroes it. 0x573B40 looks up the first lock record (kind 0xE) on the party's cell (0x55FCF0(cell, 0xE, 0), the
same lookup as PICK LOCK) and does nothing unless its +2 is 'V'. Then: level 0 → a message
(`@GENERAL` 0x76, text not looked up `[?]`); trap byte 0 or 0xFF → the FORCE OPEN dialog 0x573ED0(level × 8) (the player
picks up to two characters; jammed on result 2 (+6 = 0xFF), opened on 4); any other trap byte → the trap: the
call 0x408F17 → 0x584E80(cell, tag, 9, −1) at 0x573CFD, then +6 cleared at 0x573D02 and the routine ends (no
dialog that time; the next three bumps bring it). Rig s42: bumping a plain wall of the vault cell (148, 35) three
times did nothing; facing the door, the third bump set the trap off (Lieutenant Shrike's meeting, the same state
diff as PICK LOCK's trap). With `trap_disarm` (s42) the call at 0x573CFD gets PICK LOCK's roll: there is no
acting character, so the party member in the party who passes PICK LOCK's capability (0x5F3EC0, 0x13) with the
highest Inspection + INT/4 rolls (ties: the lowest slot); a disarm clears +6, shows "TRAP DISARMED!" and ends
the routine; a failure (or nobody able) sets the trap off as the game does. All trap events are one-shot records with the trap tag
only, so after +6 is cleared (by the trap or by a `trap_disarm` disarm) they never run. Other callers of 0x584E80
use fixed tags: 0x58ADE0 (after a move) and 0x5A3E70 run tag 33 kind 9 on the party's cell, the step-on events;
0x59A110 runs the tag of a record in view. The world's trapped locks (`GLOBAL.MAP`, s40 static scan):

| Locks (cell, lock level) | Tag | Events | What they do |
| --- | --- | --- | --- |
| (146, 29) 12, (156, 33) 15, (148, 35) 10, (155, 39) 15 | 90 | 76, 117, 89 | Lieutenant Shrike (NPC 20) is enabled, his Enmity towards the party rises by 6, and he comes into a meeting (byte +6 = 1). |
| (122, 47) 15 | 90 | 117, 76, 89 | Black Pierre (NPC 32): Enmity +8, enabled, meeting. |
| (110, 55) 9 | 65 | 2 | A fight with group 234 (Spawn of Shelach). |
| (2, 96) 12 | 90 | 2 | A fight with group 157 (Naga Firstborn). |
| (68, 85), (54, 88), (57, 89), all 15 | 90 | 61, 1, 50, 62 → 87: 1 | Chests of a temple: guardians (group 237, Warlocks, level 5) appear with a message and a speech page, then the fight; won: "you can now pick the lock" (tag 87, action 1). |
| (143..146, 141..142), level 0 | 82 | 40 | The effect object above `[?]`; these locks can't be picked (level 0); `trap_disarm` leaves them to the game. |

**Are any of them story?** No: each is a punishment for picking the lock.
- Shrike's script (`NPC20.CS`, the Vanguard quest giver) has no vault case: the trap meeting runs the same
  handlers as any meeting with him. The trap's lasting effect is Enmity 0 → 6 (his data starts at 0), and his
  script refuses the Vanguard line while `GetEnmity() > 5` (until the party negotiates it down). The game meets
  Shrike without the trap too (the same 76 + 89 pair, without the Enmity change, at (156, 33) tag 33, the cell's
  step-on events; rig s40: met there after a disarm, his Enmity untouched). A disarm leaves him where and as he was.
- Black Pierre the same: Enmity +8; his ordinary meetings are at (121..122, 46) tag 33 and (124, 47).
- The monster groups 234, 157 and 237 are used by these traps only, but they are ordinary monsters: no script
  checks them (the quest flag for Shelach, `cGLOBAL_DEFEATED_SHELACH`, is about group 201, Shelach himself), and
  their treasure is table 133, which 150 of the 256 monster groups share. A disarm skips that fight and its loot
  (234 and 157; not the temple chests' 237 since s42, see below).
- The temple chests' "you defeated the guardians" message only comes after a won fight; the lock is the same
  either way (+6 is cleared whether the fight is won, lost or fled).

**The temple chests are a scene, not a trap (user decision s41; `trap_disarm` from s42).** Their events open with
action 61 (prepare the fight with group 237), then a message (1) and a text page (50) (on the rig: "Mysterious
apparitions materialize in front of the chest…", then "None may take these treasures from the Tabernacle!"),
then the fight (62). No
other trap in the world has action 61 (the plain trap fights at (110, 55) and (2, 96) are a bare action 2), so
`trap_disarm` recognises the scene by that: `temple_guardian_scene` (`mods/game-fixes/src/traps.rs`) walks the
kind-9 records with the trap's tag on the party's cell (game +0xA37F, the cell 0x591FA0 passes to 0x584E80) and,
if one has action 61, leaves the trap to the game (no roll, no message). Chosen over the three positions: it is a
property of the event script itself and needs no map coordinates; the world is one 180 × 180 map, so map id +
position would have worked too, but would silently miss a scene placed elsewhere. All three temple locks also
need key item 949 (lock word +3) `[?]` what item that is.
- PICK LOCK only acts when the party faces the lock: 0x591FA0 takes the lock record on the party's cell, then
  looks up a record on the same cell by the kind and tag held in one of two 5-byte slots at screen +0x1E2 (+0x1E3
  kind, +0x1E2 tag) `[?]` (looks like what is in view) and needs that record's byte +6 to equal the lock's
  +7 & 0x7F; otherwise it ends silently (rig s42: at (68, 85) after WARP nothing happened until the party had
  turned right three times).
