# Side panels: the frame (s58, PLAN 2.46)

Panels drawn at the screen's own resolution in the bars fit-screen leaves beside the 1024×768 picture (760 px
each at 3440×1440, 480 at 3840×2160, 240 at 1920×1080). This note covers the frame: drawing, timer, mouse,
cursor, the in-play test. The panels' game data: side-panels-data.md (RE lane).

## How it works

- **Crates.** `mods/side-panels` depends on fit-screen, which has a small bar API (`mods/fit-screen/src/bars.rs`):
  `set_hooks(&BarHooks { tick, owns, mouse })`, `current()` (layout), `generation()`, `put(layout, x, y, w, h,
  pixels)`, `active()`. side-panels is listed after fit-screen in `MODS` and registers its hooks in `init` (before
  the window exists).
- **Drawing.** `put` copies the panel pixels into fit-screen's 32-bit copy of the client area (`Out.buf`, under
  its mutex) and sends that rectangle through the **original** `SetDIBitsToDevice` on `GetDC(window)`. So every
  later whole-window send (fresh layout, `WM_PAINT` force, colour-table change) carries the panels, never black.
  `put` refuses rectangles that touch the picture or a layout that is not the copy's. A new copy (new layout) is
  black; `generation()` counts them and the painter redraws everything when it changes.
- **Timer.** fit-screen calls `SetTimer(window, 0x6D50, 125 ms)` right after `CreateWindowExA` (window thread) if
  a painter is registered; its `WM_TIMER` goes to `tick` and is not passed to the game. Panels are redrawn only
  when marked dirty (layout change, shown again, hover, click, the placeholder's live line once a second), each
  panel's rectangle sent alone. Independent of the game's frames (which fast-blit cuts to changed areas; the idle
  exploring screen still sends ~15 a second for its animated sky).
- **`WM_PAINT`.** After the game's procedure, fit-screen resends both side bars from its copy at once (the game's
  next picture would also carry them).
- **Text.** The game's own bitmap fonts since s64 ("Look" below); GDI (a DIB section per panel, `DrawTextW`,
  Tahoma) only when the game's art can't be read. GDI sizes follow the picture height: margin, title, body dh/96,
  dh/45, dh/60 (15/32/24 px at 1440); the margin stays that with the game's fonts.
- **Settings.** `left`, `right`: panel names (`party`, `map`, `log`, `info`), stacked top to bottom with equal
  heights. A comma-separated **string** (default `"party, map"` / `"log, info"`), so the manager's text field edits
  it as is (a TOML array would show as text and be written back as one string); a TOML array is accepted too.
  Unknown names stop the mod at init with a message. Bars under 200 px get no panels (1680×1050: 140 px).
- **On by default**: nothing happens without side bars (4:3 screens, `stretch`, windowed 1024×768).

- **Overlay (s93, PLAN 2.84).** `claim(Some(&Overlay))` hands the bars to a screen for a while (the character
  screen): every mouse message of the window goes to its `mouse` (client pixels), side-panels' `tick` is not
  called, the arrow shows over the bars only; `claim(None)` moves the generation on, so the panels are drawn
  again in full (with no painter the bars are cleared). Details: character-screen.md "The side bars".

## Look (s64)

The aim: panels that look like part of the game rather than plain programmer line art. Code
`crates/art/src/art.rs` (reading the art), `skin.rs` (frame), `draw.rs` (scaler, fonts); since s100 (PLAN 2.96) in the shared crate `grim-art`, which the character screen uses too (character-screen.md "Game look").

- **Art at run time.** Read from the player's `BUNDLE-Z.RSF` (beside the running exe) with the XOR keys from
  `Grimoire.exe` on disk (pointer table 0x6B5620; data-pack.md), once, on the first paint; nothing of the game's
  is in the repo. Pieces: `TRUERGB.PAL`; `GUIWAD2.DAT` (a run of pictures in the pack's picture format: 0 the stone
  wall 64×64, 1 the cracked earth 128×128, 4 the red leather 64×64; the others are a window kit: a horned-skull
  ornament 63×30, rune borders 127×20 / 21×127 / 128×16 / 16×128, skull corners ~30×30, 20×20 buttons);
  `GUI014.BMP` (46×32: four 8-row bands, black, six gradient rows, black: the HPS/SPI/VIT/MAG bars);
  `GUI072.BMP` (640×480 parchment); `INFOFONT.FGF`, `DATA.FGF`, `PARCHMNT.FGF`; for the map panel only (optional, s96),
  F3's icons `MAPPAK.DAT` and `MCGPAK.DAT` (side-panels-data.md section 4, "Icons"). Sizes are checked; anything
  missing or off: flat colours and GDI text, logged once.
