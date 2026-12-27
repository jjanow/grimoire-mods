# Text drawing and translations (2.79, s103)

How the game draws, measures, upper-cases and compares its text, and where the translation mod
(`mods/translation`, shared rules in `crates/text`) takes it over. Traced in the exe
and checked on the rig (display 133,
Quick Start, test languages made from an `export-text` export: one message, a pseudo-language of the whole export,
labels only, topics only).

## Fastgraph/Fonts: the game's text

The game links Fastgraph 6.3 and Fastgraph/Fonts 6.3 ("Fastgraph Library Version %i.%i Fonts Library %i.%i" in
the log). Every text in an FGF font goes through four routines of the Fonts library (all cdecl, `ret`):

- **Print** 0x622E1C (string, length): draws at the text cursor to the whole buffer (it sets the clip rectangle to
  the buffer for the call and puts it back); **clipped print** 0x623504 (string, length): the same within the
  current clip rectangle. gkernel's text call 0x4E1F10 (string, x, y, font, colour, clipped) selects the font
  (0x4DE710 → 0x6230A4), moves the cursor (0x62388C), sets the colour (0x623994) and calls one of the two;
  0x4E2000 draws a four-way shadow then the text through it. About 13 more direct calls of the print sit in
  0x4A94D0..0x4C2600 (front-end pages); the fatal-error screen 0x4E43A0 calls the clipped print.
- **Width** 0x623490 (string, length → pixels: advance + extra spacing per glyph); its only caller is gkernel's
  0x4E1DD0, which the layout (0x427EF0, the message pane's wrap) uses. **Height** 0x6230F8 (string, length → the
  tallest glyph of the string).
- State in globals: cursor x 0x6B6E18 and y 0x6B6E24 (the baseline: the print adds the font's descent 0x6B6032 and
  draws each glyph with its lower-left corner there, all glyphs bottom-aligned), the selected font's handle
  0x6B603A, its data 0x6B602E (+0 advances, +0x60 heights, +0xC0 glyphs of `[0x6B603E]` bytes each; a 256-glyph
  font, bit 0x8000 of 0x6B603E, has +0x100 heights and +0x200 glyphs), extra spacing 0x6B6036, underline offset
  0x6B6042, justification bytes 0x6B6046 (horizontal) and 0x6B6047 (vertical; −1 none), the colour (dword
  0x6B6DEC; in 8 bits the palette byte 0x6B6E38), the buffer's depth 0x6B6DF0, its size 0x6B6E1C × 0x6B6E28 and
  the clip rectangle 0x6B6E48..0x6B6E54 (left, right, top, bottom).
- In a string, byte 0x7F starts an escape: 0x7F 0x5F switches underlining (drawn by the filled rectangle 0x627C28
  from the start x to the last glyph), 0x7F c sets colour c (converted for 16/24/32-bit buffers through the table
  at 0x6B7080).
- A glyph is a one-bit bitmap drawn by 0x626F9C (bits, bytes a row, rows; rows from the bottom up, high bit first),
  which clips and writes the current colour into the active virtual buffer. Its other callers: the two prints and
  gkernel's icon routine 0x4E1D10. Bytes 0x80 and up have no glyph (the lookup returns width 0): the game draws
  nothing for them.

