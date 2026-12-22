# Spells and racial powers that "never work" (s26, 2026-12-07)

Community reports (research/community-issues.md section 3): the Aeorb's Mind Flay never takes effect
("they always save vs mental", "fizzles"; GOG 2020, Steam 2020-11, 2021-08), Suffocation "never ever works"
(2021-11), the Saurian racial power and the Vamphyr charm never work (2020-04), Time Stop, Recharge and Astral
Travel do nothing (2017–2019), Trickery never procs (2026). Static trace of build 3.0.0.0-R plus the data pack, and one rig session (below).

## Verdicts

| Report | Verdict | Cause | Fix |
|---|---|---|---|
| Suffocate never works | **data bug** | its script calls `CLEARCND` with one argument; the interpreter stops the script there, so the target never dies and the "NO EFFECT!" set at the top stays. Fixed, it still has to pass an Air save with +175, so at low power or skill it will often read "SAVES VS AIR" | game-fixes `spell_scripts` |
| Aeorb Mind Flay always saved | **bug** (user s27) | racial powers of created characters are cast at the race table's *minimum* power (1) with a hidden racial skill of 4..24 that never trains: attack 1..7 against a roll of 1..(mental resistance + 25). NPCs that join take the *maximum*. Quick Start's Aeorb: skill 5, attack 1, which can never beat the roll (seen on the rig) | game-fixes `racial_power`, `racial_skill_training` (s28, below) |
| Vamphyr charm never works | **bug**, as Mind Flay | same path, Mesmeric save with +50: attack 1..7 against 1..(resistance + 50) | as Mind Flay |
| Saurian power never works | **bug**, as Mind Flay | Stinking Bile, same path, Air save (+0): lands only on targets with little Air resistance | as Mind Flay |
| Time Stop does nothing | **works, but short** `[?]` | monsters do skip their turns while it lasts; it lasts POWER×3 ticks, and every action by anyone, every skipped turn and every new round takes one | game-fixes `time_stop` option, off by default (s29) |
| Recharge does nothing | **works, unclear to use** `[?]` | coded in the exe, not the script: recharges the item held on the pointer (or one picked) by POWER charges up to the item's maximum; otherwise "CANNOT BE RECHARGED" | none |
| Astral Travel does nothing | **works by chance** `[?]` | coded in the exe: succeeds if a 1..POWER roll beats a 1..5 roll, then moves the party to a fixed spot (map 0x86, cell 0xB1 `[?]`); otherwise "nothing happens" | none |
| Trickery never procs | **by design** `[?]` | no code reads the Trickery skill by number; it can only come in through an item's skill field (the forum answer: Trickery toys bought from two vendors) | none |

Found on the way (same class as Suffocate, fixed by the same option): Detect Invisible, Drain Cloud, Glory
Trumpet, Power Nimbus (also a 2018 report: "does not seem to do anything"), Cosmic Gate and Holy Word (message
only), see below. s28: Revealer Mist, Shrill Sound, Magic Drain and Life Drain (below). Levitation
(`PERSIST(LEVITATION,…)`, no such effect: the spell does nothing) is left alone: no spell group (classes, monsters),
spellbook or item (RPGITEMS spell bytes +0x5B..+0x5F) gives spell 61, and SPELLTXT has "<No Description>" for it;
the Carpet Of Levitation casts Feather Fall (163). The only matching effect would be FEATHERFALL (4).

## Spell scripts (data pack)

Every spell's effect is a small text script in the data pack, type `SPL`, entry `NNN.SPL` where NNN is the spell
id (the index in MASTER.TXT `@SPELLS`). Line one is the spell's name in quotes; then statements such as
`EFFECTED = …`, `IFTHEN(…)` / `ELSEIF(0)` / `ENDIF(0)`, `EXIT = condition`, `ADDCND(target, condition, amount)`,
`CLEARCND(target, condition)`, `PERSIST(effect, duration)`, `SETTEXT(slot, text number, target, value)` (texts
from `@SPELLTEXT`; 001 = "NO EFFECT!"). Read with `tools/re/rsf.py` (`Pack.entry`); the scripts stay out of the
repo. Spell ids of the reports: Charm 18, Dread 39, Recharge 88, Suffocate 106, MindFlay 127, Stinking Bile 155,
Time Stop 169, Astral Travel 175, Firebreath 213, !!BERSERK!! 211.

