# Difficulty level (s50, PLAN 2.26)

The user's s27 request to change the difficulty during a game (community NR3: a player asked whether it can be
changed without restarting, having tried every grade and felt no difference; another, in 2024, said it can't be
changed afterwards). Traced in the exe and checked on the rig. Addresses at the image base 0x400000.

**In short:** the setting can be changed mid-game (game menu → SETTINGS, no lock), but a bug kept fights from taking
it as set: the first came out one level lower, each later one lower again, down to NOVICE and back. Fixed in game-fixes
(`fight_difficulty`, on). NPC stats used to keep the level the game began with; with game-fixes `npc_difficulty`
(an option, on; s51) they follow the setting too (below, "NPCs").

## Where it lives

- Configuration option table (built at 0x675F50, entries at 0x6C27B0: field, value list, label; keywords.md):
  DIFFICULTY LEVEL is **field 3 → game.cfg +0x0C** (global 0x6C34CC), value list 0x6B33B8: 0 NOVICE (the
  default), 1 VETERAN, 2 ADVANCED, 3 MASTER, 4 SUPERHERO.
- A game.cfg setting, **not part of the save**.
- The Configuration screen (0x58E170, from the main menu and from the game menu's SETTINGS while playing) builds
  every row the same way (0x4984E0, 0x498460, 0x4992A0); no row is locked during a game. ACCEPT copies the
  dialog's record over 0x6C34C0 and writes game.cfg.

## What reads it

Every use goes through 0x569DE0(min, max, d × 20) = min + 0x41DD50(r, d × 20) with r = 0x496450(max − min):
0x496450(n) = 1 + rand() % n (0 when n < 1), 0x41DD50(a, b) = a × b / 100 (signed, truncated). So the value is
min + r × d × 20 / 100 with r in 1..max − min: **NOVICE always gives the minimum**, SUPERHERO up to min + 80 % of
the spread.

- **Fights:** the fight's level is game +0x2AA (the game object, the one whose +0x222 is the NPC table). The fight
  set-up 0x5C4FF0 (thiscall; kind, …, argument 4 = the encounter's own level + 1 or 0, …) fills it only while it
  is negative: argument 4 − 1, else the setting. It passes +0x2AA on (0x5C5780 → 0x5C57E0), and 0x5C57E0 expects
  the caller's form: it resets +0x2AA to −1 (0x5C4ED0 → 0x5C4DB0), takes argument − 1 when it is ≥ 1, else the
  setting, and stores that. The level then sets the fight's monster cap +0x266 = 0x569DE0(6, 24, level × 20)
  (0x5C57E0), each group's size from the monster record's +0x26..+0x28 (0x5CA6A0, adding a group) and two more
  monster rolls (0x5CAD10, 0x5CB9E0).
- **The bug:** 0x5C4FF0 passes the resolved level, which 0x5C57E0 reads as level + 1, so the first fight comes out
  one below the setting. And only the world's creation (0x56A390 → 0x5C4DB0) and 0x5C57E0 set +0x2AA to −1, with
  0x5C57E0 storing the level right after; so from the second fight of a session on, 0x5C4FF0 skips the setting
  and passes the last level. Each fight comes out one lower than the last, down to NOVICE, and the
  next takes the setting again: MASTER gave 2, 1, 0, 3, 2, 1, 0, 3 …, VETERAN 0, 1, 0, 1 …, NOVICE 0. A change
  in SETTINGS shows only when the cycle comes back to the setting. That explains "no difference".
- **The fix** (game-fixes `fight_difficulty`, docs in `mods/game-fixes/src/difficulty.rs`): the block at
  0x5C51DB is rewritten so every fight takes argument 4 (≥ 1) or the setting + 1 into the routine's temporary
  [ebp−0xCC], stores the level in +0x2AA as before, and the push at 0x5C5237 hands the temporary to 0x5C57E0.
- 0x574810 (the lock trap spell, docs/re/skills.md; s107 rig: a trapped chest's bees and its saving-throw lines ran
  inside it; earlier read here as an encounter roll): a roll from the table entry's +0x20 / +0x30 bytes with the
  setting (read live), times 10, passed to 0x5BB090 (the trap spell's strength `[?]`).
- 0x5DBDC0 (five reads), called once from 0x56A390 when the world is made (new game): each NPC's live record
  (world +0x22E, 0x1F0 each) gets hit points and four other values rolled from its monster type. These are saved
  with the game, so without the option **NPC stats keep the level the game began with**. See "NPCs".

## NPCs (s51, game-fixes `npc_difficulty`)

**The roll.** 0x5DBDC0 (thiscall on the world object, the global [0x6C36B8] that 0x4CEA00 sets for each world;
0x56A390 is the world's constructor, 0x56B520 its destructor): for NPC i in 1..63 whose table byte +0 (world
+0x222 + i × 0x94; the `MONSTERS.DBS` type) is set, with the type record 0x566340(0x12, 0, 0xAA, type) (what
0x533670 wraps), five 0x569DE0 rolls at DIFFICULTY LEVEL into the live record L = world +0x22E + i × 0x1F0:

| Live record | Type record min / max | What (character slot it is copied to) |
| --- | --- | --- |
| short +0x02 max, +0x00 current (set equal) | +0x22 / +0x24 | hit points (character +0x4F / +0x4B, condition 1) |
| short +0x0A max, +0x08 current | +0x1E / +0x20 | magic (character +0x70 / +0x6C, condition 4) |
| short +0x06 max, +0x04 current | +0x2E / +0x30 | vitality (character +0x65 / +0x61, condition 3) |
| byte +0x8E | +0x2A / +0x2C | level (character +0x2E) |
| byte +0x8F | +0x06 / +0x08 | INT base (character +0x199, attribute 1) |

Names from the two copies between an NPC and a character record: 0x5DC4D0 (NPC → the fight/meeting combatant,
from 0x5CB9E0 when the encounter is an NPC) and 0x5DC5E0 (back: from 0x5DC740 at the end of a meeting, and from
the dismissal 0x5DBC30). Current vs maximum: behaviour 5 (0x5DDE00, resting) sets +0x00 = +0x02, +0x04 = +0x06,
+0x08 = +0x0A; so the even offsets are current. The same routine adds each NPC's +0x02 into its group record
(world +0x242 + g × 0x4E, g = table byte +0x2C; dword +6 the sum, dword +0xA a copy); no shipped NPC has a group
(all +0x2C are 0 on the rig) and nothing but 0x5DBDC0 and save/load touches those dwords. The whole 0x7C00 bytes
(64 × 0x1F0) are saved and loaded (0x58D220, 0x58DA30).

**Joined NPCs.** Recruiting 0x5E52F0 sets flag bit 30 and writes a non-zero value into live dword +0xA3 (the
character id the join hands out, s53 below);
three routines assert +0xA3 ≠ 0 when bit 30 is set (0x5DAD00, 0x5DADF0, 0x5DB090). Nothing else writes +0xA3
(byte scan of the exe for that displacement), and the dismissal 0x5DBC30 clears bit 30 (sets bit 31) but not +0xA3, after
copying the character's stats back (0x5DC5E0). So **+0xA3 ≠ 0 marks an NPC that has joined at least once**, and
its stats are the party member's from then on. Shown on the rig with a real recruit and dismissal, through save
and load (s52, below).

**Where the level lives (the design question).** The level NPCs were rolled at is stored nowhere: the setting is
game.cfg only, the save has no field for it, and a player can change it at the main menu or load a save begun at
another level, so "the setting before ACCEPT" is not the NPCs' level. Options checked:
- (a) a spare field in the save: the live record has no field known to be free (bytes +0x90..+0xAF are zero on a
  fresh game, but +0x90 is the NPC's script flag bitset, 0x613B70/0x613BD0 via 0x5DA1B0/0x5DA290 and +0xA3/+0xA7 are used; proving a byte unused
  means every access with the 0x1F0 stride), and a stored level would still need a per-NPC roll to go up from
  NOVICE, where the roll is lost (always the minimum). Rejected.
- (b) a sidecar file in `mods\` keyed per save: saves have no stable identity (slots are reused, Quick Start has
  no file, a save copied or deleted outside the game leaves the sidecar wrong), and it has the same NOVICE problem.
  Rejected.
- (c) **stateless** (chosen): stats = f(type range, current level, a fixed roll per NPC and value). The roll is a
  hash of the NPC's number and the value's slot, reduced to the game's own 1..max − min, put through the game's
  formula. Idempotent (the same level always gives the same stats; down and back up restores them exactly), no
  reroll fishing, works up from NOVICE and in any save. **Cost: the game's own rolls are replaced once by the
  fixed ones, within the same range** (a save made before the option gets new values at its first load even at
  the same level).

**The option.** Applied at every game start (0x5A3E70: new game, Quick Start, a loaded save; after the world is
loaded) and on ACCEPT in Configuration (the call at 0x58E262 that writes game.cfg, the setting already stored),
only while a game is in progress (the world recorded at game start, forgotten in its destructor 0x56B520; at the
main menu ACCEPT leaves NPCs alone and the next load applies). Per NPC: skipped when the type is 0, bit 30 is set
or +0xA3 ≠ 0. The three maxima, level and INT are set; each current keeps its share of the maximum (full stays
full, a current of 0 or below stays as it is: no NPC is healed, killed or raised by a settings change). Dead NPCs
(flag bit 0 clear) are set too: skipping them was the first plan, but the four that start dead and come back from their
bones (Xerxes, Paladar, Mistral, Medea) hold full stats while dead, and skipping them would leave them at the
new game's level until the first apply after they are raised (a choice open to review). Group dwords get
the same change in hit points. When the player joins an NPC, the character is made from the meeting's combatant,
which 0x5DC4D0 filled from these values, so a recruit also starts at the current level's stats.
- SETTINGS during a meeting: 0x5DC740 copies the combatant back over the NPC at the meeting's end, so an ACCEPT
  in the middle of one would be undone for that NPC until the next apply. **SETTINGS cannot be opened during a
  meeting** (s53, static and rig, below), so the case does not arise; no change needed.
- Not covered: the stats a joined NPC's character got (that is a party member), and 0x574810's roll (the lock trap spell's strength `[?]`).

## Rig (s51, `npc_difficulty`)

Quick Start, scratch copy, every NPC compared with the expected value (`MONSTERS.DBS` ranges, the same hash):
- NOVICE: "0 NPC(s) changed" at game start (the game's own minimum; also confirms the type record offsets for all
  63). SETTINGS → MASTER, ACCEPT: 60 changed, all 61 checked NPCs as expected and in range; an NPC poked to
  13/26 HP became 16/32, one with vitality 150/300 152/304, a dead one with HP 0 kept 0.
- New game at MASTER: 62 changed at game start, all in range; NPCs 19 and 48 (start dead) current = max.
- Saved at MASTER (NPC 1 hurt to 10/32), quit, game.cfg set to NOVICE, loaded: 62 changed, all at NOVICE, NPC 1
  8/26; SETTINGS → MASTER again: every NPC exactly as in the first MASTER dump, NPC 1 back to 10/32.
- Joins were only simulated in s51 (NPC 3 poked with bit 30 and +0xA3, NPC 4 with +0xA3 only; both untouched by
  ACCEPT, save and load; a poke of bit 30 without +0xA3 trips the game's own assert at rpggamec.cpp 1148, 0x5DADF0,
  a state the game never makes). The real recruit and dismissal are below (s52).

## Rig (s52, `npc_difficulty` with a real recruit and dismissal)

Quick Start (game.cfg NOVICE), scratch copy. Kroondergraf (NPC 51, type 251, flags 0x0300009F, can join): console
`SUPACHEETA`, `WARP 94 146`, turn to face 2, step onto (94, 147); Return through his text until "FRIENDLY" shows
(the pop-up doesn't open before); right-click Flint's action icon (game 170, 42) → RECRUIT (140, 161) (the
meeting's pop-up: TALK, BUY, SELL, USE, SPELL, HEAL NPC, STEAL, RECRUIT); the party is full, so "REMOVE WHO FROM
PARTY?" → Lucia's portrait (958, 640) → DISMISS (512, 362) → TAKE ALL ITEMS (652, 723). Dismissal: right-click his
portrait (965, 630) → DISMISS FOREVER (905, 692) → DISMISS SAGE "KROONDERGRAF" (512, 362) ("KROONDERGRAF LEAVES
PARTY AND GOES TO KROONDERGRAF'S HOLLOW"), TAKE ALL ITEMS. Game menu: Escape with the pointer over the view,
SETTINGS (512, 466), DIFFICULTY LEVEL row (347, 346) one step per click, ACCEPT (322, 695). Stats read
from the live record (`tools/test/npcstat.py`), expected values from `MONSTERS.DBS` and the mod's hash
(`tools/test/npcexp.py`; NPC 1 matched it at every level). His type gives HP 300..360, vitality 500..600, magic
999, level 10..16, INT 60..70, so the mod would set 300/500/10/60 at NOVICE, 320/510/11/62 at ADVANCED,
330/516/11/63 at MASTER, 340/521/12/64 at SUPERHERO.
- **The markers are set by recruiting and kept after a dismissal, as assumed.** Met: flags 0x8300009F (bit 31,
  away, set by the meeting), +0xA3 = 0. Recruited: 0xC300009F (bit 30 added), **+0xA3 = 0x0F**; the party member
  has record +0x3F7 = 51, level 10, HP 300/300, magic 999. Dismissed: **0x8300009F (bit 30 cleared, bit 31 kept),
  +0xA3 still 0x0F**; the character, hurt to 250/300 before (poked), was copied back: live HP 250/300.
- In the party, SETTINGS → MASTER, ACCEPT: "61 NPC(s) changed" (NPC 1 26/26 → 32/32), NPC 51 kept 300/500/10/60
  (330/516/11/63 if it had been set), the party member unchanged. Saved there.
- Dismissed, ACCEPT NOVICE and then SUPERHERO: 61 changed each time, NPC 51 kept 250/300, 500, 999, 10, 60 (the
  NOVICE step shows nothing for him, his NOVICE values are his own; the SUPERHERO one and the ADVANCED load below
  are the ones that show the skip).
  Saved at SUPERHERO, quit to the menu, loaded at SUPERHERO: 0 changed (same level), NPC 51 the same, +0xA3 0x0F,
  bit 30 clear.
- The recruited save (MASTER) loaded at SUPERHERO: 61 changed, NPC 51 0xC300009F, +0xA3 0x0F, 300/300 untouched,
  the party member 300/300, magic 999.
- The dismissed save loaded at ADVANCED (set at the main menu): 61 changed (NPC 1 30/30), NPC 51 kept 250/300 (the
  mod would give 320/510/11/62).
- No asserts in grimoire.log. +0xA3 read 0x0F here while the party member's record dword 0 read 8 (then 0x10 after
  the load): the party renumbers its ids (s53 below), so the two need not match; the mod tests +0xA3 only for
  non-zero. Script and item joins: s53 below (there are none; every join is this RECRUIT).

## s53: SETTINGS cannot be opened during a meeting (static and rig)

- **Static.** Configuration 0x58E170 (and so the ACCEPT hook at 0x58E262) has two callers: the game menu
  0x58E6C0 and the exploring pass 0x5A3900 (F9). The game menu's callers are the panel-button switch 0x598BE0
  (dice icon) and 0x5A3900 (F5); 0x598BE0's only caller is 0x5A3900; 0x5A3900's only caller is 0x5A3890 (play
  mode game +0x30E = 0), whose only caller is the top-level game loop 0x5A4140. Every rel32 call or jump to these
  functions and their thunks in `.text`, and any absolute pointer to them in the file, was scanned: none other.
  The meeting is one synchronous call: 0x5C57E0 builds the encounter (0x5C598D → 0x5CA6A0 → 0x5CB9E0,
  rpggameb.cpp, which fills the combatant with 0x5DC4D0), waits (0x5A2340(1000)), then runs 0x5DC6F0 → the
  meeting loop 0x5E0A20, which loops (pump, portraits, action icons 0x597840, BATTLE/BRIBE/EXIT 0x5EFD50, the
  frame 0x5A1D70) until +0x337 is set and calls 0x5DC740 before it returns. None of this calls 0x5A3890 or
  anything on the path to Configuration, so the exploring pass does not run between the fill and the copy-back.
  The other caller of 0x5DC740, 0x5E52F0, is the dismissal (rpggamec.cpp ~0x16C5), one synchronous call.
  escape-back's Escape and key-map's keys act in the exploring pass hook only.
- **Rig** (Quick Start, NOVICE; the s52 recipe to Kroondergraf). xdotool's F-key presses do not reach the game on
  this rig (no key-map log, no effect even while exploring); raw XTEST keycodes do (`tools/test/xk.py k 75` = F9,
  71 = F5, 69 = F3, 9 = Escape). Controls while exploring: F9 opens Configuration (key-map logs "first
  configuration key"), the dice icon opens the game menu, F3 the map. In the meeting (play mode `[0x6C34B0] +
  0x4C10` = 3, NPC 51 flags 0x8300009F), at "I am Kroondergraf." and again at "FRIENDLY": F9, F5, Escape (pointer
  over the view, and over the lower panel), the dice icon (greyed; left and right click): nothing opens, key-map
  logs no key. The action icon's pop-up lists TALK, BUY, SELL, USE, SPELL, HEAL NPC, STEAL, RECRUIT (no
  settings). Before the meeting, at the "There is a campfire ..." text (mode 0, NPC flags 0x0300009F, bit 31 not
  yet set): F9 and the dice icon do nothing either (the text box is modal). After EXIT and the closing text, the
  same keys work again. NPC 51 kept 300/500/999/10/60 throughout.

## s53 results (join routes and +0xA3, static)

**Every join is the meeting's RECRUIT.** The only code that sets flag bit 30 in the NPC table (world +0x222,
stride 0x94, dword +1) is 0x5E52F0: a scan of every store to that dword (each read-modify-write's mask listed)
finds bit 30 set only by the `or 0x40000000` at 0x5E5FDB (store 0x5E5FF9) and cleared only at 0x5DBC7D (the
dismissal); the other immediate `or`s set bits 0, 5, 13 or 31, and the 31 bit-field assignments (`and ~bit` then a
variable `or`: 0x5DB07D, 0x5DBCEC, 0x5DEA19..0x5DF22A, 0x5DF2A9, and 0x5E52DE for `SetRecruitable`) cover every bit
but 30 and 31. No other instruction form writes that dword (whole-table copies are only the world's creation and
save/load). 0x5E52F0 has one
caller, 0x593360 (RECRUIT), reached only from the meeting action dispatcher 0x594370 case 0xF (callers 0x594CF0 and
0x597840, the party action handlers); no pointer to any of these is stored as data. On the party side, the game
recognises an NPC member by character flags bits 4..5 = 3 and +0x3F7 = NPC number (0x5F7370, 0x596650): +0x3F7 is
written only at 0x5E5F80 (inside 0x5E52F0), and `or 0x30` on character +0x18 only there and in 0x549BD0 (the
meeting's combatant, which reaches the party only through 0x5E52F0). The party-add 0x5F56E0 has three other
callers: 0x4EA700 and 0x57A7C0 add characters from a 0x43C-record list, not from the NPC table (and an NPC that
was ever in the party keeps +0xA3 ≠ 0 whatever happens to its character, see below). Script functions (prototype strings
in the exe, wrappers in 0x4D4xxx): `Discharge` (0x4D5BA0 → the dismissal 0x595B70), `SetRecruitable` (0x4D7870 → 0x5E5290: flag bit 1),
`EgoRecruitExists`/`FindPartyNPC`/`InParty` (queries), `Resurrector` (the bones meeting 0x5BF290), `SummonStalker`
(0x5DB910: NPC 63 made alive, placed and healed; no join). None joins. The summoning items (0x56E380, the Egos) and
the bones only open a meeting; the Codex Troll's script has no join either. So scripts and items reach a join only
through RECRUIT, which sets bit 30 and +0xA3 together; the skip test cannot miss a party member, and no route
needs its own rig check (the s52 recruit is the one route). The three s52 "not tried" cases follow from the same
code: **other NPCs and recruits at other levels** take the same single success path of 0x5E52F0, whose bit-30 and
+0xA3 stores are unconditional and not tied to an NPC or to the level; **meeting him again after a dismissal**:
bit 30 is clear but +0xA3 stays set (nothing clears it), so the mod still skips him, and a second RECRUIT runs the
same code (DISMISS FOREVER itself: docs/re/npcs.md, Joining and leaving).

**What +0xA3 holds.** The character id the join gives the new party member: 0x5F5E90 increments the counter at
party +0xEFB1 until no party slot holds that id (0x5F5E30); 0x5E52F0 stores it in the character's dword +0 and in
NPC +0xA3, and once (0x5E6164) copies +0xA3 into world +0x29E, the meeting's combatant id, so the end of that
meeting points at the new member. After that the party renumbers: 0x58CC90 zeroes the counter and gives
every slot a fresh id (0x5F5F50), called from the dismissal 0x595B70, the roster add 0x57A7C0 and 0x569F50,
0x58CD50, 0x5C4F60; so +0xA3 goes stale (the s52 8 / 0x0F / 0x10). Every access to +0xA3 in the exe (five, a
displacement scan) is that write, that copy and the three asserts ≠ 0 (0x5DAD00, 0x5DADF0, 0x5DB090); those find
the member by NPC number (0x5F7370), not by id. Nothing clears it (the dismissal 0x5DBC30 leaves it). The bitset at
+0x90 (script `Set`/`Clear`/`SetFlag`/`ClearFlag` → 0x5DA290, index unchecked) would reach +0xA3 at index 152; the
shipped NPC scripts (`NPCnn.CS` in the pack) use at most 84 (NPC23, 40 + 4 × 11; constants max 64). So for
`npc_difficulty` +0xA3 is only a "has joined once" marker and its value does not matter (NPC61's wishes: 64 + 0..7).
A spill into +0xA3 could only make the mod skip an NPC wrongly, never miss a party member.
Recipe: `objdump -d -M intel Grimoire.exe`, then a script over the stores to `[reg+reg*1+0x1]` with `0x222` and
`imul 0x94` in the 14 lines before (listing the and/or masks), the `+0xa3]` and `+0x3f7]` displacements, and the
callers of the thunks of 0x5E52F0, 0x5F56E0, 0x5F5E90, 0x58CC90; script prototypes are strings in the exe, each
registered right after a `push` of its wrapper's thunk; `tools/re/rsf.py`'s `Pack` over the `*.CS` entries for the
`Set`/`Clear` arguments (scratch only, no script text in the repo).

## Rig (s50)

- Quick Start, game menu → SETTINGS: DIFFICULTY LEVEL showed NOVICE and changed like any row (two clicks →
  ADVANCED); ACCEPT wrote 2 to game.cfg +0x0C.
- With the fix, MASTER (3) in game.cfg, Quick Start: game +0x2AA was −1 before the first fight and 3 in it (the
  unfixed game gives 2 there), cap +0x266 8; three groups of hummingbirds, 3 + 4 + 1 = 8. A second fight was not
  reached (the rig's `orders.sh` can't answer a three-group target list); with the fix every fight goes through
  the same path, the old `jge` that skipped it is gone.
