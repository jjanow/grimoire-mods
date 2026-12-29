# The 3D view: how the map becomes walls on screen

How the first-person view picks and draws walls, doors and objects from the map. Read in the code of the current build
(Grimoire.exe 3.0.0.0, image base 0x400000) and compared with the shipped `GLOBAL.MAP`; **nothing here was compared
with the screen**. The source file is `maze.cpp` by the assert in 0x539AA0. The view is 540 × 450 pixels.
The picture format is in [panel-art.md](panel-art.md) (DMI), the map's other fields in [crashes.md](crashes.md) and
[guide-world.md](guide-world.md).

## The path

| Routine | What it does |
| --- | --- |
| 0x539030 | sets the picture buffer (view +0x19F3), then calls 0x538EF0 |
| 0x538EF0 | one frame: animation step, floors and ceilings, walls, rain |
| 0x5386A0 | floors and ceilings, its own walk over the cells (the rain crash in crashes.md is this one) |
| 0x537FB0 | walls and objects: the recursive walk |
| 0x539AA0 | one boundary between two cells: which picture, what is behind |
| 0x539DE0 | projects it (0x536570) and picks the drawing routine |
| 0x53A120 / 0x53A400 | a wall seen from the front (plain / rippled) |
| 0x53A6E0 / 0x53AB30 | a side wall left / right of the line of sight |
| 0x539FC0 → 0x5396E0 | the object of a cell |
| 0x53AF80 → 0x4A34D0 | one screen column: clip, then the run-length decoder and scaler |
| 0x48F900 | loads the picture |

0x4E17B0 and the 0x6269B0 family draw flat pictures (interface art, map icons). None of the calls to 0x4E17B0 is in the
wall code. 0x520F20, which also loads these pictures, belongs to `Mapedit.cpp` (the map editor).

If the party's cell has a special whose flags have bit 1, the frame is only cleared to colour 0 (0x494DC0).

## Coordinates

The walk works in side (negative = left) and depth (0 = the party's cell). With facing f (0 N, 1 E, 2 S, 3 W), from the
tables at 0x68B5E0..0x68B61F:

- x = party x + side × {1, 0, −1, 0}[f] + depth × {0, 1, 0, −1}[f] (0x535580)
- y = party y + side × {0, 1, 0, −1}[f] + depth × {−1, 0, 1, 0}[f] (0x5355C0)

A cell's side is read by relative direction r (0 ahead, 1 right, 2 back, 3 left): cell byte (r + f) & 3 (0x535190).
Cells outside 180 × 180 read as 0. Cell bytes used here (12 bytes a cell from map +0x3F9C): +0..+3 the sides N E S W,
+4 the object, +5 the floor, +6 the ceiling, +0xB the special.

## The picture definitions

12 bytes each at map +0x279C, index = the value in the cell. Fields the view reads:

| Offset | Meaning |
| --- | --- |
| +0 | flags: bit 2 (0x04, doors) and bit 6 (0x40): the walk goes on behind it (0x494BE0), "drawn through" below; bit 5 (0x20) raised, by +6; bit 6 also ripples |
| +3 | picture number: the wall from the front; the object's picture |
| +4 | picture number: the wall from the side. For an object, non-zero = hangs from the ceiling instead of standing on the floor |
| +5 | object: how many facings its pictures have (1, 2 or 4) |
| +6 | how far a raised picture is slid up, in % of its height |
| +7, +8 | animation: the definition that follows, and how many steps of 125 ms this one lasts (0 = still) |
| +0xA | the map screen's icon |

- **Picture number n is `PANnnn.DMI`** (type code 2, `VBM`; `PITFRONT.DMI` is entry 0, PAN001 the next). The numbering
  follows from the order of the entries; the loader's index base was not traced `[?]`. The highest number a side uses is 226.
- **Animation** (0x494990) doesn't touch the map: it keeps a table "definition → definition shown now", and every picture
  number is read through it. Example: 84 → 85 → 86 → 84, 8 steps each.
- **Raised** (0x494C80, 0x53AF80): the top +6 % of the picture is skipped and the rest starts at the usual top, so the
  picture slides up and leaves a gap below. The shipped map has one such definition on a side (24, with +6 = 0).
- **Rippled** (bit 6, when view +0x11A4 is set): each column is shrunk by a 32-step table at 0x68B648, and the blend modes
  are switched for the call (0x4A3100 `[?]`). Definitions 38 and 110 in the shipped map.

## One boundary (0x539AA0)

A boundary has two sides: the near cell's own side and the far cell's side facing it. Both are read.

1. Both 0: nothing there, the walk goes on into the far cell.
2. Otherwise the near side is the wall. **If the near side is 0, the far side is used in its place**, so a wall set in only one
   of the two cells is seen from both.
3. The picture: definition **+3 for a wall ahead**. For a side wall, **+4 when the far cell's side offset is −1, 0 or 1** (the
   walls right beside the line of sight), else +3 again, squeezed to the narrow shape it has there. A side wall with +4 = 0 is
   not drawn close by; every side definition in the shipped map has a +4.