- **Which set.** GUIWAD1..5 are five colourings of one window kit (grey/blue, brown, ...). The exploring screen's
  wall is set 2's tile pixel for pixel (TRUERGB colours, mean difference 0.2 against the rig screenshot; the tile
  lies at game (0, −1) mod 64) and the Quest Notes window uses set 2's earth. The bordered windows (message box,
  workshop, equipment screen) take their edges from the set `game.cfg`'s dword +0x20 names (0-based; 4, the gold
  chain set GUIWAD5, in a stock config; s101, panel-art.md). Which option row
  changes that dword `[?]`: no option text in MASTER.TXT mentions one.
- **Fonts (FGF).** Byte 0 bytes a row (at most), byte 1 cell height, 96 advance widths (from the space), 96 glyph
  heights, then 96 slots of `bytes × height`. A glyph's rows are packed `ceil(advance / 8)` bytes, high bit first,
  and only its first `height` rows are its own (the slot's other bytes are leftovers: drawn, they put stray marks
  under w, m, c ...). All glyphs end on the same row: the tallest glyph's height (some lower-case letters are
  taller than the capitals). Checked against all ten fonts' sizes and by rendering. INFOFONT (17) is the heavy
  one, DATA (15) the light one of the name plates, PARCHMNT (17) the Quest Notes' handwriting. The colour shading
  of the Quest Notes' gold titles (BANNER.FGF) not looked into `[?]`.
- **Frame.** Composed at the game's pixel size and scaled by the picture's scale (dh/768) with a coverage filter,
  as fit-screen's default `sharp` scales the picture (so the grain matches; with `filter = "smooth"` or `"xbr"`
  the picture is softer than the bars `[?]` not looked at). The whole bar: the stone wall, continuing the
  picture's. Each panel: a 5-pixel bevel (the character boxes' greys lit at top and left, shaded at bottom and
  right; gold while the pointer is over it), the cracked earth, an 18-pixel leather plate with the title in the
  name plates' colour 0xB6CADB with a shadow, then the body: on the earth (party), on parchment (map, info) or in
  a black inset (log), the insets with a dark rim and a lit lower-right edge. Each panel's frame is made once per
  layout (and once more lit) and copied for every repaint; the wall is sent once per layout.
