# Equipping without the pointer (PLAN 2.78, s83, 2026-12-17)

Static reading of the current build (Ghidra on a project of Grimoire.exe, objdump) and the headless rig (Quick Start, scratch
copy, display :83). Built on it: `mods/quick-equip`. Background: docs/re/inventory-switch.md (the two screens),
docs/re/split-stacks.md (the pointer, the party's items, the grid click), docs/re/item-stats.md (definitions).

## The equipment screen's place click (0x5915A0, 0x591848..0x591CBF)

The update 0x4A8460 (thiscall: equipment screen) sets +0x24 to the place 1..10 whose widget (+0x38 + 4·place)
had a left click released this pass (0x428170: event kind 0x6C3420 = 1 and 0x6C3424 = the widget's id +0x18),
−2 or −1 (EXIT). The loop then (`this` = the exploring screen, [ebp−0x10]; the record [ebp−0x30]):

- **Item on the pointer** (screen +0x28): the check 0x5F48B0 (thiscall: record, id; AL) refuses with sound 0x2E
  and the screen's message box (+0x4FD: 0x610C90, 0x6113B0, then 0x6118B0(box, text, 0x15, 1, 1, 0xC) with the
  text from 0x60E910(text manager, 1, id)): `@GENERAL` 64 "ITEM CANNOT BE EQUIPPED" when the item's place isn't
  the one clicked, else 21 "[sub] CANNOT EQUIP THIS ITEM" with the name registered by 0x5B31C0(box, GString*,
  0). Passed: the item comes off the pointer (0x56D630), and if its use kind +0x1B is 5, it has charges and an
  EQUIP spell and power (+0x5F, +0x64), its sound +0x6A plays and 0x5BB090(screen, record dword 0, spell, power,
  100, target, 0) casts it (target: nine −1 dwords, 0x5B2BA0, the first set to the record's dword 0), then
  0x53F590 uses a charge; an item used up ends there. Then 0x5F4A30 (record; item*, curse*; AL = something was
  worn there, now in item*): it swaps the item into the place, copies the curse level (+0x24) into the worn
  copy's bits 20..22, recomputes (0x5F3B40) and for Prime/Alter rings the hands. The old item goes on the pointer;
  record +0x399 = (place is Prime or Alter) and 0x5F3830 (record: the hands' attack lists). Sound 0x4D (0x40
  when cursed), redraw 0x4A79A0 (equipment screen), panels 0x56C4F0 (screen); cursed: 0x56E1C0(screen, id)
  registers [itm] and the box shows 23 "[itm] IS CURSED!".
- **Nothing on the pointer:** a worn item whose take-off check 0x5F4C10 (record, place; curse bits clear)
  passes comes off through 0x5F4C50 (record, out*, place; sound 0x4D, recompute, hands) onto the pointer, then
  the same +0x399, 0x5F3830, redraw, panels. A cursed item is silently kept.
- Four items cast on equip (use kind 5): Ring Of Power (96), Golden Armor (228), Cap Of Perseus (769), Woodsman
  (893). 72 wearable items are two-handed (definition bit 2); the check doesn't look at it (a shield could be worn
  with one); game-fixes fixes that since 2.87 (item-stats.md "Comparison"), and quick-equip names its refusals
  (INVENTORY FULL!, "[itm] IS CURSED!" for the Alter item, ITEM CANNOT BE EQUIPPED) and puts the old item
  into another empty slot when the Alter item took the source cell.

**Right button.** A widget's right click: 0x506890 (widget over: 0x6C3424 = its id and 0x6C3420 = 3) and the mouse
event 0x6C3428 (0x419530 returns it) = 5 (right released), as the character panels' icon test does (0x557540). The
release stays in 0x6C3428 for several passes (rig: 9 passes logged), so a handler must act once per release. The
panel field `[0x6C34B0] + 0x4C10` holds the panels' mode (nonzero on every sub-screen), not a combat flag.

## The workshop grid's right click (0x620840)

The grid ([ws+0xA8]) gives the clicked cell (0x622BD0, the call at 0x620A12) and the button (grid +0xA5, 1 =
right). Right, an item there: a container (class `,`) opens (0x598D60); otherwise the selected character's
identify check 0x58F710 (thiscall: screen; item*, record, helper skill from 0x61C330(ws, definition +8) when
definition word 0 bit 13; `ret 0xC`) either shows the ASSAY ITEM window (sound 0x41 if bit 25 of the item was
clear; the cell's point 0x5062A0(grid, rect, cell) → 0x41DE80(rect, point); name 0x56E040(screen, GString*, id,
0); 0x423690(new 0xBE; ws window +0x8C, name, item*, x, y, 0), vtable +0x10 shows it) or says `@GENERAL` 66
"FAILED TO ID [itm]" on the workshop's line ([ws+0xB4]: 0x6145C0 sets the text, vtable +0x10 draws it). The window
stays only while the right button is held on it or the pointer is inside it (0x506890 / 0x4AA6B0 loop): after a
menu the pointer is elsewhere, so the mod runs the same steps and waits for a click or key instead.