**The mod.** Which strings are ours goes by the selected game font, so the lines of one box (all printed in one
font) share a typeface: with `own_font = "needed"` (the default) every string in every game font but the tiny one
(cell under 10 pixels: the portrait cards' HPS/SPI/VIT/MAG, the version line) once the language has letters outside
ASCII, none in an ASCII-only language; `"all"` the same whatever the language; `"line"` (the s103 behaviour) only
strings with such a byte. A string with a byte outside ASCII is ours in any font, the tiny one too; a plain one
holding a byte its font draws as an ornament stays the game's (`glyphs::ornaments`, keyed by cell and weight): the
14-pixel fight-box font draws `* [ ] { } | ~` as figures ("[ V E R S U S ]", "* REMAINING *"), the light 15-pixel
list font `{ |` as marks; the other fonts draw them as signs (`*` a plain star), so a message such as "* YOU ARE AT
THE FORGE *" in the heavy 15-pixel box follows its box. The font
table seen on the rig (handle, type, cell): 1 0xa 5 (tiny), 2 0x22 17, 3 0x4b 25, 4 0x80 32, 6 0x1c 14, 7 0x1e 15
(names, lists), 8 0x1e 15 heavy (message box), 10 0x33 17; the width wrapper 0x4E1DD0 selects the font (0x4DE710)
before 0x623490 as the print wrapper 0x4E1F10 does, so width and print decide alike. FGF glyphs are stored bottom
row first. For the strings that are ours the print,
width and height hooks do the work themselves with the same cursor, justification, spacing, clip, underline and
colour escapes: each letter is rendered once by GDI (`CreateFontW` without anti-aliasing, cell height = the FGF
font's tallest glyph × `size`, bold where the FGF font's `l` has strokes two pixels wide or more) into a DIB, turned
into a Fastgraph bitmap and drawn with 0x626F9C at the baseline, so a string's width is the sum of its letters'
(the keyword highlighting prints lines in pieces). Faces: the chosen one (`font`, Georgia) and fallbacks (Georgia,
Tahoma, Arial, Segoe UI, Nirmala UI, then the East Asian Microsoft YaHei, MS Gothic, Malgun Gothic, SimSun); one
face per block of 128 code points (the chosen one if it has nearly all any face has, else the first non-East-Asian
face with the most, East Asian faces only where no other has any: their Latin and Cyrillic are full-width), and a
letter the block's face lacks from the first face that has it. A string with right-to-left letters is laid out by
Uniscribe (`ScriptStringAnalyse` / `ScriptStringOut`, usp10.dll loaded at its first use) as one run between
escapes: Hebrew and Arabic came out ordered and joined on the rig (Wine's usp10); such runs don't add up piece by
piece. Rig: accented Latin (French, German, Polish, Czech, Romanian, Danish), Cyrillic, Greek, Japanese, Chinese,
Korean, Hebrew and Arabic in the Quick Start message box; the area name; the level-up screen; the side panels.

**Text boxes in the tiny font (s124).** FTopicBox (topicbox.cpp, constructor 0x614080: parent, x, y, w, h, font, colour,
leading; 17 callers) keeps width +0x24, height +0x28, the list of wrapped lines +0x99 (count +0x9D), font +0xB5, colour +0xB9,
leading +0xBD, margin +0xD1. Set text 0x6145C0 (thiscall, `ret 4`) empties the list and wraps the text into it through 0x619D20
at width − 2 × margin − 4; draw 0x6147B0 prints each line at the height of "W" plus the leading, the first baseline one line below
the top. 0x614430 and 0x6144F0 take ready lines. The wrap turns `[new]` and a literal `\r` into a newline, cuts at space, `-` and newline,
and a newline puts the word **before** it on a new line. The spell window's description (0x60B2C4) uses font 0, the 5-pixel one,
leading 4, and its text comes upper-cased from 0x60EA00. The mod hooks both routines and, for that box only (224 × 200, font 0), wraps the text again at the
largest height that fits (14 px × `size`, down to 8) and draws it at that height with leading 1, once the language has letters the
game's fonts lack (`own_font = "line"`: only a text that holds some). Some of the other callers compute their font `[?]`. `\n` in
SPELLTXT is moved behind the next word (`grim_text::build`).

## Picture fonts (gkernel 0x4E2220)

A second text routine, 0x4E2220 (cdecl: string, x, y, font, mode), draws titles, buttons and lists in letters cut
from a picture: font records of 0x22 bytes at `[0x6C3A54]` (+0 the picture's virtual buffer handle, +4 first and +5
last letter, +0xE × +0x12 cell size, +0x1A cells a row, +0x1E advance), one transparent blit (0x4DEA20) per letter,
upper-cased with the C library's `isalpha`/`toupper`, a letter outside the range drawn as a space; mode −1 keeps the
picture's colours, any other value draws every letter in that colour (shadow passes). Fastgraph's virtual buffers
by handle h: pixels `[0x6B9928 + 4h]`, rows `[0x6BA128 + 4h]`, row bytes `[0x6BA928 + 4h]`, bottom-up. The game's
palette: 256 × (r, g, b) at 0x6C3700 `[?]` (its copy for 0x625FE4; the colours read there matched the letters).

**The mod.** A string with letters outside ASCII is drawn letter by letter: ASCII letters by the original, one
call each; the others (upper-cased) by GDI at the cell's height, in the picture's colours read from its `A`: a rim
(the most frequent colour of the stroke pixels next to a transparent one, drawn one pixel around) and a fill (the
colour inside the strokes with the most count × brightness), centred in the cell's advance. Rig: the race list of
character creation (`HÜMÁÑ`, `DRÖW` ...).

## Upper and lower case

The game upper-cases with the C library's `toupper` 0x6312D7 (GString's upper case 0x4FBD30, the picture fonts,
typed words) and `tolower` 0x632C2D (both cdecl, `(int)(char)c`: bytes 0x80 and up arrive negative). In the C locale
they change a..z only. **The mod** (with a code page, below) maps the page's letters to their other case when the
page has it: `CHíáñG` on the rig became `CHÍÁÑG`.

## Text entries: the swap

The data pack's loader 0x565470 (cdecl: slot, priority → buffer; docs/re/data-pack.md) reads an entry into the
buffer at slot +0x1E when that is 0 and decodes it in place; the decoded text layout is canonical in all 77 text
entries (offsets in order, a NUL after each string, header word = the longest length), so a parsed entry writes
back byte for byte. Strings are fetched by 0x565E30 (type, entry, line, group: group −1 = absolute index, else the
group's first + line); textbase (0x60E7F0) copies every group's count when it is built, 0x60EE60 collects a
message's lines 1..count−1 and 0x61A260 cuts them into pages of six lines or at a `[pag]` line. Buffers come from
0x565910 (allocates, evicting entries 0x565A10 → 0x565980 while it fails) and go back with `free` 0x62B460; the
cache is never flushed (0x565870 at 50 000 loads only divides the age counters by 10). Slot +0xE is the size in the
pack, read again when an evicted entry is loaded anew.

**The mod.** After a fresh load of a text entry the language translates, the slot's buffer is taken out (+0x1E = 0,
so an eviction during the allocation can't free it), a translated copy (built once, `grim_text::build`) goes into a
buffer from 0x565910, and the English buffer is freed with 0x62B460; +0xE stays. Tables (MASTER, SPELLTXT, the
`.LST` pages ...) by index; a message (GAMETEXT, ID, SUPERID, RACEDESC, RACEENCY, the NPC files) is rebuilt: layout
codes stay, an empty msgstr in a translated message is left out, a paragraph that fits the entry's widest English
line (measured in our letters at 16 px; ID.TXT leaves out a few stray ones, below) is kept as written, else joined and wrapped to 95 % of it; a message with
more lines than the English moves to the end of the string table (label and lines; the group points there), so
every English index stays valid. Rig: the Quick Start message, replaced by a longer one, came out re-wrapped into
six-line pages; a pseudo-language of the whole export (every string about 40 % longer, accented, with Cyrillic and
CJK) played through Quick Start, character creation, a shop, a fight, a level-up, the Tabernacle and a meeting.

**The item text window (LOOK, s128).** 0x5903D0 joins the item's ID.TXT lines and opens the window 0x5068F0 (0x5070A0 builds it: 540 × 450, the
parchment picture 496 × 314, about 475 wide between its torn edges). Font 9, lines centred and printed as they are, never wrapped; 0x61A260 cuts them into pages of
250 / font height lines or at a `[pag]`, with arrows below. In our letters that font comes out about 1.45 times as wide as the 16-pixel measure: a line measured
281 is drawn 412 wide. ID.TXT's widest lines measure 477 (item 588), 459 (796), 390 (760), 315 and 281 (166), then 260 (99 % are at most 246, in a
stand-in measure with Georgia at 14 px); the first three run off the parchment in English too. `stray_lines` in `grim_text::build` leaves the widest one in 500 out of the entry's width.

