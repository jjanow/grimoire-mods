# Wiki fact-check, lane "chars" (s68, 2026-12-10)

Static trace of Grimoire.exe 3.0.0.0-R (Ghidra, a project of Grimoire.exe) and the data pack, for the wiki pages
races, classes, party-building, attributes, skills, combat, talking, monsters, exploring, money-and-shops, bugs.
Reader for the tables: `tools/re/chars_gpc.py GAME races|classes|skills|xp|creatable` (prints only).

## GPC.DBS layout (11 656 bytes; DBS entry 1, 0x553F10)

- **Race record** race × 0x5F (races 1..14, row 0 empty):
  - short +0 natural armour (NAC);
  - bytes +2..+0xB: base attributes INT..MET (the creation values; the level-up floor; the class-change ceiling);
  - shorts +0xC + 2(n−1), n = 1..16: base resistance n (`@RESISTANCES` order). Read by 0x552490 (creation only,
    two calls in 0x4EB450 at 0x4EB766 and 0x4EBCCC) and 0x552590 (a reader for the review screen);
  - bytes +0x2D..+0x33 hit-location names, +0x35..+0x3B their chances (0x552A90, combat.md);
  - short +0x3C: the race's **natural-attack item** (0x552C50; 0x549A40 builds it into character +0x2D1 through
    0x501950): 423 Humanoid Attack (Human, Drow, Barrower, Durendil), 424..433 Wolfin, Feyfolk, Saurian, Naga,
    Drake, Rhattu, Leonar, Aeorb, Giant (432), Vampire (433). Item damage +0x2B/+0x2C and modes +0x2D/+0x2E: see
    races.md's table; Naga, Rhattu and Vampire attacks carry Poison (2), Black Plague (1), Life Drain (1) in use
    kind 3;
  - shorts +0x3E + 2(class − 1) (read as +0x3C + 2·class, class 1..15): the **race/class percent** (0x550D10:
    v + v × pct / 100; 0x550D10 with class 0 would read the attack item);
  - byte +0x5C resistance type with a race limit, short +0x5D the limit (0x553200; 0x552490 caps the start value
    there too). In the data every limited type is one the race starts at 0.
- **Class record** 0x5F0 + class × 0xDB: titles (+0x00), attribute minimums INT..MET at +0x75..+0x7E (0 = none),
  hit dice A d B at +0x7F/+0x80, BAC short +0x81, level-up thresholds +0x83..+0x85, spell-book mask +0x87 (bit 0
  Wizard, 1 Cleric, 2 Necromancer, 3 Thaumaturge, 4 Sage), picks +0x88, casting skill +0x89, first spell level
  +0x8A, description string +0x8B, **class-change mask** short +0xD9 (0x550C60: bit (new class − 1)).
- **Skill record** 0x13A0 + skill × 0x78: unlock level per class at +8 + class, training threshold at +0x18 + class
  (skills.md).
- **XP steps** 0x2B88 + class × 0x20: 8 dwords; step(L) = entry [clamp(0, 7, L − 2)], × (1 + 5 % × (L − 9)) above
  level 9 (0x550600).

## Creation (0x4EB450)

