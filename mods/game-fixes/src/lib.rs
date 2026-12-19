//! game-fixes: plain bugs in the game, fixed (each fix can be turned off).
//!
//! **HIGHLIGHT KEYWORDS works backwards** (community B23: "underlines with NONE"). The Configuration option is
//! game.cfg field 0xB (0x6C34EC); its value list (0x6B4090) is 0 = UNDERLINE (the default), 1 = NONE. The two
//! text routines that use it (0x5D98C0, 0x5D9E70) run the keyword marker 0x5D9500 (each word looked up in the
//! keyword table, matches marked) only when the field is 1, so UNDERLINE marked nothing and NONE marked the
//! keywords. The fix compares with 0 instead (`cmp dword [0x6C34EC], 1` → `, 0` at 0x5D9B31 and 0x5D9FE6).
//! Notes: docs/re/keywords.md.
//!
//! **Shop-identified items stay unknown** (community B8: a spellbook identified in a shop and bought can't be
//! scribed, "FAILED TO ID ?SPELLBOOK?"). The game keeps two records: bit 25 of each item's flags (this copy is
//! identified; item lists and Assay read it) and a bitset of item types the party knows (game object +0x8B62, one
//! bit per item id; item names, scribing and combat read it). Every identify sets both, except the shop's
//! IDENTIFY (0x572710), which sets only bit 25. `shop_identify` makes it record the type too; makes the shop's
//! "type already known, no roll needed" test look at the item's id instead of its slot number (0x572C4B pushes
//! the slot); and, for items bought before the fix, records the type when an item whose copy is identified is
//! used (0x56E7B0). Notes: docs/re/items.md.
//!
//! **Same-item recipes in the workshop** (B11: the fishing line pieces only merge on the item bar). Two identical
//! items (two 25 ft lines make a 50 ft one) go to the recipe check on the bar, but the Inventory Workshop's MERGE
//! (0x61D240) only tries to stack them. `workshop_recipes` sends identical items that can't stack to the recipe
//! check, as the bar does (this also lets the workshop brew MegaBrew I..IV into the next one, with the skill the
//! recipe asks for).
//!
//! **Ammunition shows a wrong count when one is left** (B11: "shot the whole stack as a single arrow"). Arrows,
//! darts and stones count by quantity (+3): every way the game makes them (0x501950, the treasure tables
//! 0x4FD820, shop stock, starting kits) puts the count there, and firing takes one from it (0x53F750). Their
//! charges byte (+2) is left over from the definition's range (12..36 for arrows) and means nothing to a shot,
//! but the item hover (0x56CCE0) and the item lists (0x508900, 0x505D20) show `CHARGES# n` when the quantity is
//! below 2. So the last arrow of a stack reads as 12..36 arrows. `ammo_stacks` hides the charges of ammunition
//! (definition class byte +6 = 4, stacked by quantity) at those three places, and of power cells (class 5, but
//! fired by the Muon Beamgun and Phased Plasma Rifle as missile ammunition: definition attack mask +0x2D bit 5).
//! Notes: docs/re/items.md.
//!
//! **A thrown stack with a spell on hit loses extra items** (darts, lead balls, Krakklers). The attack routine
//! (0x5CF0F0) takes one from a thrown item's quantity (0x53F750), and on a hit that casts the item's spell it also
//! "uses" the item (0x53F590): a charge off, and at 0 charges an item with definition bit 6 loses one more from
//! its quantity and gets a fresh random charge count. Thrown stacks count by quantity (their charges byte is a
//! leftover, see above; the spell's power for a throw is a fixed 1), so a Quick Start lead ball (charges 1) cost
//! two balls on every hit. Fired ammunition never had this: the missile branch casts with the use flag off.
//! `thrown_ammo` sends the thrown branch there too (one byte: `je` at 0x5D20FA to 0x5D208C).

//!
//! **Merging stacks of charged items loses uses** (B11: Caduceus 7 + 5 gives "2"): see `merge.rs`.
//!
//! **Mouse lag with fast mice** (B4): see `mouse.rs`.
//!
//! **Music slider sets a garbled MIDI device volume; effects slider skips playing sounds** (B10): see `sound.rs`.
//!
//! **Spells that stop half-way** (Suffocate never kills, Detect Invisible and Drain Cloud do nothing, …): see
//! `spells.rs`.
//!
//! **Racial powers at power 1** (Mind Flay, Charm, Stinking Bile "never work"): see `racial.rs`.
//!
//! **Armour wraps around in a byte** (B17: monsters' natural armour, Bless's MAC): see `armour.rs`.
//!
//! **A found power cell fires once** (B16): see `cells.rs`.
//!
//! **The Locksmith's Key opens only nine locks** (N1; its text promises many): see `locksmith.rs`.
//!
//! **Unlimited BONUS re-rolls at character creation** (R12; an option, off): see `rerolls.rs`.
//!
//! **Destiny reset by a class change or raised by a level-up** to the race's System resistance (outright): see
//! `destiny.rs`.
//!
//! **The leftover bonus at character creation lost or cut** (outright): see `leftover.rs`.
//!
//! **The Codex Troll lost after a dismissal** (outright): see `npcs.rs`.
//!
//! **Q'Orl pulled back into the Bestiary after he was freed** (outright): see `npcs.rs`.
//!
//! **Mr. Zyrinx and Mr. Nebulon, the agents of the third ending, never met** (outright): see `npcs.rs`.
//!
//! **Quest flags and NPC script slips** (outright: the Shellhorn's crab flag, the Kraken flag on a fled fight, Elias
//! Conachur's hand-over, the Pagoda Key, Q'Orl's home, Knok-Knok's reward, Black Pierre's contests, the Entity's
//! magazine): see `quests.rs`.
//!
//! **The Moravia Level VI fountain says ENERGIZING! but gives disease and poison** (outright): see `fountains.rs`.
//!
//! **A two-handed weapon leaves the shield in the Alter hand** (outright): see `twohand.rs`.
//!
//! **The floor wipes an item's flags** (enchantments, identification, junk and lock marks, origin; outright): see
//! `floor.rs`.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code))]

mod action_list;
pub mod armour;
pub mod attack;
mod cells;
pub mod combat;
pub mod conditions;
mod crashes;
pub mod destiny;
pub mod difficulty;
pub mod floor;
pub mod fountain_fill;
pub mod fountains;
mod hands;
mod itembar;
mod leave;
pub mod leftover;
pub mod levelup;
mod locksmith;
mod merge;
pub use merge::{active as charged_stacks_on, is_charged_stack, keeps_uses};
mod brew;
pub mod metabol;
mod mouse;
mod npc_difficulty;
mod npcs;
pub mod plain;
pub mod quest_bags;
pub mod quests;
mod racial;
mod rerolls;
mod shield_guard;
pub mod silence;
pub mod skill_points;
mod sound;
pub mod spells;
mod starts;
pub mod terrain;
mod timestop;
pub mod traps;
pub mod turnloss;
pub mod twohand;
pub mod vitality;

use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "game-fixes";

