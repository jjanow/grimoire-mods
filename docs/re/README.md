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
| [starting-locations.md](starting-locations.md) | the five starts and their items |

Reading them:

- `[?]` marks something not decoded or not checked. Most of the rest was read from the code; where a note says "rig",
  it was also seen in a running game.
- "s36" and the like are working sessions, and numbers like 2.110 are items of the work plan.
- "User" is the maintainer of these mods. `game-fixes`, `training` and other names in code style are the mods here.
- These are working notes, not a finished manual. Some draft texts for players describe the unmodified game.
- The notes and the code comments also mention files that aren't published (other notes and a table in `docs/re/`,
  `docs/findings/`, `docs/plan/`, `research/`, and the scripts in `tools/re/`).
- No game files are included.
