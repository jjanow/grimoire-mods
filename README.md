# grimoire-mods

A mod loader and mods for **Grimoire: Heralds of the Winged Exemplar** (Golden Era Games, Steam app 650670), for
Windows and for Linux (Proton), and for Macs running the Windows game in a Wine wrapper (CrossOver, Whisky,
Wineskin; untested on a real Mac).

**Questions, ideas, or just retro RPG talk?** Join the Discord server
[Disassemble Your Party](https://discord.gg/EWZm3q2znf).

Status: **v3.18.0 released** (two optional mods: Astral Vision sees what is hidden, and the seven unused monsters appear) ([Releases](https://github.com/jjanow/grimoire-mods/releases)): the loader, the
manager app and the thirty-two mods below, tested under Proton on Linux. More fixes are planned (see the end of the mod
list).

## Screenshots

The 4:3 pictures were taken with the screenshot key (Pause), at the game's own 1024×768. The wide ones show the
whole screen with fit-screen and side-panels (1920×1080, and 1504×768 for the character screen, where the picture
is at its own size), reduced to 256 colours.

![The exploring screen on a 1920×1080 monitor: the party panel with LEVEL UP beside Zoltan and Agatha, the area map, the message log, the area's notes and the quick-use bar with potions, and "ZOLTAN CAN GAIN A LEVEL" on the message line](docs/images/side-panels.png)

**Side panels** on a wide screen: the party, the map, the messages, the area's notes and a quick-use bar in the
black bars. With game-fixes a level-up waits for you: the panel marks LEVEL UP and the character levels when you
open them.

![The character screen's EQUIPMENT tab: Flint on a figure with all ten places, the party's items in category tabs, the AUTO-STACK, SORT and SPLIT buttons with the pointer on SPLIT and its help in the right bar, and the party's cards on the left](docs/images/character-equipment.png)

**Character screen** (I): the party's items in category tabs, with pages past the game's 100 slots, AUTO-STACK,
SORT and SPLIT, search and filters; drag items onto the figure; the item under the pointer compared with what's worn.

| | |
| --- | --- |
| ![The character screen's WORKSHOP tab: FORGE, SHARPEN, POISON, ENCHANT and MERGE with the skill each needs, a MERGE started with Woundwort and the items it combines with framed in gold](docs/images/character-workshop.png) | ![The character screen's CONDITIONS tab: Poison, Protection and MagicShield lit with their strength, the sixteen resistances, and the tip for Poison in the right bar](docs/images/character-conditions.png) |
| **Workshop tab**: FORGE, SHARPEN, POISON, ENCHANT and MERGE by the game's rules, and what an item merges with. | **Conditions tab**: all thirty conditions and the resistances; point at one to see what it does. |
| ![An item tooltip on the item bar: the Broadsword's weight, value, damage and attacks, and what it changes for each character who could wear it](docs/images/item-tooltip.png) | ![The opening message of a new game in French, with the area name "Bois de Ronceverte" under the view](docs/images/translation.png) |
| **Tooltips** (info): rest the pointer on an item, a button or a stat; an item is compared with what each character wears. | **Translation** (3.3.0): the game in another language from `.po` files; here a short French sample made for this picture. |
| ![The PARTY ORDERS window in a fight: every character's order in one list, with EVERYONE FIGHTS, SAME AS LAST ROUND, the casters' last spells and saved plans](docs/images/party-orders.png) | ![A wizard's level-up on the review screen, with the tooltip for the skill points icon](docs/images/level-up.png) |
| **Party orders** (P in a fight): the whole party's orders in one window, presets and saved plans. | **Level-ups** (2.0.0): unspent skill points are kept and add up; the tooltips explain the pools. |
| ![The notebook open over the exploring screen, with two lines of notes and a position stamp](docs/images/notebook.png) | ![The grimoire-mods manager app: the mods listed with their on/off switches, and the side panels page with its panel order and the quick bar's list of values open, the default marked](docs/images/manager.png) |
| **Notebook** (2.0.0): press N for your own notes; Ctrl+L stamps where the party stands. | **The manager app** installs, updates and configures everything (Windows, Linux and Mac; it offers new releases when it starts). Each mod has its own page, with every setting explained and a list of the values where a setting has fixed ones; a search box finds settings by any word. |

## The loader

A small proxy DLL (`version.dll`) dropped next to `Grimoire.exe`. It checks that the game build matches before it
patches anything, changes no game file on disk, and keeps its settings in `mods/grimoire-mods.toml` (one section
per mod) and a log in `mods/loader.log` (the two runs before are kept as `loader.1.log` and `loader.2.log`, older
ones deleted, at most 1 MB a run; since v1.10.0). A mod that fails to start is switched off and undone; the game keeps
running. When the game crashes, the loader first writes what happened, where and inside which mod into that log
(since v3.11.0); the manager's **Save bug report** and **Copy bug report** gather it with the mod list, the settings
and the system details for a bug report.

## The mods

- **music-fix** (on): fixes the game stalling under Proton/Wine, where the mouse crawled and the game was hard to
  even quit (details below). It also caps the main loop at 60 passes a second (`frame_pace_fps`), so the game no
  longer keeps a CPU core at 100 %. Under Proton it also makes the music play at all: Wine skipped loading the
  music's instruments (and its drum kit), so music-fix loads them itself, each once per session. The instruments themselves (Microsoft's `gm.dls`) are put into the game's
  Proton prefix by the manager (see "Music under Proton" below). And under Proton it ends the old song's notes
  when the music changes: Wine left a few of them sounding for good, so after some area changes and fights the
  music sounded like several songs at once. Music changes no longer hold the game up: the game's own 200 ms wait after each new track is gone, and under
  Proton each track is loaded once and kept instead of being read again at every change (each combat round
  changes the music twice: the orders screen and the round have their own tracks).
- **fast-blit** (on): smoother play and faster loading under Proton. Only the changed part of the screen is sent
  to the window, instead of the whole screen being scaled up every frame (about 40 → 60 frames a second while
  exploring).
- **fit-screen** (on, since v1.1.0): the game fills the monitor. FULLSCREEN no longer switches the screen mode: the game opens
  a borderless window at the monitor's own resolution, and the 1024×768 picture is scaled up to fit it, its shape
  kept, with black bars at the sides (`scale`: `fit`, `integer` for whole multiples only, `stretch`, or `off` for
  actual size). Pixels stay crisp at any size (`filter`: `sharp`, `nearest` or `smooth`; since v2.1.0 also
  `xbr`, a slow pixel-art filter that smooths edges and diagonals; on wide or 4K screens it costs about four times
  the CPU and drops frames, so the mouse and walking lag). The window is no longer
  kept on top, so Alt-Tab and minimising work. In windowed mode the window can be resized and maximised, and the
  picture scales with it (`resizable_window`, `window_zoom` for its starting size). The game's own SCREEN MODE and
  SCALE TO FIT settings no longer apply in fullscreen. Under Proton it also replaces Wine's slow fullscreen
  scaling.
- **skip-intro** (on): cuts the fixed 10-second wait on the splash screen and the loading screen's 3-second
  minimum (`skip_splash`, `skip_loading_screen`). The main menu comes up in about 11 s instead of 36 s under Proton.
- **fast-load** (on, since v1.5.0): a shorter LOADING screen (about 0.7 s instead of 4.6 s; launch to the main
  menu about 5.5 s instead of 9.4 s under Proton). The game is a debug build that runs a self-check in thousands of
  places; a check that passes now costs nothing (a failing one is handled as before), everywhere in the game. The
  LOADING bar is redrawn at most `loading_bar_fps` times a second (default 60; 0 = after each of its ~10 000
  entries, as the game does). What the game loads is unchanged.
- **cpu-trim** (on, since v1.17.0): the game uses less CPU for the same picture and timing. Its timed pauses (each
  frame of a step or turn, bumping into a wall, the loading screen) kept a whole core busy checking the clock;
  now they check it once a millisecond and sleep in between (`sleep_waits`; under Proton/Wine only, Windows is
  left as it is). The 3D view's scrolling sky is drawn without a division per pixel (`sky_copy`; the same
  picture, byte for byte). On the test rig, walking went from about 75 % to 32 % of a core, holding a move key
  from 60 % to 23 %, and standing still from 12 % to 9 %.
- **escape-back** (on): Escape backs out. The game's own windows (map, quest notes, inventory workshop, character
  review, game menu, settings) already close on Escape; this adds the places that ignored it. Escape closes a
  pop-up list, such as the action list you get by right-clicking a character's action icon, without picking
  anything (`close_popups`), and the equipment screen you get by clicking a character's hand slot, as its EXIT
  button does (`close_equipment`). On the exploring screen, Escape opens the game menu, as the dice icon does
  (`open_game_menu`). The game's "ARE YOU SURE YOU WANT TO EXIT GAME?" question (QUIT W/O SAVE in the game menu,
  ENDGAME in a fight) gets a third line, "YES, ABANDON GAME & EXIT TO DESKTOP", which abandons the game like the
  first line and then quits the game as the main menu's EXIT does, without showing the menu or, in a fight, the
  "adventure ends in death" screen (`exit_to_desktop`). The game menu (dice icon, F5 or Escape) gets a LOAD GAME
  line after SAVE & QUIT: it opens the game's load list over the game; pick a save and it loads at once, as the main
  menu's LOAD GAME would after QUIT W/O SAVE (progress since your last save is dropped without a further question:
  picking a save is the decision); CANCEL goes back to the game menu with the game untouched (`menu_load_game`).
- **key-map** (on, since v1.3.0): pick your own keys for the exploring screen. Each action (moving, turning, sliding,
  activate, help, rest, map, journal, game menu, quick save, quick mark, quick walk, configuration, the console,
  and the inventory workshop, which had no key) has a setting listing its keys, separated by spaces, for example
  `turn_left = "Left Q Numpad4"`. Only the keys listed do the action while exploring; a key of the game's own
  layout that you leave out does nothing there, so W/A/S/D can be freed. Typing (console, save comments, names)
  and every other screen keep the game's keys. Out of the box it keeps the game's whole layout and adds: Q and E
  to slide left and right, M map, J journal, R rest, I inventory, and the keypad with NumLock on. Escape, Enter,
  Tab and F10 can't be bound. A key belongs to one action, so when you move one, take it out of its old list too.
  For Q/E to turn and A/D to slide, for example:

  ```toml
  turn_left = "Left Q Numpad4"
  turn_right = "Right E Numpad6"
  slide_left = "End Z Numpad1 A"
  slide_right = "PageDown X Numpad3 D"
  ```
  Pressing a map, journal or inventory key again closes that window, as Escape does (`toggle`, on, since
  v1.4.0). While you type in the map's ENTER TEXT box, M stays a letter.
  **B** casts a character's last spell again (since v2.0.0), at the same power and straight to the target list
  (or at once when the spell needs no target): the character under the pointer, else the first one with a last
  spell; in combat, the first one without an order yet. Exploring and combat are remembered separately. Without
  enough spell points the spell window opens on that spell, so you can pick a lower power; with no last spell
  yet it opens as SPELL does (`cast_last_spell`, `""` = off).
  **F** runs the fix mod's FIX (since v3.0.0; `fix`, `""` = off).
  **V** and **T** are the buffs mod's BATTLE and TRAVEL (since v3.16.0; `buff_battle`, `buff_travel`, `""` = off).
  **Pause** (or Scroll Lock) saves a screenshot (since v2.0.0): the game's picture at its own 1024x768, as on
  screen (info panels and the notebook page included, without the scaling), as a PNG in the `screenshots` folder
  next to `Grimoire.exe`, named by date and time. It works on every screen. In a text box (the console, the
  notebook, the save comment) a letter or arrow key you bind stays text; Pause and Scroll Lock always take the
  picture. Pick other keys with `screenshot = "K"`, for example, or `""` to turn it off (`screenshot`). The game
  has no screenshot key of its own, and Steam's F12 most likely doesn't work for it (it draws without Direct3D).
- **quick-text** (on): message boxes show each page at once instead of fading it in for about 0.7 s, during
  which the game ignored Enter and clicks (`instant_messages`; every message box in the game). The 3-second title
  card shown when a game starts or a save is loaded no longer waits (`skip_title_card`). From Quick Start to the
  first message: about 1.8 s instead of 5.5 s.
- **game-fixes** (on, since v1.1.0): fixes plain bugs in the game, each with its own setting:
  - HIGHLIGHT KEYWORDS did the opposite of what it said (UNDERLINE marked nothing, NONE marked the keywords); now
    it works as labelled (`keyword_setting`).
  - A spellbook identified in a shop and then bought could never be scribed ("FAILED TO ID ?SPELLBOOK?"): the
    shop marked only that copy as identified, not the kind of item. Now it records both, and a book bought
    before the fix is put right the next time it is used (`shop_identify`, since v1.2.0).
  - MERGE in the Inventory Workshop ignored recipes made from two identical items, such as two 25 ft fishing
    lines making a 50 ft one; only the item bar knew them. Now the workshop does too, which also lets it
    brew MegaBrew potions into the next one, with the skill the recipe asks for (`workshop_recipes`,
    since v1.2.0).
  - The game menu and the quest notes kept the pointer's shape from the 3D view (a direction arrow, whose tip
    isn't where it clicks) when opened by key (Escape, F5, F4, J). Now they show the normal pointer, as the
    map already did (`cursor_reset`, since v1.4.0).
  - When one arrow, dart or stone was left, the item bar showed a leftover charges number (often 12 to 36) as its
    count, so it looked as if a whole quiver went with one shot. A single piece of ammunition now shows no
    number; firing was already right and is unchanged (`ammo_stacks`, since v1.5.0). Power cells for the
    Muon Beamgun and Phased Plasma Rifle are covered too (since v1.7.0).
  - A thrown dart, lead ball or Krakkler whose spell went off on a hit could cost two from the stack instead of
    one (every hit of a Quick Start lead ball did). Now a throw costs one (`thrown_ammo`, since v1.7.0).
  - Several spells stopped half-way, at a misspelt or broken line in their effect script: Suffocate never
    killed (it always said NO EFFECT!), Detect Invisible and Drain Cloud did nothing, Glory Trumpet didn't cure
    fear, Power Nimbus didn't restore magic, Cosmic Gate and Holy Word didn't show "BANISHED!". Now those lines run
    corrected; every other spell runs as before (`spell_scripts`, since v1.8.0).
    Since v1.9.0: the spells meant to raise or lower morale (Glory Trumpet, Power Nimbus, Crypt Clarion,
    Comet of Doom, Magic Drink) do so, Magic Drain and Life Drain refill the caster only up to the maximum instead of
    raising it for good, Revealer Mist takes invisibility away, and Shrill Sound shatters crystal creatures.
  - Racial powers (Aeorb Mind Flay, Vamphyr Charm, Saurian Stinking Bile, Leonar Dread, Drake Firebreath) of
    characters made in the game were cast at power 1 for good, so the ones with a save almost never worked, while
    NPCs who join had full power. Now each cast uses the power that does the most for the character's racial
    skill (a high power fizzles at a low skill), up to the race's maximum and what the vitality pays
    (`racial_power`), and the racial skill trains like the casting skills, on some fizzles
    (`racial_skill_training`; the game had no training for it). Since v1.9.0.
  - Conditions changed the wrong stats: each condition's modifiers were stored by the condition's number
    instead of the stat's, so Encumbrance halved CON instead of slowing SPE and AGI, Fear cut MET, Berserk added
    +75 System resistance instead of raising STR and SPE, and Poison, Charm, Disease, Insanity and Paralysis
    could make a skill known or unknown. Now each condition changes the stats the game's own table lists, for
    monsters too (`condition_modifiers`, since v1.13.0). Skills a save game already lost or gained this way stay
    as they are (the damage can't be told apart from real training).
  - Every race but Giants got old age 90, although the game has a table of old ages by race (Rhattu 40,
    Human 70, Drow 180, … Vamphyr 16000). Now each race ages from its own; saved characters get theirs at the
    next new year (`old_age`, since v1.13.0).
  - More spell scripts that ran the wrong thing (`spell_scripts`, since v1.13.0): Hold Monsters, Hold Beasts and
    Hold Undead cursed instead of holding; Mental Law and Universal Law never raised mental skills; Aquagenesis
    never summoned; Ventriloquism never confused or frightened; Crypt Clarion and Comet of Doom ignored the
    target's save; Death Cloud killed golems and Suffocate elementals, which both meant to spare.
  - Invisibility, Blink and HIDE worked backwards in combat: a foe that saw through them couldn't strike, one that
    didn't could, and True Seeing made hidden foes harder to hit. Now only a foe that sees through them can strike
    (`concealment`, since v1.13.0).
  - The item bar's double-right arrow on the last page stored a position one past the last cell (no visible
    effect found); now it wraps to the first (`item_bar_wrap`, since v1.13.0).
  - Taking a two-handed weapon out of the Prime hand left the Alter hand greyed on the character panel (hatched,
    and a click on it no longer opened the equipment screen) until something one-handed went into the Prime
    hand; now an empty Prime hand frees it (`alter_hand_unlock`, since v2.9.0).
  - Combat and condition fixes (since v1.14.0):
    - Vitality falling below 10 % of its maximum now makes the Constitution check against collapsing; before,
      only 0 did (always on).
    - METABOL.DBS (how fast each condition wears off or regenerates) was read with rows one byte short, so most
      conditions got a neighbour's pace (Disease wore off 12× too fast for a Barrower). Now the data's own
      values; saved characters and the Quick Start party get theirs when the game starts, since v1.15.0 their
      Magic regeneration and Charm too (`metabol_rows`).
    - Any Curse, or Encumbrance of 60 % or more, lost every combat turn (a save against a resistance nobody
      has). Now the turn is lost with a chance equal to the condition's percent (`curse_encumbrance_turns`).
    - Silence didn't stop a party member's spells. Now a silenced party member can't cast, in combat or while
      exploring: SPELL and Autoheal are greyed on the action icon and in its right-click list, and one silenced
      after ordering doesn't cast (`silence_blocks_spells`). Items and the racial power as before.
    - Evasion did nothing: a retreating combatant could never be struck. Now a foe strikes it when its
      d(Agility + Evasion) falls short of the foe's Agility, the game's own test (always on).
    - Berserk extra sets of attacks went only to characters without the Berserking skill; now with it (always on).
    - Blows on party members nearly always hit the Lower armour (shown as "Chest"), never Head, Arms or Feet. Now
      Upper 30 %, Lower 30 %, Arms 15 %, Feet 15 %, Head 10 %; that piece's armour protects and the message
      names it (`hit_locations`).
    - An equipped weapon's to-hit bonus counted twice; now once, inside the capped to-hit bonus (0..40), so a big
      bonus stops at the cap (`weapon_to_hit_once`).
    - More spell scripts (`spell_scripts`): Crypt Clarion, Devil Wind, Dread, Comet of Doom and Ventriloquism
      cut fear by Cold resistance, now Mental; Comet of Doom now spares monsters of low intelligence, as its
      description says (a failed save and IQ 20 or more); Summon Undead, Summoning II and Summon Elemental
      backfired more the better the caster, now when the roll is above the skill. Summon Elemental (the spell the
      Sack Of Elementals casts) did nothing at all; now it summons elementals.
  - Spell and combat fixes (since v1.15.0):
    - Revealer Mist did nothing (its spell record sends it to a handler with no case for it); now monsters
      casting it strip the party's invisibility (`spell_scripts`).
    - Monsters answering the party's spells (Detect Invisible or Revealer Mist against Invisibility, a cure
      against Silence) read the wrong entry of the party's recent spells and answered one nobody had cast; now
      they answer the one they drew (`spell_scripts`).
    - A fight never held more than three monster groups: the game made room for a fourth (the VERSUS list has
      four rows) but never filled it, so a summon that turned hostile said NOTHING APPEARS! and encounters
      stopped at three groups. Now a fourth group can appear; the number of monsters is limited as before
      (`monster_groups`).
    - The action icon's right-click list offered every action, also those the icon shows grey (a Blind
      character's LOOK and EQUIP, a sleeping one's everything). Now the list greys what the icon greys and a grey
      entry can't be picked (`action_list_grey`).
  - Crash, NPC and spell fixes (since v1.16.0):
    - Revealer Mist reached only one party member per cast and per round of its mist (its script, alone among
      the cloud spells, sets no number of targets); now the whole party, like Detect Invisible (`spell_scripts`).
    - A click on a grey action icon still performed EQUIP (Blind or Berserk), SPELL (Lycanthrope) and Autoheal
      (Berserk). Now a grey action is refused everywhere ("FLINT IN NO SHAPE TO "EQUIP""): the icon, its
      right-click list and the key-map action keys (`action_list_grey`). A blind or berserk character can't
      change equipment until it wears off.
    - Stepping or falling into a cell that belongs to no area crashed the game: the water off the Skulheim pier,
      the pit behind the Alien Barracks' glass once it breaks, pits in the Tower of Knossos, one spot in the
      Mystic Forge. Such a cell now counts as part of the area you came from, so a pit is a fall and water is
      water (`missing_area_cells`).
    - Leaving the Tabernacle of Music forwards crashed the game (walking out backwards avoided it): looking out
      through its doorway at the edge of the map, the 3D view wrote past one of its tables and broke the falling
      rain, and the next rain drawing crashed. The view now stays inside its table; the picture is unchanged
      (always on, since v2.0.0).
    - Mistral and Medea (raised from their bones) and Kroondergraf could never be met again after a talk ended
      without them joining, or after Dismiss: the game sent them home and they never arrived. Now they come back
      as the other NPCs do, also in saved games where they were already lost (`npc_return`).
    - Monsters casting Curse, Insanity, Nausea, Web, Beholden, Acid Splash or Firebreath showed "@SPELLTAG"
      instead of a cast line; now "[monster] CASTS [spell]" (`spell_scripts`).
    - A SHIELDing character who couldn't act (asleep, paralysed, unconscious, dead) still took the blows meant for
      the one they shielded; now the guard has to be able to act (always on).
    - The eighth character's order was never re-checked before the orders screen, so after a fight a SHIELD order
      that had lost its target still looked given and the guard did nothing that round; now it shows as missing
      (always on, since v2.0.0).
    - The workshop's ENCHANT said it needs Devotion 32 and then enchanted anyway; now below 32 it stops there
      (`enchant_devotion`).
  - NPC, lock, item and spell fixes (since v1.17.0):
    - Admiral Boondoggle, shipwrecked on the H.M.S. Intrepid, has his rescue lines but could never join; now
      he does ("Providence be praised! ... I'm saved!!") (`boondoggle_joins`). Jaqque Nefarge can join too
      (`nefarge_joins`; he has no lines of his own for it, and gets a portrait from the game's own set). Both
      join with FEL and DEV 10 (their data has none) and work in existing saves.
    - An NPC dismissed and recruited again forgot its scribed spells, trained skills, raised attributes,
      experience and unspent points; now it comes back with them, also across saving and loading
      (`npc_keeps_learning`, since v2.3.0). The game keeps them in a free slot of its own roster of dismissed
      characters; if a created character dismissed later needs that slot, the NPC comes back as the game has it.
    - The Locksmith's Key opened only the nine locks made for it, though its text says it "opens many chests and
      doors everywhere ... with no risk at all of setting off a trap". Now, held on the pointer with PICK LOCK,
      it opens any lock except vaults and unpickable (level 0) locks, without setting off the trap, and is used
      up as before (`locksmith_key`).
    - A power cell found in treasure (one cell with 99 charges) fired once; now every found cell holds 99 shots,
      cells already in your saves included, and a stack of 99 stays 99 shots (`power_cells`).
    - The Quest Locker and Quest Pouch refused quest items, and quests could not see items in containers anyway.
      Now quests and map events find items inside the containers you carry, and the two quest containers take
      quest items. A container holding a quest item counts as one itself, so it can't be dropped or lost
      (`quest_bags`; take quest items out before turning it off).
    - Aquagenesis and Hurricane (water only) and twelve ground-only spells (Teleport, Earthquake, Dimension Door,
      Feather Fall ...) said "NOTHING HAPPENS" on the wrong terrain and then worked anyway. Now they stop there,
      the spell points spent as for a fizzle; monsters too (`terrain_spells`).
    - Ship decks are ordinary ground in the game's map, so Hurricane failed in every fight on a deck. It now counts
      the decks and berths of the H.M.S. Intrepid and the Snark Mistress as water, for the pirates and the party
      alike; nothing else changes there (`hurricane_at_sea`).
    - Monsters' own cast verbs from the game's data are shown ("DREAMDUSTER SINGS") instead of a plain cast line
      (`spell_scripts`).
  - Fixes since v2.0.0:
    - Skill points left unspent at a level-up were lost at the next one (the game stored the new points over the
      old), and points spent early in a level-up, in its BONUS step, were taken twice: the "double spent"
      points. Now unspent points add up and can be spent at any later visit to the character review screen
      (`skill_points_kept`).
    - Merging two stacks of charged items lost uses: two Caducei of Life with 7 and 5 charges made one showing
      "2", berries 3 + 1 made 2, rations merged by charges lost the second stack. Now every charge and item is
      kept (7 + 5 is one staff of 12), on the item bar and with the workshop's MERGE; arrows, wands and potions
      merge as before (`charged_stacks`).
    - Rainbow Rays healed its target by the damage its line reported; now it damages (`spell_scripts`).
  - Combat fixes (since v2.0.0):
    - Fights didn't take DIFFICULTY LEVEL as set: the first came out one level lower, each later one lower again,
      down to NOVICE and back to the setting (at MASTER: 2, 1, 0, 3, 2 ...), so the grades, and a change of the
      setting in SETTINGS mid-game, hardly showed. Now every fight takes the setting: the higher it is, the
      bigger the monster groups and the better their rolls (`fight_difficulty`).
    - (since v2.0.0) A monster's natural armour is the sum of its body parts' armour, kept in a byte that wrapped around above
      127: the Minotaur's 170 became −86, the Leviathan's 154 −102, the Dragon Tyrant's 132 −124 (14 monsters
      in all, 13 of them below zero), and armour below zero never stopped a blow: the best-armoured monsters
      were among the easiest to hit. Bless at power 7 with a casting skill of 131 or more (Litany 100 with a Holy
      Heater and a Psi Garland) wrapped the same way: magic armour and to-hit bonus below zero. Now they stop at 127
      (`armour_overflow`). The items' armour (IAC), which the forums reported wrapping in 2017, was capped by the
      developer in 2018.
  - Character and quest fixes (since v2.4.0, always on):
    - Character creation's leftover bonus: a roll under twice the class cost gave nothing, and other rolls gave
      less than the box showed; now you get exactly the leftover the box shows.
    - Level-ups and class changes overwrote Destiny with the race's System resistance (Giants jumped to 50, some
      races fell to 1-5 after a class change); Destiny is now left alone.
    - The Codex Troll, once dismissed, went to no area and could never be met again; he now goes to the Dominion
      Caverns, also in saved games where he was already lost.
    - Quest slips in the NPC scripts: returning the Hermit Crab now counts for Neriad's ShellHorn (walking through
      the Sacred Pools gate no longer does); fleeing the Kraken no longer counts as killing it; Black Pierre's
      contests use the speaker's real skill and each level is won once; Shrike gives the Pagoda Key once his third
      task is solved; handing Elias over marks him jailed; Knok-Knok pays his gold and experience once; Q'Orl moves
      to the Astral Plane; the Entity names the right magazine. The first three also repair saved games.
  - New, not in the original game (on by default, since v2.0.0): NPCs' stats follow DIFFICULTY LEVEL too. The
    game rolled their hit points, vitality, magic, level and INT once when the game began and kept them; now they
    are set from the same ranges at the level you play at, each time a game starts or loads and when you change
    the setting (hurt NPCs keep the same share of their maximum; NPCs who are or were in your party are left
    alone). Their first roll is replaced once by a fixed one in the same range (`npc_difficulty`; `false` = as
    the game has it).
  - New, not in the original game (on by default, since v3.4.0): level-ups on demand. After a fight the game showed every
    character's level-up screen one after another. Now nobody levels on their own: a character whose experience
    reached Next Level is told once ("ZOLTAN CAN GAIN A LEVEL" on the message line, again after each won fight and after loading a game)
    and levels when you open their review screen: a click on the portrait (also the side panel's row or the
    character screen's REVIEW SCREEN button) runs that character's level-up in the game's own screen, all the
    levels they have waiting. Side panels show LEVEL UP and the character screen "LEVEL UP DUE" meanwhile. A class
    change waits until the level is taken. Nothing extra goes into the save: without the mod the game levels them
    at once (`levelup_on_demand`; `false` = as the game has it).
  - New, not in the original game (on by default, since v2.0.0): Leave all. In the TAKE/LEAVE window, select
    any item, then Shift + click LEAVE ITEM to leave every item still offered; quest items are treated as a
    single LEAVE treats them (`leave_all`).
  - New, not in the original game (on by default, since v2.0.0): LEAVE follows CRITICAL ITEM LOCK. The TAKE/LEAVE
    window (treasure, loot, items handed to you) refused to leave quest items whatever the setting said; now,
    with CRITICAL ITEM LOCK at NONE, a quest item you leave goes to the floor ("CRITICAL ITEM DROPPED"), where
    you can pick it up again (other left items are gone, as before), while ALWAYS and ADAPTIVE still refuse. Selling still refuses quest items (`leave_follows_lock`;
    `false` = as the game has it).
  - New, not in the original game (on by default): trap disarming. When someone tries PICK LOCK on a trapped
    lock, they first try to disarm it: random(1..Inspection + INT/4) above the lock level × 5 disarms it ("TRAP
    DISARMED!", Inspection learns a point; PICK LOCK again for the lock); otherwise it goes off as before
    (`trap_disarm`, since v1.14.0; `false` = as the game has it). Since v1.15.0 bumping into a trapped vault door
    three times gets the same roll, made by the party member best at it. A disarm skips the trap's punishment: at
    the Vanguard vaults Lieutenant Shrike doesn't catch you (you can still meet him the usual way), at guarded
    chests the guardians don't appear, nor their loot. No trap carries story the game needs later. The three
    temple chests are a scene, not a trap: their guardians always appear (since v1.15.0).
  - New, not in the original game (on by default, since v3.4.0): more items stack. Scrolls, one-use spellbooks, keys,
    herbs and reagents, powders and bags, treasure and the other items the game never stacked merge like arrows when one is
    dropped on another (item bar, Inventory Workshop MERGE) or by the character screen's AUTO-STACK,
    and split again with split-stack's Shift + click. Using one takes one from the stack (the game already counts
    such stacks right when it uses, sells or weighs them). A recipe (item bar or MERGE) takes one of each
    ingredient's stack: the rest of the held stack stays on the pointer, the rest of the stack dropped on goes to
    a free slot (with no slot free the recipe isn't made). Left out: anything worn (gems such as the Cobalt
    Sapphire are worn as adornments), containers, items with charges or a recharge, items made from two of
    themselves (fishing lines) and the items quests take (they take the whole stack). An NPC who takes the item
    handed over (herbs, rare fish, an egg, a Moongate Crystal ...), a trap that breaks a bottle or an egg, and Raise
    Dead on bones each take one of a stack. A stack is sold whole, as arrows are, so split one off first. Without
    the mod, or with `more_stacks = false`, stacks stay stacks; they just no longer merge, and a recipe or Raise Dead
    then takes a whole stack again (`more_stacks`; `false` = as the game has it). An NPC or a trap takes one of any
    stack either way, the game's own stacks too (a hungry NPC no longer eats a whole stack of rations).
  - New, not in the original game (on by default, since v3.6.0): one drink fills you up. Fountains and magic pools
    whose water only helps (hit points, vitality, magic, cures) gave a few points a drink, so a badly hurt or
    poisoned character had to drink dozens of times. Now one drink (or one step into a pool) keeps drinking until
    the water no longer changes anything; water with any harmful effect works one drink at a time as before
    (`fountain_fill`; `false` = as the game has it).
  - An option, not a fix (off by default): Time Stop works, but every action by anyone, every turn it makes a
    foe skip and every round's end counts against its POWER × 3, so it is over after a few actions.
    `time_stop = "rounds"` makes it POWER × 3 rounds; `"game"` (the default) leaves it as it is. Monsters' Time
    Stop follows the same rule. Since v1.10.0 (which also had `"party_actions"`, dropped in v1.11.0: it
    lasted no longer than the game's own).
  - An option, not a fix (off by default, since v2.0.0): unlimited BONUS re-rolls at character creation. The game
    gives three rolls (the third is kept) and asks for the dice (6D8 or 8D6) again before each re-roll. With
    `unlimited_bonus_rolls = true`, ROLL AGAIN works as often as you like and rolls the dice you chose for the
    first roll straight away, one click a roll (each new character picks its dice on its first roll).
  - An option, not a fix (off by default): every start's own things in one game. The five starts (main menu
    SETTINGS > GAME START) are open to every party, but THE SHRINE alone hands out the Owl Figurine, WILDERNESS the
    Key of the Ancients, only the EERIE WASTES start reaches the Skull of Hathor-Sogg, and only a SANCTUARY party
    can ever get into the Sanctuary under Crowl. With `all_starts = true`, a new game (Quick Start too) also puts
    the figurine, the key and the skull among the party's items and opens the Sanctuary's hatch in the cellar of
    Crowl (38, 10); its own start's things come as usual and the other starts' journal entries are not added.
    Loaded saves are left as they are.
  - The cursor trailed behind the mouse on Windows, the more so the faster the mouse reports (1000 Hz gaming
    mice). The game handles one queued mouse move per frame, so moves pile up whenever a frame takes longer than
    the mouse's interval. Now only the newest queued move counts; clicks and keys are untouched (`mouse_moves`,
    since v1.6.0; the cause is in the code, the fix not yet tried on Windows).
  - The music slider also handed Windows' MIDI device a garbled volume (about 20 % at 100, jumping around in
    between; on Windows it may act on the game's own volume). That call is gone; the music's own volume is
    set as before (`music_volume`, since v1.6.0).
  - Moving the SOUND EFFECTS slider changed only sounds started afterwards; now sounds already playing change
    too (`effects_volume`, since v1.6.0).
  - A two-handed weapon put into the Prime hand left the shield (or whatever was in the Alter hand) worn beside
    it, still adding its armour, and a shield could even be put on beside one. Now the Alter hand's item goes
    into the party's pack; with the pack full, or that item cursed, the weapon is refused ("INVENTORY FULL!",
    "... IS CURSED!"), and nothing goes into the Alter hand beside a two-handed weapon. A saved game that has both
    moves the Alter item into the pack when it loads (always on; since v3.0.0).
  - An item put on the floor (the floor button, DROP, TAKE ALL ITEMS with the pack full, a quest item left with
    CRITICAL ITEM LOCK at NONE) and picked up again lost its enchantment, its identification and its junk or lock
    mark: the game's floor keeps only an item's kind, number and charges. Now it comes back as it was put down.
    The flags are kept in the saved game's container list, so they last through saves; items already lying on
    the floor before this version pick up as before (always on; since v3.3.0).
