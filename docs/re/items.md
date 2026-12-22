# Party items: identify, scribing, stacks, merges (s17, 2026-12-07)

Community B8 (shop-identified spellbooks can't be scribed) and B11 (stack and merge counts, fishing line in the
workshop); fixes in `mods/game-fixes` (`shop_identify`, `workshop_recipes`, `ammo_stacks` for the ammunition count,
s22). Item definitions and the data pack: docs/re/data-pack.md.

## The item record (8 bytes)

`word id; byte charges (+2); byte quantity (+3); dword flags (+4)`. The party's shared items are 100 slots at
game object (*(0x6C34B0)) +0x48F0; shops have their own lists. Item hover (0x56CCE0) shows `QUANTITY (n)` when +3
≥ 2, else `CHARGES# n` when +2 ≥ 2; the item bar prints the same number. Selling multiplies the price by +3
(0x5E1300). Real stacks (rig): Lucia's 32 lead balls are charges 1, quantity 32. Flags: bit 25 = this copy identified, bit 24 = critical item, bits 11..19 and 23 = enchantment kinds
(0x53FA60/0x53FAC0). Using an item (0x53F590): charges −1 (unless the definition's +0x68 is −1); at 0 charges an
item whose definition has bit 6 loses one from its quantity and the next one gets a random charge count
(definition bytes +0x65..+0x66); at quantity 0 the slot is cleared.

## Identify (B8)

- Two records: bit 25 of each copy, and the party's bitset of known item types at game object +0x8B62 (bit
  `id % 8` of byte `id / 8`; test 0x613B70 / 0x5F5B00(id), set 0x613BD0). Item lists and Assay read bit 25; the
  item name formatter 0x56E040 (prints "?TYPE?" unless the type is known), scribing and combat read the bitset.
- Every identify sets both (a character's identify 0x58F710; Super ID; new items take bit 25 from the bitset in
  0x5711B0), except the shop menu 0x572710 (BUY ITEM / IDENTIFY / EXIT BUY): its IDENTIFY sets only bit 25
  (0x572C8E). Buying copies the 8 bytes into the party (0x5F5830). So the book shows its name and stats but
  scribing (0x56E7B0, use kind 1: `if !0x5F5B00(id)`) says "<NAME> SCRIBES ?SPELLBOOK? FAILED TO ID ?SPELLBOOK?".
  The drop-and-pick-up workaround works because a new item takes bit 25 from the bitset (cleared, then identify
  sets both).
- Second slip in the same branch: the "type already known, no roll needed" test (0x572C4B) passes the item's
  slot number to 0x5F5B00, not its id. Shops whose record flag bit 22 is set (dword +1 of the 0x94-byte shop
  record) identify without a roll.
- **Fix** (`shop_identify`): IDENTIFY also sets the type bit (hook at 0x572C8E); the known test gets the id (hook
  at 0x572C4B); and using an item whose copy is identified records its type (hook at 0x56E7B0), which repairs
  books bought before the fix.
- **Shop check (s19, rig, real shop code):** selftest's `shop_npc = 4` opens NPC 4's shop ("Crusade Temple
  Library", ten unidentified spellbooks) with Ctrl + click on an action icon (the shop entry 0x5E0FF0 called
  as the meeting's trade action 0x58EFA0 calls it, on the exploring screen object, which holds the met NPC
  at +0x27E). Party gold planted (`tools/test/shop.py PID gold 50000`; a Quick Start party has 0). Fix off:
  IDENTIFY shows "Direction" (id 615), the known-type bitset is unchanged, BUY (60 gold), USE → "AGATHA
  SCRIBES ?SPELLBOOK? FAILED TO ID ?Spellbook?" (B8 reproduced). Fix on: type 615 known right after
  IDENTIFY (before any use); USE → "AGATHA SCRIBES "DIRECTION"" then "AGATHA FAILED TO SCRIBE SPELL" (Zoltan
  and Galen the same): that is the scribe roll further on (0x5F1150, the book's skill vs its power level;
  text 1,0xC), not B8. A successful scribe was not seen.
- **Every shop identifies without a roll:** all 14 shop NPCs have flag bit 22, so the "type known?" test at
  0x572C4B is never reached with the shipped data. Exercised with bit 22 of NPC 4 cleared in memory
  (`shop.py PID npcflag 4 22 0`): with the fix the test ran by item id (counted, logged at the first IDENTIFY
  of a run): an unknown type rolled and Agatha failed nine times ("UNKNOWN"); after marking every spellbook
  type known, the next IDENTIFY succeeded at once ("Detect Secret"). Without the fix the test would read the
  slot number 0..9, and ids 0..11 are known on a new party, so every such IDENTIFY would succeed unrolled.
- **Rig (s17), the use-item repair:** a planted "Healing" spellbook (id 128, bit 25 set, type unknown, as a shop
  purchase leaves it), used by Agatha: fix off → "AGATHA SCRIBES ?SPELLBOOK? FAILED TO ID ?Spellbook?"; fix on → "AGATHA SCRIBES
  "HEALING" … IS ALREADY IN AGATHA's SPELLBOOK" and the type is known afterwards. An unidentified book (Raise
  Dead, no bit 25) still fails with the fix on.
  Not explained `[?]`: "not in your spellbook" reports, the 2019 assert (Miniitem.cpp line 67, 0x53F750).

## Merging (B11)