pub static MOD: ModDef = ModDef {
    id: "game-fixes",
    about: "Fixes plain bugs in the game: HIGHLIGHT KEYWORDS the right way round, shop-identified spellbooks can be scribed, same-item recipes (fishing line) work in the workshop, a single arrow or power cell no longer shows a leftover charges number as its count, a power cell found in treasure fires 99 shots instead of one, the Locksmith's Key opens any lock but vaults without setting off its trap, as its text promises, a thrown dart or lead ball that hits costs one from the stack, not two, merging two stacks of charged items (Caduceus of Life, berries, rations) keeps every charge and item, an NPC who takes an item handed over (a hungry NPC given rations) takes one of a stack and a trap's fall breaks one of a stack, not all of it, the pointer is normal in the game menu and quest notes, no cursor lag with fast (1000 Hz) mice, the volume sliders work cleanly, spells whose script had a broken line (Suffocate, Detect Invisible, Drain Cloud, Glory Trumpet, Power Nimbus, Revealer Mist, Shrill Sound) work, Revealer Mist reaches the whole party, Magic Drain and Life Drain no longer raise the caster's maximum spell points or hit points, Rainbow Rays damages instead of healing, the Hold spells hold instead of cursing, Mental Law and Universal Law raise mental skills, Aquagenesis summons, Ventriloquism, Crypt Clarion and Comet of Doom test their save as written, Death Cloud spares golems and Suffocate elementals, racial powers of created characters are cast at the power that does the most for their skill, and their racial skill trains with use, conditions change the stats they are meant to (Encumbrance slows SPE and AGI instead of halving CON, no more skills gained or lost to Disease or Charm), each race ages from its own old age, not 90, the item bar's double-right arrow wraps cleanly, a two-handed weapon puts the shield (or other Alter item) into the pack instead of leaving it worn, an item put on the floor and picked up again keeps its enchantments, identification and junk or lock mark, invisible, blinking and hidden characters can only be struck by foes who see through it, a fight can hold the four monster groups its screens are made for, every fight uses DIFFICULTY LEVEL (fights used to drift below it) and NPCs' stats follow it too, a grey action icon refuses the action, enemies' cast lines no longer show \"@SPELLTAG\" and show a monster's own verb (SINGS, YELLS, FIRES CANNONS ...), spells bound to water or to ordinary ground stop at \"NOTHING HAPPENS\" elsewhere instead of working anyway, a guard who can't act (asleep, paralysed, dead) no longer takes the blows meant for the character they shield, ENCHANT keeps to its Devotion 32 rule, the Quest Locker and Quest Pouch hold quest items and quests find items inside the party's containers, Mistral, Medea and Kroondergraf can be met again after a talk or a dismissal, Admiral Boondoggle and Jaqque Nefarge can join the party (FEL and DEV 10, Nefarge with a portrait), Mr. Zyrinx and Mr. Nebulon, the agents of the third ending, start on the Mountain Plateau and roam from there (they stood in no area and could never be met), skill points left unspent at a level-up are still there after the next one, Neriad's Shellhorn needs the Hermit Crab put back in its pool (not a walk through the Sacred Pools' gate), fleeing the Kraken no longer counts as killing it, Lord Ahriman learns of Elias Conachur's hand-over, Lieutenant Shrike gives the Pagoda Key even when his third task ended through the Mandarin rumour, Q'Orl goes to the Astral Plane and goes back there if his old cell in the Bestiary calls him in, Knok-Knok pays the hive reward's gold once, Black Pierre's contests use the speaker's skill and can be won only once per level, the Entity knows the World Mgr. Monthly from the Bones Of Xerxes, and stepping or falling into a cell that belongs to no area (the Skulheim pier, the Alien Barracks' broken glass, pits in the Tower of Knossos) no longer crashes the game. An option (off by default) makes Time Stop last longer; another (on by default) lets scrolls, spellbooks, keys, herbs and reagents, treasure and other items the game never stacked stack. Helpful fountains and magic pools fill a character up in one drink (on by default). A shortcut (on by default): in the TAKE/LEAVE window, Shift + click on LEAVE ITEM leaves every item still offered.",
    enabled: true,
    defaults: "# HIGHLIGHT KEYWORDS (Configuration) did the opposite of what it said: UNDERLINE marked nothing and\n\
               # NONE marked the keywords. true = fixed.\n\
               keyword_setting = true\n\
               # Items identified in a shop and then bought stayed unknown to the party: spellbooks couldn't be\n\
               # scribed (\"FAILED TO ID ?SPELLBOOK?\"). true = fixed (books bought earlier are fixed when used).\n\
               shop_identify = true\n\
               # MERGE in the Inventory Workshop ignored recipes made from two identical items (two 25 ft fishing\n\
               # lines make a 50 ft one); only the item bar knew them. true = the workshop knows them too.\n\
               workshop_recipes = true\n\
               # The game menu and the quest notes kept the pointer's last shape from the 3D view (a direction\n\
               # arrow, whose tip is not where it clicks) when opened by key (Escape, F5, F4, J). true = the normal\n\
               # pointer, as the map already does.\n\
               cursor_reset = true\n\
               # Ammunition (arrows, darts, stones, power cells) showed a leftover charges number as its count when one was\n\
               # left (\"CHARGES# 24\" for a single arrow). true = no count shown for a single one.\n\
               ammo_stacks = true\n\
               # Thrown darts, lead balls and stones with a spell on hit lost an extra one from the stack on a hit\n\
               # (every Quick Start lead ball that hit cost two). true = a throw costs one.\n\
               thrown_ammo = true\n\
               # Merging two stacks of charged items lost uses: two Caducei of Life with 7 and 5 charges made\n\
               # \"2\" (the second one's charges gone), berries with 3 + 1 made 2, rations from treasure merged by\n\
               # charges lost the whole second stack. true = every charge and item is kept (7 + 5 is one staff of\n\
               # 12; berries 3 + 1 are 4). Arrows and other ammunition, wands and potions merge as before.\n\
               charged_stacks = true\n\
               # More items stack (a change of taste, not a fix): scrolls, one-use spellbooks, keys, herbs,\n\
               # reagents, powders and bags, treasure and other items the game never stacked merge like arrows\n\
               # when dropped on one another (item bar, workshop MERGE) or by the character screen's AUTO-STACK\n\
               # (into the party's items only). A recipe takes one of each stack (the rest stays on the pointer\n\
               # or goes to a free slot; with none free the recipe isn't made). Not stacked: anything worn (gems\n\
               # such as the Cobalt Sapphire are worn), containers, items with charges or a recharge, items made\n\
               # from two of themselves (fishing lines) and items quests take. Using one takes one, and so does an\n\
               # NPC taking the item handed over (herbs, fish, an egg ...), a trap breaking a bottle and Raise\n\
               # Dead on bones; a stack is sold whole, as arrows are: split one off first (split-stack mod,\n\
               # Shift + click). Stacks stay stacks without the mod or with false (the game counts them\n\
               # right); they just don't merge, and a recipe or Raise Dead then takes a whole stack again (an NPC\n\
               # or a trap takes one of any stack either way).\n\
               more_stacks = true\n\
               # A power cell found in treasure (one cell with 99 charges) was used up by a single shot of the Muon\n\
               # Beamgun or Phased Plasma Rifle. true = every cell holds its shots in its count, as the cells the\n\
               # game makes elsewhere do: a found cell fires 99 times (a stack of 99 stays 99 shots). Cells in a\n\
               # saved game are fixed at the game start or on their first shot.\n\
               power_cells = true\n\
               # The cursor trailed behind the mouse, more the faster the mouse reports (1000 Hz gaming mice):\n\
               # the game handled one queued mouse move per frame. true = only the newest queued move counts.\n\
               mouse_moves = true\n\
               # The music slider also gave Windows' MIDI device a garbled volume (about 20 % at 100, jumping\n\
               # around in between; on Windows it may act on the game's own volume). true = not any more\n\
               # (the music's own volume is set as before).\n\
               music_volume = true\n\
               # Moving the effects slider changed only sounds started afterwards. true = sounds already playing\n\
               # change too.\n\
               effects_volume = true\n\
               # Some spells stopped at a broken line in their script: Suffocate never killed, Detect Invisible\n\
               # and Drain Cloud did nothing, Glory Trumpet didn't cure fear, Power Nimbus didn't restore magic.\n\
               # Revealer Mist did nothing, Shrill Sound never shattered crystal creatures. Magic Drain raised the\n\
               # caster's maximum spell points on every cast, Life Drain the maximum hit points on every hit.\n\
               # Rainbow Rays healed its target by the damage it reported.\n\
               # Others ran the wrong thing: the Hold spells cursed instead of holding, Mental Law and Universal\n\
               # Law never raised mental skills, Aquagenesis never summoned, Ventriloquism never confused, Crypt\n\
               # Clarion and Comet of Doom ignored the save, Death Cloud killed golems and Suffocate elementals.\n\
               # Crypt Clarion, Devil Wind, Dread, Comet of Doom and Ventriloquism cut fear by Cold resistance\n\
               # (now Mental); Comet of Doom hit dim monsters, which its text says it spares (now: a failed save\n\
               # and IQ 20 or more); Summon Elemental, Summon Undead and Summoning II turned hostile more often\n\
               # the better the caster (now, like Summon Hellspawn, when the roll is above the skill).\n\
               # Monsters answering a party spell (Detect Invisible against Invisibility ...) answered one read\n\
               # past the list of the party's casts instead. Monsters' cast lines showed \"@SPELLTAG\" for spells\n\
               # without cast text, and never the monster's own verb (a DreamDuster SINGS).\n\
               # true = those lines run corrected, and cast lines read as they should.\n\
               spell_scripts = true\n\
               # Spells bound to a terrain only said \"NOTHING HAPPENS\" in the wrong one and then worked anyway:\n\
               # Aquagenesis and Hurricane belong in water; Teleport, Dimension Door, Earthquake, Spiking Earth,\n\
               # VivoGenesis, Summon Undead, Create Golem, Pentagram, Feather Fall, Divination, Water Walking and\n\
               # Fire Walking on ordinary ground (not in water, not on the burning floor). true = in the wrong\n\
               # terrain the spell stops there and its points are spent, as for a fizzle; monsters too.\n\
               terrain_spells = true\n\
               # Ship decks are ordinary ground in the map, so Hurricane (a water spell) failed in every fight on\n\
               # a deck, for the pirates as for the party. true = Hurricane counts the decks and berths of the\n\
               # H.M.S. Intrepid and the Snark Mistress as water (only Hurricane; no swimming there).\n\
               hurricane_at_sea = true\n\
               # Racial powers (Aeorb Mind Flay, Vamphyr Charm, Saurian Stinking Bile, Leonar Dread, Drake\n\
               # Firebreath) of characters made in the game were cast at power 1, so the ones with a save almost\n\
               # never worked, while NPCs who join have the race's full power. true = each cast uses the power that\n\
               # does the most on average for the character's racial skill (a high power fizzles at a low skill),\n\
               # up to the race's maximum and what the vitality pays.\n\
               racial_power = true\n\
               # The racial skill behind those powers never improved (the game has no training for it). true = it\n\
               # trains when the power is used, as the casting skills do (a success counts double a fizzle).\n\
               racial_skill_training = true\n\
               # Conditions changed the wrong stats: Encumbrance halved CON instead of SPE and AGI, Fear cut MET,\n\
               # Berserk raised System resistance instead of STR and SPE, and Poison, Charm, Disease, Insanity or\n\
               # Paralysis could make a skill known or unknown. true = each condition changes the stats it lists.\n\
               condition_modifiers = true\n\
               # Every race but Giants got old age 90 (from then on STR, CON, SPE, AGI and MET drop 10% a year).\n\
               # true = the race's own old age from the game's table (Human 70, Rhattu 40, Saurian 50, Drow 180,\n\
               # ...); saved characters get theirs at the next new year.\n\
               old_age = true\n\
               # The item bar's double-right arrow went from cell 91 to \"cell 100\", one past the last (shown as\n\
               # the first cells, so nothing looked wrong). true = it wraps to 0 as it should.\n\
               item_bar_wrap = true\n\
               # Armour kept in a byte wrapped around: a monster whose body parts add up to more than 127\n\
               # (Minotaur, Leviathan, Dragon Tyrant and 11 more) got a natural armour far too low, mostly below\n\
               # zero, which no blow ever bounced off; Bless at power 7 and a casting skill of 131 or more gave\n\
               # negative magic armour and no to-hit bonus. true = they stop at 127.\n\
               armour_overflow = true\n\
               # Invisibility, Blink and hiding worked backwards in combat: a foe who saw through them could not\n\
               # strike you, one who didn't could, and True Seeing made hidden foes harder to hit. true = only a\n\
               # foe who sees through them can strike.\n\
               concealment = true\n\
               # A fight held at most three monster groups: the game counted a 4th group and then refused to put\n\
               # anyone in it, so a 4th group (an encounter's companions, monsters calling for help, a summon that\n\
               # turned hostile: \"NOTHING APPEARS!\") never came, though its screens have room for four.\n\
               # true = up to four groups (the fight's monster limit stays as it was).\n\
               monster_groups = true\n\
               # Fights didn't take DIFFICULTY LEVEL (Configuration) as set: the first came out one level lower, each\n\
               # later one lower again, down to NOVICE and back to the setting (MASTER: 2, 1, 0, 3, 2 ...), so the\n\
               # grades (and a change mid-game) hardly showed. true = every fight takes the setting (or its\n\
               # encounter's own).\n\
               fight_difficulty = true\n\
               # NPCs' stats (hit points, vitality, magic, level, INT) were rolled once at the new game and kept\n\
               # that DIFFICULTY LEVEL for good. true = they follow the setting: set at each game start (a loaded\n\
               # save too) and when SETTINGS is accepted, met or not; a hurt NPC keeps its share of its hit points\n\
               # and a dead one stays dead. NPCs who are or were in the party keep their own stats. The game's own\n\
               # rolls are replaced once by fixed ones in the same range.\n\
               npc_difficulty = true\n\
               # METABOL.DBS (how fast each condition steps: wears off, regenerates) was read with rows one byte\n\
               # short, so most conditions got a neighbour's pace (Encumbrance 50 for a Human instead of 10,\n\
               # Disease 10 for a Barrower instead of 120). true = the data's own values; saved characters and\n\
               # the Quick Start party get theirs when the game starts.\n\
               metabol_rows = true\n\
               # Any Curse, or Encumbrance of 60 % or more, lost every turn in combat (a save against a resistance\n\
               # nobody has). true = the turn is lost with a chance of the condition's percent.\n\
               curse_encumbrance_turns = true\n\
               # Silence stopped talking but not a party member's spells. true = a silenced party member can't\n\
               # cast, in combat or outside it: SPELL and Autoheal are greyed and refused, and one silenced\n\
               # after ordering doesn't cast. Monsters, items and the racial power as before.\n\
               silence_blocks_spells = true\n\
               # The action icon's right-click list offered every action even when the icon was grey (a Blind\n\
               # character's LOOK and EQUIP, a sleeping one's everything), and a click on a grey icon still did\n\
               # EQUIP, SPELL and Autoheal. true = grey means no: the list greys what the icon greys, and a grey\n\
               # action is refused from the icon, the list and the action keys.\n\
               action_list_grey = true\n\
               # An equipped weapon's to-hit bonus counted twice: once inside the capped to-hit bonus (0..40)\n\
               # and once more on top. true = it counts once, inside the cap (a big bonus stops at the cap, a\n\
               # negative one can vanish at 0). Fists, natural attacks and item-bar items are unchanged.\n\
               weapon_to_hit_once = true\n\
               # Blows on party members nearly always hit the Lower armour (named \"Chest\"), sometimes the\n\
               # Upper; Head, Arms and Feet armour never. true = Upper 30%, Lower 30%, Arms 15%, Feet 15%,\n\
               # Head 10%; that piece's armour protects and the message names it. Monsters unchanged.\n\
               hit_locations = true\n\
               # New, not in the game: a trapped lock went off as soon as anyone tried PICK LOCK, whoever tried.\n\
               # true = the character first tries to disarm it: random(1..Inspection + INT/4) above the lock\n\
               # level x 5 disarms it (\"TRAP DISARMED!\", Inspection learns a point; PICK LOCK again for the\n\
               # lock); otherwise it goes off as before. Bumping into a trapped vault door three times sets it off\n\
               # the same way: the party member best at it tries first. The temple chests' guardians always come (a scene, not a\n\
               # trap: no roll there). false = as the game has it.\n\
               trap_disarm = true\n\
               # The Locksmith's Key opened only the nine locks made for it, though its text says it \"opens many\n\
               # chests and doors everywhere ... with no risk at all of setting off a trap\". true = held on the\n\
               # pointer while choosing PICK LOCK, it opens any lock except vault doors and the locks that can't be\n\
               # picked at all (\"LOCK CANNOT BE PICKED!\"), and the lock's trap doesn't go off; the key is used up\n\
               # as before. The temple chests' guardians still come first. false = as the game has it.\n\
               locksmith_key = true\n\
               # Crash fix: a few cells the party can step or fall into (the Skulheim pier's water, the pit behind\n\
               # the Alien Barracks' broken glass, pits in the Tower of Knossos) belong to no area, and entering one\n\
               # crashed the game. true = such a cell takes the area the party came from (a pit is a fall, water is\n\
               # water). false = as the game has it.\n\
               missing_area_cells = true\n\
               # Mistral and Medea (raised from their bones) and Kroondergraf could never be met again after\n\
               # a talk ended without them joining, or after they were dismissed (\"LEAVES PARTY AND GOES TO\n\
               # ...\": they never got there). true = they come back as the other NPCs do: Mistral and Medea\n\
               # after a while, in their home area or nearby (saved games included); Kroondergraf at his fire\n\
               # once the party has been elsewhere.\n\
               npc_return = true\n\
               # Admiral Boondoggle, shipwrecked on the H.M.S. Intrepid, begs to be rescued and has his join lines,\n\
               # but recruiting him only said \"NO ROOM IN PARTY\". true = he joins (FEL and DEV 10: his data has 0).\n\
               boondoggle_joins = true\n\
               # Jaqque Nefarge, Black Pierre's man in the Smuggler's Hideout, could never join (\"NO ROOM IN\n\
               # PARTY\"). true = he joins when recruited (no join line: he has none), with FEL and DEV 10 and a\n\
               # portrait of the game's (his data has neither).\n\
               nefarge_joins = true\n\
               # An NPC dismissed and recruited again forgot what it had learned in the party: spells scribed,\n\
               # skills, attributes, experience and unspent points (only level, HP, magic, vitality and INT were\n\
               # kept). true = it comes back with them. Kept in a free slot of the game's roster of dismissed\n\
               # characters (saved with the game); a created character dismissed later may take that slot, and\n\
               # the NPC then comes back as the game has it.\n\
               npc_keeps_learning = true\n\
               # ENCHANT said it needs Devotion 32 and then enchanted anyway. true = below 32 it stops there.\n\
               enchant_devotion = true\n\
               # Skill points left unspent at a level-up were wiped at the next one: the game stored the new\n\
               # points over the old instead of adding them (BONUS points and spells to scribe were kept). true =\n\
               # they add up, for each category that still has a skill below 100.\n\
               skill_points_kept = true\n\
               # Level-ups on demand (not a bug, a choice): after a fight every character's level-up screen came\n\
               # one after another. true = nobody levels on their own; a character whose experience reached Next\n\
               # Level is told once (\"ZOLTAN CAN GAIN A LEVEL\") and levels, in the game's own level-up screen,\n\
               # when you open their review screen (portrait click). Experience keeps counting, so several levels\n\
               # can wait; a class change waits until they are taken. Nothing extra is saved: without the mod the\n\
               # game levels them at once. false = as the game has it.\n\
               levelup_on_demand = true\n\
               # Fountains on demand (a change of taste): a helpful fountain or magic pool gave a few points per\n\
               # drink, so filling up took dozens of clicks, each with its message and a pause. true = water that\n\
               # only helps (hit points, vitality, magic, spirit, cures) is drunk until it stops helping, in one\n\
               # click, with its message once. Harmful or mixed water acts once per click as before.\n\
               fountain_fill = true\n\
               # The Quest Locker and Quest Pouch refused quest (critical) items, and quests could not see inside\n\
               # any container. true = quests and map events find items in the containers the party carries (and\n\
               # take them from there); the Locker and the Pouch take quest items (the Pouch keeps its item kinds);\n\
               # a container holding a quest item counts as one itself (\"critical\" on its label: with CRITICAL\n\
               # ITEM LOCK on it can't be dropped, and the game refuses it wherever it refuses quest items).\n\
               # Take quest items out of the containers before turning this off: without it quests don't see them.\n\
               quest_bags = true\n\
               # LEAVE in the TAKE/LEAVE window (treasure, loot, items handed over) refused quest (critical) items\n\
               # whatever SETTINGS > CRITICAL ITEM LOCK said. true = it follows the setting as the floor does: with\n\
               # NONE a quest item left goes to the floor (pick it up again there; other left items are gone, as\n\
               # before); ALWAYS and ADAPTIVE still refuse. Selling still refuses quest items whatever the setting.\n\
               leave_follows_lock = true\n\
               # Taking a two-handed weapon out of the Prime hand left the Alter hand greyed on the character\n\
               # panel (hatched, and a click on it no longer opened the equipment screen) until something one-handed\n\
               # went into the Prime hand. true = an empty Prime hand frees it.\n\
               alter_hand_unlock = true\n\
               # Leave all (not a bug, a convenience): in the TAKE/LEAVE window, Shift + click on LEAVE ITEM leaves\n\
               # every item still offered, one by one, each as a single LEAVE would (quest items are kept or go to\n\
               # the floor as above). Select an item first: LEAVE ITEM is grey until one is. false = no shortcut.\n\
               leave_all = true\n\
               # Time Stop (not a bug, a matter of taste): it lasts POWER x 3 ticks, and in combat every attack\n\
               # step of anyone, every turn it makes a foe skip and every round's end takes one, so it ends after a\n\
               # few actions. \"rounds\" = in combat it counts down once per round, POWER x 3 rounds (3..21);\n\
               # \"game\" = as the game has it.\n\
               # Monsters' Time Stop works the same way. Every other spell effect counts down as before.\n\
               time_stop = \"game\"\n\
               # BONUS re-rolls at character creation (not a bug, a matter of taste): the game gives three rolls\n\
               # (the third is kept), each re-roll asking for the dice (6D8 or 8D6) again. true = ROLL AGAIN as\n\
               # often as you like, and it rolls the dice chosen for the first roll at once (one click a roll;\n\
               # each new character picks its dice on its first roll). false = as the game has it.\n\
               unlimited_bonus_rolls = false\n\
               # Every start's own things in one game (not a bug, a matter of taste): the five starts (main menu\n\
               # SETTINGS > GAME START) are open to every party, but some things come with one start only: THE\n\
               # SHRINE's Owl Figurine, WILDERNESS's Key of the Ancients, the Skull of Hathor-Sogg lying in the Eerie\n\
               # Wastes (only that start goes there) and the Sanctuary under Crowl (its hatch in the village cellar\n\
               # opens only from inside). true = a new game, whatever its start, also gets the figurine, the key and\n\
               # the skull in the party's items, and the Sanctuary's hatch at Crowl (38, 10) is open. Only for a new\n\
               # game (Quick Start too), not a loaded save. false = as the game has it.\n\
               all_starts = false",
    init,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// The immediate of `cmp dword [0x6C34EC], 1` (83 3D EC 34 6C 00 01) in 0x5D98C0 and 0x5D9E70: the last byte.
const KEYWORD_CMP: [u32; 2] = [0x005D_9B37, 0x005D_9FEC];

/// Global holding the game object (party, item slots, known item types).
const GAME_PTR: u32 = 0x006C_34B0;
/// Game object: bitset of item types the party has identified (bit `id % 8` of byte `id / 8`).
const KNOWN_TYPES: usize = 0x8B62;
/// Data-pack record lookup (cdecl: resource type, entry within the type, record size, index) → record address.
const RECORD: u32 = 0x0056_6340;
/// Item definitions: resource type 0x13 (`RPGITEMS.DBS`), 0x72 bytes each, indexed by item id.
const ITEM_DEFS: u32 = 0x13;
const ITEM_DEF_SIZE: u32 = 0x72;
/// Item definition word +0, bit 9: stackable by quantity.
const DEF_STACK_QTY: u16 = 1 << 9;
/// Item definition word +0x20, bit 15: merged by adding charges.
const DEF_MERGE_CHARGES: usize = 0x20;
/// Item flags (+4) bit 25: this copy is identified.
const ITEM_IDENTIFIED: u32 = 1 << 25;

/// Shop menu 0x572710, IDENTIFY succeeded: `mov edx,[ebp-0x58]; mov eax,[ebp+0xC]` (slot, shop's item list), then
/// the item's flags get bit 25.
const SHOP_ID_OK: u32 = 0x0057_2C8E;
const SHOP_ID_OK_OLD: [u8; 6] = [0x8B, 0x55, 0xA8, 0x8B, 0x45, 0x0C];
/// Same menu, "type already known?": `mov ecx,[ebp-0x58]; push ecx; mov ecx,[0x6C34B0]` before the call to
/// 0x5F5B00 at 0x572C55, which should get the item's id, not its slot.
const SHOP_KNOWN_TEST: u32 = 0x0057_2C4B;
const SHOP_KNOWN_TEST_OLD: [u8; 10] = [0x8B, 0x4D, 0xA8, 0x51, 0x8B, 0x0D, 0xB0, 0x34, 0x6C, 0x00];
const SHOP_KNOWN_CALL: u32 = 0x0057_2C55;
/// Use item 0x56E7B0(character, item) (`ret 8`): its prologue `push ebp; mov ebp,esp; push -1`.
const USE_ITEM: u32 = 0x0056_E7B0;
const PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Workshop MERGE 0x61D240: `mov edx,[ebp-0xC0]` (the slot's item id) before `cmp edx,[ebp-0xBC]` (the held
/// item's id); equal → stack merge (0x61D37C), different → recipe check (0x61D4DE).
const WORKSHOP_CMP: u32 = 0x0061_D36A;
const WORKSHOP_CMP_OLD: [u8; 6] = [0x8B, 0x95, 0x40, 0xFF, 0xFF, 0xFF];
const WORKSHOP_STACK: u32 = 0x0061_D37C;
const WORKSHOP_RECIPE: u32 = 0x0061_D4DE;

/// Sets the pointer shape (cdecl: shape, redraw); 0 = the normal pointer. The map calls it with (0, 1) on opening.
const SET_CURSOR: u32 = 0x004B_91E0;
/// The game menu (F5, the dice icon; fastcall, game object): `push ebp; mov ebp, esp; sub esp, 0xC`.
const GAME_MENU: u32 = 0x0058_E6C0;
const GAME_MENU_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
/// The quest notes (F4, the quill icon; fastcall, game object); its prologue is `PROLOGUE`.
const QUEST_NOTES: u32 = 0x0058_E5B0;
/// Item definition byte +6: item class; 4 = ammunition (0x5CE0C0 tests it).
const DEF_CLASS: usize = 6;
const CLASS_AMMO: u8 = 4;
/// Where the count of an item is chosen, `cmp dword [ebp-QTY], 1` before `jle` (quantity ≥ 2 → QUANTITY, else
/// charges ≥ 2 → CHARGES#). Hover 0x56CCE0: record at [ebp-0x14]+0x28, charges in [ebp-0x11C]; item lists
/// 0x508900 and 0x505D20: record at [ebp-0x30], charges in [ebp-0xA0] / [ebp-0x98].
const HOVER_CMP: u32 = 0x0056_D115;
const HOVER_CMP_OLD: [u8; 7] = [0x83, 0xBD, 0xE8, 0xFE, 0xFF, 0xFF, 0x01];
const LIST_A_CMP: u32 = 0x0050_8B5D;
const LIST_A_CMP_OLD: [u8; 7] = [0x83, 0xBD, 0x64, 0xFF, 0xFF, 0xFF, 0x01];
const LIST_B_CMP: u32 = 0x0050_5F4B;
const LIST_B_CMP_OLD: [u8; 7] = [0x83, 0xBD, 0x6C, 0xFF, 0xFF, 0xFF, 0x01];
/// Definition byte +0x2D: attack types the item can be used for; bit 5 = fired as missile ammunition.
const DEF_ATTACKS: usize = 0x2D;
const ATTACK_MISSILE: u8 = 1 << 5;
/// Attack routine 0x5CF0F0, before an on-hit spell: `cmp dword [ebp-0x19C], 4; je 0x5D210B` (thrown: power 1,
/// then use flag [ebp-0x180] = 1, so 0x53F590 runs on the item after the spell). The `je` retargeted to 0x5D208C,
/// the missile branch's power 1 / use flag 0 / `jmp 0x5D212B` ([ebp-0x178], the item id, is already set).
const THROWN_SPELL: u32 = 0x005D_20F3;
const THROWN_SPELL_OLD: [u8; 9] = [0x83, 0xBD, 0x64, 0xFE, 0xFF, 0xFF, 0x04, 0x74, 0x0F];
const THROWN_SPELL_NEW: [u8; 9] = [0x83, 0xBD, 0x64, 0xFE, 0xFF, 0xFF, 0x04, 0x74, 0x90];
static HOVER_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LIST_A_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LIST_B_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SET_CURSOR_VA: AtomicUsize = AtomicUsize::new(0);
static GAME_MENU_TRAMP: AtomicUsize = AtomicUsize::new(0);
static QUEST_NOTES_TRAMP: AtomicUsize = AtomicUsize::new(0);

static GAME_PTR_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static SHOP_ID_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SHOP_KNOWN_CALL_VA: AtomicUsize = AtomicUsize::new(0);
static USE_ITEM_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WORKSHOP_STACK_VA: AtomicUsize = AtomicUsize::new(0);
static WORKSHOP_RECIPE_VA: AtomicUsize = AtomicUsize::new(0);
/// Shop "type known?" tests run with the item's id (counted by the stub), and whether the first shop IDENTIFY was
/// logged: one line per game run shows both shop hooks ran.
static SHOP_KNOWN_TESTS: AtomicU32 = AtomicU32::new(0);
static SHOP_ID_LOGGED: AtomicBool = AtomicBool::new(false);

/// A party or shop item (8 bytes).
#[repr(C)]
struct Item {
    id: u16,
    _charges: u8,
    _quantity: u8,
    flags: u32,
}

/// The game object, or null before a game exists.
fn game() -> *mut u8 {
    let at = GAME_PTR_VA.load(Ordering::Relaxed);
    if at == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: the address of the exe's global, aligned.
    unsafe { *(at as *const usize) as *mut u8 }
}

/// Marks item type `id` as known to the party.
fn learn_type(id: u16) {
    let g = game();
    if g.is_null() || id == 0 {
        return;
    }
    // SAFETY: the bitset covers every item id (1024 items, 128 bytes) in the live game object.
    unsafe { *g.add(KNOWN_TYPES + id as usize / 8) |= 1 << (id % 8) };
}

/// The definition record of item `id`.
fn item_def(id: u16) -> *const u8 {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the game's own lookup, as 0x4280A0 calls it (loads the table if it isn't cached).
    unsafe {
        let f: RecordFn = std::mem::transmute(RECORD_VA.load(Ordering::Relaxed));
        f(ITEM_DEFS, 0, ITEM_DEF_SIZE, id as u32)
    }
}

/// Shop IDENTIFY succeeded on `list[slot]`: record the type as known too.
extern "C" fn shop_identified(slot: u32, list: *const Item) {
    guard::call_or(
        ID,
        || {
            if !list.is_null() && slot < 0x100 {
                // SAFETY: the shop's item list and slot the menu is about to mark.
                let id = unsafe { (*list.add(slot as usize)).id };
                learn_type(id);
                if !SHOP_ID_LOGGED.swap(true, Ordering::Relaxed) {
                    grim_runtime::log(&format!(
                        "{ID}: first shop IDENTIFY this run: item type {id} recorded as known ({} type test(s) by id)",
                        SHOP_KNOWN_TESTS.load(Ordering::Relaxed)
                    ));
                }
            }
        },
        || (),
    );
}

/// An item is used: an identified copy of an unknown type (bought before the fix) teaches its type.
extern "C" fn item_used(item: *const Item) {
    guard::call_or(
        ID,
        || {
            if !item.is_null() {
                // SAFETY: the item the use routine is about to read.
                let it = unsafe { &*item };
                if it.flags & ITEM_IDENTIFIED != 0 {
                    learn_type(it.id);
                }
            }
        },
        || (),
    );
}

/// Workshop MERGE: where identical items go (`slot`, `held` are item ids). Returns the branch address.
extern "C" fn workshop_branch(slot: u32, held: u32) -> usize {
    let stack = WORKSHOP_STACK_VA.load(Ordering::Relaxed);
    let recipe = WORKSHOP_RECIPE_VA.load(Ordering::Relaxed);
    if slot != held {
        return recipe;
    }
    guard::call_or(
        ID,
        || {
            let def = item_def(slot as u16);
            if def.is_null() {
                return stack;
            }
            // SAFETY: a 0x72-byte item definition record.
            let (w0, w20) = unsafe {
                (
                    *(def as *const u16),
                    *(def.add(DEF_MERGE_CHARGES) as *const u16),
                )
            };
            // `more_stacks` items stack too (none of them has a recipe with itself).
            if w0 & DEF_STACK_QTY != 0 || w20 & 0x8000 != 0 || plain::is_plain(slot as u16) {
                stack
            } else {
                recipe
            }
        },
        || stack,
    )
}

/// The charges an item's count display should use: none for ammunition stacked by quantity (class 4, or fired
/// as missile ammunition: power cells).
extern "C" fn shown_charges(item: *const Item, charges: u32) -> u32 {
    guard::call_or(
        ID,
        || {
            if item.is_null() {
                return charges;
            }
            // SAFETY: the item record the display routine is reading.
            let id = unsafe { (*item).id };
            let def = item_def(id);
            if id == 0 || def.is_null() {
                return charges;
            }
            // SAFETY: a 0x72-byte item definition record.
            let (w0, class, attacks) = unsafe {
                (
                    *(def as *const u16),
                    *def.add(DEF_CLASS),
                    *def.add(DEF_ATTACKS),
                )
            };
            if w0 & DEF_STACK_QTY != 0 && (class == CLASS_AMMO || attacks & ATTACK_MISSILE != 0) {
                0
            } else {
                charges
            }
        },
        || charges,
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At a count display's `cmp dword [ebp-QTY], 1`: the charges local gets `shown_charges(record, charges)`,
    /// every register and flag kept, then the compare runs (trampoline) and the `jle` after it.
    macro_rules! count_stub {
        ($name:ident, $tramp:ident, $load:literal, $chg:literal) => {
            #[unsafe(naked)]
            pub extern "C" fn $name() {
                core::arch::naked_asm!(
                    "pushfd",
                    "pushad",
                    concat!("push dword ptr [ebp - ", $chg, "]"),
                    $load,
                    "push eax",
                    "call {f}",
                    "add esp, 8",
                    concat!("mov dword ptr [ebp - ", $chg, "], eax"),
                    "popad",
                    "popfd",
                    "jmp dword ptr [{t}]",
                    f = sym shown_charges,
                    t = sym $tramp,
                )
            }
        };
    }
    count_stub!(
        hover_stub,
        HOVER_TRAMP,
        "mov eax, dword ptr [ebp - 0x14]\nadd eax, 0x28",
        "0x11c"
    );
    count_stub!(
        list_a_stub,
        LIST_A_TRAMP,
        "mov eax, dword ptr [ebp - 0x30]",
        "0xa0"
    );
    count_stub!(
        list_b_stub,
        LIST_B_TRAMP,
        "mov eax, dword ptr [ebp - 0x30]",
        "0x98"
    );

    /// Window entry: the normal pointer, every register and flag kept (ECX is the game object), then the window.
    macro_rules! cursor_stub {
        ($name:ident, $tramp:ident) => {
            #[unsafe(naked)]
            pub extern "C" fn $name() {
                core::arch::naked_asm!(
                    "pushfd",
                    "pushad",
                    "push 1",
                    "push 0",
                    "call dword ptr [{f}]",
                    "add esp, 8",
                    "popad",
                    "popfd",
                    "jmp dword ptr [{t}]",
                    f = sym SET_CURSOR_VA,
                    t = sym $tramp,
                )
            }
        };
    }
    cursor_stub!(game_menu_stub, GAME_MENU_TRAMP);
    cursor_stub!(quest_notes_stub, QUEST_NOTES_TRAMP);

    /// At 0x572C8E (IDENTIFY succeeded): calls `shop_identified(slot, list)` with every register and flag kept.
    #[unsafe(naked)]
    pub extern "C" fn shop_id_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp + 0xc]",
            "push dword ptr [ebp - 0x58]",
            "call {f}",
            "add esp, 8",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym shop_identified,
            t = sym SHOP_ID_TRAMP,
        )
    }

    /// At 0x572C4B: pushes the item's id (not its slot) for the "type known?" call, loads ECX with the game
    /// object as the replaced `mov ecx,[0x6C34B0]` did, and goes on at the call.
    #[unsafe(naked)]
    pub extern "C" fn shop_known_stub() {
        core::arch::naked_asm!(
            // Counted for the log (flags are free here: the next instructions set none that are read).
            "lock inc dword ptr [{n}]",
            "mov ecx, dword ptr [ebp - 0x58]",
            "mov eax, dword ptr [ebp + 0xc]",
            "movzx ecx, word ptr [eax + ecx*8]",
            "push ecx",
            "mov eax, dword ptr [{g}]",
            "mov ecx, dword ptr [eax]",
            "jmp dword ptr [{back}]",
            n = sym SHOP_KNOWN_TESTS,
            g = sym GAME_PTR_VA,
            back = sym SHOP_KNOWN_CALL_VA,
        )
    }

    /// At 0x56E7B0 (use item, cdecl-like stack: return, character, item): calls `item_used(item)` first.
    #[unsafe(naked)]
    pub extern "C" fn use_item_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            // The item argument: above 32 bytes of pushad, 4 of pushfd, the return address and the character.
            "push dword ptr [esp + 44]",
            "call {f}",
            "add esp, 4",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym item_used,
            t = sym USE_ITEM_TRAMP,
        )
    }

    /// At 0x61D36A: jumps to the stack merge or the recipe check (EAX and EDX are reloaded at both).
    #[unsafe(naked)]
    pub extern "C" fn workshop_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "push dword ptr [ebp - 0xbc]",
            "push dword ptr [ebp - 0xc0]",
            "call {f}",
            "add esp, 8",
            // Into the saved EAX (pushad's first push, 28 bytes up).
            "mov dword ptr [esp + 28], eax",
            "popad",
            "popfd",
            "jmp eax",
            f = sym workshop_branch,
        )
    }
}