- **lethal-blow** (on, since v2.5.0): balance for Lethal Blow, the skill that kills a foe outright. After each
  hit with a *LETHAL* weapon (or an Assassin's or Jester's bare hands at 75+), a roll of 1..Lethal Blow above the
  foe's hit point % left forces a System save, and a failed save kills. Nothing in that depends on DIFFICULTY
  LEVEL, and with high Speed every one of several hits a round is another try, so a few fighters with the skill
  ended most fights before the casters acted. `difficulty_save` (on): each DIFFICULTY LEVEL above NOVICE adds
  `save_per_level` (default 25, so 100 at SUPERHERO) to a foe's save against your Lethal Blow; NOVICE plays as
  the game does, and monsters' Lethal Blow against you is unchanged. `pre_hit_percent` (off): the roll and the
  save use the foe's hit point % from before the hit, so a foe at full health can't be killed by one blow.
  `once_per_round` (off): each attacker, yours or a monster, gets one Lethal Blow try per combat round, however
  many hits land. `tuning` (off, since v3.12.0): one rule for both sides, set to your own taste, none of it tied to
  DIFFICULTY LEVEL unless you ask. It can't be on with `difficulty_save`, `pre_hit_percent` or `once_per_round`:
  the manager turns those off when you turn tuning on (and the loader ignores tuning, with a line in its log, if
  a hand-edited file has both). Its settings, all at the game's own behaviour by default:
  `tuning_targets` ("both", "foes" = only your Lethal Blow on monsters, "party" = only monsters' on you, judged by
  who is hit); `tuning_skill_percent` (100; how much of the skill counts, 0 to 200); `tuning_health` ("after" or
  "before" the hit; before = nothing at full health dies in one blow); `tuning_save_bonus` (0; a flat bonus to
  the save against it); `tuning_max_chance` (100; the most a single hit may kill, in %); `tuning_tries_per_round`
  (0 = no limit, else 1 to 10 tries per attacker per round); `tuning_difficulty_bonus` (0; the old bonus per
  DIFFICULTY LEVEL above NOVICE) with `tuning_difficulty_side` ("foes", "party" or "both"). Kill chance per hit
  against a foe with System 70:

  | setting | Lethal Blow 50, foe at 30% | Lethal Blow 100, foe at 30% | Lethal Blow 100, foe at 80% |
  |---|---|---|---|
  | the game (all defaults) | 20% | 69% | 13% |
  | skill 50% | 0% | 20% | 0% |
  | save bonus +50 | 13% | 46% | 10% |
  | save bonus +100 (= difficulty 25 at SUPERHERO) | 10% | 35% | 8% |
  | max chance 10% | 10% | 10% | 10% |
  | skill 50% and max chance 10% | 0% | 10% | 0% |

  The info mod's Lethal Blow text shows the options in force. The skill itself trains slowly (one
  point per successful lethal blow, 6 to 12 points per +1 by class); most of its growth comes from the skill
  points you give it at level-ups.
