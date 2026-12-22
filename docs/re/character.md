# Character values: attributes, review fields, training, level-up (s34)

What the exe does with each attribute and with the review screen's fields, traced statically in Grimoire.exe 3.0.0.0
(current Steam build). Where the exe and the shipped texts (`@ATTDESC`) disagree, the exe wins. Data-pack values
(GPC.DBS, METABOL.DBS, CONDMODS.DBS) are described by layout with a few examples; the mod reads them at run time.
Combat details (to-hit, damage, armour, saves, conditions) are in [combat.md](combat.md); skill-by-skill effects in
[skills.md](skills.md). Nothing here was checked on the rig, except the condition modifier bug and old age (s36).

## Helpers and conventions

- Character record: [0x6C34B0] + i × 0x43C (party i < 8). All routines below are `thiscall` on a record unless noted.
- 0x419830(lo, hi, v) clamp; 0x41DD50(a, b) = a·b/100; 0x4AF4A0(a, b) = a·100/b; 0x4B4AB0 min; 0x4F0860 max
  (all cdecl). 0x496450(n) = random 1..n (0 if n < 1; **thiscall, ECX ignored, `ret 4`**, not cdecl: s38, calling it as
  cdecl crashed the game; the others on this line not rechecked `[?]`); 0x4FDFA0 = random 1..100; 0x49A260(a, n) = a + random 0..n−1;
  0x569CD0(n, s) = n d s; 0x569C80(a, b) = random a..b.
- **Attribute check 0x5F1260(attr, threshold, bonus)** (`ret 0xC`): passes when random 1..(current attr + bonus)
  ≥ threshold; threshold < 1 always passes. With threshold = random 1..N this is roughly (attr + 1)/(2N) for attr ≤ N.
- Data pack: 0x553F10() = GPC.DBS (DBS entry 1), 0x4970C0() = CONDMODS.DBS (entry 0), 0x497100() = METABOL.DBS
  (entry 5); text groups by code number: 7 races, 0xE spells, 0x10 classes, 0x12 condition names, 0x1F patrons,
  0x21 sex, 0x22 level ordinals, 1 = `@GENERAL`, 0x20 = `@GUI` (numbers as pushed at call sites; they are not the
  file's group order).

## Attribute storage

Attributes 1..11 = INT WIS WIL STR CON SPE AGI FEL DEV MET DES (`@ATTRIBUTES` order). Attribute n is 4 bytes at
**+0x195 + 4n**:

| byte | meaning | written by |
|---|---|---|
| +0 | base, 10..100 (unsigned) | creation, level-up, BONUS points, aging, death/raise, DES saves |
| +1 | percent modifier (signed, 0 = none) | spells/effects; 0x5F3080 moves it 10 toward 100 per call `[?]` caller |
| +2 | percent modifier from conditions (0 = none) | 0x5F14F0 (see the bug below) |
| +3 | additive bonus (signed −127..127) | worn items (0x5F3B40: item def +0x10 = attribute, short +0x11 = amount) |

**Current value 0x5F0280(attr, 0)** (`ret 8`; the mod should call this): v = base; v += additive; if pct1 ≠ 0:
v = v·pct1/100; if pct2 ≠ 0: v = v·pct2/100; flag +0x18 bit 11 set: INT, WIS, FEL, DEV halved and STR, CON, SPE, AGI
doubled; bit 12 set: everything halved; clamp 0..200. (With a non-null second argument whose bit 12 is set and craft
4 known, DEV is doubled first; no caller passes one `[?]`.) Who sets bits 11/12 `[?]` (Berserk-like states).

Setters (thiscall, `ret 8`, clamp the base to 10..100): 0x5F09E0(attr, pct) +pct %, 0x5F0A60(attr, pct) −pct %,
0x5F0AE0(attr, n) +n, 0x5F0B50(attr, n) −n.

The **review screen shows the base** (+0) plus points being assigned, not the current value (0x4F6A30 rows 0x16..0x20).

### Bug: condition modifiers land on the wrong attributes (0x5F14F0)

0x5F14F0 (run whenever a condition value changes, 0x5F17E0; also from 0x5F00C0 and 0x5F2370) is meant to apply each
active condition's CONDMODS row (0x65 bytes per condition: shorts at +0..+0x14 = percent for attributes 1..11,
+0x16..+0x34 = percent for resistances 1..16) to the character, keeping per attribute / resistance the smallest
non-zero percent of all active conditions. It clears +0x197 + 4n (n = 0..11) and +0x1C8 + 4n (n = 0..16), then
loops over the row's entries, but both the old-value read and the store index with the condition number
**[ebp−0x20]** instead of the attribute **[ebp−0x24]** or resistance **[ebp−0x28]** loop counter (loads at
0x5F160F and 0x5F1634 for +0x197, 0x5F167F and 0x5F16A4 for +0x1C8; stores at 0x5F163D and 0x5F16AD). Effects
with the shipped CONDMODS, **confirmed on the rig (s36)** by writing condition values into Quick Start records and
letting a step pass:

- Encumbrance (5) should halve SPE and AGI; it halves **CON** (rig: CON pct 50, SPE/AGI untouched). Unconscious (7)
  and Sleep (8) should cut SPE/AGI to 1 %; they cut **AGI** and **FEL** to 1 %. Fear (10): **MET** ×50 % (rig).
  Confusion (11): **DES** ×50 %. Conditions 6 and 9 have no attribute row.
- Conditions 12..28 write past the attributes into the resistances' magic part (+0x1C7 + 4 × (cond − 12)), e.g.
  Berserk (13) gives System +75 (rig; that byte decays 10 % per 0x5F3080 pass), Irritation (12) resistance slot 0
  +80 (rig). 0x5F3080 decays slots 1..16 only, so slot 0's value stays for good.
- The resistance loop puts condition n's percent on **resistance n** (cond 5..16; rig: Berserk → Earth ×50 %,
  Fear → Cold ×75 %) and, for conditions 17..30, on the **skill flag bytes** +0x20C + 4 × (cond − 17) (skill slots
  0..13). The flag byte is: bits 0–1 known state, bits 2–6 training points (0..30, the learn routine 0x5F35E0),
  bit 7 "improved, not yet announced" (set on a level gain, cleared when the message shows, 0x578AD4). The bug
  keeps an existing smaller non-zero byte, else writes the percent: an unknown skill (byte 0) gets the percent,
  which is "known" when its low bits are set (Disease → Ancient History 0x32, Paralysis → Archery 0x19; rig:
  Zoltan's became 0x32, 0x14 (Insane → Ninjitsu, unknown) and 0x19); a known skill whose byte is ≥ the percent
  (enough training points, or bit 7 pending) gets the percent: known bits from it (Charm → Alchemistry 0x28 and
  Insane → Ninjitsu 0x14: unknown; Poison → racial skill 0x50: unknown) and its training points reset. Never
  cleared afterwards.

game-fixes `condition_modifiers` (s36) re-points the four loads at the right counter; rig: Encumbrance + Fear +
Berserk give INT 75, WIL/STR/SPE/AGI 50 %, Mental 50 %, Mesmeric 75 %, no magic parts, skill bytes untouched. Both
readers (0x5F0280, 0x5F0DC0) read the bytes unsigned (`movzx`), so 150 % (Berserk STR/SPE) and 200 % work. Old saves:
the percent bytes are rebuilt at the next condition change; stray magic parts 1..16 decay away; slot 0's and the
changed skill flag bytes stay (a damaged flag byte can't be told from a real one).

## Attributes: every use found

Sites are calls of 0x5F0280 / 0x5F1260 and direct reads of +0x195 + 4n (38 + 26 sites, all read). "char" is the
record in ECX at the call. Formulas in combat code are summarised; details in combat.md.

### INT (1)
- **Learning from success**: after a success the code often runs an INT check before the skill-learn call: casting
  (0x5BA4D0: INT vs 1..100), climbing (0x495460: INT vs 1..50). See "Skill training".
- **Mental skill points** at level-up: if current INT ≥ 25, the Mental pool gets +INT/10 (0x552EE0).
- Lock screen: Inspection + INT/4 is passed to the lock routine (0x591FA0 → 0x574A80/0x5754C0) `[?]` its use there.
- Level-up attribute gains: INT is in group 3 with WIS and DEV (below).
- Monsters' INT steers their target choice (0x5D2A90: INT checks vs 1..20/40/60/75 add terms to a target score) and
  morale (0x5C8A00); not the party's.
- `@ATTDESC`: "assists inspecting locks" true (INT/4); "susceptibility to illusions", "assist sages" not found in the
  exe `[?]` (could be scripts: GameScript tests attributes by index, 0x4D5240 / 0x4D53F0 / 0x5153F0).

### WIS (2)
- **Learning from failure**: WIS check vs 1..250 before the learn call on a fizzle (0x5BA4D0), a failed climb
  (0x495460), a miss in combat (0x5D0D9D), a failed robbery (0x593126). Chance ≈ (WIS+1)/500.
- Level-up group 3. "Susceptibility to fear and suggestion": no WIS use found in the exe; fear-type saves use
  resistances (combat.md) `[?]`.

### WIL (3)
- **Breaking control**: a Beholden character each round: WIL check, random 1..own WIL ≥ controller's WIL + 1..100
  (0x5C4670; ECX of the WIL read is the controller). A Beholden target that is hit: freed when its WIL < random
  1..Beholden value (0x5D0F84) `[?]` intent (low WIL frees more often). A controller holds its victim with
  0x5DAA50: controller's WIL as the attack in a save of type 5.
- **Spells**: Invisible Stalker (spell 146, 0x5BE5B0): WIL check vs power × 14 to summon; Raise Dead (187,
  0x5BF290): WIL check vs the body item's byte +0x1A with bonus power × 14; 0x5C9470 (monster flight logic) `[?]`.
- Level-up group 2 (with FEL, CON).

### STR (4)
- **Effective strength 0x5F0BC0()** (`ret 0`, thiscall) = clamp(10, 200, STR × current Vitality / 100), 0 if either
  is 0. Used for weapon force in combat (0x5CF0F0: eff. STR + 1..weapon skill + …) and **forcing doors** (0x573ED0:
  up to two chosen characters, 3 tries, success when the sum of random 1..eff. STR of both > 2 × door strength; each
  try costs each of them max(10 % of current Vitality, 2), 0x5F22F0).
- **Max Load** = 1.5 × current STR lbs (0x5F33F0 = 150·STR/100). `@ATTDESC` gives carrying capacity to CON: wrong.
- Vitality gain at level-up uses STR base × 30 % (below).
- Females: base STR −25 % at creation (0x4EB892, 0x5F0A60(4, 25)); `@ATTDESC` says 20 %.
- Aging −10 % per year past old age (below).

### CON (5)
- **Vitality burn**: each Vitality tick period is lengthened by 12 % of current CON (0x5F28F0); higher CON = slower burn.
- **Collapse**: when Vitality reaches 0, CON check vs 1..100; fail → Sleep 26..50 (0x5F17E0 case 3). The code also
  tests "new value < 10 % of the slot value" (on a fall) against the value just stored (+0x40 + 0xB·3), which is
  never true for positive values. `[?]` intended operand: the maximum (+0x44) fits the "< 10 %" elsewhere (gate
  0x1A in 0x5F3EC0 uses 0x5F13F0(3) < 10, current × 100 / maximum); the old value would also fit. game-fixes
  fixes it outright with the maximum (s38, user decision s37: `movsx eax, word [edx+ecx+0x40]` → `+0x44` at
  0x5F1CEA): every Vitality fall below 10 % of the maximum makes the check.
- **Resistances grow**: after any successful save by a party member, CON check vs 50..249; pass → that resistance's
  base +1 if it is below the race cap (0x553200) and below 60 (0x5F0F10).
- Vitality gain at level-up: CON base × 80 %. Each raise from death: base CON −10 (min 10). Rest (0x5883A0 →
  0x5F68E0): CON below the race's byte +7 gains +1 base `[?]` (+7 is the SPE minimum slot by the level-up indexing).
- Not the carrying capacity (that is STR).

### SPE (6)
- **Attacks per round** (FIGHT orders only) = max(1, 2 × SPE/100): 1 below 100, 2 at 100..149, 3 at 150..199, 4 at
  200 (0x5F03F0 → +0x33 → +0x3A5 in 0x5D34E0). Other orders: 1.
- **Flurry**: +0x34 = max(1, 4·SPE/100) extra swings when random 1..100 < +0x35 (+ effect 0xE) or effects 0x13/0x14
  are on (0x5CCDF0); +0x35 = 80 % of min(class base + 2 × level, 100), class base 20 Templar, 25 Berserker, 50 Jester,
  20 Metalsmith/Pirate, 60 Assassin, else 10 (0x5F0440).
- **Initiative** (0x5D3620): order base (FIGHT 200, CAST 300, POWER 175, HIDE 300, USE 300, targeted cast 225; table
  0x68D010) − (SPE + random 1..SPE/2), at least 1; lower acts first `[?]` order direction.
- **Dodging**: defender's roll is random 1..max(SPE, AGI) when it can act (10 otherwise), against the attacker's roll
  (0x5CF0F0, see combat.md).
- Fleeing: no SPE use found in the retreat code `[?]` (RETREAT gate 0x5F13F0(5) ≤ 90, i.e. encumbrance).

### AGI (7)
- **To-hit**: attacker score = AGI + to-hit bonus (0x5F07B0, +0x3C..+0x3F, 0..40) + weapon skill (+ Accuracy for
  missiles, halved for kind 6 or Berserk) + … (0x5CF0F0); dodge as SPE above; aimed hit location 0x5F3280(AGI, skill):
  random 1..skill + random 1..AGI picks the location (game-fixes `hit_locations`: a party member struck gets a
  fixed spread instead, see combat.md step 9).
- **Shield**: an attack on someone guarded by another character's SHIELD order passes when the attacker's AGI check
  beats the guard's Shield skill; else it hits the guard. Guarding yourself adds AGI + Shield to defence.
- **Backstab**: random 1..defender AGI < random 1..Backstabbing → backstab (second roll: double damage).
- **Locks**: Lockpicking + AGI/4 (0x591FA0). **Climbing**: Climbing/10 + AGI/20 + 1..Climbing + 1..AGI vs 6 × the
  climb's difficulty (0x495460). **Robbery** uses AGI × factor (0x5E76A0, 0x5EAF70; skills.md).
- Hidden characters: a monster can target one only if the hider's AGI check (threshold AGI, bonus +0x3B1) fails
  (0x5C4AA0) `[?]` reading (higher AGI makes hiding fail more often).
- Bare-handed Ninjitsu and Berserk extra passes are gated by AGI vs 1..50 (0x5F0540).
- "Damage when falling": not found in the exe `[?]` (scripts).

### FEL (8)
- **Recruiting**: an NPC joins only if the speaker's FEL ≥ the NPC's value 0 (0x5E52F0); in talk, FEL below the NPC's
  value makes it refuse (0x5E3860).
- **Negotiation** (0x5E2280): score = Diplomacy + FEL; random 1..score is compared with the NPC's stats 3 and 0x10.
- Females +20 % FEL at creation. Level-up group 2. No FEL use found in price code (Barter is a skill) `[?]`.

### DEV (9)
- **Magic gain** at level-up: (6·DEV/100 + 1) d 6 (DEV base), scaled by level (below).
- **Terror**: party members failing a DEV check vs a monster group's value lose Spirit N d6 (N = group byte +0x52)
  and get Fear 6d6 (0x5CAF80) `[?]` the threshold's source.
- Shrines: a DEV ≥ 32 test (0x61CE5B, prayer/shrine code `[?]`). Tutoring of category-1 skills uses DEV (below).
- "Rate at which a character learns skills": not in the exe; training speed is the class table (below).

### MET (10)
- **No use in the exe's rules.** Tick periods come from METABOL.DBS by race and class (0x496F60), not from MET; no
  call passes attribute 10 and no other code reads +0x1BD (searched). MET only changes by BONUS points and aging,
  and scripts can test it `[?]`. `@ATTDESC`'s text is not implemented.

### DES (11)
- **Fatal blow**: when damage would take HP from > 0 to ≤ 0, with d = current DES + bonus (0x5F17E0 case 1): if
  random 1..100 < d the blow is cheated: base DES −1, then a second roll random 1..100 ≥ d leaves HP at 1, otherwise
  the hit is ignored entirely. Same save (DES −1) against becoming Petrified (21) or a Lycanthrope (24).
- Passed to the lock screen as a luck value (DES + effect 9) `[?]` its use.

## Review screen fields (0x4F6A30, row = `@REVIEW` id − 1)

| Field | Source | Notes |
|---|---|---|
| Level | +0x2E, text group 0x22 | ordinal ("First") |
| Life / Age | +0x2F " / " +0x28 | Life = times raised + 1 (+1 per raise, ≤ 240); Age +1 per game year (0x59AD70) |
| Days Dead | +0x30 " of 7" (dead only) | +1 per game day while dead, stops at 7; raising fails when > 6 |
| Experience | +0x404 | |
| Next Level | +0x408 | cumulative threshold, see Level-up |
| Title | 0x54FF90(level, class) | class title min(level, 8) from GPC.DBS (+0x5F0 + class × 0xDB + i × 0xD) |
| Patron | group 0x1F by class | text only |
| Hitpoints / Spirit / Vitality / Magic | conditions 1..4: current +0x40 / max +0x44 + 0xB × n | 0x5EFFF0(n) current, 0x5F1480(n) max |
| Special | racial spell +0x3ED (group 0xE), else N/A | |
| Max Load | 0x5F3430() " of " 0x5F33F0() " lbs" | load = +0x26 / 10, worn items only |
| Killed # | +0x40C | += kills of each battle (+0x3C9) |
| Killed % | +0x40C × 100 / party total ([0x6C34B0] + 0xA38D) | |
| Retainer | +0x3FA, N/A when 0 | set to 100 when an NPC joins; no other use found `[?]` |
| Prev Voc | +0x3FC bit (class − 1) | classes held before |
| Crafts | six boxes: icon if known, "?" if not | flags +0x18 bits 24..29 |
| attributes | base + points being assigned | |

Conditions slot (0xB bytes from +0x40 + 0xB·n): +0 current, +2 minimum, +4 maximum (shorts), +6 tick period,
+7 countdown, +9 second word (level). Change through **0x5F17E0(delta, cond, bonus)** (thiscall, `ret 0xC`; clamps
to min..max, runs DES saves, death, raise; returns 2 when DES saved).

**Max Load and encumbrance**: load = sum of item weight (def short +0x22) × quantity over the 11 equipment slots
(0x5F3B40 → +0x26, tenths of a pound). Over the limit, Encumbrance (cond 5) = (load − max)·100/max, clamped to the
slot; its level +0x80 = min(3, enc/25) (0x5F3510). Intended effect SPE/AGI ×50 % (CONDMODS), actual CON ×50 % (bug
above). RETREAT needs Encumbrance ≤ 90 % of its maximum (0x5F13F0, a percent; orders.md, s100). The tick decays it like other conditions until the next
equipment change recomputes it `[?]`.

**Regeneration (0x5F28F0, each clock step for every living, non-petrified character; clock: 6 × 10 steps an hour,
24 hours a day, 30 days a month, 12 months a year, 0x496920)**: each condition's countdown runs; when it reaches 0 it
reloads with the record's step delay (+6 of the slot; + 12 % CON for Vitality; ≤ 254), and the condition moves by
max(10 % of its current value, 2). The delay is stored once, at creation (0x496F60 from METABOL.DBS, see combat.md
"Step delay"; monsters 0x549BD0); METABOL is read nowhere else:
- Hitpoints and Magic **rise** (so regeneration is faster the fuller you are); Spirit rises only while the party
  stands on a detected safe haven (game byte +0xA39E, set by 0x585B80; s35, explore-screen.md) and is frozen
  otherwise, resting or not; Vitality **falls**, except while asleep or resting (flag bit 9) when it
  rises; while resting with the rest flag (bit 11 of the game's +0x4F1) the change is doubled `[?]` the exact flags.
- Other conditions wear off by the same step; Petrification and Lycanthropy never wear off, Disease and Curse only
  with the "cure" flag (bit 12) `[?]`.
- Worn items with def byte +0x67 bits 0..3 add +1 (bits 4..7: −1) to HP/Spirit/Vitality/Magic each step.
Magic's maximum also rises by the power of every spell cast (spells.md).

**Aging (0x59AD70, each new game year, clock bit 3)**: for each living party member (+0x18 bits 0 and 1) Age (word
+0x28) +1; once Age ≥ old age (+0x402) STR, CON, SPE, AGI and MET lose 10 % of their base every year. Old age is set
only at creation: 0x550ED0 (called once, by 0x4EB450) fills start age +0x3FE, a maximum +0x400 and old age +0x402
from a 15-row table on its stack (row 0: 20/100/90; races 1..14: Human 20/120/70, Drow 32/250/180, Barrower
40/600/500, Wolfin 10/80/60, Feyfolk 16/900/800, Saurian 8/70/50, Naga 13/1300/1200, Drake 50/2200/2000, Rhattu
4/50/40, Leonar 12/90/80, Aeorb 9/9900/9000, Durendil 20/12000/10000, Vamphyr 60/20000/16000, Giant 100/1000/900).
The row test is `race < 1 or race < 14 → row 0` (`jl` at 0x55113A where `jg` was meant; races above 14 would read
past the table): every race but Giant gets old age **90**, Giants 900 (rig s36: all eight Quick Start records hold
20/100/90). Start age and maximum are never read (creation rolls Age 18..24 itself, 0x4EB5E2). game-fixes
`old_age` (s36) makes it `jg` and refreshes party records still holding row 0 (race 1..13) through the fixed
routine before each aging pass; rig: a forced year end gave the eight their race's row and aged a Human set to 70
(STR 40 → 36), which the unfixed game leaves alone. Clock: [[0x6C36B8] + 0x4F5] → ints +4 year, +0xC month, +0x10
day, +0x14 hour, +0x18 tens of minutes, +0x1C minute 1..6. Days Dead: clock bit 2 (new day, 0x59ACD0).

## Character creation: the BONUS roll (s55, R12)

The only way into creation is main menu → LIBRARY (0x4E9A20, called once, from 0x4CC247) → CREATE (command 0x2F)
→ 0x4EB450 (its only caller), so every route into creation runs this one routine. Order: a Library slot
(0x4E9730 `[?]` exact role; −1 ends), race (0x4EC740), sex (0x4ECB10), **BONUS roll**, profession (0x4EC850), the
bonus split (0x4ED180: HITPOINTS / ATTRIBUTES / SKILL POINTS / DESTINY), spells, name, portrait.

- **The cap**: a loop of at most three rolls, counter [ebp−0x5FC] (`cmp …, 3; jl 0x4EB8B0` at 0x4EBA4C); the
  third roll is kept. Nothing else limits it (no cost, no stored counter): leaving creation and starting again
  gives three more.
- Each pass shows ROLL BONUS (0x4ECFA0, `@GUI` 17: 6D8 = 0x19, 8D6 = 0x1A, CANCEL = 0 ends creation; `[?]` s111 audit: the pick box returns -1 for CANCEL and Escape, which the loop rolls as 8D6, unchecked on a rig), rolls
  0x5529C0: 6d8 or 8d6 through 0x569CD0, then 0x5512F0(1, v) = v − v·min(0, 99)/100 = v (no difficulty or other
  factor), then the result box 0x4ECCF0(roll, n) (thiscall, `ret 8`): "BONUS POINTS = r (n/3)" (`@GUI` 19,
  "/" and "3" appended at 0x4ECDA3..0x4ECDC7) with ACCEPT (1), ROLL AGAIN (2; greyed when n = 3, `cmp
  [ebp+0xC], 3` at 0x4ECE62) and CANCEL (−1: back to the Library). So a re-roll is two clicks (ROLL AGAIN, then
  the dice again), and the CANCEL in the dice box drops the race and sex chosen.
- The roll then feeds 0x550940 (with the profession: its minimums are taken off, community R12 "split" posts) and
  the split box shows what is left ("BONUS REMAINING"). `@GUI` 18/27/28 (ROLL DESTINY, 6D8, 7D6) are not used by
  this routine `[?]` (no other use looked for).
- game-fixes `unlimited_bonus_rolls` (off: the cap is design, a matter of taste): the `jl` at 0x4EBA53 becomes
  `jmp` (no end but ACCEPT or CANCEL), the 0x4ECE62 compare is with 0 (ROLL AGAIN never greyed), the box reads
  "(n)" (`jmp short` over the "/3" at 0x4ECDA3), and hooks on 0x4ECFA0 / 0x4ECCF0 make ROLL AGAIN return the
  first roll's dice without the dice box (one click a roll; each new character chooses again). Rig s55 (scratch
  copy, option on): six rolls "(1)".."(6)" one click each, CANCEL back to the Library, a second character asked
  for its dice again, 8D6 four rolls then ACCEPT → profession (Warrior: BONUS REMAINING 19 from 29); option off:
  each ROLL AGAIN asked the dice again, the third read "(3/3)" with ROLL AGAIN greyed.

## Level-up (0x589C10 → 0x588920)

Experience: battle experience is split evenly over the living party members (0x576A30: total / count, at least 1,
0x5F6280). When +0x404 ≥ +0x408 the character levels (repeatedly if needed). Per level, with L the new level:

1. **Next Level** += step(L, class) (0x550600): GPC.DBS +0x2B88 + class × 0x20 holds 8 dwords; step = entry
   [min(L − 2, 7)], and above level 9 step × (1 + 5 % × (L − 9)). Example (data): Warrior 1000, 2250, 5062, …, 230624.
2. **HP / Vitality / Magic maxima** (0x551630; Spirit gets nothing), each scaled by 0x5512F0: gain − gain × min(L−1,
   99)/100, i.e. −1 % per level, capped at 999:
   HP = A d B from the class (GPC +0x66F/+0x670 + class × 0xDB; Warrior 5d6, Wizard 2d4);
   Vitality = STR base × 30 % + CON base × 80 %; Magic = (6·DEV/100 + 1) d 6.
3. Attributes below the race minimum (GPC race record + 2 + i) are raised to it.
4. **Three automatic attribute raises** (0x5516D0): groups 1 = STR/SPE/AGI, 2 = FEL/CON/WIL, 3 = INT/WIS/DEV, with
   class thresholds t1..t3 (GPC +0x673..+0x675 + class × 0xDB). Roll 1..100; the **last** group k with roll ≤ t_k
   wins (so a group with t = 100 listed last always wins). Points: 1 if t_k is the smallest, 1..2 if in the middle,
   2..3 if the largest. One attribute of the group, not yet raised this level, is picked at random (+points, base ≤ 100).
   Examples (data): Warrior (100, 50, 20) → physical 50 %, group 2 30 %, group 3 20 %; Wizard (10, 40, 100) → always
   INT/WIS/DEV. MET and DES are never raised this way.
5. **BONUS points** for attributes: min(1d6, room), room = Σ(100 − base) over attributes 1..9 → +0x414.
6. **New skills**: unknown skills whose class unlock level (skill table +8 + class) is non-zero and ≤ L become known.
7. **Skill points**: total = 3d6 × race-for-class % (race record +0x3C + 2·class) scaled by level; each category gets
   max(1, total × t_k/100) (1 Martial, 2 Physical, 3 Mental, same t_k as step 4) if it has a skill below 100 → +0x418,
   +0x41A, +0x41C; Mental + INT/10 if INT ≥ 25.
8. **Crafts**: crafts 1..6 known from the class's level (table 0x68D3B0 + (class−1) × 7 + craft − 1; Drow and Durendil
   one level earlier) → flags +0x18 bits 24..29 ("GAINS NEW CRAFT ABILITIES"). E.g. Metalsmith crafts 1, 2 at level 1.
   Crafts 1..4 = FORGE, SHARPEN, POISON, ENCHANT (s74: the workshop button list 0x61F4C0 tests bits 24..27 for
   buttons 0..3, FORGE 0x61C440 tests bit 24 again); the MERGE button tests capability 0x1C, no craft bit. Bit 28
   (craft 5) is read only by the bench bonus 0x61C330 (its MERGE rows), the review screen and craft books; craft 6
   (bit 29) by the review screen and craft books only: no effect found `[?]`. Table by class:
   `tools/re/tables_wiki.py GAME crafts`.
9. **Spells**: from the class's first spell level (GPC +0x67A + class × 0xDB), circle = L − first + 1; picks =
   min(spells of the class's kind up to that circle not yet known, GPC +0x678) → +0x3F8 and the SCRIBE picker.

Points are spent on the review screen (0x4F2670): each skill point +1 to a known skill's base (≤ 100), each BONUS
point +1 to any attribute's base (≤ 100, MET and DES included).

**The four icons above the skill list** (GPCREVIEW +0xA5..+0xB1, numbers set by 0x4F34D0): the first (winged
figure) shows the **sum** of the three skill pools, then Martial (axe, +0x418), Physical (arm, +0x41A), Mental (crown,
+0x41C); the number is points left (rig s54: 14 = 1 + 2 + 11). BONUS (+0x414) has its own "BONUS = n" box under the
attributes. Unspent points stay in the record and can be spent on any later visit to the review screen (see
skills.md, "Skill points kept between level-ups"). Spending a point (0x4F3230 → 0x4117F0, buzz 0x2E when the pool is empty) redraws them. Whether
clicking them filters the list (GUI 11..14 "All/Martial/Physical/Mental Skills" exist) `[?]`.

**Six boxes after Crafts**: crafts 1..6; each shows the craft's icon (table 0x687BD8) when known, else icon 0x6C
("?") and is disabled (0x4F7340, 0x4F4800).

## Level-ups on demand (s104, PLAN 2.111; game-fixes `levelup_on_demand`)

- **Every route to a level-up** (retrore on `grim-spells` and the exe's disassembly): 0x588920 (thiscall: the
  screen, its +0x170 widget container; stack: the character; `ret 4`; one level) has one caller, the level check
  0x589C10 (thiscall: the screen; no stack arguments; plain `ret`). That one has two: 0x5A12E8 in the exploring
  screen's per-pass party check 0x5A1070 (after its game-over tests, when screen +0x2E2 is set and game +0x4C10
  is 0) and 0x5C5620 at the end of a won fight 0x5C4FF0. So experience from anywhere else (scripts, quests, the
  figurine's LEVELUP "pay off remaining experience in gold", an NPC joining) is levelled after the next exploring
  pass that ends in an event. The exploring loop 0x5A4140 runs the passes 0x5A3890 until screen +0x2E5 is set (a
  step, a turn, an action), then 0x5A0E20 and 0x5A1070; the wait loop 0x5A3E70 calls 0x5A1070 too. Screen +0x2E2
  is set at 0x5A4159 when the exploring screen starts and cleared on its way out.
- **0x589C10's body:** if some party member (+0x18 bits 0 and 1) has +0x404 >= +0x408: cdecl 0x4B91E0(0, 1);
  the music now 0x5B3610 (cdecl) and 0x609A40(1) (cdecl; the level-up music); for each living member: 0x588920
  while experience >= Next Level, then 0x5EFF70(character; 0x7FF; thiscall `ret 4`) and 0x56C4F0(screen); then
  0x609A40(the saved music).
- **The option** (on by default): both calls are pointed at the mod (bytes `E8` + rel32 to the thunk 0x404449
  checked). Nobody levels on their own; a character is "due" when in the party, alive and experience >= Next
  Level (nothing stored; a save made with a level due levels at the next exploring pass of a game without the
  mod). The exploring call shows "<NAME> CAN GAIN A LEVEL" once per name and Next Level (exploring message line
  +0x4FD, sound 0x41), added as lines under what the box shows (0x6118B0 alone, no new message: the text that
  granted the experience stays); everyone newly due in one check shares the lines ("FLINT, ZOLTAN, AGATHA, GALEN,"
  / "KING KULL, TRYST, ROBIN HOOD, LUCIA" / "CAN GAIN A LEVEL", at most 36 characters a line). The memory is per
  session; a won fight and loading a game (0x58DA30, hooked after quest_bags' sync) clear it, so they tell again. The
  review screen 0x5939E0 (thiscall: exploring screen, party index; `ret 4`; reached from the portrait click
  0x597840, the panel's small icon 0x594980, side-panels' rows and the character mod) is hooked: for a due
  character, with screen +0x2E2 set and game +0x4C10 = 0, it runs 0x589C10's body for that one character (loop
  capped at 100 levels) instead, then clears the key byte and mouse event; anyone else gets the review screen.
  Experience keeps adding up, so several levels can wait and one click takes them all (the game's own loop).
  Dead characters stay due and level when raised and clicked. In a fight the portrait click never reaches
  0x5939E0 (0x597840 only calls it in play mode 0, side-panels-data.md), so the hook's mode test is a guard only.
- **Class change while due is refused**: the change keeps experience and adds the new class's first step to
  Next Level (wiki-checks-chars.md, "Class change"), so experience saved up under the old class would buy the new
  class's cheap levels. The party menu's CHANGE PROFESSION 0x596950 (thiscall: exploring screen, party index;
  `ret 4`) says "LEVEL UP <NAME> FIRST" (sound 0x2E) and returns; the review screen's button 0x4F2A60 (thiscall:
  review screen, character at +0x1C1; plain `ret`) buzzes (0x2E) and returns.
- **Markers:** side-panels' LEVEL UP, the character mod's STATS box ("LEVEL UP DUE", REVIEW SCREEN lit, and its
  portrait-click screen gives way to the game's review), info's portrait and Level texts. The game's own panel
  icon (0x5F4D90, called at 0x556A8E) is left alone: with no points it would show the BONUS icon with "0 ATTRIBUTE
  POINTS REMAINING" (`@GUI` 196).

## Skill values and training

- Slot n (1..49 = `@SKILLS` ids; 0 = racial power) at +0x209 + 4n: +0 base (0..100, learned), +1 bonus from worn items
  (def +0x16 skill, +0x17 amount; 0..100), +2 bonus (signed) `[?]` source, +3 flags: bits 0..1 category (0 =
  unknown, 1 Martial, 2 Physical, 3 Mental), bits 2..6 training points 0..30, bit 7 "improved".
- **Displayed skill 0x5F0020(n, 0)** (`ret 8`) = clamp(0, 200, base + bonus1 + bonus2), 0 if unknown. Skills are
  percent-like rolls (random 1..skill against thresholds) and can exceed 100 with bonuses.
- **Training 0x5F35E0(skill, reason)** (`ret 8`; classes < 16 and known skills only): the skill's GPC entry
  (+0x13A0 + skill × 0x78: 7 reason bytes = `@SKILLADVANCE` ids, +7 category, +8..+0x17 unlock level per class,
  +0x18..+0x27 threshold per class, capped 30) gives points = position of the reason + 1 (1..7); points add to the
  training points; each time they reach the class threshold, base +1 (if < 100) and the "improved" bit is set.
  Threshold 0 = the skill never trains (e.g. Meditation for every class). Example (data): Bladesmanship learns from
  Missed Monster (1), Used Weapon (2), Slayed Monster (3), Tutored (4); Warrior threshold 9, Wizard 23.
- Gates: many learn calls are unconditional (each hit, kill, pick); some first need INT (success) or WIS (failure)
  checks (above). Tutoring (GameScript 0x4D5440): an unknown skill becomes known at 2d6; then a check of DEV
  (Martial), AGI (Physical) or INT (Mental) vs 1..50 + bonus → learn reason 34 "Tutored By NPC".
- Learn sites and reasons (skill, reason): climb (11, 2 / 13), lock (28, 3), hide (12, 29), cast (class skill, 26 /
  25), attacks (weapon skill, 11 missed / 12 slain / 33 hit), backstab (9, 30), berserk (25, 31), deflect (16, 23),
  critical (27, 27), robbery (36, 2 / 18), negotiation (17, 9), saves (31 Meditation, 21 / 22), plus 0x56E7B0 (items,
  14/15/2), 0x585820/0x585B80 (15 Scout, 8), 0x586CB0 (45 Swimming, 5), 0x58F710 (6 Assaying, 6), 0x5CB520 (33, 7).
  Weapon skills list "Used Weapon" (16) but no site passes 16 `[?]` (0x56E7B0's item use passes 14/15).

## Calls a mod can make

| What | Call |
|---|---|
| current attribute | 0x5F0280(record=ECX, attr, 0) `ret 8` |
| skill value | 0x5F0020(record, skill, 0) `ret 8` |
| condition current / max | 0x5EFFF0(record, n) / 0x5F1480(record, n) `ret 4` |
| effective strength | 0x5F0BC0(record) `ret 0` |
| max load / load (lbs) | 0x5F33F0(record) / 0x5F3430(record) `ret 0` |
| exp step for a level | 0x550600(level, class) (thiscall on anything) `ret 8` |

`ret` sizes checked in ALL.S. The training call 0x5F35E0(skill, reason) is `ret 8`, the attribute check 0x5F1260 `ret 0xC`.

## Text for players

```
INTELLIGENCE
Learning from success: after a success a
skill may train if d{INT} >= d100 (about
{INT/2}%). Mental skill points at level-up
+{INT/10} (INT 25+). Lock inspection
gets +INT/4.
```
```
WISDOM
Learning from failure: after a failure a
skill may train if d{WIS} >= d250
(about {WIS/5}%).
```
```
WILLPOWER
Breaks enemy control: each round d{WIL}
must reach the controller's WIL + d100.
Summons Invisible Stalker and Raise Dead
(WIL check vs power x 14).
```
```
STRENGTH
Max load = 1.5 x STR = {LOAD} lbs.
Weapon force and door forcing use
STR x Vitality% = {EFFSTR}.
Females start with 25% less.
```
```
CONSTITUTION
Slows vitality burn (+12% of CON to each
period). At 0 vitality: d{CON} vs d100 or
fall asleep. After a save, may raise that
resistance by 1 (to 60). Each raise from
death costs 10 CON. Not carrying weight.
```
```
SPEED
Attacks per round: {ATTACKS} (2 at 100,
3 at 150, 4 at 200). Acts earlier:
initiative - (SPE + d(SPE/2)).
Dodge roll uses the higher of SPE/AGI.
Halved while encumbered (intended).
```
```
AGILITY
To-hit: AGI + skill + bonuses.
Dodge roll uses the higher of SPE/AGI.
Locks +AGI/4; climbing +AGI/20 + d{AGI}.
Gets past shield guards; resists
backstabs.
```
```
FELLOWSHIP
NPCs join only if FEL >= their demand.
Negotiation rolls d(Diplomacy + FEL).
Females start with 20% more.
```
```
DEVOTION
Magic at level-up: ({DEV}x6/100+1)d6.
Resists monster terror (Spirit loss).
Tutoring in martial skills checks DEV.
```
```
METABOLISM
Has no effect in the game's code.
Regeneration and vitality burn depend
on race, class and CON instead.
```
```
DESTINY
A fatal blow is cheated on d100 < DES
({DES}%): costs 1 DES; then often the
blow misses entirely, else you keep 1 HP.
Also saves against petrification and
lycanthropy (1 DES each).
```
```
LEVEL / EXPERIENCE
Next level at {NEXT} exp. Each level:
HP {HPDICE}, Vitality STR*30%+CON*80%,
Magic (DEV*6/100+1)d6, all -1%/level;
3 attribute raises, 1d6 bonus points,
skill points by category, new spells.
```
```
HITPOINTS / MAGIC
Regain max(10% of current, 2) every
{PERIOD} steps (race+class rate).
Spirit regains only on a found safe haven.
Vitality burns the same way while awake.
```
```
MAX LOAD
{LOAD} of {MAX} lbs (1.5 x STR, items
worn). Over it: Encumbrance = % over;
blocks RETREAT above 90.
```
```
LIFE / AGE / DAYS DEAD
Life: times raised + 1. Each raise -10 CON.
Dead 7 days: cannot be raised.
Past old age (race; 90 unfixed): STR CON SPE
AGI MET -10% each year.
```
```
SKILLS
Value = base + item bonuses (max 200).
Training: each event gives 1-7 points;
{THRESH} points = +1 base (max 100).
Level-up points raise base by 1 each.
```
