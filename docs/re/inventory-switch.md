# The equipment screen and the Inventory Workshop as one place (PLAN 2.8, s49, 2026-12-09)

An s28 mock-up (`images/new_inventory.png`, local) puts the equipment screen and the workshop side by side
on one "INVENTORY & WORKSHOP" screen. Measured on the rig (s49): the game draws at a fixed 1024×768; the
equipment panel is about 535 px wide (245..780), the workshop about 575 px (225..800) and nearly the full height,
so the two side by side need about 1 110 px plus the message area below. The mock-up fits only because both are
shrunk to about 85 % in the paste-up, which the game's 256-colour art can't do cleanly. Chosen (s49):
option C, keep both screens at full size and switch between them in one key or click, the item on the pointer
carried across. `mods/inventory-switch` does that. Options A (draw the mock-up ourselves, art scaled) and B
(rearrange the game's own parts at full size, no party panels or message area) stay open if C isn't enough.

## The two screens

- **Equipment screen** 0x5915A0 (thiscall: the exploring screen object, character index; `ret 4`, returns
  EDX:EAX). Opened by a hand slot (panel elements 7 / 8 → 0x597840 → 0x594930, exploring only: short
  `[0x6C34B0] + 0x4C10` = 0) and EQUIP empty-handed (0x5912B0). Builds the screen (0x4A73E0, 0x6C bytes; +4 and
  +0xC the character's record), greys the bottom icons (0x58CB80(1,0,1)) and loops: pump 0x4BA180, update 0x4A85E0
  (calls 0x4A8460, which sets +0x24: 0 nothing, 1..10 a slot, −2, −1 EXIT), bar, panels; a panel's portrait or
  name plate (elements 0 / 10) switches the character (0x4A7A70), other elements go to 0x597840. Ends on −1:
  frees the screen, icons back. The item on the pointer is not touched at the close.
- **Inventory Workshop** 0x597210 (thiscall: the exploring screen object, character index to select; `ret 4`).
  Opened by the backpack icon and `I` (0x598BE0(4) → 0x597210(0)) and the panel's small icon e9 (0x594980 →
  0x597210(character) when there are no points to spend). Builds the workshop (0x61B9A0, 0xE0 bytes, station 0),
  runs its loop 0x620840, frees it (0x6206F0), icons back (0x58CB80(0,0,1)), bar rebuilt (0x508900, 0x5088C0). A
  bench opens a workshop through another routine with its station. The loop 0x620840 (this = the workshop):
  pump; the sort button 0x620780 (`this` the workshop, first call of each pass); grid click (split-stacks.md);
  craft buttons; panel elements 0 / 10 select the character (+0x70), **other elements are ignored**; then
  0x4B88B0 copies the key byte 0x6C3438 out, and the loop ends on 1 (Escape) or when 0x5018F0 returns 0 (EXIT).
  The pointer item stays on the pointer here too.
- Both are called with the same `this` (the exploring screen object, the one 0x597840 is called on).

## Input bits used

- Key byte 0x6C3438 (set by every translation 0x4B8730, 0 when no key came). Tab is an event key in the table
  (event code 6 / 7): the translation sets the key byte to 0x0F and 0x6C3420 to the event code, but **not** the
  fresh-press flag 0x6C3434 (only keys without an event code get 1 fresh / 2 repeat). So a held Tab's repeats
  can't be told from presses by the game's own flags; the mod asks `GetAsyncKeyState(VK_TAB)` for the release.
- Mouse event 0x6C3428 (0x4B9AD0, every pass: 2 left down, 3 held, 4 left up, then 0) and its position
  0x6C342C / 0x6C3430 in game pixels (fit-screen maps the window's mouse messages before the game sees them).
- 0x557910 (thiscall: panel) returns the panel's clicked element this pass (+0xCD; −1 none). Panel +0xC1 is the
  character's record.
- Buttons generally: 0x428170 (thiscall: button) is 1 when 0x6C3424 = the button's id (+0x18) and 0x6C3420 = 1.

## The mod

Hooks (all chain with other mods' hooks):
- 0x597210 and 0x5915A0 entries (`push ebp; mov ebp, esp; push -1`): run the screen, then whatever it asked to
  switch to, until one closes on its own. Only the outermost wrapper chains; a screen run inside another leaves
  the request pending and the screen beneath closes for it on its next pass.
- 0x4A8460 (equipment update proper): with the equipment screen on top, a pending request, a Tab, or a left-up
  click inside the backpack icon's circle (745,655, r 34; the icon is greyed and dead there) sets the result to −1
  (EXIT) and asks for the workshop with the screen's character (record +4).
- 0x620780 (workshop, every pass): a pending request or a Tab writes Escape into the key byte, which the loop reads
  at the end of the same pass and closes on; asks for the equipment screen of the selected character (+0x70).
- 0x557910 (panel element): with the workshop on top and element 7 or 8 (a hand slot), asks for that character's
  equipment screen and writes Escape the same way.
- After a screen closed for a switch the key byte and the mouse event are cleared, so the next screen doesn't act
  on them (escape-back would otherwise close the equipment screen on the workshop's Escape).
- No switch to the equipment screen in combat (party +0x4C10 ≠ 0), as the game itself only opens it exploring.

## Rig (s49, headless, Quick Start)

- Lucia's hand (895,687) → equipment; the backpack icon (745,655) → workshop with Lucia selected; Flint's hand in
  the side panel (127,127) → Flint's equipment; Escape → exploring, no game menu.
- Backpack → workshop (Flint) → Tab → Flint's equipment → Tab → workshop. `I` → workshop → Tab → equipment.
- Item kept: owl figurine picked up in the grid (270,62), Tab, dropped on an empty bar slot (379,513) on the
  equipment screen, Tab: the owl in the grid, one copy; Escape: the owl in the bar. Dropping it on a character's
  slot gives the game's own "ITEM CANNOT BE EQUIPPED" and it stays on the pointer.
- Worn item round trip: Lucia's shirt taken off her equipment screen (302,235) onto the pointer (torso bare),
  Tab, dropped in grid cell 1 (308,62); picked up again, Lucia's hand slot in the side panel (848,687) with the
  shirt held → her equipment screen, shirt still on the pointer; clicked back onto its slot (worn again). One
  shirt throughout; the grid held only the owl and, between, the shirt.
- Tab held 2 s: one switch (before the release check, a held Tab flipped the screens every repeat).
- A hand clicked inside the equipment screen did not open a second equipment screen on the rig (Lucia's screen
  stayed); the pending-request path for nested screens is therefore untried `[?]`. Not tried: combat (the gate),
  a bench's workshop (not wrapped), the e9 small icon. Closed s50 (after a desktop check that found nothing
  wrong); these stay as notes, not open items.
- The equipment-update and hand-slot hooks act whenever one of the wrapped screens is innermost on the mod's
  stack, not only when that screen's own loop is the caller: a window opened from inside one (the character sheet
  or the second equipment loop 0x4EE4C0, which shares 0x4A8460) could react to Tab or a hand click too `[?]`.

## With the character screen (s92, PLAN 2.84)

`set_equip_screen` lets the `character` mod stand in for the game's equipment screen inside the switch chain
(Tab and hand slots in the workshop open its Equipment tab); its WORKSHOP tab answers with a character + 1 and
the chain opens the workshop next. `active()` tells the character mod whether the chain runs (it then leaves the
equipment screen's entry to it). Details: [character-screen.md](character-screen.md).
