# Keys on the exploring screen (s20)

Traced in s20 in a fresh full decompile of the exe and on the headless rig (Quick Start party, scratch copy).
Addresses at the image base 0x400000. Built on it: `mods/key-map`. Key input basics (the stored key, the pump,
the key byte) are in [escape-back.md](escape-back.md).

## The game's own layout

The F1 help screen is two pictures in the data pack (`HLP` entries `KEYCUTS.BMP` and `KEYPAD.BMP`, 800×600
8-bit after a 9-byte header, rows stored bottom first, palette `TRUERGB.PAL`). They show:

- moving: W / Up forward, S / Down back, A / Left turn left, D / Right turn right, Z / End slide left,
  X / PgDn slide right; the keypad as the arrows with NumLock off (8 2 4 6, 1 and 3 slide, 5 activate);
- F1 help, F2 rest, F3 map, F4 journal (quest notes), F5 game menu, F6 quick save, F7 quick mark, F8 quick walk
  (its routine not decoded `[?]`), F9 configuration, F11 version,
  backquote console;
- Tab next UI element, Enter select, Space activate.

Players asked for more (research R1, ~35 posters): Q/E to slide or turn, M map, J journal, I inventory, their own
layout. Several used AutoHotkey scripts with an F12 toggle, because a global remap also changes typing.

## How a key gets to the exploring screen

- The window procedure 0x4B88D0 stores only `WM_KEYDOWN` (virtual key 0x6C30F4, lParam 0x6C30F8). F10 arrives
  as `WM_SYSKEYDOWN` in Windows and is never stored.
- The translation 0x4B8730 runs once per pump pass. It reads the table at 0x6C28D0 (8 bytes per virtual key,
  filled by 0x4B84D0): byte +0 plain, +1 with Shift, +2 with Alt, short +4 / +6 an event code (plain / Shift)
  instead of a character. Shift and Alt are polled through Fastgraph's key test 0x624D84 (scan code → virtual key
  → `GetAsyncKeyState`); nothing else in the game polls the keyboard.
- Table contents: letters A..Z give lower-case ASCII (upper with Shift), digits give ASCII, F1..F9 0x3B..0x43,
  F11 0x57, F12 0x58, Escape 1, Enter 0x0D, Backspace 0x0E, Space 0x20, Tab 0x0F (events 6 / 7), arrows
  Left 0x4B Up 0x48 Right 0x4D Down 0x50 (Shift: 0x66 / 0x64 / 0x67 / 0x65 with events 10 / 8 / 11 / 9), Home 0x47,
  End 0x4F, PgUp 0x49, PgDn 0x51, Insert 0x52, Delete 0x53, Clear (keypad 5 with NumLock off) 0x35, backquote
  0x60 (Shift 0x7E), keypad + - . / their ASCII. **The keypad digits with NumLock on (virtual keys 0x60..0x69) have
  no entry**: they give nothing, so the keypad moves only with NumLock off (seen on the rig: no move).
- Shift + letter collides with other keys: Shift+A = 0x41 = F7, Shift+C = 0x43 = F9, Shift+D = 0x44 = F10,
  Shift+W = 0x57 = F11 (not tried in game).
- The exploring pass 0x5A3900: pump, the 3D view's update (vtable +0x0C of the object at game +0x170), the
  character panels, then a switch on the key byte for the F keys (escape-back.md lists the calls; F6 0x5A3250
  quick save, F7 0x5A30B0 breadcrumbs (marks the party's cell for the area), F8 0x5A3450 walk back to them (side-panels-data.md section 4), F9 0x58E170 configuration, F11 0x5A3CE0 version,
  backquote / tilde 0x59D970 console), then the view's move 0x6179C0 → 0x598350 and the hot spots.
- The view (`viewport.cpp`) update 0x617460 sets the move code (+0x9D) from the mouse over one of six regions or
  from the key byte. 0x616630 builds the six regions: move codes 1..6 = turn left, forward, turn right,
  slide left, back, slide right; keys 0x4B / 0x48 / 0x4D / 0x4F / 0x50 / 0x51 and `a w d z s x`. Two hot spots
  (game +0x1EF.., set by 0x6178F0 from 0x58A070) take `Space` or `5` (the first) and `C` or `c` (the second);
  what they stand for in the world (door, lever, item `[?]`) is not traced.

So every exploring key is the one key byte of the exploring pass's own pump pass. Windows opened from the pass
(console, save prompt, map, workshop, ...) run their own pump loops inside it.

## What the mod does

- Hooks the exploring pass (arms a flag) and the translation. Only the first translation after the flag is set,
  which is the pass's own pump (its first call), is changed: if the stored virtual key is listed for an action,
  the stored key is cleared (so the table, Shift and Alt don't come into it), and afterwards the key byte is set to
  the action's byte and the press kind from lParam bit 30. A key of the game's layout that no action lists gives
  nothing there. `inventory` (no key in the game) runs the backpack icon, 0x598BE0 with 4, after the pass.
- Both hooks are shared with escape-back; the runtime chains hooks of one function (s20), the later mod in `MODS`
  first, so key-map changes the key before escape-back reads it. Escape, Enter, Tab and Backspace can't be bound.

## Toggle: the same key closes the window (s21)

- The map (0x58E360 → 0x58E3B0, window built by 0x51BB70) loops in 0x51DA70: pump (the call at 0x51DA9F), the key
  byte, close on Escape, else its update 0x51D820. Its buttons (0x51D150: SEARCH 0x51C7E0, FOOTNOTE 0x51CA20) read
  the ENTER TEXT field when clicked; PATHFINDER (0x51CE60) runs its own loop.
- The quest notes' loop is inside 0x50BDC0 (pump at 0x50BE1D; Escape is handled in the window's update). The
  inventory workshop's loop is inside 0x620840 (pump at 0x6208ED; key byte read at the end of the pass, Escape
  closes). The game menu's loop 0x559EE0 serves 38 menus, so it was left out.
