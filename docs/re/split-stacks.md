# Splitting stacks (request R8, s22, 2026-12-07)

The game can't split a stack (arrows, darts, lead balls, potions by charges), so one character can't hand part of
one to another; the developer's planned split pop-up on the item bar (2017) never shipped. `mods/split-stack`
adds it: Shift + left click on a stack in the item bar or the Inventory Workshop's grid picks up half. Item
record, merges and definition bits: docs/re/items.md.

Stacks of items that each hold charges (definition bits 6 and 9, not ammunition: the Caduceus of Life, berries,
cookies, Iron Rations, Baldercake; s54) split by quantity whatever `split_charges` says, and the picked part's top
item gets a fresh count from the game's own roll (0x569C80 over definition +0x65..+0x66, as 0x53F590 refills a
stack), not a copy of the top's: only the top item's charges are stored, so a copy would add uses. With game-fixes
`charged_stacks` a split and a merge back keep the uses. Rig s54: Caduceus 27/3 → 27/2 left, 15/1 picked; rations
1/17 → 1/9 + 1/8; merged back: 42/2 and 1/17.

## The item on the pointer

- The party's item holder (the object the bar's and the workshop's code pass around; the workshop keeps it at
  +0xDC) holds the item on the pointer at +0x28 (an 8-byte item record) and the item bar object at +0x1B4.
- 0x56D5E0 (thiscall: holder, item; `ret 4`) puts an item on the pointer: copies it to +0x28, sets the pointer
  picture (0x56CCE0), then clears the record passed. 0x56D630 (holder, out) takes it off: copies +0x28 out,
  clears it and restores the normal pointer (0x56D580). 0x56D6A0 returns the held id. 0x53F540 clears a record.
- Party slots: 0x5F5A60 (thiscall: game object, out, slot; `ret 8`) copies slot 0..99 out and clears the slot;
  0x5F5830 (game object, item, slot) stores an item in an empty slot (setting bit 25 if the type is known) and
  clears the record passed. Slots are not compacted.

## Item bar click (0x599B50)