A panel element 0 or 10 (portrait, name plate; the call 0x557910 at 0x620FC4) selects the character (+0x70).

## Rig (s83, all on the default settings unless named)

- Equipment screen: right-click Lucia's shirt → off into the pack (bar), TAC 25 → 24; right-click the empty
  place → list "LUCIA UPPER: Flannel Shirt AC 1" → picked, worn, TAC 25. Lead balls ×32 (Alter) off and back
  through the list, 32 kept. Cursed ?Mask? (planted, id 93) right-clicked: "?Mask? IS CURSED!", kept.
- `equip_best = true`: EQUIP BEST on Lucia (head and upper empty; mask and Leather Armor planted) filled both
  (head AC 10, upper AC 8, load 154 %); the mask's curse message added after that run.
- Workshop: right-click a shirt → menu EQUIP ON each of the eight (selected first), ASSAY; EQUIP ON FLINT put it
  on, Flint's old shirt into that cell, line "FLINT NOW WEARS Flannel Shirt". Shift + right-click: on the
  selected character at once. Caliburnus (two-handed, id 217): greyed for Zoltan, Agatha, Galen, King Kull,
  Tryst, Lucia (class bits). The owl (not wearable): the game's ASSAY window, no menu. ASSAY from the menu: the
  window stays until a click, the grid is redrawn. Ring Of Power by Shift + right-click: cast, worn, the
  workshop redrawn (before the redraw the spell's picture covered it). The info panel hides while a menu is
  open; its item panel ends with "Can wear: FLINT, ROBIN HOOD."
- Portrait drop: the owl on Zoltan → "ITEM CANNOT BE EQUIPPED", kept on the pointer, Lucia stays selected; a
  Hunting Shirt on Galen → "GALEN CANNOT EQUIP THIS ITEM"; on Flint → worn, his Flannel Shirt into the pack.
- Bar (exploring): right-click the shirt → the EQUIP ON menu → Lucia wears it. A right-click on a bar item did
  nothing in the game before.
- Not reachable in combat: the workshop's and the equipment screen's icons are greyed there and the exploring
  pass (the bar hook) doesn't run in a fight; shops run their own loops (0x5E0A20, 0x5E1BB0), untouched.

## LOOK, USE, marks and double-click (PLAN 2.80, s84, 2026-12-17)

Static reading (Ghidra on a project of Grimoire.exe, objdump) and the headless rig (Quick Start, display :84). Built into
`mods/quick-equip`.

- **The action handlers** are thiscall (screen, character; `ret 4`), dispatched by 0x594370 (jump table 0x5944C8,
  action id − 1). LOOK (6) is 0x590A80: it returns silently in panel modes 3, 4, 5; the capability test 0x5F3EC0
  (thiscall: record, capability; AL) with 1, else 0x58ECB0 (thiscall: screen; action, character; `ret 8`) shows
  "[sub] IN NO SHAPE TO ..."; empty-handed it searches the cell; with an item on the pointer (screen +0x28) it
  calls 0x58CB80(screen; 1, 0, 1) (the screen's six buttons at +0x198 switched off and redrawn), 0x5903D0
  (thiscall: screen; plain `ret`) and 0x58CB80(screen; 0, 0, 1). 0x5903D0 reads the held item: class `$` with a
  word at +0x14 plays a text page (0x5A1ED0) instead; class `<` with byte +0x6E uses the item up off the pointer
  (0x53F540, 0x56D580) and runs 0x58E8C0 / 0x58E360 `[?]` what; otherwise the ID.TXT text (group = id) in a
  window (0x5068F0 under screen +0x170) run by 0x5B4290(1) until EXIT.
- USE (11) is 0x5925E0: capability 7 (else the same message); in panel mode 0 and holding an item, the place's
  item events first (0x58F4A0(0x21): 0x584E80 with kind 0xD; true = the place took it); then with an item held
  0x56E7B0(record, screen +0x28) and, used up, 0x56D580 clears the pointer; empty-handed it picks a bar item
  (0x56C7C0) and, in mode 0, tries 0x56E380 first (class 0xF items `[?]`), then 0x56E7B0 on the party slot and
  rebuilds the bar. Mode 2 (combat) stores a USE order instead. The mod puts the item on the pointer and calls
  the handler, so the place's events and the game's messages come with it, then puts back what is left.
- 0x53F590 (use a charge): charges − 1 unless the definition's word +0x68 is −1; at 0 charges, a stackable
  (definition word 0 bit 6) loses one from its quantity and the next gets new charges from 0x569C80(+0x65, +0x66)
  (rig: a planted Cure Lt. Wounds ×2 with 1 charge came back ×1 with 12, then 8). The game's own, unchanged.
- **The grid's cells** are 100 widgets at grid +0xA6 + 4·cell, one per party slot (no scrolling); 0x5062A0 gives a
  cell's rectangle through the widget's vtable +0x78 (default 0x24 × 0x2E); the widget's own rectangle at +0x1C
  (x, y, width, height, game pixels) is what the marks use.
- **No double-clicks reach the game.** The window procedure 0x4B88D0 has a case for 0x203 (sets 0x6C343A and the
  position; the widget updates 0x4A9F50, 0x4C1210, 0x5006A0 then copy the widget under it to 0x6C343E, which
  nothing reads), but the window class (0x518B44, RegisterClassA) has style 0x223, without CS_DBLCLKS, so Windows
  and Wine send two plain clicks: in the workshop the first picks the item up and the second puts it back. The mod
  times the clicks itself (GetDoubleClickTime): the second left click on the same cell (the workshop's cell call
  0x620A12) or bar slot (the bar click 0x599B50, hooked after split-stack's) while the first one's item is still
  held puts it back and equips it.

### Rig (s84, defaults)

- Workshop, Zoltan selected: Caliburnus' cell dimmed; Flint selected: nothing dimmed. The marks hide while a menu
  is open and come back after.
- Workshop right-click on a potion: LOOK, USE, ASSAY (no EQUIP lines). LOOK: the game's window "This potion has an
  odor of crushed citrus and honey", EXIT, the potion back in its cell, the workshop redrawn. USE by Zoltan:
  ×2 → ×1.
- Double-click on Caliburnus with Flint selected: "FLINT NOW WEARS ?Sword?", his Hunting Knife into that cell.
  With Zoltan: "ZOLTAN CANNOT EQUIP THIS ITEM", the sword stays in its cell (drawn again after the refusal).
- Equipment screen (Tab from the workshop): a double-click on the knife on the bar put it in Flint's hand,
  Caliburnus back on the bar, the screen redrawn; Zoltan's screen dims Caliburnus on the bar and refuses it on a
  double-click (box message, the bar redrawn). The bar menu there: LOOK, USE; USE: "FLINT DRINKS ... FLINT IS
  HEALED!".
- Exploring bar: Caliburnus' menu lists EQUIP ON (greyed for six), LOOK, USE; LOOK (by Flint, the first able):
  the game's text window with the screen's buttons greyed, then back. USE on the potion asks "WHO USES CURE LT
  WOUNDS?" (every member); Lucia drank it.
- 2.78 parts unchanged: a right-click on Zoltan's QuarterStaff took it off into the pack.
- Not tried on the rig: the marks while exploring (no planted item nobody in the party can wear), and a place's
  item event through USE from the menu (the handler is the game's; the rig's start square has none).

## DROP and the hand slots (PLAN 2.81, 2.82, s88, 2026-12-17)

Static reading (Ghidra on a project of Grimoire.exe, objdump) and the headless rig (Quick Start, display :88). Built into
`mods/quick-equip` (`menu_drop`, `hand_take_off`) and `mods/game-fixes` (`alter_hand_unlock`).

- **The game's own drop is the floor button** (exploring screen +0x1B8; docs/re/explore-screen.md): its click
  0x599E90 (thiscall: screen; plain `ret`, no callers but its thunk 0x402D83, called from 0x591D02 and 0x5A3BAD).
  Holding an item (screen +0x28): a critical copy (flags bit 24) while CRITICAL ITEM LOCK 0x6C34E4 ≠ 1 is refused
  (sound 0x41, `@GUI` 30 "CRITICAL!" in the screen's box, the item kept on the pointer); otherwise 0x53F540,
  0x56D630 (off the pointer) and 0x5710C0(record, party square [game +0xA37F], 0x21) put it on the floor, and
  0x58ABB0 refreshes the floor button. No map events run. Empty-handed it picks up the top floor item instead.
  No drop action exists in the action table 0x594370, and the workshop has no drop of its own.
- DROP in the menus puts the item on the pointer and calls 0x599E90, as LOOK and USE call their handlers; what is
  left on the pointer goes back to its slot. The workshop makes the critical test first and shows "CRITICAL!" on
  its own line (the game would write it in the exploring screen's box, hidden under the workshop); a drop there
  says "<item> DROPPED" (`@GUI` has no such line). Containers keep the workshop's right-click (it opens them);
  worn items aren't in these menus, so a cursed worn item can't be dropped through them.
- `@GUI` 100 is "INVENTORY FULL!" (the TAKE window's full-pack line; critical-items.md said "ITEM DROPPED",
  corrected), 117 "CRITICAL ITEM DROPPED", 197 "DROP ITEM ON FLOOR".
- **The hand slots:** panel elements 7 and 8 at panel +0xD1 + 4·n (panel = screen +0x178 + 4·record index; the
  rectangle at widget +0x1C, game pixels, compared with the event position 0x6C342C/0x6C3430). The element
  drawer 0x557000 draws e7 with 0x556120 (the **Prime** hand, record +0x325, picture into panel +0xAD) and e8 with
  0x555DE0 (**Alter**, +0x331, panel +0xB1), as the info mod found on the rig (s34); explore-screen.md had the two
  fields swapped. 0x597840 sends a left click on e7 / e8 to 0x594930(character, 1 / 0) → 0x5915A0, only while
  the panels' mode (party +0x4C10) is 0. The right button reaches neither: the mod watches the exploring pass's
  right release (0x6C3428 = 5, once per release as the bar does) over e7 / e8 with the mode at 0, and takes the
  item off through 0x5F4C10 / 0x5F4C50, into the first empty party slot. Two-handed (definition word +0 bit 2):
  e8 then stands for the Prime hand. The exploring pass doesn't run in a fight, so combat is untouched.
- **Panel redraw:** 0x5571B0 (fastcall: panel) runs 0x5570E0 on the record's dirty bits (+0x1C, bit n = element
  n, `1 << n` from 0x419750; 0x5EFF70 ORs them in): each set element is redrawn (0x557000, then widget vtable
  +0x10) and its bit cleared. The game's take-off sets none, so the mod sets bits 7 and 8 after one.
- **Game bug, the Alter hand stays greyed** (`alter_hand_unlock`): 0x556120 greys e8 when the Prime item is
  two-handed (widget vtable +0xFC "greyed?" false → +0x100(1)) and frees it for a one-handed one (+0xFC true →
  +0x100(0)), but skips both when the Prime hand is empty (`je 0x556369` at 0x5561EA). After a two-handed weapon
  comes off (the equipment screen too) e8 stays greyed: hatched, and its left click no longer opens the equipment
  screen. The fix replaces the call at 0x557076 (case 7 of 0x557000, thunk 0x404525) with a stub that runs the
  drawer and then, with the Prime hand empty, frees e8 the way the one-handed branch does and redraws it.

### Rig (s88, defaults)

- Main screen: right-click Zoltan's QuarterStaff (his panel's Prime slot) → in the pack, his hand empty, one log
  line per click; King Kull's Wooden Buckler (Alter) → in the pack, his HandAxe kept.
- Caliburnus (id 217, planted) put on Flint from the bar menu: e8 greyed; right-click e8 → the sword in the pack
  (two-handed, from the Alter slot). Before `alter_hand_unlock`, e8 stayed greyed after that and after the game's
  own take-off on the equipment screen (sword onto the pointer, onto the bar, EXIT), and a left click on it did
  nothing; with it, e8 is a plain empty hand after both, and its left click opens the equipment screen.
- Full pack (slots filled with knives through mem.py): right-click King Kull's buckler → "INVENTORY FULL!" in the
  box, the buckler kept.
- DROP: the bar menu (exploring) dropped the buckler (the floor button showed it); the owl (critical, ADAPTIVE) was
  refused with the game's "CRITICAL!" lines (with game-fixes' settings hint) and stayed in its cell. Workshop: the
  QuarterStaff and a HandAxe dropped ("HandAxe DROPPED" on the line, the cell emptied); the owl refused with
  "CRITICAL!" on the workshop's line. Equipment screen (Flint's), bar menu → DROP on a Hunting Knife: dropped.
- Combat (the fight spot, orders screen): right-clicks on Zoltan's and King Kull's hand slots did nothing.
- Not tried: a cursed item in a hand (the same take-off and refusal as the equipment screen's right-click, rig
  s83); DROP with CRITICAL ITEM LOCK at NONE (the game's own handler drops it).

## Keys on locks (PLAN 2.90, s97, 2026-12-18; `keys.rs`)

Goal (s96/s97): a key should work by holding it and clicking the lock, by USE, and by a click alone with the
key found in the party's items. PICK LOCK stays as it is.

- **The game's key route** (docs/re/items.md, skills.md): PICK LOCK 0x591FA0 (thiscall: screen, character;
  `ret 4`) takes the first lock record (kind 0xE) on the party's cell (0x55FCF0(cell, kind, tag): first record
  of that kind whose +7 & 0x7F is the tag, any tag when the tag as a signed byte is ≤ 0) and needs one of the two
  view slots to hold its door or chest: for slot n, the first record on the party's cell with the slot's kind
  and tag must carry the lock's tag at +6. Then trap first, then the held key (screen +0x28 = lock word +3) opens
  it, used up (0x56D700(1)), else level 0 "LOCK CANNOT BE PICKED!", jammed FORCE OPEN, else the puzzle.
