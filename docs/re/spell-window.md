# The spell window, SPELLDAT, casting and spell learning (s35)

What the `info` mod needs to describe the spell window ("CHOOSE SPELL" when casting, "SCRIBE" when learning).
Traced statically in Grimoire.exe 3.0.0.0 (current Steam build) and the data pack in s35; **nothing here was
checked on the rig**. Already known and not repeated: the save gate, attack and SPELLDAT save bonus
([spells.md](spells.md) "Casting path"), the script interpreter (spells.md "Spell scripts"), casting skills per class
([skills.md](skills.md)), level-up steps 1..9 ([character.md](character.md)). `[?]` = not decoded.

Conventions as in character.md: `rand(n)` = 0x496450 (1..n, 0 if n < 1); character record = [0x6C34B0] + i × 0x43C;
game mode = short [0x6C34B0] + 0x4C10 (0 exploring, 2 combat: 0x5C4FF0 sets 2 when a fight starts; others `[?]`).

## The window (spelbook.cpp)

One class serves both uses. Object 0xDA bytes (operator new 0x62B491(0xDA)); every routine is thiscall on it.

| Step | Routine | Notes |
|---|---|---|
| construct | 0x60A050(parent, title, button label, frame flags, state*) `ret 0x14` | copies the 0x21-byte state to +0x30 |
| set state | 0x60C500(state*) `ret 4` | copies the state in again, sets +0x55 = 1 |
| build widgets | 0x60AD40() | creation constants below |
| run | 0x60C3F0() (ecx = window, no arguments, plain `ret`) | returns 1 on CAST/SCRIBE, -1 on CANCEL or Escape |
| **one pass** | **0x60BD50()** (ecx = window, no arguments, plain `ret`) | the hook point |
| refresh | 0x60C560() | after a SCRIBE pick: list, description, dice, icons again |
| read state out | 0x4F9B60(state*) `ret 4` | copies +0x30..+0x50 back |
| close | 0x60BCA0() | then the scalar deleting destructor 0x4F9BA0(1) |

**Run loop 0x60C3F0:** while 0x5018F0 says the screen is up: the message pump pass 0x4BA180 (the one the `info`
mod already hooks), then the window pass 0x60BD50, then if +0x4C = 1 and the OK button (+0x6A) was clicked
(0x428170) it returns 1; 0x4B88B0 sets the done flag on Escape / CANCEL. Prologues (file bytes):
0x60BD50 `55 8B EC 6A FF 68` (the same first five bytes as the review pass 0x4F7770, so `REVIEW_PROLOGUE` fits),
0x60C3F0 `55 8B EC 83 EC 1C`. The loop calls 0x60BD50 through the thunk at 0x405CF9; a detour on 0x60BD50 itself
sees every call. **Hook:** detour 0x60BD50 as `extern "thiscall" fn(window)`; call the original, then read the
window. The window is alive between 0x60AD40 and 0x60BCA0; 0x60BD50 has one caller (0x60C3F0), and the window is
built only by 0x590DD0 (cast), 0x588920 (level-up) and 0x4F4230 (REVIEW).

**Pass 0x60BD50** (what a click changes): a school button (12 widgets +0x76..) clicked and different from +0x3C →
+0x3C = school, spell +0x30 = -1, power +0x34 = -1, list refilled (0x60A310), description (0x60A540), dice
(0x60A690) and icons (0x60AAA0) redrawn. A list row clicked (list +0xC6, 0x4C09C0 → the row's vtable +0x130 = its
data) → +0x30 = that spell id, +0x34 = -1, dice, icons, description redrawn. A die clicked (dice group +0xA6 → the
die's id 1..7) → +0x34 = power, the power caption (+0xD2, the "?" ball) shows the number. A third branch (a widget
behind 0x4F9DC0 `[?]`, likely the scroll bar or a re-sort) clears the spell and refills the list.

### The 0x21-byte state, copied to window +0x30..+0x50

Constructor 0x4F9AC0 sets the defaults (-1 for the five dwords, 0 for the pointers, +0x4C = 1, the rest 0).

