# Escape and the game's screens (s11)

Traced in s11 on the headless rig (Quick Start party, scratch copy) and in the full decompile of the exe.
Addresses at the image base 0x400000. Built on it: `mods/escape-back`.

## What the game already does with Escape

Tried on the rig, one Escape press each, without the mod:

| Screen | How it opens | Escape |
|---|---|---|
| Configuration (main menu → SETTINGS) | button | closes, back to the main menu |
| Main menu | | nothing |
| Rest (moon icon) | icon | "... AWAKE ..." two seconds later; whether Escape ended the rest or it ended by itself `[?]` (the rest wait 0x5A2340 isn't among the routines that test for Escape) |
| Map (scroll icon) | icon | closes |
| Quest notes (quill icon) | icon | closes |
| Game menu (dice icon) | icon | closes |
| Inventory workshop (backpack icon) | icon | closes |
| Combat orders (gold-coins icon) | icon | closes |
| Character review | click a portrait | closes |
| **Equipment screen** (body figure, slots, EXIT) | click a hand slot on a character panel | **nothing**; only EXIT closes it (s13) |
| Configuration from the game menu | game menu → SETTINGS | closes, back to exploring (CANCEL does the same: the game menu closes when Settings opens) |
| **Pop-up list** (right-click on an action icon) | right-click | **nothing**; only a click outside closes it |
| **Exploring screen** | | **nothing** |
| **Console** (backquote or tilde key) | key | **nothing**; Enter closes it (an empty line runs nothing) |

So the game's windows already back out one level on Escape. The gaps are the pop-up list, the top level, and the
developer console. Not tried (need a save at the right place): shops, NPC talk menus, yes/no query boxes, the lock
dialog, the spellbook (the review's SPELLS button did nothing for a ranger or a cleric on the rig `[?]`).

## Key input

- The window procedure's message handler 0x4B88D0 keeps the last `WM_KEYDOWN`: virtual key in 0x6C30F4, lParam in
  0x6C30F8.
- Every pump pass (0x4BA180) handles one message and then calls 0x4B8730 once. 0x4B8730 translates the stored key
  through a table of 8-byte entries at 0x6C28D0 (one per virtual key, filled by 0x4B84D0): byte +0 plain, +1 with
  Shift, +2 with Alt, short +4 / +6 an event code instead of a character. The result goes to:
  - 0x6C3438, the key byte of this pass (0 = none). Mostly PC scan codes: **Escape = 1**, F1..F10 = 0x3B..0x44,
    F11 = 0x57, Enter = 0x0D, Backspace = 0x0E, Space = 0x20, letters as ASCII (lower case, upper with Shift);
  - 0x6C3434: 1 for a fresh press, 2 for auto-repeat (bit 30 of lParam);
  - 0x6C3420, the event code of this pass (also set by mouse handling: 1 = an element was activated, with its id
    in 0x6C3424; 8 and 9 are used by list scrolling `[?]`). The pump clears it at the start of each pass.
- 0x4B88B0 copies the key byte (and a second byte, always 0 here) out for the screens; 84 call sites.
- About 30 screen loops test the key byte for 1 and close, which is the behaviour in the table above.
  `FMenuBar` items (0x4BC5B0) close an open pull-down menu on Escape.

## The exploring screen

- 0x5A3900 is one pass of the exploring screen (thiscall, the game object): pump, the character panels (their
  click handling runs here, so the review and the action pop-up open from inside this pass), then a switch on the
  key byte, then, while game-object byte +0x2E2 is 1, the six icons at the bottom.
- Keys in the switch: F1 0x570040, F2 0x589D60 (rest), F3 0x58E360 (map), F4 0x58E5B0 (quest notes), F5 0x58E6C0
  (game menu), F6 0x5A3250, F7 0x5A30B0, F8 0x5A3450, F9 0x58E170, F11 0x5A3CE0, backquote/tilde 0x59D970 (the
  "CONSOLE COMMAND" line). F2..F5 are the same calls as the icons, yet on the rig F1..F11 had no visible effect
  while the icons worked (F5 pressed again on its own: no game menu). The keys reach the game (Escape does). s20 (key-map): a letter
  bound to F3's byte opens the map through this switch, so the game's side works; the F keys are lost on the way
  in on the rig (xdotool on the rig's Xwayland) `[?]`.
  The backquote key did open the console.
- 0x598BE0(this, n) runs bottom icon n: 0 rest 0x589D60, 1 map 0x58E360(0), 2 quest notes 0x58E5B0, 3 game menu
  0x58E6C0, 4 workshop 0x597210(0); then sets game-object byte +0x2E5. The sixth icon (gold coins, combat orders)
  is handled elsewhere `[?]`.

## The pop-up list (`FPopUpMenu`)

- The class names come from RTTI. `FPopUpMenu` vtable 0x681DDC: +0x08 close (0x4BF540: clears +0x50, hides it,
  clears +0x60), +0x0C per-pass update (0x4BF6B0), +0x140 "still open" (0x423450, returns +0x60).
- 0x4BF6B0 returns at once while +0x58 is set; otherwise it updates each entry, takes a pick (event 1 with an
  entry's id), handles scrolling (events 8, 9), and closes the list on a click outside it. Each close also zeroes
  0x6C33A0 (count of open menu levels).
- The action icon's pop-up (0x594CF0 → 0x595040) builds one and loops `while still open: pump, update`, then
  returns the picked index or −1.

## The equipment screen (equip.cpp, s13)

- A click on either hand slot of a character panel (panel elements 7 and 8) goes through 0x597840 → 0x594930
  → 0x5915A0 (exploring only, short `[0x6C34B0] + 0x4C10` = 0). It runs inside the exploring pass.
- 0x5915A0 builds the screen (constructor 0x4A73E0) over the 3D view and loops: pump, 0x4A85E0 (the screen's
  update), the panels; it ends when the update returns −1. A click on another panel's portrait or hand switches
  the screen to that character; other panel elements go to 0x597840 as usual.
- 0x4A85E0 (thiscall) calls 0x4A8460 and returns its result (+0x24): 0 nothing, 1..10 the slot clicked, −2 a
  second button `[?]`, −1 EXIT. Nothing in it reads the key byte.
- A second loop over the same screen, 0x4EE4C0 (slot clicks open an item window there), also ends on −1; where
  it is opened from `[?]`.

## What the mod does

- `close_popups`: after the pop-up's update, if the key byte is Escape and the list is open and not disabled, it
  calls the list's own close, zeroes 0x6C33A0, and clears the key byte so the screen that opened the list doesn't
  act on the same press. Nothing is picked (the action pop-up returns −1).
- `close_equipment`: after the equipment screen's update, if it returned 0 (nothing clicked) and the pass's key is
  a fresh Escape, it returns −1 (EXIT) and clears the key byte. Both loops then close the screen their own way.
- `open_game_menu`: after an exploring pass, if exactly one key translation ran during the pass (its own pump; a
  window opened inside the pass, e.g. the review closing on Escape, runs more), that translation was a fresh
  Escape press, and +0x2E2 is 1, it calls 0x598BE0(this, 3), the dice icon's call. Counting translations needs a
  hook on 0x4B8730. Held Escape: the menu opens on the press, the game's own handling closes it on the first
  repeat, and it doesn't reopen (repeats aren't fresh presses).
- `exit_to_desktop`: a third line in the "exit game?" question (QUIT W/O SAVE, ENDGAME) that ends the game through
  the main menu's EXIT; see "Exit to the desktop" below (`exit.rs`).
- Test recipe (s11): `tools/test/kwin.sh 41`, `run_on.sh`, then `key.sh` (a held key on the game window) and
  `shot.sh` (a 1024x768 screenshot of the game image) from `tools/test/`. Game pixels for `gclick.sh`: main menu
  QUICK START 95,357, SETTINGS 95,517; after Quick Start click the message box (500,700) about six times. Bottom
  icons: moon 280,583, map 280,655, quill 280,722, dice 745,583, backpack 745,655, gold 745,720. First
  portrait 60,60, second 60,250; second character's action icon 170,244 (right button for the pop-up). Game menu
  SETTINGS 512,466 (the menu opens near the pointer; check with a screenshot), Configuration CANCEL 350,696.
- Checked on the rig (s11): Escape opens and closes the game menu; the pop-up closes with nothing picked and
  nothing else opens; map, review and workshop close on Escape without the game menu following; held Escape
  doesn't loop. s13: Escape closes the equipment screen (opened from Flint's knife at 176,127 and his empty hand
  at 127,127) back to exploring with no game menu; a held Escape closes it and no menu follows; the next fresh
  Escape opens the game menu. Without the mod (`enabled = false`) Escape left the screen open.
- Not done: the console (closing it on Escape would mean emptying its text object first, for a developer
  console). Combat: s54, below.

## Leaving the game during a fight (s54, PLAN 2.36, community R18)

- **ENDGAME** (the orders screen's third button, 0x5C5CE0 result 2) already asks: 0x595990 builds a pick box
  "ARE YOU SURE YOU WANT TO EXIT GAME?" (`@GUI` 119) with "YES, ABANDON GAME & RETURN TO MENU" (120) and "NO, I
  CHANGED MY MIND" (121) plus the box's own CANCEL; only 120 counts as yes, so Escape (the box's −1) and CANCEL are
  no. The game menu's QUIT W/O SAVE (0x58E6C0, entry 0x49) uses the same box. A 2017-08-07 forum post already
  complains about this prompt, a day after the 2017-08-06 request; when it was added `[?]`. `@GUI` 122
  "EXIT COMBAT & END GAME?" is not referenced by any text lookup found `[?]` (unused).
- **Keys** at the orders screen do nothing (rig s54, escape-back on): Escape, F5; the bottom icons (dice included)
  are grey in a fight and a click on the dice does nothing. The orders loop reads no key byte; escape-back's game
  menu opens only from the exploring pass (+0x2E2 = 1), which doesn't run in a fight.
- **Closing the window** can't be done: WinMain (0x5188F0) registers the window class with style 0x223 (at
  0x518B44), which holds 0x200, the no-close class style; fit-screen's class hook copies the class and changes only
  the procedure. The window procedure 0x518240 itself would pass a `WM_CLOSE` on to `DefWindowProcA` (it handles only
  create, destroy, paint, focus, the screen saver and the forwarded input).
- **Rig s54** (Quick Start, scratch copy, a random encounter): ENDGAME showed the game's box; Escape returned to the
  fight. Escape, F5 and a click on the grey dice icon did nothing at the orders screen. Alt+F4 (xdotool) and a
  window-manager close (`wmctrl -c`), fullscreen and windowed (game.cfg +4 = 0; the window manager offered a close):
  the game stayed, and a logging hook on the window procedure saw no `WM_CLOSE` or `WM_SYSCOMMAND SC_CLOSE`, only
  Alt's `WM_SYSKEYDOWN` and, windowed, `SC_KEYMENU`. Only messages posted to the window by a program (a test program
  in the prefix: `WM_CLOSE`, or `SC_CLOSE`, which `DefWindowProcA` turned into `WM_CLOSE`) closed it.
- **So nothing was built** (PLAN 2.36): every exit a player can reach in a fight already asks (ENDGAME), and the
  window can't be closed by Alt+F4 or the X. A draft that held `WM_CLOSE` back during fights and asked with a pick
  box on the orders screen worked on the rig with the posted messages, but guarded no route a player has; it was
  dropped (s54).

## Exit to the desktop (s62)

The user (s62): the exit menu should also offer leaving to the desktop, not only returning to the main
menu. Built as escape-back's `exit_to_desktop` (on by default).

- **The question box** 0x595990 (thiscall on the screen, returns AL; reached through the thunk 0x403765 from the
  game menu 0x58E6C0, entry 0x49, and from the orders loop 0x5C5CE0 at 0x5C5EBB for ENDGAME): looks up `@GUI`
  (text group 0x20) 0x77 as the title, builds a pick box (operator new 0x62B491(0x65), build 0x558FE0 with the
  screen's +0x170 as parent, flags 3, automatic size and place), adds 0x78 "YES, ABANDON GAME & RETURN TO MENU" and
  0x79 "NO, I CHANGED MY MIND" with their text ids as button ids, lays out, runs (0x559EE0), closes and deletes the
  box and returns 1 only for 0x78. On 1 the game menu clears the exploring screen's +0x2E2 (the adventure loop
  ends) and ENDGAME keeps the orders result 2: the fight is lost and the end-of-adventure screen 0x5A1A40
  (rpggame.cpp; thiscall on the screen, three arguments, `ret 0xC`: stops the music, plays its own, shows "YOUR
  ADVENTURE ENDS IN DEATH" through the message box 0x570430 and waits for a click) runs before the main menu (rig
  s62; the path between was not traced `[?]`).
- **How the game quits.** WinMain (0x5188F0) starts a game thread (0x518DC0, entry 0x517F30) and pumps the window's
  messages until `GetMessageA` returns 0. The game thread runs 0x4CC990: start-up 0x4CA380, the main loop 0x4CC900,
  teardown 0x4CAB10 (frees the global objects at 0x6C34B0/0x6C34A8/0x6C34AC and calls a row of shut-down routines,
  0x4C10C0, 0x6091C0, 0x60D5F0, 0x4DFAB0, 0x564CF0, 0x4CA250; which one stops sound or music `[?]`). Then it posts
  `WM_CLOSE` to its window; `DefWindowProcA` destroys it, the window procedure's `WM_DESTROY` releases the DC and
  the single-instance mutex and calls `PostQuitMessage(0)`, and WinMain returns 0.
- **The main loop** 0x4CC900 runs the main menu 0x4CABD0 (cdecl, no arguments, plain `ret`; called only from there
  through the thunk 0x4049E4) and hands its pick to 0x4CC060 until that returns 0. The menu's buttons are made in a
  loop over the entries 0..10 (button id = entry, label `@GUI` 0x22 + entry) and one more with id −1, labelled
  `@GUI` 0x21 (EXIT `[?]`, by its place as the last button). 0x4CC060 switches on pick + 1: −1 is the only case that
  returns 0, so EXIT ends the loop. A finished or abandoned game returns from 0x4CC060 with 1 and the loop shows the
  menu again.
- **Steam:** the exe imports only KERNEL32, USER32, GDI32, ole32, VERSION, DSOUND and WINMM, and the install holds
  no steam_api DLL; Steam sees only the process ending.
- **The mod:** a hook on 0x595990 builds the same box the same way (same texts by id, same parent and flags) with
  a third line "YES, ABANDON GAME & EXIT TO DESKTOP" (button id 0x7A) between the two; 0x78 and 0x7A answer 1, so
  the game abandons the session exactly as for "return to menu". 0x7A also sets a flag, and a hook on 0x4CABD0
  answers the next main menu with −1 without showing it: the game leaves its main loop as on EXIT and runs the same
  teardown and window close. If the text manager or the box can't be had, the game's own box runs. Skipped with
  the menu: its screen's set-up, its music start 0x609A40(0x14) and, after a pick, 0x4E0B00 (0x4E08A0(0, 0,
  0x100), a fade `[?]`) and the music stop 0x6099B0 (no arguments; stops the track at 0x6C5084 +0x404 when music
  is on, 0x6C5068). The hook calls 0x6099B0 itself before answering −1, so the teardown starts with the music
  stopped as after a stock EXIT (the teardown's 0x6091C0 stops it too, and shuts DirectMusic and COM down). A
  third hook skips 0x5A1A40 while the exit is pending, so ENDGAME's way out needs no extra click.
- **Rig s62** (fit-screen on, Quick Start, spots `explore` and `fight`): the box shows the three lines plus CANCEL
  on both routes, same width. NO, Escape and CANCEL keep playing (both routes); "return to menu" reaches the main
  menu (in a fight through the death screen, which still shows and waits for its click, then the menu stays up;
  still running 25 s later), and Quick Start from there plays on and shows the box again. "Exit to desktop", final
  build: exploring (game menu opened by the dice icon or Escape), the game's process was gone 0.6 to 1.2 s after
  the click and its wineserver 0.8 to 1.7 s; in a fight 0.8 to 1.5 s and 1.0 to 1.9 s (the main menu's own EXIT,
  measured the same way: 0.8 s and 1.1 s). No coredump; the loader log ends with the mod's lines ("exit to
  desktop picked", in a fight "end-of-adventure screen skipped", "main menu skipped: EXIT") and side-panels'
  "panels hidden"; the game's own log has no second "Main Menu Display". music-fix's "notes ended" line, last in
  the stock EXIT's log, is logged once per run, at the first stop (Quick Start's), so it can't show at the end
  of a played run. Before the end-screen hook, the fight route stopped at the death screen until a click, then
  exited. With `exit_to_desktop = false` the box is the stock two lines and the hooks are not logged. The exit
  code was not visible on the rig (Proton runs detached) `[?]`. From the main loop's end on, the path is the
  stock EXIT's; before it, only the menu's own screen and the calls named above are skipped (music stop made).
