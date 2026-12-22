# An inventory beyond 100 slots, in pages (PLAN 2.94, s100): RE and options

Static RE of the current Steam build (Ghidra, addresses as in the other notes), plus a read-only look at two real
save files. Nothing built yet. Undecoded points are marked `[?]`.

## Summary (plain words)

- **The save already has room for an unlimited item list.** Next to the 100 party slots, every save holds the
  game's container list (the contents of the Quest Locker, Quest Pouch and other bags): a count, then 8-byte item
  records, any number of them. The game writes the whole list on every save (save screen, Save & Quit, quick
  save) and reads it all back on load, and it shows a record only in a bag whose kind matches the record's kind
  number. If the mod stores the extra pages there under a kind number no bag uses, the game itself saves, loads
  and keeps them, and never shows them anywhere. No new file, no change to the save format, no sidecar. (Read
  from the code and checked against two real save files; not yet run on the rig.)
- **Uninstalling should lose nothing** (same evidence). Without the mod, those records sit unseen in the save and survive every re-save;
  reinstalling brings the pages back. A manager command can also move them into free party slots in a save file.
- **Weight is not a question:** the game's load counts only what the characters wear, never the 100 slots, so
  extra pages weigh nothing either, as page 1 already does.
- **What the game must still see:** quests and NPCs look items up by id through one search (0x5F6530) and four
  callers, the same four that game-fixes' Quest Locker fix (`quest_bags`) already widens; that fix shows how to
  answer "found" for an item outside the 100 slots and take it from there. Everything else the game does
  with an item (use, sell, equip, workshop, combat, the bar) works on a slot number the player picked, so the mod
  swaps the item into page 1 first.
- **Pickup:** every pickup path asks one routine for a free slot (0x5F5770). When page 1 is full the mod can make
  room there (move one ordinary page-1 item onto the pages) and the game's path then runs as usual: loot, TAKE
  ALL, shop purchases, script gifts, pickpocketing. One map event (action 75, an item handed over) asserts a
  free slot and has no full-pack branch at all; with room always made it can no longer reach that.
- **Options:** A, pages in the container list with the searches widened (recommended); C, the same storage but
  quest items and keys stay on page 1 and the game's searches are left alone (cheaper, a first step to A);
  B, a block appended to the save file (works, but a save made without the mod drops it: rejected); D, pages
  that swap the game's 100 slots in and out (rejected: everything the game sees changes with the page shown).

## 1. Where the extra pages can be saved

**The save file** (slot n: `%03i.SVG` in the game folder; wiki-checks-followup.md). One writer, one reader:

- **Save 0x58D220** (thiscall, the explore screen). Callers: the save screen 0x58D060 (also behind Save & Quit
  `[?]` not traced to the menu item) and QUICKSAVE 0x5A3250 (no slot name yet → it opens the save screen, which
  ends in 0x58D220 too). The file is opened `wb+` (0x4B71F0), so **every save rewrites the whole file**.
  Order of the blocks:
  header 0x4063 (built fresh), game object 0xEFB5 ([0x6C34B0], holds the 100 slots at +0x48F0), then screen
  blocks 0x21E0 (+0x21E), 0x71D (+0x4F1), 0xB0 (+0x20A), 0x48 (0x496710), 0x2500 (+0x222), 0xCF6 (+0x236),
  0x1A4 (+0x23E), 0x7C00 (NPCs, +0x22E), 0x4E0 (+0x242), 8 (the held item, screen +0x28), 0x10 (+0x226),
  0x46 (+0x22A); then **the container list** (dword count from 0x5B5530, then each 8-byte record from 0x5B5590);
  then the map changes (dword count, then per changed map cell `word id` and either one zero byte or its 12-byte
  record, compared against a fresh copy of the map data). Then it measures the file (0x4B7600), reads it all back,
  puts the **byte sum of everything after the header** at header +0x52 and the **file length** at +0x56, and
  rewrites the header.
- **Load 0x58DA30**, called only from 0x569F50, which first builds a fresh explore screen (0x56A390, which also
  allocates an empty container list at screen +0x4E5) and loads into it. The load reads the same blocks in the
  same order with `fread`s of fixed sizes (0x4B76A0), the list through clear 0x5B5800, reserve 0x5B52E0 and a
  push_back 0x5B5610 per record, **with no test on the records**, and stops after the map changes. Neither the
  load nor the slot list (0x5F9F40, reads only the 12 headers) reads header +0x52 or +0x56: no check of the sum or
  the length was found `[?]` (only these two paths were read; no other reader of the header fields was searched).