- Female: 0x5F0A60(4, 25) and 0x5F09E0(8, 20) at 0x4EB892: STR − STR × 25 / 100, FEL + 20 %, clamped 10..100.
- **Profession list** 0x4EC850: for classes 1..15, v = 0x550D10(roll, race, class) = roll × (100 + pct) / 100,
  then 0x550940 pays each attribute's shortfall below the class minimum out of v (−1 if v runs out). A class is
  offered iff that is not −1; that remainder (R1) is stored for the box. **No sex or race permission table
  exists**: availability is only this arithmetic. `chars_gpc.py creatable` prints the smallest roll per race,
  sex and class (the wiki's table). Against the 2017 lists at 32 it differs on male Drow and Naga Berserker,
  Barrower Bard, Leonar Metalsmith and the female Giant and Vamphyr notes (party-building.md says which).
- **Leftover bug** (0x4EBB15..0x4EBBB7, after the profession): 0x550940(R1, class) pays the requirements a
  second time into a scratch copy. If that fails, `local_62d` (set 1 at 0x4EB50C) is cleared and the points are
  0x550D10(roll) paid once; else the points are the **raw** roll paid once (multiplier lost). The split box
  (0x4EBF19: needs points ≠ 0 and `local_62d` = 1) shows R1 but applies the points. So: multiplied roll < 2 ×
  cost → leftover lost; else roll − cost is given. A roll below the cost (possible with a bonus multiplier) only
  trips the gpclib.cpp assert at 0x4EBBCC `[?]` what follows.
  **Fixed (s69, game-fixes `leftover.rs`, outright, 2.55):** the `jnz` at 0x4EBB63 becomes two `nop`s and the
  flag store at 0x4EBB65 writes 1: the points are always 0x550940(0x550D10(roll)) = R1 (0x4EC850 computes R1 the
  same way, same race, class and attributes), so the box opens when R1 > 0 and gives what it shows; the assert
  can no longer trip. Rig s69 (Library CREATE, male Barrower Thaumaturge: +30 %, cost 15 for INT, WIS, AGI; the
  original bytes written back through /proc for the unfixed runs; BONUS pool +0x414 read from the record being
  made after ADD TO ATTRIBUTES): fixed, roll 21 → box 12, pool 12; roll 25 → box 17, pool 17. Unfixed, roll 14
  (R1 3) → no box, pool 0; roll 24 → box 16, pool 9 (24 − 15).
- **Remainder** (0x4ED180, choice at 0x4EBF40): when the box runs, the points go to one of ADD TO ATTRIBUTES (`@GUI` 21:
  0x4EE1C0, BONUS pool +0x414 = remainder), ADD TO HITPOINTS (22), ADD TO DESTINY (23), ADD TO SKILL POINTS (31:
  0x4EE050, each category max(1, remainder × t_k / 100)). No fixed minimum such as 15 exists; the loss is the
  bug above.
- Resistances 0x552490: start value n = min(100, race value × (100 + race/class pct) / 100), then capped at the
  race limit. Only creation calls it, so the class at creation fixes them for good (a class change keeps them).
- Starting skills 0x552830 (skills whose unlock level for the class is 1) and 0x551E30, which gives these skills
  a start of clamp(4, 24, 3d6 × the race/class multiplier) through 0x551CB0 when still 0 (and makes them known):
  by race Barrower Assaying; Feyfolk Stealth, Evasion; Saurian and Naga Swimming; Aeorb Mythology, Ancient
  History, Meditation, Astral Vision; Durendil Mythology, Climbing; Vamphyr Stealth; Giant Climbing. By class:
  Warrior Hammer&Mace, Swordsmanship, Bladesmanship, Spear&Lance, Throwing, Shield; Wizard, Cleric, Thaumaturge,
  Necromancer Invocation, Incantation, Scribe; Ranger Swordsmanship, Bladesmanship, Archery, Scout, Stealth,
  Nature Lore; Thief Bladesmanship, Stealth, Backstabbing, Lockpicking, Inspection; Templar Swordsmanship,
  **Meditation**, Shield; Berserker Berserking, Axe&Scimitar; Jester Hand-to-Hand, Stealth, Trickery,
  Bladesmanship, Backstabbing; Bard Assaying, Music, Invocation, Barter; Metalsmith Lash&Chain, Hammer&Mace,
  Swordsmanship, Bladesmanship, Spear&Lance, **Metallurgy**, Inspection; Pirate Swordsmanship, Axe&Scimitar,
  Assaying, Bladesmanship, Stealth, Backstabbing, Lockpicking, Barter; Assassin Hand-to-Hand, Bladesmanship,
  Ninjitsu, Lash&Chain, Stealth, Throwing, Backstabbing; Sage Barter, Assaying, Diplomacy, Scribe, Mythology,
  Ancient History; plus the casting skill when the class casts at level 1 (0x552630 / 0x552750).
- No class has an unlock level or a training threshold for Astral Vision, Deflection, Iajitsu, Meditation or
  Firearms (data). Unlock level > 1 and not given by 0x551E30: Alchemistry Wizard 3; Diplomacy Cleric 2,
  Templar 2; Nature Lore Assassin 2, Bard 4; Berserking Jester 2, Assassin 4, Pirate 6; Lethal Blow Thief 6;
  Lockpicking Sage 6; Spear&Lance Templar 2; Swimming Ranger 2. (Warrior Bladesmanship and Spear&Lance,
  Metalsmith Spear&Lance and Metallurgy, Sage Scribe have unlock 2 but 0x551E30 gives them at creation.)

## Class change (0x5F5020)

Two routes: CHANGE PROFESSION on the review screen (0x4F2A60, from 0x4F7770 at 0x4F7912) and option 0x6A of a
party menu (0x596950, from 0x597400). Both list the classes with the old class's change bit (0x550C60), the
character's **current** attributes already at the new minimums (0x550940 with a roll of 0), and not held before
(+0x3FC). The menu route refuses NPCs (+0x18 bits 4..5 = 3, at 0x5969DE); the review route has no NPC test of
its own (whether its button is offered to NPCs not traced). Then 0x5F5020: old class bit → +0x3FC; class set;
0x552830 (run **before** level is set to 1) makes the new class's skills with unlock level ≤ the old level
known, base untouched (0 for new ones; 0x551E30 is not called); level 1; each attribute above the race base (race +2 + i)
drops to it, then rises to the new class minimum; next-level threshold +0x408 += step(1, new class), current XP
(+0x404) untouched, so the XP still owed for the old class's next level is carried into the new class's first
level. **Bug**: both loops run over 11 attributes; the 11th, Destiny, is capped at the race record's byte +0xC
(the low byte of the System resistance: Human 10, Drow, Feyfolk and Aeorb 0, Drake 30) and then raised to class
byte +0x66F (the new class's hit-dice count, 1..5). A Drow, Feyfolk or Aeorb changing class ends with Destiny
equal to the new class's hit-dice count. The level-up floor loop (0x588920, `< 0xB` at 0x588E23..0x588E92) has
the same bound: each level-up raises Destiny to that byte (Giant 50, Drake 30, Saurian 20).
Creation itself sets only ten attributes from the race (0x550790: `< 10`) and Destiny apart (10, +10 for races
5, 8 and 12), and 0x550940 checks ten class minimums, so eleven is the slip. **Fixed (s69, game-fixes
`destiny.rs`, outright, 2.56):** the three bounds (0x5F50CB, 0x5F5125, 0x588E3E) compare with 10. Rig s69 (Quick
Start, Zoltan, Barrower, System 10; the old byte written back through /proc for the unfixed runs): level-up with
Destiny poked to 2: fixed 2 → 2, unfixed 2 → 10. Class change (level poked to 4, attributes to 95, Destiny 50;
portrait menu CHANGE PROFESSION): fixed Wizard → Necromancer, Destiny 50 → 50 (attributes back to race base and
class minimums as before); unfixed Necromancer → Thaumaturge, Destiny 50 → 10.

## Other checks

- Wandering monsters: 0x587F30 reads interval 0x5B3FC0 and chance 0x5B3F00, both 4-entry arrays indexed by
  options +0x10 (100/20/10/3; 20/20/30/50 %): index 0 = the first label NEVER? (the label itself has the question
  mark; labels are fixed 0x44-byte strings from 0x6B3558: NEVER?, RARE, FREQUENT, ONSLAUGHT). The mapping
  rests on the label order matching the array order (the setter was not traced). A zero would disable the roll;
  none is zero.
- Raise Dead (spell 187, 0x5BF290; its SPL script is empty): on a dead party member it sets the alive bit, **clears
  days dead (+0x30) first**, then adds max(2, max HP / 7 × power) through 0x5F17E0, whose "dead more than 6 days"
  refusal therefore never applies. Resurrection (089.SPL) is ADDCND HITPOINTS without that reset: refused after 6
  days.
- NPC pay: the clock's seven handlers (0x5A0E20 → 0x59AFF0, 0x59B0B0, 0x59ACD0, 0x59AD70, 0x59AE60, 0x59AF20,
  0x59AFC0: Vamphyr daylight on/off, days dead, aging, flag bit 11 on/off, a sound) take no gold. A byte scan of
  .text for the party-gold displacement +0xA389 finds 53 uses, all in shop (0x572710, 0x57A..0x57B family,
  0x576D40, 0x577AC0), sell (0x5E1300), payment dialogs (0x5D8F80, 0x5DE190: the price checked against gold
  first), the script interpreter (0x57C620, 0x509D00), 0x58BD90 and the statistics box (0x59A3D0). No timed
  deduction: no daily wage.
- Initiative: 0x5D3620 stores key = order base − (SPE + 1..SPE/2) and SPE per combatant (0x56C370); 0x56BDD0
  qsorts with 0x56BD00: larger key first, then lower SPE, empty slots first. The round (0x5CCDF0) fills a deque
  in array order (0x56C160 → 0x5B30D0) and takes from its back (0x5B4630 → 0x5B4EE0 back, 0x5B5120 pop_back):
  **lowest key acts first, ties go to the higher SPE**.
- Off-hand: the round loop swings the right hand; an extra attack uses the left hand only when its item has an
  attack mode (+0x38B > 0) (combat.md). A shield without one leaves the extra attacks to the main weapon; Iron
  Hands with anything in the left hand adds whole sets (0x5F0540).
- Attributes in spell scripts (SPL text): target INT decides Phantasm, Illusion, Nightmare (believed when 1..INT
  < the caster's skill), Mind Flay and Psyonic Blast (IQ < 20 branch), Crypt Clarion, Comet of Doom,
  Ventriloquism (spell-scripts.md); target WIL resists Hold Monsters, Beholden, Hold, Dragon Control (WIL >
  power × slice). No SPL script reads METABOLISM; compiled map and NPC scripts (attribute tests by number,
  0x4D5240 / 0x4D53F0) were not scanned.

## Ledger

| Marker | Outcome | Reason |
|---|---|---|
| party-building.md:15 NPC 100 gold a day | corrected | no timed gold use (clock handlers, +0xA389 scan) |
| party-building.md:87 multiplier on the remainder | corrected | multiplier only opens classes; points get none (bug) |
| party-building.md:90 remainder under 15 lost | corrected | lost when multiplied roll < 2 × cost (bug) |
| party-building.md:116, 127, 128 permission lists | corrected | table replaced by the game's arithmetic (creatable) |
| races.md:105 resistance numbers | corrected | table generated from GPC race records |
| races.md:108 multiplier on resistances, kept after change | confirmed | 0x552490, creation only |
| races.md:124 Naga power | corrected | no Naga racial power; its natural attack bites with Poison |
| races.md:142 unarmed table | corrected | natural-attack items from race +0x3C |
| races.md:158 multiplier on bonus points | confirmed (corrected detail) | whole roll, 0x550D10 in 0x4EC850 |
| races.md:160 multiplier values | corrected | table generated from GPC +0x3C + 2·class |
| classes.md:59, 74 Metalsmith row | confirmed | data INT 50, AGI 45, DEV 55 |
| classes.md:160 XP +25 % | corrected | old remainder + new level-2 step (0x5F5020) |
| classes.md:166 NPCs can't change class | confirmed in part | menu route refuses NPCs; review route not traced |
| classes.md:187 Ranger → Pirate | corrected | class-change mask: Warrior, Thief, Assassin |
| classes.md spells table Warrior | corrected | book mask 0x8 = Thaumaturge |
| skills.md:30 Meditation | confirmed | threshold 0 for every class; Templar and Aeorb start with it |
| skills.md:34 level-1 skills | corrected | list from GPC unlock levels |
| skills.md:123-127 five newer skills | corrected | no class unlocks them; Aeorb/Templar starts as above |
| skills.md:147 1.2.0.27 combos | corrected | skills follow the class table; leftover bug instead |
| attributes.md:47 illusions | corrected | spell scripts test target INT; "assist sages" still open |
| attributes.md:57 WIL and casting | corrected | WIL resists hold/control spells; casting ignores it |
| attributes.md:78 initiative direction | confirmed | deque popped from the back: lowest key first |
| attributes.md:95 MET scripts | still open | SPL clean; compiled scripts not scanned |
| combat.md:154 1.2.0.x battle bugs | still open | UI behaviour needs a live run |
| combat.md:161 shield adds damage | corrected | extra attacks use the main hand; Iron Hands sets |
| bugs.md:19 leftover bonus points | corrected | the 3.0 leftover bug (0x4EBB15) |
| bugs.md:21 class change skills | corrected | 0x552830 adds skills up to the old level, at 0 |
| bugs.md:24 token stack cut at 99 | still open | merge cap is 254; the vending use path not traced |
| bugs.md:29 shield off-hand | confirmed | by design (attack mode test) |
| bugs.md:40 picked lock springs trap | still open | not in this lane's trace |
| bugs.md:95 mouse fix on Windows | still open | Windows behaviour (not code) |
| talking.md:52 bar mapping | still open | drawing code not traced |
| exploring.md:59 door riddle botches | still open | not traced |
| races.md:42 DES column source | still open | race table has no Destiny; creation setter not traced |
| classes.md Sage DEV, Assassin level 4, Jester Iajitsu | corrected | class and skill tables |
| exploring.md:131 Raise Dead limit | confirmed (old wiki right) | 0x5BF290 clears days dead first |
| money-and-shops.md:65 steal/sell loop | still open | needs a play test |
| money-and-shops.md:84 murder spreading | still open | not traced |
| monsters.md:28, 33, 38 NEVER row | confirmed | option index 0 = NEVER? |