- **Rig trap:** `tools/test/rigstart.sh` copies `version.dll` into the game folder before it checks for a running
  game, so a second start while the game runs overwrites the loaded DLL and the game vanishes without a log line
  (seen once, s62). Stop the game (`rigstop.sh`, or let it exit) before the next start.

## LOAD GAME in the game menu (s108, PLAN 2.124)

The user (s108): the game menu should offer loading a game beside its save buttons. Built as
escape-back's `menu_load_game` (on by default; `mods/escape-back/src/load.rs`). The stock game menu has no load:
loading meant QUIT W/O SAVE, its question, the main menu and its LOAD GAME.

- **The game menu's box** 0x58DEF0 (thiscall, ECX the exploring screen from 0x58E6C0, unused; returns the picked
  button's id, which is the `@GUI` text id of its label, −1 for Escape): pick box from 0x62B491 (operator new),
  parent the global window at 0x6C337C, flags 3, title `@GUI` 0x44, lines 0x45 RESUME GAME, 0x47 SAVE & RESUME,
  0x48 SAVE & QUIT, 0x49 QUIT W/O SAVE, 0x29 SETTINGS (CANCEL comes with the box). 0x58E6C0 switches on the id.
- **The main menu's LOAD GAME** (0x4CC060 case 6, button 5, label `@GUI` 0x27) runs the load list 0x4C9980
  (cdecl, one GString* for the file name; AL = 1 when a save was picked): its own screen (0x4A8E00, 0x4C3830),
  music and fades around the file picker; then the game object is built from the file (0x569F50) and played. The
  file picker: operator new 0x79 bytes, build 0x5F9DA0 (thiscall: parent window, the value at 0x6C34B8, title, file
  kind, 1 saving / 0 loading), show 0x5FA530, run 0x5FAB00 (thiscall, GString* name, GString* comment, `ret 8`,
  AL = 1 picked), close 0x5FAC80, delete 0x4CD820 (thiscall, 1). The load list passes "Load Game From File"
  (0x683E08) and "LOAD" (0x67AA84); SAVE & RESUME (0x58D060) runs the same picker for saving as a window of the
  exploring screen (its +0x170).
