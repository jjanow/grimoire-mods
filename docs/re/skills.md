# Skills: what the non-combat and magic skills do (s34, 2026-12-08)

Static trace of build 3.0.0.0-R (Grimoire.exe, image base 0x400000) plus the data pack, for the review-screen
descriptions mod. Combat skills (weapons, Deflection, Evasion, Berserking, Backstabbing, ...) are another lane's;
they appear here only where a routine shared with them matters. Item fields: docs/re/item-stats.md. Spells, the
cast path, fizzle and saves: docs/re/spells.md (not repeated). `[?]` = not decoded.

Conventions: "random(1..n)" is 0x496450 (thiscall, returns 0 for n < 1); "random(0..n-1)" is 0x4A6EA0;
0x4FDFA0 is random(1..100). "Party effect k" is 0x5BD9E0(k, side) (the PERSIST effects of docs/re/spells.md:
1 DETECTSECRET, 2 TRUESEEING, 5 FIREWALKING, 6 WATERWALKING, 7 SPIDERSCALE, 9 TRAPGLUE, 10 IDENTIFY,
11 IMPIDENTIFY, 13 MIRRORMIRAGE, 21 MAGICMOTH, ...). Conditions are the `@CONDITIONS` order (3 Vitality,
18 Charm, 20 Insanity, 27 Morphed, 30 Fizzle Field); attributes the `@ATTRIBUTES` order (1 Intelligence,
2 Wisdom, 5 Constitution, 7 Agility, 8 Fellowship, 9 Devotion, 11 Destiny). Character records: game object
(*(0x6C34B0)) + i·0x43C.

## Skill storage and the value the game uses

- Per skill n (0..49; 0 is the hidden racial skill, `@SKILLS` 1..49 are the sheet), 4 bytes at character
  +0x209 + 4n: +0 base (signed, trained up to 100), +1 item bonus (rebuilt from equipment by 0x5F3B40, 0..100),
  +2 temporary bonus (decays to 90 % per tick in 0x5F3080; set by spell scripts' `ENHANCE` (0x515740, on the
  combatant copy) and by 0x56A390, 0x56B520, 0x58D220, 0x58DA30 `[?]`), +3 flags: bits 0..1 = the skill's category (non-zero = the character has the skill), bits 2..6
  = training points, bit 7 = "improved" (set by the learn routine).
- **Value: 0x5F0020** (thiscall, ecx = character; push 0, push skill; `ret 8`; the second argument is unused):
  0 if the character lacks the skill, else clamp(0, 200, base + item + temporary). This is the number every
  routine below uses; a mod should call it rather than read the bytes.
- Review screen skill list (0x4F37B0, gpcreview.cpp): one row per known skill, filtered by the tab (screen
  +0x1D9 = category: 1 Martial, 2 Physical, 3 Mental, 0 all; texts GUI "Martial Skills" etc.). The number shown is
  the **base** (+ points being spent at a level-up, 0x4F99C0) followed by `*` when 0x5F0020 differs (items or
  temporary bonus). The class's casting skill row is drawn in another colour (0x552750).

## Skill table (GPC.DBS) and the one-line descriptions

- GPC.DBS is data type 0xD entry 1 (base pointer from 0x553F10). Skill records: 0x78 bytes each from +0x13A0,
  index = skill number:
  - +0..+6: up to seven learn reasons (`@SKILLADVANCE` numbers: 1 Success, 2 Failure, 3 Picked Lock, ... 0x22
    Tutored By NPC); a learn event with reason r gives (position of r in this list + 1) points (0x552BE0).
  - +7: category (1 Martial, 2 Physical, 3 Mental; script constants MARTIAL/PHYSICAL/MENTAL), read by 0x5527F0.
  - +8 + class (16 bytes): the character level at which the class gains the skill (0 = never; 0x552830 at
    level-up, 0x551AB0/0x551B60 start values at creation).
  - +0x18 + class (16 bytes): training points per +1 base, capped at 30 (0x552B70).
  - +0x28: the description, 80 characters, space-padded. Skill 0 has none.
- **The description shown when a skill row is clicked** ("The ability to draw and fire a bow with sufficient skill
  to strike a target." for Archery): **0x550380**(GString* out, skill, flag) copies record +0x28 (0x50 bytes) and
  trims it. The review screen's update 0x4F7770 calls it when the selected row (screen +0x1DD) changes and shows
  the result in the status line (0x6145C0). A mod can replace or extend the text at that call (0x4F7965 area) or
  inside 0x550380.
- Shipped descriptions are often off: Alchemistry's says "magical study of the four elements" (it is a casting
  skill and the potion/reagent skill), Mephistics' says "applying poison to weapons" (it is also Toxin
  resistance), Barter's "fairest price in commerce" (it does nothing in shops, below).

## Training (0x5F35E0)

0x5F35E0(skill, reason) (thiscall on the character; party characters only, class < 16, skill known): finds the
reason in the skill's list (not found: nothing), adds its points to the counter (flags bits 2..6), then while the
counter ≥ the class threshold: counter −= threshold, base +1 (only while base < 100, bit 7 set). Leftover capped
at 30. Skills also rise from level-up points `[?]` (not traced here) and the NPC trainers (scripts NPC21, NPC51).