**One byte a letter.** The game counts bytes as letters (three-letter abbreviations `Left(3)` 0x4FBBC0, fixed
fields, list widths of picture text = length × advance) and filters typed words with `isalpha` (0x49BBC0). A
language whose letters outside ASCII number 127 or fewer gets a single-byte code page by a fixed rule, so a letter
keeps its byte from one launch (and one edit of the files) to the next (`grim_text::codepage`): the first Windows
code page (1252, 1250, 1251, 1253 .. 1258) that holds every letter (the bytes Windows uses for that language, so
letters typed under a matching Windows locale, and Latin-1 typed under Proton for 1252, arrive as those bytes),
else a page of its own (Latin-1 letters at their own byte, the rest by code point into the free bytes, then their
other case while there is room). Byte 0xFF is never given out (the game's char −1; windows-1251's я moves to 0x98).
More letters (Chinese, Japanese) stay UTF-8: byte-cut screens then cut letters (the creation screen's three-letter
stat names showed one letter and a half on the rig) — accepted for those scripts. The page is handed to
`grim_runtime::text` so the other mods' panels read the game's strings right; it also records the English of
replaced table strings (fast-combat sorts combat lines by the English words). Rig: the whole-export
pseudo-language with more than 127 letters (UTF-8) played through the same spots and three fight rounds as the
code-page one, no crash.