#[cfg(target_arch = "x86")]
fn hook_game(ctx: &mut ModCtx, shop: bool, workshop: bool) -> Result<(), String> {
    use detours::*;
    if shop {
        // SAFETY: the stub keeps every register, flag and the stack; trampoline stored before the game runs.
        let t = unsafe {
            ctx.hook(
                SHOP_ID_OK,
                &SHOP_ID_OK_OLD,
                shop_id_stub as *const () as usize,
            )?
        };
        SHOP_ID_TRAMP.store(t, Ordering::Relaxed);
        SHOP_KNOWN_CALL_VA.store(ctx.va(SHOP_KNOWN_CALL), Ordering::Relaxed);
        // SAFETY: the stub does what the replaced instructions did, with the id in place of the slot, and jumps
        // to the call after them; its trampoline is not used.
        unsafe {
            ctx.hook(
                SHOP_KNOWN_TEST,
                &SHOP_KNOWN_TEST_OLD,
                shop_known_stub as *const () as usize,
            )?
        };
        // SAFETY: as the first.
        let t = unsafe { ctx.hook(USE_ITEM, &PROLOGUE, use_item_stub as *const () as usize)? };
        USE_ITEM_TRAMP.store(t, Ordering::Relaxed);
        ctx.log("shop IDENTIFY makes the item type known (spellbooks can be scribed)");
    }
    if workshop {
        WORKSHOP_STACK_VA.store(ctx.va(WORKSHOP_STACK), Ordering::Relaxed);
        WORKSHOP_RECIPE_VA.store(ctx.va(WORKSHOP_RECIPE), Ordering::Relaxed);
        // SAFETY: the stub chooses one of the two branches the replaced compare chose between; its trampoline
        // is not used.
        unsafe {
            ctx.hook(
                WORKSHOP_CMP,
                &WORKSHOP_CMP_OLD,
                workshop_stub as *const () as usize,
            )?
        };
        ctx.log("workshop MERGE knows same-item recipes");
    }
    Ok(())
}