- 0x53F7D0 (thiscall: this = the item merged into, the other item, out word; `ret 8`): same id only. Definition
  word +0x20 bit 15 → add charges (+2), capped at 254, out = 2; else definition bit 9 → add quantities (+3),
  out = 1; else no merge. When the other item's count reaches 0 it is cleared (0x53F540); what doesn't fit under
  the 254 cap stays in it. Three callers: the item bar (0x599860, item dropped on a slot), the workshop's MERGE
  (0x61D240), and 0x53FE70, which adds an item to an item list (thiscall on the list: the first entry of the same
  id (0x5401E0) gets the merge, the rest goes into a free entry (0x53FE20)); it is called from 0x4FCF30, the
  attack routine (0x5CF0F0, order kinds 6 and 7, a list at +0xD0 of its object), the new-game routine (0x5DBDC0,
  each NPC record's list at +0x150) and shop stock (0x5E26B0); which lists the first two fill is `[?]`. The
  party's TAKE (0x5F5770, 0x5F5830) puts the item in a free slot and never merges.
- Items with definition bits 6 and 9 but not +0x20 bit 15 (28 of them: most arrows, darts, Krakklers, stone
  bullets, lead balls, berries, cookies, power cells, the Caduceus of Life; listed with `tools/re/rsf.py`) are a
  stack (+3) of items that each carry charges (+2): using one (0x53F590) takes a charge, and at 0 the next item
  gets a fresh random count. Merging adds stacks: rig, planted Flame Arrows (charges 12, quantity 1) 12 + 12 →
  quantity 2, charges 12, and the bar shows "2". The fix-off result for the Caduceus: rig s54, below. The second quiver's random refill is read from 0x53F590, not seen.
- **Charged stacks lost uses (B11, s54).** Bits 6 and 9 but not ammunition (class byte +6 ≠ 4 and attack mask
  +0x2D bit 5 clear): the Caduceus of Life (refill 7..27), Elysium Berries, cookies, Bone Biscuits, Hot Chili
  Sardines (fixed refills), plus Iron Rations and Baldercake, which also have +0x20 bit 15. Only the top item's
  charges are stored, so a stack (c, q) holds c uses plus q − 1 fresh items. The game's merge adds the quantities
  and drops the other stack's top charges (Caduceus 7 + 5 → two staves, the second a fresh roll, not 5; berries
  1/1 dropped onto 3/1 → 3/2, but 3/1 dropped onto 1/1 → 1/2: two uses lost), or for the bit-15 items adds the charges and drops the other stack's quantity (rations 1/7 +
  1/10 → 2/7). **Fix** (game-fixes `charged_stacks`, on): a hook at 0x53F7D0's entry takes those items; with a
  fixed refill k the uses c1 + c2 + (q1 + q2 − 2)·k are written back as a full stack, with a random refill the
  two tops are added on one top item and the fresh items kept; the 254 caps stay and what doesn't fit stays in
  the other item; everything else goes to the game's merge. Rig s54 (Quick Start, items planted, item bar):
  Caduceus 7/1 + 5/1 → 12/1 (bar "12"), berries 3/1 + 1/1 → 1/4 ("4"), rations 1/7 + 1/10 → 1/17, Caduceus
  200/1 + 100/1 → 254/1 with 46/1 left on the pointer (dropped into a free slot: 46/1), Humming Arrows 12/3 +
  12/2 → 12/5 and Cure Lt. Wounds 3/1 + 5/1 → 8/1 (the game's merges, unchanged), a Caduceus dropped on berries
  swaps them (different ids). Workshop MERGE: Caduceus 7/1 + 5/1 → 12/1, "CHARGES STACKED". split-stack on a
  charged stack: Caduceus 27/3 → 27/2 left, 15/1 picked (fresh roll); rations 1/17 → 1/9 + 1/8; both merged back
  (Caduceus 42/2, rations 1/17). A stack already full (Caduceus 254/1, rations 1/254) with 46/1 dropped on it: nothing moves,
  "not merged", the bar swaps the two as the game does (the first build answered "merged" and kept the 46 on the
  pointer; changed). Setting off, same plants and drops (1/1 berries onto 3/1): Caduceus 7/2 (bar "2", the 5 charges gone),
  berries 3/2 ("2"), rations 2/7 (8 uses of 17). The party's own TAKE never merges and 0x53FE70's lists (loot,
  shop stock, NPC packs) were not driven on the rig: they reach the same hooked entry, and 0x53FE70 handles both
  outcomes (other item cleared: done; something left: stored in a free entry), as read in its code.
- **Where ammunition's two bytes come from (s22): the count is always the quantity.** 0x501950 (make item `id`;
  used by the attack routine, shops' extra stock 0x5E26B0 and ~30 more callers): bit 9 → charges 1, quantity =
  random(+0x65..+0x66) (arrows 12..36); else charges = that roll, quantity 1. Treasure tables 0x4FD820
  (SUPERMIX.DBS, data type 0xD entry 12, s40 correction: it was read as TREASURE.DBS; 0x2DC-byte tables of 12
  rows, a chance byte and 30 item ids): bit 9 → quantity random(3..24),
  and charges random(+0x65..+0x66) as well. Map cells and hoards (0x599E90, 0x5719F0) copy quantity and charges
  from GLOBAL.MAP's 12-byte item records (type 10, id +3, quantity +5, charges +6): the shipped map places no
  ammunition at all (336 records). Rig, Quick Start: Lucia's lead balls 1/32 (charges/quantity), Galen's
  throwing knives 0/8; shop stock (world.py): Humming Arrow 12/59, Barbed Arrows 12/21, Needle Darts 0/20.
  0x5E2BA0 and the steal routine copy shop records whole.
- **Firing is consistent with that:** the missile path (attack type 5, ammunition at character +0x355) and the
  thrown path (type 4, the item itself) of 0x5CF0F0 take one from the quantity (0x53F750). Firing through
  charges (0x53F590) would be wrong: a 1/24 stack would refill 12..36 charges per arrow. So neither firing nor
  creation is the bug, and merge-by-charges (s17's dropped idea) stays dropped: merging adds quantities, right
  for every stack the game makes.
- **The bug is the display:** the charges byte of ammunition is left over (12 from shops, 12..36 from
  treasure) but the item bar (0x508900, 0x505D20) and the hover (0x56CCE0) show it when the quantity is below
  2. The last arrow of a stack reads "12".."36": "shot the whole stack as a single arrow", and two such singles
  merged read "2". Rig (fix off): planted Humming 12/1 and Barbed 12/1 show "12" on the bar, Humming 12/5 "5",
  Caduceus 27/1 "27"; a bow with Humming 12/3 fired twice in a fight → 12/1 (charges untouched).
- **Fix** (`ammo_stacks`): at the three count displays (hooks on `cmp [ebp-QTY],1` at 0x56D115, 0x508B5D,
  0x505F4B) an item whose definition has bit 9 and class byte +6 = 4 (ammunition; 0x5CE0C0 tests that byte), or since s25 attack mask
  +0x2D bit 5 (power cells, see below), gets charges 0, so a single one shows no number, like any single item. Rig (fix on, same plants): the single
  arrows show no number, the stack "5", the Caduceus (class 5) still "27". Firing unchanged: Humming 12/3 on the bow, one shot in a fight → 12/2. The
  hover text itself (0x56CCE0) was not seen: pointing at a bar slot shows only the name.
- Rig recipe (s22): Quick Start, `keys.sh Return` ×8, plant on the bar with `mem.py PID set`, page the bar.
  Character equipment: game object + i·0x43C (i = 0..7; the order can change after a fight), 12-byte slots at
  +0x2DD (slot 6 right hand, 7 left hand, 10 ammunition = +0x355), first 8 bytes an item record; plant a
  Shortbow (`8500000100000002`) in slot 6 and Humming Arrows (`9d000c0300000002`) in slot 10, then `fight.sh`
  (its first-attack orders fire the bow) and read the slot again.
- **Thrown stacks with a spell on hit (s25).** 0x5CF0F0's order kinds (byte +0x389 of the order, jump table
  0x5D2574): 1 = equipment slot, 2 = item bar (game +0x48F0), 3 = character +0x2D1, 4 = a temporary item made
  from an id (0x407621). Attack type = order +0x37D − 1, allowed by the weapon's definition mask +0x2D (bit 4
  thrown, bit 5 missile). Thrown (type 4): 0x53F750 on the item (quantity −1; at 0 the record is zeroed,
  0x53F540, and the empty-hand redraw 0x5EFF70(0x180) runs there). Then, in the branch for an attack whose
  spell goes off (the effect record's +0x18 bit 0; read as a hit `[?]`), with spell id +0x5B+k and power
  +0x60+k (k = 2 or 3): missile (type 5) power 1, use flag 0; thrown power 1, use flag 1; other types power =
  the weapon's charges, use flag 1. After the spell, use flag 1 and an item still there → 0x53F590 (charges −1
  unless recharge +0x68 = −1; at 0 charges, definition bit 6 → quantity −1 and a fresh random(+0x65..+0x66)
  charge count). So only a thrown stack that survives the throw is touched (single thrown items are already
  zeroed), and its charges never mattered (power is fixed 1 for a throw). Hit: thrown items with bits 6 and 9
  and an on-hit spell: Lead Ball (charges 1..1: every hit costs two balls), Poison Dart, Dizzy, Fiery and Cosmic
  Darts, Plague Needle, Krakklers. Bit 9 without bit 6 (Blowdarts, NettleSpikes): only the leftover charges
  byte ticks down. Melee weapons with charges keep using them (that is what their charges are).
