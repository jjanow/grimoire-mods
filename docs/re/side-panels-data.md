# Side panels: where their data lives (s58, PLAN 2.46)

Static analysis (Ghidra, a project of Grimoire.exe 3.0.0.0, reference.md section 0) for the panels drawn in the
black bars beside the scaled picture: party summary, mini-map, message log, area notes. **Nothing here was run
on the rig** unless a section says "Checked" with a session. Two objects carry everything:

- **Game block** `G = [0x6C34B0]`: 0xEFB5 bytes, allocated and zeroed once at start-up (0x4CA380, the only write
  to 0x6C34B0), never freed or moved. Party records, bitsets, play mode, footnotes, journal. A save load
  rewrites its contents in place `[?]` (not traced), the pointer stays.
- **Exploring screen** `S` (the `this` of 0x5A3900 and of the panel dispatcher; 0x509 bytes, heap): made by
  gameapp.cpp's 0x4CC060 per adventure (new game, Quick Start, load), run by the adventure loop 0x5A4140, then
  **deleted** (0x4CD9B0(1)) when that loop returns. No global holds it. Widgets, the map data, the message area.

Thread rule for every section: the game thread writes all of this with no locks. A window-thread reader may
read plain fields of `G` at any time (values can be mid-update; a short read of a two-byte field can tear
only across a cache line), but must not follow `S` or anything hanging off it unless the game thread has
published `S` and not yet withdrawn it (Q1). Calls into the game (text lookups, getters that build `GString`s)
belong on the game thread only; cache their results there.

## 1. In play or not, and which screen

- **The adventure loop 0x5A4140** (fastcall `S`): sets `S+0x2E2 = 1`, runs 0x5A3E70 (game start), then loops
  while `+0x2E2 != 0`, calling the pass dispatcher 0x5A3890 while `+0x2E2 == 1` and the clock 0x5A0E20 / party
  check 0x5A1070 between passes; on exit 0x59AC60, then the caller deletes `S`. Prologue
  `55 8B EC 51 C7 45 FC CC CC CC CC` (4 + 7 bytes, so a 5-byte jump needs 11 copied bytes).
- `S+0x2E2` is only ever written 0 or 1 (byte stores at 0x56B289 init, 0x5A4159 loop start = 1, and = 0 at
  0x583213 scene script 0x57C620, 0x58AF58 teleport 0x58AF30, 0x58E73F/0x58E75A two game-menu entries
  (0x58E6C0 cases 0x48 SAVE & QUIT and 0x49 QUIT W/O SAVE when their routine succeeds: the save, or the "exit game?" question answered yes; escape-back.md), 0x5A1191/0x5A125F/
  0x5A12B0 the per-pass party check 0x5A1070, 0x5A1A27 in 0x5A19E0, 0x5C56C5 a lost fight in 0x5C4FF0). Intro, main menu, creation and loading run outside 0x5A4140,
  so `S` does not exist then.
- **Recommended test:** a detour on 0x5A4140 publishes `S` on entry and clears it before returning (game
  thread); the panel thread treats "published and `byte S+0x2E2 == 1`" as in play. The existing explore-pass
  hooks (info, notebook: 0x5A3900, which runs only while `+0x2E2 == 1`) can publish `S` too, but only the
  0x5A4140 exit knows when it dies.