- **Text sizes.** Titles INFOFONT at the picture's scale (shrinking to two thirds before a long title is cut);
  body DATA at the picture's scale where a line still holds ~30 characters, else down to 0.72 of it (1920×1080
  and 3840×2160, where the bars are 170 game pixels), never below the font's own size: 28 px at 1440, 15 at 1080,
  30 at 2160. Glyphs are scaled with the same coverage filter, kept per font and size; smaller sizes asked for
  (the party bars' values, hints) are drawn at the font's own size.
- **Colours.** Party: names light (0xE6DCC0), bars with the game's gradients in a black track (grey when dead),
  values white on them; since s65 (2.51) the full names HIT POINTS / SPIRIT / VITALITY / MAGIC above each bar
  (DATA, sized to fit; the game's HPS/SPI/VIT/MAG where the bars are too narrow), the bar as tall as its numbers
  where the row allows, and `party_text` for the names, bar names and numbers (dark text gets a light shadow).
  Rows too short for the bar names (s105: 42 px at 768 with two panels a bar, 8 characters) show them once as a
  header above the rows; shorter still (three panels a bar) the name takes the left third and the four bars share
  one line with it, LEVEL UP marked by a gold "+" and conditions by an orange "!" after the name, and "+N more"
  in the header when not all rows fit (`party::choose`; the header needs a body of 16 + 8 x 40 = 336 px at 768). Log: the message pane's light blue for the
  newest message, older lines grey-blue fading to black, fight lines warm. Map: visited cells lighter than the
  parchment, only-revealed ones a darker wash, walls dark ink, the party dark red. Info: brown inks in PARCHMNT.
- **Rig (s64, explore spot, `stats = true`).** 3440×1440, 1920×1080 and 3840×2160 looked at (screenshots); the
  first show (art read and all frames made) 57 ms once; then hovering across the four panels: ~1 ms paint and
  ~1 ms put a panel, slowest flush 5.3 ms; idle 0 repaints. A fight (fight spot, orders, two rounds to victory,
  instant combat): 11 flushes, slowest 7.5 ms; the lines in the log. A walk drawn on the parchment map; a click on
  the map opens F3 (same parchment look), on a party row the review screen. `left = "map"`, `right = ""`: the map
  alone fills its bar (the parchment scaled up to cover it; its torn ends showed until s70, when the parchment came to be taken from inside them), the right bar stays black.
- **Text outside ASCII.** The fonts hold ASCII only: × · – — ‘ ’ “ ” map to one character, … → ≤ ≥ ≠ ± − and the section sign are
  spelt out ("...", "->", "<=" ...); anything else shows as "?".

## Mouse

- fit-screen asks `owns(x, y)` for each mouse message with no button held; side-panels owns a side bar only while
  it shows panels there. Owned messages (moves, buttons, wheel; the wheel's screen position converted with
  `ScreenToClient`) go to `mouse` and **not** to the game. Elsewhere, and in bars without panels (menus, an empty
  list), positions are mapped and clamped to the picture's edge as before.
- Leaving the bars for the picture, the painter gets `WM_MOUSELEAVE` (0x2A3; hover cleared). After a fault in
  side-panels (guard) `owns` is false: the bars go back to the game.
- A press keeps its side until every button is up: one that began in the picture is passed to the game clamped
  (drag out and release in a bar: the game gets the release), one that began in a bar stays with the panels
  (`route()` in bars.rs, unit-tested).

## Cursor

- The game's class cursor is `LoadCursorA(0, IDC_ARROW)` (0x518B7A) and it calls `ShowCursor(FALSE)` once after
  creating the window (0x518C73; the only call sites of both imports). It has no `WM_SETCURSOR` handling and draws
  its own pointer into the 8-bit picture: 0x4B9340 draws the sprite (shape from 0x6C30D0 / 0x6C30E0) at the last
  position 0x6C3124/0x6C3128, **only when x <= 0x3FF and y <= 0x2FF**.
- So over a bar the OS cursor was hidden and the game's pointer stayed at the last picture position.
  fit-screen now, when the pointer enters an owned bar: `ShowCursor(TRUE)` until the count is >= 0 (one call,
  count -1 -> 0) plus `SetCursor(LoadCursorA(0, IDC_ARROW))` (the count alone left the X cursor blank under
  Wine), and passes the game **one `WM_MOUSEMOVE` at (2048, 2048)**: the game takes it as the position and its
  sprite is not drawn. Leaving the bar: the `ShowCursor(FALSE)` calls are undone and the next move goes to the
  game as usual.
- Not used: 0x4B9990 / 0x4B99E0 look like hide/show but are a nesting counter (0x6C3314) around presenting the
  frame (0x4B99E0 presents at 0); calling them left the sprite on screen and held back the game's presents.

## In play

Panels show only while a party is loaded: `[0x6C34B0]` set and any of its 8 records (0x43C bytes each) with
+0x18 bit 1. The records are zeroed when the adventure loop ends (0x5F54C0; side-panels-data.md). Not loaded:
the bars are blacked once and stay black, the mouse there goes to the game as before. Checked: main menu and
CREATE (choose race) black; loading a save from the main menu (rig s70): "adventure loop entered", panels
shown with the save's state. The Library's party assembly `[?]` (not looked at).

## Message log ("log", MESSAGES; s62)

Every line of the game's message pane, kept longer than the pane's own six blocks (data: side-panels-data.md section 3;
code `src/panels/log.rs`).
- **Source:** hooks on 0x6114C0 (a line), 0x611280 (its `[..]` substitution: the substituted text is taken from
  there) and 0x610C90 (the pane emptied: a new message). Only the main pane (`this == [S+0x4FD]` while the
  exploring screen is published) is logged; the game thread only copies the line into the log (a lock, no
  loader logging beyond the first 40 lines, with a, b, c, and 8 other-pane notices). Long texts (0x611640)
  re-send their laid-out lines through 0x6114C0 and are logged like the opening text (not seen on the rig `[?]`).
- **Log:** the last 300 entries. Pieces of one laid-out text (sent within 30 ms, the piece before not ending in
  `. ! ? : ] ) *`, the next starting in lower case, no new message between) are joined into one entry, so the
  panel re-wraps the text at its own width; the game's status lines (capitals) stay one entry each. The same
  entry again back to back shows as "text ×N" (also for a joined text sent again). Text bytes
  are Latin-1 (one character each). Emptied when a new adventure starts (game.rs counts adventure loop entries:
  new game, load; also bumped when the loop ends), so nothing from before a load shows.
- **Panel:** newest at the bottom, word-wrapped to the panel (wrapped lines cached per entry and width; only a
  changed entry is wrapped again). The newest message (since the last "new message") in a light colour, older
  entries fade with age; lines logged in a fight (play mode 2) warm-tinted. A small gap marks each new message.
- **Mouse:** the wheel scrolls back (3 rows a notch); while scrolled back the bottom row shows "▼ n newer" and new
  lines don't move the view; wheel down to the bottom (or a right click) follows the newest line again.
- **Cost:** poll compares two counters (no lock, no allocation); a change copies the entries' handles under the
  lock and paints without it.
- **Rig (s62, 3440×1440, `stats = true`):** explore spot: the opening text as four joined paragraphs plus "NEW
  ENTRY IN QUEST JOURNAL"; rest ("... RESTING ...", "... AWAKE ..."), L ("FLINT FINDS NOTHING ..." through
  `[sub]`), P twice with no lock: "? NOTHING TO UNLOCK ? ×2". Fights (a rest encounter, the `fight` spot, 4
  rounds): every attack line, combat tint, gaps per attacker, "?HUMMINGBIRDS? ×3" for three groups' names.
  Victory block ("* V I C T O R Y *", "ALL SURVIVORS GET 90 EXP. POINTS", "PARTY RECOVERS 27 GOLD") three
  entries. Scrolled back 6 rows through a round: the view did not move, the hint went to "▼ 47 newer"; "▼"
  renders in Tahoma; 30 notches up end with the oldest row (the opening) at the top. Stats, default four
  panels (the three placeholders repaint once a second, ~0.7 ms each): explore idle 30 panels / 10 s, no log
  repaint; a fight round ~21 log repaints per 10 s at ~1.8 ms paint each (put ~1 ms), slowest flush 8.6 ms;
  wheel scrolling ~1.3 ms a log repaint. Log as the only panel (730×1440, an earlier run on a busier machine):
  paint 2.5–3.9 ms, put ~2 ms a repaint in a fight. A load from inside a game (s70: save, walk on, QUIT W/O SAVE, LOAD GAME): the
  log empties, the map shows the save's cells. Not checked: a long text through 0x611640 `[?]`, the encounter block
  0x611490's counts (not logged) `[?]`.

## Measured (headless rig, Proton Hotfix, explore spot = Quick Start)

At 3440×1440 and 3840×2160 (`GRIM_RIG_SIZE`), scale fit:
- 4 panels drawn, 730×697 / 436×1047 px each, from the first tick after Quick Start loads the party; the live line
  advances with the game idle (bar pixels change over 2.5 s with no game frame).
- Pointer into a bar: X cursor 30×30 (48×48 at 4K) visible, game position 0x6C3108 = (2048, 2048), the game's
  sprite gone from the picture; back over the picture: the X cursor blank, the sprite back where it was (pixel
  diff 0).
- Left press in a bar: game level flag 0x6C3110 stays 0, side-panels logs the click, the panel's count rises and
  its frame lights on hover. Press in the picture: 0x6C3110 = 1; dragged into a bar: position clamped to x 0,
  no arrow; release in the bar reaches the game (0x6C3110 = 0).
- Minimise / restore: the bars are back 0.3 s after the restore (4K), before the next once-a-second redraw.
- 4K also: a click in the right bar is logged and the game's level flag stays 0; the wheel over a bar is logged,
  over the picture not; hover frame gold over a panel, back to grey after moving to the picture.
- Pointer parked in a bar through a fight (orders screen, ~20 s, keys): the game runs on, no fault in the log, no
  coredump. F3's map and the Inventory Workshop with the pointer in the bars (s70, 1920×1080): moves, clicks and
  the wheel in both bars; the game's pointer stays at (2048, 2048) (sprite hidden), both screens stay open and
  answer as usual back in the picture; an item held on the pointer in the workshop (the owl) is still held after
  a click in a bar.
- Picture with side-panels on vs off: identical outside the 3D view (whose clouds and flowers animate).
- Main menu: bars all black (max 0), a move in a bar reaches the game clamped (x 0), no arrow.

## Rig runs s70 (lane r1, 1920×1080, all passed after two fixes)

- **Back to the main menu and loading a save.** Saved in Briarpatch Woods at 2 %, walked on to 3 % (new log
  lines), QUIT W/O SAVE → YES, RETURN TO MENU: "adventure loop left", "panels hidden (no party loaded)", the bars
  black, a pointer in a bar reaches the menu clamped at x 0. LOAD GAME, the slot: "adventure loop entered", the
  log panel empty, the map back at the save's 2 % (the walk after it gone), party and notes as saved.
- **F3's map and the workshop with the pointer in a bar:** see Measured above.
- **`scale = "integer"` and `"off"`:** at 1080 lines both give the picture at 1× (1024×768 at 448, 156; they
  differ only from 1536 lines up), bars 448 px: four panels in the full height, black above and below the
  picture. A party row click opens that character's review screen, a map click F3. **Fixed:** the parchment
  was the whole GUI072 picture scaled to cover the body; a body close to its shape (these bars) showed its torn,
  dark top edge, and the notes' first line sat on it unreadable. It is now taken from inside the torn edges
  (about 52 px at the sides, 48 at top and bottom, by brightness; `skin.rs` `parchment`).
- **Resized window** (FULLSCREEN off, `xdotool windowsize`): 1600×900 → picture 1200×900 at 200, four panels
  (200 px bars: names and numbers shortened, titles cut with "..."); 1300×800 → bars 117 px, "panels hidden (no
  room)", black; 1900×1000 → bars 283 px, panels back. Each change logged as a new layout.
