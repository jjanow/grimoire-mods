# The action icon on each character panel (s10)

Each of the eight character panels has a round **action icon** with two small arrows under it. A left click
on the icon performs the shown action; the arrows step through the list; hovering shows the action's name.
Traced in s10 on the headless rig (Quick Start party, scratch copy, all mods on) and in the decompiled exe.
Addresses at the image base 0x400000.

## What the player sees

- Exploring, every character has the same seven actions, in this order: **Autoheal** (ankh), **Look** (eye),
  **Assay** (magnifier), **Spell** (book), **Use** (arm and hammer), **Pick Lock**, **Equip** (armour). A new
  party starts on Autoheal. The arrows wrap around at both ends.
- **Right-click on the icon opens a pop-up list of all of the mode's actions** (the action names in a column
  next to the portrait). A click on an entry sets the icon to it **and performs it at once** (picking Assay
  turned the pointer into the "? ITEM" picker). This is the game's own; nothing in our mods adds it.
- The choice stayed in one exploring session: using the action, walking and the other panels didn't change it.
  It is stored per character and per game mode (below), so a character can keep one choice for exploring and
  another for combat. The only direct writes to the stored byte are the arrows, the pop-up and 0x5555F0 (no
  writes to +0x3F1..+0x3F5 either); a bulk copy (new party, loading a save, the combat set-up) could still set it
  `[?]`, and the user reports seeing it back on Autoheal: not reproduced in s29 (rest, combat, save and load,
  performing actions; below).
- Mouse wheel over the icon: no effect (the game drops `WM_MOUSEWHEEL` altogether, see below).

## Data

- Character records: base pointer at 0x6C34B0, 0x43C bytes each. Byte **+0x3F0 + mode** is the index of the
  chosen action in that mode's list (0 = first entry).
- Game mode: global 0x6C4EF8 (set by 0x5B2F60), used by the panel code; the pop-up code reads a short at
  `[0x6C34B0] + 0x4C10` instead, assumed to hold the same value `[?]`. Mode 0 is exploring (its list matches
  the seven icons). Mode 2 is combat `[?]`: the code that changes a choice in mode 2 also clears bit 6 of the
  record's +0x18 flags and refreshes the hand slots, and the test-rig notes say combat orders use the same round
  icon with a pop-up. Modes 1, 3, 4 `[?]`.
- Action lists per mode: (list pointer, count) pairs from 0x6B5524, 8 bytes per mode.
  - mode 0, 7 entries at 0x6B5458: 4 Autoheal, 6 Look, 5 Assay, 7 Spell, 11 Use, 10 Pick Lock, 9 Equip.
  - mode 1, 4 entries: 6, 5, 7, 11.
  - mode 2, 8 entries: 3, 11, 12, 9, 7, 13, 14, 16.
  - mode 3, 8 entries: 1, 2, 8, 11, 7, 4, 14, 15.
  - mode 4, 6 entries: 1, 6, 11, 7, 3, 14.
  - A sixth pair follows (list pointer 0x6B54DC, count not read) `[?]`.
  - Names of ids 1, 2, 3, 8, 12–16 `[?]` (seen in modes not visited).
- Dword per action id at 0x6B54E0 (17 dwords, ids 0..16, ending where the mode table 0x6B5524 starts): the
  capability 0x555BA0 asks the gate 0x5F3EC0 for (combat.md, "Capability gate"); the icon is greyed when the
  answer isn't 1. Values: 0 → 0, 1 → 5, 2 → 0xE, 3 FIGHT → 0x10, 4 Autoheal → 0xA, 5 Assay → 1, 6 Look → 1,
  7 Spell → 4, 8 → 0xF, 9 Equip → 0x12, 10 Pick Lock → 0x13, 11 Use → 7, 12 Shield → 0x14, 13 Retreat → 0x11,
  14 Hide → 0x16, 15 → 5, 16 Use Power → 0xC. The picture follows the action id itself.
