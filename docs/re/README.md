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

Reading them:

- `[?]` marks something not decoded or not checked. Most of the rest was read from the code; where a note says "rig",
  it was also seen in a running game.
- "s36" and the like are working sessions, and numbers like 2.110 are items of the work plan.
- "User" is the maintainer of these mods. `game-fixes`, `training` and other names in code style are the mods here.
- These are working notes, not a finished manual. Some draft texts for players describe the unmodified game.
- The notes and the code comments also mention files that aren't published (other notes in `docs/re/`,
  `docs/findings/`, `docs/plan/`, `research/`, most scripts of `tools/re/` and all of `tools/guide/`).
- Two scripts read the map from your own copy of the game: `tools/re/world2_map.py` (cells, event records, links) and
  `tools/re/rsf.py` (the data pack, which the first one needs). Run them with `python3 -I`.
- No game files are included.