- **casting-skill** (**off** by default, since v3.13.0): which skill a spell is cast with. The game always uses the
  casting skill of the character's present class, so a Cleric who becomes a Wizard casts the old holy spells with
  Sorcery, and all the points in Litany are wasted. With this mod each spell can use the skill of its book: Litany for
  holy spells, Necromancy for unholy, Alchemistry for pagan, Sorcery for sorcery and Sage spells; for a spell
  in several books, the highest of them. `mode = "higher"` (default) takes the better of that and the class's own
  casting skill, so nobody gets worse; `mode = "strict"` takes only the spell's own skill. The skill decides
  fizzles, strength and the save against the spell. `train` (on): the game trains a casting skill now and then when a
  spell fizzles, and with this that also works for a skill that isn't your present class's (Necromancy only
  through the training mod, on a spell that works). Only your party's spells change; monsters, racial powers and spells from items stay as they
  are. The spell window and the info mod show the skill in use.
- **astral-vision** (**off** by default, since v3.18.0): in the game the Astral Vision skill only raises Luma resistance. With this mod
  it also sees what is hidden. `unseen_foes` (on): in a fight, a party member's skill is the chance in percent to see
  through a foe's Invisibility or Blink and strike it, so 100 always does; if that fails, the game's own roll follows.
  Foes that hide are not covered, as with True Seeing. `illusory_walls` (on): illusory walls turn see-through, as under
  True Seeing. Each of the game's 117 has its own fixed difficulty from 1 to 100, and the best Astral Vision among the
  members who can look must reach it, so 100 shows them all. Nothing in the map or the save changes. The info mod's
  text for the skill says what is on.