Live (skill, reason) pairs, i.e. every call of 0x5F35E0 in the exe (28 call sites through thunk 0x4073BA, no
other reference): Climbing (Failure, Successful Climb), Scout (Detected Secret), Swimming (Swam), Assaying (Assayed
Item), Lockpicking (Picked Lock), Robbery (Failure, Robbed NPC), Mythology (IDed Monster), Diplomacy (Negotiated
Truce), Meditation (Resisted Hypnosis, Resisted PsiSpell), Stealth (Hid), the casting skill (Fizzled; Cast's call is never reached), an
item's skill (Scribed Spellbook, Used Item; Failure only for Arcanum), tutoring (any skill, Tutored), and the
combat skills. Gates: climbing and robbery failures need Wisdom: random(1..Wisdom) ≥ random(1..250)
(0x5F1260); a climbing success Intelligence vs random(1..50); a robbery failure Wisdom vs a fixed 250
(practically never); casting as docs/re/spells.md.

**Passed but in no list (s78, call sites read in grim-spells):** the weapon hit passes Hit Monster (33; weapon
skills list Used Weapon 16, which nothing passes), the backstab Backstabbed Foe (30; Backstabbing lists Missed and
Slayed Monster), the shattering blow Shattered Weapon (23; Iajitsu lists Discovered Trap 17). 0x552BE0 is a plain
search of the seven bytes (−1 when absent, then 0x5F35E0 does nothing). **Threshold 0 for every class:** Astral
Vision, Deflection, Iajitsu, Meditation, Firearms: 0x5F35E0's loop stops at once (`threshold != 0 && threshold <=
points`), so neither use nor tutoring raises them; only ADDSKILL events, level-up points and a first lesson (2d6).
No call site at all for Shield, Deflection (Deflected Blow 24), Evasion (Success 1), Accuracy (Critical Hit 27 is
passed only with Lethal Blow). Per-skill table for players: guide/content/skills.md "Training by use".

**Reasons no code ever passes:** Success (1), Inspected Trap (4; passed by game-fixes `trap_disarm` since s38), Bribed NPC (0xA), Successful Merge (0x13),
Resisted Sleep (0x14) and the others not listed above. Consequences, from each skill's reason list:
- Barter (Failure, Success) can **never** train (no tutoring reason either): only level-up points `[?]`.
- Astral Vision, Inspection, Ancient History, Mephistics, Metallurgy: only by tutoring (NPC trainers); with
  game-fixes `trap_disarm` Inspection also trains on a disarmed trap.
- Alchemistry, Sorcery and Litany train by fizzled casts (as the class's casting skill) and tutoring; Necromancy never by
  casting (it lists only Cast); merging
  recipes never trains Alchemistry or Mephistics.

**Tutoring** (script `LearnSkill(skill, teacher)`, 0x4D5440): an unknown skill is learnt with base 2d6; then the
category's attribute (Martial → Devotion, Physical → Agility, Mental → Intelligence) + the teacher's value must
beat random(1..50) (0x5F1260) to call 0x5F35E0(skill, 0x22). Scripts read skills with `GetTalkerSkill` (0x4D5280
= 0x5F0020 of the talker).

**Generic checks** used below:
- 0x5F1150(skill, target, bonus) (thiscall on the character, `ret 0xC`): passes if target < 1 or random(1..
  value + bonus) ≥ target. 0x5F75D0(skill, target): the first party member who passes, or −1.
- 0x5F1260(attribute, target, bonus): the same with an attribute (0x5F0280).
- Map events (logic flags documented in LOGFLAGS.TXT): EXESKILCHEK (the focus character: 0x5F1150(skill,
  roll-to-beat), scene interpreter 0x57C620 case 7), PTYSKILCHEK (the whole party; 0x5F75D0 returns the first
  member who passes `[?]` how the "all must succeed" of the text is done), ADDSKILL (grants a skill, +nD6 up to a
  cap) and SKILLTESTTALK (a line if someone has the level). Any skill can be tested this way; which ones the
  shipped map uses is not tallied `[?]`.

### The training mod (2.77, s78)

Mod `training` (mods/training; rules and numbers in `src/rules.rs`, one setting per change). Every change is a
replaced `call rel32` whose five bytes are checked first (the mod refuses to load on a mismatch):

- **Reason lookup** (0x5F36A0, the learn routine's only call of 0x552BE0 through thunk 0x407B17; no other caller
  of the lookup or its thunk): for a (skill, reason) pair in the mod's rules whose setting is on, the rule's
  points after its gate (one chance in n, or a roll of 1..Wisdom reaching a roll of 1..n: 0x5F0280 attribute 2,
  0x496450), −1 when the gate fails; else the game's search. The gate's character is the learn routine's `this`
  at [ebp−0x10] (0x5F3666 `mov ecx, [ebp−0x10]` checked). Skill 0 (the racial skill) always goes to the game
  (game-fixes `racial_skill_training` hooks 0x5F35E0's entry for it, so this mod does not touch the entry).
  Weapon hits: the rule for "Hit Monster" (33) covers the twelve weapon skills; the skill the attack passes is
  its weapon skill (combat.md step 1).
- **Training cost formula** (2.129, s116; `src/scale.rs`): the same lookup hook divides the points it returns (the
  game's own answers too) by cost = base% × (1 + (top − 1) × (skill / 100) ^ curve), the skill's trained base; the leftover
  fraction is a chance, 0 points becomes −1. Not for reason 34 (lessons) and skill 0. Points above 7 are safe: 0x5F35E0 adds
  them to the counter in a 32-bit local ([ebp−0x24]) and stores the rest capped at 30. The random routine 0x496450
  is a 15-bit rand() % n + 1, so large n are skewed: the chance is rolled in 1000ths.
- **Points per +1 overlay** (0x553F22, the GPC.DBS accessor 0x553F10's call of the pack lookup 0x40575E):
  GPC.DBS lives in the resource cache (0x565470 loads an entry on demand and can drop it), so after every access
  the mod looks at the returned buffer: each enabled skill's 16-byte row at +0x13A0 + skill × 0x78 + 0x18 is
  written when it holds the shipped bytes (listed per row in rules.rs), left as it is when it already holds the
  mod's, and left alone with one log line when it holds anything else. A re-read buffer is written again. The
  learn routine (0x552B70), the lessons and the info mod's training line all read these bytes.
- **Astral Vision on resisted spells** (0x5BB84C, the spell save gate 0x5BB750's call of the save through
  0x407ED2): after a save that held, with a target that is a party member (class < 16), on the other combat side
  (+0x18 bit 3) from the caster ([ebp+0xC]), and an attack of 1 or more (an attack below 1 saves without a roll),
  learn(Astral Vision, 44), or 45 for a Luma (7) save. Approximation: only spells that go through the save gate
  (a save type in SPELLDAT +1) count; saves made inside spell scripts (`SAVEVS`, `SAVREDUCT`), condition saves,
  Lethal Blow's System save and the other 0x5F0F10 callers do not (combat.md "Who calls the save").
- **Meditation on rests** (0x588758, the rest loop 0x5883A0's call of 0x588370 through 0x403E72, after which the
  waking checks 0x5F6B00 have run): when the rest lasted at least 240 clock steps (4 game hours; the loop's
  length [ebp+0xC] × 10 less the steps left [ebp−0x14]), learn(Meditation, 46) for every party member alive and
  present (+0x18 bits 0 and 1); the rule's Wisdom gate decides. A rest ended at once (Escape) gives nothing.
- The waking check of every rest already trains Meditation in the unchanged data when the Mesmeric save holds
  (0x5F2FF0 → 0x5F0F10 type 6 → "Resisted Hypnosis", 2 points); with the threshold overlay that now counts too.
- Rig s78 (Quick Start, hummingbird fights): weapon hits 1 point each, about 3 hits and 1 to 2 kills per character
  a fight, so +1 every 1 to 2 fights at thresholds 7 to 13. Fists pass Hand-to-Hand (42) and THROW passes Throwing (47).
  A real backstab gave 3 points. Spells forced to Blinding Flash gave Astral Vision 3 points per save, Charm gave
  1 point. A rest passed the Wisdom gate for 3 of 8 members (WIS 40 to 60). The shatter (23) and Meditation's
  events were checked with the `debug_probe` key only (the learn calls after a rest). SHOOT was not seen on the
  rig `[?]` (read only).
- `debug_log = true` in the mod's table (not in the defaults) logs each learn event (character, class, skill,
  reason, points, base and counter before), at most 6000 lines.

## The skills

Each entry: what reads it (routine), the formula, how it trains.

### Alchemistry (1), Sorcery (43), Litany (46), Necromancy (34): casting skills
- The class's casting skill is GPC class record byte +0x679 (0xDB-byte class records; 0x552750(class)):
  Sorcery for Warrior, Wizard, Jester, Bard, Pirate, Sage; Litany for Cleric, Templar; Alchemistry for
  Thaumaturge, Ranger, Thief, Berserker, Metalsmith, Assassin; Necromancy for Necromancer. Class byte +0x677 is
  the spellbook mask (`@SPELLBOOK`: 1 Sorcery, 2 Holy, 4 Unholy, 8 Pagan, 16 Sage).
- Cast (0x5B97D0 → 0x5BA4D0): skill = 0x5F0020(casting skill). Fizzle (0x5BA190): fizzles when random(1..skill)
  < d + power + Fizzle Field (d = SPELLDAT +10 low nibble); when the caller allows it, a second roll
  random(1..skill) < (high nibble) + power gives result 1, which casts on a wrong target `[?]` (backfire).
  Save gate: attack = power × 30 × skill / 100 (docs/re/spells.md).
- Spell strength: the scripts' SPELLSKILL is this value; most damage/heal lines are
  `PERCENT(POWER*SLICE, SPELLSKILL)` = power × 14 × skill / 100 (PERCENT 0x514BA0 = a × b / 100, SLICE = 14).
- Alchemistry is also the identify helper and use skill of potions and reagents (item +8, docs/re/item-stats.md),
  and the recipe skill of 63 of the 114 merge recipes (below). The MERGE station bonuses list it.
- Training: Fizzled (1 point) for the casting skill, tutoring. Cast (2 points, Necromancy 1) is listed but never happens in the unchanged game, see below.

**A cast that works never trains (s115).** In 0x5BA4D0 the test at 0x5BA63E sends only result -1 (fizzle) to the
training code at 0x5BA69A; every other result runs the spell and jumps past it to 0x5BA737. The training code then
tests the result again (0x5BA6AE) and has a branch for a success (0x5BA6ED: Intelligence against 1..100, reason 0x19
Cast), which can't be reached. On the rig, with Intelligence 250, no successful cast ever logged reason 0x19. The skills'
reason lists (GPC.DBS): Alchemistry Fizzled, Cast, Successful Merge, Tutored; Sorcery Fizzled, Cast, Tutored; Litany
Fizzled, Cast; Necromancy Cast, Scribed Spellbook. So Alchemistry, Sorcery and Litany train only on a fizzle that passes
the Wisdom roll (about Wisdom / 500: 20 % at 100, 40 % at 200), and casting never trains Necromancy.

**Fixed by the training mod (2.128, s117; `src/cast.rs`, settings `train_sorcery`, `train_litany`, `train_alchemistry`,
`train_necromancy`, all on).** The call of the target list at 0x5BA658 (`call 0x402239`), which every cast but a fizzle passes, first sends
learn(skill index, 0x19) when the result [ebp-0x54] is 0 (not 1 backfire, 2 nothing happens, 3 reflected, 4 reverse conducted), the caster
is on the party's side (+0x18 bit 3 clear) and the skill's setting is on. The reason lookup then applies the dead branch's gate (1..Intelligence
against 1..100) and the lists' points (2; Necromancy 1), and the cost formula. The effect hasn't run yet, so the record is live.
The learn routine shows nothing, so the player sees no change in the cast. Callers of 0x5BA4D0 (all through 0x40811B): 0x5B99F8, every
ordinary cast, with the casting skill; 0x4D7676, scripts, -1; 0x5B9D25, racial powers, 0. The last two don't train. The
racial skill has the same dead branch and still trains on fizzles only.

**Which skill casts a spell (s115).** One call picks it: 0x5B9895 `call 0x402A86` (thunk of 0x552750, class → casting
skill) in the cast 0x5B97D0, where the spell id is [ebp-0x44]. Its answer feeds the skill value, the fizzle, the
strength and the training. The spell's books play no part. Monsters come through here too (class > 15 gives 43). Racial powers
(0x5B9AA0) and item spells (0x56E7B0, 0x5BB090) don't use this call (static reading).

**The casting-skill mod (2.127, off by default; GitHub issue 5)** redirects that call for party members only:
- Each book of the spell has a skill: Sorcery (1) and Sage (16) Sorcery, Holy (2) Litany, Unholy (4) Necromancy, Pagan (8)
  Alchemistry. Sage → Sorcery is the mod's choice, after the class the game gives the Sage book to.
- `mode = "strict"`: the highest of the spell's skills. `mode = "higher"`: the same with the class's own casting skill
  added, which wins a tie.
- `train` (on): 0x5F36F4, the threshold lookup in the learn routine, answers for a casting skill the class doesn't train
  with the threshold of the class it belongs to (Sorcery 6, Litany 6, Necromancy 10, Alchemistry 6), again the
  mod's choice; one cast raises it by 1 at most. Necromancy has no Fizzled entry, so only the training mod's
  `train_necromancy` (a cast that works) trains it.
- Rig (combat, spell 121 of the Unholy and Pagan books, power 5, fizzle training logged): off trains Sorcery
  whether Sorcery/Alchemistry stand at 20/30 or 30/20; higher trains Alchemistry at 20/30 and Sorcery at 30/20; strict
  trains Alchemistry in both. That monsters, racial powers and items are untouched rests on the code reading.

### Incantation (23), Invocation (24), Music (32), Trickery (48): item use skills
- Using an item's spell (0x56E7B0; the use kind is definition +0x1C in combat, +0x1B outside; kind 2 "INCANT":
  the spell in +0x5C, power +0x61): skill = the item's skill byte +8 (Invocation if 0). 7 of the 9 trick toys,
  all spell instruments and the wands use kind 2 in combat. Scrolls carry Incantation, wands/artifacts/talismans Invocation,
  instruments Music, trick toys (Punch Puppet, Exploding Cigar, Prankstone, ...) Trickery.
- In combat: fizzle check 0x5BA190(spell, power, skill, backfire allowed unless definition word +0 bit 8);
  fizzle = nothing happens (the charge is already spent, 0x53F590). Then the spell is cast with SPELLSKILL =
  this skill (0x5BB090) and the skill learns "Used Item" (1 point). Out of combat the spell is cast with skill
  100, no fizzle and no learning.
- **Music:** in combat the power is not the item's: power = clamp(1, 7, Music / 15 + 1) (Music 0..14 → 1,
  90+ → 7). The override is one test in 0x56E7B0 (0x56F89E: combat mode and item skill 32); the item's own power
  (byte +0x5F + use mode) serves every other item skill in combat and every item, instruments too, out of combat (skill
  100). All 29 spell instruments have power 7 (data), so the field tells none apart. At low Music a tune can't land:
  Music 6 gives power 1, attack 1 × 30 × 6 / 100 = 1 (0x41DD50 truncates), and the save roll 0x496450 is 1..n, so
  `1..n < 1` never fails a save; Music 15 → power 2, attack 9. Fizzle at Music 6: 1 in 6. Kept as designed (Decided s48).
- **Trickery:** no code reads skill 48 by number (earlier finding, docs/re/spells.md), but it is the item skill
  of the nine trick toys, so it is their fizzle chance and their spell strength. Also a workshop bonus (MERGE
  station 1: 50 %; station 2: 25 %; station 4: 150 %).
- Use kinds 3 and 4 ("PEN", "PEN VS") cast at skill 100 with no check.

### Arcanum (4)
- The skill byte of the 20 "Spell Tome" books. Scribing one (0x56E7B0, kind 1): success iff 0x5F1150(Arcanum,
  book power +0x60, 0) passes: the spell is learnt, the book used up, Arcanum learns Scribed (4 points). On a
  failure the scribe always fails; a second roll adding Meditation and then a Mental save (0x5F0F10(5, power, 0))
  only decide the backlash: if both fail, **6d6 Insanity** (0x5F17E0(6d6, condition 20, 0), checked at 0x56F5F7)
  and Arcanum learns Failure (3 points).
- Not a class casting skill. Tutoring (6 points).

### Scribe (39)
- Scribing a spellbook (0x56E7B0, use kind 1; only outside combat, play mode 0/1): the book's type must be known
  (0x5F5B00, docs/re/items.md B8); the class must be able to use the book (0x552630, 0x550720); the spell not
  already known (0x5F0CA0). Then **success iff random(1..Scribe) ≥ book power** (definition +0x60, 10 if 0;
  0x5F1150 with the book's skill byte +8, which is Scribe for spellbooks). Success: spell bit set in character
  +0x35D, book used up, Scribe learns 1 point. Failure: "FAILED TO SCRIBE SPELL", the book stays.
- Craft books (class `!`, e.g. "Anvilcraft"): need Scribe ≥ definition +0x60 ("[sub] NEEDS SCRIBE >= [val]");
  reading one grants the craft (0x5F24F0) and uses the book up.
- Merge recipes: 2 recipes use Scribe.
- Spells Read Languages (86) and Read Magic (185) raise it for a while: `ENHANCE(CASTEE,SCRIBE,…)` (0x515740)
  writes the temporary byte +0x20B (power × 14, or the spell's DEGREE), which decays 10 % per tick.

### Assaying (6) and identification
- Identify (0x58F710(item record, character, bonus)): automatic if the type is already known (bitset game
  +0x8B62), the copy is identified (bit 25), the party has Magic Moth (effect 21), or the item is the character's
  own (copy flags bits 8..9 = 2 and low byte = character +0x3F7). Otherwise **identified iff Assaying + (the
  item's skill +8, if definition word +0 bit 13) + bonus + (Improved Identify value, else Identify value) ≥
  definition +0x19** (no roll). On success both records are set; with plain Identify active the effect is used up
  (0x5BDA20(10)); Assaying learns 1 point; with Improved Identify the Super ID entry is added (0x56E6A0).
- The bonus argument: 0 from the ASSAY action (0x58FEA0) and the shop/loot auto-identify (0x571280, every member
  with capability 8 tries each item); from the workshop's assay list (0x620840) it is the station bonus 0x61C330
  for the item's skill (below).
- Steal (Robbery): an Assaying check (0x5F1150(6, random(1..100))) picks the NPC's second item list over the shop
  stock when both have items.
- Assaying trains only on a successful identify (1) and tutoring (2).
- **Where the helpers can train (s78, training mod).** The roll path's only learn call is `call 0x4073BA` at
  0x58FA6A (ECX = the character, `[ebp+0xC]`; Assaying, Assayed Item), reached only on success; the frame holds
  the item's skill byte at `[ebp-0x4C]` and the id at `[ebp-0x48]`. Every roll-based identify passes there:
  ASSAY (0x58FEA0), the automatic identify of item lists 0x571280 (loot hand-outs and shop stock, each member with
  capability 8 tries each item until one succeeds; later members find bit 25 set and return early), the
  workshop's assay list (0x620840, station bonus) and the shop's IDENTIFY when the shop's flag bit 22 is clear
  (no shipped shop: they identify without a roll, so no skill is used). The mod sends R_ID_HELP (49) for the
  helper (Ancient History, Nature Lore, Inspection, Metallurgy; settings `train_*`) after the game's Assaying
  event when definition bit 13 is set and the character's value in the helper is above 0. The other success
  exits (type known, own item, Magic Moth) use no skill and send nothing.
  Rig s78: Agatha (Nature Lore 50) ASSAYed a planted unidentified Nightshade (id 28, need 20): "IDENTIFIED
  NIGHTSHADE", one R_ID_HELP event; with the core lane's hook her Nature Lore counter went 0 → 1 (and Assaying
  0 → 1 from the game's own event).

### Ancient History (2), Nature Lore (22), Mythology (33, items), Inspection (18, items), Metallurgy (49, items)
- As identify helpers: their value is added when the item's skill byte +8 names them and definition word +0
  bit 13 is set (Ancient History: 19 artifacts/books/tablets; Nature Lore: 36 plants and organics; Inspection:
  25 cloaks, carriers, fixtures; Metallurgy: 9 armours; Mythology: 10). Items: docs/re/item-stats.md.
- Nature Lore: recipe skill of 2 merges; workshop bonus (station 2: 50 %, station 4: 100 %); trains by Used Item
  (2 points) when a Nature Lore item is used through the INCANT path.
- Ancient History: nothing else found; trains by tutoring only.

### Mythology (33): identifying monsters
- 0x5CB520(group) in combat: the group shows its real name if its monster type is known (bitset game +0x8C62 by
  monster id), Magic Moth is active, or the monster's difficulty byte (+0x9D of its record) is 0. Otherwise each
  party member in turn rolls **random(1..Mythology + Identify value + Improved Identify value + the counter word
  at game +0xA175 + 2·id) ≥ difficulty** until one succeeds (the counter `[?]`, likely times met). Success marks
  the type known for good and Mythology learns 1 point.

### Astral Vision (7), Meditation (31), Mephistics (30): resistance multipliers
- Resistance (0x5F0DC0(character; type)) = (base +0x1C5+4t + item modifier +0x1C6+4t), times byte +0x1C8+4t
  percent when that is non-zero (`[?]` what sets it), + temporary +0x1C7+4t; then
  for Sonic (4), Mental (5) and Mesmeric (6) **+ resistance × Meditation / 100**, for Luma (7) × Astral Vision,
  for Toxin (8) × Mephistics; halved when flag +0x18 bit 12 `[?]`. So 100 in the skill doubles that resistance.
- Saves (0x5F0F10(type, attack, bonus)): resistance ≥ 240 saves; else saved iff random(1..resistance + bonus) ≥
  attack. A Mental save learns Meditation Resisted PsiSpell (3 points), a Mesmeric save Resisted Hypnosis
  (2 points), if Meditation > 0. A save may also raise the base resistance by 1 (Constitution vs random(50..200),
  below the race cap 0x553200 and below 60).
- Meditation also helps avoid the Insanity backlash of a failed Spell Tome scribe (above).
- Mephistics also: POISON craft skill (≥ 8; poison level 7 × Mephistics / 100) and recipe skill of 13 merges.
  Astral Vision: nothing else found. No code reads 7, 30 or 31 by number other than these (direct-offset check of
  +0x225, +0x281, +0x285 found nothing).

### The astral-vision mod (2.141, off by default)
- **Foes:** the attribute check called at 0x5C4C68 in the visibility test 0x5C4B30 (combat.md, attack step 2; loop round at
  [ebp−8]: 0 Invisibility, 1 Blink, 2 hiding). For a party member in rounds 0 and 1, random(1..100) ≤ Astral Vision sees
  through it; else the game's check runs. The answer follows the jump at 0x5C4C72 (`je` as shipped, `jne` with
  game-fixes `concealment`).
- **Walls:** maze-view.md "Illusory walls". Difficulty = a fixed scramble of the wall's place, 1..100; of the 117 walls 10, 21,
  34, 49, 66, 72, 80, 95, 112 and 117 are seen through at skill 10, 20 .. 100.
- 0x5F0020 gives 0 for a skill the character doesn't know (+0x20C + 4n, bits 0..1), whatever the value.

### Barter (19)
- **No shop price uses it.** Buying (shop menu 0x572710) costs definition value +0x1E × NPC mark-up byte +0x92
  (100 if 0) / 100 × quantity; selling (0x5E1300) pays value × (1 + (mark-up + the shop's class bonus,
  0x5EFDF0) / 100) × sell rate +0x91 (100 if 0) / 100 × quantity (NPC record 0x94 bytes, docs/re/items.md;
  class list +0x89..+0x8C, bonuses +0x8D..+0x90).
- Only NPC scripts use it: `BarterPrice(cost, margin)` (0x4D68F0, character = the party member talking, game
  +0x344 of 0x6C36B8) returns cost − margin × Barter / 100 when 0 < margin < cost. Scripts: herbal potions (NPC07,
  margin 400), Golden Armor forging (NPC11, 8000), skill training (NPC21 600, NPC51 2000).
- Never trains (above).
- **Price sites (s78, training mod `barter_shops`).** Every shop price goes through the percent helper 0x41DD50
  (thunk 0x406F41, cdecl `a × b / 100`). Buy menu 0x572710: the unit price value × mark-up / 100 is computed at
  0x572A13 (BUY ITEM: checked against the purse, then taken; × the stack's quantity) and again at 0x572D9E (an
  item picked in the list: "N GOLD" in the status line); the list rows show no price. Sell 0x5E1300: mark-up +
  class bonus at 0x5E16D7, × sell rate at 0x5E1732, × quantity; that one number is the "X OFFERS N GOLD?" text
  and the gold paid. Note the sell mark-up is the raw +0x92 byte (0 stays 0), while buying reads 0 as 100.
- **Who trades.** The buy menu's third argument (`[ebp+0x10]`) is the party index of the member whose action icon
  opened it (the trade action 0x58EFA0 → 0x5E0FF0 passes it on; the menu's IDENTIFY uses it too); the sell
  handler 0x591240 pushes that member's record (`[ebp+8]` in 0x5E1300). BarterPrice's talker (game +0x344 of
  0x6C36B8) is the script's character, set by meetings, not by these menus.
- **Shop rates as shipped (rig s78, the 14 shop NPCs' records):** mark-up +0x92 and sell rate +0x91 are 0 for NPCs
  3, 4, 6, 11, 14, 16, 20, 21, 36, 56 (so buy = sell = value for items without a class bonus, and a class bonus
  makes the shop pay more than it asks); NPC 7 (rate 15, mark-up 10), 34 (mark-up 20), 40 (Diabla, mark-up 32),
  41 (Chiang, mark-up 120, rate 60) pay more than they ask for everything. No NPC record in NPCDAT.DBS (all 64,
  shop name or not; SELL works with any met NPC) pays less than it asks, with or without a class bonus.
- **Barter in shops (training mod `barter_shops`; rule revised s78 after the user's "no infinite money, worth
  raising").** Unit buy price − price × min(Barter, 100) / 1000 (discount rounded down), unit sell price + price ×
  min(Barter, 100) / 1000: 10 % each way at 100. No repeatable loop: shop stock is finite (a bought item leaves
  the NPC's stock, rig s78: the library's 10 items were 9 on reopening; a sale never enters any stock, 0x5E1300
  only clears the party record; re-meeting didn't refill, rig s70). The one unlimited source is a shop's
  standing extra item: table at screen +0x22A (10 entries of 7 bytes: NPC, item word; NPC 0 = unused, all unused
  at a new game; set by game events `[?]`), which the shop entry 0x5E0FF0 adds again at every opening (0x5E26B0
  with "consume" 0; fight loot 0x5C4FF0 and 0x5EA8D0 also call it). Items in that table keep the game's prices
  both ways, at every shop. Vending machines take tokens, and a bought item leaves their stock (0x572F70).
  Rig s78: Chiang, Barter 100: Soothing Stone 168 → 152 shown and charged, knife offer 92 → 101; NPC 4's library,
  Agatha at Barter 100: 60 → 54 shown and charged (purse 1000 → 946). The trader is the acting member; BarterPrice's
  talker read 0xFFFFFFFF in both shops.
- **Trades.** The success sounds (`push 1; push 5; call 0x402FEA`) at 0x572A7B (buy, total `[ebp-0x6C]`, before
  the gold is taken) and 0x5E19A1 (sell, total `[ebp-0xA8]`, after ACCEPT) mark a completed trade:
  `train_barter` sends Barter reason R_TRADE (47) there for totals above 0 (a refused offer or "worthless" never
  reaches it). No quantity picker exists in shops (a stack goes whole). Rig s78 with the core lane's hook: one
  point a trade, Flint's Barter 0 → 1 on the 8th purchase (threshold 8).

### Diplomacy (17)
- NEGOTIATE in an encounter (play mode 4; action handler 0x58EE80 → 0x5E2280): score = Diplomacy + Fellowship.
  Against the NPC record (bytes at NPC +6 + k, read by 0x5DA890) and its two attitude values (0..10, NPC +0x2D
  and +0x3D, 0x5DA470): if random(1..score) < NPC +9, then if another random(1..score) < NPC +0x16 → attitude
  +0x3D +1 and +0x2D −1 (else nothing); otherwise (first roll ≥ NPC +9), if +0x3D is above NPC +8 → +0x3D −1 and "IS UNIMPRESSED / APPEARS DISTANT / REFUSES TO
  LISTEN"; else if +0x3D = 1 → +0x3D −1, +0x2D +1, "LISTENS TO REASON / NODS / SEEMS RECEPTIVE" and Diplomacy
  learns 2 points. Afterwards, if +0x3D ≥ NPC +8 and ≥ NPC +0xD, 0x5DE710 ends the encounter `[?]` (sets screen
  +0x337). What the two attitudes mean (hostility/friendliness) `[?]`.
- Scripts: NPC04 lets a talker with Diplomacy ≥ 12 (or a charm) talk a key out of the NPC.

### Inspection (18) and Lockpicking (28)
- PICK LOCK (0x591FA0, needs capability 0x13): the lock is a map record (map +0x72B7C + 12·n: kind 0xE +0, 'V'
  vault +2, key item +3, level +5 (0..15), trap +6, tag +7 & 0x7F, next record +10; per cell (y·180 + x) a word at
  map +0x62E5C holds the first record; scanner `tools/test/locks.py`). It acts only when a record in view
  (screen +0x1E2.. pairs) carries the lock's tag (after a WARP, turn once so the view is filled). A trapped lock
  (+6 not 0 or 0xFF) sets the trap off at once and clears it, before the key check: no skill check. The trap
  byte is the tag of the map's event records of **kind 9** on the same cell: 0x584E80(cell, tag, 9, −1) runs
  each through the scene-script interpreter (0x57C3D0 test, 0x57C620 act; byte +2 = the action). The action
  then ends; the next PICK LOCK reaches the key check and the puzzle (game-fixes `locksmith_key`, s45: with the
  Locksmith's Key held, a non-vault lock of level > 0 opens before the trap test; docs/re/items.md). Rig s38: the vault door at (146, 29)
  (level 12, tag 90, actions 76, 117, 89) brought Lieutenant Shrike, "VERY MAD", into a meeting; +6 was cleared
  when the meeting ended (the meeting runs inside the call). Trapped locks of the world (s38 scan): six vault and
  door locks of level 9..15 with tag 90 or 65 (actions 76/117/89, 2, or 61/1/50/62) and eight level-0 locks at
  (143..146, 141..142) with tag 82 (action 40). s40 (static scan of `GLOBAL.MAP`: ten pickable trapped locks, the
  temple chests included) decoded every one in docs/re/scene-script.md: all are punishments (Shrike or Black
  Pierre caught you: Enmity +6/+8 and a meeting; or a guardian fight), none carries story. A trapped **vault**
  (record +2 'V') also goes off when the party bumps into its door three times (0x598350 → 0x573B40, FORCE
  OPEN on the party's cell): same events, same clear, no disarm roll in the game; with `trap_disarm` (s42) it
  gets the roll below, made by the party member best at it (docs/re/scene-script.md, "The vault bump").
  - **Trap disarming (game-fixes `trap_disarm`, s38; our rule, not the game's):** before the trap goes off, the
    acting character rolls random(1..Inspection + INT/4); above lock level × 5 the trap is disarmed: the trap
    byte cleared, "TRAP DISARMED!" (`@GENERAL` 0x47) on the message line, Inspection learns "Inspected Trap"
    (reason 4, first in its list: 1 point); the action ends as after a trap, and the next PICK LOCK opens the
    lock. Otherwise the trap goes off as before. Level-0 locks (never pickable) always go off, as before. A jammed lock (+6 = 0xFF): "FORCE OPEN" with 0x573ED0(level × 8)
  `[?]`. Level 0: no picking.
- Otherwise the lock puzzle 0x5754C0 (vaults, record +2 = 'V': 0x574A80) with
  pick = Lockpicking + Agility/4, inspect = Inspection + Intelligence/4, difficulty = level + 10 + condition 16
  (Cursed) value; Destiny + Trap Glue is passed but never read (no use of that argument).
  - The lock has clamp(2, 8, level) pin pairs, shuffled. Pairing two pins: right → they lock; wrong → a strike
    when random(0..pick−1) < (times that pin was tried) × 7 + difficulty. **max(1, level/3) strikes** end the
    game: the lock's trap spell goes off on the party (0x574810) and the lock opens anyway.
  - "Inspect" on a pin: random(0..inspect−1) > level × 6 shows its partner; otherwise it counts as a wrong try
    (same strike roll).
  - A party member may ask for a hint: 0x5F1150(Scout, level × 6, True Seeing value) names the lock's trap
    spell (0x5746A0, the same spell 0x574810 casts on the party when the lock is botched).
  - All pairs matched and OPEN: "LOCK PICKED!", Lockpicking learns 1 point. OPEN early: "LOCK FORCED OPEN!",
    the lock opens with no roll `[?]` (looks free; not checked in game). Rig s40 contradicts "free": OPEN with
    nothing matched on the level-12 vault (146, 29) gave "TRAP SPRUNG! FIELD OF ENERGY FORMS AROUND LOCK!" (the
    lock's trap spell, 0x574810), five of eight Quick Start characters died, and the lock record stayed `[?]`
    (the code path of an early OPEN is not traced).
- Inspection's "Inspected Trap" reason and the text "TRAP DISARMED!" (GENERAL 0x47) are never used by the game:
  there is no trap disarming in the exe (game-fixes `trap_disarm` adds one, above). Inspection: lock puzzle, identify helper, FORGE station bonus (50 %). Trains by
  tutoring only.

### Robbery (36)
- STEAL in a meeting (0x592E90, play mode 3/4; needs a free party slot): 0x5E76A0 picks the list (Assaying, above),
  then **random(1..Robbery + Agility/10 + the NPC's Charm value) ≥ max(10, NPC +0x15 (+ attitude +0x3D unless
  0x5DA960) + 1)** steals a random item from it (0x5F5830). If nothing was stolen, 0x5EAF70: random(1..Robbery +
  Agility/10) ≥ NPC +0x15 + 10 × attitude escapes; otherwise "[npc] CAUGHT YOU!", the attitude changes by NPC
  +0x1A and Robbery may learn Failure (3 points), but only if random(1..Wisdom) ≥ 250 (constant, 0x59310E), so
  practically never. A successful steal learns Robbed NPC (1).
  Each attempt counts in screen +0x282.

### Climbing (11)
- Climb dialog (0x495320; built by 0x578820 for a map climb with difficulty 1..10 and fall damage dice): every
  member present must be able to climb (capability 0x19); then each rolls **random(1..Climbing) + Climbing/10 +
  random(1..Agility) + Agility/20 + Spider Scale value ≥ difficulty × 6** (0x495460). Any failure fails the
  climb (fall damage `[?]` where applied). Training: failure 1 point (Wisdom gate), success 3 points
  (Intelligence gate).

### Scout (15)
- Every step (0x585820, also after LOOK with nothing held, 0x590A80): on a cell with a secret (a secret event,
  0x5857D0, or a wall feature with flag bit 4), each conscious member present finds it if **random(1..200) ≤
  Scout** (100 when morphed into form 1). First find of that cell: Scout learns 1 point. "[sub] DETECTS
  SOMETHING!". 0x585B80 does the same for safe havens (cell +0x3FA1), "DETECTS SAFE HAVEN!".
- LOOK with nothing held (0x590A80) is a search: it queues the cell's search event (0x584E80(cell, 0x21, 0xB));
  when that finds something (0x570370(0xB)) it marks the cell in the "found" bitset first and then runs 0x585820,
  so a secret found by searching never trains Scout; otherwise "[sub] FINDS NOTHING ...".
- Lock trap hint (above).

### Swimming (45)
- Each step in water (terrain mode 2, 0x586CB0) unless Water Walking (effect 6) or game +0xA395 is set (a boat `[?]`): on
  entering, Swimming learns 1 point; every conscious member loses **vitality − vitality × min(Swimming, 90) / 100
  (at least 1)** of their current vitality (0x5F17E0(−loss, 3)); Swimming counts as 100 in morph forms 0 and 2.
  At 0 vitality, or asleep (condition 8), 0x570170 runs (drowning `[?]`, "ETERNITY IN, A WATERY GRAVE").

### Workshop crafts (FORGE, SHARPEN, POISON, ENCHANT, MERGE)
- Crafts are character flag bits 24..28 (+0x18; craft k = bit 23 + k, 0x5F25C0; the review "Crafts" field),
  learnt from craft books. Each costs a percentage of the character's current vitality or magic, at least 2
  (0x5F22F0(condition, percent): max(current × percent / 100, 2)), and sets a level 1..7 in the item copy
  (0x53FC20: level = clamp(1, 7, 7 × value / 100); 0x53FAC0):
  - FORGE (0x61C440): Metallurgy ≥ 12, vitality ≥ 1, definition +0x20 bit 13; level → copy bits 14..16; costs 5 %
    of vitality.
  - SHARPEN (0x61C740): Bladesmanship ≥ 6, definition word +0 bit 7; bits 11..13; 2 % of vitality.
  - POISON (0x61CA40): Mephistics ≥ 8, word +0 bit 11; bits 17..19; 2 % of vitality.
  - ENCHANT (0x61CD00): definition +0x20 bit 14; Litany ≥ 16, magic ≥ 5 and ≥ 10 % (0x5F13F0(4)); sets copy bit
    23; costs 10 % of magic. It prints "needs Devotion ≥ 32" when Devotion < 32 but **goes on anyway** (no return at
    0x61CE7D; the Litany check after it leaves at 0x61CED9). game-fixes `enchant_devotion` (s36) sends it to that
    exit. Rig s44: the craft buttons are live only at the matching station (0x61F4C0: FORGE station 1, SHARPEN 1 or 2,
    POISON 4 or 2, ENCHANT 3, each with the character's craft bit; MERGE with capability 0x1C); the backpack's
    workshop (station 0, the constructor's 9th argument stored at 0x61BA24) never runs them, which is why earlier
    rigs failed. With the station poked to 3, Flint (craft bit 27, Litany 50, Devotion 20, Magic 100), ENCHANT and a
    click on a Longsword's cell: unfixed, "ENCHANT REQUIRES DEVOTION >= 32" and the sword enchanted anyway (copy bit
    23, Magic 100 → 90); fixed, the same line and nothing changed; fixed with Devotion 40, enchanted (Magic 90 → 81).
    0x61EF20(0x87) shows "* SELECT ITEM TO ENCHANT?" (`@GENERAL` 135) and waits for a click on a grid cell; the
    item stays in its cell (holding it does nothing for ENCHANT). It passes Devotion, not Litany, to 0x53FC20 (bit 23 has no level, so it does not matter).
  - What the levels do: docs/re/item-stats.md (sharpen +1 damage die, poison 3 × level Poison on a failed Toxin
    save, forge + level armour, enchant +32 to hit; each wears down by one per use).
- Station bonus 0x61C330(skill) (thiscall on the workshop screen; station = screen +0x78, table 0x68E844):
  rows (craft, skill, percent); for the screen's character, each row whose craft the character has and whose skill
  matches adds skill × percent / 100; a total below 5 returns 5. Station 1: FORGE → Metallurgy 100 %, Inspection
  50 %; MERGE → Trickery 50 %; SHARPEN → Bladesmanship 50 %. Station 2: SHARPEN → Metallurgy, Backstabbing 25 %;
  POISON → Mephistics 25 %; MERGE → Alchemistry 25 %, Nature Lore 50 %, Trickery 25 %. Station 3: ENCHANT →
  Meditation, Litany 100 %. Station 4: POISON → Mephistics 50 %; MERGE → Alchemistry 200 %, Nature Lore 100 %,
  Trickery 150 %. Used by the workshop's assay list (identify bonus) and its recipe list 0x61DB50, which colours
  each recipe by needed ≤ skill + station bonus and names a product when Assaying + its skill + bonus + Identify
  beats the product's +0x19. **The merge itself (0x61D240) rolls on the bare skill**: the station bonus only
  changes the preview.
- **MERGE recipes** (workshop 0x61D240 → 0x61D040; the bar 0x599860): definition shorts +0x43..+0x49 = partner
  ids, +0x4B..+0x51 = products, **bytes +0x53..+0x56 = the skill** (Alchemistry 63, Mephistics 13, Nature Lore 2,
  Scribe 2, none 34; docs/re/data-pack.md and docs/re/items.md call it "tier": that is wrong), +0x57..+0x5A = the
  value needed. Search order: slot by slot, below. **Made iff random(1..skill) ≥ needed** (or no skill/0 needed); the product is identified. Failure: if
  the skill is below the need, "MERGE REQUIRES [skill] >= [val]"; else "POSSIBLE ..." / "ALMOST HAD IT ..."
  (roll ≥ 91 % of the need); nothing is lost. No skill learns from a merge.
  The item bar (0x599860) makes only recipes needing no skill (+0x53 = 0), with no roll; its product is marked
  MERGED (copy bits 8..9 = 3) and is identified only if its type is known.
- **Recipe count and search order (s68, lane tables; `tools/re/tables_wiki.py GAME recipes`).** The 114 above
  counts stored slots with a partner; 12 more slots have a product but partner 0, and since 0x61D040 and the bar
  (0x5999BB) compare the partner short with the other item's id (never 0) they are dead (Poison Dust with
  Throwing Knive, Stiletto, Humming Arrow, Demon Killer; Hemlock, Rock Salts, Crabshell, Broken Harness alone).
  Merged by unordered pair the 114 slots are **98 recipes** (Alchemistry 61, Mephistics 13, Nature Lore 2,
  Scribe 1, none 21). 0x61D040(a, b) tries slot k of a, then slot k of b, for k = 0..3 (not a's whole list
  first), so order only matters when the two items hold different recipes for the pair; the one such pair is
  Nightshade + Arsenic (Poison Dust, Alchemistry 20, stored on both; Arsenic also holds Paralysis Dust,
  Alchemistry 16, in a later slot), which gives Poison Dust either way. The bar does the same slot-by-slot search but takes only slots whose skill byte
  is 0. The station bonus 0x61C330 is called only from the recipe and assay lists (0x61E5FC, 0x61E7DC,
  0x620B37), never from FORGE/SHARPEN/POISON/ENCHANT (0x61C440..0x61CF8C, whose level call 0x53FC20 gets the
  bare value): benches don't raise craft levels.
- **Success sites (s78, training mod `train_mephistics`, `train_metallurgy`).** FORGE and POISON set the level
  with `call 0x40387D` (0x53FC20, thiscall item; kind, value; `ret 8`) only on success: FORGE at 0x61C68A
  (kind 1; craft skill 0x61BBE0(1) = Metallurgy 49), POISON at 0x61CC52 (kind 3, Mephistics 30); the character is
  game + `[screen+0x70]` × 0x43C (screen = `[ebp-0x10]`). MERGE 0x61D240 plays its success sound (`push 1;
  push 0x52; call 0x402FEA`) at 0x61D5E9 after the roll (random(1..skill) at 0x61D5B6 ≥ need `[ebp-0xE4]`, or
  no skill/need); recipe skill `[ebp-0xCC]`, rolled on that same character. The mod sends R_CRAFT (48) there for
  the character's Metallurgy (FORGE), Mephistics (POISON) or the merge's recipe skill when it is Mephistics or
  Metallurgy with a need above 0. No shipped recipe uses Metallurgy, so merges train only Mephistics (13
  recipes). Each craft repeated on the same item counts again (the item's level is only reset).
  Rig s78 (Flint, craft bits poked, the station byte forced in the scratch game's code at 0x61BA21): MERGE
  Poison Dust + Hunting Knife at station 0 → Poison Dagger, POISON at station 4 → copy level 7, FORGE on
  Chainmail at station 1 → level 7: one R_CRAFT event each. With the core lane's hook: POISON 2 points → Mephistics
  50 → 51 ("FLINT IMPROVES MEPHISTICS"); FORGE 2 + 2 points → Metallurgy 50 → 51 on the second forge (threshold 3).
  At base 100 nothing is counted (the learn routine stops there).
- **A Wizard's Alchemistry (s82, `train_alchemistry_wizard`).** The Wizard casts with Sorcery, so no cast ever
  trains the Alchemistry they get at level 3; until s82 the setting only wrote the points per +1 (28) and nothing
  but a lesson used them. The MERGE success hook now also sends Successful Merge (19; third in Alchemistry's own
  list: 3 points) when the recipe skill is Alchemistry, the need is above 0 and the character's class is 2. Other
  classes' merges send nothing. Rig s82 (Quick Start, Alchemistry poked to 90, items 32 + 33 -> 89 Bag Of Slumber,
  need 12): Zoltan 3 points a merge, counter 26 -> base 91 with 1 left; Flint (Ranger) merged the same, 0 points;
  setting off, Zoltan merged, 0 points. The info panel: "Trains on each merge that uses it (3 points), and with a
  teacher".

## Skill points kept between level-ups (s54, community B14)

Traced in the s54 decompile and checked on the rig (Quick Start Zoltan levelled by selftest `levelup_test`).

- **Pools.** The character record holds the unspent points: BONUS +0x414 (attributes), Martial +0x418, Physical
  +0x41A, Mental +0x41C (shorts), spells to scribe +0x3F8. The review screen (gpcreview.cpp) keeps one allocator
  object per pool: screen +0x1E6 BONUS, +0x1EE/+0x1F2/+0x1F6 the three skill pools (made by 0x411500(entries,
  total) in 0x4F1FD0; 0x4F24F0 loads the totals from the record and each entry's room = 100 − base). An object
  holds the total (+0x24), the points put on each entry (spent in 0x4117F0: +1 if any left and below the room,
  −1 down to 0 only, so a point spent before the screen opened can't be taken back) and left = total − sum
  (0x411740, cached at +0x28 by 0x4F9A20). The list shows base + the entry's points (0x4F99C0).
- **Closing writes back.** 0x4F2670 stores each pool's points left into the record and adds the entries to the
  skill and attribute bases (clamped 0..100). It runs from the screen's close (vtable slot 2, 0x4F6560: EXIT,
  Escape, the level-up's CONTINUE at the end) and when the up/down arrows by the portrait switch character
  (0x4F6600: write back, then load the next one). Rig: points spent and left were in the record after EXIT,
  Escape, a character switch, and the level-up's end (CONTINUE through, or CANCEL in SCRIBE, which ends the
  level-up at once). No route drops points, and none spends a point twice; the old "pools show 0 until you click"
  display (2017 reports) is gone in this build (0x4F4800 calls 0x4F34D0(1) when building the screen).
- **During a level-up** (0x588920) the review screen is built once at the start and the phases run its loop
  0x4F7770 again and again; only CONTINUE ends a phase (rig: Escape and right-click do nothing there; the loop's
  Escape test is skipped while screen byte +0x1E5 is non-zero `[?]` where the level-up sets it). Right-click
  doesn't close the plain review screen either (rig). The skill arrows are live in every phase, BONUS included, so points left from earlier levels
  can be spent before the new ones come in.
- **The bug: 0x552EE0** (thiscall on a scratch object; stack: the character; `ret 4`; returns the points granted,
  without the INT bonus; its one caller 0x5893DC skips the skill phase on 0) sets each skill pool to 0 and then to
  the new grant (max(1, total × t_k/100) if the category has a known skill below 100), then Mental += INT/10 when
  INT ≥ 25. It stores, where BONUS (step 5) and spells (step 9) add. So any skill points left from earlier levels
  are lost at the next level-up, and points of the old pool spent earlier in the same level-up (BONUS phase) are
  then charged to the new grant as well (0x4F34D0(1) reloads the totals from the record and keeps the entries):
  spent twice, the "double spent" of the reports. Rig, fix off: pools 1/3/12 left at level 2 became 1/3/14 at
  level 3 (the grant alone), BONUS 5 → 9 and spells 3 → 6 kept; with 5 Physical and 16 Mental of the old 1/5/16
  spent in the BONUS phase, the grant 1/6/20 showed 1/1/4 and the record ended at 1/1/4 (21 points paid twice;
  never below 0, as 0x4117F0 spends only while points are left).
- **Fix** (`game-fixes` `skill_points_kept`, on): 0x552EE0 is hooked; the pools are read before and added back
  after (capped at 30 000) for each category that still has a known skill below 100, and the return grows by what
  was kept. A category with no skill below 100 keeps the game's own value (it zeroes that pool), as nothing there
  could take the points. Rig, fix on: 1/0/10 left + grant 1/4/17 = 2/4/27, one Mental point spent in the BONUS
  phase showed 26 in the skill phase and in the record; all of an old 1/4/14 spent in the BONUS phase (4 + 14),
  grant 1/5/18: the skill phase showed 2/5/18 and the record ended 2/5/18.
- **Spells.** +0x3F8 is added to at each level (picks = min(learnable spells, GPC +0x678)); CANCEL in SCRIBE leaves
  the rest, the review's SPELLS(n) button (0x4F4230) spends them later one per pick, and the exploring screen marks
  the character ("L" with M, 0x5F4D90: skill pools, BONUS or spells left). No pick is counted twice in this build
  (rig: 5 → 4 → 3, one per scribed spell, from the level-up and from REVIEW); whether the 2017 "double spells"
  reports were these kept picks `[?]` (older build). Leftover picks plus a new grant can exceed what
  is learnable at that moment; the rest stay for later circles (not changed).

## Values a mod can show (per character)

| Want | Call (all thiscall, callee pops) |
|---|---|
| skill value | 0x5F0020, ecx = character; push 0, push skill; `ret 8` |
| base / item / temp / flags | bytes character +0x209 / +0x20A / +0x20B / +0x20C + 4n |
| attribute | 0x5F0280, ecx = character; push 0, push attribute; `ret 8` |
| resistance (with the skill multiplier) | 0x5F0DC0, ecx = character; push type; `ret 4` |
| casting skill index | 0x552750, ecx ignored (passed on to 0x553F10); push class (character +0x2C); `ret 4` |
| points to the next +1 | GPC.DBS +0x13A0 + 0x78·n + 0x18 + class (cap 30) − flags bits 2..6 |
| description | 0x550380, ecx ignored (the caller passes a stack dummy); push 0, push skill, push GString*; `ret 0xC`; called from the review screen at 0x4F79A3 |
| party effect value | 0x5BD9E0, ecx = the exploring/combat screen object (the `this` of 0x58F710, 0x585820; it holds the effect tables at +0x20A + 4·side) `[?]` a global that reaches it; push side (0 party), push effect; `ret 8` |
| skill check | 0x5F1150, ecx = character; push bonus, push target, push skill; `ret 0xC` |

## Text for players

Draft texts (≤ 8 lines of ~40 characters; `{x}` = filled by the mod).

```
ALCHEMISTRY {v}
Casting skill of Thaumaturge, Ranger,
Thief, Berserker, Metalsmith, Assassin.
Fizzle: roll 1..{v} below spell level
 + power. Spell strength x{v}%.
Helps identify potions and reagents;
skill for most brewing merges
(made if roll 1..{v} >= recipe need).
```
```
SORCERY / LITANY / NECROMANCY {v}
Your class's casting skill (if marked).
Fizzle: roll 1..{v} below spell level
 + power. Saves: attack = power x30
 x{v}/100. Spell damage/healing
 = power x14 x{v}/100.
Trains on some fizzles
 (Wisdom roll), not on casts.
```
```
INCANTATION {v}
Skill for reading scrolls in combat.
Fizzle if roll 1..{v} < spell level
 + power. Spell strength x{v}%.
Outside combat scrolls always work.
+1 training point per scroll used.
```
```
INVOCATION {v}
Skill for wands, rods, talismans and
other magic items in combat (and any
item without its own skill).
Fizzle if roll 1..{v} < spell level
 + power. Strength x{v}%.
Outside combat items always work.
```
```
MUSIC {v}
Skill for instruments in combat.
Power = {v}/15 + 1 (max 7): now {p}.
Fizzle if roll 1..{v} < spell level
 + power. Strength x{v}%.
+1 training point per tune played.
```
```
TRICKERY {v}
Skill for trick toys (puppets, cigars,
prankstones...) in combat: fizzle
chance and strength, as Invocation.
Workshop: adds to MERGE at benches.
```
```
ARCANUM {v}
Needed to scribe Spell Tomes:
success if roll 1..{v} >= tome power.
A failed scribe can drive you mad
(6d6 Insanity) unless a roll with
Meditation or a Mental save holds.
Not used for casting.
```
```
SCRIBE {v}
Copy a spellbook into your spells
(outside combat): success if roll
1..{v} >= book power. The book's type
must be identified. Craft books need
Scribe >= their level.
```
```
ASSAYING {v}
Identify: {v} + item lore skill +
Identify spell >= item difficulty.
No roll: you can or you can't.
Improved Identify adds its power and
unlocks Super ID. Trains on each
success.
```
```
ANCIENT HISTORY {v}
Added to Assaying for artifacts,
tablets and old books; map events
may test it. Trains only with a
teacher.
```
```
NATURE LORE {v}
Added to Assaying for plants and
organic items. Skill for some herb
merges.
```
```
MYTHOLOGY {v}
In combat, names unknown monsters:
roll 1..({v} + Identify spells +
a per-monster bonus) >= lore level.
Once named, a monster type stays
known. +1 point per monster named.
```
```
METALLURGY {v}
Added to Assaying for armour.
FORGE craft: needs 12; armour gets
+{v}x7/100 (1..7) armour points,
-1 each time that piece is hit.
Trains only with a teacher.
```
```
MEDITATION {v}
Sonic, Mental and Mesmeric resistance
 x(1 + {v}/100).
Guards against Spell Tome madness.
Never trains: 0 points per +1 for
every class.
```
```
ASTRAL VISION {v}
Luma resistance x(1 + {v}/100).
No other use found (map events may
test it). Trains only with a
teacher.
```
```
MEPHISTICS {v}
Toxin resistance x(1 + {v}/100).
POISON craft: needs 8; poison level
{v}x7/100 (1..7). Skill for poison
merges. Trains only with a teacher.
```
```
BARTER {v}
Does NOT change shop prices.
Lowers prices of NPC services
(training, brewing, forging) by
margin x{v}/100.
Never trains by use.
```
```
DIPLOMACY {v}
NEGOTIATE: rolls 1..({v} + Fellowship)
against two NPC thresholds; the
result shifts the NPC's mood.
Some NPCs want Diplomacy 12+.
Trains on a truce.
```
```
LOCKPICKING {v}
Lock puzzle: wrong pairings strike
unless roll 0..{v}+Agi/4 beats
tries x7 + level + 10.
level/3 strikes: the trap goes off.
+1 point per lock picked.
```
```
INSPECTION {v}
Lock puzzle: inspect a pin; shows
its partner if roll 0..{v}+Int/4
beats lock level x6.
Added to Assaying for tools, cloaks,
containers. Cannot disarm traps.
```
```
ROBBERY {v}
STEAL from NPCs: roll
1..({v} + Agility/10) vs the NPC's
guard (10 or more). Failing may get
you caught (the NPC's mood worsens).
```
```
CLIMBING {v}
Each climber: 1..{v} + {v}/10 +
1..Agility + Agility/20
(+ Spider Scale) >= difficulty x6.
One failure fails the climb.
```
```
SCOUT {v}
Each step: {v}/200 chance per member
to spot secrets and safe havens
(now {pc}%). Can name a lock's trap
spell before you pick it.
```
```
SWIMMING {v}
Each step in deep water costs
{100-min(v,90)}% of current vitality
(min 1). At 0 vitality you drown.
Water Walking avoids it.
```
