# Bugs fixed

Every bug in Grimoire: Heralds of the Winged Exemplar (Steam build 3.0.0.0-R) that these mods fix or work around,
with the mod and setting that does it and the release it first shipped in. Community numbers (B1, R7, …) refer to
the reports collected from the Steam and GOG forums. Features (key rebinding, split stacks, faster combat, …) are
not listed here; see the release notes for those.

## Game bugs

| Bug | Fixed by | Since |
|---|---|---|
| HIGHLIGHT KEYWORDS works backwards: UNDERLINE marks nothing, NONE marks keywords (B23) | `game-fixes`, `keyword_setting` | 1.1.0 |
| Spellbooks identified in a shop can't be scribed ("FAILED TO ID"): IDENTIFY marked only the copy, not the item type (B8) | `game-fixes`, `shop_identify` | 1.2.0 |
| The workshop's MERGE skips same-item recipes (25 ft + 25 ft fishing line; MegaBrew I..IV) (B11) | `game-fixes`, `workshop_recipes` | 1.2.0 |
| The game menu and the quest notes keep the 3D view's arrow pointer instead of the normal one | `game-fixes`, `cursor_reset` | 1.4.0 |
| A single arrow, bolt or dart on the item bar shows its charges as a count ("12" for one arrow) (B11) | `game-fixes`, `ammo_stacks` | 1.5.0 |
| Escape doesn't close the action pop-up list or the equipment screen | `escape-back` | 1.0.0 |
| Fullscreen can't use monitors over 2048 pixels wide, switches the desktop mode, scales nearest-neighbour only, and blocks Alt-Tab (B1, B3) | `fit-screen` | 1.1.0 |
| Loading spends most of its time in debug-build checks (launch 9.4 s → 5.5 s) | `fast-load` | 1.5.0 |
| The cursor trails behind fast (1000 Hz) mice (B4): the game handles one queued mouse move per frame, so moves pile up whenever a frame is slower than the mouse (the cause found in the code; the lag itself not reproduced, no Windows test) | `game-fixes`, `mouse_moves` | 1.6.0 |
| The music slider also gives Windows' MIDI device a garbled volume (about 20 % at 100; on Windows it may act on the game's own volume, not confirmed) (B10) | `game-fixes`, `music_volume` | 1.6.0 |
| Moving the effects slider doesn't change sounds already playing (B10) | `game-fixes`, `effects_volume` | 1.6.0 |
| A thrown dart, lead ball or Krakkler whose spell goes off on a hit also "uses" the stack: at 0 charges one more leaves the stack (a Quick Start lead ball costs two per hit) | `game-fixes`, `thrown_ammo` | 1.7.0 |
| The last power cell on the item bar shows its leftover charges ("99") as a count | `game-fixes`, `ammo_stacks` | 1.7.0 |
| Suffocate never kills: its spell script has a broken line, so the spell stops before the kill and says "NO EFFECT!" (rig: the fixed script now reaches the target's Air save; a kill not yet seen) | `game-fixes`, `spell_scripts` | 1.8.0 |
| Detect Invisible and Drain Cloud do nothing, Glory Trumpet doesn't cure fear, Power Nimbus doesn't restore magic, Cosmic Gate and Holy Word kill without their "BANISHED!" message: each spell's script stops at a misspelt or unknown word (rig: Drain Cloud runs to its end with the fix, drain message chosen; off it stops silently) | `game-fixes`, `spell_scripts` | 1.8.0 |
| Spells meant to raise or lower morale (Glory Trumpet, Power Nimbus, Crypt Clarion, Comet of Doom, Magic Drink) name a MORALE condition that doesn't exist; the condition is SPIRIT (checked against the data, not in play) | `game-fixes`, `spell_scripts` | 1.9.0 |
| Magic Drain raises the caster's maximum spell points on every cast, and Life Drain the maximum hit points on every hit; now the drained points refill only up to the maximum (rig: Magic Drain refilled 10 → 17 of 17, the maximum stayed 17) | `game-fixes`, `spell_scripts` | 1.9.0 |
| Revealer Mist (a monster spell) does nothing: its script names an unknown condition; now it takes invisibility away, as Detect Invisible does. Shrill Sound never shatters crystal creatures: a missing bracket stops its script (both checked against the data, not in play) | `game-fixes`, `spell_scripts` | 1.9.0 |
| Racial powers of created characters (Aeorb Mind Flay, Vamphyr Charm, Saurian Stinking Bile, Leonar Dread, Drake Firebreath) are cast at power 1 for good, while NPCs who join get the race's full power; now each cast uses the power that does the most for the character's racial skill, up to the race's maximum and what vitality pays (rig: Quick Start's Galen, skill 5, casts Mind Flay at power 4) | `game-fixes`, `racial_power` | 1.9.0 |
| The racial skill behind those powers never improves: the game has no training for it. Now it trains with use like the casting skills (rig: skill 5 → 6) | `game-fixes`, `racial_skill_training` | 1.9.0 |
| Conditions change the wrong stats: Encumbrance halves CON instead of SPE and AGI, Fear cuts MET, Berserk adds +75 System resistance instead of raising STR and SPE, and Poison, Charm, Disease, Insanity and Paralysis can make a skill known or unknown (each modifier was stored by the condition's number instead of the stat's) | `game-fixes`, `condition_modifiers` | 1.13.0 |
| Every race but Giants gets old age 90; the races' own old ages (Human 70, Rhattu 40, Drow 180, … Vamphyr 16000) were never used (an inverted test). Saved characters get theirs at the next new year | `game-fixes`, `old_age` | 1.13.0 |
| Hold Monsters, Hold Beasts and Hold Undead curse the target instead of holding it (the script passes the Paralytic resistance number, which as a condition is Curse); Hold, Beholden and Dragon Control put their "IS HELD!" text on Curse | `game-fixes`, `spell_scripts` | 1.13.0 |
| Mental Law and Universal Law never raise mental skills (the script's MENTAL is the resistance, not the skill group) | `game-fixes`, `spell_scripts` | 1.13.0 |
| Aquagenesis never summons: it asks for "no kind of monster" | `game-fixes`, `spell_scripts` | 1.13.0 |
| Ventriloquism never confuses or frightens: its test reads `(save failed & IQ) > 15`, never true | `game-fixes`, `spell_scripts` | 1.13.0 |
| Crypt Clarion and Comet of Doom ignore the target's save and hit exactly the targets with IQ below 20; Summon Elemental, Hellspawn and Undead always succeed for a monster caster of the matching kind (operator precedence in their scripts) | `game-fixes`, `spell_scripts` | 1.13.0 |
| Death Cloud kills golems and Suffocate kills elementals, which both scripts meant to exempt (a race or subtype test where the type was meant) | `game-fixes`, `spell_scripts` | 1.13.0 |
| The item bar's double-right arrow from the last page stores position 100, one past the last cell (shown as cell 0, so no visible effect found) | `game-fixes`, `item_bar_wrap` | 1.13.0 |
| Invisibility, Blink and HIDE work backwards in combat: an attacker who sees through them can't strike the target, one who doesn't can, and True Seeing makes concealed foes harder to hit (rig: monsters held hidden were struck only by a party that failed to see them; fixed, the reverse) | `game-fixes`, `concealment` | 1.13.0 |
| Vitality falling below 10 % of its maximum never made the Constitution check against collapsing; only 0 did (the test compared with the value just set) | `game-fixes` (always on) | 1.14.0 |
| METABOL.DBS (how fast each condition wears off or regenerates) was read with rows one byte short, so most conditions got a neighbour's pace (Disease wore off 12× too fast for a Barrower). Saved characters get the right values when a game loads (since 1.15.0 also their Magic regeneration and Charm, and the Quick Start party's) | `game-fixes`, `metabol_rows` | 1.14.0 |
| Any Curse, or Encumbrance of 60 % or more, lost every turn in combat: the save was against a resistance nobody has. Now the turn is lost with a chance equal to the condition's percent | `game-fixes`, `curse_encumbrance_turns` | 1.14.0 |
| Silence stopped talking and monsters' spells, but not a party member's spells (SPELL in and out of combat, Autoheal); SPELL and AUTOHEAL now also show greyed in the action list | `game-fixes`, `silence_blocks_spells` | 1.14.0 |
| Evasion did nothing: a retreating combatant could never be struck, so its Evasion test never ran. Now a foe strikes it when its d(Agility + Evasion) falls short of the foe's Agility | `game-fixes` (always on) | 1.14.0 |
| Berserk extra sets of attacks went only to Berserk characters without the Berserking skill (an inverted test) | `game-fixes` (always on) | 1.14.0 |
| Blows on party members nearly always hit the Lower armour (shown as "Chest"), sometimes the Upper, never Head, Arms or Feet; the name didn't match the armour piece. Now a fixed spread (Upper 30 %, Lower 30 %, Arms 15 %, Feet 15 %, Head 10 %), named by the piece hit | `game-fixes`, `hit_locations` | 1.14.0 |
| An equipped weapon's to-hit bonus counted twice, once inside the capped to-hit bonus and once more on top (monsters' weapons too) | `game-fixes`, `weapon_to_hit_once` | 1.14.0 |
| Crypt Clarion, Devil Wind, Dread, Comet of Doom and Ventriloquism cut the fear they cause by the target's Cold resistance (the script names FEAR, which as a resistance number is Cold); now Mental | `game-fixes`, `spell_scripts` | 1.14.0 |
| Comet of Doom hit monsters of low intelligence, which its description says it spares; it now needs a failed save and IQ 20 or more | `game-fixes`, `spell_scripts` | 1.14.0 |
| Summon Undead, Summoning II and Summon Elemental turned their summons hostile when a second roll was below the caster's skill, so better casters backfired more; now above the skill, as Summon Hellspawn and Aquagenesis have it | `game-fixes`, `spell_scripts` | 1.14.0 |
| Summon Elemental (the spell the Sack Of Elementals casts) did nothing: its spell record sends it to the special-spell handler, which has no case for it. Now cast as the summon it is: elementals join the party, or turn hostile on a backfire | `game-fixes`, `spell_scripts` | 1.14.0 |
| Revealer Mist did nothing: its spell record sends it to the special-spell handler, which has no case for it, so a monster casting it paid the Magic and nothing happened. Now it strips the party's invisibility like Detect Invisible | `game-fixes`, `spell_scripts` | 1.15.0 |
| Revealer Mist reached one party member per cast and per round of its mist: its script, alone among the cloud spells, sets no number of targets. Now the whole party, like Detect Invisible | `game-fixes`, `spell_scripts` | 1.16.0 |
| Monsters answering the party's spells (Detect Invisible or Revealer Mist against Invisibility, a cure against Silence) drew one of the party's recent spells but then read the entry past the list, so they answered a spell nobody had cast (always Sonic Shield on the test rig); now they answer the one drawn | `game-fixes`, `spell_scripts` | 1.15.0 |
| A fight never held more than three monster groups: the game made room for a fourth and then put nobody in it, so a summon that turned hostile said "NOTHING APPEARS!" and encounters never brought a fourth group | `game-fixes`, `monster_groups` | 1.15.0 |
| The action icon's right-click list offered every action, also those the icon showed grey (a Blind character's LOOK and EQUIP, a sleeping one's everything); now it greys what the icon greys, and a grey entry can't be picked | `game-fixes`, `action_list_grey` | 1.15.0 |
| A click on a grey action icon still performed EQUIP (Blind or Berserk), SPELL (Lycanthrope) and Autoheal (Berserk); the other grey actions were refused. Now every grey action is refused with the game's "IN NO SHAPE TO" line, from the icon, its list and the action keys | `game-fixes`, `action_list_grey` | 1.16.0 |
| Stepping or falling into a cell that belongs to no area crashed the game: the Skulheim pier's water, the pit behind the Alien Barracks' broken glass (B20), pits in the Tower of Knossos and one spot in the Mystic Forge. Such a cell now takes the area the party came from, so a pit is a fall and water is water (rig: the pier, the Knossos pit and the broken glass crashed before and end normally now; which spot the "Sheela's location" report meant is not certain) | `game-fixes`, `missing_area_cells` | 1.16.0 |
| Mistral and Medea (raised from their bones) and Kroondergraf could never be met again after a talk ended without them joining or after they were dismissed: the game said they went home, and they never arrived (B25; their NPC data lacks the way back the other NPCs have). Now they come back as the others do, saved games included | `game-fixes`, `npc_return` | 1.16.0 |
| Monsters casting Curse, Insanity, Nausea, Web, Beholden, Acid Splash or Firebreath showed "@SPELLTAG" instead of a cast line: those spells have no cast text. Now "[monster] CASTS [spell]" | `game-fixes`, `spell_scripts` | 1.16.0 |
| A SHIELDing character who could not act (asleep, paralysed, unconscious, dead) still took the blows meant for the character they shielded (B18). Now the guard has to be able to act, as when guarding themselves (rig: asleep guard; the dead guard by the code) | `game-fixes` (always on) | 1.16.0 |
| The workshop's ENCHANT said it needs Devotion 32 and then enchanted anyway. Now below 32 it stops there | `game-fixes`, `enchant_devotion` | 1.16.0 |

