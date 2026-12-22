# The data pack BUNDLE-Z.RSF (s17, 2026-12-07)

Read by ResPack.cpp. Public readers: `crates/manager/src/gametext.rs` (text)
and `crates/art/src/art.rs` (art); both read the XOR keys from the player's own exe. Checked by decoding: the item table holds exactly 1 024 records of 0x72 bytes and every MASTER.TXT string reads as text.

- **Open** 0x564A20: a 0xB4-byte header (copyright banner text first). Word +0xA6 = number of resource types,
  +0xA8 = number of entries. Then the type table (8 bytes each: name of up to 6 characters, e.g. `ITM`, `TXT`,
  `DBS`; word +6 = index of the type's first entry; the types' entries are consecutive), then the entry table
  (0x1A bytes each, kept in 0x22-byte slots in memory at *(0x6C5008): name of up to 13 characters (`RPGITEMS.DBS`),
  byte +0xD flags, dword +0xE size, dword +0x12 file offset). 44 types, 3 326 entries.
- **Type numbers** the code uses (e.g. 0x13 for the item table) are mapped to the type table by name once at
  start-up (0x564D70 → 0x565B50, array at *(0x6C500C)).
- **Load** 0x565470: reads the entry (cached in memory; every 50 000 loads the age counters are divided by 10, nothing is freed; a buffer goes only when an allocation fails, 0x565A10, s103), then decodes it:
  - flags bit 4 clear (0x565140): XOR with key `size % 4`;
  - flags bit 4 set (0x5651F0, the text files): `word ?; dword n at +2; word m at +6`, then n × (word length,
    dword offset) and m × 8 bytes of groups, then the strings; each string is XORed on its own with key
    `length % 4`.
  - Keys: four 64-character hex strings, pointer table at 0x6B5620.
- **Records** 0x566340(type, entry within type, record size, index) → address (cdecl); 0x5663C0 copies one out.
  0x4280A0(id) copies an item definition into its `this` (thiscall, `ret 4`; s34: not a plain lookup); 0x566340(0x13, 0, 0x72, id) (cdecl) returns its address.
- **MASTER.TXT** (`TXT` entry 0): 93 groups `@NAME` (first string of the group is its name), 5 364 strings. Item
  names are group `@ITEMS`, indexed by item id (0 = the group name). The console cheat words are `@CHEATS`,
  stored reversed (see docs/re/items.md, "Test recipe").

## Text entries and the text export (2.106, s102)

- 77 text entries, all with flags bit 4: the 13 of type `TXT` (MASTER.TXT, GAMETEXT.TXT, CREDITS.LST,
  STORY.LST, HELP.LST, REGO.LST, ID.TXT, SUPERID.TXT, SPELLTXT.TXT, LOGFLAGS.TXT, RACEDESC.TXT, LOCKHINT.TXT,
  RACEENCY.TXT) and the 64 of type `NTX` (NPC000.TXT..NPC063.TXT). No other type uses the text layout.
- Header word +0 = the length of the longest string in the entry (true in all 77): 41 in GAMETEXT, 38..39 in the
  NPC files, 203 in MASTER, 431 in SPELLTXT. Groups are (dword first string, dword count); the first string
  of a group is its label (`@00001`, `@ITEMS`). GAMETEXT starts with an ungrouped `*GAMETEXT`; the NPC files end
  with group `@09999` = `*ENDTEXT` plus empty strings; NPC000, 008 and 063 hold only `*ENDTEXT`. 97 strings are
  empty: 79 in the `@09999` tails, 18 in MASTER (gaps in index tables); none inside a narrative message. All text is ASCII; no tabs or line breaks inside strings.
- Counts (s102, matching s83): GAMETEXT 18 369 strings in 2 649 groups, MASTER 5 364 / 93, ID 4 442 / 1 024,
  SUPERID 4 553 / 1 024, the NPC files 18 323 in all; 52 627 strings, 52 530 not empty.