- **The mod:** a hook on 0x58DEF0 builds the same box the same way with a LOAD GAME line (the main menu's label,
  id 0x27, which 0x58E6C0's switch ignores) after SAVE & QUIT. LOAD GAME runs the picker for loading as SAVE &
  RESUME runs it for saving (over the exploring screen, the load list's title and kind). Cancelled, the box shows
  again and the game is untouched. A save picked ends the adventure as QUIT W/O SAVE's "yes" does (screen +0x2E2 =
  0, no question: picking a save is the decision, and progress since the last save is dropped, as with QUIT W/O
  SAVE). The main menu hook (shared with `exit_to_desktop`) then answers the next main menu with LOAD GAME without
  showing it (music stop 0x6099B0 first, as for EXIT), and a hook on the load list 0x4C9980 answers it with the
  picked file (GString assign 0x4FA4E0, AL = 1) without showing it: the save was already picked in the
  game menu's list, so the main menu's list does not show a second time. Each stage fires once (the main menu
  answer sets the list answer and clears itself), so a path that never reaches the list can't skip later main
  menus. The box hook gets the exploring screen in ECX: 0x58DEF0 is called only through the thunk 0x4011DB, from
  0x58E6C0 alone (0x58E6EF), with `mov ecx, [ebp-4]` (its own this, the screen) right before.
- **Skipped with the load list:** its own screen (0x4A8E00, 0x4C3830), music and fades. After a menu load the game
  start's own fade from its title picture runs as on the stock path; the palette and the sound come back as
  usual (rig below). Pick to "adventure loop entered": 0.05 s after the main menu answer, 0.5 s from the pick
  (the route that ran the list and answered only its picker run 0x5FAB00, tried in s108: 1.4 s, with the list
  shown and faded a second time; dropped for that).
- **The version line after a load:** every game start (0x5A3E70: new game, Quick Start, a loaded save; the call is
  unconditional) calls the F11 routine 0x5A3CE0, which shows "GRIMOIRE 3.0.0.0-R (c)1997-2019 GOLDEN ERA
  ENTERPRISE" as a view message (0x5B40F0) for 10 s (0x616160(10000)) or until the first move. Rig s108: it shows
  1 to 2.5 s after a load from the game menu and after QUIT W/O SAVE plus the main menu's LOAD GAME alike, and is
  gone 13 s after; shots taken later (one wait in s108 ran to its 60 s deadline) don't show it. The game's own,
  not the mod's.
- **A damaged save:** the picker lists a truncated save (the first 20000 bytes of a good one) like any other.
  Loading it from the game menu ends in the game's "A fatal crash has occurred!" box; the stock path (QUIT W/O
  SAVE, yes, main menu LOAD GAME) leaves a black screen. The running game is gone on both paths, the stock one
  only asking first. The game's own; not handled here.
- **Rig s108** (spot `explore`, 3440x1440, fit-screen and side-panels on): the box shows LOAD GAME between SAVE &
  QUIT and QUIT W/O SAVE in the game's font, frame and size, inside the 4:3 picture beside the side panels. CANCEL
  in the list goes back to the game menu over an intact screen; RESUME redraws fully. Loads from the game menu:
  slot 1 after walking or turning (party back at the saved place and facing; log "LOAD GAME from the game menu:
  001.SVG", "main menu skipped: LOAD GAME", "load list skipped: 001.SVG", side-panels "adventure loop entered"),
  slot 1 and a second save (005.SVG, saved facing the other way) twice in a row, each back at its own place and
  facing; sound after a load (null sink RMS 623 over 6 s, 1 s after the load); colours normal after the game
  start's fade; Escape opens and closes the game menu after a load. QUIT W/O SAVE plus the main menu's LOAD GAME
  still works the stock way. The game menu cannot be opened during a fight (the dice icon is greyed), so LOAD
  GAME is exploring-only.