- **Real saves** (read-only, two of them): header +0x52 equals the byte sum from 0x4063 on,
  +0x56 equals the file length, the container list's count sits at **file offset 0x20EE5** (empty in both) and the
  map-change list after it ends exactly at the end of the file. So the layout above is complete: nothing follows.

**The container list** (items.md "Containers"): a `std::vector` of 8-byte item records at [screen +0x4E5]; the
record's flags bits 26..31 hold the kind (6 bits, 0..63) of the bag it belongs to (definition byte +9; CONTAIN.DBS
has 17 kinds, so 1..16 at most are used). Every reader of [screen +0x4E5] in the exe (byte scan for the
displacement: 21 hits) is the screen's constructor 0x56A390 and destructor 0x56B520, the save, the load, the
kind count 0x598C70 and the bag window 0x598D60. The window lists only records whose kind equals its bag's
(`flags >> 26 == definition +9`), counts its cells by the record's place in the whole list (so foreign records in
between do no harm), takes a record out by erasing it from the vector (0x5B5770) and puts one in with push_back.
The list's vector helpers (0x5B5530 count, 0x5B5590 get, 0x5B5610 push, 0x5B5800 clear) have no other callers.
game-fixes `quest_bags` reads the list but only for kinds below 32.

**So a record with a kind no bag has (for example 63) is saved, loaded and kept by the game's own code, shown
nowhere, counted nowhere, and survives saves made without the mod.** Its other bits are the item's own (the window
strips bits 26..31 when an item comes out, 0x5996xx, `& 0x3FFFFFF`); the mod would clear them the same way.

Answers to the questions:
- *Append a block to the file?* The load would ignore it (fixed reads, stops after the map changes), and the save
  hook could add it before 0x4B7600 so the sum and the length include it. But every save without the mod
  (`wb+`) drops it, and the mod needs a hook on both save and load. Not needed: the list above does the job.
- *Unused region?* Not needed either; proving a byte of the fixed blocks unused would mean tracing every access
  (difficulty.md (a) had the same problem).
- *Re-save, quick save, save over an old slot:* all go through 0x58D220, which writes the whole list again.
  Every game start builds a fresh screen, so the list starts empty: 0x56A390 is called from 0x569F50 (load)
  and from 0x569EB0, 0x56A050 and 0x56A1E0, the three other starts (the same three that rebuild the critical
  bitset, critical-items.md).
- *A save copied or deleted outside the game:* the pages travel inside the file, so they follow it.
- **A rig check (save, load, re-save with a kind-63 record) was not run `[?]`;** static RE and the two real files
  agree. Recipe for the build lane: plant a record `<id> 01 01 (flags | 63 << 26)` by pushing it through
  0x5B5610 on [screen +0x4E5] (or a save edited at 0x20EE5, sum at +0x52 fixed), QUICKSAVE, check the file, quit,
  LOAD GAME, check a Locker window does not show it, save again, check the file again; once with the mod off.

## 2. What the game must still see

Every routine that reads the 100 slots (byte scan for +0x48F0, +0x48F2..+0x48F4: 69 hits in about 30 routines),
grouped by what the pages need.

**Searches by id or property: widen them (hook) or keep the item on page 1.**