4. If the near side is drawn through (flag 0x04, or 0x40 with ripples on), what is behind is drawn first: the far cell by the same walk (only if the far
   side is empty or drawn through too), then the far side's picture, then the near one on top. Whether any of it shows depends on
   the clear pixels of the near picture (not checked; most doors may well be solid).

One-sided boundaries are normal: of the shipped map's east/west boundaries with a wall, 8 853 have it on one side only and
4 584 on both.

**Example:** (73, 6) has definition 43 on its west side, (72, 6) has 0 on its east side. Definition 43 is
`04 00 00 25 26 00 00 00 00 00 0C 00`: a door, drawn through; front picture 37 (PAN037, 243 × 217), side picture 38 (PAN038, 90 × 371). It is
seen from both cells.

## The walk and the drawing order (0x537FB0)

Arguments: side, depth, left and right screen limits, and the direction it came from. It starts with (0, 0, 0, 540, 0)
and stops at depth 13. For each cell, in this order:

1. ahead: the boundary to (side, depth + 1), then the cell's object;
2. left, unless it came from the left: the boundary to (side − 1, depth), then the object;
3. right, unless it came from the right: the boundary to (side + 1, depth), then the object;
4. in the party's own cell, the object once more over the full width.

Each step narrows the screen limits to the boundary's edges (0x5392E0 left, 0x539370 right) and is skipped when nothing is left, so there is
no depth buffer: far things are drawn first, near ones over them, each inside its limits. An object is clipped to the
limits of the opening just handled, which is why it is drawn up to three times.

## Objects (0x539FC0)

The definition's +5 gives the facings. With 2, the next definition is used when the party faces east or west; with 4, facing
is added to the definition's number. Counts in the shipped map: 1 640 cells with one facing, 356 with two, 165 with four. The object stands on
the floor line, or hangs from the ceiling line when +4 is set.

## Columns

- A DMI picture is stored by columns: column c starts at the dword at entry +9 + 4·c (0x490240). For screen column i of a wall w
  pixels wide, c = picture width × i / w: linear on the screen, with no perspective correction inside one wall.
- The scale down a column is 16.16 fixed point, picture height × 65536 / screen height.
- **Margins:** a table at view +0x11EB, 256 records of 8 bytes, one per picture number. It is `PANOFFS.DAT` (type 4 `DAT`, entry 1, 2 048
  bytes), copied in whole by the view's set-up (0x535F9E..0x535FB9). Found by Paul (GitHub `gith-pb1981`), checked here in the exe and
  the pack. In the unit of the picture's own pixels:

  | Bytes | Front wall (0x53A120, 0x53A400) | Side wall (0x53A6E0, 0x53AB30) | Object (0x5396E0), all signed |
  | --- | --- | --- | --- |
  | +0, +1 | rows of the picture above and below the wall's edges: the wall covers picture height − (+0) − (+1) | one end's pair | added to the picture's width, height |
  | +2, +3 | not read | the other end's pair | shift right, shift up or down (added to the base line's row) |
  | +4..+7 | not read | not read | not read |

  The two side-wall routines read the pairs in opposite order, so one record serves both sides. +4..+7 are non-zero in about 18 records
  (PAN037 has 0xB6 at +7); no instruction in the exe reads them at a fixed offset, so they look like leftovers `[?]`. An object's four
  values are scaled by the cell's size on screen over view +0x116C.
- The buffer is 540 bytes a row, bottom row first: screen row y is at (449 − y) × 540.

## Light

A cell's special with flag bit 7 carries a light level instead of a destination: its +6 (0x5354B0). 0x536970 turns
values from 0x20 up into a flickering pattern (seven of them, tables at 0x6B5350). The result goes to view +0x19EC before each picture. Which
way the scale runs, and the shading tables it selects, were not traced `[?]`. In the shipped map 587 cells have a special with
bit 7 and no destination: level 15 on 417, 4 on 86, 27 on 43, 33 on 24, 32 on 12, 22 on 5.

## Illusory walls

- A side whose definition has flag bit 6 (0x40): definition 38, on 117 sides of the shipped map (110 has the flag too, on no side).
- The view's +0x11A4 makes them see-through ("Rippled" above). Its only writer besides the set-up is 0x5B43B0, called at 0x59B563 at the
  end of the effect icons' pass 0x59B160 with "True Seeing is running". Its only readers are 0x539BFC (near side) and
  0x539C33 (far side) in 0x539AA0.
- 0x58A070 lays the clickable spots of the cell and of the side ahead. A side needs its own map record for one; of the illusory
  walls only (67, 29) north has it. Under True Seeing (0x58A358) that spot is left out.
- The Tomb of Saint George has none: its sides are walls, doors and gates.
- Seen on the rig (s129) at (67, 29) north, (13, 59) east and (3, 51) west.

## Not traced

- The floor and ceiling drawing itself (0x53B0D0) and the sides of pits (0x538C50).
- The sky (0x536FE0, called first in a frame, is empty in this build), the projection's constants (0x536770, 0x5391C0),
  and how monsters are laid over the view (0x41CE60).