- Markup inside strings: `[pag]` (3 801), `[new]`, `[sub]`, `[tgt]`, `[itm]`, `[des]`, `[npc]`, `[tag]`, `[num]`,
  `[act]`, `[val]`, `[sal]`, `[gpc]` (filled in by the game), and `<B>`, `<BC>`, `<H>`, `<HC>`, `<S>`, `<C>`, `<I>`
  (layout of the .LST front-end pages; `<I>` names a picture).
- No topic keyword list in the NPC files: their groups are numbered messages only. The words an NPC answers to are
  the SYNONYMS of `NPCWORDS.MLB` (s103, docs/re/text-drawing.md "Topics"); MASTER `@NPCTRIGS` holds WHO, WHAT, ...
- **Export** (`grimoire-mods export-text`, `crates/manager/src/gametext.rs`): reads the keys from the exe (supported
  build only), decodes every text entry and writes one gettext file per entry (`npc/` for the NPC files) with
  msgctxt `ENTRY:index` (the string's index in the entry, the id an import maps back by), the English as msgid
  and an empty msgstr; empty strings are left out. Marked DO NOT TRANSLATE (msgstr = the English): group labels
  (7 877), `*GAMETEXT` / `*ENDTEXT` (74), strings that are only a layout code (4 246), `<I>` picture names (2),
  MASTER `@CHEATS` and `@PASSWORDS` (63, compared with typed input). Marked PROBABLY DO NOT TRANSLATE `[?]`,
  msgstr left empty so a wrong guess stays visible: MASTER `@NPCTRIGS` (26) and `@GLOBALS`, `@SCENES`, `@SEFX`,
  `@LIGHTING`, `@LOGICFLAGS` (545, read like internal names). Header `X-Grimoire-Kind`: `messages` (GAMETEXT,
  ID, SUPERID, RACEDESC, RACEENCY, the NPC files: a group is one message wrapped by hand, the import joins and
  re-wraps it) or `table` (the rest: standalone strings). An empty msgstr keeps the English, except in a
  message file's group where some string that `no_translate()` passes (not marked DO NOT TRANSLATE or
  PROBABLY) has a non-empty msgstr: there an empty msgstr is an empty line (rule for the import, also in the
  README). A re-export into the same folder stops if a file there (read as bytes, any encoding) holds a
  non-empty msgstr that is neither its msgid nor what the fresh export writes (a translation). `*ENDTEXT` ends
  every entry: ungrouped in NPC000/008/063, the last string of the last group elsewhere (MASTER has two).
  `uninstall --purge` leaves `mods/translation/export/` behind (purge reaches one folder level, install.rs). Checked s102 against a second reader on
  the real file: all 52 530 strings equal, all 77 files read by a PO parser (Babel); a re-run rewrites, an edited msgstr stops it. Since s103 (2.79)
  the export also writes `NPCWORDS.MLB.po` (the topics) and `EXE.po` (the exe's labels), and MASTER `@PASSWORDS` is
  translatable (answers added to the English ones). The import (the translation mod, the rules in `crates/text`):
  docs/re/text-drawing.md.

## Item definition (0x72 bytes; fields seen in s17)

- word +0 flags: bit 6 = used up when its charges run out (the stack's next item then gets new charges, a
  random count between bytes +0x65 and +0x66); bit 9 = stacks by quantity (merge adds item byte +3).
- word +0x20 bit 15: merges by charges (merge adds item byte +2). Rations, Baldercake, Rod of Nightmares,
  "Invisibility" potion.
- byte +7: item class character (`"` spellbook, `$`, `<`, `!`, `,` container: see 0x56E7B0, 0x56CCE0).
- shorts +0x43..+0x49: four recipe partners (item ids); shorts +0x4B..+0x51: their products; bytes +0x53..+0x56:
  the skill (`@SKILLS` index, 0 = none; s34 correction, earlier read as a tier), +0x57..+0x5A: the value
  needed (docs/re/skills.md, MERGE recipes). Same-item recipes in the data: Fishing Line 25 ft + 25 ft → 50 ft,
  50 + 50 → 100, 75 + 75 → 100, and MegaBrew I..IV → the next MegaBrew (other recipes not listed).
- short +0x68: charge regain period (-1 = charges never drop when used `[?]`).