- **The view slots** (screen +0x1E0 + 5·n: cell word, tag byte, kind word) are filled by 0x58A070 (fastcall:
  screen), run from 0x58ADE0 after each move or turn: slot 0 the thing in the middle of the party's cell (its
  centre cell type, map +0x3FA0 + 12·cell, nonzero; the first kind-5 record on the cell; the cell type's byte +9
  a mask of facings, tested with 0x419750(facing)), slot 1 the thing on the wall the party faces (side type
  +0x3F9C + facing; a record of kind facing + 1; same mask test). Each filled slot also gets a hotspot in the 3D
  view (0x6178F0(n, rectangle, cursor ...) → view +0x1DB + 0x21·n, enabled byte +0x20). After a WARP the slots
  keep the old cell's values until the next turn. A chest seen down a corridor is not in a slot (rig: the crate
  at (101, 144) registers only facing 1, from its own cell).
- **The view's click** (0x617460, the view's pass): six move zones (0x616630: 3 × 2 rectangles, ids 1..6 →
  +0x9D, read by 0x6179C0; the exploring pass 0x5A3900 sends them to the move handler 0x598350) and the two
  hotspots (a left click released on one → +0xA1 = n, tested by 0x6179E0; the pass calls 0x59A110(n)).
  0x59A110 (thiscall: screen, n; `ret 4`; prologue `55 8B EC 83 EC 10`) runs the slot's events (0x584E80(cell,
  tag, kind, −1)) and the kind-9 events with its tag, then 0x585820: on a locked chest the game's "LOCKED!!".