| Window | State | Meaning |
|---|---|---|
| +0x30 | +0x00 | spell id (index in `@SPELLS`), -1 none chosen |
| +0x34 | +0x04 | power 1..7, -1 none chosen |
| +0x38 | +0x08 | spell points the caster has (0x5EFFF0(4)); SCRIBE: 32000 (all dice usable) |
| +0x3C | +0x0C | school 1..12 shown (FIRE … ELIKI); from record byte +0x3F6 (0 → 1), written back there after a cast |
| +0x40 | +0x10 | game mode (0x4C10) the "castable here" icon tests |
| +0x44 | +0x14 | pointer to a 256-bit spell set (0x20 bytes; bit id&7 of byte id>>3, test 0x613B70, set 0x613BD0) |
| +0x48 | +0x18 | school mask (SCRIBE only): bit s−1 = school s has a learnable spell |
| +0x4C | +0x1C | byte: the OK button can be used (default 1) |
| +0x4D | +0x1D | byte: SCRIBE mode (schools outside +0x48 disabled; "castable" icon always lit) |
| +0x4E | +0x1E | byte: environment [0x6C34B0]+0xA39F = 1 (below) |
| +0x4F | +0x1F | byte: environment = 2 |
| +0x50 | +0x20 | byte: ELIKI allowed = record +0x18 bit 22; ELIKI (12th button) is disabled when 0 |

**Caster record:** the window does not hold it. Cast mode: +0x44 = record + 0x35D (the character's known-spells
set), so record = [+0x44] − 0x35D (check it is one of the eight [0x6C34B0] + i × 0x43C). SCRIBE mode: +0x44
points at a temporary set on the caller's stack; the character is the review screen's +0x1C1 (opened from REVIEW)
or 0x588920's argument (level-up). +0x4D tells the two apart.

### Widgets (pointers in the window) and creation constants

| Offset | Widget | Created by |
|---|---|---|
| +0x5A | the dialog frame, 0x21C × 0x1C2 (540 × 450), position 0,0 (placed by the frame `[?]` centred) | 0x4AA750 |
| +0x5E, +0x62 | text labels: +0x5E one of the constructor's strings `[?]` which, +0x62 "CHOOSE SPELL" | 0x4B3B30 |
| +0x66 | description box: x 0, y y0, 0xE0 × 0xC8 (224 × 200); text = 0x60EA00(group 0, spell) `[?]` which file | 0x614080 |
| +0x6A | OK button ("CAST", or "SCRIBE"; constructor argument); enabled by 0x60A970 | 0x4ADE10 |
| +0x6E | CANCEL button | 0x4ADE10 |
| +0x72 | school button group at y0 + 0xCC; +0x76 + 4k (k 0..11): school k+1, caption = first 5 letters of text group 0x25 entry k+1 | 0x613670 / 0x613D60 |
| +0xA6 | dice group at y0 + 0xCC + 0x34; +0xAA + 4k (k 0..6): power k+1, caption "---", then the cost (0x60A690); a die whose cost exceeds +0x38 is disabled | 0x613670 / 0x613D60 |
| +0xC6 | **spell list** (FListBox, one column): x 0x10E, y y0, 0xD8 × 0xC8, row height 0x13 | 0x50D560 |
| +0xCA | its scroll bar at x 0x10E + 0xDA | 0x4C6A50 |
| +0xCE | icon row (FMonoFlag, monoflag.cpp): at the frame's (0, 0), 0xE0 × 0x18, i.e. above the description box; **8** flags; glyph strip = pack code type 4, entry 4 | 0x549270 |
| +0xD2 | the POWER LEVEL ball: "?" until a die is chosen, then the power number | 0x4C1A00 |
| +0xD6 | parent (constructor argument) | |

y0 = the frame's vtable +0x9C + 0x26 (a client inset `[?]`). The frame flags (0x41 cast, 3 SCRIBE) switch frame
features on (vtable +0x34/+0x38/+0x50/+0x54/+0x5C), so the inset may differ between the two `[?]`. **For hit tests
read each widget's own rectangle at run time** (every FElement: x +0x1C, y +0x20, width +0x24, height +0x28, in
game pixels, made absolute from the owner by 0x4B07C0; the `info` mod already uses this for panel elements).