- **A grey icon is only a picture (rig s42).** A left click on a grey icon still performs the action; only the
  handlers that ask the gate themselves refuse ("IN NO SHAPE TO …" / "can't"): ids 1 (5), 5 (8), 6 (1),
  10 (0x13), 11 (7), 12 (0x14), 13 (0x11), 14 (0x16), 16 (0xC) (rig: a Blind character's grey LOOK icon gives
  "FLINT IN NO SHAPE TO "LOOK""), each with the capability of the table or one
  that refuses the same conditions. FIGHT (3), Autoheal (4), SPELL (7), EQUIP (9) and ids 2, 8, 15 have no gate
  at the handler: a Blind or Berserk character's grey EQUIP icon opens the equip screen (exploring; in combat
  EQUIP picked from the unchanged list asks for the item; that the order then stands is `[?]`, not watched, the
  order check tests only 0x10), a Lycanthrope's grey SPELL icon opens
  CHOOSE SPELL, a Berserk character's grey Autoheal runs ("NOBODY REQUIRES HEALING"). FIGHT in combat fails the
  order check on the same capability 0x10. **Refused since s43** (grey always means no): game-fixes
  `action_list_grey` hooks 0x594370, asks the gate for the id the panel shows (0x557930) with the 0x6B54E0
  capability, and on a refusal calls the "can't" routine 0x58ECB0 (thunk 0x405033; action id, party index)
  instead of the handler. Rig s43 (Quick Start, Flint, exploring): Blind 50 and EQUIP, Lycanthrope 50 and SPELL,
  Berserk 50 and Autoheal each gave "FLINT IN NO SHAPE TO "EQUIP"" / "SPELL" / "AUTOHEAL" and nothing else
  (no equip screen, no CHOOSE SPELL, no heal); sound, EQUIP opened the equip screen and SPELL CHOOSE SPELL. The
  right-click pick, key-map's action keys and party-orders all perform through 0x594370, so the hook covers
  them. While a sub-screen (equip) is open the panels are in mode 1, whose
  list starts with Look (every icon shows the eye).

## Code

- Panel object (pcplate.cpp): +0xA1 the action icon widget, +0xC1 the character record, +0xCD the element
  clicked this pass.
- 0x557540, the panel's click handler: element 3 calls 0x555D60 (previous), element 4 calls 0x556540
  (next); which is the left arrow is inferred from that (only the right arrow was clicked in s10). Both then
  call 0x555BA0 and redraw the widget.
- 0x555D60: previous entry (index − 1, wrapping to the last). 0x556540: next entry (wraps to 0).
- 0x555BA0: shows the stored choice. Reads the index, maps it through the mode's list to an action id, sets the
  widget to it (widget vtable +0x134) and enables or greys it (+0xF0, from 0x5F3EC0 on the 0x6B54E0 value).
- 0x5555F0: sets the choice by action id (looks the id up in the mode's list); asserts if absent.
- 0x557930: the current action id (widget vtable +0x138).
- 0x594CF0, right-click: builds the pop-up from the mode's list, 0x595040 shows it and returns the picked index
  or −1. 0x595040's fifth argument is a mask of entries to disable (bit i = entry i: the item's vtable +0x100(1),
  FMenuItem +0x58); the portrait menu 0x597400 fills it (CHANGE NAME, CHANGE PROFESSION, MOVE TO), 0x594CF0
  pushes 0 (at 0x594DF8, call at 0x594E0D), so the action list never greys anything by itself (s40). A
  disabled entry is drawn dim and can't be picked (the list stays open; rig s40, s42). 0x5573B0 builds the
  pop-up from the mode's list in order (no filtering), so bit i is entry i of that list. game-fixes
  `action_list_grey` (s42) fills the mask with every entry whose capability (0x6B54E0) the gate refuses, as the
  icon asks it, so list and icon agree (Silence included, through `silence_blocks_spells`' gate hook); with it
  off, `silence_blocks_spells` still greys SPELL and AUTOHEAL for a silenced party member (s40). Rig s42 masks:
  exploring Blind 0x66 (Look, Assay, Pick Lock, Equip), Berserk 0x71 (Autoheal, Use, Pick Lock, Equip),
  Lycanthrope 0x68 (Spell, Pick Lock, Equip), Silence 0x9; combat Blind 0x4C (Shield, Equip, Hide); a sound
  character without spells 0 (the gate has no class, skill or spell test).
- **When the icon greys (s40):** 0x555BA0 runs on the arrows, on 0x5555F0 and on the panel's redraw of dirty bit 4 (here and below "bit 4" means
  the value 4, i.e. bit 2 = element 2; writing 0x10 redraws nothing, rig s42)
  (record +0x1C; 0x5570E0 walks bits 0..10 and calls 0x557000(element), element 2 = the icon). Condition changes
  through 0x5F17E0 ring 0x44 (bit 4 included) for most conditions, so the icon follows them; 0x5F00C0 (clear a
  condition) rings only 0x40 (0x43 for Hitpoints, 2 for 2..4, 0x41 for 0x18 and 0x1B), so after a clear the
  icon keeps its old grey until the next redraw `[?]` whether that is ever visible in play. Memory writes ring
  nothing (why s39 saw a silenced SPELL icon in colour). Rig s40: Silence or Sleep plus bit 4 → the SPELL icon
  is drawn grey (white book, no blue). On a pick it stores the index, in mode 2 resets the orders flag described above when the choice
  changed, then calls 0x594370 to perform it.