## Wine / Proton problems

| Bug | Fixed by | Since |
|---|---|---|
| Slow, laggy mouse: Wine's DirectMusic reports the music as stopped, so the game restarts it and sleeps 200 ms every frame (B4, B7) | `music-fix` | 1.0.0 |
| 40 frames a second while walking: every frame copied the whole screen through Wine's slow scaler | `fast-blit` | 1.0.0 |
| Turns and side-steps jump instead of animating (the game relied on Windows' 15.6 ms timer tick) | `smooth-turn` | 1.0.0 |
| No music at all under Proton (B7): Wine ignores the game's request to load the music's instruments (`GUID_Download`) and leaves the drum kit out of MIDI files, and a Proton prefix has no General MIDI instrument set | `music-fix` (instruments loaded), the manager (`gm.dls` into the prefix) | 1.7.0 |
| Music sounds like several songs at once under Proton: at every track change (area, fight, menu) Wine's DirectMusic dropped the old track's pending note-offs, so some of its notes (sustained strings) played on for the rest of the session | `music-fix` | 1.11.1 |
| Our own music-fix (1.7.0 to 1.15.0) reloaded the music's instruments through Wine's band code at every track start under Proton: each track change kept another copy of the instruments (memory grew over a session), and one test run crashed in Wine's synthesizer at an area change (cause not pinned down). Now each instrument is loaded once per session | `music-fix` | 1.16.0 |
