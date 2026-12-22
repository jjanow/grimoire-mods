# Critical (quest) items and CRITICAL ITEM LOCK (s51)

Community NR4 (research/community-issues.md): players want to drop or sell quest items they no longer need and
don't find the option. Traced in the current build (retrore on `grim-spells`, raw byte searches of the exe for
every reference to the option and its block); rig s51 on a Quick Start party (scratch copy).

## The option

- SETTINGS (game menu, the dice button) opens the **Configuration** screen (0x58E170); CRITICAL ITEM LOCK is
  field 9 of the game.cfg record at 0x6C34C0, the dword **0x6C34E4** (file offset 0x24). Value list 0x6B38D0,
  entries of 0x44 bytes (value, the value a click moves to, name): **0 ALWAYS** (→ 1), **1 NONE** (→ 2), **2
  ADAPTIVE** (→ 0). So a click cycles ALWAYS → NONE → ADAPTIVE. (The second column, called the default flag in
  keywords.md, is this "next" value: the two-value lists hold 0 → 1, 1 → 0.)
- **Default ADAPTIVE:** 0x49A000 fills the record's defaults (field 9 = 2).
- Rig s51: the screen showed ADAPTIVE with 0x6C34E4 = 2 (the copied install's game.cfg holds 2); one click on
  the button: ALWAYS, 0x6C34E4 = 0 at once; another: NONE, 1; ACCEPT wrote 1 to game.cfg +0x24.

## Who reads it

- **One reader:** the floor drop 0x599E90 (`cmp dword [0x6C34E4], 1` at 0x599EF8). No other instruction
  addresses 0x6C34E4. The rest of the block is reached only through its base: the Configuration dialog
  (0x4079D7 thunk, given the record) opened from the main menu (0x4C9851, title `@GUI` 0x29 "SETTINGS") and from
  the game menu (0x58E1F5); 0x4CA0DB and 0x4CA2D2 hand the record to two objects (thunks 0x402446, 0x404412;
  probably game.cfg read and write `[?]`); 0x4CA43E..0x4CA606 read and write its first dword; the defaults
  0x49A000 (via 0x4069E7 at 0x4CA108, and 0x499FD0 at start-up, 0x6761F0) and the field getters 0x5B3AC0 (+0x30, difficulty; called at 0x581B16,
  0x58E10E, 0x5A305E), 0x5B3FC0 and 0x5B3F00 (+0x10, wandering monsters; 0x587F30). None reads +0x24.
- So **ALWAYS and ADAPTIVE behave the same**: both refuse a critical item at the floor; NONE lets it drop. Nothing
  else in the game looks at the option: selling, the TAKE/LEAVE window and the container window ignore it.
  game-fixes `leave_follows_lock` (s52) adds a second reader at LEAVE (below).

## What makes an item critical, and what lifts it

- An item **definition** is critical when its word +0 bit 0 is set (184 definitions: items.md). At a new game
  0x58CD50 copies that bit for every definition into the party's **critical-type bitset** at game +0x8BE2
  (0x613BD0 set/clear per id). When an item enters a slot (0x5F58F0), the copy's flags bit 24 is set from that
  bitset (the "* CRITICAL *" label of the hover is that bit).
- **Unlock:** 0x5F5CA0(id) clears the id in the bitset and bit 24 on every copy in the party's equipment and
  slots. Callers: the script command `UnlockItem` (0x4D6540 → 0x5DA910) and map event action 52 (items.md).
  This happens whatever the option says. **Unlocks last through a save:** loading (0x58DA30) first rebuilds the
  bitset from the definitions (0x58CD50, also called at 0x569F1F, 0x56A125, 0x56A2D0 `[?]` which starts), then
  reads the saved game object (0xEFB5 bytes from [0x6C34B0], which holds +0x8BE2) over it, so an unlocked type
  stays unlocked. It is the only "adaptive" part, and it runs under ALWAYS too; whether
  the designers meant ALWAYS to ignore unlocks is unknown `[?]`. How many quests call `UnlockItem` (players
  report that it rarely works, 2017 and 2021) was not counted `[?]`.

## Where the game refuses a critical item

| Where | Test | Message | Option? |
|---|---|---|---|
| Floor drop (square button), 0x599E90 | copy bit 24, at 0x599EED; then 0x6C34E4 ≠ 1 | sound 0x41; message line: 0x610C90, 0x6113B0, then 0x6118B0(`@GUI` 30 "CRITICAL!", 3, 1, 0, 0xD) at 0x599F4A | yes |
| Selling (meeting action, 0x591240 → 0x5E1300) | the type in the bitset (0x5F5BD0 → 0x613B70(game +0x8BE2, id)) | sound 0x41; message line: a blank line (0x6118B0 at 0x5E14B4), then "CRITICAL!" (0x60E980 `@GUI` 30; 0x6118B0(text, 1, 1, 0, 3) at 0x5E14D6), then a 1 000 ms pause | no |
| TAKE/LEAVE window, LEAVE (0x5720C0 case 1) | copy bit 24 at 0x5723F4 | sound 0x41; "CRITICAL!" (0x60E980 `@GUI` 30, in a `GString`) passed to 0x4FF720 (call at 0x572422): the window's one-line item-name box (rig s52, s53) | no; yes with game-fixes `leave_follows_lock` |
| Container window (Quest Locker etc.), 0x599493 / 0x599600 | copy bit 24 | none (the item stays on the pointer); game-fixes `quest_bags` lets the Locker and the Pouch take them | no |

Shops that can't fit a bought item drop it on the floor and say "CRITICAL ITEM DROPPED" (`@GUI` 117) for a
critical one (0x572BC5, 0x573796); not a refusal. Selling also refuses any container (definition +9).

## The message line

- The exploring screen's message object is screen +0x4FD; 0x6118B0 (thiscall; text, four values; `ret 0x14`)
  lays the text out (0x6114C0: copy, optional `[..]` field substitution when the fourth value is set, then
  0x427EF0 at the box width) and adds it as a line under the ones already shown; 0x610C90 and 0x6113B0 start a
  new message.
- One line holds about 38 characters of its font and is **centred and cut, not wrapped** (rig s51: a 66-character
  line lost both ends). Several calls stack lines (rig s51: three lines, centred, all whole).

## info `critical_hint` (s51)

- On by default (key in `[info]`). The two message-line refusals get extra lines under "CRITICAL!": the floor
  drop "SETTINGS: CRITICAL ITEM LOCK" / "NONE LETS YOU DROP IT."; selling "QUEST ITEMS CANNOT BE SOLD." /
  "SETTINGS: CRITICAL ITEM LOCK" / "NONE LETS YOU DROP THEM." The `call` to 0x6118B0 at 0x599F4A and at 0x5E14D6
  is pointed at the mod (bytes checked); it shows the game's line, then its own with the same values (no field
  substitution).