- **Play mode** `short G+0x4C10` (also mirrored to the panels' mode 0x6C4EF8 by 0x5B2F60). Set by 0x56BA70(m)
  (pushes the old one; 0x56BB00 pops). Callers and values: **0** exploring; **1** equipment screen (0x5915A0);
  **2** combat (0x5C4FF0); **3** meeting (0x5DF470); **4** 0x5E1BB0, the second meeting kind (STEAL treats 3
  and 4 as meetings, skills.md) `[?]` which; **5** pick lock (0x591FA0).
- **Sub-state** `dword S+0x30E` (0x5A3890): 0 the exploring pass 0x5A3900; 1 path walking (0x5A2550, set by the
  map's EXIT & WALK, "PRESS ESCAPE TO HALT PATHWALKING"); 2 0x5A27F0 `[?]`.
- **Map, journal, game menu, workshop, review, rest:** modal loops run from inside a pass (their own pump
  calls), with no state variable of their own. 0x58CB80(1,0,1) / (0,0,1) around the icon actions only changes
  the six icon widgets' state. A panel that wants to know "a window is up" can note the time of the last
  0x5A3900 pass: while a modal loop runs, the pass is not re-entered. Combat runs inside the adventure loop
  (mode 2), so `S` stays valid through it.
- **Death / game over:** 0x5A1A40 (rpggame.cpp; picture `S+0x4CD`, music, then the end text through 0x570430
  and a wait) runs *before* `+0x2E2` is cleared at 0x5A1191 (party check) and 0x5C56C5 (lost fight), so the test
  above still says "in play" during the defeat screen. If the panels must hide there, a detour on 0x5A1A40 can
  set a "game over" flag (cleared on the next 0x5A4140 entry).
- **After the loop:** 0x4CC060 deletes `S` and calls 0x5F54C0, which zeroes all of `G` (0xEFB5 bytes; also run
  once at start-up). So outside play every record's flags `G+0x18` are 0, and "any record with +0x18 bit 1"
  is a hook-free in-play test for `G`-only panels `[?]` from the moment a party exists in creation / loading
  until the loop starts (not traced where those fill `G`).

## 2. Party summary

- **Records:** `G + i × 0x43C`, i = 0..7 (record order is not screen order: action-icon.md). Flags dword +0x18:
  bit 1 slot holds a character, bit 0 alive (death clears it, 0x5F2370); +0x3F7 the number of a joined NPC
  (0 = own character). Party count: 0x5F5290 `[?]` (used by the review screen's next/previous).
- **Rig-checked (s62):** name +4, flags +0x18 (bits 0, 1), conditions 1..4 current/maximum, condition slots
  5..30 (Quick Start at rest: every current 0, maxima 100 except 23 Blink 24), Sleep and Poison values matching
  the review screen's condition bars, and the unspent-points fields (levelup spot: BONUS +0x414 = 6, pools
  +0x418/+0x41A/+0x41C = 1/5/18, spells to scribe +0x3F8 = 3 once the level-up screen hands them out; 0 before).
  `[S+0x178+4i]` → `[P+0xC1]` read on the rig gives records 0..7 in order in Quick Start (so it does not tell
  screen order from record order there); `+0xC1` is right: a click opens the review screen of the record it
  names through 0x597840 (side-panels.md, party panel).
- **Name:** +4, a NUL-terminated single-byte string (0x5939E0 hands record+4 to the `GString` assign 0x4FA4E0)
  `[?]` its maximum length; cap the read at 16.
- **Hit points, Spirit, Vitality, Magic:** conditions 1..4, slot `+0x40 + 0xB·n`: current signed short +0
  (+0x4B, +0x56, +0x61, +0x6C), maximum short +4 (+0x4F, +0x5A, +0x65, +0x70). The getter 0x5EFFF0(n) reads
  the current word (combat.md's table); 0x5F1480(n), the maximum getter info uses, reads `+0x44 + 0xB·n` (s62,
  opened). Plain reads are fine off-thread. Spirit reads 100/100 for every Quick Start character.
- **Conditions:** n = 5..30, same slot layout; +6 step delay, +7 countdown. A value counts down by
  max(10 %, 2) every (delay + 1) clock passes (combat.md "Over time"), so there is **no "time left" field**:
  the review bars (0x4972B0, conditions 7..22 and 26) show value ÷ maximum × 117 px. A panel can show the
  value (strength) and, if wanted, an estimate from delay/countdown, marked as an estimate. The panel icon
  picks the highest-priority active one (table 0x68B7B0 icon, 0x68B830 priority; explore-screen.md e6).
  Level +0x80 = encumbrance band 0..3. Dead: +0x18 bit 0 clear; days dead +0x30.
- **Unspent points ("level-up ready"):** 0x5F4D90 (thiscall record; three out-pointers) is 1 when skill
  pools (+0x418 + 0x41A + 0x41C shorts, 0x5F4D50), BONUS +0x414 or spells to scribe +0x3F8 are above 0. Levels
  themselves are gained by 0x589C10 → 0x588920 when +0x404 ≥ +0x408 (character.md); when 0x589C10 runs
  (after each fight, at once) `[?]` callers not traced, so whether a "ready to level" moment exists is open.
- **Opening the review screen for character k:** the panel dispatcher 0x597840 (thiscall `S`, k, event;
  `ret 8`), event 0 = portrait → 0x5939E0(k) **only when `G+0x4C10 == 0`**; it is reached only from passes
  that poll the panels (0x5A3900 and the six screens action-icon.md lists), i.e. not from inside a modal
  window, not while path walking, not in combat (mode 2: the portrait click is ignored). 0x5939E0 itself
  checks nothing else (dead or NPC characters open too).
  - **Safest for a mod:** call 0x597840(S, k, 0) on the game thread right after the exploring pass (as
    key-map's action keys call 0x594370), when mode is 0 and record k's +0x18 bit 1 is set. It brings the
    game's own checks along and needs no mouse state.
  - **Click injection** (if preferred): the panel hit test needs a left press and release on the portrait
    widget (0x428170: event 0x6C3420 = 1 and 0x6C3424 = the widget's id +0x18), one message per pump pass.
    The window procedure posts mouse messages to the game thread id at **0x6B520C** with lParam unchanged;
    posting there directly takes game pixels (fit-screen's coordinate mapping, if any, is skipped) `[?]`
    check against fit-screen's hooks.
  - **Portrait position:** read it live: panel `P = [S + 0x178 + 4i]`, portrait widget `[P + 0xD1]` (=
    `[P+0x95]`), rectangle +0x1C x, +0x20 y, +0x24 width, +0x28 height in game pixels (info's hit tests use
    these). The character a panel shows is its record pointer `[P+0xC1]` (index = (rec − G) / 0x43C); look the
    panel up by that rather than assuming i = k (action-icon.md saw records out of screen order; marching-order
    swaps through the name plate, e10 → 0x594B80, `[?]` whether they move panels or swap +0xC1).
  - **Static layout:** the screen build 0x58BD90 makes eight panels (0x5548E0, PCPLATE, 200 × 180) at (0, 0)
    with record i and column i & 1 (`P+0xC9`: 0 left, 1 right, mirrored inside), then places them with
    vtable +0x48 (even i) / +0x4C (odd i) and +0x5C(10, 4, i >> 1): row i/2 of four, 10 px apart `[?]` (the
    layout routines were not opened, so no absolute x, y here; the live rectangle has them). Portrait:
    78 × 80 at panel-relative (12, 12) in the left column, (114, 12) in the right.
  - **Combat:** the same panel objects are drawn `[?]` (combat's screen 0x5C5CE0 polls panels through the same
    dispatcher); the portrait does nothing in combat anyway.

## 3. Message log

- **Object:** `M = [S + 0x4FD]` (message pane, vtable; class `[?]` name). The same object serves exploring and
  combat (0x5C74F0 loads `[S+0x4FD]` before both calls below).
- **Nearly every text line goes through 0x6114C0** (thiscall M; `char* text, a, b, subst, c`): copies the text to a
  `GString`, if `subst` (byte) ≠ 0 replaces the `[..]` fields (0x611280: `[itm]`, `[num]`, `[sub]` …), lays it
  out at the pane width (0x427EF0(str, 0, width M+0xB1 rect, a, b, c)), and appends the result (0x612340).
  Callers: 0x6118B0 (thiscall M, same five arguments + redraw: 0x610CD0, 0x610D30, vtable +0x10; 266 call
  sites, the usual "show a message"), 0x611640 (long texts: up to 5 laid-out lines, each re-sent to
  0x6114C0), and 10 direct callers (0x570430, 0x5883A0 rest, 0x5BBCD0, 0x5BCAF0, 0x5BCCE0 ×2, 0x5C74F0 combat,
  0x5DFDE0, 0x5E0460 meetings). Fight messages come through 0x6118B0 too (callers include 0x5CCDF0, 0x5CF0F0
  and some twenty more functions in 0x5C0000..0x5E0000). The only other way into the store: 0x611490 appends
  an already laid-out block, called twice by 0x5C74F0 (the encounter's opening text). Arguments seen: a = 3 or 0x15 (a font id: 0x611640 builds font 0x15), b = 1,
  c = 0, 3, 0xD or −1 `[?]` (colour or style). Text is single-byte (Latin-1 style); no colour markup found in
  the strings, the colour comes from the arguments `[?]`.
- **Store:** 0x612340 appends to a ring (its object: +4 slot array, +8 capacity, +0xC head, +0x10 count; an
  entry is one laid-out block). When the ring is non-empty and holds more than 5, the oldest is dropped
  (0x612550) first, so about six blocks are kept. 0x610C90 (fastcall M) empties it (0x6120B0, pops all): "a new
  message". 0x6113B0 appends an empty block (a blank line). M+0x10E = "needs redraw".
- **Repeats:** the pane repaints from the ring, not through 0x6114C0, so a hook there sees each line once per
  call. The game itself does call it again for repeated events (the same refusal twice is two calls); a log
  should keep those, perhaps collapsed as "×2".
- **Best hook: 0x6114C0** (one entry for all lines, exploring and combat; the raw text pointer is argument 1),
  plus 0x611490 if the encounter's opening lines matter (their text is already laid out `[?]` block format).
  Compare `this` with `[S+0x4FD]`: other panes of the same class may use the routine. When `subst` is set the
  text still holds `[..]` fields at entry; 0x611280 (thiscall M, `GString*`) edits a `GString` in place, so the
  hook can build its own `GString` copy (0x4FA340 / 0x4FA4E0, freed with 0x412A40) and run 0x611280 on it.
  Also note 0x610C90 as a "new message" separator. The hook runs on the game thread:
  copy the string into the mod's own log under a lock; the window thread reads only that copy.
- **Checked (s62, log panel; static + rig).** Prologues and returns: 0x6114C0 `55 8B EC 6A FF 68 48 3B 67 00`
  … `ret 0x14` (subst read as `movzx byte [ebp+0x14]`); 0x611280 `55 8B EC 6A FF 68 F2 3A 67 00` … `ret 4`;
  0x611640 `55 8B EC 6A FF 68 8E 3B 67 00` … `ret 4` (not hooked: not seen on the rig); 0x610C90 `55 8B EC 51 C7 45 FC CC CC CC CC` … `ret`
  (fastcall M: sets M+0x10E, pops the ring). 0x611280 has 17 other callers (outside the pane); in 0x6114C0 it
  runs on the routine's own `GString` (vtable, +4 characters, +8 capacity, +0xC length) before the layout, so a
  post-hook there sees the substituted line. 0x611640 lays the text out at the pane width (0x619D20) and re-sends
  at most 5 lines to 0x6114C0 (font 0x15, b 1, subst 0, c −1), then 0x610F40(−1); lines past the fifth are
  not shown `[?]` (not traced where they go). Rig (Quick Start, rest, look, pick lock, a fight): every line came
  through 0x6114C0 with `this == [S+0x4FD]` — no other pane seen, exploring or in the fight (combat uses the
  same object, as the static note said); `[sub]` lines read right after substitution ("FLINT FINDS NOTHING
  ...", "AGATHA SMASHES QUARTERSTAFF", "?WORM? HIT!!"). The opening text and other long texts arrive already
  broken into pane-wide pieces, one 0x6114C0 call each, all in the same millisecond (0x570430 lays them out
  itself `[?]` which routine); fight lines come ~250 ms apart; 0x610C90 runs before each attacker's lines in a
  fight and between the opening's pages, not between "... RESTING ..." and "... AWAKE ...". The same refusal
  twice ("? NOTHING TO UNLOCK ?", P with no lock) is two calls, back to back. Arguments seen (a b c): opening
  text 0x15 1 0xD (subst set), quest note 9 1 0xD, encounter 6/0x15/0x16 with c −1, attack lines 1 1 0xD, hits
  1 1 0xC, body part 8 1 0xC, saves 7 1 0xF; a looks like a font or style id and c a colour `[?]`. 0x611490 (encounter opening block)
  is not hooked: the fight's "AN ENCOUNTER!", "?WORMS?" and "[ V E R S U S ]" lines came through 0x6114C0;
  what 0x611490 adds (the counts per side) is not in the log `[?]`.

## 4. Mini-map (F3, ORIENTEER)

- **Opening:** 0x58E360(area) (thiscall on `S`, one stack argument, `ret 4`; F3's call at 0x5A39B0 is
  `push 0; mov ecx, [ebp-4]` = S; rig s62: the map panel's click makes this call after the exploring pass and F3 opens) = 0x58CB80(1,0,1), 0x58E3B0(area), 0x58CB80(0,0,1). Callers: the icon (0x598BE0
  case 1) and F3 (0x5A3900 key 0x3D) with area 0 = the party's area; an item of type `<` (def +7 = 0x3C) with
  def +0x6E = an area, read or used (0x5903D0, 0x56E7B0); scripts (0x4D7890/0x4D7900, scene script 0x57C620).
  **No gate:** no skill, item, area flag or "no map here" test in 0x58E360, 0x58E3B0, the dialog 0x51A5F0 or
  the drawing 0x618760. ORIENTEER is only the icon's caption; no skill level changes what is drawn.
- **Map data:** `MAP = [S + 0x4E9]`, one **180 × 180** grid for the whole world (0x7E90 cells, cell = y × 180
  + x, 0x51A5D0); each area is the set of cells whose area byte matches. Cell record 0xC bytes at
  `MAP + 0x3F9C + 0xC·cell`: bytes +0..+6 picture indices (+0..+3 the four sides, then three more; each into the
  table `MAP + 0x279C + 0xC·v`, whose byte +0xA is the icon number, plus the side 0..3 for +0..+3), +5 the cell
  type (0 = nothing; type flags `MAP + 0x279C + 0xC·type`: bit 3 water, bit 4 `[?]`), +8 the **area**, +0xB a
  marker (icon at table entry 0x100 + v, byte +0xA).
- **What it shows** (0x618760, called by 0x51B460 with the area, 16 × 16 px per cell): a cell is drawn iff its
  area byte = the shown area **and** (visited **or** revealed):
  - **visited** bitset `G + 0x4C1A` (bit = cell; set with revealed by 0x585130 when the party enters a cell:
    the step 0x58AEA0, teleport 0x58AF30, drop/climb 0x586700; also sets `G+0xA3A1` "first time here");
  - **revealed** bitset `G + 0x7B90` (every visited cell plus whole areas revealed by 0x58E7C0(area): map
    items via 0x58E8C0, and spells 0x3F, 0x50, 0x5B, 0x7A, 0x9D, 0xAB at power > 6 for the current area,
    0x5C10E0).
  - Colours: type 0 → fill 0; type flag bit 3 → fill 0xD; bit 4 → fill 0xC (0x4E2560, a flat fill); else
    0x4E41A0(rect, 0x13) if visited, **0x4E41A0(rect, 4) if only revealed**: 0x4E41A0 is not a fill but a
    remap of the pixels already there, row by row through 0x4E32D0, by the 256-byte table `[0x6C3A04] +
    n·0x100` (a tint of the parchment; rig s62: visited about 0xDBC3AB on parchment 0xD8B49A). Then the seven
    picture icons and the marker icon (0x5337F0(icon) → 0x4E1D10). Colour numbers go through the game's colour
    table, a vector of palette indices at `[0x6C3A64]` (0x4E1610; rig s96: 28 entries; 0 → 0xF black, 3 → 0x16
    FF301C, 6 → 0x57 FFFF00, 0xC → 0x19 C70000, 0xD → 0x2A 0000BE in TRUERGB.PAL).
  - **Icons** (s96): 0x5337F0(i) = record i of the pack's `DAT` entry 3 (type code 4 = `DAT`, codes mapped by name
    at 0x683C28/0x683D00), size 0x29: **MAPPAK.DAT**, 85 icons, each a 9-byte header (word 16, word 16, ..., byte
    +8 = 1 bit a pixel) and 16 rows of two bytes, bottom row first, high bit leftmost; drawn as a mask in one colour
    (0x4E1D10: colour, then the rows from y + 15 up). 0x4B4BC0(i) = record i of `DAT` entry 2, size 0x109:
    **MCGPAK.DAT**, 60 pictures, the same header (byte +8 = 0) and 256 palette indices, bottom row first, 0 clear
    (0x4E17B0). MCGPAK 7..10 are the party's arrow N, E, S, W; 0xB..0xE route steps, 0xF the route's end, 0x11 the
    breadcrumbs (and FOOTNOTE's picture), 0x2C + i the SET PATH waypoints, 0x37 a haven.
  - The seven pictures draw MAPPAK `entry +0xA + side` for the sides (+0..+3, even when that is 0) and `entry
    +0xA` for +4..+6 when it isn't 0, all in colour 0; the marker draws entry `0x100 + v`'s +0xA in colour 3. The
    picture table holds 0x200 entries of 0xC bytes, up to the cell records (0x279C + 0x1800 = 0x3F9C).
  - **Picture table entries** (`MAP + 0x279C + 0xC·v`; rig s62, Tabernacle of Music and Briarpatch Woods):
    byte +0 flags, from six entries seen: 1 on floor pictures, 2 on wall pictures, 4 on the one door picture
    seen (0x6B, both sides of a door), 0x21 on a +6 picture (ceiling `[?]`); 8 water and 0x10 from F3's code
    only `[?]`;
    +0xA the icon base (side pictures draw icon base + side). Cell bytes +0..+3 are the sides **N, E, S, W**
    (rig: walls drawn from them match F3 cell for cell; a door cell's E side and its neighbour's W side both
    hold the door picture), +5 the floor, +6 a further picture (ceiling `[?]`).
  - Bounding box: 0x51A020 over the area's revealed cells; the header shows the area name (`@CHKPOINTS`) and
    its percentage.
- **Overlay** (map object +0x1C, a 0x7E90-byte buffer, 0x51ABB0; drawn by 0x618FD0): the party's cell gets
  icon **facing + 7**; with the HAVEN box off (+0x42C = 0) the SET PATH / PATHFINDER route (icons 0xB..0xF,
  0x2C+step) and the **footnotes** (below); with it on (+0x42C ≠ 0, from 0x4C7640 `[?]` which control; the
  `@GUI` 178 HAVEN caption sits on map widget +0x466) every safe haven found (`G + 0x6BBE` bitset) that is
  visited or revealed gets icon 0x37. In detail (s96): cleared (0x51AAB0), the party's cell `7 + facing`; with
  the box off, the **breadcrumbs** of every seen area (0x51AAF0: `G + 0x8D89 + 0x14·a` x, +4 y, +8 set = the
  area, +0xC facing, dwords; written by F7 0x5A30B0 "DROPPED SOME BREADCRUMBS", walked back to by F8 0x5A3450
  through the pathfinder, "FAILED TO FIND TRAIL OF CRUMBS") as 0x11 over anything, the waypoints (dialog +4,
  `0x2C + i`) and the route (dialog +0: element 0 the party's cell, steps `0xB + direction` where still empty, the
  last `0xF` over anything). The dialog (0x51A5F0, `this` +0 route, +4 waypoints, +0xC MAP, +0x1C overlay, +0x420
  area, +0x428 exit code) makes both vectors fresh at each opening; the HAVEN box +0x42C starts at 0.
- **Walking a route** (s96): EXIT & WALK (0x58E3B0 after the dialog: 0x51DB20 copies the route into the vector at
  `[S+0x2B5]`, `S+0x30E = 1`) and F8 (0x5A3450 fills it, `S+0x30E = 1`): the walker 0x5A2550 takes the vector's
  back as the next cell and pops the cells the party reaches (so: destination first, next step last); 0x5A24F0
  empties it and clears `S+0x30E`. The vector object (0x10 bytes, 0x51EA10) holds begin and end at +0 and +4
  (words).
- **Footnotes** (FOOTNOTE button; also map items, 0x58E8C0): `G + 0xA3B1`, 1024 records of 0x13 bytes: +0 x,
  +1 y (both 0 = free), +2 its MCGPAK picture (FOOTNOTE writes 0x11, 0x51CA20; map items 0x29), +3 text,
  NUL-terminated (strcpy, 16 bytes room). FOOTNOTE waits for a click on a cell, takes the ENTER TEXT field, and a
  click on a cell that has one removes it. Drawn (0x6192F0) when the text isn't empty and the cell at (x, y) is in
  the shown area and inside the view rectangle (the area's bounding box of revealed cells, 0x51A020); no per-cell
  visited test: the picture, then the text (0x4E2000: four copies one pixel off in colour 6, then colour 0xD; rig
  s96: above the cell), moved left by its width when it would pass the box's right edge.
- **Percentages** (0x51A5F0): for each area a, explored = cells of a with type ≠ 0 that are visited (`G+0x4C1A`
  only), total = cells of a with type ≠ 0; % = 0x4AF4A0(explored, total) = explored × 100 / total, truncated
  (rig s62: the panel's 3 % and 8 % equal F3's header). Bitsets: bit `1 << (cell & 7)` of byte `cell >> 3`
  (0x613B70, 0x419750).
- **Party position:** `short G+0xA379` x, `short G+0xA37B` y, `short G+0xA37F` cell (= y × 180 + x), `byte
  G+0xA37D` facing (0 N, 1 E, 2 S, 3 W), `byte G+0xA387` area of the current cell (0x585020), `short G+0xA377`
  the area last set up (0x585310 runs the area change when the new one differs; `G+0xA375` the one before).
  Areas seen: byte list `G + 0x8C8A`, count `byte G+0xA388` (0x585310 adds; F3's previous/next buttons walk it,
  so F3 can show any seen area).
- **Rig-checked (s62, map panel vs F3):** party x `+0xA379`, y `+0xA37B`, facing `+0xA37D` (arrow cell and
  direction match F3's); area byte `+0xA387` (the panel's title = F3's header in Briarpatch Woods and the
  Tabernacle of Music; area change seen 1 → 103 → 53 by the warp); the visited bitset and its bit order; cell
  bytes +0..+3, +5, +8. s96: only-revealed cells (all of the Tabernacle's revealed through memory), footnotes,
  breadcrumbs, the route while walking. Not seen: water and flag 0x10 fills.
- **Rules for the panel** (show no more than F3): cells of the current area with the visited-or-revealed test
  above, F3's fills and tints, its icons and overlay, and footnotes as F3's box would; havens only show in F3
  with its HAVEN box (off at each opening), so the panel leaves them out. A level or area change shows as `G+0xA387` changing; the map grid itself does not move.
- **Other writers `[?]`:** the immediate offsets also turn up in 0x59D970 (visited, revealed, havens, seen-area
  list; a large routine, likely loading or a cheat), 0x5C0030 (visited, havens; a spell routine), 0x5A27F0
  (sub-state 2), 0x5A2BC0, 0x5A3450 and two scene-script sites in 0x57C620 (visited). Not opened: whether any
  clears bits.
- **Map buttons** (`@GUI` 75..82, map +0x436 + 4·i, 0x51D150(i)): VIEW ATLAS, VIEW MAP, SET PATH, PATHFINDER,
  SEARCH, FOOTNOTE, EXIT & WALK, EXIT; what VIEW ATLAS and SEARCH show `[?]`.
- **Thread safety:** the bitsets and position live in `G` (stable pointer). `MAP` hangs off `S`: read it only while `S` is published (Q1); whether a load in the same session
  replaces `[S+0x4E9]` `[?]`, so re-read the pointer every frame. Position fields change between passes; a torn
  x/y pair at worst draws the marker one cell off for one frame. Building the 180 × 180 picture once per area
  change and updating cells from the bitsets is cheap (4 KB per bitset).

## 5. Notes for the area (F4)

- **Journal entries** `G + 0x21E0`, 2000 records of 5 bytes: word +0 text id, word +2 owner, byte +4 & 3 kind
  (0 Locations, 1 Encounters, 2 Items) (quest-journal.md). 0x5F6D10 (thiscall G; owner or −1, kind or −1)
  counts records with owner > 0 and both matching; the Quest Notes list uses it for its Notes column.
- **For the current area:** records with kind 0 and owner = `G+0xA387`. Traced (s62): the list builder
  0x50A8C0, Locations tab (window +0x4A0 = 0), walks the seen-areas bytes `G+0x8C8A+i` (count `G+0xA388`), passes
  each area number to 0x5F6D10(area, 0) for the Notes column and marks the row equal to `G+0xA387`. Rig: Quick
  Start has one entry (text id 50, owner 1, kind 0) and area 1 = Briarpatch Woods, whose Quest Notes row shows
  Notes 1. Kept in record order (0x5F6EE0 stores into the first free one `[?]`).
- **Text:** 0x50A2D0 formats the id as a 5-digit number (0x4FC170(id, 5): `sprintf("%0*i")`, zero-padded),
  finds that entry in text resource type 10, sub 1 (tabs 0 and 1) or 7 (Items) with 0x565FC0(name, 10, sub)
  (index, −1 if none; a linear search), reads the line count with 0x565DD0(10, sub, index) and line l = 1 ..
  count−1 with 0x4DA7D0(10, sub, l, index), a plain `char*` (line 0 is the entry's `@NNNNN` name). All three are
  cdecl (`add esp` after each call) and build no `GString`, but they walk the shared resource cache: call them on
  the game thread. `[new]` and `[pag]` inside are line and page breaks. Rig: id 50 gives the opening "You awaken
  in a verdant meadow near dusk ..." text (four paragraphs in the panel). The side panel's lines are joined with spaces and the
  markers turned into line breaks; whether the game also breaks at each resource line `[?]` (the Quest Notes
  page was not opened on the rig).
- **Map footnotes** (Q4) are the other per-area notes: footnote records whose cell's area byte (`MAP + 0x3FA4 +
  0xC·(y × 180 + x)`) equals the area.
- Thread safety: entries are only added (0x56E6A0) on the game thread; reading 5-byte records off-thread can
  see a half-written new one: skip records whose text id is 0.

## 6. Cursor

- WinMain 0x5188F0 registers the class with `hCursor = LoadCursorA(hInstance, 0x7F00)` (the exe's own
  instance, not NULL, so the standard arrow is not found that way `[?]`: likely a null cursor), and after
  creating the window calls **`ShowCursor(FALSE)` once** at 0x518C73 on the window thread. The window
  procedure 0x518240 has no `WM_SETCURSOR` case (it goes to `DefWindowProcA`); no `SetCursor` import.
- The game draws its own pointer into the 1024 × 768 picture (0x405EC0 via 0x4B9A40, mouse.md), so **over the
  black bars no pointer is visible at all**. Panels that take clicks need their own pointer drawn in the bars,
  or a `ShowCursor(TRUE)` / `SetCursor` while the pointer is over a bar, issued on the window thread (the
  display count belongs to that thread).
