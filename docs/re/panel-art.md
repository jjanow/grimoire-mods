# Window borders: the gold chain, the gems and the dragons (s101, PLAN 2.105)

Where the gold chain border of the Inventory Workshop, the message box and the equipment screen comes from, and
the dragon ornaments beside the equipment screen; how the game composes a bordered window; the DMI picture format
(decoded on the way, it turned out not to hold these pieces). Static RE on build 3.0.0.0-R, checked against the running game on the rig
(display :122, 1024×768, explore spot, s101). No pixels of the game are kept here.

## Where the pieces are

- **Not the PAN\*.DMI files.** The backlog guessed them; they are the 3D view's wall faces and fittings (brick
  and stone walls front and side, doors, grates, chests, ladders, wall masks; decoded and looked at), type `VBM`,
  code number 2: `blocks.cpp` 0x48F900 loads type 2 for wall kinds 0..3, 0x520F20 loads them as 64×64 blocks.
  Format below.
- **The chain is a widget set.** The pack's `WID` entries `GUIWAD1.DAT` .. `GUIWAD5.DAT` (type code 0x29) are five
  window kits of 22 pictures each, in the pack's plain picture format back to back (word width, word height, 5
  bytes, then width × height palette indices, bottom row first, index 0 clear). `GUIWAD5` is the gold one:
  - piece 1: the fill drawn under the window (128×128, the cracked earth; the same bytes as GUIWAD2's piece 1,
    side-panels' earth; pieces 0, 3 and 4 are GUIWAD2's too);
  - piece 11: the horizontal chain (128×16; a red gem at columns 106..115);
  - piece 12: the vertical chain (16×128; the red gem at rows 59..68);
  - piece 13: the corner, a green gem in a gold square (18×18);
  - (also: gold bars with a green gem 128×24 / 24×128, four gold corner bosses with blue stones 32×32, a 64×32
    piece, 20×20 buttons; not used by these borders).
  Every set has pieces 11/12/13 at 128×16 / 16×128 / 18×18 (GUIWAD2: rune stones and a skull corner).
  Found by matching the rig's 1024×768 screenshot against the pack (colours exact with 6-bit palette values
  scaled `(v·255 + 31) / 63`; rows across the message box's left chain match GUIWAD5 piece 12) and confirmed in
  memory: the set the running game had loaded (pointer 0x6C3394) is byte for byte `GUIWAD5.DAT`.
- **The dragons** are `VPTRIM.BMP` (type `TRM`, with the BOAT pictures; 580×450, index 0 clear): the trim round
  the 540×450 3D view: a dragon twined round a skeleton down each side (opaque over columns 0..35 and 544..579, so the strips reach 16 pixels into the view), dark stone along
  the top and bottom, a gold demon head at the top centre and a small gem at the bottom centre. The equipment
  screen is drawn inside the view, so the trim stays round it and the window covers the strips' inner 16
  columns: 20 columns of dragon show left and right, the window's chain inside.
  The workshop is larger than the view and covers the trim: chain only.

## Which set the game uses

- 0x4C8140(index) (cdecl) loads `WID` entry `index` (0x41DC70(0x29, index) its size, 0x4C8970 the copy) into a
  block kept at 0x6C3394, then 0x4C7F40 walks it and stores each picture's address in the table 0x6C3320 (22
  entries). Every bordered window takes its pieces from that table by number.