- **`click_lock`**: 0x59A110 is hooked. When the clicked slot is the lock's door or chest (PICK LOCK's test
  above, our own walk of the map records, `keys::front`), in play mode 0 or 1: a held key (class 41 `Key`) →
  PICK LOCK by the party member best at it (Lockpicking + Agility / 4, of those passing capability 0x13); nothing
  held → the party's items are searched for the lock's key word and that item goes on the pointer for PICK LOCK
  (`with_held`, what is left goes back). If the lock record is gone afterwards, the game's click runs too (the
  chest's window opens in the same click); otherwise the click ends there. Not a key held, no key word, or no
  fitting key in the party's items: the game's click as it was.
- **`use_key`**: USE 0x5925E0 calls the use-item routine 0x56E7B0 (through its thunk 0x401FD7; thiscall,
  ECX the screen; character record, item; `ret 8`) at two sites: 0x592A05 (the item picked from the bar,
  `E8 CD F5 E6 FF`) and 0x592A42 (the held item, `E8 90 F5 E6 FF`). game-fixes hooks 0x56E7B0's entry, so the
  two call sites are redirected instead. A key (definition +7 = 41) with a lock in front (any slot) → PICK LOCK
  by the character using it: the held key at once (USE already gave the place's item events, 0x58F4A0(0x21),
  their turn), a bar key put on the pointer first, the place's events tried, then PICK LOCK. Anything else, or
  no lock in front: the game's use (for a key, `@GENERAL` 8, nothing happens). Keys the place's own events take
  (quest keys used at their door by USE) still work as before: those events run first.