- `FTextEntryField` (constructor 0x4C2AD0, update 0x4C30B0): +0x5C is the focus (set by a click, cleared by
  Enter); while it is set the update appends the key byte (upper-cased) to its text. The map's ENTER TEXT box is
  one, in the map's own loop, so typing there passes through the same pump as the map's Escape.
- What the mod does (`toggle`): each of the three pump calls is pointed at a stub that marks the window, calls the
  pump and clears the mark. A translation while marked: a fresh press of one of that window's action keys becomes
  Escape (byte 1, kind 1), unless a text field had the focus since the window's last key read (hook on 0x4C30B0
  after the original). On the exploring screen, auto-repeats of the map, journal and inventory keys are dropped,
  or a held key closes the window and opens it again.
- Rig (s21): M / M, J / J, I / I open and close; the map opened from its icon closes on M; a held M, J or I opens
  once and the next hold closes; ENTER TEXT clicked, `A M` typed → "AM" in the box, map open; Enter, then M closes
  it; Escape still closes each; no game menu follows a close (escape-back); console `qm` shows `QM`. Not seen on the
  rig: F3 / F4 (the F keys don't reach the game there).
- First use of each action in a run is logged (`key-map: first console key this run (virtual key 0xc0)`), and
  the first toggle close: the desktop console check (s20: typing showed nothing on one desktop, `QM` on the rig) can
  be read from `mods/loader.log`. Not reproduced on the rig with xdotool typing at human speed `[?]`; that desktop's
  layout is US, settings at their defaults.

## Checked on the rig (s20)

Default settings, fit-screen calibration (tools/test/README.md), positions read with `world.py pos`:
W / S / A / D / Z / X / Up as before; Q and E slide; keypad 8 2 4 6 1 3 with NumLock on move; M map, J quest
notes, R rest, I workshop. Letters typed in the console and in the quick-save comment box stay letters (`QMWIE`,
`QADMW`); combat orders ignore them. With escape-back: Escape opens the game menu once, a held Escape leaves it
closed. A custom layout (`turn_left = "Left Q Numpad4"`, `turn_right = "Right E Numpad6"`, A and D on the slides,
K quick save, M left out of `map`): Q / E turn, A / D slide, M does nothing, K opens the save screen. With the mod
off: keypad (NumLock on), Q, E and M do nothing, W walks.

Not seen firing on the rig: `activate`, `activate_second`, `help`, `game_menu`, `quick_mark`, `quick_walk`,
`configuration`, `version`, and the F keys themselves. Pressed through `xdotool` on the rig's Xwayland they do nothing in the game,
with or without the mod (as in s11), while M → map works through the same switch; so the F keys are lost before
the game `[?]` (the rig's key delivery), and the F-key actions were checked only through letters bound to them.

## Action icon keys (s29)

`action_autoheal`, `action_look`, `action_assay`, `action_spell`, `action_use`, `action_pick_lock`, `action_equip`
(defaults H, L, U, P for Autoheal, Look, Use, Pick Lock; the rest unbound): a fresh press while exploring sets
that action on the icon of the character whose panel holds the pointer (else the first character) and performs
it, as the icon's right-click list does. Details and addresses: [action-icon.md](action-icon.md). Rig s29: L with
the pointer on Zoltan's portrait made Zoltan look ("ZOLTAN FINDS NOTHING"); U with the pointer on the 3D view set
Flint (the first character) to Use and opened the Use picker.

## Screenshot key (s55, R13)

`screenshot` (default `"Pause ScrollLock"`, `""` off): saves the picture the window shows as a PNG in
`screenshots` next to the exe (`Grimoire 2026-12-09 18-19-48.png`, ` (2)` for a second in the same second; never
over a file). Code: `mods/key-map/src/screenshot.rs`, the shared key state in `crates/runtime/src/shot.rs`.

- **The game has none.** No image-file names or screenshot strings in the exe; it imports only gdi32's
  `SetDIBitsToDevice` and `StretchDIBits` for drawing (no Direct3D, DirectDraw or OpenGL), so Steam's overlay and
  its F12 screenshot most likely never see a frame `[?]` (not tried: the rig doesn't run under Steam).
- **Default key.** The key table filler 0x4B84D0 gives entries to digits, letters, F1..F12 (F12 is byte 0x58 =
  `X`), Escape, Enter, Backspace, Tab, Space, the arrows, Home/End/PgUp/PgDn, Insert (0x52 = `R`), Delete (0x53 =
  `S`), keypad 5 and + - . / and backquote. Pause (0x13), Scroll Lock (0x91) and Print Screen (0x2C) have no entry:
  the game gives nothing for them on any screen, and no mod uses them. Print Screen is left out of the default:
  Windows is said to send no `WM_KEYDOWN` for it, and KDE binds it to its own screenshot tool `[?]` (not tried).
  F12 is Steam's key.
- **Where the key is read.** In the key translation 0x4B8730, which every loop's pump runs (exploring, combat,
  menus, windows, message boxes): a fresh press (lParam bit 30 clear) of a screenshot key is taken (stored key
  cleared, byte 0), unless a text field had the focus since the last key read (the `FTextEntryField` update
  0x4C30B0 hook, shared with `toggle`) and the key is one a text box uses (characters, arrows, Home/End/PgUp/PgDn,
  Insert, Delete): then it stays text and no picture is taken. Pause and Scroll Lock are never text. A second press
  within 300 ms makes no second picture (the rig saw one press read twice in the opening message box, two
  identical files; why `[?]`). The
  notebook runs its own message loop, so it asks the same shared state (`grim_runtime::shot::request`) and redraws
  its page.
- **The picture.** The game sends a frame only when something on it changed (info's notes), so a press can't wait
  for the next frame (the journal is drawn once into the main DIB and nothing follows until it closes; the first
  try saved the exploring screen that came after). Instead every whole frame through the hook is kept: the
  1024×768 picture cut from the 8-bit DIB (0.8 MB copied a frame) with that call's colour table. A press saves the
  kept one as an indexed 8-bit PNG (`png` crate, on a thread). The game sends 1025×769 from the 1152×804 DIB with
  destination 0,−1 (windowed and fit-screen): the extra row is above the window's top, so the picture is the
  source rectangle's left 1024 columns and bottom 768 rows (memory rows `sy` .. `sy`+767; the first try took one
  row too high). `StretchDIBits` (the game's own SCALE TO FIT, fit-screen off in a mode above 1024×768) gets the
  same source rectangle: its wrapper 0x625EEC passes `ySrc` = 0x6B6E20 − 768 as the `SetDIBitsToDevice` wrapper
  0x625E7C does, so the same rows are kept. That path never ran on the rig (its emulated mode is 1024×768).
- **Hook order.** key-map hooks `SetDIBitsToDevice` after fast-blit and fit-screen and before info and the
  notebook in `MODS`: info's panel and the notebook page (laid on a copy of the frame) are in the picture; fast-blit
  and fit-screen (cut and scale) come after, so the picture is at the game's 1024×768 whatever the window.

Rig (s55, display 172, Proton Hotfix, all mods at defaults): Pause on the main menu, Scroll Lock on the main menu,
the opening message, exploring, the inventory workshop, the map, the quest notes, the notebook (page in the
picture), the console (typed `QM` kept), the game menu (info panel in the picture), the combat encounter and the
orders screen: one PNG each, 1024×768 indexed. Each compared with the rig's screenshot of the same moment (the
fit-screen picture cropped and scaled to 1024×768, both blurred 2 px): mean difference 0.2..2.3 of 255, every
pixel over 32 inside the 3D view's sky, which scrolls between the press and the rig shot. Windowed with fit-screen
on (window 1024×768): 99.93 % of pixels identical to the window. With `screenshot = "K Pause"`: K while exploring
saved one; `qkm` typed in the console stayed `QKM` with no picture; Pause there saved one. In the notebook `kk`
typed as text, no picture; Pause saved one. The save screen's Comment box (slot picked, `quick_save` bound to O
for the rig) takes keys only after a click in it: clicked, `kk` typed `KK` with no picture and Pause saved one;
not clicked, K saves a picture, and the box ignores keys then anyway (`ab` typed into an unclicked box showed
nothing). Windowed with fit-screen
off the rig draws the window black, with `screenshot = ""` too (so not from this change); the PNGs of the main
menu saved there are identical, pixel for pixel, to the one saved with fit-screen on.
