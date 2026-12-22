# The guide inside the game (s70, PLAN 2.54; `mods/guide`, side-panels `guide` pane)

The user's pick (s70): options 1 and 2 of backlog 2.54, from one text pack and one renderer. Content: only the
guide (`guide/`, 2.58), never the wiki's text; no author name, account or outside link in it.

## The text pack and how it ships

- `tools/guide/build_guide.py --game GAME` writes `guide/build/text/` in the reader's format (comment above
  `build_text`): one block per line (`## {anchor} Heading`, `- item`, `|! a | b` header row, `| a | b` row,
  `` ` `` code line, paragraphs), links as `[[slug#anchor|text]]`, `[HINT]`/`[SPOILER]` lines around hidden blocks,
  `@title`/`@summary`/`@part` header; maps and screenshots left out. `pages.tsv` (guide order) and `areas.tsv`.
  Titles in front matter with quotes were shown with them on every target (site `<title>` too): unquoted now.
- **Area index** (`areas.tsv`: area id, name, slug, anchor, how): each `![map: X](map)` in a region page maps
  area X to that page and the heading above it (207 areas, "map"); an area no page draws goes to its region's
  index page through `World.regions()` (2, "region"). Every area with map cells is covered (the build warns
  otherwise). The pane and the page look the area up by the party block's area byte `G+0xA387`, the number the
  game looks the area's name up by (`@CHKPOINTS`), so no name matching and no game-thread call.
- `tools/guide/pack.py` copies the pack into `mods/guide/pack/` (checks: every listed page there, each file under
  the export's 512 KB, no line the export's leak check or the text rules refuse; `--check` compares only).
  `mods/guide/build.rs` embeds every listed page with `include_str!`: **the pack ships inside version.dll**
  (~0.9 MB of text; the release DLL is 3.2 MB with it). Why not a file in the release zip: the manager's install,
  update and uninstall move only `version.dll` (install.rs, update.rs `fetch_runtime`), CI can't build the pack
  (needs the game and the wiki sources), and a loose file could drift from the DLL. After guide edits:
  rebuild, `pack.py`, commit `mods/guide/pack/`.

## The page (option 2)

- As the notebook (docs/re/notebook.md): key `G` (setting `key`) taken in the exploring pass's key translation
  0x4B8730 while `S+0x2E2 == 1` and out of combat; own `PeekMessageW` loop after the pass; the page (912×696 game
  pixels at 56,36) laid on a copy of the frame in the `SetDIBitsToDevice` hook, so fit-screen scales it with the
  picture at every screen size. In MODS right after notebook.
- GDI text (Tahoma 14–20, Courier New for code) white on black into a DIB; an owner buffer records which piece
  each pixel belongs to; colours blended against the band behind (hint green, spoiler red, focus blue) and mapped
  to the frame's palette. First page drawn in ~50 ms (rig, loader log); other pages: the key log's `drawn in` lines.
- Keys: type to search (word starts, all words; titles first, one hit per section, at most 60; a match inside a
  spoiler shows "(in a spoiler)" and no text), Up/Down pick a result, Enter opens; Tab/Shift+Tab focus links and
  spoiler lines in view, Enter follows or opens/closes; Backspace (or Left; Alt+Left `[?]`, likely never reaches the loop: the window posts only `WM_KEYDOWN`/`WM_KEYUP`) back; F1 or Ctrl+T
  contents, F2 or Ctrl+H the party's area; arrows, Page Up/Down, Home/End, wheel scroll; Escape clears a search,
  else closes. A link or result whose heading lies inside a spoiler lands on the spoiler's fold line, still
  folded (as in the pane). Mouse (2.68, below): a pointer over the page, left click on a link, result or
  spoiler line, right click back.
- **F-keys on the rig:** with the page open, `xdotool key F1`..`F12` produced no key message at all in the loop
  (`GRIM_GUIDE_KEYLOG=1` logs every key message; Insert, Delete, Home, End, PgUp/PgDn, arrows, Ctrl+letters all
  came). Matches key-map's note that its F-key actions were checked only through letters on the rig. Whether F1/F2
  arrive on a real desktop `[?]`; hence Ctrl+T / Ctrl+H.

## Pointer and mouse on the page (2.68, s71)

- **The bug (user):** the mouse didn't work on the in-game guide: the pointer seemed to vanish over the page.
  The game hides the system cursor (`ShowCursor(FALSE)` once after making its window, docs/re/side-panels.md
  "Cursor") and draws its own pointer, a sprite, into its 8-bit picture, only in its own loop (0x4B98B0 on a
  move). The page's loop ate the moves (dispatching a thread message with no window does nothing) and dropped the
  buttons, so the sprite stayed frozen where it was in the last frame, under the page.
- **The game's pointer** (finput.cpp): Fastgraph virtual buffers of 0x80×0x24 made at 0x4B8AE0, handles 0x6B4ADC
  (save-under), 0x6B4AE4 (the picture, drawn by 0x4B9010 from shape 0x6C3100; 0x4B91E0 (shape, 1) sets it, the
  `1` clears the buffer first). Shape rectangle (l, t, r, b, exclusive) 0x6C30D0, or 0x6C30E0 while 0x6C3134 is
  set. 0x4B9220 saves the screen under the rectangle at the pointer into 0x6B4ADC (same rectangle), 0x4B9780
  draws the picture with the transparent transfer 0x625640, top-left at the position 0x6C311C/0x6C3120;
  0x6C3124/0x6C3128 keep where it was drawn; neither past x 0x3FF or y 0x2FF. Fastgraph's tables per handle h:
  pixels `[0x6B9928+4h]`, row bytes `[0x6BA928+4h]`, rows `[0x6BA128+4h]`, bits `[0x6B9D28+4h]` (low byte);
  rows bottom-up; colour v transparent where byte `0x6B6F80[v]` is nonzero.
- **The fix** (`mods/guide/src/pointer.rs`): on opening, the normal shape (0x4B91E0 (0, 1), as game-fixes'
  `cursor_reset`), its pixels read from the picture buffer (sizes checked; our own arrow if not readable), the
  save-under pixels and position kept. Each frame copy gets the save-under laid back at the old position (no
  frozen pointer in the margins), the page, then the pointer at the mouse. Mouse positions arrive in game pixels
  (fit-screen maps them in the window's procedure before the game posts them on), so there is no second mapping;
  fit-screen's parked (2048, 2048) hides it as in the game. Moves are gathered per loop pass and only re-send the
  frame (no page render); once the mouse rests 100 ms, a link or spoiler line under it takes the focus (drawn as
  for Tab; each focus change is a ~50 ms render, so not during a sweep). Left button down on a target: follows it
  / opens or closes the spoiler (only lines wholly in view count, as only they are drawn); the second press of a
  double-click (within `GetDoubleClickTime`, 4 px; the class has no `CS_DBLCLKS` on the rig, so it comes as a
  second `WM_LBUTTONDOWN`) is dropped, so a double-click acts once. Right button: back (while searching: leaves
  the search, as Escape). Button ups and other buttons are dropped. If the game's pointer can't be read (sizes
  out of range), our own arrow is drawn and the loader log says so once. On closing: the old shape back, and a `WM_MOUSEMOVE` at the mouse is posted to the game's
  thread so its own pump puts its pointer there.
- **Rig (s71, display :172, 1920×1080, fit-screen, explore spot, `GRIM_GUIDE_KEYLOG=1`):** no "could not be
  read" note, so the game's own pointer was used (its normal shape, the yellow hand). Pointer parked in the left
  margin, G: the hand stayed there; moved into the page: the hand drawn over the text at the mouse (tip at the
  game pixel moved to), none left in the margin. Click on the spoiler line opened it (focus shown on hover); Ctrl+T,
  click on "Skills": title Skills (`click: left at (99, 418) on @contents -> skills`); right click: Contents,
  right click: the area's page; typed "owl", click on a result: that page. Escape closed; the game's pointer (the
  3D view's arrow) followed the next move, the game's message box unchanged, and a click on the dice icon opened
  the game menu as usual.
  Second run (after the hover delay and the double-click rule), pointer over the 3D view (the forward arrow
  shape): G showed the hand on the page; Escape with the mouse untouched: the arrow back at the same spot (crop
  of 80×80 around it: 15 pixels differ, the sky's animation). A sweep down Contents (90 moves in 1.8 s): one
  render, at the rest. Double-click on a Contents link: one click logged (to Skills); double-click on a spoiler
  line: one click, the spoiler open. After closing: the game's button flag 0x6C3110 = 0 and its pointer position
  0x6C311C = where the mouse was (sudo read of the game's memory).
- Not checked on the rig: the fallback arrow (the game's pointer was always readable), screen sizes other than
  1920×1080, windowed mode, an item held on the pointer (shape rectangle 0x6C30E0) while opening the page.

## The pane (option 1)

- `mods/side-panels/src/panels/guide.rs`, panel name `guide` (not in the default bars). Parchment, the Quest
  Notes' font for text, the heavy font for headings. Polls the area byte; a new area loads its page at the area's
  heading (a heading inside a spoiler stays folded). Wheel 3 lines a notch; left click on a spoiler line opens or
  closes it, on a link shows that page (title becomes the page's); right click back to the area.

## Rig (s70, display :72, 1920×1080, explore spot, `right = "guide"`, four runs)

- Pane: Briarpatch Woods at its section from the start; after the console warp to the Tabernacle of Music (area
  1 -> 103 -> 53) the pane switched to that page and section; wheel scrolled; a click on the "Philchit" link
  showed the Companions page (title COMPANIONS), a right click came back; a click on "Spoiler: click to show"
  opened it. Cost (`stats = true`): first show with the art read 34.9 ms once, then 1–6 ms a flush.
- Page: G opened it at the party's section ("opened (area 53 -> regions/ravenlands/tabernacle)"); "gold" typed
  as the first input kept its g; Down + Enter opened a result, Backspace returned to the results, Escape back
  to the page; Tab + Enter followed a link; Tab reached spoiler fold lines (key log `focus fold N`), Enter opened
  one; Ctrl+T contents (with "Where the party is"), Ctrl+H back to the area's section; a large page
  (reference/spells, End: scroll 7133) fine; Escape closed with no game menu. Every redraw ~45–60 ms (GDI and
  the palette mapping of 912×696 pixels; the key log's `drawn in`), noticeable only when typing fast.
- `g` typed in the game's console did not open the guide (the console isn't the exploring pass).
- Not on the rig: F1/F2 (never reach the window there, above). The mouse in the page: 2.68 (above).
- After the last run: a spoiler opened on the view's last line showed nothing below it; the page now scrolls the
  fold line up (unit-tested, not re-run on the rig).
