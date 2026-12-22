# Junk and lock marks on items (2.97, 2.98; s101)

Where a mark lives, and how SELL JUNK sells through the game. Item records: docs/re/items.md (the 8-byte copy,
containers), docs/re/item-stats.md (the flag bits); selling: docs/re/skills.md "Barter (19)"; containers and the
2.94 pages store: docs/re/inventory-pages.md.

## Where the mark lives: copy flags bits 26 (junk) and 27 (lock)

- **No bit of the flags dword is truly spare.** Bits 0..7 owner/origin id, 8..9 origin, 10 (definition word +0
  bit 1), 11..19 sharpen/forge/poison, 20..22 curse (worn copy), 23 enchanted, 24 critical, 25 identified, and
  26..31 the container kind of a record in the container list (screen +0x4E5).
- **Bits 26..31 are read only in container-list records.** A sweep of the whole exe (objdump, every `shr`/`sar`
  by 0x1A..0x1F, every `and`/`or`/`test` with a mask over bits 26..31, every byte +7 access) found these
  readers and writers of item copies' bits 26..31, all in the container window and its count:
  0x598D05 (0x598C70 counts a kind's records, `shr 0x1A; and 0x3F`), 0x59907F (the window's listing), and the
  writers 0x5994BC/0x5994C2 and 0x59962D/0x599633 (put in: `flags & 0x03FFFFFF | kind << 26`), 0x599569 and
  0x599660 (take out: `flags & 0x03FFFFFF`). Every other hit was read and is something else: an NPC record
  (0x94 bytes, dword +1: 0x56E4E6, 0x56E55C, 0x580D3C, 0x581F99, 0x59B65E, 0x5DAxxx..0x5E7562, 0x5E5FDB), a
  character record (+0x18: 0x578E6A, 0x578F2F, 0x5F10C0, 0x5F2544..0x5F2580 (`or` of bits 25..28),
  0x5F2633..0x5F266F, 0x61CB07, 0x61CE0F, 0x61F660, 0x61F6A3), a map record (0x5921AE, 12-byte records at
  screen +0x4E9 +0x72B7C), a local built from a window's +0x3C style bits (0x484175..0x4841C3), an element of a
  window's list at +0x173 in the window code (0x483D3B, `and 0x8000000`; not reached from item code, its owner
  `[?]`), or not game data (0x536869). The game's merge 0x53F7D0 compares ids only. Not searched for as such:
  a signed test (`js` after loading a copy's flags) or a whole-dword compare of two copies `[?]`; none came up in
  the routines read, and on the rig hover, LOOK, equip, take-off, sale, split and save/load behaved the same with
  the marks set.
- So in the party's 100 slots, on worn records and on the pointer, bits 26..31 are always 0 and never read. The
  mark takes **bit 26 = junk** and **bit 27 = lock** (mask 0x0C000000). Bits 28..31 stay free.
- **Kept by:** save and load (the game object block is written and read whole: the 100 slots and the worn
  records are raw 8-byte copies), moves between slots and characters (equip 0x5F4A30 copies the record and
  adds curse bits 20..22; take-off copies it back), split-stack (a copy of the record), the item bar's swap.
- **Lost by:** putting the item in a bag (the Quest Locker, the Pouch: the put-in overwrites bits 26..31 with the
  bag's kind, the take-out clears them; so a bag's contents carry no marks; from the code above, not run on the
  rig), a sale (0x5E1300 clears the party's record; a sale never enters a shop's stock, so there is no buy-back
  to carry it).
- **The game's own merges mix them:** 0x53F7D0 (the item bar's drop of one stack on another, the workshop's
  MERGE) keeps the flags of the item merged into, as for every other flag: an unmarked stack dropped on a junk
  one becomes junk (and is sold with it), a junk stack dropped on an unmarked one loses its mark, a lock on the
  stack merged into stays. AUTO-STACK never does this (it compares the whole flags dword and skips locked items).