- **lost-monsters** (**off** by default, since v3.18.0): seven monsters are finished in the game's files, with artwork,
  but never appear. With this mod they turn up as wandering monsters in places that suit them by theme and level. The places
  are this mod's choice, not the game's. `chance` (10): how many in 100 wandering encounters in those areas are with the unused
  monster instead of the usual ones, so there are no more fights than before. Each has its own switch:

  | Monster | Levels | Where |
  | --- | --- | --- |
  | Behemoth, a boulder-throwing giant (`behemoth`) | 8 to 12 | Blackspike Mountains, Summit and Crag |
  | Crusher Brothers, a pair of giants (`crusher_brothers`) | 8 to 12 | Dominion Crevasse and Caverns |
  | Evilspeak, a skull with a Death Gaze (`evilspeak`) | 7 to 9 | Necropolix, Vault of Terror |
  | Magic Statue (`magic_statue`) | 6 to 8 | Temple of Hathor-Sogg, Megalith Spire |
  | Megalon, a giant robot (`megalon`) | 12 to 16 | N-Space Grid, Singularity, River of Time |
  | Moonbeast, a lycanthrope (`moonbeast`) | 10 to 12 | Moon Abyss, Haunted Wastes |
  | Mythcreant, a sorcerer whose staff can kill outright (`mythcreant`) | 12 to 16 | Pillars of the Owl, Pendulum Hall |

  Evilspeak, the Magic Statue and the Mythcreant can be hurt only by magic weapons. Saves are not changed.
