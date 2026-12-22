# Notebook (s50, PLAN 2.26; `mods/notebook`)

The user's s27 request, community NR1 (~3 posters: the Steam overlay's notes as a workaround). The game itself
has the quest journal (F4, only the game's own entries) and the map's FOOTNOTE / ENTER TEXT (a short label on a
map cell); neither takes free notes.

## How the mod works

- **Opening:** the key (`key`, default N) is taken in the exploring pass's own key translation (0x4B8730, the
  first call after the pass 0x5A3900 starts, as key-map does): a fresh press (lParam bit 30 clear) while the
  exploring screen takes input (game +0x2E2 = 1) and the party block's combat short +0x4C10 is 0. The stored
  virtual key 0x6C30F4 is cleared, so neither the game nor key-map sees it; after the pass the notebook runs.
- **Loop:** its own `PeekMessageW` loop on the game's thread, inside the exploring pass (the game waits, as under
  its own windows). `WM_KEYDOWN` and `WM_CHAR` go to the editor; mouse buttons are dropped (no click reaches the game afterwards); the wheel scrolls;
  everything else (paint, focus, Alt+Tab, mouse moves) is dispatched to the game's window. The open key's
  auto-repeats are ignored until it comes up or is pressed afresh, and a character of it that arrives before any
  other key (from the game's own pump) is dropped; so a quick tap and then `north` keeps the `n` (rig). `WM_QUIT` is posted again on the way out;
  `WM_CLOSE` is dispatched and closes the notebook.
- **Characters (s51):** ordinary keys are translated on the game thread (`TranslateMessage` on the posted
  `WM_KEYDOWN`, UTF-16). The window has its own thread (WinMain 0x5188F0: `GetMessageA`, `TranslateMessage`,
  `DispatchMessageA`); its procedure 0x518240 posts only `WM_KEYDOWN`/`WM_KEYUP` and mouse messages on to the game
  thread and gives the rest, `WM_CHAR` included, to `DefWindowProcA`. Under Wine an X input method composes dead
  keys on that thread: the dead key's `WM_KEYDOWN` never comes, the composing key reaches the game thread as
  virtual key 0xFC with scan code 0 (its translation there gives nothing), and the composed character goes only to
  the window, as a `WM_CHAR` with scan code 0 (rig, German layout: `´` `e` typed nothing with the s50 code). So
  from the moment the open key is taken until the notebook closes, a procedure is put in front of the window's
  (`SetWindowLongW` on the foreground window, checked to be this process's) that posts `WM_CHAR`s with scan code
  0 and `WM_IME_CHAR`s to the game thread as `WM_CHAR`; everything else goes on. Ordinary characters are not taken
  from the window thread: they have been through the ANSI code page there (`GetMessageA`), and the open key's
  auto-repeats would type. Starting at the open key keeps what is composed while the page comes up.
- **Drawing:** a hook on gdi32 `SetDIBitsToDevice` keeps the game's last whole frame (its arguments) and, while
  the notebook is open, lays the page (720×640 at 152,64) onto a copy of it; the loop sends that frame again
  whenever the page changes. GDI draws the text (Courier New 16 px, anti-aliased; title and footer Tahoma) into
  a 32-bit bitmap, which is mapped onto the frame's palette (8 blend levels). In the mod order it sits after
  fit-screen and fast-blit (they cut and scale the composed frame) and before info (the page lies over an info
  panel).
- **Text:** `mods\notebook.txt`, UTF-8 with CRLF, one notebook for all games; loaded at each opening (so an
  outside edit shows; a byte-order mark is dropped, a file that isn't UTF-8 is read as Latin-1, and a file that
  can't be read keeps the notebook closed, so a save never replaces notes it failed to read), saved through `notebook.txt.tmp` and a rename on close and 3 s after the last edit. At
  most 200 000 characters. Ctrl+L inserts the area and the party's cell, `Briarpatch Woods (x 4, y 12, facing
  E)`: the name is text group 0xC (`@CHKPOINTS`) at the party's area byte +0xA387 through the text manager
  0x60E980 (the same lookup the teleport 0x586CB0 and the scene-script interpreter 0x57C620, after its teleports,
  make and hand to the view's panes; left out for area 0 or an empty name). Where an ordinary step gets the name
  is not found (s52; the hunt was dropped in s53: it changes nothing for players, Ghidra and a scan of the exe's disassembly): the calls of 0x60E980
  (through its thunk 0x4042F5) that pass group 0xC with the area byte +0xA387 read directly all sit in an area
  change or a message: the teleport 0x586CB0
  (0x5871A1), the scene-script interpreter 0x57C620 (0x57D222, 0x57D624, 0x57EB6D, 0x583A76, and its op 0x68
  through 0x571F00), and 0x5E6710 (0x5E6C08; reached from 0x5E3860 through 0x5E34E0; it builds a group 0x2E
  message with the name and passes it to 0x5B31C0). Not looked at: the group 0xC calls whose index comes from a
  local (0x587BC2 in 0x587AC0; 0x59B6D4, 0x59BC90, 0x59C28D, 0x59C443, 0x59C63E in and near 0x59B930; 0x5E4D2A in
  0x5E4BC0; 0x5E698A, 0x5E7045, 0x5E7074, 0x5E759F in 0x5E6710), and whether 0x5E6710 runs from the exploring pass.
  Likely, but unproven, the line keeps what the last area change set (not pursued, s53). The rig stamps matched the line, so the
  stamp needs no change.
- **Ctrl and AltGr:** the Ctrl keys (Ctrl+L, Ctrl+V, Ctrl+Home, Ctrl+End) act only while Alt is up (s52): Windows sends AltGr as Ctrl+Alt, so
  AltGr+L (Polish `ł`) would otherwise stamp. Rig (US layout): left Ctrl + right Alt + L, the keys Windows
  sends for AltGr+L, stamped nothing (the s51 code stamps there, as Ctrl is down); Ctrl+L still stamped. Under the
  Polish layout on the rig AltGr came as a key of its own (virtual key 0xE9, neither Ctrl nor Alt; Wine made up
  codes for other keys of that layout too). Not tried on Windows.; party block +0xA379 x,
  +0xA37B y (shorts), +0xA37D facing (0 N, 1 E, 2 S, 3 W; rig: turning right from 0 gave 1 and a step forward
  then raised x). Ctrl+V pastes (Unicode clipboard, 20 000 characters at most).

## Rig (s50, default settings, Quick Start)

N opened the page over the exploring screen with no `n` typed; typing (capitals, punctuation, apostrophe),
Enter, Ctrl+L (x 3, y 12, facing N; after `D` facing E; after `W` x 4), Escape closed it with no game menu
(escape-back) and the file held the text with CRLF; 3 s after the last key the file was saved with the page
still open; after an instant tap of N, `north` typed whole; after a restart of the game N showed the same text; a 155-character line wrapped at spaces; 39 lines
scrolled with the cursor; Ctrl+Home went to the top.

Rig (s51, Quick Start; the final code unless said): Ctrl+L gave `Briarpatch Woods (x 3, y 12, facing N)`. Ctrl+V
with the clipboard set on the rig's own display (61 lines with `café über naïve`) pasted every line and the
accents; the mouse wheel scrolled 3 lines a notch (9 for three); minimise and restore with the page open
(`tools/test/minrestore.sh`) kept the page and typing went on afterwards (Alt+Tab too, on the s50 code; the rig
has no other window to switch to); after closing, walking worked as before. In a fight (combat short 2) N didn't
open the page and the key went on to the game: with `key = "P"`, P in a fight opened the party-orders screen.
N held 2 s typed nothing; a quick tap of N, then `north` at 40 ms a key: whole. German layout (`setxkbmap de` on
the rig's display, before the game starts: Wine reads the layout at start): `´`+`e` é, `^`+`a` â, `ö`, `z`/`y`
as on the keys, capitals and `!` with Shift held around the key, and a dead key alone followed by Enter typed
only the line break; US international: `'`+`e` é, `"`+`o` ö, `` ` ``+`a` à. Composition is X's: `´` then space
gave an apostrophe, and `´` then `x` (no such letter) typed nothing at all, where Windows would give `´x` (not
tried on Windows). `xdotool type` under the German layout (Shift pressed and released within a millisecond of
the key) lost some Shifts (`Fast:` → `Fast.`); with Shift held 20 ms around the key, as a hand does, every
capital came. Not working on the rig, the same with the s50 code: Czech `ě š č ř` on the number row typed
nothing (Wine gave the keys no characters at all, on either thread), and under the Russian layout N (the `т` key)
didn't open the notebook (its virtual key isn't 0x4E there); s52 below.

Rig (s52, Proton Hotfix, key presses by X keycode; the loader log showed each key's virtual key and lParam and
what `ToUnicode` gave on both threads):

- **Russian layout alone** (`setxkbmap ru`): Wine doesn't recognise the layout and makes up codes for the letter
  keys: the `т` key (N's place) came as virtual key 0x80 with scan code 0x7D (US N: 0x4E, 0x31), `й` 0xBA/0x60,
  `ф` 0xE6/0x6C, `и` 0x7F/0x7C, `ь` 0x81/0x7E; digits and Enter kept their usual codes. Cause found in s53 (below): Proton starts the game with `LC_ALL=C`.
- **Russian as a second layout** (`setxkbmap us,ru`, switched to Russian after the game started; the game's start
  sets the group back to the first): N in the `т` key's place opened the notebook (virtual key 0x4E, scan 0x31,
  by name as before). Cyrillic letters typed nothing in the page: virtual keys and scan codes were the US ones and
  `ToUnicode` gave nothing on either thread (both logged in this run). Wine's notepad in the same prefix, under
  the same layouts and switched the same way, typed `привет`; notepad ran through plain `wine`, which has no `LC_ALL=C` (s53, below).
- **Czech** (`setxkbmap cz`): the number row came with made-up scan codes (`ě` key 0x32/0x60, `ř` key 0x35/0x63),
  the game's process had only the US layout loaded (`GetKeyboardLayoutList`: 0x04090409), and `ToUnicode` on the
  game thread gave nothing (the window thread wasn't logged in this run); Wine's notepad (started as above) typed
  `ěščř` and `ł` (AltGr+L). Same cause as the Russian case (s53, below). `´` then `x` typing nothing is X's composition (s51), not the mod's.
- **Polish** (`setxkbmap pl`): AltGr is virtual key 0xE9 (scan 0x64); AltGr+L, AltGr+A, AltGr+Z typed nothing
  (same as Czech); AltGr+L didn't stamp; Ctrl+L stamped.
- **The page font draws these letters:** a `notebook.txt` written with `Привет, мир: тест кириллицы` and
  `Čeština: ěščřžýáíé` showed both lines whole (Courier New in the Proton prefix), so typing them needs only the
  characters to arrive.

## s53 results: keyboard layouts under Proton

**Cause: the game runs in the C locale.** Started by `proton waitforexitandrun` (Proton Hotfix
`hotfix-20261207-2`, Wine 11.0; on the rig, outside Steam's own launch, with `steam.exe` connected to the running
Steam client), the game process carries `LC_ALL=C` in its Unix environment (`/proc/PID/environ` of `Grimoire.exe`:
`LC_ALL=C LC_CTYPE=en_US.UTF-8`); `steam.exe` itself and `explorer.exe` have no `LC_ALL`. Wine's `init_locale`
(`dlls/ntdll/unix/env.c`) does `setlocale(LC_ALL, "")`, so the X11 driver works in the C locale and turns only
Latin-1 keysyms into characters: in the game process `X11DRV_KEYBOARD_DetectLayout` gets an empty string for
every Cyrillic keysym (`WINEDEBUG=+keyboard`: keycode 57, keysym 0x6d4, `buf ""`; in the other processes of the
same prefix `buf "\xd1\x82"`), the layout match fails, and `X11DRV_InitKeyboard` gives the letter keys made-up
codes (keycode 57 => vkey 0x80; 0x4E in every other process). The same without our DLL (a run without the
`version` override). Wine also puts `WINEUNIXCP=20127` in the game's Windows environment (it does when its Unix
side isn't UTF-8); the mod logs that once at start: `notebook: Wine's Unix code page is 20127, not UTF-8: only
Latin-1 letters can be typed into the notebook` (no such line under plain `wine`). That line in a player's
`loader.log` shows a real Steam launch is in the same state.

What doesn't change it: clearing or setting `LC_ALL` in the Windows environment before starting the game (`cmd /c`
a .bat with `set LC_ALL=` or `set LC_ALL=en_US.UTF-8`, through the same `proton waitforexitandrun`: the game still
had `LC_ALL=C`), and Proton's documented `HOST_LC_ALL=en_US.UTF-8` (it reached `steam.exe`, not the game). The
mod can't change the Unix locale from inside the game. Who sets it wasn't pinned down: `steam.exe` won't start the
game without the native Steam client library (with it unloadable, lsteamclient asserts in `steamclient_main.c`).

**A real Steam launch is not affected (s54).** A game started from the Steam client (Proton
Hotfix through the Steam Linux Runtime, build 1.18.0 of the DLL): `/proc/PID/environ` of `Grimoire.exe` had
`LANG=en_US.UTF-8`, `LC_CTYPE=en_US.UTF-8`, `LC_MESSAGES=en_US.UTF-8`, the other `LC_*` = `C` and **no
`LC_ALL`**, and `loader.log` had no code-page line (no `WINEUNIXCP`). That is the plain-`wine` case below, where
every letter typed. The `LC_ALL=C` of the rig comes from starting `proton waitforexitandrun` outside the Steam
client's own launch. So the limit below applies only to a game started that way (or a system whose locale is C).

**What it means when the game runs in the C locale:** letters outside Latin-1 can't be typed into the notebook (Cyrillic,
Czech/Polish ě š č ř ž ł ą ż, Greek, ...); Latin-1 letters type under any layout (é á í ý ó ö ñ, dead keys
included). With a layout without Latin letters as the only layout (Russian alone) the letter keys get made-up
codes, so N can't open the notebook: `key = "F9"` (or a digit; digits keep their codes) opens it there. With
Russian as a second layout after US, N works. Not the mod's: under plain `wine` (no `LC_ALL`) the same game, DLL
and keys gave N 0x4E/0x31 under Russian alone and the page typed every letter.

**Rig (s53, keys as X keycodes, layout set with `setxkbmap` on the rig's display before the game started; xev
confirmed keycode 57 gives `Cyrillic_te` under `ru`; `GRIM_NOTEBOOK_KEYLOG=1` logs every key message the notebook
sees, on the game thread and the window):**

| Case | Proton (`waitforexitandrun`) | plain `wine`, same prefix |
| --- | --- | --- |
| `ru` alone, N (keycode 57) | vk 0x80, scan 0x7D: doesn't open | vk 0x4E, scan 0x31: opens |
| `ru` alone, `key = "F9"`: F9, п р и в у е, 2 3 | opens; `23` (letters: vk 0xEC.. scan 0x70.., no characters) | `привуе23` |
| `cz`, number row 2..0 | `ýáíé` (ě š č ř ž lost) | `ěščřžýáíé` |
| `pl`, AltGr+L, O, A, Z | `ó` (ł ą ż lost) | `łóąż` |
| `us,ru`, N, group 2, п р и в у е, group 1, l | opens (vk 0x4E); `l` only | opens; `привуеl` |
| 32-bit notepad (`syswow64`), `ru`, п р и в у е | nothing typed; its env has `LC_ALL=C` | `привуе` |

s52's made-up codes were not a rig artefact (s52 sent keycodes too). Group switching on this rig: `xdotool`
resets the XKB group to the first around each key it sends, so `ISO_Next_Group` through it never sticks; lock the
group with `XkbLockGroup` (`tools/test/xk.py g 1`, read back with `s`) and send keys by raw XTEST (`xk.py k 42`).
Window facts at the page's opening: keyboard layout 0x04090409, `IsWindowUnicode` 1, code page 1252; the window
procedure's own `WM_CHAR` for a Cyrillic key is `?` (0x3F) while the notebook's loop gets 0x432, which is why the
loop's characters are used. Recipe: `kwin.sh N`, then `tools/test/nbkeys.sh N LAYOUT LABEL KEYS...`
(`GRIM_PLAINWINE=1` for plain wine; `GRIM_DLL` to install a build) and `tools/test/notepad.sh N proton|wine
LAYOUT LABEL KEYS...` for the control.
