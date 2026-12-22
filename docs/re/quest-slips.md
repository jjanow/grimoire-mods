# Quest-flag and NPC-script slips (s69, items 2.59 to 2.63)

The guide lanes' static finds, settled one by one: plain bugs fixed outright in game-fixes (`quests.rs`, no
setting), the rest reported with a reason. Sources: the current build (Ghidra on a project of Grimoire.exe, objdump), the
shipped scripts (`NPCnn.CS`, read in scratch), `GLOBAL.MAP` through `tools/re/world1_map.py` / `region.py`, and two
rig runs (s69, lane fix2, display :71, Quick Start + console WARP, memory read and poked with sudo). No script text
or map dump here; lines are given only as far as a fix replaces them.

## Machinery found on the way

- **NPC scripts are AngelScript source, compiled at every meeting.** The talk set-up 0x5DF470 asks the pack for
  type 0x2D entry N (the NPC number): length through `call 0x406A32` (→ 0x41DC70) at 0x5DF5A2, text through
  `call 0x40575E` (→ 0x4195C0) at 0x5DF5EF; it copies the text after a header of `const int` lines (0x4CEA00
  builds the constants, 0x4D69C0 adds the NPC's own; the header's line count goes to 0x6C36B4 so script errors
  report source lines) and builds it as "NPCSECTION" (0x4D6B00). These are the only reads of type 0x2D, so a
  corrected copy served at those two calls is what every meeting compiles. Script errors go to 0x4CE810
  ("Script Error" box, GameScript.cpp).
- **Natives used here** (wrapper → worker): `GetGlobal` 0x4D4000 → 0x5D84A0, `SetGlobal` 0x4D4020 → 0x5D8590
  (index 1..57); `Fight()` 0x4D44C0 only sets screen +0x336 and +0x337 (the fight comes after the handler
  returns); `IsAlive` 0x4D5C00 → 0x5DADF0 (NPC flags bit 0, or the party member's); `KilledByParty` 0x4D7EB0 →
  0x5EB0C0 (extension +0x8C == 1); `AttributeVersus(a, beat, bonus)` 0x4D53F0 → 0x5F1260: wins when
  1 + rand(attribute + bonus) ≥ beat (0x496450 = 1..n); `GetTalkerSkill(n)` 0x4D5280 → 0x5F0020 (skill n by its
  `@SKILLS` number, 0..200); `MultiChoice` returns the option's own number (1-based) whatever is greyed (inferred:
  the trainer scripts NPC21/NPC51 index their tables with it over sparse enable bits `[?]`); `PickRandomHoard`
  0x4D5A70 → 0x571CF0 returns how many items the party gained (party count after minus before; 0 with a full pack
  is inferred, not run `[?]`); `GetMouse(true)` 0x4D5840 and `TakeItem(item, ask)` 0x4D5EC0 (a yes/no question
  first) move the item into the NPC's stock (0x5EAA50).
- **Globals**: a bitset at `*(screen + 0x226)` (screen = `[0x6C36B8]`), bit n = `@GLOBALS` n
  (quest-journal.md had its storage as `[?]`). Bits via 0x613B70 / 0x613BD0 (`byte[n >> 3] & 1 << (n & 7)`).