| Routine | What | Callers | Pages |
|---|---|---|---|
| 0x5F6530(id, &slot, &equipped) | equipment of the 8 members, then slots 0..99 | `TakeItem` 0x4D5EC0 (0x4D5F83), `FindItem` 0x4D6810 (0x4D684D), map action 15 (0x580352), action 125 (0x5842A0); also `ItemIsEquipped` 0x4D5D30 and 0x578670 ("who wears it", needs equipped = 1) | the four non-equipment callers: hook, as `quest_bags` does (a hit answers slot 100 + i; the two takes, 0x4D61C2 `TakeItem` and 0x584341 action 125, take from the list). The two equipment-only callers: not affected |
| 0x5F7400(n) | an item whose flags bits 8..9 = 1 and low byte n, equipment then slots | map action 104 (0x5833A2; one map record) | hook the same way, or pin such items `[?]` (which item the record wants is not known) |
| 0x5F6410(class) | first of slots 0..19 of a class | script `FindItemCategory` 0x4D68B0; no script calls it | does not matter |
| 0x5F5CA0(id) | unlock: clears the type's critical bit and bit 24 on its copies | script `UnlockItem` 0x5DA910, map action 52 (0x57F123) | the mod clears bit 24 on page records too (quest_bags already does it for its list) |
| 0x5F57C0 | counts used slots | only 0x571CF0, the body of a script function (0x4D5A70, name `[?]`): runs the treasure list 0x571D50 and returns used-after − used-before, the number of items taken, to the script | with the pickup hook, each item that makes room for another leaves page 1 as one arrives, so the difference under-counts (0 once page 1 is full). Hook 0x5F57C0 to add the page records to its count (its only caller, so nothing else changes) |
| keys (mod) | quick-equip `keys.rs`: the party's key for a lock | the mod's own click on a lock | the mod searches the pages too. The game's PICK LOCK needs the key on the pointer only |
| critical-type bitset game +0x8BE2 | per type, not per copy | selling's refusal (0x5F5BD0), scripts' `IsCriticalItem` | not affected |

Scripts that check the pointer (`GetMouse(true)`, NPC05, NPC18) look at the held item: not affected.

**Actions on a slot the player picked: the mod swaps the item into page 1 first.**
- The bar picker 0x56C7C0(show message, message id) is modal: it sets the picking pointer (shape 0x15), pumps
  events until 0x5B3170 reports a clicked bar cell (or the player cancels: −1), restores the pointer and returns
  the slot 0..99. Its callers ask it themselves (none takes a slot as an argument); 8 calls: 0x58FEA0 (an action that
  needs capability 8 `[?]` which), USE 0x5912B0, 0x5925E0 (two calls; capability 7 `[?]`), the item-targeted
  spell routines 0x5BE7A0, 0x5BEBC0, 0x5BF290, and **selling 0x5E1300** (calls the picker at 0x5E138C, refuses critical types and
  containers, price × quantity from +0x48F3, then clears the slot). The item bar click 0x599B50 (pick up, drop,
  merge, swap). The workshop 0x597210 hands the array itself (game +0x48F0) to its grid (0x61B9A0, click
  0x620840), so recipes work on page-1 items and the held item. The item bar object (0x5082D0, built in 0x58BD90)
  also holds the array pointer.
- Combat: a combatant's chosen item is slot +0x381 with id +0x385 (0x5CE0C0, use 0x5CE490, 0x5CF0F0, 0x5D2D30,
  the info lines 0x54D650 / 0x54D970); each checks that the slot still holds that id, so a slot emptied meanwhile
  fails quietly. Pages are not used in combat unless the mod swaps before the choice.
- So the way in for pages is the picker itself: hook 0x56C7C0 (or 0x5B3170, the cell it reports) so that while it
  waits, the pages can be turned and an item on page N clicked; the hook then moves that item into a free page-1
  cell (or swaps it with a page-1 item when none is free) and returns that cell's slot. SELL, USE, the item
  spells and the other actions then run as the game wrote them. Our own character screen (2.84) does the same
  before it calls a game routine with a slot. Shops: SELL from page N = this swap, then the game's 0x5E1300. No sell list exists in the game
  (selling is "pick one item"), so selling from any page is this swap and nothing more.

**Routines that only page 1 gets (a choice for the user).**
- **Recharge** 0x5F6BC0 (from the clock 0x5A0E20): every slot whose definition has a recharge period +0x68 gains a
  charge each period up to +0x66; only the 100 slots, not even worn items. Items on the pages would not
  recharge unless the mod runs the same rule over them (cheap: one loop over the records with the same test).
- **Item damage** 0x585EC0(n), run from 0x586400 (a hazard that hurts each member, effect 0x13 `[?]`; called by
  two map-event cases at 0x57D05B and 0x57D6B4, message `@GUI` (1, 0x54) `[?]` which, and by the cell routine
  0x586CB0 with a value from the map data): destroys pack items whose definition word has bit 12, that aren't bags,
  critical or bit 10, when a roll beats definition +0x1A plus a party effect. Items on the pages would be safe
  from it. The mod could apply it to the pages too `[?]` (what the hazard is, and whether that matters, untraced).