#[cfg(target_arch = "x86")]
fn hook_cursor(ctx: &mut ModCtx) -> Result<(), String> {
    use detours::*;
    SET_CURSOR_VA.store(ctx.va(SET_CURSOR), Ordering::Relaxed);
    // SAFETY: the stubs keep every register, flag and the stack; trampolines stored before the game runs.
    let t = unsafe {
        ctx.hook(
            GAME_MENU,
            &GAME_MENU_PROLOGUE,
            game_menu_stub as *const () as usize,
        )?
    };
    GAME_MENU_TRAMP.store(t, Ordering::Relaxed);
    // SAFETY: as above.
    let t = unsafe {
        ctx.hook(
            QUEST_NOTES,
            &PROLOGUE,
            quest_notes_stub as *const () as usize,
        )?
    };
    QUEST_NOTES_TRAMP.store(t, Ordering::Relaxed);
    Ok(())
}

#[cfg(target_arch = "x86")]
fn hook_ammo(ctx: &mut ModCtx) -> Result<(), String> {
    use detours::*;
    // SAFETY: the stubs keep every register, flag and the stack, change only the charges local the next
    // instructions read, and continue through the trampoline (the replaced compare); stored before the game runs.
    unsafe {
        let t = ctx.hook(HOVER_CMP, &HOVER_CMP_OLD, hover_stub as *const () as usize)?;
        HOVER_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            LIST_A_CMP,
            &LIST_A_CMP_OLD,
            list_a_stub as *const () as usize,
        )?;
        LIST_A_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            LIST_B_CMP,
            &LIST_B_CMP_OLD,
            list_b_stub as *const () as usize,
        )?;
        LIST_B_TRAMP.store(t, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn hook_ammo(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
fn hook_cursor(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(not(target_arch = "x86"))]
fn hook_game(_: &mut ModCtx, _: bool, _: bool) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("keyword_setting") {
        for site in KEYWORD_CMP {
            ctx.patch(site, &[0x01], &[0x00])?;
        }
        ctx.log("HIGHLIGHT KEYWORDS: UNDERLINE marks keywords, NONE doesn't");
    }
    let shop = ctx.bool("shop_identify");
    let workshop = ctx.bool("workshop_recipes");
    let ammo = ctx.bool("ammo_stacks");
    if shop || workshop || ammo {
        GAME_PTR_VA.store(ctx.va(GAME_PTR), Ordering::Relaxed);
        RECORD_VA.store(ctx.va(RECORD), Ordering::Relaxed);
        hook_game(ctx, shop, workshop)?;
    }
    if ammo {
        hook_ammo(ctx)?;
        ctx.log("ammunition shows no leftover charges as its count");
    }
    if ctx.bool("power_cells") {
        cells::install(ctx)?;
    }
    let (charged, more) = (ctx.bool("charged_stacks"), ctx.bool("more_stacks"));
    merge::install(ctx, charged, more)?;
    brew::install_outright(ctx)?;
    if more {
        brew::install(ctx)?;
    }
    if ctx.bool("thrown_ammo") {
        ctx.patch(THROWN_SPELL, &THROWN_SPELL_OLD, &THROWN_SPELL_NEW)?;
        ctx.log("a thrown item's spell on hit takes nothing more from the stack");
    }
    if ctx.bool("mouse_moves") {
        mouse::hook(ctx)?;
    }
    if ctx.bool("music_volume") {
        sound::fix_music_volume(ctx)?;
    }
    if ctx.bool("effects_volume") {
        sound::fix_effects_volume(ctx)?;
    }
    if ctx.bool("spell_scripts") {
        spells::hook(ctx)?;
    }
    if ctx.bool("terrain_spells") {
        terrain::install(ctx)?;
    }
    if ctx.bool("hurricane_at_sea") {
        terrain::install_sea(ctx)?;
    }
    if ctx.bool("racial_power") {
        racial::hook(ctx)?;
    }
    if ctx.bool("racial_skill_training") {
        racial::hook_training(ctx)?;
    }
    if ctx.bool("condition_modifiers") {
        conditions::fix_modifiers(ctx)?;
    }
    if ctx.bool("old_age") {
        conditions::fix_old_age(ctx)?;
    }
    vitality::install(ctx)?;
    destiny::install(ctx)?;
    leftover::install(ctx)?;
    floor::install(ctx)?;
    npcs::install_troll(ctx)?;
    npcs::install_agents(ctx)?;
    if ctx.bool("metabol_rows") {
        metabol::install(ctx)?;
    }
    if ctx.bool("curse_encumbrance_turns") {
        turnloss::install(ctx)?;
    }
    let silence = ctx.bool("silence_blocks_spells");
    if silence {
        silence::install(ctx)?;
    }
    let list_grey = ctx.bool("action_list_grey");
    if list_grey || silence {
        action_list::install(ctx, list_grey)?;
    }
    if ctx.bool("item_bar_wrap") {
        itembar::patch(ctx)?;
    }
    if ctx.bool("armour_overflow") {
        armour::install(ctx)?;
    }
    if ctx.bool("trap_disarm") {
        traps::install(ctx)?;
    }
    if ctx.bool("locksmith_key") {
        locksmith::install(ctx)?;
    }
    if ctx.bool("npc_return") {
        npcs::install(ctx)?;
    }
    if ctx.bool("quest_bags") {
        quest_bags::install(ctx)?;
    }
    if ctx.bool("leave_follows_lock") {
        leave::install(ctx)?;
    }
    if ctx.bool("alter_hand_unlock") {
        hands::install(ctx)?;
    }
    if ctx.bool("leave_all") {
        leave::install_leave_all(ctx)?;
    }
    let (boondoggle, nefarge) = (ctx.bool("boondoggle_joins"), ctx.bool("nefarge_joins"));
    if boondoggle || nefarge {
        npcs::install_joins(ctx, boondoggle, nefarge)?;
    }
    if ctx.bool("npc_keeps_learning") {
        npcs::install_keeps(ctx)?;
    }
    if ctx.bool("skill_points_kept") {
        skill_points::install(ctx)?;
    }
    if ctx.bool("levelup_on_demand") {
        levelup::install(ctx)?;
    }
    if ctx.bool("fountain_fill") {
        fountain_fill::install(ctx)?;
    }
    if ctx.bool("missing_area_cells") {
        crashes::install(ctx)?;
    }
    crashes::install_view_walk(ctx)?;
    quests::install(ctx)?;
    fountains::install(ctx)?;
    timestop::install(ctx)?;
    combat::install(ctx)?;
    shield_guard::install(ctx)?;
    twohand::install(ctx)?;
    attack::install(ctx)?;
    if ctx.bool("fight_difficulty") {
        difficulty::install(ctx)?;
    }
    if ctx.bool("npc_difficulty") {
        npc_difficulty::install(ctx)?;
    }
    if ctx.bool("unlimited_bonus_rolls") {
        rerolls::install(ctx)?;
    }
    if ctx.bool("all_starts") {
        starts::install(ctx)?;
    }
    if ctx.bool("cursor_reset") {
        hook_cursor(ctx)?;
        ctx.log("normal pointer in the game menu and the quest notes");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        for k in [
            "keyword_setting",
            "shop_identify",
            "workshop_recipes",
            "cursor_reset",
            "ammo_stacks",
            "thrown_ammo",
            "charged_stacks",
            "more_stacks",
            "mouse_moves",
            "music_volume",
            "effects_volume",
            "spell_scripts",
            "terrain_spells",
            "hurricane_at_sea",
            "racial_power",
            "racial_skill_training",
            "condition_modifiers",
            "old_age",
            "item_bar_wrap",
            "armour_overflow",
            "concealment",
            "monster_groups",
            "fight_difficulty",
            "npc_difficulty",
            "metabol_rows",
            "curse_encumbrance_turns",
            "silence_blocks_spells",
            "action_list_grey",
            "weapon_to_hit_once",
            "hit_locations",
            "trap_disarm",
            "locksmith_key",
            "power_cells",
            "missing_area_cells",
            "npc_return",
            "quest_bags",
            "leave_follows_lock",
            "alter_hand_unlock",
            "leave_all",
            "boondoggle_joins",
            "nefarge_joins",
            "npc_keeps_learning",
            "enchant_devotion",
            "skill_points_kept",
            "levelup_on_demand",
            "fountain_fill",
        ] {
            assert_eq!(t[k].as_bool(), Some(true), "{k}");
        }
        assert_eq!(t["time_stop"].as_str(), Some("game"));
        assert_eq!(t["unlimited_bonus_rolls"].as_bool(), Some(false));
        assert_eq!(t["all_starts"].as_bool(), Some(false));
    }
}