- **Per-NPC script flags** (`Set`/`Get`/`Clear` → 0x5DA290): `*(screen + 0x22E) + npc × 0x1F0 + 0x90`, the NPCs'
  extension table, not the NPCDAT record at +0x222 (difficulty.md's "+0x90 of the NPC record" means this table).
- **NPC death** 0x5DBAC0(npc, a, by_party): clears flags bit 0, records the killer (0x5E9070: extension +0x8D,
  +0x8C = by_party). A meeting fight kill calls it with (npc, 0, 1) (0x5D4032); map action 64 with (npc, 0, 0).
- **Map actions** (act 0x57C620, switch table 0x58498C on action − 1): 8 (skill check, EXESKILCHEK, case at
  0x57F942) queues byte +6 on a pass and byte +5 on a failure and **returns the pass**; 39 (COMBOLOCK, 0x580956)
  queues the right or wrong tag and returns whether the combination was right; 11 (USEITEM, 0x57E37A) calls
  0x56D700(byte +5) on the held item: 0 keeps it, 1 takes one from its quantity, 2 a charge; 35 (ID2IDXY,
  0x57E7D5) calls 0x5600F0(cell, kind 0 = any, tag byte +5, value byte +6, field 6): every record of that tag on
  the cell gets the new tag (field 0..7 = kind, +1, action, word +3, +5, +6, tag, one-shot bit); 70 (SETGLOBAL,
  0x57EAAD) calls 0x5D8590 and returns 1 (the common exit 0x5847D1). A one-shot record is unlinked only when its
  act returns 1, so a failed check or a wrong combination can be tried again, and a SETGLOBAL one-shot is gone
  once it has run. The changed map records are carried in saved games (scene-script.md, "What a save
  keeps"), so an unlinked one-shot stays gone after a load.

## The fixes (game-fixes `quests.rs`, outright)

Script corrections (fragment must occur exactly once, else that NPC's script runs as stored, logged):

| NPC | Fix | Settled by |
| --- | --- | --- |
| 20 Shrike | `SetGlobal(cGLOBAL_CONACHUR_WAS_IMPRISONED,false)` at the hand-over → `true`; nothing else sets 42, and its readers (Ahriman's reaction table, lines 48/49 "you have delivered the criminal"; Shrike's own `Get_Conachur` call, which only acts while Elias is in the party) want it true after the hand-over | static; rig: script compiles and runs (meeting at (156, 33)) |
| 20 Shrike | Pagoda Key given at a meeting's end when task 3 was told **or solved**. `SpecialQuestHandler` finishes task 3 (sets bit 17) when the Mandarin is rumoured dead (global 31, set by Morraha, NPC35) or killed by another before the task is told, so bit 15 (told) never comes and the key (Shrike's own stock, line 105 "no thief can pick the lock on his gate") was never handed over | static; rig: compiles |
| 18 Q'Orl | `Checkpoint_Astral_Plane = 112` (Outworld Realms) → 111 (Astral Plane: his NPCDAT home, the Bottle Djinn's script). Old saves: a Q'Orl already sent to 112 is moved to 111 by the fix below | static; rig: compiles, meeting at (168, 54) |
| 18 Q'Orl (s70) | His old cell pulls him back: the doorway (169, 54) holds a repeatable 76 (clears away), the cell (168, 54) a repeatable 89, and the 89 case (0x581F4B; switch 0x58498C) writes the party's area (game +0xA387) into NPC +0x58 at 0x582043 before opening the meeting (0x40330F). His script moves him only while flag 3 (`Flag_Resides_On_Astral_Plane`) is clear, so he stayed in 129. Fix (npcs.rs, the NPC tick 0x5E5000, always on): NPCDAT still shipped (0x07000085, home 111), flag 3 set (extension +0x90), alive, not in the party, area ≠ 111 → area 111. The cell still calls him into a meeting there; also repairs saves (129, or 112 from an unfixed game) at the first step | rig s70 r6: freed, met in the cell: area 129 during the meeting, 111 after Exit (logged), then met at (131, 176); poked 129 / 112 with flag 3: 111 at the next turn; flag 3 clear: stays 129 |
| 15 Knok-Knok | Hive reward: gold 1,000 and exp 2,000 behind flag 10 (unused in his script); the fruit hand-out still retried until `PickRandomHoard` takes something (its result was the only done-test) | static; rig: compiles (meeting forced by pointing the cage's SUMMONNPC at him) |
| 32 Black Pierre | `bonushelp += tblContests[…LUT_SKILLAID]` (the skill *number* 14/31/35) → `GetTalkerSkill(…)`; a win sets its level flag (10..18, `contestbase + level − 1`) and, with all three levels, the contest's (7..9), which `PirateContest` already reads to grey options and to say lines 21..23. A change to play: a speaker without Deflection, Meditation or Accuracy now gets no bonus (was 14/31/35), so the joining contest is harder for them; a skilled one wins far more often. The gold contests are only reachable after joining (not joined, `OnEncounter` ends the talk), so winning them all can't lock the joining contest | static; rig: compiles; with global 18 set and the Kraken alive he talked (below) |
| 55 the Entity | `Item_World_Manager_Monthly = 390` (Bones Of Xerxes) → 690 (the magazine; lines 16/17 are about a magazine) | static (2.63 d) |

Quest globals, put right at the start of every meeting (inside the length call, before the script exists; every
reader of 18, 38 and 42 is an NPC script, so this also repairs saved games):

- **38 RESTORED_CRAB_TO_TIDAL_POOL** = the crab's reward has run: on cell (38, 176) the QUESTLOG 2161 record
  (tag 48, kept) is present and the one-shot SETGLOBAL (action 70, byte +5 = 35, tag 65) is gone. The pool's
  reward set 35 (RODE_SUNDIAL, read by nothing; the River of Time turtle (109, 68) sets 35 too, the Blackspike
  turtle (52, 23) 34) and the Sacred Pools' far gate (131, 138) sets 38 on stepping in, with text 170 (it says the party's
  fears about what lies under the Crusade Temple are confirmed), which has nothing to do with a crab. The only
  reader of 38 is Neriad (NPC29: thanks line 7, and the Shellhorn needs 38 and 39). Rig: stepping onto
  (131, 138) set 38 (read live: 1); the next meeting logged "set to the crab's deed (now false)".
  Recommendation (not done, inventing): the gate's text fits 41 FOUND_HORROR_SECRET, but 41 already has its
  setter at (142, 149) and gates Argosyre at (126, 137), so the gate is left setting 38 and the meeting check
  overrides it. Old saves: a 38 earned at the gate is taken back at the next meeting (unless the crab's reward
  has run); a Shellhorn already given stays given.
- **18 KILLED_KRAKEN** cleared while NPC 30 is alive (flags bit 0). NPC30's `OnEncounter` sets 18 right after
  `Fight()`, which only flags the fight, so fleeing or a lucky escape counted as the kill; readers NPC23
  (Nefarge attacks), NPC32 (Pierre: line 30 and a fight), NPC29, NPC31, Ahriman's table (Astral Stalker).
  A kill by the party clears bit 0 (0x5DBAC0 from 0x5D4032), so the flag then stays. Rig: 18 poked to 1, Kraken
  alive, Pierre met: logged "cleared", 18 read 0 after, Pierre talked instead of fighting.
- **42 CONACHUR_WAS_IMPRISONED** set when Shrike's flag 8 (`Flag_Imprisoned_Conachur`) is set (old saves).

## Not fixed, with the reason

- **2.63 (b) Eldritch Puzzle Box** (O4): by design. The slot at (176, 93) (USEITEM 396, byte +5 = 1, tag 48)
  does take the box, then runs tag 61: the COMBOLOCK (action 39, one-shot) and ID2IDXY (action 35, byte +5 = 61,
  byte +6 = 42, one-shot). A wrong combination returns 0, so the lock stays, and action 35 then moves it to
  tag 42, the tag of the slot's wall object (kind 2) and its EXECTRL: from then on the lock is tried again from
  the wall, without the box. A fix written for it in this lane (box kept) was dropped once action 35 was read.
  Not rig-run (using an item on that slot needs more UI than the rig has).

- **2.60 (c) Khan Raji's 10,000 gold** (C5): `Gold_Reward_For_Library_Quest`, `Flag_Completed_Library_Quest` and
  `Flag_Rewarded_With_Gold_Library_Quest` are defined and never used; the "library quest" is only "look at the
  mosaic" (global 56) and has no hand-in. Unfinished content: recommend leaving it (a reward would be invented).
- **2.60 (d) Treasury Key** (K21): accepted rescue → the key (and `Rewarded_With_Gold` set, so no gold); not
  accepted → 25,000 gold and no key. Alternatives by design; the Khan carries the key (NPCDAT), and his line 23
  ("the treasury key has … disappeared") shows the writers expected it to be stolen. Not a soft-lock as far as
  the data goes `[?]` (stealing it not tried on the rig).
- **2.60 (e) Moongate Crystal** (K2): task 3 is to "confiscate" it (the script's own header); `GetMouse(true)`
  puts it in Shrike's stock, as the Wolfshead Ring and Roc's Egg of tasks 1 and 2. By design; after it the
  party has no crystal for the eight moongate slots unless it steals it back `[?]`. Recommendation: say so in the
  guide.
- **2.61 (a) Observatory globe (83, 107)** (G7): TOGGLEBOOL 2055 where the neighbour pattern suggests 3073; the
  puzzle stays solvable and the Mandarin's own text says the crystals "can never be synchronized". Changing it
  would change a solution players already use: left.
- **2.61 (d) Skull Belfry SIGNALED_KING** (S15): read only by Ahriman's reaction table (lines 43..45, a remark,
  Amity −1). Unfinished content, harmless: left.
- **2.61 (e) five skulls**: writing slip, does not block play: left. Rig s70 (lane r1): the gate controller at (57, 29) (kind 22, tags 49..54) counted 50..53 for four skulls with the gate shut; the fifth made 54 and stepping onto (57, 29) (EXECTRL) ran GATERAISE.
- **2.62 (c) Tabernacle door (9, 90)**: Philchit's grounding hint is gated on 39 HEALED_NICK where 29
  PICKED_TEMPLE_GOLDEN_LOCK fits; cosmetic (a hint line), left.
- **2.63 (a) Pendulum Hall tablets** (B1): Ahriman's ACTION_TAKE first asks "Are you prepared to surrender the
  [itm] to me now?" (line 2, `TakeItem(item, 2)`); refusing starts a fight. Yes moves the tablet into his stock
  (0x4D5EC0 → 0x5EAA50, which writes the NPC's carried list at world stock +0x150, not the shop list at +0xB0).
  **Settled on the rig (s69 rig lane, runs 3 and 4): not a soft-lock.** He leaves right after the hand-over; at
  the next meeting a STEAL took the LACHESIS back and emptied his list. STEAL (0x5E76A0) takes from the carried
  list when the shop list is empty (his is), passing random(1..Robbery + AGI/10 + Charm) against
  max(10, NPCDAT +0x15 + attitude +1): his +0x15 is 0, so 10. What his death drops was not seen (the party lost
  the fight). The same route returns Shrike's keys and the Moongate Crystal (K1, K2) and the Khan's Treasury Key
  (K21).
- **2.63 (c) Eye of Nerukzan** (N3): the Inspection check (action 8, one-shot, tag 50) returns 0 on a failure,
  so the record stays and the orb can be touched again. Not a bug.
- **2.63 (e) Zyrinx / Nebulon numbers** in NPC38 (`NPC_Nebulon = 53`, `NPC_Zyrinx = 54`, swapped against
  `@NPCS`): neither constant is used anywhere in the script. No effect: left.
- **2.63 (f) 3rd Coil (108) neighbour list** names itself (CHKPOINT.DBS +7..+0xD = 0, 57, 108; areas 67 and 97
  do the same): only the NPCs' area walk uses the list, and no NPC is known to walk the Bahomet tower `[?]`
  (not checked NPC by NPC). Left.
- **2.63 (g)**: the game ends right after Nebulon's hand-over: left.
