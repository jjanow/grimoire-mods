# The three crash reports of PLAN 2.17 (B20, B25) (s44; B20 found in s55)

Current Steam build (Grimoire.exe 3.0.0.0). Rig: scratch copy, Proton Hotfix, Quick Start plus the console's
`WARP x y`, the live map poked where an event had to be imitated. Fix: game-fixes `missing_area_cells`
(`mods/game-fixes/src/crashes.rs`).

## Map layout used here

The map object (screen +0x4E9; `GLOBAL.MAP` in the data pack is the same bytes as stored) holds 180 × 180
cells of 12 bytes from map +0x3F9C: +0..+3 the N, E, S, W wall (an index into the 12-byte type table at map
+0x279C), +4 the object (maze-view.md), +5 the cell type (same table), +8 the area (checkpoint,
`@CHKPOINTS`), +0xB the special (stairs/teleport; table entry 0x100 + special). (world.py's "map +0x3FA4 +
12·cell, byte 0 = checkpoint" is the same +8 byte.) Type table flags (byte +0): bit 1 = the wall blocks
(0x519700 checks the current cell's wall and the neighbour's opposite wall), bit 2 = door, bit 3 = water (floors), bit 4 a third floor class
(below). The rest of a cell: +6 the ceiling (maze-view.md), +7 the random-encounter zone (0 = none; wiki-checks-followup.md), +9 the
ambient sound (0 = none, else a 16-byte `AMBIENT.DBS` record, 0x58A927), +0xA the atmosphere (0x58AAC1: low 4 bits the `ATM` resource,
high 4 bits a facing mask, 0x533A80 / 0x533A90).

**The start of the file** is two bit sets of 4 050 bytes, a bit per cell (0x613B70). Both are read by 0x587F30, the roll for who the party meets:
- +0x0000 (1 667 cells): the first time the party stands on the cell (game +0xA3A1 = 1), the wandering-monster roll 0x587D30 is made at once.
- +0x0FD2 (1 433 cells): 0x5E4E10 may look for an NPC of this area to meet; without the bit it returns none.
The map editor labels them E and N. An encounter or a meeting is allowed by the bit, not promised.

**May the party pass (0x519700)?** Arguments: move (0 ahead, 1 left, 2 right, 3 back), facing, options. In this order:
1. The target cell must be on the map.
2. Options bit 1: the target's floor must be of class 1. 0x5199F0 gives the class: 0 no floor, 2 water (flag bit 3), else 3 (bit 4), else 1.
3. Moving ahead only: an object (+4) in the party's **own** cell with flag bit 1 blocks.
4. The target's side facing the party, then 5. the own cell's side: with options bit 2, a side whose definition has flag bit 3 and byte +6 = 0 answers "yes" at
   once (so 4 can skip 5); otherwise flag bit 1 blocks.

The fields +9, +0xA and the bit sets, and the full order above, are from Paul (GitHub `gith-pb1981`), who compared his version of 0x519700 with
the original code over 131 840 cases without a difference. Checked here by reading the routines and counting in the shipped map; his run was
not repeated.

**Area table**: 8 bytes per area at map +0x1FA4: +0 high nibble the sky set (0x5856F0), low nibble `[?]`,
+1 atmospherics (0x585250), +2 music (`@MIDI` index, 0x609A40), +3 low nibble the lighting, +6 word the view
borders. **Area 0 has no entry: its 8 bytes are the start of the file, "MAPGRIM\0".**

## The step onto a cell

0x598350 (move) → 0x5982C0 (can the party go there) → 0x597D00 (warnings) → 0x598490 (step animation) →
0x58AEA0 → 0x58ADE0 (facing, step-on events tag 33).

- 0x597D00: toward a cell of type 0 (no floor; 0x5199F0 returns 0) from a cell without a special the first
  step shows `@GENERAL` 53 "IT IS A LONG WAY TO THE BOTTOM." and is refused (flag bit 1 of the cell flags at
  *(screen +0x4F1)); the second goes. Water (type flag bit 3): 52 "THE WATER IS DEEP AND YOU MAY DROWN.".
- 0x58AEA0: 0x585020 (new x, y, cell +0xA37F, area +0xA387 read from the map), 0x585130 (visited bits),
  0x585310 (area change), 0x585820, 0x585B80, 0x586CB0 (special, then terrain), 0x587AC0.
- 0x585310 runs when the area differs from the one set up last (+0xA377): sky set, atmospherics, view
  borders, lighting, the visited-areas list (skipped for area 0, the only area-0 test), then the area's music.
- 0x586CB0: a special runs its teleport (flags bit 4: sound 0x3B; bit 2: optional picture +8, facing +9 with 0 =
  keep); terrain 0 plays the fall (0x586AA0) and sets every character's hit points to 0 (0x570170): "YOU
  PLUNGED TO YOUR DEATH". A plain fall is handled: rig, Alien Barracks abyss (50..52, 77..79), area 116, from
  (52, 78) and from (49, 78) (the event cell (50, 78) then still opens its fight with the dead party; the game
  ends as for any defeat). No crash.

## The crash: a cell that belongs to no area (crash reports 1 and 2)

Entering a cell of area 0 makes 0x585310 set up "area 0" from the header letters: atmospherics 0x41 ('A'; 8
exist) and music 0x50 ('P'; 42 songs). Rig, fix off:
- **Skulheim pier** (0, 62), area 71: north and south lie water cells (0, 61), (0, 63) of area 0 (type 18,
  water). Stepping in: "THE WATER IS DEEP…", then a fatal crash, an access violation in the atmospherics
  (0x585250 → 0x4E0680(0xB, 0x41) → copy at 0x626D75; game dump, stack 0x5852EC, 0x585485, 0x58AEC6).
- **Tower of Knossos** (52, 119), area 93: pits of area 0 at (52, 118) and (52, 120). Stepping in: "Fatal Error
  sound.cpp line 475, Failed To Load And Play MIDI '022.SPL'" (0x609A40's check after three tries).
- **Alien Barracks, the broken glass** (crash report 2). The bridge event set at (51, 82) (tag 0x53, the one
  that prints "The bridge has lowered from the ceiling.") includes record 7830, action 25; read from the records (not from 0x57C620's case `[?]`; this record's byte +1
  is 0x51 where its siblings have 0) it writes byte (+5 − 1) of cell (+3, +4) with +6: the north wall of (51, 81) goes from 0xC9 (blocking window) to 0xB7 (open,
  the broken-glass picture; seen on the rig). Beyond it (51, 80) is a pit of area 0. Rig (wall poked to 0xB7,
  WARP 51 81, two steps north): the same MIDI fatal error. The other action-25 records were checked: this is
  the only one that opens onto an area-0 cell (map events only; scene scripts not checked `[?]`).
- Static scan of the map (`tools/test/area_gaps.py`: the cells as rebuilt from the records, passable sides, both walls checked as 0x519700 does,
  from a cell with a floor that is not a teleport onto a cell of area 0): the three places above, Shelach (101, 62) (below) and Mystic Forge of the Owl (15, 176) north onto a
  pit at (15, 175) (not run). **Crash report 1** (a jump down at a place
  the player names much like Shelach, with a piece of wall missing there): most likely **Shelach, (101, 62) west onto the pit (100, 62)**. The
  stored cell has a wall there (75); the rebuild from the records (scene-script.md, "What a save keeps") sets it to 0, and the pit behind it is
  of area 0. The scan missed it until it read the rebuilt cells (s121). So
  the way is open only after a rebuild (loading a save, or a record changed in play); a new game starts with the wall. Rig (s121, a loaded save, WARP 101 62, west; the first step only warns of the drop):
  without the fix the MIDI fatal error (022.SPL), with it a normal fall to the death. That the player meant this spot is not certain. These are the only area-0 steps the map has (steps the events open later: only the
  broken glass was found), and the fix covers any of them.

**Fix (`missing_area_cells`, on):** a hook on 0x585020 (its three callers, through the thunk 0x4057C2: the step
0x58AEA0, the teleport 0x58AF30 (its test 0x58AF00 always passes) and the drop/climb 0x586700; no area-0 test
follows it in any of them; WARP does not call it) remembers +0xA387 (the area the party stands in), runs
the routine, and if the new cell's area byte is 0, writes that area into the live map cell and +0xA387 (else
+0xA377 if 1..255). Everything after (area change, area name, encounters, NPC checks) then sees a real area.
Rig, fix on: Skulheim pier → drowning ("ETERNITY IN A WATERY GRAVE", Skulheim's name kept), Knossos pit and
the broken glass → "YOU PLUNGED TO YOUR DEATH", back to the main menu; the loader log names each cell. The
change stays in the map in memory and touches only cells the party enters. A save does not keep it (it stores event
records, not cells: scene-script.md, "What a save keeps"); the hook makes it again at the next step in.

## Leaving the Tabernacle of Music forwards (crash report 3, B20)

The exit is cell (1, 90) (area 53), special 120: flags 0x24 (teleport, picture 0x26 with fades, facing kept)
to (18, 132) in the Raven Wildes (area 103). The music changes from 26 "The Quest" to 9 there. The picture,
teleport and music run the same whichever way the party faces.

- Rig (music-fix on): 1 crash in 3 forward exits that changed the music (the first, in a process on its third
  Quick Start; two later fresh processes went through), 0 in 1 backward. The game's own handler ("A fatal crash has occurred! Save a diagnostic file?") wrote a dump: an
  access violation (read of [0 + 0xC]) in Wine's `dmsynth` `synth_Download` walking its wave list, reached from
  the area music 0x585310 → 0x609A40 → 0x490BB0 → `IDirectMusicPerformance::PlaySegment` → music-fix's
  `SetParam(GUID_DownloadToAudioPath)` → `dmband` → `dmusic` instrument download. That path is music-fix's
  (docs/findings/music-stall.md, s25), which the 2019–2022 Windows players did not have; whether native
  DirectMusic faults in its own download there is `[?]`. A separate finding for music-fix.
- Music-fix off: one forward exit, no crash.
- The developer (2021-08) put it down to a changed map record (`@POINTERS`) carried in saved games, which would show only
  where such a record had been changed. s44 did not reproduce it.

### Found (s55): the view's cell walk runs out of its grid

**Rig (s55, Quick Start, `WARP 18 132`, enter through (19, 132), turn west, step forwards; scratch copy, Proton
Hotfix, null sink).** The 2.0.0 DLL: the game's handler ("A fatal crash has occurred!") in 3 of 4 forward
exits taken within a few seconds of coming in from the Raven Wildes' rain, and once more of 1 with music-fix off;
no crash in 1 forward exit taken after the last drops had fallen. All three dumps the same: an access violation at
**0x53748C** reading below the view's picture buffer (base 0x3A10000, row −52..−61), stack 0x5373D0 ← 0x537800 ←
0x538EF0 ← 0x539030 ← 0x58BA80 ← 0x598490 (forward step, case 2) ← 0x598350. The s44 dmsynth crash was a different
one (music-fix's old download, gone since 1.16.0).

- **The rain.** The view object keeps 200 rain drops at +0xB58 (6 bytes: state, x word +1, y word +3, size +5;
  count word +0x1008); rain strength view +0x11A5 (set with +0x11A6 by 0x5396B0). 0x537800 (string "MoreRain1")
  moves them twice (0x537280: y += 6 − size/2 while y + 10·size < 440, then splash states 2..7), spawns new ones
  (0x5371A0: x 1..358, y 0..9, size 0..9) and draws them (0x5373D0: brightens pixels at row 0x1C1 − y of the
  540-wide buffer at view +0x19F3 through a table). A drop's y never passes 445 by that code. Inside the Tabernacle
  the strength is 0, so drops from outside keep falling for a few seconds and then end.
- **The damage.** Polling the drop table (/proc mem, ~12 000 reads a second) through a crashing exit: at the
  forward step, 15 drops of slots 171..197 at once had the high byte of x or y set to 1 (y 180 → 436; the dumps'
  rows −52..−61 are y 501..510), and the next draw faulted on one of them. The only indexed store of byte 1 at
  offsets near there is 0x538742, in the view's cell walk **0x5386A0** (thiscall; side, depth, left, right, the
  side it came from, clear; recursive). It marks visited cells in a 25 × 14 grid at view +0x1017 + 25·depth + side
  (cleared from +0x100B, 0x15E bytes: side −12..12) but tests only depth ≤ 12 and side < 12; nothing stops side
  below −12.
- **Why there.** The walk spreads sideways and deeper while 0x494BE0 passes the walls between (no wall, or a
  picture with flag 0x04 or 0x40; maze-view.md). The Tabernacle's exit (1, 90) has an open doorway (wall 107) on its west side, and beyond it lies the
  map's edge column x = 0: cells of area 0 with no walls at all. Looking west through the doorway, the walk runs
  along that column sideways (left of a party facing west is south) far past side −12 and writes its marks below
  the grid, into the drop table (side −185 reaches slot 171) and whatever else lies between. Walking out backwards
  the party faces east, into the building, and the walk never sees the doorway; leaving after the rain has ended
  the marks land on dead drops and nothing shows. Under Windows the same marks damage the view object; whether the
  read below the buffer faults there depends on what lies before it `[?]`; whether this is the bug
  the developer meant is `[?]`.

**Fix (game-fixes, always on, `crashes::install_view_walk`):** a hook on 0x5386A0 returns at once when side is
below −12, as the game's own test does for side 12 and up (the grid has no room for it; nothing past side 11 is
drawn either). Rig with the fix: 10 forward exits with rain falling, no crash and no drop touched (same poll), 2
backward exits; the loader log shows the walk stopped at side −13 (depth 8). No other spot was searched for open
map edges seen through a see-through wall; the guard covers all of them.

**View check (s55, fix on and off, same script: Quick Start, `SUPACHEETA`, facing set before each `WARP`, pointer
parked, 1024×768 frames):** (4, 90) facing east twice, (2, 90) facing west and (1, 90) facing west (the doorway
view where the walk overran; with the fix the loader log shows it stopped at side −13, depths 6..10): all four
frames pixel-identical with and without the fix (ImageMagick `compare -metric AE`: 0), and the doorway crop shows
the full landscape through the door. So nothing that is drawn is lost. A side note from the fix-off runs: turning
west on (1, 90) after `WARP 1 90` (no rain anywhere) crashed too, with a write at 0x5374A5 in the rain draw during
the turn (0x598490 → 0x5379DC): the walk's marks had set drop states to 1 and woken stale drops, so the damage can
crash without rain as well.