**Interpreter.** Keyword table at 0x689AC8, 10 bytes an entry until a null name: name pointer, kind byte (0x46
function, 0x47 constant, 0x69 pointer to a variable), handler or variable address, then a byte (a function's
argument count, a constant's value). Constants: CASTER 0, CASTEE 1, conditions HITPOINTS 1 … FIZZLEFIELD 30
(the `@CONDITIONS` order), attributes IQ 1 … DESTINY 11, persistent effects DIRECTION 0 … MAGICMOTH 21 (TIMESTOP
17). Variables: POWER 0x6C3DC4, SPELLSKILL 0x6C3DC8, EFFECTED 0x6C3DCC, DIMINISH 0x6C3DE0, EXIT 0x6C3DF4.
Script variables: 20 slots of 0x18 bytes at 0x6C3B78, cleared at the start of each run (0x5158B0).
- 0x516DC0 runs a script: splits it at `\n \r : ;` with `strtok`, skips `REM` and quoted lines (0x516AA0) and
  lines in a false IF branch (0x516C00), evaluates each line with 0x5169D0, and **returns -1 at the first line
  with an error**; it stops early too once EXIT is non-zero (EXIT only stops when its expression is true).
- 0x5169D0 sets a `setjmp` (0x6C3D80); every parse error stores a code in 0x6C3B48 and `longjmp`s back.
  Codes seen: 4 unknown name (variable lookup 0x515900 finds neither a script variable nor a keyword), 7 wrong
  argument count (operand parser 0x5165D0, called by the expression parser 0x516090: a call collects up to four
  arguments, the count must equal the table's: compare at 0x516806, handler call at 0x516888), 8/2 bracket errors, 9 empty line (tolerated by the runner). The only reporter, 0x517060
  ("ERROR: %s - %s LINE…" to grimoire.log), is called by 0x5170B0 (runs every script), which nothing calls: in
  play a broken script fails silently.
- Handlers get the evaluated arguments; a target argument is an index into two 0x3EB-byte combatant copies at
  0x6C3E9F (0 = caster) and 0x6C428A (1 = target), filled by 0x516FC0 and copied back by 0x517010.
  CLEARCND (0x5153A0) calls the combatant's 0x5F00C0(condition): it zeroes the condition's two words (+0x40 and +0x49 in
  its 0xB-byte slot) and, for HITPOINTS, clears flag bit 0 of +0x18 `[?]` exactly what that bit is; it is the
  same call every kill spell makes. ATTRIBUTE (0x5153F0) is 0x5F0280(attribute). PERSIST (0x515280) adds
  to a per-run array at 0x6C3DF9 (see Time Stop).

**Broken lines.** (Lines that run but do the wrong thing, fixed in s36: spell-scripts.md, "Script bugs".) A scan of all 256 scripts against the keyword table (argument counts; names neither keywords
nor assigned in the script) finds:
- SUFFOCATE: `CLEARCND(HITPOINTS)`: one argument for two (error 7). Every other kill spell writes
  `CLEARCND(CASTEE,HITPOINTS)`. The script first sets "NO EFFECT!", leaves early for golems, undead, astral,
  infernal, noncorporeal, robots, Vamphyrs, vampires and elementals, and would then kill and say "IS
  ASPHYXIATED!". No save in the script, but the cast's save gate applies first: SPELLDAT 106 has save type 11
  (Air) and bonus 75 + 100, so the target saves unless 1..(Air resistance + 175) < power × 30 × skill / 100
  (power 7 at skill 100: 210). It never gets past the CLEARCND line.
- DETECT INVISIBLE: `INVISIBLE` (error 4; the condition is INVISIBILITY): nothing happens. Its target kind 4 checked
  on the rig (s42, fixed script, monsters casting it at power 7): it reached all eight party members (`EFFECTED
  = 100`), several from Invisibility 50 to 0.
- DRAIN CLOUD: the drain goes into `VDMG`, the next lines read `VMG` (error 4): no drain, no message, the kill of
  water creatures after it never runs.
- GLORY TRUMPET, POWER NIMBUS, CRYPT CLARION, COMET OF DOOM, MAGIC DRINK: `ADDCND(CASTEE,MORALE,…)` (error 4:
  MORALE is no keyword). Whether morale is meant to be condition 2, SPIRIT, `[?]`: Power Nimbus's description
  (SPELLTXT.TXT) says it restores "hitpoints, vitality and morale", and its lines name HITPOINTS, VITALITY,
  MORALE, MAGIC (conditions 1, 3, ?, 4). Traced s27: MORALE is SPIRIT (condition 2). Spell 184 (MIRACLE)
  writes `ADDCND(CASTEE,SPIRIT,CURE)` and its description says it "renews the morale and courage of the entire
  party"; BLESS writes `SPIRIT,INCREASE` (as Glory Trumpet and Magic Drink write `MORALE,INCREASE`), FAMINE
  `SPIRIT,-HUNGER` (as Crypt Clarion and Comet of Doom write `MORALE,-DOOM`). User s27: MORALE becomes SPIRIT,
  fixed outright (v1.8.0 makes the lines remarks). Glory Trumpet loses its fear cure after that line, Power
  Nimbus its magic restore; the other three end there anyway.
- COSMIC GATE, HOLY WORD: the closing `SETTEXT(TXTDEAD,(029),CASTEE,DAMAGE)` reads DAMAGE, never set (error 4):
  the kill happens, the "BANISHED!" message doesn't.
- LEVITATION (`PERSIST(LEVITATION,…)`): unreachable, not fixed (above).
- REVEALER MIST (s28): `RESULT = ADDCND(CASTEE,INVISIBLE,DECREASE)`. It is a monster spell: SPELLGRP rows 81, 94,
  131 and 166 list it in category 13 next to Detect Invisible (32) and True Seeing (115), i.e. as the monsters'
  answer to the party's Invisibility, Shadow Phase, Blur and Phantasmal Cloak (s42: rows are spell ids there), and
  row 182 (the Psychopomp) in category 7. The name and the variable
  (`DECREASE`) say it takes invisibility away; corrected to `ADDCND(CASTEE,INVISIBILITY,-DECREASE)` as Detect
  Invisible has it (user s27: fix if the intent is clear). s40: the script never runs at all: SPELLDAT 90 has
  target kind 6 (special), and the special-spell handler 0x5C10E0 has no case for 90, so a cast ends in its
  default "NOTHING HAPPENS" (as Summon Elemental did, docs/re/spell-scripts.md). **Fixed (s42)** in
  `spell_scripts`: 0x5B3290 gives kind 4 for spell 90 where the data has 6 (why 4: docs/re/spell-scripts.md,
  "Target kinds"). The script is a cloud (`CLOUD(POWER,50,0,0)`) and, alone among the cloud scripts, sets no
  `EFFECTED`, so each run reaches one target (which one `[?]`: the rig saw different members; no save,
  SPELLDAT +1 is 0); `DECREASE` = max(POWER × SLICE × SPELLSKILL / 100 × DIMINISH / 100, 1). **Fixed (s43,
  user: the whole party)**: `spell_scripts` puts `EFFECTED = 100` before its `CLOUD` line, as Detect Invisible,
  Destroyer Vortex and Earthquake have it. Rig s43 (six worms forced to cast it at power 7, party Invisibility
  41): all eight members at 0 after the round; the next round, monsters no longer forced and the party at 50,
  the round-end recasts of the six mists (`DECREASE` 9) took all eight to 0. Rig s42 (monsters forced to cast it, party Invisibility 50): fix off, the cast is paid and
  nothing else happens (no script run, every member only loses the 5 the round's ticks take); fixed, the script
  runs ("REVEALER MIST" in the loader log): a round of power-7 casts, `DECREASE` 19, Robin Hood 50 → 26 and
  Agatha 50 → 7 while the other six end at 45; the next round (power-1 casts), four members at 34..41 and four at
  45, the last run's `DECREASE` 9 = 19 at DIMINISH 50, the mist's recast on the whole side at the round end.
- SHRILL SOUND (s28, bracket scan): the last `IFTHEN(ISSUBTYPE(CASTEE,CRYSTAL) & NOT(SAVEVS(CASTEE,SONIC,FULLSAVE))`
  lacks its closing bracket: error 2 in the operand parser 0x5165D0 (a bracketed part not closed), so crystal
  creatures are never shattered. Lines with one bracket too many (Life Drain, Death Gaze, Earthquake, Finger of
  Death, Death Cloud, Blight, Death Wish) are harmless: 0x5169D0 evaluates one expression and never checks for
  text after it.
- MAGIC DRAIN (s28, player report N9): `ADDMAXCND(CASTER,MAGIC,POWER)` (handler 0x515340 → 0x5F2280: the slot's
  maximum +0x44 += power, below 999) runs on every cast, hit, save or not, so the caster's maximum spell points
  grow for good. The description (SPELLTXT) only says the drained magic "feeds directly back into spellcaster";
  `ADDCND` (0x515310 → 0x5F17E0) clamps the current value to the slot's +0x42..+0x44, so the drained points
  alone refill up to the maximum. User s27: a bug. LIFE DRAIN has `ADDMAXCND(CASTER,HITPOINTS,POWER)` after a
  successful drain; user s28: same fix.

**Fix (`spell_scripts`, on).** A hook on 0x516DC0 (prologue `55 8B EC 83 EC 20`) looks at the script's title
line; for the scripts above it runs a corrected copy: the `CLEARCND` gets its target, INVISIBLE becomes
INVISIBILITY, `VMG` becomes `VDMG`, MORALE becomes SPIRIT (s28; v1.8.0 made those lines remarks), the BANISHED
messages show 0, and the s28 lines above. Lines are matched whole; any other script or line runs as stored.
Checked offline: the corrected scripts pass the same scan (only Levitation is left), each fix matches exactly one
line of the pack.

## Casting path (where saves happen)

- Combat actions (0x5CEAA0, by order type +0x399): 3 Cast → 0x5B97D0; 5 "Breath" (racial power, Berserk) →
  0x5B9AA0; 4 → 0x5B9DC0 (spell from +0x3CD, skill = attribute 7 Agility, costs vitality `[?]` which order).
- 0x5B97D0 (Cast): spell +0x3CD/+0x3D1 (id, power), skill = the class's casting skill (0x552750 → 0x5F0020);
  then 0x5BA4D0(caster, spell, power, skill, 4, skill index, 1): fizzle check 0x5BA190 (a fizzle may train the
  casting skill), then 0x5BB090.
- 0x5BB090 applies the spell: party-wide spells run the script once (0x5BCA60) and add its PERSIST values to the
  caster's side (0x5BDCC0); targeted spells test each target with 0x5BB750 and run the script per target
  through 0x5BBCD0 (0x516F20 sets POWER, SPELLSKILL, DIMINISH; EFFECTED starts at 1).
- **Save gate 0x5BB750(target, caster, spell, &power, skill):** save type = SPELLDAT byte +1 (0x5C3690; 0 = no
  save; types are the `@RESISTANCES` list: 5 Mental, 6 Mesmeric, 11 Air, …), attack = power × 30 × skill / 100,
  bonus = 0x60D440(spell): 25, 50, … 150 for each of bits 24..29 of SPELLDAT dword +0xC set, plus the target
  side's Sonic Barrier (8) or Mirror Mirage (13) time for type 4 / others. The target saves (message "[tgt]
  SAVES VS [des]", 0x5BC020 code 1) when 0x5F0F10(type, attack, bonus) says so: attack < 1 → saved; resistance
  ≥ 240 → saved; else saved unless 1..(resistance + bonus) < attack. Resistance 0x5F0DC0: base + modifiers,
  plus resistance × Meditation skill % for Sonic/Mental/Mesmeric, × Astral Vision % for Luma, × Mephistics %
  for Toxin. Then magic screens, deflection and the like (codes 2–6). SPELLDAT.DBS is 256 × 16 bytes.
- The script itself may roll again (`SAVEVS`, `RESIST`, `IQ<20` tests).

## Racial powers (Mind Flay, Charm, Stinking Bile)

- The race table is SPELLGRP.DBS group 0 (0x50-byte groups: 16 spell ids, 16 kinds at +0x10, 16 bytes at
  +0x20, power minimum at +0x30, maximum at +0x40; the code's resource type 0xD entry 7), indexed by race − 1:
  Human !!BERSERK!! (not given: see below), Saurian Stinking Bile (power 1..4), Drake Firebreath (1..7), Leonar
  Dread (1..3), Aeorb MindFlay (1..7), Vamphyr Charm (1..3).
- Character creation (0x4EB450 area): races above 5 get their entry through 0x4EB390: spell → +0x3ED, the
  **power minimum** → +0x3EF, the +0x20 byte → +0x3EE, and skill slot 0 (flags +0x20C) marked known; 0x552450 →
  0x551B60(0) gives skill 0 a start value of 4..24 (random, scaled by 0x550D10 of race and class). NPCs that
  join get the same from their group (0x5E52F0). Nothing found raises +0x3EF later; skill 0 is not on the skill
  sheet (`@SKILLS` starts at 1) and never trains (s28, "Racial power fix").
- The USE POWER handler (0x593550) sets order type 5 with that spell and power (or Berserk for a Berserker).
  0x5B9AA0 casts it with skill = 0x5F0020(0) (skill slot 0) through 0x5BA4D0 (vitality cost type 3).
- So the attack is 1 × 30 × (4..24) / 100 = **1..7**, against 1..(resistance + bonus):
  - Mind Flay: Mental, bonus 25: at most 7 in 25 (28 %) even on a target with no mental resistance, less with
    any. The script then also says NO EFFECT for targets with IQ < 20 and lets resistance cut half of the damage.
    Cast as a spell (Sage and others) the same spell works much better: power up to 7 and the real casting skill
    give attacks up to 210.
  - Charm (Vamphyr): Mesmeric, bonus 50: at most 7 in 50 (14 %).
  - Stinking Bile (Saurian): Air, bonus 0: lands when the roll 1..resistance is below 1..7, i.e. mostly on
    targets with almost no Air resistance.
  - Dread (Leonar roar): Mental, bonus 25: as Mind Flay. Firebreath (Drake) has no save type, so it always lands:
    this is why the Drake's breath works and the others "never" do.
- Two readings: (a) a slip: 0x4EB390 reads the power at group +0x2F + race (the minimum row, 0x30 + race − 1)
  where NPCs (0x5E52F0, copying the group through 0x5B9740) take +0x40 (the maximum) and monsters roll
  between the two (0x569DE0); one row off would give an Aeorb power 7, a Vamphyr 3, a Saurian 4, and attacks
  of 8..50; (b) by design: weak powers that cost little. The skill side (a racial skill that never trains) keeps them weak
  either way. User s27: a bug; fixed s28 ("Racial power fix").

## Time Stop

- Script: `PERSIST(TIMESTOP, POWER*3)`. As a party-wide spell its value lands in the caster side's effect table
  (0x5BDCC0: per side a pointer at game +0x20A + side × 4 to 22 × 8-byte entries; 0x5BD9E0(effect, side)
  reads the time).
- Round loop 0x5CCDF0: before a combatant acts, if the *other* side's Time Stop is running (0x5BD9E0(0x11,
  0x5B31A0(side)), 0x5B31A0 = the other side), it skips its turn and takes 1 off that Time Stop (0x5BDB40).
  0x5A0A80 (per-tick condition upkeep `[?]`) also skips party members while the party's Time Stop runs.
- Every attack step calls 0x5A0E20 (with +0x2E5 set; call at 0x5CD22C, once per swing, so a character with
  three attacks takes three), which runs 0x59B160: icons, then 0x5BDBB0 takes 1 off **every** effect of both
  sides. The round's end (0x5C5FB0 → 0x5A0E20 at 0x5C6155, the "round start" of the s26 notes) does the same
  once a round, the cast itself takes one at once (0x5BB090 → 0x59B160), and so do combat start and end
  (0x5C4FF0). Clicks on the orders screen set +0x2E5 too (the action icon, its right-click list: 0x597840),
  but no tick was seen there on the rig (`game`, s29: the value stayed 2 while Galen got a new order). Outside
  combat the main loop 0x5A4140 ticks it for each move or turn. In combat
  it is not wall-clock time, so fast-combat doesn't shorten it. The combat object (this of 0x5BDBB0, 0x5C5FB0)
  is pointed to by the global 0x6C36B8.
- So Time Stop works, but at POWER × 3 = 3..21 ticks, with the caster's own action, each party member's action
  and each skipped monster turn all counting, it lasts a few turns: at power 1, one. The icon showing and
  monsters still attacking fits that. User s27: an option, off by default (below).

**Option `time_stop` (game-fixes, s29; `"party_actions"` dropped s30, user: in the rig fight below it lasted no
longer than the game's own):** `"game"` (default, no hook), `"rounds"`. A stub
before 0x5BDBB0 adds 1 back to entry 17 of a side when the tick must not count; call-through stubs mark the
combat loop (its two calls at 0x5C57B8, 0x5C622B), the attack step (0x5CD22C, with the actor's side from the
combatant at [ebp−0x14] of 0x5CCDF0, +0x18 bit 3) and the round's end (0x5C6155); the skip's 0x5BDB40 call
(0x5CCF6D) takes nothing off. Inside the combat loop entry 17 ticks only at an allowed site (everything else,
the cast's own tick, orders-screen clicks, is held): `rounds` at the round's end only (the s29
`party_actions` counted the attack steps of the table's own side). Outside combat, and every other effect, tick as before.
The rules look only at (table side, actor side), so a monster's Time Stop (side 1) gets the same treatment `[?]`
whether any monster casts Time Stop (not looked for in the spell groups; not seen).

**Rig (s29,** Quick Start, Galen's power slot planted with Time Stop (169) at power 5, vitality raised to 250
(the cost per power is above 20), USE POWER in round 1, then FIGHT; counts from the loader log**):**
- `game` and `rounds` counts come from a rig-only build that logs every tick (in `game` it installs the hooks
  but changes nothing); `party_actions` (s29 only, since dropped) from the v1.10.0 build.
- `game` ( 3 worms, 8 party members): 15 at the cast, the
  cast's own tick 15 → 14, 8 party steps 14 → 6, **3 worm turns skipped** 6 → 3, round end 3 → 2; round 2's
  first two party steps ended it, no more skips. 3 enemy turns skipped in all.
- `party_actions` (worms and bugs, 6 monsters): 15 after the cast (no cast tick), 6 party steps 15 → 9, **6
  monster turns skipped** without a tick, no round-end tick (the party had counted steps); round 2: 9 party
  steps 9 → 0 before the monsters' turns, so none skipped there. 6 skipped in all (every monster turn of
  round 1).
- `rounds` (power 2 → 6; 3 worms): no cast or step ticks; the one worm left to act was skipped, the round's end
  took 6 → 5, then the fight was over; the rest ticked down while walking (5 → 0 outside combat: the combat
  marks were cleared). Symmetry: in the next fight a Time Stop of 3 was planted in the **monsters'** table
  (side 1): the party's turns were skipped in three rounds (8, 7 and 6 skips) and only the round ends counted
  (3 → 2 → 1 → 0); the worms acted throughout.

## Recharge, Astral Travel

Both scripts hold only their title; the work is done by 0x5C10E0 (special spells by id). It is reached: 0x5BB090
 calls it when the target block's +0x10 is set, which 0x5BA900 does for target type 6 (SPELLDAT byte +9), the
 type of both spells:
- Recharge (88) → 0x5BEBC0(power): the item on the pointer (game object +0x28), or one picked through
  0x56C7C0 `[?]`; it must be identified and its definition must allow it (word +0 bits 0, 5, 14 clear, byte +9
  zero); charges += max(power, 1), capped at definition byte +0x66; message "GETS [num] CHARGES" (`@GENERAL` 153) or
  "CANNOT BE RECHARGED" (152). The forum complaint "doesn't let me pick an item" fits: it
  takes the held item. Not a bug as far as traced.
- Astral Travel (175) → 0x5BFE00(power): if 1..power > 1..5 the party is moved (0x5796C0(0x86, 0xB1, 1,
  facing)), else "NOTHING HAPPENS" (`@GENERAL` 8). Where 0x86/0xB1 lands `[?]` (not checked in game).

## Trickery

Skill 48. No call reads skill 0x30 by number (all constant skill reads were listed); it can only be used
through a value taken from data, such as an item's skill field. The 2026-11 forum reply says Trickery is used by
certain toys sold by two vendors. By design as far as traced; which items carry it `[?]`.

## Rig check (s26)

Quick Start party, a random fight (hummingbirds, Briarpatch Woods), game-fixes with `spell_scripts` on.
- Quick Start's Galen is an Aeorb: in memory race 11, racial spell 127 (MindFlay), power **1**, skill slot 0 =
  **5** (flags 2); King Kull (Drake: Firebreath, power 1) and Robin Hood (Leonar: Dread, power 1) the same, skill
  5. So Galen's attack is 1 × 30 × 5 / 100 = 1 and the save roll 1..(R + 25) is never below 1: **Mind Flay can't
  land at all** at the start (the roll is 1..n, 0x496450). In game (order "USE POWER", the yin-yang action):
  "GALEN GAZES!!" then "?HUMMINGBIRD? SAVES VS Mental / NO EFFECT!" for both targets; with skill set higher the
  power fizzled twice ("!!FIZZLE!!": fizzle if 1..skill < difficulty (SPELLDAT +10 low nibble) + power + Fizzle
  Field, 0x5BA190). USE POWER needs the vitality cost (0x5B4210) or the order isn't taken.
- The hook ran in game: scripts went through it (IRRITATION, SLEEP, MINDFLAY) with their normal results, no
  crash. The first Suffocate try (power 7) did nothing: not a target problem but the vitality cost (rig check 2).

## Rig check 2 (s26, `spell_scripts` off and on)

Same rig, Quick Start party, Galen's racial-power slot set in memory to the spell under test with skill slot 0 at
100 (cast with the "USE POWER" order; the earlier "no target" was the vitality cost, see below).
- **Why the first Suffocate test did nothing:** the cost of a cast is SPELLDAT byte +7 × power (0x5B4210):
  Suffocate 22 × 7 = 154, Galen's vitality 44. 0x5BA4D0 then prints the same "GALEN GAZES!!" text (0x1D, 4) as a
  successful cast and stops; no targets, no script. Power 2 (cost 44 or less) works.
- **Drain Cloud, `spell_scripts` on:** the loader log shows the corrected lines (`…-VDMG`) and the interpreter's
  state after the run (error code 0x6C3B48 = 0, variables at 0x6C3B78) holds DECREASE 28, VDMG 28, RESULT 0,
  TEXT 25 ("IS DRAINED [num] VITALITY!"): the script ran to its end. The cloud stays and works again at the end
  of the round ("DRAIN CLOUD 50%", "?FLOWER? SAVES VS Aqua").
- **Drain Cloud, off:** the same cast shows "GAZES" and nothing after, no cloud at the round's end; the loader
  log has no spell-script lines (hook not installed). The interpreter state of the off run was not read (the
  rig session ran out on an NPC meeting), so the off side rests on that silence plus the static trace.
- **Suffocate, on (power 2, skill 100):** log `spell script "SUFFOCATE" runs with CLEARCND(CASTEE,HITPOINTS)`
  (the count run of 0x5BB090 runs the script once before the per-target saves), then "?FLOWER? SAVES VS Air".
  So the fixed script now gets to the save; no kill seen (one cast at power 2; the flower fight ended before a
  second). A kill still wants a stronger cast.
- **REM:** 0x516DC0 calls 0x516AA0 on each line (call at 0x516E69, `je` at 0x516E73): it skips blanks, reads the
  first word and returns 1 for `REM` (or a line starting with a quote); the runner then goes to the next line
  without evaluating it.

## Racial power fix (s28)

**The racial skill never trains.** Skill slot 0 (bytes +0x209..+0x20B summed, clamped 0..200 by 0x5F0020; flags
+0x20C) is set once at creation. The learn routine 0x5F35E0(skill, reason) looks the reason up in the skill's
training entry (GPC.DBS, data type 0xD entry 1, 0x78 bytes a skill from +0x13A0: seven reason bytes, the points
are the matching index + 1; a threshold per class at +0x18): skill 0's entry is all zeros, so it never learns.
The cast (0x5BA4D0, for party members with a skill index) tries to learn on a fizzle (reason 0x1A, gate
0x5F1260(2, 1..250): attribute 2 against a roll of 1..250) and on a success (0x19, attribute 1 against 1..100);
for the casting skills (e.g. Alchemistry: 0x1A, 0x19 → 1 and 2 points; thresholds 6..14) that trains them, but only
on a fizzle: the success branch is never reached (s115; skills.md "A cast that works never trains").
Skill 0 is not on the skill sheet either. The stored power (+0x3EF) has five references in the exe: creation
(0x4EB3F8, the minimum row), NPCs joining (0x5E5EFB, the maximum), and the USE POWER handler's reads (0x59377C,
0x593814; 0x4EBE60 is a stack slot of the same offset).

**Fizzle (0x5BA190):** with difficulty d = SPELLDAT +10 low nibble (0 = never fizzles), the cast fizzles when
a roll of 1..skill is below d + power + Fizzle Field (caster condition 30). Mind Flay d = 1: at skill 5 power 7
always fizzles, power 1 one time in five; but the save gate's attack at power 1 is 30 × 5 / 100 = 1.

**Fix (game-fixes):**
- `racial_power` (on): a hook on the racial cast 0x5B9AA0 (thiscall, the character on the stack). For a party
  member (game object + i × 0x43C, i < 8) whose order (+0x3D9) is their race's power (SPELLGRP group 0, by race
  − 1) and whose order power (+0x3DD, copied from +0x3EF) is below the race's maximum, the power becomes the one
  with the best expected effect: (rolls that don't fizzle) × (chance to beat the save against a reference
  resistance of 25 + the spell's bonus, 0x60D440: 25 × (bit − 23) for bits 24..29 of SPELLDAT +0xC) × power,
  ties to the higher, from the stored power up to the maximum and what the vitality pays (SPELLDAT +7 ×
  power, checked at the cast in 0x5BA4D0). NPCs at the maximum and monsters are untouched. (User s28: "do both";
  the s27 decision was the maximum, changed after the fizzle finding.)
- `racial_skill_training` (on; user s28): a hook on 0x5F35E0 answers skill 0 itself: 1 point for a fizzle
  (0x1A), 2 for a success (0x19), a level every 8 points, up to 100 (the game's own gates decide whether a
  learn happens, and it never reports a success, so only fizzles count in play). The "improved" flag bit 0x80 is not set (what shows it, `[?]`; skill 0 has no name on the
  skill sheet).

**Rig (s28,** Quick Start, hummingbirds, USE POWER from Galen's right-click list**):** first build (always the
maximum): Mind Flay cast at power 6 (vitality 40) and 7 (44 → 2, 6 a level), and at 7 "GALEN GAZES!! !!FIZZLE!!"
(skill 5). Final build: `cast at power 4 (stored 1, race maximum 7, racial skill 5, vitality 40, …)`, vitality 40 →
16; with skill 0's points set to 7 and attributes 1 and 2 at 200 in memory, the cast's learn call raised the
skill to 6 (one point: the fizzle path). Magic Drain planted in Galen's power slot (power 2, skill 100, magic
10/17): "?HUMMINGBIRD? IS DRAINED 25 MAGIC! GALEN IS RECHARGED!", magic 17/17, maximum unchanged; the loader log
shows the remark line. Not run in game: the MORALE → SPIRIT, Life Drain and Shrill Sound lines (Revealer Mist: s42, above)
(each matches exactly one line of the pack and names only keywords or the script's own variables). Character
fields used: race +0x2A, class +0x2C, attributes +0x195 + 4 × n, conditions +0x40 + 0xB × n (current, minimum
+2, maximum +4).
