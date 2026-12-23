# Reverse-engineering notes

How parts of Grimoire: Heralds of the Winged Exemplar work, written up while making these mods. The addresses are for
the current Steam build (Grimoire.exe 3.0.0.0, image base 0x400000); no other build was looked at.

| File | What it covers |
| --- | --- |
| [character.md](character.md) | attributes, the review screen's values, character creation, level-up, training |
| [combat.md](combat.md) | attacks, armour, resistances, conditions, the combat skills |
| [data-pack.md](data-pack.md) | the data file BUNDLE-Z.RSF: layout, decoding, text entries, item definitions |
| [items.md](items.md) | item records, identifying, stacks and merges, keys and locks, containers, power cells |
| [npcs.md](npcs.md) | the NPC table, meetings, recruiting and dismissing |
| [skills.md](skills.md) | the other skills, how skills train, crafts, shop prices, level-up points |
| [spells.md](spells.md) | how a cast works, saves, racial powers, broken spells |
| [spell-scripts.md](spell-scripts.md) | the spell-script language, keyword by keyword, and the script bugs |
| [spell-script-keywords.tsv](spell-script-keywords.tsv) | the 248 names of the spell-script language, as a table |
| [party-buffs.md](party-buffs.md) | party effects (Armorplate and the like): values, ticks, costs, icons; what wears off on a character |
| [starting-locations.md](starting-locations.md) | the five starts and their items |
| [maze-view.md](maze-view.md) | the 3D view: how the map's walls, doors and objects are picked and drawn |
| [panel-art.md](panel-art.md) | window borders, the DMI picture format (PAN files), the map icons |
| [guide-world.md](guide-world.md) | the world map: cells, areas, regions and the ways between them |
| [scene-script.md](scene-script.md) | the map's event records and the actions decoded so far |
| [crashes.md](crashes.md) | the map layout, the step onto a cell, three crashes |
| [explore-screen.md](explore-screen.md) | the exploring screen: icons, resting, character panels, item bar |
| [item-stats.md](item-stats.md) | the item definition record field by field, what ASSAY shows |
| [critical-items.md](critical-items.md) | quest items, CRITICAL ITEM LOCK, the TAKE/LEAVE window |
| [orders.md](orders.md) | combat orders: how they are given, stored and checked |
| [combat-timing.md](combat-timing.md) | pauses and animation waits in a fight |
| [text-drawing.md](text-drawing.md) | fonts, text entries, topics and passwords |
| [action-icon.md](action-icon.md) | the action icon on each character panel |
| [audio.md](audio.md) | sound, music and their volumes |
| [character-screen.md](character-screen.md) | the mods' own character screen and the game routines it uses |
| [data-slips.md](data-slips.md) | slips in the game's data tables |
| [difficulty.md](difficulty.md) | what DIFFICULTY LEVEL changes |
| [display.md](display.md) | display set-up, fullscreen, scaling |
| [escape-back.md](escape-back.md) | Escape, the game's screens, leaving and loading a game |
| [guide-reader.md](guide-reader.md) | the in-game guide's window and its pointer |
| [inventory-pages.md](inventory-pages.md) | the save's item list, item searches, pages beyond 100 slots |
| [inventory-switch.md](inventory-switch.md) | the equipment screen and the Inventory Workshop |
| [item-marks.md](item-marks.md) | item flag bits: junk and lock marks, ASSAY ALL, drops |
| [key-map.md](key-map.md) | keys on the exploring screen, screenshots |
| [keywords.md](keywords.md) | HIGHLIGHT KEYWORDS |
| [lethal-blow.md](lethal-blow.md) | the Lethal Blow check |
| [message-box.md](message-box.md) | message box and title card |
| [mouse.md](mouse.md) | mouse input and the cursor lag |
| [notebook.md](notebook.md) | the notebook mod, typing and code pages |
| [portraits.md](portraits.md) | how portraits are stored, picked and drawn |
| [quest-journal.md](quest-journal.md) | where quest state lives |
| [quest-slips.md](quest-slips.md) | quest-flag and NPC-script slips |
| [quick-equip.md](quick-equip.md) | equipping, item menus, keys on locks, hotspots in the 3D view |
| [rig-queue-static.md](rig-queue-static.md) | more event actions, and questions settled from the data |
| [side-panels.md](side-panels.md) | the side bars' frame, art and drawing |
| [side-panels-data.md](side-panels-data.md) | where party, journal, spell and map data live; the F3 map |
| [spell-window.md](spell-window.md) | the spell window, SPELLDAT, learning spells |
| [spells-s71-static.md](spells-s71-static.md) | seven special spells from the code |
| [spells-s71-r1.md](spells-s71-r1.md) | special spells tried in the game, part 1 |
| [spells-s71-r2.md](spells-s71-r2.md) | special spells tried in the game, part 2 |
| [split-stacks.md](split-stacks.md) | splitting stacks |
| [wiki-checks-chars.md](wiki-checks-chars.md) | races, classes, attributes: GPC.DBS |
| [wiki-checks-followup.md](wiki-checks-followup.md) | random encounters by area (cell byte +7), Destiny, vending machines and more |
| [wiki-checks-tables.md](wiki-checks-tables.md) | recipes and spell tables against the data |
| [wiki-checks-world1.md](wiki-checks-world1.md) | NPCs, map records, use-an-item events |
| [wiki-checks-world2.md](wiki-checks-world2.md) | event action numbers, quests, puzzles, caches |
| [findings/desktop-lag.md](../findings/desktop-lag.md) | the music fix on a real desktop |
| [findings/frame-cost.md](../findings/frame-cost.md) | where a frame's time goes under Proton |
| [findings/music-stall.md](../findings/music-stall.md) | the music restart in every frame, and silent music on Proton |
| [findings/startup.md](../findings/startup.md) | from launch to the main menu |
| [findings/walk-frames.md](../findings/walk-frames.md) | frames per step and turn |

Reading them:

- `[?]` marks something not decoded or not checked. Most of the rest was read from the code; where a note says "rig",
  it was also seen in a running game.
- "s36" and the like are working sessions, and numbers like 2.110 are items of the work plan. A "lane" is one line of work
  within a session, the "rig" the headless test set-up (`tools/test/`).
- "User" is the maintainer of these mods. `game-fixes`, `training` and other names in code style are the mods here.
- These are working notes, not a finished manual. Some draft texts for players describe the unmodified game.
- The notes and the code comments also mention files that aren't published: `docs/plan/`, `research/` (what players reported),
  the wiki pages behind the `wiki-checks-*` notes, and `tools/guide/`.
- The scripts in `tools/re/` read your own copy of the game: `rsf.py` (the data pack), `world2_map.py` (cells, event records, links), `region.py`
  (all about one region), `chars_gpc.py` (races and classes) and more; each prints its usage. Run them with `python3 -I`.
- Findings by others are credited where they stand. Paul (GitHub `gith-pb1981`) found the source of the picture margins, several
  map fields, the order of the movement checks, and how a save's changed records rebuild the map.
- No game files are included.