- **training** (on, since v2.8.0): skills the game never lets improve by use get a way to train. In the game a
  weapon hit teaches nothing (only kills and rare misses do), and Backstabbing, Iajitsu, Deflection, Shield,
  Evasion, Accuracy, Ninjitsu, Iron Hands, Firearms, Mephistics, Metallurgy, Ancient History, Nature Lore,
  Inspection, Astral Vision, Meditation and Barter never train from use. Each change is its own setting:
  weapon hits (1 point), backstabs, parries (for Shield: while shielding yourself or another), dodges and saved retreats, thrown and shot kills, fist hits (Ninjitsu
  and Iron Hands, one hit in four),
  workshop crafts, identifying with a helper skill, resisted spells (Astral Vision), Meditation's saves and
  long rests, and trades (Barter). `barter_shops`: buying is up to 10 % cheaper and selling up to 10 % better
  at Barter 100 (items a shop restocks keep their prices, so no endless loop). Classes that have a skill but
  could never train it (Berserking for Jester, Pirate, Assassin; Lethal Blow for Thief; Nature Lore for Bard,
  Assassin; Alchemistry for Wizard, through merges) train it slowly. A spell that works trains the casting skill
  (since v3.15.0; in the game only a fizzle does, and nothing trains Necromancy): 2 points for Sorcery, Litany and
  Alchemistry, 1 for Necromancy, if a roll of 1..Intelligence reaches 1..100. One switch each: `train_sorcery`,
  `train_litany`, `train_alchemistry`, `train_necromancy`. Every event, its points and the points per
  +1 by class are in the guide's Skills page.
  `scale_training` (on, since v3.14.0) can make a +1 cost more training as the skill rises, for all training by use,
  the game's own included (not lessons or level-up points): cost = `scale_base_percent` × (1 + (`scale_top` − 1) ×
  (skill / 100) ^ `scale_curve`). The defaults (100, 1, 1) are the game's own pace. `scale_top = 5`: 3 times the
  training at 50, nearly 5 times just below 100. `scale_skills`: "all", "combat" or "unarmed". The info mod's skill
  texts show the cost when it isn't 1.
- **audio** (on, since v1.6.0): idle sounds of monsters (grunts, calls) played every 2 to 5 seconds for each of
  them, so a group piled them on top of each other. Now one plays at a time, with 6 to 15 seconds
  between two (`idle_gap_min_secs`, `idle_gap_max_secs`; both 0 = the game's own timing; `idle_sounds = false`
  silences them). `loop_music = false` (on by default: looping) plays each music track once, then it is quiet
  until the game starts the next one (a new area, a fight).
- **action-icon** (on, since v1.10.0): more ways to set a character's action icon (the round icon on each
  character panel). The mouse wheel over the icon steps through the actions (`wheel`); a click on the small
  arrows under it opens the game's own list of actions (`arrows_open_list`; the wheel does the stepping);
  Shift + right-click opens the same list, but picking only sets the action instead of performing it
  (`shift_sets_only`; a plain right-click still performs it, as in the game). If an icon falls back to Autoheal
  without you choosing it, the action you last chose comes back (`keep_last_action`). With key-map, while
  exploring: H Autoheal, L Look, U Use, P Pick Lock (`action_autoheal`, `action_look`, `action_use`,
  `action_pick_lock`; `action_assay`, `action_spell`, `action_equip` have no key until you give them one) for the
  character whose panel is under the pointer, or the first character.
- **info** (on, since v1.12.0): rest the pointer on something and a panel explains it, with numbers and
  formulas from the game's code and the character's own values (`delay_ms`, default 300; `width` of the panel,
  default 330). Where the game's own descriptions are wrong, the panel says what the game really does (for
  example: carrying capacity is 1.5 × Strength, not Constitution; Metabolism has no effect). Texts follow the
  settings in force: with the training mod on, each skill says what trains it and for how many points, and
  Barter shows your shop discount (since v2.8.0).
  - On the character review screen (click a portrait): every attribute (attacks per round from Speed, Max Load and
    effective strength from Strength, the odds Destiny cheats a killing blow ...), every review field
    (hitpoints, spirit, vitality and magic with how much they regain and how often, experience to the next level,
    Max Load), every skill (its value, how close it is to its next point, what it does with numbers), the 16
    resistances (how saves work, what each protects against), the conditions, the armour values (TAC and its parts;
    armour stops whole hits, it never lowers damage) and the equipment slots (the item worn there).
  - While exploring: a character's four bars (exact values and regeneration), the resistance scales (all 16
    values and the encumbrance picture), the conditions button (what is active, how fast it wears off, which icon
    shows), the two hands (the item held), the portrait (level, experience, unspent points), the action icon and
    its arrows (what the shown action does, e.g. which spell Autoheal casts), the small workshop icon and the name
    plate.
  - The exploring screen's own controls: REST PARTY (how long a rest lasts, what comes back and what doesn't, how
    often wandering monsters interrupt it at each WANDERING MONSTERS setting, whether you can sleep here), the map,
    journal, game menu and inventory icons, PARTY GOLD, the floor button and the item bar's arrows. The game's own
    captions stay visible beside the panel.
  - In the spell window (casting, and SCRIBE when learning new spells at level-up): rest the pointer on a spell for
    its school, target, spellbook circles, cost per power, where it can be cast, this caster's fizzle chance at
    each power, the save it allows and the save attack at each power, and what its script does, line by line in
    plain words (damage dice, how much a resistance cuts, conditions it adds, who it does not affect; for a spell
    game-fixes corrects, the corrected lines), and how many targets it reaches at each power (Magic Missile: 1 at
    power 1..2, 2 at 3..5, 3 at 6..7, though its own text says a single monster). On a die:
    that power's cost, fizzle and backfire chance, and the share of targets that fail their save. The school
    buttons, the eight icons above the description and the POWER LEVEL ball are explained too.
  - Item stats on the item bar, in the Inventory Workshop grid and for worn items: damage dice and their average,
    attacks, armour and its defence per kind of blow, weight, value, skill, crafted levels (sharpened, forged,
    poisoned, enchanted). Only for identified items, as ASSAY; the bonus lines (attribute, resistance and skill
    bonuses, to-hit, banes, curse) only when ASSAY would show its Super ID page.
  - Gear comparison (since v3.0.0): the item panel also says how the item compares with what is worn
    in its place. In the Inventory Workshop and on the equipment screen it compares with that screen's character
    (armour and IAC after, average damage, to-hit when Super ID shows it, weight and the load after, with the
    encumbrance if it goes over); while exploring, on the item bar, one line for each member who can wear it, and
    on a hand slot (or a worn place on the equipment screen) the item against what the others wear. "Better" or
    "Worse" only where armour (armour, shields) or damage (weapons, missiles) decides and neither item has special
    effects (spells, magic, enchantment, bonuses); rings, adornments and the rest show the numbers alone. For a
    two-handed weapon the shield (or other Alter item) going into the pack is counted in, and the panel says so.
    Unidentified items compare with nothing.
  - Temporary values stand apart from lasting ones (since v3.16.0), with where they come from: attributes, skills,
    resistances, armour and to-hit say what is permanent, what worn items add and what a spell or condition adds for now.
    TAC and its odds count the party's Armorplate, which the game's own figure leaves out.
  The panel is drawn over the picture as it goes to the screen, so it changes nothing in the game itself.
- **party-orders** (on, since v1.11.0): the whole party's combat orders on one screen. On the
  combat orders screen, press P (`key`) or right-click BATTLE (`right_click_battle`) to open PARTY ORDERS, drawn
  like the game's own menus: one line per character with the order they have now ("FLINT: FIGHT - STAB"), greyed
  for a character who can't act. Click a character to get their eight orders at once, the ones they can't take now
  greyed; a pick gives the order as the action icon does (the game's own attack, spell and target lists follow).
  Below the characters:
  - EVERYONE FIGHTS: each character without a fight order gets FIGHT with their first attack (a bard's first is
    usually their song) at the first group, without any lists;
  - SAME AS LAST ROUND: the orders as they were when you last clicked BATTLE (a spell or power that cleared itself
    after the cast comes back too);
  - CASTERS: LAST SPELL, OTHERS: FIGHT: whoever cast a spell in an earlier round casts it again at the same power,
    the rest fight;
  - SAVED PLANS: save the current orders as plan 1, 2 or 3 and use a plan in any later fight with one click (for
    example your usual first round). Plans are kept by character name in `mods/party-orders-plans.toml`, where a
    plan's name can be edited.
  An order that no longer fits (not enough magic for the spell, the shielded character gone) is left unset, as the
  game would show it. EQUIP orders are not repeated or saved. DONE or Escape closes the screen.
  - SHIELD from fight to fight (`remember_shield`, on, since v2.0.0): the game keeps every order into the next fight but drops
    SHIELD's target when a fight ends, so the guard had to shield again. Now the guard shields the same character
    in the next fight, if they are still in the party, alive and beside the guard. SHIELD holds only on yourself or
    the character beside you (your row of portraits), in the game as in the mod.
- **split-stack** (on, since v1.5.0): hold Shift and click a stack in the item bar, the Inventory Workshop grid
  or the character screen's grid (or use its SPLIT button) to pick up half of it (the larger half stays); click an empty slot to put it down, or the other half to merge
  them back. Stacks counted by quantity (arrows, darts, lead balls, berries, rations) split; for stacks whose
  items each hold charges (the Caduceus of Life, berries, rations) the picked part starts with a fresh item, so
  merging it back loses nothing (since v2.0.0). Stacks of the items game-fixes' `more_stacks` stacks (scrolls,
  gems, treasure) split like arrows. Items counted only by charges (wands,
  potions) split their charges only with `split_charges = true` (off by default: a shop pays full price
  for each part, so a split wand would sell for twice as much). `modifier`: `shift` (default), `ctrl` or `alt`.