- 0x594370: dispatch on action id 1..16 to one handler each (0x58EE80 … 0x593550).

## Traced s29 (for mods/action-icon)

- **Panel objects:** the exploring screen object (the exploring pass's `this`, also the dispatcher's) holds one
  pointer per character at **+0x178 + 4·character** (0x594370 reads it). The panel's record pointer +0xC1 gives
  the character's index. Panels sit in two columns but their records are not in screen order (Flint 0, Zoltan 1,
  Agatha 2, King Kull 4 in Quick Start's party).
- **0x557540, panel update** (thiscall: panel; called once per pump pass for each panel, through its vtable):
  clears +0xCD to -1, then walks 11 elements (widgets at +0xD1 + 4·n). Elements 5 and 6 count as hit while the
  widget's +0x6C is set; the others when the pass's widget event says so (0x428170: event 0x6C3420 = 1, a left
  click released on the widget, and 0x6C3424 = the widget's id +0x18). The hit element's event code goes to +0xCD.
  It then acts on 1 (0x5540D0: the portrait's view cycles 0..2), 3 and 4 (the arrows, resetting +0xCD) and finally
  sets +0xCD to 0xC or 0xD when event 3 (right button) is on two other widgets (the icon and, presumably, the
  portrait `[?]`).
- **0x557910** returns +0xCD. The exploring pass 0x5A3900 (and six other screens with panels: 0x574A80,
  0x5754C0, 0x5915A0, 0x5C5CE0, 0x5E0A20, 0x5E1BB0) asks each character in the party for it and hands the first
  one that isn't -1 to **0x597840, the panel dispatcher** (thiscall: screen, character, event; `ret 8`): 0 the
  character sheet 0x5939E0 (exploring only), 2 perform 0x594370 (a left click on the icon), 5..10 other panel
  buttons, 0xC the icon's pop-up 0x594CF0, 0xD 0x597400 (exploring only) `[?]`.
- **0x594CF0** is thiscall (screen, character; `ret 4`). After a pick it stores the index, ORs 4 into the record's
  dirty bits +0x1C (0x5EFF70, thiscall: record, bits; mode 2 adds 0x260), refreshes the panel (0x5571B0,
  thiscall: panel; redraws what the dirty bits name) and calls 0x594370 at 0x594F6C.
- **0x594370** (thiscall: screen, character; `ret 4`) performs the action the panel's widget shows
  (0x557930, widget vtable +0x138), not the stored byte: the widget is set from the byte by 0x555BA0.
- **Widget hit test 0x4AA6B0** (thiscall: widget): the event position 0x6C342C/0x6C3430 inside the rectangle
  +0x1C x, +0x20 y, +0x24 width, +0x28 height (exclusive). The latest pointer position is 0x6C311C/0x6C3120.
  A panel object keeps its own rectangle at the same offsets (the key-map action keys use it; checked: the
  pointer on Zoltan's portrait found Zoltan's panel).
- **No wheel:** the message state 0x4B88D0 (cdecl: message, wParam, lParam) has cases for moves, buttons,
  0x203 (double-click) and keys; 0x20A falls through, so nothing in the game reads the wheel.
- **No selected character while exploring found `[?]`:** every panel acts for its own character; neither the
  exploring pass's panel loop nor the dispatcher reads a current one.
- **0x5555F0's only caller** is 0x5CEA00 (combat set-up for one character): it sets action id 3 (FIGHT, mode 2's
  first entry). So combat starts every character on FIGHT; mode 0's byte is untouched there.

- **When it goes back to Autoheal: not reproduced `[?]`.** Rig s29 (Quick Start party, all eight characters
  planted on non-Autoheal entries): resting, a random fight to victory (combat sets mode 2's entry, not mode 0's),
  performing Look, Assay, Use and Spell from the icon, saving and loading (the save keeps the entries: a
  load brought back the saved ones over other planted ones) all left mode 0's byte alone. A new party (Quick Start,
  new game) starts on entry 0. Still open: death and raising, a character leaving or joining, travel between
  areas, Equip and Pick Lock. action-icon's `keep_last_action` watches for it: it logs every change of a character's exploring entry
  that no player path made ("... not by the player"), and puts back the last chosen or used entry when such a
  change lands on Autoheal ("... put back on Autoheal by the game"), so the loader log names the moment when it
  happens on a desktop.