- **fit-screen off:** "side-panels: fit-screen is off: no bars, nothing to do"; Quick Start plays as usual
  (Wine's mode change, bars black). On this rig Wine then maps the X pointer 1:1 to game pixels, not to the
  scaled picture (a rig quirk, not the mod's).
- **Marching-order swap** (Flint's name plate, then Agatha's): the party panel's rows follow (Agatha first, Flint
  third) and a click on the first row opens Agatha's review screen. The screen's panel pointers and their
  `+0xC1` records did not change: the swap exchanges the two records' contents (record byte +0x20 stays the
  slot's number).
- **Large explored area:** Kublai Axis (area 61, 273 cells, the largest areas have 280) with the visited and
  revealed bitsets poked full: the whole area drawn at 8 px cells, "100%"; a repaint of the map under 1 ms paint
  and put (three panels 1 ms in a 10 s stats line). **Fixed:** the title stayed "MAP": the area-name lookup was
  queued while the console's window ran inside an exploring pass (WARP), that pass counted as stale and dropped
  every waiting request, and the map asks once per area. A stale pass now drops only clicks (`game.rs`
  `after_pass`); the title then read "Kublai Axis 0%".

## Map panel (`map`, s62; F3's symbols s96, item 2.89)

`src/panels/map.rs`; data in side-panels-data.md section 4. Shows what F3 shows for the party's area, drawn with F3's
own icons (MAPPAK.DAT, MCGPAK.DAT, read from the pack by `art.rs`); F3's other areas (previous/next), the SET PATH
waypoints and the route while F3 is open, and the havens (HAVEN box) are not offered (below).

- **Cells** (as 0x618760): every cell of the grid whose area byte is the party's area (`G+0xA387`) and that is
  visited (`G+0x4C1A`) or revealed (`G+0x7B90`). Fill inside a rim of `(cs + 8) / 16` px (F3: 1 px of 16): floor
  picture 0 black, water (picture flag 8) blue, flag 0x10 red (game colours 0, 0xD, 0xC through the colour table
  `[0x6C3A64]`: palette 0xF, 0x2A, 0x19 = 000000, 0000BE, C70000), else the parchment tinted as F3 tints it: F3
  remaps the pixels through palette tables `[0x6C3A04] + n·0x100` (n 0x13 visited, 4 only revealed); the panel's
  parchment is filtered, not palette colours (a remap per pixel through the nearest palette index came out patchy
  purple and olive on the rig), so the tables' mean per-channel effect on the palette colours near the parchment is
  applied (rig s96: visited about ×1.05/1.08/1.12, revealed about ×0.74).
- **Icons:** each of the cell's seven pictures (+0..+6) as its MAPPAK mask in black, the cell's marker (+0xB) in
  red (colour 3, FF301C); then the overlay in 0x51ABB0's order as MCGPAK pictures: the party's arrow (7 + facing),
  the F7 breadcrumbs (0x11, over the arrow), the route while the party walks one (steps 0xB + direction where the
  cell is still empty, the end 0xF over anything); then the footnotes (0x6192F0): their picture (record +2) and
  their text above the cell, blue outlined in yellow (colours 0xD and 6 = 0x57 FFFF00), moved left at the right
  edge. Icons are scaled from 16 px: one source pixel each when growing, any ink in the footprint when shrinking (a
  1-px wall line still shows at 8 px), cached per cell size. Without the icons (art not readable): the s62 drawing
  (lines for walls, a gap for doors, a triangle, footnote dots).
- **Route:** while `S+0x30E` is set the party walks the vector at `[S+0x2B5]` (EXIT & WALK copies F3's route there,
  F8 its own); destination first, next step last: the walker 0x5A2550 takes the back and pops the cells it reaches.
  Copied on the game thread after each exploring pass (`on_pass`, allocating only when it changed; cleared when the
  adventure loop returns), drawn back to front from the party's cell, cells behind the party (not yet popped) left
  out. F3's own route and waypoints live in vectors of the F3 dialog (0x51A5F0 makes them per opening) and are gone
  when it closes; the havens show in F3 only with its HAVEN box, which starts off at each opening.
- **Title:** the area's name (`@CHKPOINTS`, looked up once per area on the game thread, `Request::AreaName`)
  and the explored %, `visited cells with a floor × 100 / cells with a floor` truncated (0x51A5F0, 0x4AF4A0);
  "MAP" until the name arrives.
- **Fit:** the bounding box of the shown cells (the party's cell when none) is fitted with an integer cell size
  of 8..28 px (`layout`), centred; a box too big for 8 px is centred on the party, clamped to the box's
  edges. The wheel adds or removes 2 px per notch (−4..+10 notches, cells 3..48 px).
- **Click:** a left click asks the game thread to open F3's map (`Request::Map`: thiscall 0x58E360(S, 0),
  `ret 4`, exactly the F3 key's call at 0x5A39B0), after the next exploring pass, only with `S+0x2E2 == 1` and
  out of combat (`G+0x4C10 == 0`). A click older than 300 ms when the pass comes is dropped (one made in a
  fight or under a modal window would otherwise open the map when exploring resumes).
- **Cost:** the area's cell list (`MAP = [S+0x4E9]`, 0x7E90 records; with each cell's eight icon numbers) is built
  when the area or the map pointer changes and only while the exploring screen is published; `poll` compares the
  two 4050-byte bitsets, the footnotes (19 KB), the breadcrumbs record, the route and the position with kept copies
  (no allocation when nothing changed). A repaint fills the shown cells straight into the panel's canvas, clipped
  to the body.

Rig (s62, display :64):
- Explore spot, 3 % after a few steps: the panel's cells, walls and party arrow match F3's map cell for cell
  (corridor bends, walls N/E/S/W on the same cells); title "Briarpatch Woods 3%" = F3's header "(3%)"; later
  6 % = the stats message's "LOCAL MAP = 6%".
- Tabernacle spot (console warp): area change logged (area 1 → 103 → 53), title "Tabernacle of Music 8%" =
  F3's, corridor of six cells into a 2×3 room, the door at the junction drawn with a gap.
- Click on the panel: F3's map opens; Escape closes it; a second click while F3 was open did not reopen it after
  Escape. Click during a fight (orders screen): nothing; after the fight ended nothing opened. F3 key in a fight:
  nothing (the game's own rule).
- Fight: the panel keeps the area's map (from the kept cell list; the bitsets are in `G`).
- Wheel over the panel: cells grow by 2 px per notch, bounded.
- Cost, map panel alone (`left = "map"`, a 730×1440 panel), walking with 10–15 cells shown: paint about 1.2 ms
  per repaint, put 2.6 ms (before drawing straight into the canvas: paint 3.5 ms); no repaint while standing
  still. A whole area of 273 cells (s70, 1920×1080): under 1 ms a repaint.

Rig (s96, display :96, F3's symbols):
- Tabernacle spot, 3440×1440: the corridor and, with the area's revealed bits all set through memory, the whole
  area next to F3's: walls, doors (jambs), the stairs up/down, the X markers, the chest-like and ring markers, the
  four corner pieces of the centre room, the red exit marker on the west edge and the party's arrow match F3 icon
  for icon; revealed cells an even darker parchment like F3's (after the per-pixel remap came out patchy).
- F7 then F3: the breadcrumbs icon in both. FOOTNOTE in F3 (then a click on a cell; the text field's contents,
  picture 0x11): picture in both; F3 draws the text above the cell, the panel now too.
- Explore spot (Briarpatch Woods): F7, four steps back, F8: the route's steps and its end on the breadcrumbs while
  the party walks, shrinking, gone on arrival. F3 SET PATH on a cell, PATHFINDER (F3 shows steps and the X), EXIT
  & WALK: the same steps and end on the panel while walking, gone on arrival.
- 1920×1080 (cells at 8 px): the whole Tabernacle readable, walls and markers kept by the shrinking rule, the
  footnote's text above its cell. 1680×1050: bars too narrow for panels (unchanged rule).
- Cost, map panel alone at 3440×1440, the whole Tabernacle revealed, walking: 13 repaints in 10 s, paint 21 ms in
  all (about 1.6 ms a repaint), slowest flush 3.2 ms.
- Zoomed in with the wheel (6, then 16 notches) over the revealed Tabernacle at 3440×1440 with four footnotes
  along the corridor: the area overflows the body, footnotes out of view are skipped, labels stay inside the body
  (one at the right edge moved left of its cell, as F3 does); a footnote on the party's cell covers the arrow (F3's
  order). GAME MENU, QUIT W/O SAVE, back to the menu, QUICK START: the new adventure's map built fresh, no
  leftovers.

## Party panel (`src/panels/party.rs`, s62)

- **Rows:** the characters (records with +0x18 bit 1) in the game's screen order: while the exploring screen is
  published, panel i = `[S + 0x178 + 4i]`, its record `[P + 0xC1]` (checked: inside `G`, a multiple of 0x43C,
  each record once; else record order). i runs row by row, left then right (Flint, Zoltan, Agatha, Galen ... in
  Quick Start, where the mapping dumped on the rig is the identity, so screen and record order agree there). A marching-order swap exchanges the records' contents; panels and `+0xC1` stay (rig s70).
- **Each row:** name (bold; "(dead)" and the whole row grey when +0x18 bit 0 is clear), "LEVEL UP" in gold when
  points wait (skill pools, BONUS or spells to scribe above 0), the active conditions (6..30 with a current value
  above 0, the first six by number, then "...") as "Name value" right-aligned, and four bars HP / SP / VI / MA with
  "cur/max" centred on them. Rows share the body height, capped at 4 × the body font.
- **Mouse:** hover highlights the row; a left press queues `Request::Review(record)`, which the game thread runs
  after the next exploring pass through the panel dispatcher 0x597840 (game.rs). A request (any `Request`, not
  only this one) is dropped when no exploring pass ended in the last 1000 ms (a fight, a modal window such as the
  review screen or the map) and when the pass it would follow took longer than that (a modal window ran inside
  it), so a click made in a window does not fire after it closes. 250 ms was tried first: a pass with a turn in it
  lasts its animation (~0.3 s with a turn key held), so clicks made while turning were lost.
- **poll:** reads the records into a fixed `Snap` (8 rows: names as 16 bytes, bars, up to 6 conditions; no
  allocation) and compares; a repaint only on change.

## Info panel (`src/panels/info.rs`, s62)

- **Description:** while the info mod shows its panel (review screen fields, items, ...), the same title and
  paragraphs (`grim_mod_info::overlay::shown_id()`: a number that changes with the shown panel, 0 when none or
  expired; `shown()`: a copy, taken only when the number changed). The accent and note paragraphs keep their
  colours. Info itself still draws its panel in the picture as before.
- **Otherwise the Quest Notes for the area:** title "NOTES: <area name>", the area's Locations entries one after
  another, word-wrapped. The window thread scans the journal (2000 × 5 bytes) each poll into a fixed list; when it
  changes, the game thread looks up the missing texts after the next exploring passes (two a pass; cached by id
  for the session, area names by area); a lookup took 0.1–0.8 ms on the rig (ids 50 and 9900–9911). Until then
  the entry shows "...", as on the fight spot's orders screen, where no exploring pass had run since the start
  `[?]` (not traced why; once exploring resumes the passes fetch it). Blank lines separate the notes. "No Quest Notes for this area." when the area has none.
- **Wheel:** 3 lines a notch when the text is longer than the panel; its bottom line then holds the hint "more
  below (wheel)" or, at the end, "top above (wheel)". A new text starts at the top. Rig: 13 notes poked into the
  scratch game's journal (ids 9900–9911, owner 1), wheel down to the end and back up, both ends drawn right.
- **Empty strings and Wine:** `DrawTextW` with an empty string (single line, end ellipsis) faulted inside user32;
  the game's exception filter then re-entered the window procedure, which waited on side-panels' own state lock:
  the panels froze and the bars stopped taking the mouse (winedbg backtrace, s62). `draw.rs` now skips empty
  texts.

## Measured (s62, rig 3440×1440, one panel configured per run, `stats = true`)

- Party alone: 15 repaints (hover moving across the rows) in 10 s: paint 53 ms, put 44 ms, so about 3.5 ms paint
  and 3 ms put a repaint, slowest flush 14.8 ms; walking 20 s: no repaint (nothing changed).
- Info alone: walking 20 s: no repaint; review screen, pointer moving over fields: 28 repaints in 10 s, paint 72 ms,
  put 55 ms (about 2.5 + 2 ms), slowest flush 7.6 ms.
- Checked: a row click opens that character's review screen (Agatha, Galen) and Escape closes it as usual, also
  with a turn key held; a click while the review screen is up does nothing after it closes (Escape 1.5 s later);
  a click on the fight spot's orders screen does nothing during the fight (what happens once that fight ends
  `[?]`: not played out; the freshness rule drops it unless the fight ended within 1 s). Values poked into the scratch game (Agatha Sleep 30, Poison 12; Tryst's alive bit cleared;
  Zoltan pool) showed in the panel within a poll, and the review screen's condition bars agreed. The `levelup`
  spot: Zoltan's new maxima (HP 21/28, VI 49/98, MA 7/21) live, and "LEVEL UP" with BONUS 6, pools 1/5/18,
  spells to scribe 3. Only seen inside the level-up screen; whether points left unspent survive it (marker still
  lit afterwards) `[?]`.

## Quick-use bar (`src/quick/`, `src/panels/quick.rs`; s102, PLAN 2.101)

- **What it lists:** the party's items whose category (character `tabs::category_of`, PLAN 2.93) is Potions,
  Scrolls (spell tomes too) or Food, from the 100 slots and the inventory pages (2.94: the container list's records
  with flags bits 28..31, character `pages::items`). One cell per (item id, identified bit 25) with the quantities
  summed; junk-marked copies (bit 26, 2.97) are left out, locked ones (bit 27, 2.98) stay (LOCK guards sort, sell and
  drop only). Order: pinned ids first (newest pin first), then potions, scrolls, food, each by the info mod's name.
- **Built on the game thread** after each exploring pass (`live::on_pass`), only when a fingerprint of the slots and
  page records (id, charges, quantity, flags), the pins or the adventure changed; definitions
  (`api::definition_bytes`), the info title and text (`snap::read::item` on a copy with the page bits cleared, then
  `items::describe`), and the picture (loader 0x4195C0, set 6, entry = definition +0x6D) are cached per id. Published
  as a snapshot; the window thread only reads it. So a change made on the character screen shows at the first pass
  after it closes (rig: a count changed with the screen open showed when it closed).
- **Use:** a left click chooses a cell (gold frame; the message box asks "<NAME>: WHO USES IT?"); then a click on a
  character panel in the picture (fit-screen gives side-panels those points only while a choice waits: `owns`), or
  on a row of the party panel, queues `Request::Use`, run after the next pass with no lock of ours held. The game
  thread checks the screen (in play, party +0x4C10 = 0, panel mode 0x6C4EF8 not 2, nothing on the pointer at screen
  +0x28: else "PUT DOWN THE ITEM ON THE POINTER FIRST."), maps panel i to its record ([S+0x178+4i]+0xC1, again on
  the game thread), picks the copy (page 1 before the pages, then the smallest stack) and calls quick-equip
  `api::item_act(.., ItemAct::Use, ..)`, the path of 2.88: the item on the pointer, the USE handler 0x5925E0, the
  rest put back. A page item is brought to page 1 first (`pages::bring`); with page 1 full the item that made room
  is exchanged back afterwards (`pages::exchange`), so page 1 ends as it was (rig: slot dump identical before and
  after, both for a potion left with charges and for berries used up); with room on page 1 what is left of the item
  is sent back to its page place (`pages::send`). Right click (anywhere the bar takes the mouse; it pins only while
  nothing is chosen), a second click on the cell, 20 s without a choice, a fight or a new adventure drop the choice;
  a click elsewhere in the picture goes to the game. Portrait clicks are taken only while the exploring screen is
  what is shown (the strip's test below): with the character screen open a click there is the screen's (rig). A use
  or a choice made while the game is busy (a use's messages, about a second) is refused by the request queue; a
  refused use keeps the choice, so a second click works (rig: two potions in a row, the second on the next click).
- **What the game does with it** (rig s102, Quick Start): Cure Lt. Wounds / Cure Heavy Wounds: "FLINT DRINKS ..",
  "FLINT IS HEALED!", HP 3/8 → 8/8; the last one of a stack leaves the bar. Magic Missile out of combat: "ZOLTAN
  INCANTS "MAGIC MISSILE"", "NOTHING HAPPENS", the scroll kept. Identify: "ZOLTAN INCANTS "IDENTIFY"", the scroll
  used, and the party-effect icon (a magnifier) shows at the view's lower right: Identify is a party-effect spell
  (guide reference spells.md: target "party effect"), not a target prompt; nothing is left on the pointer (screen
  +0x28 read 0 after it) and an unidentified potion stayed as it was. Every message and refusal is the game's own.
  As with 2.88's USE, the place's item events run first (0x58F4A0): facing an object that takes the item, the place
  takes it, as the game's own USE does there.
- **Fights:** the panel keeps the last list, dimmed, and takes no clicks; the strip is hidden (in a fight the game
  puts BATTLE / REVIEW / ENDGAME where the strip sits). USE in a fight stays the game's order on its orders screen.
- **Hover:** the info mod's item text (`overlay::show`, renewed each frame while the pointer rests on a cell): in the
  picture beside the bar's edge or the pointer, and in the info panel when one is shown.
- **Pins:** a right click on a cell pins its id to the front or unpins it; kept in `mods\quick-bar.txt` (an id and
  the name per line, `#` comments), written at each change, read at start. Not in grimoire-mods.toml: the manager
  owns that file.
- **Where:** setting `quick_bar` ("right" default, "left", "off"): the panel goes at the foot of that bar (unless
  `quick` is named in `left` / `right`), a fixed height of two rows of cells (`slots::quick_height`: 35 + 2 × 50 game
  pixels at the picture's scale), the other panels share the rest; the wheel scrolls rows. 3440×1440: 9 cells a row;
  1920×1080: 3 a row. Right by default because the bar's hover text then lands in the info panel just above it, and
  the party panel (left) is already tight at 1920×1080.
- **4:3 strip** (no bar of 200 px or more, `quick.rs` not placed): game rectangle (318, 552, 388, 58) over the
  Grimoire title between the moon and the dice buttons, the only part of the exploring screen that is picture only;
  nine 38×50 cells and page arrows; wheel scrolls. Drawn onto a copy of each frame in a `SetDIBitsToDevice` detour
  (side-panels is listed after character and info, so it composes first and their screens and text land over it),
  the stone wall darkened, cells and text mapped to the frame's palette, the item pictures in their own indices.
  Shown only while a pass ended in the last second, no sub-screen, no fight, the character screen closed, and the
  frame's band shows the title: the first frame whose band hashes to the title's (`TITLE_HASH`, FNV-1a of the
  indices; the same outdoors in Quick Start's meadow and indoors in the Tabernacle of Music) gives the reference,
  then each frame is compared pixel by pixel, the game's pointer (which the frame carries) left out. A window over
  the band (the GAME MENU's foot) hides it (rig). While the game shows a use's messages the pass runs long and the
  strip is away for about a second. The title is static (four grabs a second apart, identical). A real fight (fight
  spot, 1680×1050): panel mode 0x6C4EF8 = 2 on the orders screen and after rounds, the strip gone and the game's
  BATTLE / REVIEW / ENDGAME in its place; the 1920×1080 panel dimmed (mode poked to 2 with a list built).