- **inventory-switch** (on, since v1.18.0): the equipment screen and the Inventory Workshop work as one place.
  On the equipment screen (click a character's hand slot), press **Tab** or click the **backpack icon** to switch
  to the workshop with that character selected; in the workshop, press **Tab** for the selected character's
  equipment screen, or click any character's **hand slot** in the side panels for theirs. An item on the pointer
  stays on it, so you can pick something up in the workshop grid and drop it straight onto a character's body or
  slots, or the other way round. Escape or EXIT still closes the screen. Not in combat (the game opens the
  equipment screen only while exploring) and not at a workshop bench. `tab` and `clicks` turn the two ways off.
- **quick-equip** (on, since v2.9.0): equipping without carrying items on the pointer. In the
  **Inventory Workshop**, right-click an item: a menu offers **EQUIP ON** each party member for an item that can
  be worn (greyed for those who may not wear it), then **LOOK**, **USE** and **ASSAY** by the selected character
  (ASSAY is what a right-click did before; containers still open on a right-click). **Shift + right-click** or a
  **double-click** puts an item on the selected character at once. Whatever the character wore there goes back
  into the grid. With an item on the pointer, a click on a character's **portrait** puts it on that character.
  On the **equipment screen**, right-click a worn item to take it off into the party's pack; click (or
  right-click) an empty place to pick from the party's items that fit there, best first. The **item bar** has the
  same right-click menu (EQUIP ON, LOOK, USE) while exploring (USE asks who uses the item) and on the equipment
  screen, where Shift + right-click or a double-click equips that screen's character. Both menus also offer
  **DROP**: the item goes on the floor of the party's square, as the floor button drops it (a quest item only with
  SETTINGS > CRITICAL ITEM LOCK at NONE). On the **main screen**, right-click the item in a character's **hand
  slot** to take it off into the party's pack (a two-handed weapon comes off from either hand; a full pack keeps
  it on, "INVENTORY FULL!"; not in combat). Items the character on
  screen can't wear are **dimmed** in the workshop grid and on the bar (while exploring: items nobody in the party
  can wear; the game's pointer stays bright over them), and an item's info panel says who in the party can wear it. The game's own rules all apply (race,
  class, sex, curses, the spell some items cast when put on, what LOOK and USE do). **Keys** (since v3.1.0): in
  the game a key opens a lock only when it is held on the pointer while someone runs PICK LOCK; USE on a key did
  nothing. Now a **click on a locked door or chest** in the view tries the key you hold on it, and with nothing
  held the party's items are searched for the key that lock takes, which is then used: the lock opens, the key is
  used up, and the same click opens the chest or door (`click_lock`). The party member best at picking locks does
  it. With the wrong key held, the game's lock puzzle comes up; with no fitting key, the click is the game's
  ("LOCKED!!"). **USE on a key** (the action icon, the bar's menu, the character screen) with a locked door or
  chest in front tries it there, by the character using it (`use_key`). Both go through the game's own PICK
  LOCK (its sound, a trap goes off first, the key used up), which itself works as before. Settings: `grid_menu`,
  `bar_menu`, `menu_drop`, `hand_take_off`, `double_click`, `grid_marks`, `drop_on_portrait`,
  `right_click_take_off`, `slot_picker`, `use_key`, `click_lock`, and
  `equip_best` (off): an EQUIP BEST line at the top of that list fills every empty place that has an armour or
  damage number with the best item the character may wear; unidentified items may be cursed, hence off.
- **fix** (on, since v3.0.0): **FIX** heals the party in one command, as in the Gold Box games. Press
  **F** while exploring, or right-click the moon (REST PARTY): every member who can cast cures and heals the
  party (Cure Light Cond, Neutralize Poison, Cure Disease, Sound Mind, Cure Paralysis, Stone To Flesh first, then
  Cure Light Wounds and Cure Heavy Wounds, then Refresh), each time with the cheapest spell and power that
  covers the need, until no more can be cast; no magic is kept back and no potion or other item is ever used.
  Then the party rests, only until the casters' magic is full again, and it starts over until everyone is
  restored. It stops when the rest is interrupted (a key, a click, a wandering monster, a timed event) or the
  party can't rest there, and says what it did ("FIX: 7 SPELLS CAST, 3 RESTS. ALL RESTORED."). A rest that ends
  because the casters are ready or everyone is restored wakes the whole party. Miracle and
  Resurrection are left to you. Also, a rest started with someone hurt now ends once everyone is restored
  (hitpoints, vitality and magic full, no condition left that a rest wears off; Spirit too on a safe haven);
  a rest started with everyone restored still runs its full length, to pass time. And every rest (the moon,
  F2, R and FIX's own) is fast: many game minutes pass per frame instead of one every 15 ms, so a full rest of
  21 h 20 min takes under a second instead of about 20 s. Every minute still counts (healing, timed events,
  a wandering-monster check every 10 minutes), an encounter stops the rest at the minute it happens, and Escape,
  Space, Enter or a click still end it. Settings: `right_click_rest`,
  `rest_until_restored`, `fast_rest`.
- **buffs** (on, since v3.16.0): the party's long-lasting spells in one click, and a countdown on everything
  temporary. Two buttons sit on the bar with the area's name under the view while you explore: **BATTLE** (key **V**: Armorplate, Magic Screen,
  Enchanted Blade, Deflection Screen, Mirror Mirage) and **TRAVEL** (key **T**: Create Light, Feather Fall, Magic
  Bells). A click casts only the spells on the list that are below the target (60), the lowest first, each by the
  member with the most magic to spare; everyone keeps 30 % of their full magic. Click again and nothing more is
  cast until something runs low; click while it casts to stop it. A button is lit while something on its list is low and can be cast. The casts cost
  what they always cost and play at fast-combat's COMBAT SPEED.
  Right-click a button to choose its spells (Sonic Shield and Spiderscale are there too), the target and the
  reserve; it shows who knows what and what is running now, and saves your choice.
  **Icons side by side** (since v3.17.0), exploring and in fights: the game gives each party spell's icon a fixed place along
  the top or the bottom of the view, so a few running spells stand scattered. They now stand in one row at the top
  left, battle spells first, and close up when one runs out (`gather_icons = false` puts them back).
  **Countdown on the game's icons**, exploring and in fights: each party spell's icon in the view carries its
  number, which is both its strength and its time left (1 less with each step, attack, round and cast); orange at 10 or
  less. Rest the pointer on the icon for what the spell does, what is left and which spells cast it.
  **Badges on the portraits**: each character's conditions and temporary bonuses, a short code and about how many steps
  are left (an infinity sign when it never wears off by itself, such as Curse or Disease); red harms, green helps, and the pointer
  brings up the details. With more than four, the last one says how many more there are.
  Settings: `battle`, `travel`, `battle_target`, `travel_target`, `reserve`, `buttons`, `gather_icons`, `party_badges`,
  `portrait_badges`. The buttons need fit-screen; the keys work without it.
- **character** (on, since v3.0.0): a character screen of its own, on tabs, drawn in the game's own look (its
  stone, frames, buttons, fonts and bar colours, read from your copy of the game; nothing is shipped). It opens
  wherever the game opens a character: **I** while exploring and a character's hand slot or EQUIP (also
  key-map's `action_equip` key, and Tab or a hand slot in the Inventory Workshop) on **EQUIPMENT**, a portrait
  (or a party row in side-panels) on **STATS**, the backpack icon (also key-map's `inventory` key and the
  panel's small icon) on **WORKSHOP**. A character with points to spend or spells to scribe still gets
  the game's review screen from the portrait, where that is done; the STATS tab's REVIEW SCREEN button opens it
  any time. **EQUIPMENT**: the selected character on a figure with all ten places (Head .. Quill), the armour
  values, hit points, spirit, vitality, magic and load, beside all 100 of the party's items, in the game's own
  pictures (with its marks for forged, sharpened, poisoned and enchanted items). Drag an item onto
  the figure to put it on or onto a cell to take it off, or click it and then click where it goes; right-click
  puts a cell's item on or takes a worn one off; items the character can't wear are grey. The **LOOK**, **USE**,
  **ASSAY** and **DROP** buttons under the figure (since v3.0.1) run the game's own actions for the selected character: click
  one, then an item (or pick the item up first, then click the button); Escape or right-click lets go. The
  game's windows (the description, ASSAY ITEM) show over the game's screen until a click, and its messages
  appear on the character screen. A worn item can be looked at and assayed; DROP takes it off first; USE wants
  it taken off, as the game uses items from the party's pack. **TAKE** (since v3.1.0) closes the screen with the
  item held on the game's pointer, ready for the world: a click on a locked door or chest with a key, an action
  icon, the floor (a worn item comes off first). Category tabs beside
  the items (all, weapons, armour, scrolls, potions, food, ammunition, keys and quest items, other; each with its
  count) gather a tab's items into the first cells, with the free slots after them; items keep their slots, so
  dragging, the buttons and the hover work as on ALL. SORT orders the tab shown (on ALL everything, by tab).
  AUTO-STACK, SORT, SPLIT and the filters sit in one set under the grid, flush left; pointing at AUTO-STACK, SORT
  or SPLIT says what it does.
  **SPLIT** (or split-stack's Shift + click on a stack in the grid) splits a stack by split-stack's rules: half of
  it (rounded down) is carried, the larger half stays. While it is carried the mouse wheel or + / - take one more
  or one fewer, right-click or Esc puts it back as it was, and dropping it on its own stack or on a like one joins
  them again (as AUTO-STACK would, page 1 only); put it in an empty cell or on a character to keep it apart. The
  button works with split-stack off too (charges then never split). The part goes to
  an empty cell of page 1, else to the pages (quest items, keys and bags stay on page 1, so with page 1 full they
  don't split). Both parts keep their junk and lock marks.
  **AUTO-STACK** merges every pair of items the game would merge when one is dropped on the other (arrows,
  balls, potions' and wands' charges, and with game-fixes' `more_stacks` scrolls, spellbooks and the like), through
  the game's own merge, but only copies with the same flags (an unidentified copy never joins an identified one, a
  poisoned one never a clean one; where an identified copy was found doesn't matter, except that an NPC's own
  item and one taken in the Necropolix keep apart); a full stack (254) keeps
  the rest in its cell, and stacks of charged items (Caduceus, berries, rations) only with game-fixes'
  `charged_stacks` on, so no use is lost. It says how many stacks it merged.
  Find things in the party's items with the search box (click it and type part of a name; Esc clears it,
  Enter leaves it) and the filters: unknown (not identified), usable by the selected character, better than
  what is worn, critical, cursed (once assayed with Super ID), sellable. They combine with each other and with
  the tab, the matches gather at the front of the grid with a count ("7 OF 63"), and they stay set until the
  game is closed.
  **Pages** (since v3.2.0): the party's items are no longer capped at 100. With the 100 cells full, a new item
  goes onto page 2 and on (quest items, keys and bags always stay on page 1, swapping an ordinary item out). Page
  arrows and page tabs with counts sit above the grid; **PgUp** / **PgDn** turn them, NEW PAGE adds one, and
  dropping an item on a page tab moves it there. Items on the pages recharge as in the 100 cells, quests, NPCs
  and locks find them, and when the game asks for an item (SELL, USE ...) PgUp / PgDn shows the pages on its
  item bar. The pages are kept in your save itself; the game without the mod loads that save and ignores them.
  Before uninstalling, `grimoire-mods pages-back` (or the manager's button) moves page items back into a save's
  free slots as far as they go; the manager warns you at uninstall. `page_weight` (off) adds a share of the
  pages' weight to each character's load (the game counts only worn items).
  **JUNK** and **LOCK** (since v3.2.0; keys **J** and **L** on the item under the pointer): a J or a padlock
  in the item's cell, kept in the save. A locked item is left in place by SORT and AUTO-STACK and can't be
  dropped (also from quick-equip's menu or the game's floor button); AUTO-STACK stacks junk only with junk. In a
  shop, SELL asks "SELL ALL JUNK" first when you carry junk: every junk item, from any page, is sold through the
  game's own sale at its prices, with one total at the end. Critical (quest) items can't be junk.
  **ASSAY ALL** (since v3.2.0): the selected character assays every unidentified item the party carries or wears,
  in one go, by the game's own test (no rolls are involved: a failed item stays failed until the skill grows),
  with one summary line. The frames now use the game's own gold chain border and the equipment screen's dragons
  (since v3.2.0), in the window style chosen in your game.
  **STATS** (the review screen's record, vitals and points to spend, each attribute's base, item, temporary and current value),
  **SKILLS** (base, item bonus, temporary bonus, value and training progress, and info's text on what the skill does and how it
  trains), **SPELLS** (the known spells by school, where each can be cast and its cost per power, and info's
  text: fizzle and save numbers for this caster, what the spell's script does), **CONDITIONS** (all thirty,
  active ones lit with their strength, the spells running on the whole party, and the sixteen resistances), **PARTY** (everyone's worn gear in one
  table; a click opens that character), **WORKSHOP** (FORGE, SHARPEN, POISON, ENCHANT and MERGE by the game's
  own rules: what the game offers where the party stands, at a forge, hearth, shrine or alchemy bench, MERGE
  anywhere, each to a character who knows the craft, with the skill and value it needs and why a craft is shut;
  pick a craft, then click an item (MERGE: the first item, then the second); the item panel lists what an
  identified item merges with; a button opens the game's own Inventory Workshop). The strip of portraits at the
  top (or **1**..**8**) picks the character;
  **Tab** / **Shift+Tab** change tabs; **Escape** or **I** closes. Every move goes through the game's own rules
  (race, class, sex, curses, two-handed weapons, the spell some items cast when put on) and its own messages.
  Not in a fight. On a wide screen (with fit-screen, 1920×1080 and wider) the screen takes the side bars while
  it is open: the party's cards on the left (click one to pick it, drop an item on one to put it on that
  character; the ones who can't wear it are dimmed) and the item under the pointer on the right (info's
  description and the comparison with what the character wears) with the latest messages; the picture then
  drops its strip and bottom line. On a 4:3 screen the bottom line shows the comparison in one line.
  Point at a stat or bar on the EQUIPMENT, STATS and CONDITIONS tabs or on a party card (armour values, hit
  points, spirit, vitality, magic, load, the record, the points to spend, each attribute, each condition and
  each resistance) to see what it is and what it does, with this character's numbers: TAC as NAC + BAC + CAC +
  IAC + MAC (and the party's Armorplate on top, shown as "14+84", since v3.16.0), IAC by worn piece, CAC by condition, how each bar comes back and what 0 does, a resistance as its
  base, items, condition percent, magic part and skill (Meditation, Astral Vision, Mephistics), what it is
  used against and what raises it, a condition's effect and how it wears off. It shows in the right bar, or on the bottom line on a 4:3 screen.
  While an item is held or pointed at (since v3.2.0), the LOAD line shows the load after the move and the
  Encumbrance it would give, orange when it goes up a step (encumbered, 60 % where turns are lost, above 90 %
  where most actions are refused) and green when it comes down. The screen opens as it was left (since v3.2.0):
  tab, category, search, filters, page and character; the hand slots, EQUIP, portraits and the backpack still
  open their own tab, and `remember` (off) keeps it across restarts.
  **Drops** (since v3.2.0): dropping a quest item, an enchanted, unidentified or magical item, or one worth
  `drop_confirm_value` gold or more (100) asks first in the game's own box, from the screen's DROP, quick-equip's
  DROP or the floor button; junk never asks. **Ctrl+Z** (exploring or on the screen) takes the last drop back
  exactly as it was while the party stands on that square (a step, another area, a fight, a save or a load ends
  it). Without game-fixes the game's floor keeps only an item's kind, number and charges, so an item picked up
  from the floor the normal way comes back without its enchantment, identification or marks; game-fixes keeps
  them (since v3.3.0), and Ctrl+Z still puts the item back into the cell it came from.
  Settings: `key`, `equipment_screen`, `review_screen`, `workshop_screen`, `pages`, `page_weight`, `remember`,
  `drop_confirm`, `drop_confirm_value`, `drop_undo`.
- **side-panels** (on, since v2.1.0): on a wide screen, panels in the black bars beside the
  picture: **party** (each character's hit points, spirit, vitality and magic, conditions with their strength, a
  LEVEL UP marker; click a character to open their review screen), **map** (the area drawn the way the game's own
  map (F3, or M with key-map) draws it, with the game's own symbols: walls, doors, stairs and the other markings,
  the party's arrow, your F7 breadcrumbs, your footnotes with their text, and the route while the party walks one
  (EXIT & WALK, or F8 back to the breadcrumbs); the area's name and explored %; the mouse wheel zooms, a click
  opens the game's map), **messages** (a scrollable history of the message area, fights included) and **info** (the info
  mod's description of what's under the pointer, otherwise your Quest Notes for the area) and **guide** (the
  guide's page for the area the party is in, following it from area to area; the wheel scrolls, a click opens a
  spoiler or follows a link, a right click goes back to your area; not in the default bars). Choose which panels go
  in which bar, and their order, on the manager's side-panels page (`left`, `right`; e.g. `left = "party, map"`).
  The panels are drawn in the game's own style, with its stone wall, framed boxes, name plates, parchment, stat
  bars and fonts, read from your copy of the game when it starts. The bars are 760 px wide at 3440×1440, 480 px at 3840×2160 and 240 px at 1920×1080, and the panels scale with
  them. The party panel shows each bar's full name (HIT POINTS, SPIRIT, VITALITY, MAGIC) above it; at 1920×1080
  the bars are too narrow for those, so they show the game's short HPS/SPI/VIT/MAG, or two bars a line under
  the full names when the party panel has its bar to itself (`left = "party"`), and "21/21" or only the current
  value. `party_text` sets the colour of the party panel's names, bar names and numbers: `game` (the default),
  `white`, `black`, `gold`, `blue`, `parchment`, `green` or `red`. Bars narrower than 200 px (16:10 screens such as 1680×1050, any 4:3 screen) stay
  black.
  **Quick-use bar** (since v3.2.0): the party's potions, scrolls and food with their counts, pages included. Click
  one, then a portrait or a party row, and that character uses it through the game's own USE; point at one for its
  description; a right click pins it to the front (kept in `mods\quick-bar.txt`). It sits at the foot of the
  right bar (`quick_bar`: `right`, `left` or `off`); on a 4:3 screen it is a strip over the Grimoire title between
  the moon and dice buttons. It hides in fights.
- **notebook** (on, since v2.0.0): an in-game notebook for your own notes. Press **N** while exploring and a page
  opens over the screen; type as in any text box (Enter, Backspace, Delete, the arrows, Home/End, Page Up/Down,
  Ctrl+Home/End, the mouse wheel scrolls; accented letters from dead keys work). **Ctrl+L** writes where the party
  stands, e.g. `Briarpatch Woods (x 4, y 12, facing E)`, and **Ctrl+V** pastes (AltGr+L isn't taken for Ctrl+L). **Escape** closes it. Not in a fight. The notes are one plain text file,
  `mods\notebook.txt` next to the game, shared by all your games; it is saved when you close the page and a few
  seconds after you stop typing, and you can edit it outside the game too. `key` picks another key (a letter, a
  digit or F1..F12); don't also list that key in key-map. Under Proton started by Steam the game gets
  your system's locale and every layout types. If the game runs in the C locale instead (Proton started some
  other way), only Western European letters can be typed (é, ö, ñ, ó and the like, dead keys included), and
  `mods\loader.log` says `Wine's Unix code page is 20127, not UTF-8`; with Russian or another layout without
  Latin letters as your only layout, N then doesn't open the notebook: set `key` to an F-key or a digit.
- **guide** (on, since v2.4.0): a complete guide to the game inside it. Press **G** while exploring and the guide opens over
  the screen on the page and section for the area your party is in. Type to search the whole guide (Up and Down
  pick a result, Enter opens it), a click (or **Tab** and **Enter**) follows a link or opens a spoiler (they stay
  folded until you do; search results never show spoiler text), a right click, **Backspace** or **Left** goes back, **F1** or **Ctrl+T** shows the
  contents, **F2** or **Ctrl+H** your area's page, the wheel, arrows and Page Up/Down scroll, **Escape** closes. Not in a fight. The text
  is built into the loader (no download, works offline). `key` picks another key (a letter, a digit or
  F1..F12); don't also list that key in key-map. On a wide screen side-panels can show the guide too (below).
- **portraits** (on, since v2.0.0): your own character portraits. Put PNG or BMP pictures (any size; they are
  scaled to the game's 70×70 and its colours) in `mods\portraits\` next to the game, then right-click a portrait,
  choose CHANGE PORTRAIT and press **More** (it takes Suggest's place while the folder holds pictures) to pick
  one of yours. The same window opens when you create a character in the Library (and its CHANGE PORTRAIT) and
  when you click the portrait on the character review screen. Up to 40; the choice is saved with the game, and
  `mods\portraits\slots.txt` keeps each file on its number. A picture added while the game runs shows the next
  time the window opens, the first one included. If a file goes missing, the character shows a stock portrait.
- **translation** (on, since v3.3.0; does nothing until a language is picked): plays the game in another
  language. Put a translation's `.po` files (made from **Export game text**, below) in
  `mods\translation\<language>\` and pick that language on the mod's page. The game's text, the NPCs' dialogue and
  topics and the exe's own labels are replaced; messages are wrapped again to their boxes; translated topic words
  and password answers work beside the English ones (also typed without accents). Letters the game's fonts lack
  (accents, Cyrillic, Greek, Chinese, Japanese, Korean, Hebrew, Arabic ...) are drawn in a font of Windows or of the
  Proton prefix (`font`, Georgia by default, with fallbacks for other scripts; `size`, `bold`). Once a language
  has such letters, all of its text is drawn in that font, so a message box or list never mixes two typefaces
  (since v3.9.0); the tiny HPS/SPI/VIT/MAG labels and the fight box's ornaments keep the game's font.
  A spell's description, tiny in the game, gets the largest letters that fit its box (since v3.17.1).
  `own_font = "all"` does the same in English, `"line"` only for lines that need it. Typing letters outside Latin-1 under Proton
  isn't possible. `grimoire-mods check-text FOLDER` checks a translation without starting the game.
- **smooth-turn** (on): turns and side-steps animate again under Proton. The game times each of their 16
  frames with a 1-millisecond wait that Windows rounds up to its ~16 ms clock tick; Wine doesn't, so a turn was
  over in under 20 ms and the view jumped. Now a turn takes about a quarter second, like a step forward
  (`frame_ms`, default 15; 1 = the game's own value). On Windows nothing changes.
- **fast-combat** (on, since v1.2.0; one speed setting since v2.7.0): one combat speed, from the game's own pace
  to instant. Pick it in the game: SETTINGS (main menu, or the game menu: dice icon or F5), the new row **COMBAT
  SPEED**: NORMAL (the game's own pace, about 38 s a round for eight characters against three worms), FAST (about
  15 s), FASTER (about 4 to 11 s), FASTEST (about 5 to 8 s) or INSTANT (the default: about half a second; every
  line is still drawn, and the side-panels message log keeps them all to read back). The choice applies at once and
  is saved as `speed` (`"normal"`, `"fast"`, `"faster"`, `"fastest"`, `"instant"`), which the manager shows too.
  Below NORMAL, the pause after each combat message depends on what happened: misses and blows that don't get
  through go by quickest, hits in the middle, and kills, critical blows and a character falling stay longest (at
  least 0.6 s). Animations and missiles keep the game's own steps, played faster, and so does the monsters' approach
  when a fight begins (about 0.9 s at NORMAL, 0.13 s at INSTANT); the orders screen and everything
  outside the round run at the normal pace. Enter still skips a message pause.
  `hold_key` (`"shift"` by default, `"ctrl"`, `""` = none): hold it during a round to play the rest of the round out
  instantly. `stop_on_danger` (on): when one of your characters dies, falls unconscious or drops below
  `danger_hp_percent` (25 by default; 0 = only when someone falls) of their hit points, the fight waits for Enter
  ("FLINT IS DOWN! (ENTER)" or "FLINT IS BADLY HURT! (ENTER)"), at every speed and with the hold key down too.
  `stop_on_lost_gear` (on, since v3.6.0): when Armor Rot or Weapon Rot destroys a worn weapon, shield or armour of
  one of your characters, the fight waits for Enter ("AGATHA LOST EQUIPMENT! (ENTER)"), so you can change tactics.
  `traps` (on, since v3.7.0): the messages and pictures of a sprung trap (a trapped chest or door, a pit, lava
  and the like) play out at the combat speed too, instantly at INSTANT or with the hold key down; every line still
  goes to the message log, and a trap never stops for danger.
  `casts` (on, since v3.8.0): a spell cast or an item or scroll used outside a fight (the SPELL and
  AUTOHEAL actions, the fix mod's FIX) also plays out at the combat speed: at INSTANT or with the hold key down a
  cast takes no noticeable time, at NORMAL the game's own pace; every line still goes to the message log.
  `fast_rewards` (on): after a won fight, VICTORY, the experience, the gold and the "new spell" and "level up"
  notices come at the combat speed (no pauses at INSTANT: about 0.4 s instead of 3 to 5 s); the item window still
  waits for you. `skip_spell_animations` (off by default) leaves out the animation of a spell being cast; its sound
  and effect stay. The colour flash of Blinding Flash (glowmoths) and Solar Flare follows the speed since v3.17.3: left
  out at INSTANT or with the hold key down. Settings from earlier versions (`instant`, `speed_percent`, `message_pause_ms`) are turned into the
  nearest `speed` the first time the game starts with this version.

Every game bug these mods fix, with the setting and the release: [docs/bugs-fixed.md](docs/bugs-fixed.md).

How the game works inside (combat, characters, skills, spells, items, NPCs, the world map, the 3D view, the screens, saves), for modders:
[docs/re/README.md](docs/re/README.md).

Changing difficulty mid-game: the game already has it. Open the game menu (the dice icon or F5), SETTINGS, and
change DIFFICULTY LEVEL. But a bug kept fights from taking the setting (each came out a level lower than the
last, so the grades felt alike); game-fixes' `fight_difficulty` (on) fixes that, so
each fight now takes the level you set; `npc_difficulty` (on) makes NPCs' stats follow it too. The info mod's
text on the game menu icon says so.

Dropping quest items: SETTINGS, CRITICAL ITEM LOCK, set to NONE, lets you drop quest items on the floor (ALWAYS
and ADAPTIVE both keep them; quest items can't be sold either way). With game-fixes' `leave_follows_lock` (on,
since v2.0.0) NONE also lets you LEAVE a quest item in the TAKE/LEAVE window (it goes to the floor). The info mod (`critical_hint`, on, next
release) adds this to the game's "CRITICAL!" message when it refuses; in the TAKE/LEAVE window, with
`leave_follows_lock` on, the refusal reads "CRITICAL! SEE SETTINGS".

## Installing, and the manager app

[docs/install.md](docs/install.md) covers installing on Windows, on Linux / Steam Deck (Proton) and on a Mac in a
Wine wrapper (CrossOver, Whisky, Wineskin), updating and uninstalling. In short: copy `version.dll` into the game
folder; on Linux also set one launch option in Steam; on a Mac set one DLL override in the bottle's Wine
configuration (`version`, Native then Builtin).

The **manager** (`grimoire-mods`, for Windows x64, Linux x64 and macOS on Apple silicon, on the Releases page) does
this for you. It finds the game in your Steam libraries, GOG copies (GOG Galaxy and the GOG installer on Windows,
Heroic and Lutris on Linux) and CrossOver, Whisky and Wineskin bottles, installs and
uninstalls the loader (keeping your settings), switches mods and changes their settings, sets the Proton launch
option (or the bottle's or launcher prefix's DLL override), checks for a new release each time it starts, and starts the game with its **Play** button (since v3.10.0; through Steam for a Steam copy, Heroic or Lutris for theirs, `Grimoire.exe` for a GOG copy on Windows; not for Wine bottles, which start from the bottle; also `grimoire-mods play`). Mac support is untested:
nobody working on this has a Mac, so the Mac steps were checked with plain Wine on Linux only. Updates
are verified against the release's `SHA256SUMS` before anything is replaced. Every action also works from the
command line (`grimoire-mods --help`), for example `grimoire-mods update --check`. For translators (since v3.2.0),
`grimoire-mods export-text` writes the game's text from your own copy into UTF-8 `.po` files and the
**translation** mod plays a translation in the game (see [docs/install.md](docs/install.md)); started without a command it
opens its window (in development builds; the released manager does so only outside a terminal on Linux).

## Why the game crawls under Proton/Wine

Without the fix, the mouse under Linux (Proton) lags seconds to minutes behind, and the game can't be quit
normally.
The cause isn't the mouse or the GPU. Every frame, the game asks DirectMusic whether its music is still playing.
Under Wine's built-in DirectMusic the game takes the "not playing" branch every time, so it restarts the track and
then sleeps 200 ms. That leaves about four frames a second, each handling one queued mouse move.

**music-fix** gives the game the right answer while a song is due to play, so it restarts only when the song
really ends. On Windows, or once Proton ships Wine's own fix, it stays out of the way. Without the loader, the
old workaround still works (no music, sound effects stay): in Steam, open the game's Properties → General →
Launch Options and enter

```
WINEDLLOVERRIDES="dmime,dmusic,dmloader,dmsynth,dmband,dmstyle,dmcompos=d" %command%
```

## Music under Proton

Under Proton the game's music was silent: it is a MIDI score that needs a General MIDI instrument set, which
Windows has (`gm.dls`) and a Proton prefix doesn't, and Wine also skipped the game's request to load the
instruments. music-fix now loads them, and on Linux the manager's **Install** (or `grimoire-mods music`) downloads
Microsoft's DirectX redistributable of April 2006 once (54 MB, checksum-checked, the same file winetricks'
`gmdls` uses) and puts its `gm.dls` into the game's Proton prefix. The prefix exists after the game's first start
under Proton. By hand: `protontricks 650670 gmdls`. The old no-music launch option above is no longer needed.

## Supported build

Only the current Steam build is targeted: `Grimoire.exe` version 3.0.0.0-R, sha256
`85889efb06fe23671e9abccc746686bea69023e012fbb68746d1019366e516e8` (Steam build 4388404). The loader refuses to
patch any other build.

## What this repo doesn't contain

No game files, extracted assets or game text. Tools read them from your own install.

`tools/scrape/` holds the script used to collect public player posts (Steam discussions and reviews, the GOG
forum) to find what players most want fixed; it fetches slowly and only posts from the game's release on. The
collected posts themselves are not in this repo.

## License

MIT, see [LICENSE](LICENSE).