**The mods' own readers of the 100 slots** (a grep of `mods/` for `48F0`; the build lane decides for each whether
it should see the pages): `character/src/lib.rs` (the character screen), `game-fixes` `cells.rs`, `quest_bags.rs`,
`twohand.rs`, `info/src/explore.rs`, `quick-equip/src/lib.rs` (keys included), `selftest`, `split-stack`.

## 3. Weight

The load (0x5F3B40, 7 callers) sums weight (definition short +0x22) × quantity over each character's **11
equipment slots only** (character.md "Max Load"); no routine sums the 100 party slots. So the pages need nothing:
they weigh nothing, as page 1 already does. Counting them would be a new rule the game doesn't have (and would
have to land on some character); not recommended, no option needed.

## 4. Shops

- Buying: both buy menus (0x572710, 0x572F70) ask 0x5F5770 for a free slot when BUY is pressed; with none they
  refuse with "INVENTORY FULL!" (`@GUI` 100) in the menu and keep the money. With the pickup hook (5) a purchase
  always finds room. (Their "CRITICAL ITEM DROPPED" lines, 0x572BC5 / 0x573796, are another path, see
  critical-items.md.)
- Selling: one item at a time through the bar picker (2). Selling from page N = swap into page 1, then the game's
  path; the refusals (critical type, bag) stay the game's.

## 5. Pickup: the paths that end in "full"

All of them ask **0x5F5770** (first empty slot 0..99, −1 when none; fastcall on the game object) and then store
with 0x5F5830 (item, slot; sets bit 25 if the type is known) or 0x5F58F0 (id, slot; sets bit 24 from the
critical bitset). Its ten callers:

| Caller | Path | Today with a full pack |
|---|---|---|
| TAKE/LEAVE window 0x5720C0 (0x57230C TAKE, 0x572499 TAKE ALL) | loot, treasure lists (0x571D50, 0x571F00 through 0x571CF0, 0x5719F0, 0x571870), after a fight, quest hand-overs (0x5715F0) | the item goes to the floor, "INVENTORY FULL!" when the window closes |
| shop buy 0x572710 (0x57297D), 0x572F70 (0x57361D) | buying | refused, "INVENTORY FULL!" |
| script `FetchItem` 0x4D7390 (0x4D7422) | an NPC or script gives an item | returns false, nothing given (what each script does then was not traced; with the mod the call always finds room unless page 1 holds only quest items, keys and bags) |
| map action 75 (case 0x4A at 0x580BF4 in 0x57C620; cases are action − 1, wiki-checks-followup.md) | a map event gives an item | **asserts** a free slot (rpggame.cpp line 0x2273) and stores into slot −1, which asserts again in 0x5F58F0 (`[?]` what the assert does in this build: the game's "fatal crash" box seen in s53 is a candidate) |
| pickpocket 0x5E76A0 | steal from an NPC | refused before the roll, message `@GUI` (1, 0x36) |
| console 0x59D970 (two) | the developer console's item command | nothing |
| map editor 0x525B70 | developer tool | nothing |

**The hook:** 0x5F5770 (79 bytes; a 5-byte jump at its start). When the game's own scan finds a free slot, return
it unchanged. When it finds none: pick a page-1 item that may leave (not critical, not a key, not a container,
not the bar's selected cell, see the options), move it to the pages (push_back with the reserved kind), and
return its slot. The new item then lands in that page-1 cell. Two paths ask for a slot before they know they will store
anything: pickpocketing asks before the roll, the buy menus before the price and credit check. A failed
theft or a refused purchase would still have moved one item onto the pages: harmless (nothing lost, the item
is one page further), but the hook can instead only mark the cell to free and move the item when 0x5F5830 /
0x5F58F0 actually store into it `[?]` choose in the build.
Which item makes room is a matter of taste `[?]` for the user: the last cell's (page 1 behaves as the top of one
long list and the newest item shows on page 1), or the new item moved on to the last page afterwards (when the
window closes or at the next frame, so no caller that still holds the slot number sees it vanish).
Bags: an item stored in a bag (0x598D60) is not a pickup and needs nothing.
TAKE ALL ITEMS (the window's own take-all, 2.100) asks 0x5F5770 once per record, so with the hook it fills the pages
as single takes do; rig s102 in critical-items.md "TAKE ALL ITEMS".

## 6. Uninstalling the mod

- With the pages in the container list (options A and C): the records stay in every save, unseen, and the game
  without the mod keeps writing them back. Nothing is lost; reinstalling shows them again. A player who wants
  them back in the game's own 100 slots without the mod needs one of:
  - an **in-game command** ("bring pages back"), filling free page-1 cells from the pages, as far as room allows,
    then save;
  - a **manager command** on save files: records at file 0x20EE9 (count at 0x20EE5) whose kind is the reserved
    one go into empty slots at file 0x8953 + 8·n (0x4063 + 0x48F0), their kind bits cleared, the count and the
    file shortened by 8 per record moved, and the header sum at +0x52 and length at +0x56 rewritten. The rest
    stays on the pages; the tool reports how many did not fit.
- The manager can warn at uninstall when a save holds page records (it can count them at 0x20EE5 without the
  game).
- With an appended block (B), a save made without the mod would lose the pages for good.

## Options for the user

**A. Pages in the game's container list, the game's searches widened (recommended).**
Storage as in 1 (a reserved kind, say 63). Hooks: 0x5F5770 (make room), the four `quest_bags` search sites plus
0x5F7400 and the unlock (pages count as the party's items for quests, NPCs and map events), our character
screen and the bar picker swap a page-N item into page 1 before any action, keys.rs searches the pages,
optionally the recharge (and item-damage) rules over the pages.
Cost: moderate; the search hooks exist already in `quest_bags` (same list, same "slot 100 + i" answer), so most
of it is extending a known pattern; the character screen's paging is the bulk. Save safety: highest available:
the game's own writer and reader, its own checksum, no file of ours, nothing lost without the mod. What could go
wrong: a kind clash if a later game build adds a bag kind 63 (not on the only build we support); a search caller
we missed would not see page items (all 6 callers of 0x5F6530 are listed above); a swap during a routine that
holds a slot number (do swaps only at the start of the player's action). What a player notices: a pack with no
end; quests find items on any page; items picked up with page 1 full appear as usual, nothing drops to the floor;
pages don't recharge unless we add it.

**C. Same storage, the game sees page 1 only; quest items and keys stay there.**
The pickup hook and the paging, but no search hooks: critical items, keys and bags never leave page 1
(the hook never picks them, the screen refuses to move them). Cost: lowest. Risk: a script or NPC asking for an
**ordinary** item (FindItem / TakeItem on a non-critical id, map actions 15/125 records such as items 92, 381,
395, 403: items.md) says the party doesn't have it while it sits on page 2; the player must move it back. If
page 1 fills with critical items alone (184 critical types exist), pickup must fall back to the game's
"INVENTORY FULL!". A good first build step: A is C plus the search hooks.

**B. A block appended to the save file (rejected).** The load ignores trailing bytes, and a save hook could
write it inside the checksum. But every save without the mod (or with it disabled) drops the pages for good, a
crash between the game's write and ours loses them, and it needs save and load hooks of our own. Strictly worse
than A's storage.

**D. Pages that swap the game's 100 slots (rejected).** Turning a page would exchange the 100 slots with the
stored page, so the bar, the workshop, selling and using all work on the shown page natively. But the game's
searches then see only the shown page (quests would still need A's hooks), combat's stored slot numbers point
at other items after a turn, and an uninstall leaves whatever page was showing. More risk for little gain.

**Recommendation: A, built as C first** (storage, pickup hook, paging, swap-in for actions), then the search
hooks. Open for the user: which item makes room when page 1 is full (5), whether pages recharge (2), and whether
the manager gets the "bring pages back" command or a warning only (6).

## Built (s101): option A built C first (`character` mod, `mods/character/src/pages.rs`)

A, built as C first, was picked (s100). What the code does (addresses as above):

- **Page records:** the container list's records whose flags bits **28..31 are all set** (kinds 60..63 of bits
  26..31). Bits 26 and 27 stay the item's own junk and lock marks (2.97/2.98, docs/re/item-marks.md) while it
  sits on a page and come back with it; leaving a page clears bits 28..31 only. No bag uses 60..63: the item
  definitions' container byte +9 holds 0..15 only (1 009 items 0, one item each of kinds 1..15; CONTAIN.DBS is
  289 bytes = 17 records of 17), and the bag window lists only records whose kind equals its bag's, so the game
  ignores them as it would kind 63. The pages are those records in list order, 100 to a page; the list grows
  through the game's push 0x5B5610 and shrinks as quest_bags' erase does.
- **Pickup** (setting `pages`, on): entry hooks on 0x5F5770 (free slot; with none, the last page-1 cell whose item
  may leave), 0x5F5830 and 0x5F58F0 (stores; both assert an empty slot, so that cell's item steps onto the pages
  first, then the newcomer goes to the end of the pages and the old item returns; a quest item, key or bag as
  newcomer keeps the cell). What may leave: not critical (copy bit 24 or definition word +0 bit 0), not a key
  (class 41), not a bag (+9 ≠ 0). The callers read after the store: TAKE, TAKE ALL, both buy menus, pickpocket
  and the console only touch the bar selection (+0x4C12) with the slot afterwards. Script `FetchItem` 0x4D7390
  (s101, read whole): asks 0x5F5770 once; with −1 it returns false; else it takes the item named (a lookup by
  name over the item table, skipping critical types, word +0 bits 3 and 14, and classes 0x2C, 0x38, 0x3C, 0xF),
  plays sound 0x52, stores with 0x5F58F0(id, slot), redraws that one bar cell (0x56DFE0(slot)) and returns true.
  Nothing reads the slot's contents after the store, so a gift with page 1 full lands as a pickup does: on the
  pages, or on page 1 for a key (class 41 passes its filter; critical items never reach it). Shown statically;
  the same 0x5F5770 → 0x5F58F0 path is the console's SCARFUP, which the rig ran (below).
- **Treasure count** 0x5F57C0 + the page records; **recharge** 0x5F6BC0 (thiscall game, tick; `ret 4`) runs the
  same rule over the page records.
- **Searches (A):** 0x5F6530 at its entry (the four quest_bags call sites and the two equipment callers all reach
  it; hooks chain with quest_bags' call-site patches): a miss with the id on a page brings that item into page 1
  (a free cell, else in place of the last cell that may leave) and searches again, so every caller gets a real
  slot and no take needs changing. 0x5F7400 (map action 104; returns a bool only) answers yes for a page item.
  0x5F5CA0 clears bit 24 on page copies.
- **Bar picker** 0x56C7C0 (thiscall screen, show, message id; `ret 8`; returns the slot) and 0x5B3170 (asked every
  turn of its loop): PgDn / PgUp show the next run of page items in the page-1 cells that may leave ("PAGE n OF m
  (PGUP / PGDN)" in the message box); on a pick the cells and pages go back as they were and the picked item is put
  in page 1 (a free cell, else the last movable cell's item takes its place on the page); a cancel restores all.
- **Weight** (`page_weight`, off): 0x5F3B40 (thiscall record; worn items into the load short +0x26, then the
  encumbrance 0x5F3510, fastcall record) gains an equal share of the page items' weight (+0x22 × quantity) over
  the present characters, and the encumbrance is worked out again. The game counts no pack item, so off is the
  game's rule. Every page write goes through `set_items`; when it changes the pages' total weight, it runs
  0x5F3B40 again on each present member (s102: before, a move to or from the pages showed only at the next
  equipment change; rig: Platinum Armor to a new page, Flint's LOAD 4 → 8 lb at once, 8 members). The store
  hook's move (written in place) reweighs too; the bar picker's shuffles for show do not (its lock held or a
  pick open), its pick does, against the pages as the pick began. Rig (shop spot, `shop_npc = 11` Smithers,
  page 1 filled with Golden Armor): buying a Lance with page 1 full, every member's load short +28 tenths at
  once (Flint 47 → 75), a Pole Fork +4; `sell_test` SELL picker, PgDn to page 2: loads unchanged while browsing;
  picking the page item: +41 each (the Golden Armor of cell 99 went to the pages in its place). No dumps.
- **Screen:** store slots 100 + k are page item k; page arrows, a tab per page with its count, PgUp / PgDn,
  NEW PAGE while an item is held and no page has room; an action on a page item brings it to page 1 first;
  SORT sorts page 1 and the pages each in place; AUTO-STACK works on page 1.
- **Manager:** `grimoire-mods pages-back [SAVE...]` moves page records into a save's free slots (bits 28..31
  cleared), keeps what doesn't fit, rewrites the count, sum and length; uninstall (CLI and app) warns when saves
  hold page items and the app offers the same move.

**Rig (s101, display :121, 3440x1440 unless said; `tools/test/pages_save.py` reads and plants records):**
- explore spot, page 1 filled with mem.py: console SCARFUP 300 → "Half Moon went to the pages", one page record.
  F6 → 001.SVG holds it, sum and length right. SCARFUP 760 (Quest Locker) → stays on page 1, ?Lance? to the
  pages. The Locker's window: empty. F6 again: two records.
- Mod off (`character.enabled=false`): LOAD 001 → both records in the list, Locker empty, a step, save over 001:
  both records kept, sum right, the game runs on. Mod on again: the screen shows 102 items, PAGE 2 with 2.
- Screen: a page-2 item dropped on the full PAGE 1 tab: "Page 1 is full."; a key dropped on PAGE 2: refused; an
  ordinary item dropped on PAGE 2: moved (3 records); click a page-2 item, PgUp, click page-1 cell 98: exchanged.
  (Found and fixed on the way: the bar refresh was handed the game object instead of the screen and hung.)
- Recharge: Ring of Power (96: period 30, up to 8) at 0 charges on page 2 and on page 1, rest → both 8.
- Search (A): Paragon Minor 948 as a page record, step on (128, 155) → the Ganesha scene ran; 948 now in a
  page-1 cell, the item it displaced back in its page place.
- shop spot: two purchases with page 1 full → both to the pages. selftest Ctrl + Alt + click on Agatha's action
  icon (SELL to NPC 4) → picker, PgDn → "PAGE 2 OF 2", the cells show the page items; picked one → "GORLO OFFERS
  220 GOLD?", ACCEPT: gold +220, that item gone, the other still on page 2, page 1 as before.
- Manager: a copy of 001 with slot 50 cleared, `pages-back`: "1 moved, 1 left (no room)", 001 "0 moved, 2 left";
  loaded without the mod: slot 50 holds the item, one record left, the game runs.
- 1920x1080 and 4:3 (1440x1080): a save with 250 page items (planted with a script): PAGE 3 OF 4 with four tabs,
  WEAPONS paged 2 of 2; the 4:3 layout's tabs and "PAGE 2/4" fit.
- The rig runs above used kind-63 records (bits 26..31 set); since the switch to bits 28..31 the mod reads
  those as page records too (63 has bits 28..31 set).
- After the switch to bits 28..31 and the merge of 2.97/2.98 (s101): shop spot, two purchases with page 1 full →
  records `f0000604` (bits 28..31 set, the marks clear). JUNK (J) on a page-2 item on the screen → `f4000604`,
  "marked as junk". SELL (selftest `sell_test`) → "SELL ALL JUNK (1 ITEM)" counts the page junk → "SOLD 1 JUNK
  ITEM: 220 GOLD"; with page 1 full the last movable item took the sold item's place on the page. The Equipment
  tab's button row (LOOK .. LOCK, ASSAY ALL) fits at 3440x1440 and 4:3. A save planted before the switch with
  kind-63 records (bits 26..31 set) shows those items marked junk and locked: no such save exists outside this
  lane's rig (the old encoding never shipped).
- Choices of taste: `page_weight` off by default; AUTO-STACK stays on page 1; SELL JUNK and an action on
  a page item with page 1 full move the last item that may leave onto the page in its place; MERGE refuses two
  page items ("put one of the two on page 1 first"); the bar picker turns pages over the page-1 cells that may
  leave, not over all 100.
- Merged build at 1920x1080 (s101): explore spot, page 1 filled, SCARFUP 96 → "Ring Of Power went to the pages";
  a Half Moon dragged from page 1 onto the PAGE 2 tab → page 1 99, PAGE 2/2 with the ring and the Half Moon; the
  button row (LOOK .. LOCK, ASSAY ALL) and the page tabs fit.