## Topics and passwords

- **Topics** come from `NPCWORDS.MLB` (DBS entry 2), read straight from the pack file by the table loader 0x544570
  (thiscall: table, file name, offset or −1 → bool, `ret 8`) through 0x49B3C0, which fills the topic table: per
  record TAG, SYNONYMS (comma-separated words, upper-cased by 0x4FBD30 into a map word → topic), VERBOSE and BRIEF
  (what an NPC who knows the topic says), DISPATCH, KNOWLINK, KNOWINDEX, CONTEXT, NPCSKNOW. Layout: `MLB`, three
  bytes, three shorts, a dword, a short, a string (dword length, bytes), field and record counts, a type byte and
  name per field, a dword id and one string per field per record (`grim_text::mlb`). A typed line (0x49C140) is
  cleaned (0x49BBC0: letters and single spaces), split at spaces, upper-cased and looked up word by word in
  0x49BAB0 (stdcall, `ret 4`: word → topic, −1); the dialogue's keyword highlighting (0x5D9500) looks up its words
  the same way.
- **Passwords** (map action 45, docs/re/wiki-checks-world2.md): the typed word against each comma-separated field
  of a MASTER `@PASSWORDS` string.
- **The mod.** The export writes `NPCWORDS.MLB.po` (SYNONYMS, VERBOSE, BRIEF; ids `record × fields + field`). The
  table loader's hook builds a translated copy (translated synonyms added to the English ones, each also without
  accents; VERBOSE and BRIEF rebuilt as messages, CR LF line breaks), writes it to `mods\translation\.cache\`
  and has the loader read that file. A `@PASSWORDS` msgstr adds its answers (upper case, and without accents) to
  the English list. Rig (trace hook on 0x49BAB0, `GRIM_TRANSLATION_TRACE=1`): typing HAUPTMANN to Chiang, with
  Krone's synonyms given as `hauptmann,capitaine krone`, looked up topic 202, Krone's.

## The exe's labels

57 upper-case labels the code refers to (buttons, headings, screen names: BUY ITEM, EXIT BUY, IDENTIFY, LOADING,
MOUSE SPEED ...; `grim_text::exe::UI`, by address only) are exported as `EXE.po`, read from the player's exe. The
hooks replace a label where it is drawn and measured (print, width, picture fonts), a label ending in a space or `(`
also at the start of a short upper-case string (`LEVEL 3`); the exe's string and comparisons with it stay English.
Labels the game builds with sprintf from other pieces are not covered `[?]`. Rig: the shop's BUY ITEM, IDENTIFY,
EXIT BUY as KAUFEN, PRÜFEN, ZURÜCK.

## Limits (decided, s103)

- Typing letters outside ASCII under Proton is not possible on the rig (the C locale; Wine's Unix code page there
  is 20127, so even `eacute` typed nothing: ÉPÉE arrived as PE; docs/re/notebook.md). The typed line's filter
  0x49BBC0 (stdcall, `ret 8`) is replaced: it dropped every byte from 0x80 up; the replacement keeps them (and maps
  a typed 0xFF to the byte a Windows code page's 0xFF letter moved to), with the original's spacing. Translated
  synonyms and passwords are also added without accents and with letters and spaces only (DACCORD for D'ACCORD),
  so they can be typed on any keyboard. Rig (French, windows-1252, Krone's synonyms `capitaine,épée`): typed
  KRONE, CAPITAINE, EPEE and `capitaine  krone` all looked up topic 202; Chiang's translated greeting looked up
  CAPITAINE and ÉPÉE as 202 too (the highlighting path, upper case through the `toupper` hook).
- A word followed by punctuation (`L'ÉPÉE,`) is not a topic: the game splits dialogue at spaces only, for the English
  as well.
- The mods' own interface texts (side panels' headings, the character screen, the guide) stay English.
- Arabic and Hebrew: each line one run, a right-to-left paragraph when its first letter is right-to-left; the boxes
  keep the game's alignment (centred or left), no right alignment for a fully right-to-left translation.
- Labels the game builds with sprintf (`10 ITEMS / 0 IDED`) are not replaced.
- A plain line with one of its font's ornament bytes (the fight-box font's `* [ ] { } | ~`, the list font's `{ |`)
  keeps the game's font, so the fight box's "[ V E R S U S ]" and "* REMAINING *" differ from its translated lines,
  and a translated ornament line with an accent loses its figures (keep such lines ASCII); picture fonts (0x4E2220) still decide per
  string.