- **LEAVE (s53):** the refusal's text goes to the window's one-line item-name box (the box that shows the
  selected item's name), not the message line, which the window covers. The call at 0x572422 (`call 0x402310`,
  the thunk of 0x4FF720, thiscall window; a `GString`: vtable, +4 the characters, +8 capacity, +0xC length) is
  pointed at info (bytes checked). Only when game-fixes `leave_follows_lock` is on (its `call` at 0x5723F4 is in
  place: byte 0xE8, read at each refusal, so the order the mods load in doesn't matter) does info set the game's
  string to "CRITICAL! SEE SETTINGS" (0x4FA4E0, the `GString` = C string setter) before the game's call; with the
  option off NONE doesn't help there, so the game's "CRITICAL!" stays. One line: the 22 characters fill the box
  (rig s53). The item's hover and the game menu icon name the option in full. A plain `char*` passed in place of
  the `GString` showed nothing (the box kept the item's name; first s53 build).
- The info texts name the option too: an item's hover (critical items), the FLOOR button, the game menu button.
- **Rig s51** (Quick Start, scratch copy): the Owl Figurine (critical) from bar slot 0 onto the floor button with
  ADAPTIVE: refused, the box read "CRITICAL!" / "SETTINGS: CRITICAL ITEM LOCK" / "NONE LETS YOU DROP IT."; set
  to NONE in SETTINGS and ACCEPT: the owl dropped (the floor button showed it). Selling, with NONE: a throwaway
  selftest build whose Ctrl-click ran the sell action 0x591240 (NPC 4, play mode poked to 3), then a click on the
  owl in the bar: refused, the box read "CRITICAL!" / "QUEST ITEMS CANNOT BE SOLD." / "SETTINGS: CRITICAL ITEM
  LOCK" / "NONE LETS YOU DROP THEM." (all whole), so selling ignores the option as traced. The owl's hover
  showed the new "Critical (a quest item)" line.

## The TAKE/LEAVE window and game-fixes `leave_follows_lock` (s52)

- **The window** 0x5720C0 (thiscall on the explore screen; caption, a list of 20 item records of 8 bytes, how many
  may be taken: 1 or −1) shows a list built for it on its caller's stack: treasure and loot (0x571D50, 0x571F00,
  0x5719F0, 0x571870, after a fight 0x595B70, 0x5C4FF0, 0x5E52F0, 0x5EA8D0) or one item handed over (0x5715F0
  from map events at 0x580DBE and 0x5814B4, 0x5EA660). Each record gets bit 24 from the party's critical-type
  bitset (0x5711B0). With a count of 1 the window greys LEAVE and TAKE ALL (0x423670), so a single handed-over
  item can only be taken. The loop ends when the list is empty or the count is reached; nothing reads the list
  after the window returns.
- **TAKE** (case 0): into a free slot (0x5F5770, 0x5F5830); with none free, onto the floor (0x5710C0(record,
  square [game +0xA37F], 0x21), as the floor drop does) and, when the window closes, "INVENTORY FULL!" or "CRITICAL
  ITEM DROPPED" (`@GUI` 100 / 117, [ebp−0x4C]).
- **LEAVE** (case 1): a critical record is refused (above); any other is cleared (0x53F540 zeroes the 8 bytes)
  and nothing else happens: **a left item is gone for good** (not on the floor, not back anywhere).
- **The option** (`leave_follows_lock`, on by default, user decision s52: LEAVE follows the option "as a drop";
  a quest item must not vanish, or a quest could become impossible to finish): the test's `shr ecx,0x18; and
  ecx,1` at 0x5723F4 (bytes checked) is a call to a stub that also reads 0x6C34E4. With NONE (1) **a quest item
  left goes to the floor**: the stub calls 0x5710C0(record, square [game +0xA37F], 0x21) on the window's screen
  ([ebp−0x10]), as TAKE with a full pack does (it also clears the record), sets [ebp−0x4C] = 117 so the window
  says "CRITICAL ITEM DROPPED" when it closes, and lets LEAVE go on (clearing the already empty record).
  ALWAYS and ADAPTIVE keep the refusal; other items are left as the game has it (gone). Selling (0x5E1300) is
  unchanged (user: no change there).
- **Rig s52** (Quick Start, scratch copy; a throwaway selftest hook moved party slot 0 into the window through
  0x5715F0, its count poked from 1 to −1 at 0x571784 so LEAVE was live): the Owl Figurine (id 572, flags
  0x03000000) with ADAPTIVE: LEAVE refused, the caption read "CRITICAL!"; lock poked to NONE, LEAVE again: the
  window closed, the message box read "CRITICAL ITEM DROPPED", the floor button showed the owl and no slot held
  it; a click on the floor button and on bar cell 0 put it back in slot 0 (flags 0x03000101, critical again),
  floor empty. Control, a Longsword (id 9, not critical) with NONE: left, gone (no slot, floor empty, no
  message). Earlier build (left quest items discarded), option off with NONE: LEAVE of the owl refused
  ("CRITICAL!"), the game's behaviour. ALWAYS and the option off on the final build: s53 results below. Messages such as
  "NEW ENTRY IN QUEST JOURNAL" and "NOBODY REQUIRES HEALING" seen after the windows come from the Quick Start
  story and the Ctrl-click on the action icon `[?]`, not traced.

## s53 results (rig, scratch copy, Quick Start)

Recipe: `[selftest] leave_test = true` (developer option, s53): Ctrl+Shift+click on an action icon hands party slot
0 (the Quick Start owl, id 572) over through the game's 0x5715F0 (thiscall on the exploring screen [0x6C36B8];
item id, 1, [game +0xA387], 0, 0, as the map event at 0x580DA0 calls it), with its window count patched from 1
to −1 at 0x571783 so LEAVE is live; the lock set in `game.cfg` byte 0x24 before the start, or poked at 0x6C34E4.
Calling 0x5720C0 directly with a list built on the mod's stack crashed the game (the game's "fatal crash" box)
both with the action's object and with [0x6C36B8] as the screen, so the hand-over is the way in. Recipe and
click points: tools/test/README.md.

- **ALWAYS** (game.cfg 0, read back 0 at 0x6C34E4), option on: LEAVE of the owl refused, sound and the box read
  "CRITICAL! SEE SETTINGS" (log "info: critical item refused at LEAVE: hint shown"); TAKE put it back in slot 0.
  Same run, lock poked to NONE: LEAVE closed the window, "CRITICAL ITEM DROPPED", slot 0 empty in memory; floor
  button, bar cell 0: slot 0 = id 572, flags 0x03000101 (critical again).
- **Option off on the current build** (`[game-fixes] leave_follows_lock = false`, game.cfg NONE, read back 1):
  0x5723F4 holds the game's `c1e918 83e101`, no "LEAVE follows" line in the log; LEAVE of the owl refused with the
  game's own "CRITICAL!" (no hint: NONE does not help there without the option).

## Leave all: game-fixes `leave_all` (s54, PLAN 2.35, community R16)

- **The window's loop** (0x5720C0): each pass calls the window's update 0x4FF670 (thiscall window; call at
  0x5722C1 through the thunk 0x401212): 1 TAKE ITEM, 2 LEAVE ITEM (only while the LEAVE-grey byte +0x71 is 0),
  3 TAKE ALL, 4 another item selected (+0x76 the selected record, −1 none, compared with +0x7A, the selection last
  reported), 0 nothing. LEAVE ITEM is enabled only while an item is selected (0x4FF300). The list rows carry the
  record index (0x4FE3B0 adds one row per non-empty record of the 20, with its index), so +0x76 is a record index.
  After a LEAVE the game clears the selection (0x4FE750: +0x76 = −1) and rebuilds the rows; a refused critical
  item leaves the selection alone. The pass then counts the non-empty records (0x53FD00) and closes the window at
  0, with its message ("CRITICAL ITEM DROPPED" etc.).
- **The shortcut** (option, on by default): Shift + click on LEAVE ITEM. The call at 0x5722C1 goes through a stub
  that runs the update, then, on a LEAVE with Shift held (`GetAsyncKeyState`), starts a run: that pass and each
  following one it answers 2 with the next non-empty record selected (+0x76 and +0x7A), visiting the 20 records
  once each in order; the run ends with the last record that holds an item. So every item goes through the game's
  own LEAVE case with its rules (the bit-24 refusal, `leave_follows_lock`, info's hint). No room for a fourth button:
  the window's three buttons fill its right column (screenshot s54). A handed-over single item (count 1) keeps LEAVE
  grey, so neither LEAVE nor the shortcut can be used there. The shop's menu 0x572710 uses the same update but is
  not touched (the patch is the TAKE/LEAVE window's own call).
- **Rig s54** (Quick Start, scratch copy; `[selftest] leave_test = true`, `leave_test_items = 4`: party slots 1..3
  are added to the hand-over's list at its call of the window, 0x571796; slots set with `mem.py`: owl, Longsword,
  Shortsword, a second owl). ADAPTIVE and ALWAYS, option on: one Shift + LEAVE left both swords (gone) and kept both
  owls, the box read "CRITICAL! SEE SETTINGS"; log: records 0..3 visited once each. NONE, option on: Shift + LEAVE
  of the two owls closed the window, "CRITICAL ITEM DROPPED", both owls on the floor and picked up again (slots 0, 1).
  NONE, `leave_follows_lock` off: swords gone, owls kept, the game's "CRITICAL!". `leave_all` off: Shift + LEAVE
  left only the selected Longsword; three single LEAVEs then gave the same end state as the shortcut with NONE (owls
  on the floor, swords gone, "CRITICAL ITEM DROPPED"). One item (a Longsword): Shift + LEAVE closed the window, no
  message, slot empty. An after-fight loot window was not reached: three random fights in Briarpatch Woods gave
  gold only. Every caller (treasure, loot, after a fight, a hand-over) runs this same loop and its call at
  0x5722C1; the loot callers pass the count −1 as the selftest's patched hand-over does.
- **The rest of R16, dropped (s54).** "Double-click in lists" (one 2017 post: spell and power lists): the window
  class has no double-click style (0x223 lacks 0x8), so the game never gets double-click messages; each list would
  need its own click timing and its own "pick" path traced. "Repeat the last choice" (2017 post: after LEAVE, select
  the next item so LEAVE can be clicked again and again): leave all covers that need; selecting a row so it shows
  would need the list widget's select routine (not traced), and setting only +0x76 would make LEAVE live with no row
  highlighted, so the player couldn't see what goes.

## TAKE ALL ITEMS: the game's own (s102, PLAN 2.100)

The TAKE/LEAVE window already has a take-all: its third button, **TAKE ALL ITEMS** (0x5720C0 passes "TAKE ITEM",
"LEAVE ITEM", "TAKE ALL ITEMS" to 0x423670 / 0x4FDFD0; game 652,723). So no mod button was added; read whole
(0x5720C0, 0x5710C0, 0x5F5830, 0x560400, the callers 0x571D50, 0x571F00, 0x5C4FF0):

- **The case** (update 0x4FF670 answers 3; the switch's case 2 at 0x572499): records 0..19 in order, while the count
  argument is −1 or fewer than that many were taken. For each non-empty record it asks 0x5F5770 for a free slot,
  as TAKE ITEM does: a slot → 0x5F5830(record, slot) (copies the 8 bytes, sets bit 25 if the type is known, clears
  the record with 0x53F540), the taken count +1 and the bar selection (+0x4C12) set unless 0x509210(slot); none →
  0x5710C0(record, party square [game +0xA37F], 0x21) puts it on the floor (a 12-byte floor record: kind 10, id,
  charges, quantity, flags byte 0x21; the 8-byte record's flags dword is not kept, so the identified bit comes
  back from the type bitset on pickup) and clears the record, and the closing message becomes 100 "INVENTORY
  FULL!", or 117 "CRITICAL ITEM DROPPED" once any critical record (bit 24) went down (117 is never overwritten).
  Unlike TAKE ITEM it plays no sound per item (the closing message plays 0x41). Then every record is empty, the
  count 0x53FD00 is 0 and the window closes with its message. So **the rest is not left in the window: it goes to
  the floor of the party's square**, where the floor button picks it up again.
- **Stacks:** the take never merges (items.md "Merging"): a stack arrives as its own record in a free slot.
- **Greyed** with a count of 1 (single hand-overs, 0x5715F0; a 0x571F00 roll of one item, whose count is the
  number 0x4FD820 rolled). Loot after a fight (0x5C4FF0) passes −1; hoards (0x571D50) pass their script's count.
- **Gold** is not a record in these lists as read (they are filled from TREASURE.DBS rows by 0x4FD180 / 0x4FD5E0
  and, after a fight, the killed NPC's stock 0x5E26B0); where fight gold is credited was not traced `[?]`.
- **The floor** (0x560400 on the square's pointer list) asserts a free floor record (0x5607D0 ≠ −1, pointer.cpp
  line 0xFE); how many a square or map can hold is `[?]` (four at a time did not fail on the rig).
- **With character's pages (2.94):** each take asks 0x5F5770, which the pages hook answers with the last page-1
  cell whose item may leave; the newcomer goes to the pages (or keeps the cell when it is a quest item, key or
  bag, and the displaced item goes to the pages). Only when page 1 holds nothing that may leave does the game's
  floor path run. Nothing in the take path changed for this item.

**Rig s102** (display :131, 3440x1440, explore spot, `selftest.leave_test=true leave_test_items=4`: party slots
0..3 handed over with the count −1; slots set with `mem.py`):
- Room: owl (572, critical), 20 Dizzy Darts (825), Zandrithar Totem (667), Ring of Power (96) → TAKE ALL ITEMS:
  slots 0..3 in that order, the darts still 20, the owl's bit 24 kept, window closed, no message.
- Page 1 with one free cell (99 ordinary items): the owl took the free cell; the darts, totem and ring "went to the
  pages (page 1 full)" (character's log), page 1 unchanged otherwise, window closed, no message.
- Page 1 all owls (100 critical items), four ordinary records: all four to the floor, "INVENTORY FULL!", nothing
  on page 1 changed; all four picked up again from the floor button (667, 96, 825, 667).
- Page 1 owls with two free cells, three owls and a totem in the window: owl and totem into the free cells, the
  next owl displaced the totem to the pages ("Owl Figurine stays on page 1; Zandrithar Totem went to the
  pages"), the last owl to the floor, "CRITICAL ITEM DROPPED"; picked up again into a freed cell.
- Not run: other sizes (the window is the game's own 1024x768 drawing, scaled by fit-screen like every game
  window; no mod drawing involved) and a real fight's loot window (same function, count −1, shown statically).