- **Fix** (`thrown_ammo`): the `je 0x5D210B` at 0x5D20FA (after `cmp dword [ebp-0x19C], 4`, bytes
  `83 BD 64 FE FF FF 04 74 0F`) goes to 0x5D208C instead (`74 90`): the missile branch's power 1, use flag 0,
  `jmp 0x5D212B` ([ebp-0x178], the item id the spell reads, is already set on the thrown path).
- **Power cells:** the Muon Beamgun and the Phased Plasma Rifle (definition +0x42, ammunition kind, 0x33) fire
  them (their +7 = 0x33; mask +0x2D bit 5): missile path, slot +0x355, quantity −1 per shot like arrows. Every
  source found here makes them stacks: 0x501950 gives charges 1 and quantity 99 (99 shots); GLOBAL.MAP has no
  item record for them. (s44/s45, corrected: TREASURE.DBS gives counts of 1 or 99 only, and tables 132, 142 and
  146 hand out single cells with 99 charges, one shot each: a bug, fixed by `power_cells`; see "Power cells from
  TREASURE.DBS" below.) Where the beamgun/rifle check that the
  ammunition fits (+0x42 against +7) was not found: the attack routine itself only tests that slot +0x355 is not
  empty (0x5F3800) `[?]`. What is wrong is the display: they are class 5, so
  `ammo_stacks` left their charges in place and the last cell showed "99". `ammo_stacks` now also treats an
  item with bit 9 and mask bit 5 as ammunition (only the four power cells match).
- Rig (s25, Quick Start, fight via `fight.sh`, character slots written with /proc/PID/mem at game + i·0x43C +
  0x2DD + slot·12): Dizzy Darts 1/20 (charges/quantity) in character 0's right hand, Muon Beamgun right hand and
  Quark Power Cells 99/3 in the ammunition slot of character 6, Lucia's lead balls 1/32 moved to her right hand.
  Fix off, one round: lead balls 32 → 30, cells 3 → 2 (charges 99 untouched), darts 20 → 19 (charges still 1:
  no spell went off). Fix off again with Dizzy Darts 1/20 in five characters, two fights: stacks whose spell
  went off read 35/18, 24/18, 18/16, 34/16 (two darts off on a hit, charges refilled in 12..36), the others
  only lost one a throw with charges 1. Fix on, same plants, three rounds: darts 1/17 ×4 and 1/15 (charges never
  changed, so 0x53F590 never refilled them; the 1/15 stack lost 5 in three rounds, extra attacks by that
  character `[?]`), lead balls 32 → 29, cells 3 → 0 (three shots). Display, cells planted on the bar
  99/1 and 99/5: `ammo_stacks` off "99" and "5", on no number and "5". The plants are character slots
  written through /proc/PID/mem (8-byte records: Dizzy Darts `3903011400000002` in slot 6, Muon Beamgun
  `c003000100000002` in slot 6 and Quark Power Cells `c103630300000002` in slot 10, lead balls
  `7b00012000000002` in Lucia's slot 6 with slot 7 cleared; bar cells `c103630100000002`); `fight.sh` stalls on encounters with two groups (target list), so some
  fights were cut short.
- Bits 9 without 6 (Barbed and Piercer Arrows, bullets, shells, blowdarts, coins) count by quantity only.
- Not covered: arrows and sling stones being heavy and unsplittable (item data, and request R8 "split stacks").

## More items stack (s104, PLAN 2.110; game-fixes `more_stacks`, `plain.rs`)

- **A record of n non-stacking items already works.** Use 0x53F590 takes a charge (unless recharge +0x68 = -1),
  and at 0 charges a definition with word +0 bit 6 loses one from the quantity and refills random(+0x65..+0x66);
  it never tests bit 9. Selling (0x5E1300: price x the store slot's quantity byte +0x48F3, 0x5E174C..0x5E1760) and buying (0x572710)
  multiply by the quantity, the load is weight x
  quantity, the hover and the bar show QUANTITY (n) from +3 >= 2, treasure (0x4FD5E0) already makes such records.
  Rig s104 (:141): two "True North" scrolls in one record, USE: "ZOLTAN used one ?SCROLL? (1 left)", quantity
  2 -> 1; the floor's drop question priced two Fireball scrolls at 1420 gold (2 x 710); dropped on the floor and
  picked up again: quantity 2, flags kept; saved and loaded: every stack as it was. A scribed spellbook goes
  through 0x53F750 (quantity -1, cleared at 0; 0x56F54F after the spell bit, 0x56F53B), a failed scribe keeps it
  (rig: a pair stayed 2).
- **Bit 9 is not set in memory:** item creation reads it (0x501950: bit 9 -> quantity random(+0x65..+0x66), 0
  for a 0..0 gem; treasure: random(3..24)), so the option merges instead: the game's merge 0x53F7D0 is hooked
  (with `charged_stacks`) and adds the quantities of two same-id copies of a plain item when the item merged into
  is one of the party's 100 store records (not the loot and shop lists 0x53FE70 fills through the same merge:
  shop records are bought whole) and the flags agree (below). Rig: the bar's drop (scroll onto scroll: 2), the
  workshop MERGE through the character screen ("MERGED QUANTITY", workshop_recipes' branch 0x61D36A sends plain
  pairs to the stack merge), AUTO-STACK (three Fireball stacks -> 6), split-stack's Shift + click (2 -> 1 + 1).
- **Plain** (292 definitions of the 1 024, the loader log's "more_stacks: 292 item kinds"): neither stack bit, equip location +0xA = 0, container +9 = 0,
  recharge 0, charges 0..0 or 1..1 with bit 6 (one use per item: a stack of n is n uses exactly), type +6 not
  1..3, class +7 not `<` (USE clears a map fragment's record whole, 0x56ECF0) or `$`, not made from two of
  itself (the fishing lines: the merge would win over the recipe; recipe ingredients otherwise stack, `brew.rs`
  below makes a recipe take one of a stack), not taken by a quest (`TakeItem` in NPC09/10/38/53/54:
  tablets 1..8 and 403, 368, 256, 92, 381; map action 125: 812, 1023; 0x5F5A60 takes the whole record). Gems
  like the Cobalt Sapphire (22) are worn (Adorn, location 9) and stay single.
- **Recipes take one of a stack (s104, `brew.rs`).** The bar's 0x599860 (thiscall: bar; item dropped on, held
  item; `ret 8`) makes the product over the item dropped on (0x599A13) and clears the held one (0x599A63); the
  workshop's MERGE 0x61D240 (thiscall: workshop; slot; `ret 4`; also the character screen's MERGE) zeroes a local
  (0x61D5F7), takes the held item off the pointer into it (0x61D60C, 0x56D630) and drops it, clears the slot
  (0x61D61D) and makes the product there (0x61D639). A failed roll or a refusal returns before any of that. Hooks:
  both entries peel a stack dropped on when the two make something (either definition's partner list): the rest
  goes to a free store slot and comes back if the one item is unchanged afterwards; no free slot: the routine is
  not run. 0x599A63 becomes "take one" for a `more_stacks` item, 0x61D60C puts the rest back on the pointer
  (0x56D5E0). Rig :141: Homeless Crab 2 onto Crabshell 3 on the bar -> Hermit Crab, Crabshell 2, one crab still
  held; Nightshade 3 onto Amaranth 2 by MERGE -> Bag of Slumber, 2 and 1 left; a failed roll kept 3 and 2; the
  game's own Inventory Workshop the same ("FLINT MAKES ?POWDER?", Amaranth 1 in a free cell, Nightshade 2 on the
  pointer); with the store full (the picked cell the only free one) it refused: the Nightshade 3 stayed on the
  pointer, Amaranth 2 in place. The character screen's MERGE needs two free slots for two stacks (it puts the
  held rest back into the store) and never drops what it can't put back (it stays on the pointer). With no free
  slot the bar answers "not merged" and swaps the two, as for any pair that makes nothing (by code). No NPC
  script or map action takes a herb or reagent (`TakeItem` and action 125 targets above).
- **Whole-record sweep (s104, re-read s105):** the 63 calls of the record clear 0x53F540 (thunk 0x406082) sit in
  43 routines; every one is classified in "Who takes what from a stack" below. s104 named TakeItem 0x4D5840: that
  is `GetMouse`; TakeItem is 0x4D5EC0 (→ 0x5F5A60). No map or script check counts records: FindItem / action 15 /
  action 110 ask for presence only.
- **Whole-record paths left as they are** (as for arrows): selling (the player picks the record; the price is per
  item x quantity), buying, the floor, containers, TAKE / LEAVE. An NPC meeting with an item no script handles
  does not hand it over (s104 said so wrongly): 0x5E0A20 only lets the NPC assay it (0x58FB30). Without the mod
  the stacks stay records with a quantity; nothing above changes, they only stop merging and splitting, and the
  recipe and Raise Dead takes of s104 / s105 (below) take the whole record again. The script take and the trap
  breakage give one either way (outright, s105, also for the game's own stacks).

### Who takes what from a stack (s105, PLAN 2.116)

Read in the exe (retrore on `grim-spells`, objdump) and in the data (the 64 `.CS` scripts, `GLOBAL.MAP`'s event
records, `RPGITEMS.DBS`), not from notes. "One" = one item of a stack (quantity - 1, cleared at 0); "all" = the
whole record whatever its quantity; "move" = the record goes elsewhere whole (nothing lost). `plain` = what
`more_stacks` stacks (292 kinds, `plain.rs`).

| Consumer | Address | Takes | Plain kinds it meets | Verdict |
|---|---|---|---|---|
| USE (read, drink, eat, cast from an item) | 0x56E7B0 → 0x53F590 | one (at 0 charges, bit 6: quantity - 1) | scrolls, food, potions | fine (s104 rig) |
| Scribe a spellbook, throw, a shot | 0x53F750 | one | spellbooks | fine (s104 rig) |
| Summon from a class-15 figurine | 0x56E380 → 0x53F590 | one charge | none plain with charges | fine |
| Recipes: bar, workshop MERGE | 0x599A63, 0x61D5F7 / 0x61D61D | all → one (`brew.rs`, s104) | herbs, reagents | fixed s104 |
| Key on a lock: PICK LOCK, map actions 26 and 64 | 0x592268, 0x57F1FB, 0x57F3EA → 0x56D700(1) | one | keys | fine |
| Map action 11 (use the held item at a cell) | 0x57E43F → 0x56D700(byte +5) | 0 nothing, 1 one, 2 a charge (at 0 with bit 6 the record) | 125 of its 211 records name a plain item; byte +5 = 2 only on the Gaol Key 192, whose charges are 0, so nothing is taken | fine |
| Map action 110 (held item tested) | 0x58381D | nothing | Forged Pardon Letter 817 | fine |
| Map action 15 (party has it), `FindItem`, `ItemIsEquipped` | 0x580352, 0x4D6810, 0x4D5D30 | nothing (presence) | 395, 948, 971, 978; script ids above | fine |
| Map action 125, `TakeItem` | 0x584341, 0x4D5EC0 → 0x5F5A60 | all | none: their ids (1..8, 92, 256, 368, 381, 403, 812, 1023) are excluded | fine |
| Map action 52, `UnlockItem` | 0x5F5CA0 | bit 24 off on every copy | 178, 254, 697, 698, 948, 956 | fine |
| Map action 75, `FetchItem`, `GiveItem` (NPC gives) | 0x5F58F0; 0x4D7390; 0x5EA660 → TAKE / LEAVE | new record / move | - | fine |
| **`GetMouse(flag)`: a script takes the item handed over** | 0x4D5840, 0x56D630 at 0x4D587D | **all → one (s105)** | herbs 28, 33, 39 (NPC07), Neutral Medium 749, Large Bird Egg 395 and Moongate Crystal 783 (NPC20), rare fish 930..932 (NPC41), Paragons 948, 1021 (NPC37), Tome 166, Letter of Marque 26, Golden Lock 204, Dragon Key 190, Catechism 697, Bottle Of Milk 174, Blackberries 821 / Lemon Juice 824 (NPC35 eats any food or drink); of the game's own stacks Iron Rations, Spoiled Rations, Baldercake, Oatmeal Cookie, Elysium Berries, Bone Biscuit (NPC35) | **fixed s105, outright** (any quantity stack, word +0 bit 9 or `more_stacks`) |
| **Trap breakage (a fall through a drop special, map actions 113 / 114 failed)** | 0x586400 → 0x585EC0, clear at 0x5860D1 | **all → one (s105)** | the 13 fragile plain kinds (word +0 bit 12): 174, 216, 224, 372, 395, 579, 580, 662, 749, 824, 938, 939, 940; and any fragile kind the game stacks itself | **fixed s105, outright** |
| **Raise Dead on bones (spell 187, script `Resurrector`)** | 0x5BF290, clear at 0x5BF79A | **all → one (s105)** | class `8`: Monk's Bones 48, Bones Of Xerxes 390, Codexian 840 (Paladar's 753 and Medea's 755 have a recharge, so they never stack) | **fixed s105** |
| An NPC meeting, item no script handles | 0x5E0A20 → 0x58FB30 | nothing (the NPC assays it) | any | fine |
| `IdentifyMouse` | 0x4D5960 | identifies the held record | any | fine (the whole stack is identified) |
| Map-fragment USE | 0x56ECF0, 0x5903D0 | all | none (`<` excluded) | fine |
| Selling | 0x5E1300 (0x5E1A48) | all, paid per item | any | the player's pick (Shift + click splits one off) |
| Weapon / armour destroyed (spells 0x514CE0, 0x514F30; combat break at 0x5D157D) | equipment slots | all | none (plain items can't be worn) | fine |
| Moves: floor 0x5710C0 / 0x599E90, containers 0x598D60, TAKE / LEAVE 0x5720C0, shops 0x572710 / 0x572F70 / 0x5E2BA0 / 0x5E2DF0, store put / take 0x5F5830 / 0x5F5A60, the pointer's put / take 0x56D5E0 / 0x56D630, NPC stock and dismissal 0x5E52F0 / 0x5E76A0 / 0x5EA500..0x5EAD90 / 0x5D91C0, workshop swaps 0x61EB80 / 0x620840, equip 0x5915A0 / 0x5F4A30 / 0x5F4C50 / 0x595B70, list compaction 0x53FDD0 / 0x53FFF0 / 0x540090, merge 0x53F7D0 | | move (copy, then clear the source) | any | fine |
| Clears of a fresh local or list, and the consumers' own clears | 0x4FCF30, 0x501950 (item creation), 0x56A390 (screen set-up), 0x52C840 (an editor's list at +0x694); 0x53F590, 0x53F750, 0x56D700 (rows above) | - | - | not a party item / above |

The vending machine (0x572F70 with a class `;` token) counts the held quantity, and neither token stacks
through `more_stacks`. Theft by the party (pickpocketing) moves an NPC's stock record in; no monster or NPC
takes a party item except through the script functions above. A dead or dismissed member's items: the store
is the party's, so death drops nothing; 0x5E52F0 copies a member's worn slots (+0x2DD) away and clears them
(0x5E5B21; worn items only, never a plain kind).

**Worst cases checked.** A quest item eaten whole: only through `GetMouse` (fixed) or `TakeItem` / action 125
(excluded ids). Unfindable: every search is by id over the 100 slots (and the pages, the bags with
`quest_bags`), so a stack is found as one copy. A check needing two copies: none counts (the Armageddon Key's
seven locks, the Cobra Statue's three places and the like each take one held item by action 11 mode 1). A story
item duplicated or lost: merges keep provenance apart where it is read (below), `UnlockItem` reaches every copy,
and the flags must agree, so a locked and an unlocked copy never merge.

**The game's own stacks (s105, following the s104 rule):** the script take and
the trap breakage clear a whole record of the game's own quantity stacks too (NPC35 given a stack of Iron
Rations ate all of it as one meal). Both are now outright fixes (`brew::install_outright`, no setting, with or
without `more_stacks`): one of any stack whose definition has word +0 bit 9, or that `more_stacks` stacks, is
taken. Of a stack of items that each hold charges (bits 6 and 9, not ammunition: rations, cookies, berries)
the one taken is a fresh item (definition +0x65 charges) and the rest keeps the top item's count, as
split-stack splits them. The 12 scripts that call `GetMouse` were read again for one that means a whole stack
(a count, "your arrows"): none does; every call takes "the X" of one `case` or one serving of food. The recipes
and Raise Dead keep to `more_stacks` kinds (the game's own stacks hold no herbs, reagents or bones).

**Rig (s105, :151, Quick Start, scratch copy; before = `more_stacks = false`, after = default on).**
- `GetMouse(true)`: three Mythacuda (930, identified) planted, held, handed to Chiang (NPC41, met at (6, 77)):
  before, all three gone for one reward ("PARTY GETS 1000 EXP. EACH"); after, the same reward, two still on
  the pointer (log "one of a held stack taken (item 930, 2 back on the pointer)"); handed over again, Chiang
  takes nothing (the reward's flag is set), two still held.
- Trap breakage: five Bottles Of Milk and a single one planted, a step onto the drop special at (36, 124)
  (fall to (49, 63), damage 6d6): before, both records broke ("BOTTLE BREAKS IN FALL"), the five at once;
  after, the single broke and the stack went 5 → 4 (log "one of a stack used (item 174, 4 left)").
- Raise Dead: two Monk's Bones (48, critical) and a Raise Dead scroll (804, 1 charge); USE, the scroll, then
  the bones at the picker: "MISTRAL RETURNS TO LIFE!" both times; before, both bones gone; after, one left.
  Held (cast from the spell window, Necromantic, power 7, two bones on the pointer): Mistral returns, one bone
  stays on the pointer (its caption still read "QUANTITY (2)" until put down, the game redraws only the bar),
  her meeting opens as usual and does not take it, her TAKE / LEAVE window (Key Of Saints) works with it held,
  and it goes into a bar cell afterwards (slot: Monk's Bones, quantity 1).
- Native stack, `GetMouse(false)`: five Iron Rations (66, a stack the game makes itself) handed to Morraha
  (NPC35, met at (27, 75)): with the s105 lane's first DLL ("before", the take gated on `more_stacks`), all five
  eaten for "Thank you for your kindness"; with the outright fix and `more_stacks = false`, one eaten, four back
  on the pointer (log "one of a held stack taken (item 66, 4 back on the pointer)"). The milk drop repeated with
  the outright build and default settings: 5 → 4, the single broken.

### Where a copy came from (flags bits 0..9) and who reads it

objdump sweep of every `shr r,8; and r,3` and `and r,0x300` in the exe (other compiled forms `[?]`): only
0x425340 (the hover's origin line), 0x58F710 (assay is free when bits 8..9 = 2 and the low byte is the
character's own NPC number), 0x5E0A20 (an NPC meeting: an item given back with bits 8..9 = 2 and the low byte =
that NPC counts with a chance of at least 100 in 0x58FB30) and 0x5F7400 (CHKPTTHIEF, map action 104: an item with
bits 8..9 = 1 and low byte = the area). GLOBAL.MAP has one CHKPTTHIEF record, (56, 29) at the Necropolix's
arch, area 33: true -> "You shall not rob me of my possessions!" and a fight (tag 66), false -> release (tag 65).
So AUTO-STACK and `more_stacks` merge identified copies whatever their origin, keeping the origin of the item
merged into, except an NPC's own copy (origin 2) and one taken in area 33: those join only an identical copy.
Unidentified copies need identical flags (an own copy's free assay).

## Workshop MERGE and same-item recipes (B11, fishing line)

- The bar (0x599860): same id → stack merge; if that fails, the recipe list (definition +0x43..). The workshop
  (MERGE button → pick the first item → MERGE → click the second, 0x61EB80 case 4 → 0x61D240): same id → stack
  merge only (0x61D376 `jne` to the recipe check 0x61D040 only for different ids). So two 25 ft fishing lines
  merged only on the bar.
- **Fix** (`workshop_recipes`): hook at 0x61D36A; identical items that can't stack (neither bit 9 nor +0x20 bit 15)
  go to the recipe check. Rig: fix off → nothing happens, the line goes back on the pointer; fix on → "FLINT
  MAKES ?ROPE?", 50 ft line (again in s18 with every default on). Also changes play: MegaBrew I..IV (no
  stacking, self-recipes needing skill 1 (Alchemistry) at 30..60) can now be brewed into the next MegaBrew in
  the workshop; the bar only does recipes needing no skill (+0x53 = 0, 0x599860), so before the fix no screen
  could. Not seen in game.

## Test recipe (rig, s17)

No save is needed. `tools/test/qstart.sh` (Quick Start), then items are planted with `sudo python3 -I
tools/test/mem.py PID set SLOT HEX16` (8 record bytes, e.g. `b4000c0100000002` = Flame Arrow, 12 charges,
quantity 1, identified) and shown after paging the bar (single right arrow at game 677,515, then left at 305,515).
Bar slots are at game (342 + 37·i, 513); a click picks an item up, a click on another drops or merges. Use an item:
hold it, right-click a character's action icon, USE. Console: backquote, type with held keys
(`tools/test/console.sh`); cheats need `SUPACHEETA` first in each game run; `ITEMCHECK n` lists where item n can
be found (it gives nothing); `RUMBLEHUMBA n` should start a fight but did nothing on the rig `[?]`.
The cheat words (MASTER.TXT `@CHEATS`, stored reversed; console dispatcher 0x59D970, case = word number − 1):
ZEUS (hit points and the like to 999), MAGNIFICO, PROWESS, TITANIUM, MERLIN, PARIS, WARP, SCARFUP, PTOLEMY,
MEGAIDME (Super ID of every party item: sets the type bits, so never before a B8 test), BALBOA, HURTME (hit
points to 1), RUMBLEHUMBA, MEDICATE, ENRAGE, PACIFY, ITEMCHECK, SUPACHEETA (enables the rest), FINI, LEPRECHAUN,
RRR (same code as RUMBLEHUMBA), and more; only SUPACHEETA and ITEMCHECK were tried.

Shop prices (buy 0x572710, sell 0x5E1300), who the trader is, the shipped shops' mark-up and sell rate, and the
training mod's Barter prices: docs/re/skills.md "Barter (19)".

## Finding a shop on the rig (s18)

Tried for the B8 shop check before selftest's `shop_npc` (s19, above) existed; no shopkeeper was met this way.
- Console (after SUPACHEETA): `WARP x y` (space between, 0..179; refused silently on a cell without map data;
  `WARP` alone prints the party's x and y) moves the party without triggering the cell's events.
  `ITEMCHECK n` lists treasure hoards (chests) holding item n, as `HOARD : x.y name` (a warp target) or
  `+HOARD : NAME` (no position); shops are not listed. `NPCCHECK n` prints NPC n's location name and
  `ALIVE= JOINED= ACTIVE=` (every shop NPC tried said ACTIVE=N on a Quick Start party).
- NPC records (0x94 bytes, NPCDAT.DBS, world object +0x222): dword +1 flags (bit 25: an extra stock list via
  0x5E26B0; bit 22: see above), word +0x58 the checkpoint (area) it stands in, byte +0x88 the shop name
  (text list 0x3A; 0 = not a shop). Live stock per NPC at world +0x22E, 0x1F0 apart, 20 item records at +0xB0
  (0x5E2BA0 copies them for the BUY list; 0x5E0FF0, the shop entry, reads the NPC from world +0x27E, which the
  meeting set-up 0x5C57E0 fills from its encounter's byte +0xA4). Map cells: world +0x4E9 → map, 12-byte cells at
  map +0x3FA4 + (y·180 + x)·12, byte 0 = checkpoint (names: MASTER.TXT `@CHKPOINTS`).
- Spellbook sellers on a Quick Start party: NPC 4 (Crowl Archives, cells 46..47, 2..3: Direction, Identify,
  Remove Curse and seven more) and NPC 6 (Crusader Temple, next to it: "Raise Dead" #562, type unknown at the
  start). Warping into both rooms and stepping through their cells brought no shopkeeper: meetings are started by
  the scene-script interpreter 0x57C620 (33 KB, not traced) `[?]`. Which script command calls the meeting
  (0x5C5780 → 0x5C57E0) and what makes an NPC ACTIVE is still `[?]`. The main menu has no New Game: a normal
  start means building characters in LIBRARY → CREATE (s19, not carried through).
- Meetings: the action dispatch 0x594370 (thiscall: exploring screen object, character) runs the character's
  selected action through 16 handlers; handler 2 (0x58EFA0) is the trade action: in play mode 3 (meeting
  `[?]`) and if 0x5D8350(2, character) is false, it opens the shop 0x5E0FF0 for that character.
- `tools/test/world.py` (sudo) reads all of this from the running game: `npcs`, `stock N`, `area CHK`, `pos`.

## Keys and locks: the Locksmith's Key (N1, s44)

- **How a key opens a lock.** PICK LOCK (0x591FA0, exploring action 10, capability 0x13) takes the first lock
  record (kind 0xE) on the party's cell (0x55FCF0(cell, kind, tag): first record of that kind whose +7 & 0x7F =
  tag, any tag when tag ≤ 0) and needs a record in view whose byte +6 is the lock's tag (docs/re/skills.md,
  Lockpicking). Then, in this order: a trap byte (+6 not 0 or 0xFF) goes off first; else, if the item **on the
  pointer** (word at screen +0x28) is non-zero and equals the lock's key word +3 (≥ 1), sound 0x16, 0x56D700(1)
  (the held stack's quantity −1, cleared at 0: a key is used up) and 0x5602F0 unlinks the lock record (open);
  else level 0 → "LOCK CANNOT BE PICKED!" (`@GENERAL` 0x75); jammed → FORCE OPEN; else the lock puzzle. A key
  only works held on the pointer while choosing PICK LOCK, only on a lock whose word +3 is its id, and a trapped
  lock sets its trap off even with the right key. USE of a key does nothing unless the place's item events take
  it (USE runs them first, 0x58F4A0(0x21); 972..974 have use kinds +0x1B/+0x1C = 0, as all 37 class-41 keys).
  Since s97 quick-equip's `use_key` and `click_lock` send a key to PICK LOCK by USE or a click on the lock
  (docs/re/quick-equip.md "Keys on locks"). The only other lock opener among the callers of the unlink 0x5602F0 is 0x5BE2A0 (an unlock spell `[?]`
  which: random(arg + power × 30) ≥ level × 10 + 10 opens, else the lock's trap spell 0x574810 unless 0x5C3A50
  saves); it ignores the key word. The vault bump 0x573B40 opens by FORCE OPEN. So PICK LOCK with the key held
  is the only key route.
- **Which locks the keys fit** (static scan of `GLOBAL.MAP`, 198 lock records): 163 take no key; the others name
  one key each: Perk Key 972 (8 trapped level-0 locks at (143..146, 141..142)), **Locksmith's Key 973: 9 locks**
  (listed below),
  Key Of The Vault 552 (4), "Bard Trove Key" 949 (the 3 temple chests), Pierre's Chest Key 787 (2), and one lock
  each for 52, 575, 677, 701, 957, 959, 975, 982. **No lock takes the Common Gate Key 974** (no map or script
  record names it; the one kind-9 record whose bytes contain 0x3CE is a tag, not an item).
  Locksmith's Key locks: (83, 110) L12, (56, 126) L15, (109, 139) L8 vault, (108, 140) L6, (101, 144) L6,
  (81, 161) L10, (56, 171) L6, (56, 175) L6, (60, 179) L5; none trapped; each has its in-view record with the
  matching tag (checked in the map data for six of the nine; the other three not looked at `[?]`).
- **Rig (s44, Quick Start, scratch copy):** Locksmith's Key planted on the bar (`cd03000100000002`), console
  `SUPACHEETA`, `WARP 60 179` (a random spider fight there first), key picked up onto the pointer, Lucia's action
  set to PICK LOCK. Facing 1 (a wall): nothing (no record in view). Facing 2 (the chest in an alcove): PICK LOCK
  removed the lock record (`locks.py`: the (60, 179) record gone) and the key left the pointer (used up). So the
  game's code does what the data says: the Locksmith's Key opens its nine locks, held on the pointer.
- **So N1 is not a code fault:** the key opens only the nine locks keyed to it, and only by the PICK LOCK route
  with the key held; the texts promise "many chests and doors everywhere". Players who tried it on other chests,
  or by USE, saw nothing.
- **Fix (game-fixes `locksmith_key`, s45; user decision s45: a skeleton key, used up, on by default).** A hook on
  PICK LOCK's trap test (0x5921E5, `cmp dword [ebp-0x6C], 0; je 0x59223A`, after the lock and its in-view record
  were found) sends a lock that qualifies, with item 973 on the pointer, to the game's own key branch at 0x592257
  (sound 0x16, 0x56D700(1), then 0x5602F0 takes the lock record away): the lock opens, its trap never runs, the
  key is used up. Qualifies: not a vault (record +2 'V'), level above 0, and not the temple guardians' scene while
  it is armed (`traps::temple_guardian_scene`; once the scene has run, the chests are plain locks). Everything
  else goes on as in the game, so the vault (109, 139) keyed to 973 still opens by the game's own test.
  In `GLOBAL.MAP` 38 of the 198 locks are vaults, every lock keyed to 52, 552, 575, 677, 701, 957, 959, 975 or 982
  among them. The non-vault locks keyed to another key are 13: Perk Key 972's eight level-0 locks (excluded by
  the level rule: made to open only with their key; trap action 40 `[?]`); the three temple chests (Bard Trove
  Key 949; no source of item 949 found in the data, the chests open by picking after the guardian fight, so the
  Locksmith's Key works there after the scene too); Pierre's Chest Key 787's two, (122, 47) (Black Pierre's
  door; its trap is the Enmity punishment, like the Shrike vaults) and (152, 67) L12 (787 appears in
  NPCDAT.DBS, probably Black Pierre's own stock `[?]`). Both are pickable, so the key opens them like any other.
- Rig (s45, Quick Start and a save, scratch copy): key held, PICK LOCK on the trapped chest at (110, 55) (L9, tag
  65, Spawn of Shelach fight): lock gone, no fight, key gone. The trapped (2, 96) (L12, tag 90, Naga Firstborn),
  from one save: fix off, the fight started and the key stayed on the pointer; fix on, lock gone, no fight, key
  gone. The vault (148, 37) (L5, 'V', no key word): the game's vault puzzle came up and the key stayed held.
- **What the game says the key does.** ID.TXT 973: "often used by locksmiths to open many different kinds of
  chests and doors. Try it if you suspect it may open a lock that might be otherwise outside your skill to pick
  it." SUPERID.TXT 973: "opens many chests and doors everywhere with a single click with no risk at all of
  setting off a trap." 974: "may open gates that are otherwise unaccessible any other way."
- **Where the keys come from:** TREASURE.DBS table 133 (972, 973, 974, 2 % each, one of each). After a won
  fight 0x5C4FF0 rolls the monster group's table (MONSTERS.DBS byte +0x9C) through 0x4FD180 / 0x4FD5E0, and
  150 of the 256 groups name table 133: the three keys are a 2 % fight drop each. No GLOBAL.MAP record, NPC
  stock or script text names 973 or 974 (searched: map records, NPCDAT, SUPERMIX, the `.CS` scripts). TREASURE.DBS (147 tables of 0x65 bytes: byte +0 number of picks (0 = up to
  20), 20 item ids at +1, chance % at +0x29 + i, count min at +0x3D + i, max at +0x51 + i) is rolled by 0x4FD180
  (count = min, or min + random below max when max > min) and turned into items by 0x4FD5E0: **quantity = the
  count, charges = definition +0x65**, bit 24 (critical) = definition word +0 bit 0, bit 10 = word +0 bit 1, bit
  25 (identified) when the identify difficulty +0x19 is 0. The five roll sites each convert with 0x4FD5E0 right after: 0x4EB450, 0x572F70 (s44's 0x4FCF30 was a misread),
  0x571D50 (hoards), 0x5C4FF0 (fight loot), 0x5E2DF0 (shops).

## Containers and the "quest bag" (s44)

- Containers are items whose definition byte +9 is a container kind (`@CONTAINER` 1..15). CONTAIN.DBS (ITM entry
  2) holds 17 records of 0x11 bytes: byte +0 capacity, bytes +1..+0x10 a bitset of the item classes (definition
  +7, `@ITEMCLASSES`) it takes.
- The container window 0x598D60 (item id, flag): lists the contained items (vector at screen +0x4E5, 8-byte
  records whose dword +4 bits 26..31 hold the container kind), up to the capacity. A click on a free cell with an
  item on the pointer, or on a full cell (swap), puts the held item in **only if** its class bit is set in the
  kind's bitset (0x613B70) **and its bit 24 (critical) is clear**. Refused items stay on the pointer, no message.
  The critical test is at 0x599493 (`mov edx,[ecx+0x2C]; shr edx,0x18; and edx,1`, `jne` at 0x59949C) and
  again in the swap branch at 0x599600 (`jne` at 0x599609).
- Quest Locker (760) is kind 10 "Chest" (capacity 16; every class but Carrier, Bullet, Firepower, Device);
  Quest Pouch (782) is kind 1 "Pouch" (capacity 8; Reagent, Dart, Ring, Treasure, Figurine, Crystal, Gem,
  Sling, Fixture, Key, Stone, Plant, Power Cell, Organic, Jewelry, Projectile). Each kind belongs to that one
  item. Their texts call them general storage ("can contain just about anything", "can fit nearly anything");
  nothing in the data ties them to quest items beyond the names.
- So the Locker refuses only critical items ("I can put everything but quest items in it"), and the Pouch
  refuses most classes as well. 184 item definitions are critical (word +0 bit 0): keys 27, artifacts 22,
  fixtures 15, books 11, ...
- **The container list.** [screen +0x4E5] (screen = [0x6C36B8], stored by 0x4CEA00) points to a std::vector of
  8-byte item records (begin +0, end +4). Each record's dword +4 bits 26..31 hold the container kind, so contents
  belong to a kind, not to one container copy (two copies of a kind share them; a container that leaves the party
  leaves its contents in the list). Saved with the game (0x58D220: the count, then the records) and loaded
  (0x58DA30: clear, reserve, push_back; rig s45: a figurine stored in the Locker came back after save and load).
  0x598C70(kind) counts a kind's records. Taking an item out (window, empty hand on a full cell) clears the kind bits.
- **Who looks for party items** (s45; every caller of 0x5F6530 and a scan for `+0x48F0`). The search 0x5F6530(id,
  &slot, &equipped) looks at the characters' equipment (0x5F4CE0), then the 100 slots; nothing else reads the
  container list. Script functions (registered 0x4CF7xx..0x4D30xx through [0x6C36BC] vtable +0x28; declarations
  in `.rdata` near 0x686000): `FindItem` 0x4D6810 (bool; 8 NPC scripts, 13 calls), `TakeItem(id, ask)` 0x4D5EC0
  (search, the question, then 0x5F5A60 takes the slot and 0x5EAA50 gives the record to the NPC; 5 scripts),
  `ItemIsEquipped` 0x4D5D30 (equipment only; it returns `slot != 0` `[?]`), `FindItemCategory` 0x4D68B0 →
  0x5F6410 (class match in slots 0..19 only; no script calls it), `UnlockItem` 0x4D6540 → 0x5DA910 → 0x5F5CA0(id)
  (clears bit 24 on that id in equipment and slots). `HasItem` 0x4D4DF0 → 0x5DB310, `FetchItem` 0x4D7390,
  `HasTablets` / `GiveTablets` 0x4D4C40 / 0x4D4C00 are about an NPC's stock or tablets. Map events (0x57C620):
  action 15 (0x580352) passes when the search finds the id or it is on the pointer (19 records: items 92, 381,
  395, 403, 812, 948, 971, 978, 1023); action 125 (0x5842A0) finds and takes (0x5F5A60 at 0x584341; 4 records:
  812, 1023); action 52 unlocks (0x5F5CA0); action 104 (one record) asks 0x5F7400, which matches copy flags bits
  8..9 = 1 and the low byte, not an id `[?]`. Keys open locks only held on the pointer (above).
- **Bit-24 tests on items** (the option and the refusals: docs/re/critical-items.md): the container window (0x599493, 0x599600; no lock check), the floor drop 0x599EED
  (honours CRITICAL ITEM LOCK), the TAKE/LEAVE window 0x5720C0 (0x5723F4 refuses a critical item; 0x57238C and
  0x572503 only pick the "falls to the floor" message), the shop menus 0x572710 (0x572BC5) and 0x572F70
  (0x573796; message choice). 0x56D26F is the hover's "* CRITICAL *" label, not a drop test. Selling (0x5E1300)
  refuses a type in the party's critical-type bitset (game +0x8BE2, 0x5F5BD0; also what the scripts'
  `IsCriticalItem` reads) and any container (definition +9), so a container is never sold. No container can be
  equipped (+0xA = 0 for all 15), and containers are class 44 (Carrier), which none of the 17 kinds takes, so
  containers never nest. Scripts that take the item on the pointer (`GetMouse(true)`, NPC05, NPC18) check its id
  first (a key, an amulet).
- **game-fixes `quest_bags`** (user decision s45, on by default; `mods/game-fixes/src/quest_bags.rs`): the four
  searches (FindItem 0x4D684D, TakeItem 0x4D5F83, actions 15 and 125) also search the list, for kinds whose
  container the party holds (a bar slot or the pointer); a hit answers slot 100 + i. The two takes (0x4D61C2,
  0x584341) take slot 100 + i out of the list (kind bits cleared) and redraw the container's bar cell; the
  following bar refresh 0x56DFE0 ignores a slot it doesn't show. 0x5F5CA0 (unlock) also clears bit 24 in the list.
  A container holding a critical item gets bit 24 on its own copy (slots, pointer) while it does, so the tests
  above treat it as a quest item; synced after the window (0x598D60), a load (0x58DA30), a take and an unlock.
  The window's two tests pass bit 24 for kinds 1 and 10; the Pouch keeps its classes. Not covered `[?]`: a second
  copy of a container picked up while its kind holds a quest item gets the bit only at the next sync; with the
  setting turned off later, a container keeps the bit it had.
- **Rig (s44):** Quest Locker planted (`f802000100000002`), right-click on it in the bar opens the 4 × 4 window.
  Holding the Quick Start Owl Figurine (critical, flags 0x03000000): a click on a cell closed the window, the owl
  stayed on the pointer, the locker read "0/16". Holding the Locksmith's Key (not critical, class Key): stored,
  "1/16", the bar slot empty.
- **Rig (s45, Quick Start, scratch copy):** "Paragon Minor" 948 (critical, `b403000100000003`) and the Locker
  planted. Off: a cell click closes the window, the figurine stays on the pointer, the list stays empty. On: stored
  (list record `b40300010000002b`, kind 10), "1/16", the Locker's copy flags 0x03000000; dropping the Locker on
  the floor: "CRITICAL!"; save, quit, load: the record is in the list again. The step-on event at (128, 155)
  (action 15 for 948, then the Ganesha scene): with the record's id changed to another item, stepping on did
  nothing; with 948 back in the Locker, the scene ran. The same record turned into action 125 in memory: "PARAGON
  MINOR HAS BEEN TAKEN", the list emptied (a second record moved down when it was the first), the Locker read
  "0/16" and lost bit 24. Taking the last critical item out through the window also cleared the Locker's bit.

## Power cells from TREASURE.DBS (B16, s44)

- s25 traced shots (quantity −1 per shot, like arrows) and the display (`ammo_stacks` hides the leftover 99 on a
  single cell). The open `[?]` there was whether any source hands out single cells. It does: TREASURE.DBS
  (layout and 0x4FD5E0 in the Locksmith's Key section above) gives **quantity = the table's count and charges =
  definition +0x65 (99)**. Tables with cells (ids 249, 961..963): 28 (Quark cell, 99..99 → a stack of 99), 57
  (Muon cell, 99), 132 (Quark, Neutrino, Positron and two Muon cells, **1 each**), 134 (the four kinds twice, min
  99 max 60..10: min ≥ max, so always 99), 146 (two Phased Plasma Rifles with **one cell of each kind**).
- So a cell from tables 132, 142 (one Positron cell) or 146 is 99 charges / quantity 1: before `ammo_stacks` it
  read "99" and the first shot removed it (the 2018–2019 reports: "a whole stack of 99 in the first shot", "laser
  guns deplete all 100 charges"). With `ammo_stacks` alone it shows no number and is one shot. The tables' counts
  for cells are only 1 or 99 (s45 scan).
- Whether a cell was meant to hold 99 shots: the definition (bit 6 "used up when its charges run out",
  charges 99..99) and table 146 (a rifle with one cell per kind) point that way; the item texts don't say
  ("restore their charge after they have expired"); the make-item routine 0x501950 gives 99 cells with 1 charge
  each (99 shots), and firing never reads charges for any ammunition. User decision s45: 99 shots per cell.
- **Fix (game-fixes `power_cells`, s45, on by default; its own setting, as `ammo_stacks` only changes the
  display).** Every power cell gets the make-item form: charges 1, the shots in the quantity. Charges above 1 and
  quantity 1 → quantity min(charges, 99); a stack keeps its quantity (a 99 × 99 stack stays 99 shots, not 9801);
  charges become 1 either way, so the last cell of a fired-down stack never counts as 99 again. A cell is told by
  its definition: stacked by quantity (word +0 bit 9), missile ammunition (+0x2D bit 5), not class 4 (arrows keep
  their leftover charges); only 249 and 961..963 match. Applied (1) in 0x4FD5E0 right after each record is
  filled (hook at 0x4FD6EC; record = [ebp+8] + [ebp-0x38] × 8), which covers all five roll sites; (2) at game
  start (0x5A3E70, chained with `metabol_rows`' hook) to the party's 100 items and each member's 11 equipment
  slots; (3) just before a shot, at the two `call 0x405209` (thunk of 0x53F750) in 0x5CF0F0, 0x5D0143 and
  0x5D04A7 (not in 0x53F750 itself, which USE 0x56E7B0 also calls). Cells kept elsewhere in a save (a container)
  are fixed on their first shot. Nothing puts 99 charges back on a fixed cell: their use kinds are 0 (0x53F590
  never runs for them) and they merge by quantity (+0x20 bit 15 clear). Side effects: a found cell sells for 99 ×
  the unit price, as a stack of 99 always did; a save can't tell a found single cell from the last cell of a stack
  fired down before the fix (both 1 / 99), so both get 99 shots once.
- Rig (s45, scratch copy): Quick Start and every load roll table 132 at the start (five cells logged 1 / 99 →
  99 / 1). Muon Beamgun and a planted Quark cell 1 / 99 in Robin Hood's ammunition slot: fix off, after one round
  of a fight the slot was empty; fix on, the first shot logged 1 / 99 → 99 / 1, and after the fight 92 were left.
  A save with 1 / 99 and 99 / 99 cells on the bar and 1 / 99 in the slot, loaded with the fix on: all 99 / 1; the
  bar shows "99" under both once redrawn (its first picture after the load still had the old, empty count).
