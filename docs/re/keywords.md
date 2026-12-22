# HIGHLIGHT KEYWORDS works backwards (s16, 2026-12-07)

Community B23 (research/community-issues.md): the underlines appear when the setting is NONE.

- **Option table** (built at 0x675F50, entries at 0x6C27B0 of three fields: game.cfg field number, value list,
  label; the label printed after its number and list in the decompile). The field number is the index into the
  game.cfg record at 0x6C34C0 (FULLSCREEN 1 → +4, SCALE WINDOW 2 → +8, matching the display init). HIGHLIGHT
  KEYWORDS is field 0xB → 0x6C34EC.
- **Value lists** in .data (file offset = VA − 0x6B3000 + 0x2B1800), entries of 0x44 bytes: value, the value a click
  moves to (s51, critical-items.md; not a default flag), name; −1 ends the list. 0x6B4090: 0 UNDERLINE, 1 NONE. (0x6B3FC0 is TABLET ROBBERS: 0 INACTIVE,
  1 ACTIVE.)
- **Use:** only two routines read 0x6C34EC, 0x5D98C0 and 0x5D9E70 (rpggamec.cpp, text output; called from
  0x5E3860 ← 0x5E34E0 and 0x5D9D10 ← 0x4D4150/0x4D4180/0x4D41B0). Each, per line of text, calls the keyword
  marker 0x5D9500 **only when the field is 1** (`cmp dword [0x6C34EC], 1` at 0x5D9B31 and 0x5D9FE6). 0x5D9500
  splits the line into words, looks each up in the keyword table (0x49BAB0), and for a match without flags
  0x13, 0x19, 7, 8, 9 replaces the word with a marked form (0x4FADB0). So UNDERLINE (0) marks nothing and NONE
  (1) marks keywords: backwards, as reported.
- **Fix** (`mods/game-fixes`, `keyword_setting`): the compared value becomes 0 (the immediate byte at 0x5D9B37
  and 0x5D9FEC).
- **Not seen in game** `[?]`: the Quick Start message pages don't pass through these routines (identical pixels
  with the fix on and off, s16); which screens do (NPC talk, descriptions?) is not traced.
