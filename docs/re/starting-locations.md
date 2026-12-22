# Starting locations and their items (2.107, s102)

Public issue #1: a player restarted with several starts to collect each start's own item. Traced in the exe
and in `GLOBAL.MAP` (`tools/re/world2_map.py
GAME cell X Y`). Addresses at the image base 0x400000.

## The choice: a setting, open to every party

- **GAME START** is a row of the Configuration screen (main menu or game menu → SETTINGS; option table built at
  0x675F50): field 0xF of the game.cfg record at 0x6C34C0, so **game.cfg +0x3C, global 0x6C34FC**. Default 1
  (0x49A000 writes `param_1[0xf] = 1`). Value list 0x6B3B78 (0x44-byte entries: value, next value, name):
  1 THE SHRINE → 2 WILDERNESS → 3 EERIE WASTES → 4 IMPRISONED → 5 SANCTUARY → 1.
- **Nothing gates it.** The setting is a plain game.cfg value, not part of the save; party makeup, race and
  profession play no part. Its only readers are the three calls in the main-menu dispatcher 0x4CC060 (Quick
  Start at 0x4CC157, new game from the Character Library at 0x4CC306, new game at 0x4CC40A), each passing it to
  0x58B110.
- **0x58B110(choice)** (thiscall) scans every cell (x, y in 0..0xB3) for a cell special (cell byte +0xB, the
  special's record at map +0x279C + (special + 0x100) × 12) whose byte +0 bit 0 is set and whose byte +7 equals
  the choice; it puts the party there (+0x14 x, +0x18 y) facing byte +9 (+0x20) and returns 1. The five such
  specials in the shipped map:

| Choice | Name | Cell | Facing | Area |
| --- | --- | --- | --- | --- |
| 1 | THE SHRINE | (3, 12) | 0 | Briarpatch Woods |
| 2 | WILDERNESS | (1, 17) | 2 | Gardens of MidKnight |
| 3 | EERIE WASTES | (131, 18) | 1 | Eerie Wastes |
| 4 | IMPRISONED | (177, 142) | 3 | Crowl Prison |
| 5 | SANCTUARY | (155, 145) | 0 | Sanctuary |

- **Quick Start follows GAME START too** (rig s102: with WILDERNESS it woke in the Gardens of MidKnight at
  (1, 17) and got the key; with EERIE WASTES, IMPRISONED, SANCTUARY at those cells). The older guide line
  "Quick Start always begins at the Briarpatch Woods" came from runs with the default THE SHRINE; corrected.

## Where the start items come from: map records, once, at a new game

- At every game start 0x5A3E70 (new game, Quick Start, a loaded save), at 0x5A405F..0x5A40A5: when the clock
  object's first dword (`[[screen + 0x4F5]]`, through 0x4DA5A0) is 1 `[?]` (seen as "new game"), the game runs
  0x584E80(party cell `game + 0xA37F`, tag 0x21 = 33, kind 0x14 = 20, −1) on the party's cell, then adds a
  history entry 0x5E97D0(0, 0xD, 0, 0x32, 1, game + 0xA387) `[?]`. That call (at **0x5A4085**) is the only
  place kind-20 records run.
- So a start's items are **kind-20 records, tag 33 one-shot (bit 7), on the start cell**. All seven kind-20
  records in the map:

| Cell | Record | Action | Argument |
| --- | --- | --- | --- |
| (3, 12) THE SHRINE | 122, 1087 | QUESTLOG 50; GETITEM | item **572 Owl Figurine** |
| (1, 17) WILDERNESS | 1093, 1094 | QUESTLOG 50; GETITEM | item **674 Key of the Ancients** |
| (131, 18) EERIE WASTES | 1098 | QUESTLOG 326 | — |
| (177, 142) IMPRISONED | 1251 | QUESTLOG 328 | — |
| (155, 145) SANCTUARY | 1256 | QUESTLOG 329 | — |

- **GETITEM (action 75, 0x57C620 case 0x4A at 0x580BF4..0x580C56):** slot = 0x5F5770 (thiscall game
  `[0x6C34B0]`: the first empty of the party's 100 item slots at game + 0x48F0, 8 bytes each; −1 when full,
  which the game only asserts against), then 0x5F58F0(id, slot) (thiscall game, `ret 8`: builds the item
  through 0x501950 and sets the slot's critical bit 24 from the critical list at game + 0x8BE2), then the
  bar refreshes 0x508900 and 0x5088C0 on `[screen + 0x1B4]`.
- **QUESTLOG (action 66, case 0x41):** the start's journal entry (the wake-up story), no item.
- **What else only one start reaches** (searched: every map record of the three start areas, the 64 `.CS`
  scripts, NPCDAT's carried items, the 147 TREASURE.DBS tables, SUPERMIX):
  - **572 Owl Figurine:** only the SHRINE GETITEM. NPC02.CS only reacts to it being shown. Used at the Shrine of
    the Raptor (27, 6: USEITEM, VPITEM).
  - **674 Key of the Ancients:** the WILDERNESS GETITEM, and Princess Dahlia (NPC 45) carries one (NPCDAT). Used
    at the Imperial Treasure Keep (83, 66: USEITEM).
  - **675 Skull of Hathor-Sogg:** the Eerie Wastes (area 176) can only be reached as a start; the way out at
    (127, 18) is one way to Crowl. Its only content is the skull: LOADITEM at (132, 16) (kind 9, D3 36, tag 84
    one-shot) puts the kind-10 record tag 36 (item 675, count 1) on the floor when stepped on. No table or
    script holds it. Used on the Pedestal of the Skull (Temple of Hathor-Sogg) and a second pedestal.
  - **The Sanctuary** (area 181, under Crowl): its way in from the village, a hatch on the floor of the cellar
    (38, 10), appears only after a step on (163, 144) inside: two tag-33 one-shot kind-9 records there, ALTERCGX
    (D1 0x0A26 = x 38, y 10 as y << 8 | x, layer 5, picture 27; case 0x18 of 0x57C620, an absolute cell, redraw
    only when it is the party's cell, no sound with byte +1 = 0) and CGXTHREAD (D1 0x0A27 = (39, 10), layer 1).
    So only a SANCTUARY party ever gets in. It holds a chest (HOARD table 57, (155, 147)), the stone head that
    identifies ten times, the password windows that teach skills (ADDSKILL), 1 000 exp at (161, 148).
  - Crowl Prison is reached from the Armory too (its Moravia Key 676 is not exclusive). THE SHRINE and
    WILDERNESS lie in ordinary areas.
- A record left on a start cell the party did not use stays linked, but nothing runs kind 20 again after the
  new game. Rig (s102): the clock object's first dword is 2 once the game is running (1 only at the new game's
  start run) `[?]` what else sets it.

## So what "full access" means

All five starts are already open to every party under SETTINGS → GAME START (the player may not know). What
one game cannot have without restarting: the Owl Figurine (THE SHRINE), the Key of the Ancients (WILDERNESS,
or Dahlia), the Skull of Hathor-Sogg (EERIE WASTES) and the way into the Sanctuary (SANCTUARY).

## The option (2.107): game-fixes `all_starts`, off by default

- The call at 0x5A4085 (`E8 8D 4E E6 FF` to the thunk 0x408F17, checked) goes to `starts.rs` `run` (thiscall,
  the same four arguments). Before the game's run it notes whether the party's cell still holds a linked kind-20
  tag-33 record (only a new game's start run sees one). After it, when so:
  - every other start cell's kind-20 tag-33 GETITEM item is given as GETITEM gives it (0x5F5770, 0x5F58F0,
    then 0x508900 and 0x5088C0 on `[screen + 0x1B4]`), and that record is unlinked from its cell as 0x5602F0
    does, so the saved map never offers it again; no free slot: not given, logged, the record kept (defensive only: a new party never has 100 items at
    this point);
  - unless the party's cell is in the Eerie Wastes' area, the skull is given the same way (from the kind-10
    record the LOADITEM loads) and the LOADITEM record unlinked;
  - unless the party's cell is in the Sanctuary's area, the game's own step events of (163, 144) run
    (0x584E80(cell, 33, 9, −1)): the hatch at (38, 10) is open from the start.
  - The other starts' journal entries (QUESTLOG) are not added.

## Rig (s102, display :136, scratch copy)

- **3440x1440, option on:** Library party (one created character) THE SHRINE: 572 from the start, 674 and 675
  given, hatch opened; WILDERNESS: 674, then 572 and 675, hatch. Quick Start WILDERNESS: the same three. With
  that party: `WARP 38 10`, a fight with two bugs, step onto (38, 10), click the floor: down the ladder into the
  Sanctuary. Saved on (3, 12), quit, loaded: the same three items, no "start events" log line (the wrapper is
  not called on a load), cell (38, 10) byte +4 still 27; walked onto the hatch, down into the Sanctuary, clicked
  the ladder: back up in the Village of Crowl.
- Live chains after a SHRINE Quick Start: (3, 12) empty (the game's own run), (1, 17) only its QUESTLOG 1093
  (prev −3061 = the head), (132, 16) 1248 → 1265 → 1250 with the LOADITEM 1249 gone, (163, 144) empty.
- **1920x1080, option on:** Quick Start EERIE WASTES: 572, 674, hatch, no skull (it lies on the floor there);
  SANCTUARY: 572, 674, 675, no hatch run; IMPRISONED: all three and the hatch.
- **3440x1440, option off:** Quick Start THE SHRINE: only 572; cell (38, 10) byte +4 = 0 and (163, 144) still
  heads record 1262. No log line from the option, the call at 0x5A4085 untouched.
- No UI: nothing to check at the 4:3 layout. Saves are not changed in form (the map the save already carries).