- 37 item definitions have class `Key` (41): all with use kind 0 (+0x1B / +0x1C), most critical.

### Rig (s97, display :97, Quick Start, console WARP, keys planted with `mem.py`)

- Click, nothing held, Locksmith's Key 973 in the party's items: the crate at (101, 144) (facing 1, slot 0):
  the lock record gone, the key gone from its slot, the crate's window open ("Legionaires", 6 items) in the same
  click. Again at (81, 161) with the final build.
- TAKE on the character screen, then a click with the key held: the wall chest at (108, 140) (slot 1): open,
  the key used up, the chest's window open.
- USE from the character screen (USE, then the key): (83, 110): the lock record gone, the key used up.
- (45, 1), a lock with no key word: a click with nothing held: the game's "LOCKED!!", no line of ours. The
  Common Gate Key 974 (no lock takes it) held and clicked: the game's lock puzzle (MINOR LOCK LEVEL III) for
  Galen, the party's best picker; ABORT: "still locked", the key still held. USE on the action icon with
  nothing held, then the key picked from the bar (the 0x592A05 site): the puzzle for Flint (the user of USE);
  ABORT: the key back among the party's items.
- Not seen on the rig: a trapped lock with its key (the trap goes off first, as in PICK LOCK; `trap_disarm`
  rolls), a vault, the bar menu's USE (the same held-item site as the character screen's).