**The spell list** is the same FListBox class (0x50D560) as the review screen's skill list: rows begin +0x95, end
+0x99, 0x14 bytes each, the row's data at row +0xC (0x50E000 → 0x50ED60), first row shown +0xE5. Here the data is
the **spell id** (0x60A310 adds one row per spell: name from text group 0xE, data = id). Row height +0xDD = 0x13;
visible rows +0xE1 = height / (row height + 1) − 1 = 200 / 20 − 1 = **9**; row k's top = list y + row height + 5 +
k × (row height + 1) = list y + 24 + 20k (a header row above), x inset 4 (0x50D560's row loop).

**Which spells are listed (0x60A310):** ids 1..199 whose bit is set in the set at +0x44 and whose school (SPELLDAT
+8) equals +0x3C. Cast mode: the character's known spells of that school; SCRIBE: the learnable ones.

## The icon row (0x60AAA0)

FMonoFlag keeps 8 entries of 5 bytes at +0x95 (dword colour, byte lit); 0x5493E0(k, colour), 0x549440(k, lit).
The draw routine 0x5494A0 takes a strip of monochrome glyphs from the pack (code type 4, entry 4; header: short
glyph width w, short height) and draws **glyph k for flag k**, in its colour when lit and in colour 0x12 when not,
left to right at a pitch of w + 3 from a start x of 0x4195F0((w + 3) × 8) `[?]` (probably centring) inside the
row's rectangle deflated by 2. So the picture is fixed by position; the numbers below are palette colours. A hover
test: icon k ≈ the k-th of 8 equal parts of the row's rectangle (measure w on the rig). With no spell chosen all
eight are unlit. **The code draws 8 icons; the user counted 9 on screen `[?]`** (check on the rig).

| Flag | Colour lit | Lit when (spell = +0x30) | What the bit does elsewhere |
|---|---|---|---|
| 0 | 1 | SPELLDAT dword +0xC bit 17 | nothing else reads it |
| 1 | 4 | bit 18 | nothing else |
| 2 | 2 | bit 19 | nothing else |
| 3 | 6 | bit 20 | nothing else |
| 4 | 0x18 | bit 21 | nothing else |
| 5 | 7 | bit 22 | the spell works only in water (0x5BA190, below) |
| 6 | 0x17 | bit 23 | the spell works only on ordinary ground (environment 1) |
| 7 | 3 | castable in the window's mode: (1 << mode) & dword +0xC & 0x3F (0x60D1B0), or SCRIBE mode | the cast handler refuses a spell this test fails |

Bits 17..21 are only drawn, so their meaning comes from the pictures; data correlation only, all `[?]`: bit 21 is set
on 11 spells, nearly all touch spells (Blood Clutch, Crushing Hand, Finger of Death, Vitality Drain, Burning Grasp,
Chilling Touch, Disintegrate); bit 19 on 25 mostly mental or detection spells (Charm, MindRead, Detect Secret,
Identify, True Seeing); bit 20 on 40 divination, summoning and travel spells; bits 17 (95 spells) and 18 (106) on
most combat and healing spells (verbal / gesture components?). Bit 22 is on Hurricane and Aquagenesis; bit 23 on
Earthquake, Spiking Earth, Teleport, Dimension Door, Water Walking, Fire Walking, Feather Fall and five more.

**Environment** = the terrain mode [0x6C34B0] + 0xA39F (the window copies it to +0x4E/+0x4F; +0xA3A0 keeps the
previous one): set on each step (0x586CB0, its one writer 0x5874A8) by 0x519990 → 0x5199F0 from the current cell's
zone byte (map +0x3FA1 + cell × 12) and the zone table (map +0x279C + zone × 12): 0 no zone, 2 zone flag bit 3
(**water**: the Swimming step, skills.md), 3 zone flag bit 4, else 1. What 0x586CB0 does with them on a step:
- **0 = no floor:** the fall (0x586AA0) and every party member's hit points to 0 (0x570170), no exception. A living
  party never stands there.
- **1 = ordinary ground:** party effects 5 (Fire Walking) and 6 (Water Walking) end.
- **2 = water:** Fire Walking ends; without Water Walking (or game +0xA395, a boat `[?]`) the Swimming step.
- **3 = hazard floor:** Water Walking ends (on entering); without Fire Walking 0x586170(zone byte +9) runs (damage
  `[?]`; zone 84 has 25), sound 0xD; in combat backdrop 4 / sound 0x39 (water 8 / 0x3C). Fire or lava `[?]`.
So bit 22 = "only in water" (Hurricane, Aquagenesis) and bit 23 = "only on ordinary ground": Water Walking, Fire
Walking and Feather Fall are cast before the water, the hazard floor or the fall. The environment is 1 after Quick
Start once the opening messages are gone (rig s45; 0 before them) and is set from the cell when a save is loaded
(saved at 3, poked to 0, loaded: 1). Spells with bit 15 (Energy Bolt, Lightning
Bolt, Leaping Sparks, Cone of Cold, Deep Freeze, Moonbeam, Chilling Touch, Freezing Sphere) are "REVERSE
CONDUCTED!" in water.

**Survey of the shipped map (s45, GLOBAL.MAP):** of 21 261 cells with an area, environment 0 615 (2.9 %; chasms:
Moon Abyss 164/260, Samhain Gorge 145/238, Chasm of the Oracle 92/203, Dominion Crevasse 46/145), 1 19 178
(90.2 %), 2 1 256 (5.9 %), 3 212 (1.0 %, all zone 84: Dominion Caverns 110/202, Titan Mines 32/83, Ancients
Level IV 17, Daemongate 16, Barrow Caverns 13 and seven areas with 1..8). No town has a cell of 0 or 3. Area
names: text group `@CHKPOINTS`, index = area byte (cell +8); counts are cells with an area, not only reachable ones (`tools/test/terrain_survey.py`).
**Ship decks are ground (s46).** Every cell of the ship areas is environment 1: H.M.S. Intrepid (48, 64 cells),
Intrepid Upper Deck (49, 58), Lower Berth of the Snark (47, 146), Snark Mistress (46, 119; Black Pierre's door
(122, 47)), and the Smuggler's Hideout (42) and Lieutenant Shrike's Kublai Axis vaults too. Rig s46: on the
Intrepid's upper deck (120, 58) and (120, 59) game +0xA39F = 1 (boat byte +0xA395 0). So Hurricane (bit 22,
water only) fails in deck fights, for the pirate casters as for the party (`terrain_spells`).
**Hurricane at sea (s47).** game-fixes `hurricane_at_sea` replaces the check's water test at
0x5BA1F0..0x5BA201 (`mov edx, [0x6C34B0]; movzx eax, byte [edx+0xA39F]; cmp eax, 2; jz 0x5BA220`; the bit-22 test
0x5C35B0 just before it, the fail path 0x5BA202 sets result 2): water as before, or spell 130 (Hurricane) while
game +0xA387 (the party's area, byte) is 46..49. The environment byte is left alone, so swimming, REVERSE
CONDUCTED and the ground spells see the deck as ground, and Aquagenesis (182) stays stopped there. The only other
reader of bit 22 is the spell window's WATER icon (0x60AAA0, display). Rig s47: real deck (120, 58) after WARP:
+0xA387 = 49, +0xA39F = 1; in a fight with +0xA387 poked to 49, three monster Hurricanes passed ("counts as
water" in the log), Aquagenesis there still "spell 182 stopped"; back at area 1 no Hurricane passed the test.

## SPELLDAT.DBS (16 bytes per spell id)

Record address: 0x566340(0xD, 4, 0x10, id) (cdecl; DBS type 0xD, entry 4 within the type); 0x4F0740(id) wraps it.

| Offset | Meaning | Read by |
|---|---|---|
| +0 | cast-line tag: `@SPELLTAG` entry (text group 0x27; 1 "[sub] CASTS [des]" for nearly all; 0 on 35 monster/item spells, which printed the group name "@SPELLTAG": game-fixes `spell_scripts` reads 0 as 1, s44; a monster's own SPELLGRP verb above 1 wins, s45, spell-scripts.md) | 0x5B97D0 (at 0x5B993A) |
| +1 | save type (`@RESISTANCES` number, 0 = no save) | 0x5C3690 → save gate 0x5BB750 |
| +2..+6 | circle at which each spellbook has the spell (`@SPELLBOOK` order: Sorcery, Holy, Unholy, Pagan, Sage); 0 = not in that book | 0x60D210(id, max circle) → mask of books, 0x60D2B0(book, id), 0x60D300 |
| +7 | spell-point cost per power level | 0x5B4210: cost = +7 × power |
| +8 | school 1..12 (text group 0x25; FIRE … ELIKI) | 0x5B3250 (list filter, learnable schools) |
| +9 | target kind, 0-based `@TARGET`: 0 caster, 1 comrade (+0x39D), 2 own party, 3 enemy (group +0x3A1), 4 row (by code the whole other side), 5 enemies (by code one group of it; spell-scripts.md "Target kinds"), 6 special, 7 persist, 8 summon, 9 illusion | 0x5B3290; 0x5BA900 (on a backfire 3 → the caster, 4/5 → own side) |
| +10 | low nibble: fizzle difficulty d (0 = never fizzles); high nibble: backfire b | 0x5BA190 |
| +0xB | spell animation / sound: index of a 5-byte record (byte 0 a sound), probably SPELANIM.DBS (255 = 51 × 5 bytes) `[?]` | 0x5BC530 |
| +0xC | dword of flags, below | |

Flags (dword +0xC):
- bits 0..5: game modes the spell can be cast in (bit n = mode n; 0x3F everywhere; combat-only spells have only bit
  2; Knock Knock, Levitation, Locate Item have bit 0, exploring).
- bit 6: 0x5B4250, read by 0x58F260 `[?]` (set on the three wound-healing spells).
- bit 8: the target side's party effect 12 `[?]` blocks the spell when rand(attack) < its value (save gate code 5).
- bit 9: the target's Fizzle Field (condition 30) blocks it when rand(attack) < the value (0x5C3710).
- bit 10: the target side's Mystic Shield (effect 15), else the target's Magic Shield (condition 28) blocks it.
- bit 11: the opposing side's Mirror Mirage (effect 13; side = 0x5B31A0(caster side) = the other one): rand(skill) <
  value → "REFLECTED!" (fizzle check code 3).
- bit 12: the target's Protection (condition 26) applies (0x5C3790) `[?]` how.
- bit 13: 0x5C37D0, read by 0x5BBCD0, 0x5BC9D0, 0x60D400 `[?]`.
- bit 14: not learnable (0x4F06F0; monster and item spells such as Black Plague, Knockout, Garlic Breath).
- bit 15: "REVERSE CONDUCTED!" in environment 2 (fizzle check code 4).
- bits 7, 16: no reader found `[?]`.
- bits 17..23: the icon flags above (22, 23 also restrict where the spell works).
- bits 24..29: save bonus 25 × (bit − 23) (0x60D440; spells.md).

**School names and the class lists (s68, lane tables; `tools/re/tables_wiki.py GAME spells|classes`).** The
school names are `@PAGES` 1..12: FIRE, FROST, AIR, WATER, EARTH, SPIRIT, PSYCHE, ASTRAL, INFERNAL, NECROMANTIC,
ARCANUM, ELDRITCH. "ELIKI" (used in these notes for school 12) is in neither the pack nor the exe, so the
wiki's claim that the game spells them Psychic, Arcane and Eliki was wrong. The book columns +2..+6 map to class lists by
GPC class byte +0x677 (0x5526D0 returns it unchanged for classes 1..15): bit k = book k. Checked on the pure
casters: Wizard 0x01 (Sorcery: Energy Bolt circle 1), Cleric 0x02 (Holy: Bless 1), Necromancer 0x04 (Unholy:
Brain Rot 1), Thaumaturge 0x08 (Pagan: Leaping Sparks 1), Sage 0x10 (Sage: Biophosphor 1), all matching the
community lists. Hybrids (mask, first spell level +0x67A, pick cap +0x678): Warrior 0x08 at 9 (the Pagan list,
not Wizard as the 2017 guide says), Ranger 0x08 at 4, Rogue 0x08 at 6, Templar 0x02 at 3, Berserker 0x08 at 10,
Jester 0x11 at 3, Bard 0x03 at 3, Metalsmith 0x10 at 6, Pirate 0x09 at 6, Assassin 0x0C at 4 (guide: 3). The
learnable set 0x552C90 has no cap on the circle (level − first + 1), so circle-26 spells (Fire Walking, Holy
Word, both Holy only) come at Cleric level 26. Arcanum and Eldritch spells have no book column at all; each is
taught by its own spellbook item (definition +0x5B, the SCRIBE link). Weapon Rot (183, Earth) has neither, and
Detect Magic (126), Polymorph (141), Invisible Stalker (146), Protect Vs Beasts (177) have school 0, which the
window (0x60A310) never lists. Undead Ward is spell 107's name (`@SPELLS`); "Ward Undead" is not a game name.
Sound Mind (093.SPL) lowers Insanity, Fear, Confusion, Coma, Sleep, Charm, Berserk and Beholden by POWER × SLICE.
Holy Word (103.SPL) exits unless the target is noncorporeal, undead or infernal, then clears its hit points.

Example (data): Energy Bolt (40): save 15, Sorcery circle 1, cost 4 per power (the dice read 4 8 … 28), school 1
FIRE, target 3 (one enemy), +10 = 0 (never fizzles), combat only.

## Casting (0x5BA4D0 and 0x5BA190)

**0x5BA4D0(caster, spell, power, skill, cost stat, skill index, backfire allowed)** (thiscall, ecx = the game object
whose +0x4F1 is used below `[?]`, `ret 0x1C`): cost = SPELLDAT +7 ×
power (0x5B4210; no other modifier). If the stat (4 = spell points; 3 = vitality for racial powers) is below the
cost the cast ends with "!! F I Z Z L E !!" and result 5, nothing paid. Otherwise the cost is **paid first**
(0x5F17E0), then the check 0x5BA190, its message (0x5BA790), and unless the result is -1 the targets (0x5BA900,
flipped on results 1, 3, 4) and the effect (0x5BB090). Result 2 ("NOTHING HAPPENS") also reaches
0x5BB090 and nothing there stops it (rig s44: Aquagenesis on land printed it and summoned), so the terrain bits 22
and 23 never stopped a spell, they only printed the line. **Fixed (s45)**, game-fixes `terrain_spells`: the test
at 0x5BA63E (`cmp [ebp-0x54], -1; jz 0x5BA69A`) sends result 2 to the fizzle path's end 0x5BA71F, past its Fizzled
training: the spell stops after the message, the cost stays paid, 0x5BA4D0 returns 2. Monsters cast through the
same routine against the party's environment (rig s45: a Weeping Violet forced to Aquagenesis on land: "CASTS
AQUAGENESIS / NOTHING HAPPENS", no summons, log "spell 182 stopped"; with +0xA39F poked to 2 it summoned three
Coecanthes; fix off on land: the line, then a Hydra and three Coecanthes. Earthquake (bit 23) at environment 1
works, poked to 3 it stops; a cloud cast earlier still acts at round ends, 0x5BD4D0 does not pass the check).

**0x5BA190(caster, spell, power, skill, backfire allowed)** (thiscall on the same object, `ret 0x14`), in order:
1. bit 22 set and not in water (environment ≠ 2) → 2 ("NOTHING HAPPENS", `@GENERAL` 8).
2. bit 23 set and environment ≠ 1 (no zone, water or zone kind 3) → 2.
3. bit 11 and the opposing side's Mirror Mirage m > 0 and rand(skill) < m → 3 ("REFLECTED!", `@MELEE` 43).
4. bit 15 and in water → 4 ("REVERSE CONDUCTED!", `@MELEE` 50).
5. A party member (caster +0x18 bit 3 clear) while the game's flag word [game +0x4F1] has bit 6 set and bit 5
   clear → -1, a fizzle. Bit 6 is copied from the current zone's flag bit 1 on each step (0x586CB0); probably a
   no-magic zone `[?]`, bit 5 `[?]`.
6. d = +10 low nibble; d = 0 → 0 (cast).
7. **Fizzle:** rand(skill) < d + power + the caster's Fizzle Field (condition 30, 0x5EFFF0(0x1E)). Then, if
   backfire is not allowed → -1; else with b = +10 high nibble, b > 0 and a second rand(skill) < b + power → 1
   (backfire, "!! B A C K F I R E !!", `@MELEE` 5), otherwise -1 ("!! F I Z Z L E !!", `@MELEE` 4).
8. else 0.

No attribute and no other condition enters the chance: P(fizzle) = min(1, (d + power + FF − 1) / skill) for d > 0.
The skill is the class's casting skill 0x5F0020(0x552750(class)) for a cast (skills.md; the casting-skill mod can pick
another), skill slot 0 for racial
powers, the item's skill for items.

**Training on a fizzle:** only result -1, only party members (+0x18 bit 3 clear) with a skill index ≥ 0: a Wisdom
check 0x5F1260(2, rand(250), 0), and if it passes 0x5F35E0(skill index, 0x1A) (Fizzled: 1 point, skills.md). A cast
that works trains nothing: its branch is unreachable; the training mod sends it (skills.md "A cast that works never trains").

**What POWER does:** cost × power; + power on the fizzle and backfire thresholds; save attack = power × 30 × skill /
100 (spells.md); the scripts' POWER variable (damage and healing lines `PERCENT(POWER*SLICE, SPELLSKILL)`, skills.md).

**Entry points:** the SPELL action (0x590DD0, thiscall on the exploring screen, argument = party index): builds the
state (0x58EB50), runs the window with title "Cast Spell", writes school +0x3F6; refuses a spell not castable in this
mode (0x60D1B0); picks targets (0x56CA70(record, spell, target kind, 10)); stores the spell/power at +0x3CD/+0x3D1
(+ 0xC in combat); in combat sets order type 3 (orders.md), exploring casts at once through 0x5B97D0.

## Cast last spell (s54, key-map `cast_last_spell`)

**The game's own memory of the last spell.** The SPELL handler 0x590DD0 stores the cast's spell and power at
record +0x3CD / +0x3D1 + 0xC × (mode is combat). Exploring that pair (+0x3CD, +0x3D1) is only written by a cast.
In combat +0x3D9 / +0x3DD **are the SPELL order's own fields**: 0x558B00 clears them whenever the action changes
(the right-click list, party-orders' EVERYONE FIGHTS), and the order check 0x5D2D30 clears them at the start of
the next orders phase when the magic no longer covers spell × power (rig s54: Zoltan, Energy Bolt 1 at 3 magic).
They survive the round's cast itself (rig s54: 40 / 1 after the round, order bit 6 and type cleared).
**State builder 0x58EB50** (thiscall: screen; stack: state, party index; `ret 8`) fills the window's state from the
record: spell = +0x3CD + 0xC × combat, but power = +0x3D1 in both modes (the exploring power also in combat),
school = +0x3F6 (0 → 1), points = 0x5EFFF0(4), set = record + 0x35D, ELIKI = +0x18 bit 22, mode, environment.
So the window already opens on the last spell's school with the spell "chosen" (icon row lit), **but the list
row is not selected, the description and the dice costs are not drawn, and CAST stays disabled**: 0x60A970
enables OK only when the list (+0xC6) and the dice group (+0xA6) both have a selected element (0x4C09C0); a
preset spell alone never casts.

**Handler flow after the window** (0x590DD0): construct 0x60A050 → set state 0x60C500 → build widgets 0x60AD40 →
run 0x60C3F0 (1 CAST, -1 CANCEL) → read state 0x4F9B60 → school to +0x3F6 → close/delete. On 1: castable in this
mode 0x60D1B0 (else a "can't cast here" line, nothing stored); the target list 0x56CA70 (through 0x40690B; -1 ends
it, e.g. no comrade picked); attack blocks cleared (0x558A10 on +0x37D), the spell block cleared, the targets
written (0x404A39 → record, spell, target, 10), spell/power stored; combat: type 3 at +0x399, the order check
0x5D2D30 and a panel refresh; exploring: the cast 0x5B97D0(record) at once. No spell-point check here: exploring a
power above the points fizzles in 0x5BA4D0 (nothing paid); combat the order check refuses it.

**Group (selection) routines the list uses** (thiscall on the list, `ret 4`): 0x4C0B50(value) = the element whose
data (vtable +0x130, the spell id) equals value, null if none; 0x4C0BE0(element) selects it and unselects the
rest (as a click); 0x4C09C0() the selected element. Refresh 0x60C560 (thiscall: window) redraws list, description,
dice with their costs (dice above the points disabled) and icons from +0x30.

**What the key does** (`mods/key-map/src/cast_last.rs`): sets SPELL on the character's icon (the right-click list's
steps; in combat a changed action clears the order blocks first, as the game does) and performs it (0x594370)
with two hooks armed: after 0x58EB50 the state gets the spell, the mode's own power (+0x3DD in combat) and the
spell's school (SPELLDAT +8); if the spell is known and SPELLDAT +7 × power ≤ the points, the hook on 0x60C3F0
returns 1 without running the window (nothing is drawn), so the handler goes straight to its target list or casts;
if the power is not covered, the power is left at -1 and the window runs after 0x60C560 and 0x4C0BE0 (spell row
selected, dice with costs, CAST enabled once a die is picked). Combat orders are also noted by character name
while valid (every pass of the orders loop), because the game's combat pair does not survive a changed action or
a short of magic. The combat key is read in the orders loop through a detour on the row result 0x5D81D0 (the
loop's screen is the exploring screen object, checked by screen +0x505 = the row); the key byte of other
windows (pick boxes, the spell window, REVIEW, party-orders) is never seen there. A character whose order is
left without a SPELL order (CANCEL, a spell not castable here) gets its previous choice and order blocks back.
Escape on the combat group list (0x595530) is not "no target": the game gives a valid SPELL order with group 0,
the same as through its own right-click list (rig s54, both ways), and the round casts it at a group of its choice
(Energy Bolt hit a hummingbird) `[?]` how the group is picked.
**Guards:** only with game mode and panel mode both 0 (exploring) or both 2 (combat orders); the capability gate
0x5F3EC0 answers in AL only (the rest of EAX is left over), so its result is masked to a byte (with the full EAX a
dead character passed, rig s54). A character the gate refuses gets the game's "IN NO SHAPE TO "SPELL"" line
(0x58ECB0; nothing shown in combat) and nothing else changes; one who knows no spell is left alone.

## The script text at run time

0x5BCA60(spell) (thiscall, `ret 4`; the effect runner calls it) shows the way:
- size = 0x41DC70(0x1A, id) (cdecl → 0x5656C0: the pack entry's size);
- text = 0x4195C0(0x1A, id) (cdecl → 0x565320(type, index, 0xFE) → loader 0x565470): pointer to the decoded entry in
  the ResPack cache. Code type 0x1A is the SPL type; index = spell id (index 0 is FILEPAD.000, 1 is 001.SPL).

The cached text is **not NUL-terminated** and the cache is flushed after 50 000 loads (0x565870), so call both at
the moment of use and copy `size` bytes (0x5BCA60 copies into a buffer of size + 1 and runs that). Calling them
from a hook on the game thread (e.g. the window pass) is what the game itself does. Note: with game-fixes
`spell_scripts` on, a few scripts run as corrected copies (spells.md), so the pack text differs from what runs for
those spells.

## Learning spells: SCRIBE (level-up and REVIEW)

There is no separate screen: learning uses the same window in SCRIBE mode (title from `@GUI` 107 "Scribe Spell",
frame flags 3, state: spell/power -1, points 32000, +0x44 = the learnable set, +0x48 = its school mask, school =
lowest learnable school (0x5F4EA0), +0x4D = 1, +0x50 = ELIKI allowed).

- **Learnable set 0x552C90(record, set)** (class +0x2C < 16): circle = level − first spell level + 1 (GPC class
  byte +0x67A; none below it); every spell 1..254 with bit 14 clear, not yet known (record +0x35D set), whose
  SPELLDAT +2..+6 has a book in the class's mask (0x5526D0, built from GPC class byte +0x677) at a circle ≤ that circle. Returns
  min(count, GPC +0x678) = picks owed.
- **Level-up 0x588920** (step 9): record +0x3F8 (short, "SPELLS REMAINING") += picks, message, then the window
  runs once per pick; each pick clears the spell in the set, sets it in +0x35D (0x613BD0) and decrements +0x3F8.
  CANCEL leaves the rest in +0x3F8.
- **REVIEW:** button +0x195 of the review screen is enabled when the record's +0x3F8 > 0 (decided when the screen
  is built, 0x4F4800) and +0x1E5 = 0; its click in the review pass 0x4F7770 calls 0x4F4230, which recomputes the
  set and runs the window the same way.

**Reaching it on a test rig (Quick Start party):** no console cheat grants experience (the dispatcher 0x59D970 never
calls the experience routines 0x5F6280 / 0x576A30). Quickest: with the game in exploring, write the short
+0x3F8 of a caster's record to 1 or 2 (record = [0x6C34B0] + i × 0x43C; `tools/test/mem.py` has only `get` and the
item `set`, so a raw write), then open REVIEW for that character (the enable is read at build time) and click
the +0x195 button (its rectangle from the widget's +0x1C..+0x28). The character must be at or above the class's
first spell level and have unknown spells of its books, else 0x4F4230 returns at once. Alternative: set +0x404
(experience) ≥ +0x408; the level check 0x589C10 runs from 0x5A1070 (exploring, mode 0, when the screen flag +0x2E2
is set `[?]` by what) and after fights (0x5C4FF0), and runs the whole level-up including SCRIBE.
**Other ways to learn:** using an item that carries spells (0x56E7B0; spell ids at its definition +0x5A..) learns
them directly, with a class/book check (0x550720) and a roll (0x5F0CA0), "LEARNED" or "[sub] FAILED TO SCRIBE
SPELL" (`@GENERAL` 39 / 12), no picker screen; an NPC who joins brings its spells (0x5E52F0).
**MERLIN** (cheat word 5) fills every character's known-spell set (256 bits) and sets +0x18 bit 22 (ELIKI); after
it nothing is learnable, so don't use it before a SCRIBE test (it is handy for a cast test of every school).