## mods/action-icon and the key-map action keys (s29)

- **Wheel:** a hook on 0x4B88D0 notes each `WM_MOUSEWHEEL` notch (dropped after 250 ms if no panel takes it). A
  stub at 0x55766C (in 0x557540, right after the element loop) turns "nothing clicked" into element 3 (wheel up)
  or 4 (down) when the pointer is inside that panel's icon rectangle, so the game steps and redraws as for an
  arrow click, in every mode.
- **Arrows open the list:** the same stub turns 3/4 from a real click into 0xC, which the dispatcher turns into
  the right-click pop-up. The pop-up opens on the release, so the click doesn't pick anything.
- **Shift + right-click sets only:** a hook on 0x597840 notes Shift (`GetAsyncKeyState`) for event 0xC; the
  pop-up's perform call at 0x594F6C goes to a stub that returns (`ret 4`) instead while it is set. The pick is
  stored and the icon redrawn as before.
- **keep_last_action:** the stub also compares each character's exploring entry with the last one the player
  chose or used (noted after the pop-up, after arrow and wheel steps, and on every perform 0x594370). The name
  (record +4) is kept with it, so another party's characters don't inherit choices. A change to entry 0 that no
  player path made is put back (store, dirty bit 4, 0x5571B0). Every game start goes through 0x5A3E70 (new
  game, Quick Start, a loaded save; quick-text's notes): a stub at its entry forgets the noted choices, so what a
  save or a new party brings is kept. Rig s29: a save with Zoltan on Autoheal, Zoltan wheeled to Look, the save
  loaded: back on Autoheal, nothing put back; a second Quick Start in the same run: all on Autoheal; a planted 0
  afterwards: put back and logged.
- **key-map action keys** (`action_autoheal` ... `action_equip`): after the exploring pass, store the entry, dirty
  bit 4, panel refresh, perform, as the pop-up does. The character: the panel whose rectangle holds the pointer,
  else the first character in the party. Exploring (mode 0) only; a fresh press only (no auto-repeat).
- Combat (rig s29, a fight from resting): the wheel stepped Flint's order (FIGHT → USE), an arrow click opened the
  eight orders, Shift + right-click on Zoltan and SHIELD set the order without the "? WHO" target pointer (the
  order then still has to be given with a click on the icon; the panel keeps its "?" until then). A plain pick of
  SHIELD asks for the target, as in the game. Not run through to BATTLE after a set-only pick.

## For a mod

Everything a better picker needs is here: the per-mode list and count, the stored index, 0x555BA0 to redraw a
panel after changing the index, 0x594370 to perform an action. A hotkey or wheel step would write the index
(or call 0x555D60 / 0x556540 on the panel) and redraw; key input and the exploring
screen's key switch are in [escape-back.md](escape-back.md). The panel objects are at screen +0x178 + 4·character
(s29, above).
