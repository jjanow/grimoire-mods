# Quest journal: what the game tracks (s57, analysis only)

The question: is a journal of quests given, open and done worth building? Static analysis of the current
build (Ghidra, a project of Grimoire.exe) plus the shipped NPC scripts (`NPCnn.CS`, read in scratch through `tools/re/rsf.py`;
no script text in the repo).

## What the game has: Quest Notes (F4, 0x58E5B0)

- Window built by 0x50AED0 ("Quest Notes", Journal.cpp); state object 0x5096D0. A list "Area, Map%, Notes" with
  three tabs: **Locations** (areas the party has seen, byte list at game +0x8C8A, names `@CHKPOINTS`), **Encounters**
  (NPCs met, 64-bit set at game +0x8C82) and **Items** (Super ID entries). The Notes column is the number of journal
  entries for that row (0x5F6D10(row, tab)); a row opens its entries' texts under "Source of Information" (0x50A2D0).
- **Journal entries:** game +0x21E0, 2000 records of 5 bytes: word +0 text id, word +2 owner (area, NPC or item),
  byte +4 & 3 kind (tab: 0 Locations, 1 Encounters, 2 Items, as 0x50A8C0 reads them). 0x56E6A0(text, owner, kind)
  adds one once (0x5F6E20 looks it up, 0x5F6EE0 stores it), plays sound 0xC5 and shows "NEW ENTRY IN QUEST JOURNAL"
  (`@GENERAL` 4). Scripts add entries with `QuikLog(int logentry)` (prototype at 0x68685C, registered in 0x4CEA00);
  which owner and kind QuikLog passes `[?]` (not traced: the wrapper comes through an AngelScript function-pointer
  struct).
- **Statistics page** (0x509D00, `@STATISTICS`): party name, gold, global map %, secret %, NPCs encountered (the
  +0x8C82 set), monsters encountered (256-bit set at +0x8C62), monsters killed, items identified, and **"MiniQuests
  Completed:"** followed by the name of each completed one: `@MINIQUEST`, 10 entries, from a 10-bit word (+6 of the
  object passed as the window's fourth argument `[?]` which object). That is the game's only done-list, and it lists
  done ones only.

So the game keeps what the party was told, filed by place, NPC or item, and a count of ten mini-quests. Nothing
marks an NPC's task as open or done.

## Where quest state lives

- **Journal entries** (above): the scripts' `LOG_` constants, 92 distinct ids in 9900s of GAMETEXT, about 95
  `QuikLog` calls. Some are assignments (Shrike's three missions log `LOG_ASSIGNED_*_QUEST`), many are NPC
  summaries or hints. An entry present = the party was told.
- **Per-NPC flags:** script `Set`/`Get`/`Clear` on the bitset at NPC record +0x90 (NPC table at world +0x222,
  0x94 bytes each, saved; difficulty.md). Names are script constants only (`Flag_Told_About_Mission_1 = 9`,
  `Flag_Solved_Mission_1 = 11` in Shrike's script), so a tracker needs a hand-made table of NPC number + bit.
  Quest-shaped flags (told/offered/accepted/solved/completed/rewarded) appear in about 25 of the 64 scripts;
  about 40 have an `OnGiveItem` handler (fetch quests).
- **Globals:** `GetGlobal`/`SetGlobal(int flagindex, bool)` (prototypes 0x686EEC / 0x686EB8); 57 named
  `cGLOBAL_*` in the exe (killed X, rescued Y, restored Z), 34 used by NPC scripts, `SetGlobal` only 14 times
  there; the rest are set by map events or code. Storage `[?]` (not traced).
- **Mini-quests:** the 10-bit word above.

## Feasibility

- **Reading** the state is cheap: all of it is in the world object and saved with the game.
- **The cost is the quest table:** for each quest a title, a "given" test and a "done" test (journal entry,
  NPC bit, global or item held), written by reading the scripts and the map events, then checked in play.
  Rough size: 40 to 60 quests (Shrike 3, Khan Raji several, Captain Krone, Boondoggle, the White Owl, the
  map-event globals), each read off a script; map-event quests have no "given" marker and need the map events
  read (scene-script.md) or a "done only" row.
- **UI:** a page drawn like the notebook's (its overlay and loop, notebook.md) beats a fourth tab in 0x50AED0.
- **Spoilers:** the game has a journal-hints setting (message-box.md); a tracker should show a quest only once it
  has been given and follow that setting.
- **Demand:** no player request for a quest tracker found in research/ or the scraped posts (the 2017 asks about the
  journal were fast scrolling and closing it with Escape or a click outside).