- Called from 0x4C1000 (with a dword it is given; it also sets 0x400×0x300; its caller not traced) and from
  0x499330 (apparently an options screen's apply `[?]`, not traced) with its config's dword +0x20. That dword is `game.cfg`'s dword at offset
  0x20, the set number from 0: 4 (`GUIWAD5`) in the rig's copy and the user's install. Checked on the rig: with
  it set to 1 the running game loaded `GUIWAD2` (the block at 0x6C3394 equal to the pack's entry) and the message
  box wore set 2's rune stones and skull corners; back to 4, the chain. Which option row changes it `[?]` (no
  MASTER.TXT option text names a window style; side-panels.md "Which set"). 0x4C7FB0 ("Could not locate custom
  widget set!") would load a set from a named file; nothing calls it.

## How a window is bordered

- **Spec.** A window's border is ten dwords; the default (0x4A6F00, misnamed `CMFCScanliner::empty` by Ghidra):
  fill 1, vertical edge 12, horizontal edge 11, five corner pieces 13 (top-left, top-right, bottom-left,
  bottom-right, top centre), inset 4, 20. `FBitmapGroup` (constructor 0x4AA750, the workshop's main window
  0x61F760 builds one with the default spec) copies it to +0xAD..+0xD1 and sets its client margins from the
  pieces (horizontal edge's height, vertical edge's width, plus the inset). `TEXTWIN` (constructor 0x60FFC0, the
  message box) uses the same default and adds `GUI000.BMP` (36×18, the gold demon head) as its top-centre piece.
- **Paint** (`FBitmapGroup` 0x4AA8D0 → 0x4E36F0(pieces[8], left, top, right, bottom, inset, fill flag)), in order:
  1. pieces[0] (the earth) tiled over the whole rectangle (0x4E3640); then the rectangle shrinks by `inset` (4).
  2. top edge: the horizontal chain tiled along (left, top) .. (right, top + 16) (0x4E2FB0 mode 3, repeated from
     the left end); bottom edge: the same along the last 16 rows; left and right edges: the vertical chain tiled
     down the first and last 16 columns, from the top.
  3. the corners blitted over the ends (0x4E17B0): top-left at (left, top), top-right at (right − 18 + 1, top),
     bottom-left at (left, bottom − 18 + 1), bottom-right at both.
  4. the top-centre piece, if any, centred on the top edge (x = centre − width / 2, y = top): a gem for
     `FBitmapGroup`, the demon head for `TEXTWIN`.
  Checked against the rig's 1024×768 shots by matching each piece's pixels: the workshop's window is (222, 9) ..
  (801, 756) (580 wide, 0x244 in 0x597210): the earth tiled from (222, 9), corners at (226, 13), (781, 13),
  (226, 736), (781, 736), the top gem at (503, 13), horizontal chain pieces at x = 226 + 128k, vertical ones at
  y = 13 + 128k. The equipment screen's window is the 540×450 view itself, (242, 9) .. (781, 458), with the
  trim at (222, 9) round it. So an edge's gems fall every 128 pixels from its start and a length that is not a
  multiple of 128 ends in a cut link under the corner piece. The tiling routine 0x4E2FB0 itself was not read.

## The DMI format (`VBM` type: PAN001..PAN229, PITFRONT; also MGX/SGX spell effects)

Column-major, run-length coded, for the 3D view, which draws walls column by column (maze-view.md):

- Header 9 bytes: word frame width, word frame height (the size the picture is placed in `[?]`: often a few
  pixels off the stored size), word stored width W (the number of columns), word stored height H, byte 1.
- Then W dwords: each column's offset from the entry's start; then the columns.
- A column is a run of codes until the next column's offset, covering exactly H rows from the top. The low
  nibble of a code is its kind, the next byte a count n: 5 skip n rows (clear); 1 and 3 repeat the next byte n
  times; 2, 4, 7 and 8 copy the next n bytes. The high nibble (0x10, 0x20 on kinds 7 and 8) and kinds 3 / 4
  against 1 / 2 likely pick a blend (LUCENT.DAT / SHADE.DAT tables) `[?]`. How the 3D view uses these pictures:
  maze-view.md.
  All 239 424 columns of the pack's DMI entries decode to exactly H rows with this rule.

## The map icons: MAPPAK.DAT and MCGPAK.DAT

Both are `DAT` entries (type code 4) with fixed-size records, each a 9-byte header (word width 16, word height 16, ..., byte +8 =
bits a pixel flag), then the pixels, bottom row first:

- **MAPPAK.DAT** (entry 3, records of 0x29 bytes, 85 icons, loader 0x5337F0): one bit a pixel, two bytes a row, high bit leftmost, drawn as a
  mask in one colour (0x4E1D10). The map screen's walls and markers.
- **MCGPAK.DAT** (entry 2, records of 0x109 bytes, 60 pictures, loader 0x4B4BC0): 256 palette indices, 0 clear, drawn by 0x4E17B0. 7..10 the
  party's arrow N, E, S, W; 0xB..0xE route steps, 0xF the route's end, 0x11 breadcrumbs and footnotes, 0x2C + i the SET PATH
  waypoints, 0x37 a safe haven.

## Use in the character screen (2.105)

`grim-art`'s `chain::chain()` reads, once, the set the player's game uses (`GUIWAD<n>.DAT`, n = 1 + `game.cfg`
dword +0x20; set 5 when the file is missing or the value out of range) and `VPTRIM.BMP` from the player's pack,
pieces checked by shape (long horizontal edge, long vertical edge as thick, square corner; the trim 580×450),
and cuts the trim's two dragon strips (the 20 columns each side of the view). `window::chain_frame` composes a
border as 0x4E36F0 does (edges repeated from the start, corners over the ends, the corner piece centred on the
top), `window::dragons` draws the strips scaled together to a height.

The character screen (`mods/character/src/look.rs`) borders the whole page (in by the game's inset) and every
panel this way, with the gem at the top centre as the workshop's window has it, and puts the dragons inside the
equipment page's figure panel along its sides, over the height of the places (`Canvas::ornament`, called by
`ui.rs`). The chain is drawn at half the game's size: the screen's layout keeps 12-pixel margins and starts text
8 pixels inside a panel, where the game's 16-pixel chain would cover it. The ground stays side-panels' earth
(the same picture as sets 2 and 5's fill). Without the set or the pack: GUI064 / GUI068 as in s100; without the
trim: no dragons.