thiscall: the holder; the party slot 0..99 (the bar's scroll is already applied); a byte used only in the bar's
other mode; `ret 8`. The caller is the click on a bar slot in the exploring pass 0x5A3900, the equipment screen's
loop 0x5915A0 and two routines near the shop code (0x5E0A20, 0x5E1BB0, likely shop screens `[?]`, not tried).

- If the bar's byte +0xA9 is set (0x5B4360 reads it), the click uses the slot's item
  (definition byte +9 set) through 0x598D60 and 0x56DFE0 (what that mode is `[?]`); nothing is picked up.
- Slot full, nothing held: 0x5F5A60 into a local, 0x56D5E0 puts it on the pointer, then the bar is rebuilt and
  redrawn (0x508900 and 0x5088C0 on the bar object). This is the pick-up.
- Slot empty, something held: 0x56D630 takes it off the pointer, 0x5F5830 stores it, bar redrawn (the drop).
- Both: 0x599860 (same id → stack merge 0x53F7D0, else the recipe list); if that fails the two are swapped.

## Workshop grid click (0x620840)

The workshop's loop 0x620840 (this = the workshop object) asks its grid ([ws+0xA8]) for the clicked cell
(0x622BD0, −1 for none) and the button kind (0x622C50; 1 → the use-item path at 0x620A78). The grid's list
[ws+0x74] is the party's 100 slots (rig: a split there shows in `mem.py slots`). Left click, block 0x620E31: the
held id (0x56D6A0) is kept at [ebp−0xE0], the cell's id at [ebp−0xDC]; anything held is taken off into a local;
if the cell has an item, its copy goes on the pointer (0x620EA8..0x620EB5); the cell is cleared (0x620EBA); if
something was held it goes into the cell (0x620ECE..). Then the grid refresh 0x61F350. So a workshop click
swaps and never merges; merging there is the MERGE button (0x61EB80 case 4, which picks the first item up with
its own copy at 0x61EDB0, then 0x61D240).

## Shift

The game reads Shift and Alt only in the key translation (0x4B84D0, through Fastgraph's key test 0x624D84 called
from 0x4B8776, 0x4B8784, 0x4B87A2; docs/re/key-map.md). No click path looks at them, so Shift + click is free.
The mod reads the modifier with `GetAsyncKeyState` at the click.

## The mod

- Charge-stacking items (definition +0x20 bit 15) split only with `split_charges` (off by default): selling
  (0x5E1300) pays the base price × quantity and ignores charges, so a 10-charge wand split into two 5-charge
  wands would sell for twice as much.
- Bar: hook at 0x599B50's entry (`push ebp; mov ebp, esp; push -1`). With the modifier down, slot < 100, the bar
  byte +0xA9 clear, nothing held and a splittable item: the slot gets the larger part, a copy with the smaller
  part goes to 0x56D5E0, then 0x508900 and 0x5088C0 on the bar. Otherwise the game's handler runs.
- Workshop: hook at 0x620EA8 (`lea ecx, [ebp−0x20]; push ecx; mov edx, [ebp−0x14]`). Nothing was held, modifier
  down, splittable: the same split, then on at 0x620ECE (past the cell clear; nothing to put back, then refresh).
- Splittable (definition from the data-pack lookup 0x566340, type 0x13): definition word +0x20 bit 15 → split
  the charges (≥ 2), because 0x53F7D0 tests that bit first and merges such items back by charges (wands, rods,
  crystals, potions, food, holy symbols; Iron Rations and Baldercake carry both bits, so they split by charges
  too); else word +0 bit 9 with quantity ≥ 2 → split the quantity, both parts keeping charges and flags.
  Quantity stacks without bit 9 are left alone: they could not be merged back, except the items game-fixes
  `more_stacks` merges (s104: split by quantity like arrows; rig :141, a Fireball pair 2 -> 1 + 1 on the bar). A wand split by charges becomes
  two wands; whether the sale price looks at charges is `[?]`.
- Option `modifier` ("shift", "ctrl", "alt"; default shift). Ctrl + click is also selftest's shop key, but on
  action icons only.

## Rig check (s22)

Quick Start, Enter ×8 (no planting): click Lucia's lead-ball hand slot (game 895,687) → equipment screen; click
the lead balls (387,147) and an empty bar slot (379,513): slot 1 = lead ball qty 32. Shift + click it → slot 16,
pointer 16 (hover "QUANTITY (16)"); click an empty slot → two slots of 16. Plain click picks a whole slot up;
dropping it on the other merges back to 32. Odd: qty 3 → slot 2, pointer 1. Potion "Cure Lt. Wounds" (id 87,
charges 9, planted) → 5 stays, 4 picked; merged back to 9. Shift + click while holding an item drops/merges as a
plain click. Workshop (backpack icon 745,655; cells at game (270 + 38·i, 62)): Shift + click on 16 → 8 + 8 on
the pointer, dropped on an empty cell; plain click still takes the whole cell; Shift + click while holding drops.
Also checked on the exploring screen and the equipment screen's bar. Not tried: combat, shops `[?]`.

## Not built

- Equipment slots: 0x591848..0x591CBF is inside the equipment screen's loop 0x5915A0 (the slot 1..10 its update
  returns, the character at [ebp−0x30]). Something held: it goes into the slot (0x5F4A30 hands back what was
  there). Nothing held (0x591BD3): the slot's item id is read at character +0x2DD + 12·slot; if 0x5F4C10
  (character, slot) allows it, 0x5F4C50 (character, out, slot) takes the item out and 0x56D5E0 puts it on the
  pointer (0x591C3B). A split could hook 0x591C21 the same way (write the rest back into the slot, the other part
  to the pointer); the 12-byte equipment entry's layout beyond the id is `[?]`; 0x5F4C10 refuses a worn copy with curse bits
  20..22 set (dword at record +0x2E1 + 12 x place; s102, character-screen.md "Load before a move").
  Not needed for the request: an equipped stack goes to the bar with one click and is split there.