- **Never set by the game:** new copies are built by 0x4FD5E0 (loot, hoards, shop stock) and 0x5711B0 (the
  party's copy): both set single bit fields read-modify-write (bits 24, 10, 25; bits 25, 24, 0..7, 8..9) on a
  record that starts at 0, and the sweep above found no other writer of bits 26..31 (rig below: bought items
  arrive unmarked).
- **2.94's pages** (inventory-pages.md) keep page items as container-list records of kind 63 (bits 26..31 all
  set), which would overwrite both marks. Proposal for that lane's merge: page records take kinds 60..63
  (`flags | 0xF0000000`, bits 28..31 set: no bag has a kind of 16 or more), keeping bits 26 and 27 as they are;
  back on page 1 a record gets `flags & !0xF0000000`. The marks then live on through the pages untouched.

## What reads the marks (the `character` mod, `marks.rs`)

- JUNK and LOCK buttons in the Equipment tab's item row (and keys J and L: the hovered or picked-up item, else
  the button is armed for the next item clicked). JUNK on a critical item (copy bit 24, or its type still in the
  party's critical set game +0x8BE2) is refused; JUNK on a locked item is refused ("unlock it first"); LOCK on a
  junk item clears the junk mark (a lock means keep).
- SORT keeps a locked item in its cell and sorts the rest around it; AUTO-STACK leaves locked items alone and
  stacks junk only with junk (the flags dword is compared whole, marks included, so an unmarked copy never
  takes a junk one's mark or loses its own); DROP refuses a locked item (the character screen's DROP, quick-equip's
  menu DROP and the game's floor button, all through the floor drop 0x599E90, hooked: "LOCKED!" and the
  critical sound, the item kept on the pointer).
- Choices (s101, lane): the SELL question sits in front of the game's SELL (the game has no shop window to add a
  button to: selling is a meeting action and a pick on the item bar); a single SELL still sells a locked item
  (the lock guards against SORT, AUTO-STACK, SELL JUNK and drops); "drop all" (2.103's confirmation)
  isn't built yet: it should skip items for which `marks::is_locked` holds.

## SELL JUNK through the game's sell routine

- The meeting's SELL action is 0x591240 (thiscall: exploring screen, party index; `ret 4`): when the play mode
  (game +0x4C10) is 3 and the NPC script's event 3 doesn't take it (0x5D8350(3, index) → 0x4D6CB0, the NPC's
  script), it calls the sell routine 0x5E1300 (thiscall: screen, the seller's record; `ret 4`).
- 0x5E1300: the bar picker 0x56C7C0 (thiscall: screen, 0, -1; `ret 8`; called at 0x5E138C through the thunk
  0x4024C3) gives the slot; refusals with sound 0x41, a line and a 1 000 ms pause: a type in the critical set
  (0x5F5BD0), a container (definition +9), a price of 0; the price (value +0x1E, mark-up and class bonus,
  sell rate, × quantity; training's `barter_shops` and info's `lock_hint` patch calls inside); the offer box
  0x571430 (thiscall: screen, three GStrings: the offer and its two answers; `ret 0xC`; AL = 1 accept; called
  at 0x5E193F through 0x406D34); on accept: the sound, gold game +0xA389 += the price, the gold widget
  (screen +0x1AC), the slot cleared (0x53F540), the bar refreshed, an NPC event for class 0x20 items
  (0x5E97D0), screen +0x33A = 1 and the script event 0x5D8350(3, -1).
- SELL JUNK (hook on 0x591240): when the party holds junk the shop would take, SELL first asks in the game's pick
  box: "SELL ALL JUNK (n)" / "SELL ONE ITEM" / "CANCEL". ALL JUNK runs the game's own 0x591240 once per junk
  slot, with the two call sites answered: the picker call at 0x5E138C returns that slot, the offer at 0x5E193F
  is accepted without showing. Everything else is the game's: the script gate, the refusals, the price (with
  whatever price mods are on), the payment, the events. The total is the gold delta. Items whose type is
  critical, containers and items of value 0 are skipped before the call (the game would refuse them with a
  1-second pause each). The message at the end: "SOLD n JUNK ITEMS: g GOLD." and, when some were left, "k KEPT: NOT FOR SALE HERE."

## Rig (s101, display :123; Quick Start, selftest `shop_npc = 4` and `sell_test`)

- 3440x1440, shop spot: five spellbooks bought from NPC 4 arrived with flags 0x00000604 (bits 26..31 clear).
  J and L over cells: two junk (0x04000604), two locked (0x08000604); J on a locked one refused ("is locked:
  unlock it first"), L on a junk one gave "locked (no longer junk)", J on the Owl Figurine refused ("a critical
  item"). Cells show an orange J top left and a gold padlock top right.
- SORT with cells 1, 3, 4 locked: only cells 0, 2 and 5 changed (the books to the front of those, the owl
  last); the locked cells kept their items. AUTO-STACK over Humming Arrows (id 157, charges 12): a locked copy
  stayed alone, two plain ones stacked, two junk ones stacked, the plain and junk stacks stayed apart.
- DROP on the character screen with a locked item (cell, and Zoltan's locked worn knife): "LOCKED: unlock it (L)
  to drop it.", nothing moved. The floor button with the locked arrows on the pointer: sound and "ITEM LOCKED!"
  in the message box, the arrows still held; an unmarked stack dropped as before.
- A locked knife taken off Flint went to the pack still locked (0x0A000000); put on Zoltan it showed the padlock
  on his Prime place. Split-stack's Shift + click on a junk stack of 4: both halves junk (0x06000000).
- Save (slot 1) and load from the main menu: the 100 slots read the same before and after, the save file holds
  the marks at 0x8953 + 8n, and Zoltan's worn knife kept its padlock.
- SELL (Ctrl + Shift + click, NPC 4, Agatha, training `barter_shops` on): the box "SELL" with "SELL ALL JUNK (2
  ITEMS)", "SELL ONE ITEM" and the box's own CANCEL. SELL ONE ITEM is the game's (its offer for two Humming
  Arrows: 36 gold). SELL ALL JUNK sold a book (220) and the junk arrows (36, the same as the game's offer for the
  same stack): gold +256, "SOLD 2 JUNK ITEMS: 256 GOLD." (old wording). With a junk Quest Locker (a container)
  and a junk book: the box counted 1 item, the book sold for 310 and the Locker stayed, "1 KEPT: NOT FOR SALE
  HERE." Locked items never offered.
- 1920x1080: the same at the shop spot (two books 60 + 220, gold +280, "SOLD 2 JUNK ITEMS: 280 GOLD."; the floor
  refusal). 1024x768 (the 4:3 layout: roster strip on top, messages on the bottom line): the seven buttons fit
  under the figure, J armed the button with nothing pointed at ("JUNK: click an item ..."), the owl refusal on
  the bottom line, the marks drawn in the cells.
- Chiang (NPC 41: mark-up 120, sell rate 60; `sell_test` with `shop_npc = 41`, Agatha at Barter 0, training
  `barter_shops` on): the game's own offers for two Humming Arrows 46 (23 a unit) and a Hunting Knife 15; SELL
  ALL JUNK of the same two as junk: gold +61 = 46 + 15, "SOLD 2 JUNK ITEMS: 61 GOLD.", no other line. With no junk
  in the pack SELL goes straight to the game's picker (no question).
- Game behaviour, not ours: in SELL the bar pick lifts the item onto the pointer, and REFUSE OFFER leaves it there
  (the same with no junk, where our hook only passes the call on); a click on its cell puts it back.
- quick-equip's bar menu DROP on locked arrows: "ITEM LOCKED!", the arrows back in their cell.
- Not run: Barter above 0 and `barter_shops` off (the junk sale and the single offer go through the same price
  code, so they agree either way), a marked item put in a bag (static only, above).

## Drops: the floor's records, the confirm and UNDO (2.103, s102; `character` `drop.rs`)

Static (Ghidra, a project of Grimoire.exe: 0x599E90, 0x5710C0, 0x560400, 0x55FCF0, 0x5602F0, 0x5607D0,
0x5711B0) and the rig below.

- **Every drop is the floor drop 0x599E90** (the floor button, quick-equip's bar and workshop DROP, the character
  screen's DROP), so the question and UNDO's record live in its hook (after the lock test, in `marks.rs`).
- **The floor keeps no flags.** The drop branch calls 0x53F540, 0x56D630 (off the pointer), 0x5710C0 and the
  refresh 0x58ABB0, nothing else (no script event, no weight or known-type change). 0x5710C0 builds a 12-byte
  map record: +0 kind 10, +1 0, +3 id (word), +5 quantity, +6 charges, +7 tag 0x21 (bit 7 kept), +8 previous,
  +10 next; the copy's flags dword is not stored. 0x560400 (thiscall on the map's object list, the exploring
  screen's +0x1F2: +0 one short per cell, the cell's first record; +4 the records; a negative previous = the
  head of cell −n) takes a free record (0x5607D0: the first whose tag is 0) and **appends it at the end** of the
  cell's list.
- **The game's pick-up takes the oldest** (0x55FCF0(cell, 10, 0x21): the first match from the head), builds the
  copy from id, quantity and charges, sets definition bit 10 and then 0x5711B0: identified = the party knows
  the type (0x5F5B00), critical from the type, owner = the area (game +0xA387), origin 1. So a drop and pick-up
  **loses the enchantments (bits 11..19, 23) and the junk and lock marks**, and a copy identified while its type
  isn't known comes back unidentified. Rig: an enchanted Longsword 0x02800000 dropped and picked up by the floor
  button came back 0x02000101. A game bug (an enchantment bought or forged is wiped by putting the sword down),
  fixed by game-fixes (2.108, "The floor keeps the flags" below).
- 0x5602F0 (thiscall: list, index; `ret 4`) unlinks a record (head, middle or tail: a negative previous fixes the
  cell's head short) and sets its tag to 0, so 0x5607D0 reuses it.

**Confirm.** Before the game's drop, for an item the game would let go (not a critical item under CRITICAL ITEM
LOCK ALWAYS / ADAPTIVE, which the game refuses as before; not a locked one): a quest item (copy bit 24 or a
critical type, with the lock at NONE), an enchanted copy (bits 11..19, 23), an unidentified copy (bit 25 clear,
the test ASSAY makes), a *MAGICAL* item (definition word +0 bit 1), or base value (+0x1E) × quantity ≥
`drop_confirm_value` (100; 0 = value alone never asks) gets the game's pick box "DROP <NAME>? IT IS ...", YES,
DROP IT / NO, KEEP IT and the box's CANCEL (Escape, CANCEL and NO keep it: the item stays on the pointer, and the
menus' DROP puts it back in its slot). Junk-marked items never ask. A box that fails keeps the item.

**UNDO (Ctrl+Z).** After the drop the hook finds the record it made (the last one on the party's cell with kind
10, tag 0x21 and the same id, quantity, charges) and keeps it with the whole 8-byte copy and the slot it came
from (quick-equip's `drop_slot` names it for menu and screen drops; the floor button's own drop has none).
Ctrl+Z (exploring: taken in the key translation, run after the pass as the open key is; Z alone stays the
game's slide; on the character screen: an action) checks the party is on the same cell, area and object list
with no fight and that the record is still on the cell's list with the same contents, then takes it off with
0x5602F0, refreshes the floor button (0x58ABB0) and writes the copy back whole into its slot if empty, else the
first empty one, else (inventory pages on) the last page-1 item that may leave goes to the pages first. Bits
28..31 are cleared on the way back (a page item comes to page 1 before it drops, 2.94's bring, so it returns
to page 1). This is not the game's pick-up path: its 0x5711B0 would wipe the flags UNDO exists to keep; the
removal and refresh are the pick-up's own calls. Only the last drop: a new drop through the hook replaces it
(the record is usually the cell's last; 0x5602F0 unlinks it wherever it sits). Once UNDO is gone (a step, a
save, a fight), the floor button's pick-up wipes enchantments and marks unless game-fixes keeps them (2.108).
**Cleared** by a step to another cell, another area or object list, a fight (hook on the fight routine
0x5C4FF0, thiscall game + 5 arguments, `ret 0x14`, at its start; and the exploring pass seeing play mode ≠ 0),
a save (0x58D220, thiscall screen + 2, `ret 8`), a load (0x58DA30), or the record going (picked up meanwhile).

Rig (s102, display :133, explore spot, 3440×1440): planted Longswords (plain 0x02000000, enchanted
0x02800000, unidentified 0, locked 0x0A000000) and Humming Arrows ×4 (charges 12) junk 0x06000000. Floor button:
the plain one dropped without a question (record 122, list [122]); the enchanted one asked "DROP LONGSWORD? IT IS
ENCHANTED", YES: record 1087, list [122, 1087], "CTRL+Z: TAKE IT BACK."; the junk arrows dropped without a
question (record 1100, appended); the locked one refused as before; the unidentified one asked, NO kept it.
A step forward cleared UNDO ("the party moved"). On a new square: enchanted sword then the arrows dropped
(list [1821, 2139]); Ctrl+Z put the arrows into slot 1 with 0x06000000 (junk kept) and the floor button
showed the sword; Ctrl+Z again: "NOTHING DROPPED HERE TO TAKE BACK."; the floor button's pick-up of the
sword: 0x02000101 (enchantment lost, above). Character screen: DROP on the enchanted sword (slot 1) asked over
the exploring screen (the screen steps aside), then "THE FLOOR WIPES ENCHANTMENTS: / CTRL+Z TAKES IT BACK AS IT
WAS. / Longsword DROPPED" in its messages; Ctrl+Z there: "Longsword taken back.", slot 1 0x02800000. Inventory
pages: page 1 full, a junk enchanted sword 0x06800000 pushed to page 2 (shown with its J); DROP on it brought
it to slot 99 and dropped it (flags 0x06800000, bits 28..31 clear), Ctrl+Z put it back in slot 99 with
0x06800000; again with slot 99 refilled: the last movable cell went to the pages and the sword came back
there. quick-equip's bar menu DROP on the unidentified sword: the question over the menu, Escape kept it in
slot 5; YES then Ctrl+Z: back in slot 5, flags 0. A drop then F6 save: "cleared (a save)". A drop then REST:
an encounter on the same square, "cleared (a fight)".

## The floor keeps the flags (2.108, s103; game-fixes `floor.rs`)

Static (Ghidra, a project of Grimoire.exe: 0x5710C0, 0x560400, 0x55FCF0, 0x5711B0 and its 16 callers, 0x599E90, 0x5719F0,
the callers of 0x560400 and 0x5602F0) and the rig below.

- **Every put on the floor is 0x5710C0** (thiscall screen; 8-byte copy, cell, tag; `ret 0xC`; it uses the
  party's cell, not its argument): the floor drop 0x599E90 (floor button, the character screen's and
  quick-equip's DROP), TAKE ITEM / TAKE ALL ITEMS overflow and LEAVE of a quest item (0x5720C0, two calls), the
  shop's 0x572710 and 0x572F70. It builds the record (memset 0, kind 10, +1 = 0, id, quantity, charges, tag),
  appends it with 0x560400 and clears the copy. The only other caller of 0x560400 is 0x52C840, a map editor
  nothing calls ("NO EMPTY POINTERS REMAINING!").
- **Pick-ups that rebuild a floor copy's flags (0x5711B0):** the floor button (0x599E90: 0x55FCF0(party cell,
  10, 0x21), copy from the record, 0x5711B0 at 0x59A067, onto the pointer 0x56D5E0, unlink 0x5602F0) and
  LOADITEM (0x5719F0, a map action from 0x57C620: up to 20 kind-10 records of the action's tag into the TAKE
  window, 0x5711B0 at 0x571BB1; rig-queue-static.md said otherwise, corrected). Every LOADITEM in GLOBAL.MAP
  names a tag of 35..90 (61 ×112, 36 ×111, 49 ×17, ...), never 33 (0x21, the put's tag) or 0 (any), so it never
  takes a put item and is left alone. The other 14 callers of 0x5711B0 build hoard, shop, loot and NPC items.
- **The map is one object** (180 × 180 cells, 0x3000 records), and the save writes each changed record as its
  index and all 12 bytes (rig: two dropped rings saved as `7a00 0a005a60...` and `3f04 0a005a60...`, with the first
  build's mark 0x5A), so a record keeps its index and bytes through a save and a load. In GLOBAL.MAP all 336
  kind-10 records have +1 = +2 = 0.
- **The fix:** an entry per put in the save's container list (inventory-pages.md section 1), kind 48 (bags
  1..16, pages 60..63; quest_bags reads kinds below 32, pages need bits 28..31 all set): word +0 the item id,
  word +2 the record index | junk << 14 | lock << 15, dword +4 the flags' bits 0..25 | 48 << 26. The record
  gets byte +2 = 0xEE (below), so an index the game reused while game-fixes was off (the put rewrites all 12
  bytes) never takes the entry. The floor button's rebuild call goes to the fix: the game's rebuild, then (the
  first kind-10 tag-0x21 record of the party's cell, the one 0x55FCF0 found, with the mark and the copy's id,
  quantity and charges) the kept flags | the rebuild's bits 10, 24, 25, and the entry goes. From the rebuild
  call 0x59A067 to the unlink 0x59A086 the floor button runs straight through (onto the pointer 0x56D5E0, no
  branch). Entries whose record is gone (tag 0, another kind or id, no mark; Ctrl+Z and scripts unlink without
  the pick-up) are dropped at each put and pick-up.
- The origin bits 0..9 come back too: 0x5711B0's "taken in area" mark (origin 1, low byte the area) is what
  CHKPTTHIEF (map action 104, 0x5F7400) looks for, so the floor no longer marks the party's own items as taken
  where they were picked up.
- **The mark's byte.** Byte +2 is the action of event records (1..129, `LOGFLAGS.TXT` order). Every access
  `[map + 0x72B7D / 0x72B7E + 12·n]` in the exe (objdump sweep): the map editor (0x522xxx..0x52Exxx, nothing
  calls it) reads and writes both; +1 is read or written by 0x570EB0, 0x595B70, 0x597B04 (after an unlink) and
  0x5D8E30 (the mark doesn't use +1); +2 is read, with no kind test first, by three walks over a cell's records:
  0x59B930 (tests 2 and 61), 0x59BF40 and 0x59CD80 (switches over 11..116, anything else their default). The
  first rig build used 0x5A, which is action 90 (RNDCTRLID) and inside those switches; the mark is now 0xEE, no
  action number. The finders (0x55FCF0), the floor refresh 0x58ABB0, the floor map walk 0x5C0030 and the
  pick-up read kind, tag and the id word only.

Rig (s103, display :131, explore spot, 3440×1440; items set with mem.py): Ring of Power 96 enchanted 0x02800000,
Humming Arrows 157 ×4 junk 0x06000000, a second ring 0x0200F3C5 (origin 3, owner 0xC5, forge and sharpen bits).
Floor button: the arrows down (entry, record 122) and up: 0x06000000 (the game's rebuild 0x00000101), the entry
gone. Both rings down on one cell (records 122, 1087), saved (container list: two kind-48 records), quit,
loaded: picked up in order, 0x02800000 then 0x0200F3C5. A drop, Ctrl+Z (stale entry left), the other ring
dropped on the same index: the stale entry replaced. game-fixes off: the save loaded with its entry, the ring
picked up as the game does (0x00000101), dropped again (index 122, byte +2 = 0), saved: the entry kept by the
game's save. game-fixes on, that save loaded: the ring picked up as 0x00000101 (no restore) and the stale entry
dropped, as for any item put without the fix (older saves, items lying there before). selftest `leave_test`
with page 1 full (pages off): TAKE ALL ITEMS put three items on the floor (an entry each), the floor button gave
each back with its window flags (0x00000101, 0x06000000, 0x02000000). The character screen's DROP (enchanted
ring, the question, YES): the hint is "CTRL+Z: TAKE IT BACK." (no "THE FLOOR WIPES ENCHANTMENTS" with the fix);
floor button: 0x02800000. quick-equip's DROP runs the same floor drop 0x599E90 (not rerun); the shop puts
(0x572710, 0x572F70) are the same 0x5710C0 (static only). LOADITEM not run
(no shipped event reaches a put item).
