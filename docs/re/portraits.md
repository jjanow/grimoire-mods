# Portraits (s51)

How the game stores, draws and picks character portraits, and how the `portraits` mod adds the player's own
(PLAN 2.26, user s27; community R4).

## Where they live

- Data pack BUNDLE-Z.RSF (data-pack.md), three resource types: `MPS` (male, `MPnnn.BMP`), `FPS` (female,
  `FPnnn.BMP`) and `NPS` (NPCs, `NPnnn.BMP`), then `XPS` (`XPnnn.BMP`, state overlays) and `PAL`. Each type's
  entry 0 is a 2-byte `FILEPAD.000`; MPS and FPS hold 40 portraits each (1..40), NPS 33.
- The code names types by its own numbers, mapped to the pack's types by name at start-up (data-pack.md): the
  portrait code uses 5 and 0x15 for a player character (picked by sex byte +0x2B: `sex != 2 ? 5 : 0x15`), 0xC for a
  joined NPC (+0x3F7 set) and 0x24 for the state overlays (dead 7, stone 5, ... `[?]` which is which).
- **Format** (not a Windows BMP despite the name): word width, word height (70 × 70), words +4/+6 a hot spot
  (used only with draw flag 0x100), a zero byte, then width × height palette indices, **rows bottom-up** (the
  blitter 0x4E17B0 starts at the rectangle's bottom row; checked by rendering MP001 upside down). Entry size
  4 909 = 9 + 4 900. The stock portraits never use index 0 (drawn with flag 2 `[?]` transparent key).
- Palette: `TRUERGB.PAL` (PAL entry, 768 bytes, 6-bit RGB). Stock portraits render correctly with it.

## Code paths

- Record byte +0x3EC = portrait number (1..40; 0 = none, the empty frame). Saved with the record.
- Every bitmap fetch goes through 0x565320 (cdecl: code type, index within the type, lock value; returns the
  decoded data, cached): global entry = type's first entry (type table word +6) + index, loaded by 0x565470.
  Thin wrappers: 0x4195C0 (lock 0xFE), 0x565C10/C70/CD0/D30 (fields of the loaded data). 0x564F50(type) = the
  type's entry count (type table word +4).
- Portrait widgets (`FPortrait`, `FGPCPortrait` 86 × 86 with an 8-pixel frame; vtables 0x68731C, 0x6874DC):
  0x4A8AC0 (thiscall, `ret 8`) stores (type, index) at +0xA9/+0xAD; vtable +0x10 redraws (0x5685B0 does exactly
  this pair); the draw loads through 0x4195C0 and blits with 0x4E2FB0 → 0x4E17B0 (pixels at data +9).
  Setters: panel 0x555840, character sheet 0x4A7480 / 0x4A7B30, 0x566E10 / 0x5685B0 / 0x568F30, 0x4F4800 /
  0x4F6820 / 0x4F7340 (creation screens `[?]`), all `type by sex, index = +0x3EC`. No code uses +0x3EC as a table
  index (every byte read of +0x3EC in the exe checked, s51).
- **Picker** (0xE4-byte object; ctor 0x561670, built by 0x561B50, run 0x5623F0 (thiscall, returns the pick or −1),
  freed by 0x562230): window "Select Portrait for <name>", a grid of 8 × 5 `FGPCPortrait` widgets for entries
  1..count−1 of the type (count from 0x564F50), widget i at object +8 + 4·i with id i (vtable +0x12C sets,
  +0x130 reads), so **exactly 40 slots**: object +0xAC is the selected widget, +0xB0/+0xB4/+0xB8 the OK, Suggest
  and CANCEL buttons, +0xCC the picked id (−1 none), +0xDC the type, +0xE0 the count. A click (0x5622B0) highlights
  the widget (0x562870 sets widget +0xDD) and stores its id; OK returns +0xCC. Suggest (0x5617A0, thiscall, plain
  `ret`; label pointer at 0x562004 `mov [ebp-0x40], 0x68BB68`) picks a random portrait from a 40-entry table of
  race/profession masks (0x4195C0(4, 6)).
- Callers of the picker, each ctor 0x561670 → build 0x561B50 (thiscall, no arguments, plain `ret`; makes the
  buttons, so the Suggest label is read here) → run 0x5623F0 → free 0x562230:
  - CHANGE PORTRAIT 0x596FF0 (party character; writes the pick to +0x3EC, marks the record dirty 0x5EFF70).
  - 0x4EDE00, called twice from 0x4E9A20 (the Library, `DAT_006C34B8`, run from the main menu's LIBRARY by
    0x4CC060): once at the end of CREATE (after race, sex, bonus roll, profession, bonus use and name), once from
    the Library menu's own CHANGE PORTRAIT (the other call is in 0x4EB450). Returns the pick to the Library code.
  - 0x4F3120 from 0x4F7770 (the review screen GPCREVIEW, opened by left-clicking a party portrait while
    exploring: "REVIEW CHARACTER"): a click on its portrait (not while +0x1E5 is set, not for a dead character)
    writes the pick to the record +0x3EC, marks it dirty and redraws (0x4F6820).

## Index range (a save format)

A custom portrait's number goes into the save. Without the mod the game reads type first + number: for MPS 41 is
FPS's FILEPAD (2 bytes: garbage size), 42..81 are FP001..FP040; for FPS 41 is NPS's FILEPAD, 42..74 NP001..NP033,
75..82 XP000..XP007, 83 on the palette. So **42..81** (40 numbers) show a real stock picture for either sex when
the mod is off or a file is missing in a game loaded without it; the mod uses exactly those.

## The mod (`mods/portraits`, on by default)

- **Folder:** `mods\portraits\` next to the game, made on the first run with a `README.txt`. PNG (any colour type,
  8 or 16 bits, via the `png` crate) and uncompressed BMP (1/4/8/16/24/32 bits, bit fields, either row order);
  RLE BMPs are refused with a log line. Larger than 4096 × 4096 pixels is refused.
- **Slots:** `slots.txt` in the folder lists the files in slot order; slot k (1..40) is portrait number 41 + k
  (42..81). New files are appended (sorted by name) when the game starts and whenever the portrait window opens;
  a removed file keeps its line, so no other character's picture moves. A full list (40) logs the files left out.
  Read as UTF-8 (BOM dropped), UTF-16 with a BOM, else Latin-1; only a missing slots.txt is written afresh (one
  that can't be read is left alone and the known slots stay). Files whose names start with `#` or a space are
  skipped with a log line (they would not survive a line of their own).
- **Fetch hook** 0x565320 (11 bytes stated): only numbers 42..81 (and 255, the empty cell) of the pack types named
  `MPS`/`FPS` (looked up by name, once the pack is open) are ours; everything else goes straight to the game.
  The picture is made on first use: cropped to a square (or fitted with bars: `crop = false`), scaled (area
  samples when shrinking, bilinear when enlarging), alpha over black, then mapped to the palette entries the 80
  stock portraits use (243 of 256 on the rig; read at run time through 0x565470, with `TRUERGB.PAL`), nearest
  colour by a weighted RGB distance with serpentine Floyd–Steinberg dithering (`dither = false`: nearest only).
  Kept for the session (re-made when the file's size or time changes at a rescan). A missing or unreadable file:
  stock portrait 1 of the same sex, logged once.
- **Window:** the build 0x561B50 is hooked: each time a portrait window is built the folder is read again (new
  files get their slots, slots.txt append-only as above; a folder removed while running leaves the slots, all
  inert) and the window pages if at least one slot is listed. The label instruction at 0x562004 points at a
  buffer of the mod's that holds "Suggest" or "More" and is set at each build, so the first picture added while
  the game runs shows More without a restart (s52; before, the label was patched only when pictures were there
  at start-up). With the window paging, the More action 0x5617A0 flips the 40 widgets between the stock numbers 1..40 and the custom ones
  (cells past the last slot, and slots whose file was missing at the last scan, show an empty frame, number
  255, and cannot be picked), clearing any selection first (+0xAC, +0xCC,
  widget +0xDD). The run 0x5623F0 starts each window on the stock page and turns a pick made on the custom page
  into 41 + id; an empty cell's pick returns −1 (nothing changes). Without pictures the label is the game's text
  and Suggest the game's own action.
  The trade (Suggest is gone while custom portraits exist) is a choice for the user.

## Rig (s51, scratch copy, Quick Start)

Three generated pictures (1200 × 800 8-bit BMP with 3 palette entries, 120 × 90 24-bit BMP, 256 × 256 RGBA PNG):
the first run made the folder with README.txt and an empty slots.txt; the next run listed them as 42..44.
Flint (male): right-click, CHANGE PORTRAIT: the stock page with More; More: the three pictures and 37 empty
frames; picking the PNG and OK put it on the exploring panel and on the character sheet (scaled up there).
Agatha (female): the female stock page; More, an empty cell, OK: unchanged; More, pick, More (the selection
cleared, stock page), More, the 24-bit BMP, OK: on her panel. Saved (two slots), quit to the menu and loaded:
both kept. Restart with the PNG moved away, load: Flint shows MP001 (log "File not found ... a stock portrait is
shown"), Agatha her picture. With `[portraits] enabled = false`: Flint shows an FPS portrait and Agatha an NPS one
(the 42..81 range lands on stock pictures), no crash. File put back and a 16-bit grey PNG added while running:
the next portrait window listed it as 45 and Flint's picture was back. Not tried in s51: the two other callers of
the window (0x4EDE00, 0x4F3120; tried in s52, below), joined NPCs (CHANGE PORTRAIT greyed).

## Rig (s52, scratch copy, empty folder at start)

Started with no `mods\portraits` (the mod made it, "no pictures ... yet"); a 200 × 200 PNG put in while the game
sat at the main menu. LIBRARY → CREATE → Human, Male, 6D8, Accept, Warrior, Add to Destiny, name typed, OK: the
portrait window came up with **More** (log "sun.png is custom portrait 42", "Suggest button is now More"); More
showed the picture and 39 empty frames; picked, OK: the new character's sheet shows it. A 160 × 120 BMP added
next; the Library's CHANGE PORTRAIT listed it as 43 and it took. ASSEMBLE PARTY, ADD TO PARTY, JOURNEY ONWARD:
the exploring panel shows it. Save & Quit (slot 1), LOAD GAME: kept. Left-click the panel portrait (review
screen), click its portrait: the window with More; the PNG picked: on the review screen and the panel. Saved
(slot 2), game restarted, loaded: the PNG on the panel. Then all files and slots.txt moved out while running:
the next window read **Suggest** again. Third run, the folder moved away before start (made afresh, empty), save 2
loaded (MP001 shown, file gone), the PNG dropped in while exploring: right-click, CHANGE PORTRAIT (0x596FF0): More,
the PNG, OK: picked as 42. Files moved out again: the window read Suggest, and two Suggest clicks with the pointer
held still moved the highlight between grid cells (screen diffs), the game's own action. A folder removed while
running: host test only (`rescan_keeps_slots`). Not tried: a joined NPC
(CHANGE PORTRAIT greyed), a female or non-Human character in creation, the Library CHANGE PORTRAIT of a character
not in the party.

## s53 results (rig, scratch copy)

- **A character only in the Library:** a 200 × 200 PNG in the folder (slot 42). LIBRARY → CREATE → Feyfolk,
  Female, 6D8, Accept, Wizard, Add to Destiny, four spells, name LIBRA, the
  portrait window (female stock page, More) → a stock portrait, OK. Back in the Library menu, not in any party:
  CHANGE PORTRAIT (0x4E9A20 case 0x62, offered when record +0x410 is set; it writes the pick to the Library's copy
  and, when the character is also in the running game (0x5F5510 by that id), to the game's record too) → More →
  the PNG → OK: the Library sheet shows it. EXIT, main menu EXIT: `RPG100.LIB` (the Library file, record 0 at
  offset 0, name at +4) holds 42 at +0x3EC. Game restarted, LIBRARY: the PNG on her sheet. ASSEMBLE PARTY, ADD TO
  PARTY (the party row shows it), JOURNEY ONWARD: on the exploring panel. Save & Quit (slot 1), game restarted,
  LOAD GAME slot 1: on the panel (log "portrait 42: lib.png"). Nothing to fix: the mod hooks the picker and the
  fetch, which every caller shares. This also covers a female, non-Human character in creation.
- **Joined NPCs, CHANGE PORTRAIT greyed: the game's own, kept.** The character menu 0x597400 greys action 0x62
  (CHANGE PORTRAIT) and 99 (CHANGE NAME) for a record whose +0x3F7 (joined NPC) is set, before any mod code runs;
  no mod touches 0x597400 or +0x3F7. A joined NPC's picture is drawn from the NPC type (0xC, `NPS`, 33 pictures),
  while the picker (0x596FF0) offers the player types by sex and the mod's numbers 42..81 are served for `MPS` /
  `FPS` only: an un-greyed pick would put a player-portrait number into an NPC record, drawn as type 0xC: 1..33
  another NPC's face, 34..40 and the custom 42..81 entries past `NPS` (state overlays, the palette), mod on or off. NPC faces and names are the story's (s46 gave Nefarge,
  who had none, a stock NPC portrait through game-fixes rather than opening the window; game-fixes npcs.rs). Not a
  slip in our code.
