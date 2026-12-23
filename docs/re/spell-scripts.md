# Spell-script keywords (s35)

The meaning of every keyword of the spell-script interpreter, for turning a spell's script (`NNN.SPL`, see
[spells.md](spells.md), "Spell scripts (data pack)") into plain text. Traced statically in Grimoire.exe 3.0.0.0
(current Steam build) in s35; nothing here was checked on the rig except the s36 notes under "Script bugs". The runner, the error codes and the script
fixes are in spells.md and not repeated. The machine-readable table is `spell-script-keywords.tsv`
(name, kind, value or argument count, handler or variable address, one-line meaning).

## The table

Keyword table at 0x689AC8 (in `.rdata`), 10-byte entries until a null name pointer: name pointer, kind byte, a
dword, a byte. **248 entries**: 63 functions (kind 0x46 `F`, the dword is a thunk `jmp` to the handler, the byte
the argument count), 178 constants (0x47 `G`, the byte is the value), 7 variables (0x69, the dword points at an
int). Handlers are cdecl, take their arguments as ints and return EAX; all of them sit in 0x5146D0..0x515890.
The lookup 0x515900 also knows kinds 0x62 (int pointer) and 0x63 (char pointer), which no entry uses.

- **Constants are read as signed bytes** (`movsx`): NEGATIVE = −1 works, DOUBLESAVE (byte 0xC8, meant as 200)
  reads −56. No script uses DOUBLESAVE.
- **Names are looked up first in the 20 script variables, then in the table from the top; the first match
  wins.** MENTAL is in the table twice (resistance 5, then skill category 3): the second can never be reached.
- Constants carry no type: a constant of the wrong list is just its number (see "Script bugs" below).

## Expressions (0x5169D0 → 0x516090)

The line is upper-cased first (`_strupr`), so scripts are case-blind. The tokenizer 0x515D40 knows names
(`A..Z 0..9 .`, starting with a letter), numbers (digits only, `atol`, decimal: `050` = 50) and the single
characters `+ - * / % ^ ( ) , = ? ! & | < >`; anything else is error 1.

- **Statement**: `NAME = expr` assigns (0x515AB0: a table variable, else an existing script variable, else a new
  one in a free slot of 20; assigning to a function or constant name is error 11 / 10; no free slot is error 5);
  `NAME =` with nothing after it does nothing. Any other line is one expression, evaluated for its side effects.
  Text after a complete expression is ignored (spells.md).
- **Grammar, three levels, all left to right:**
  1. 0x5161C0: `term { (+ | -) term }`;
  2. 0x516280: `factor { op factor }` with **op one of `* / % ? ! & | < >`, all at the same level**: `*`
     multiply, `/` and `%` signed integer division and remainder (truncated toward zero; divisor 0 is error 3),
     `?` equal (1/0), `!` not equal, `<` `>` signed less / greater (1/0), `&` `|` **bitwise** and/or (no
     short-circuit: both sides and any function calls in them always run);
  3. 0x5164D0: `unary [ ^ unary ]` — `^` is bitwise **xor**, not power, taken once (a second `^` ends the
     expression);
  4. 0x516560: optional leading `+` or `-` (negation), then 0x5165D0: `( expr )`, a number, a name, or
     `NAME(arg, …)` for a function (up to four comma-separated expressions; the count must match the table's,
     else error 7).
- So **comparisons and `& |` bind tighter than `+ -`** and share one level with `* /`: `A < B + C` is
  `(A < B) + C`, `NOT(X) | A < 20` is `(NOT(X) | A) < 20`. There is no `=`/`<=`/`>=` comparison and no logical
  and/or.
- **A bracketed number `(050)` is just a bracketed expression**: the value 50. Scripts write text numbers that
  way (`SETTEXT(…,(026),…)`), nothing in the parser treats them differently.
- Values are 32-bit signed ints; there is no overflow check.
- `NAME = expr` is recognised wherever an expression starts, so inside brackets or a function argument it
  assigns too (its value is expr). No shipped script does that.
- `&` and `|` work as logic only on 0/1 operands. The shipped `&` / `|` lines combine comparisons, `NOT` and
  `IS…`/`SAVEVS` results (all 0/1), except the three lines under "Script bugs" where a bare attribute joins in.

## Control flow

Flags, all cleared by the per-run setup 0x516F20: IF-skip 0x6C467C, CASE-skip 0x6C3B44, CASE-matched 0x6C3B40,
CASE value 0x6C3D5C. While a skip flag is set, the runner evaluates only lines starting with ELSEIF, ENDIF, CASE,
CASEELSE, MULTICASE or ENDCASE (0x516C00); everything else is passed over.

- `IFTHEN(c)` (0x5151E0) sets IF-skip when c = 0 (it never clears it); `ELSEIF(x)` (0x515200) toggles IF-skip (x
  ignored: it is a plain ELSE); `ENDIF(x)` (0x515220) clears it. One flag: **IFs cannot nest** (an inner ENDIF ends
  the outer skip). No shipped script nests them.
- `SELECT(v)` (0x514950) stores v and clears both CASE flags. `CASE(x)` (0x514980): x = v sets CASE-matched, else
  sets CASE-skip; `MULTICASE(a,b,c,d)` (0x5155F0) the same when v is a, b or c (d is never read); `CASEELSE(x)`
  (0x515630) runs its block when no CASE has matched yet (sets CASE-matched), else sets CASE-skip; `ENDCASE(x)`
  (0x5149B0) clears CASE-skip. So each CASE block must end with its own ENDCASE (the scripts do). CASE-skip and
  IF-skip are separate, so IFTHEN works inside a CASE block.
- `EXIT = expr`: the runner stops after the line once EXIT ≠ 0.
- Line separators are `\n \r : ;` (a `:` or `;` splits a line into statements).

## Functions

"t" is a target index: CASTER 0 (copy at 0x6C3E9F), CASTEE 1 (copy at 0x6C428A), each a 0x3EB-byte copy of the
combatant (character offsets as in character.md and combat.md; copied in by 0x516FC0 and back by 0x517010). Right
after each per-target run 0x5BBCD0 gives the target one upkeep pass (0x5F28F0(0, 0), ECX = the target), so values a
script just set (RESMAGIC, ENHANCE, MAC, ATTMAGIC, conditions) have already decayed one step when the player first
sees them `[?]` (not seen on the rig). Thiscall callees get ECX = 0x6C3E9F + t × 0x3EB. Handler addresses are the
real ones (the table holds thunks).

### Arithmetic and dice

| Keyword | Handler | Result |
|---|---|---|
| `DICE(n,s)` | 0x5149D0 | n d s: sum of n rolls of 1..s (0x569CD0, each roll `rand() % s + 1`); 0 if n < 1 or s < 1 |
| `MULTIDICE(k,n,s)` | 0x514AA0 | k times n d s, i.e. (k·n) d s; 0 unless k, n, s > 0 |
| `RAND(a,n)` | 0x5152A0 | **a + (rand() % n)**: a .. a+n−1. The second argument is a count, not an upper bound: `RAND(1,100)` = 1..100, `RAND(4,x)` = 4..x+3. 0 if n = 0. `rand()` is the C runtime's (0..32767) |
| `PERCENT(a,b)` | 0x514BA0 | a·b / 100, truncated toward 0 (0x41DD50) |
| `REDUCE(x,r)` | 0x515450 | x − x·r/100 (truncated), not below 0; with r = a resistance: 100 or more removes all |
| `TRIM(x,lo,hi)` | 0x515550 | clamp x to lo..hi (0x419830(lo, hi, x)) |
| `MIN(a,b)`, `MAX(a,b)` | 0x515570, 0x5155A0 | smaller, larger |
| `TRUNCATE(a,b)` | 0x5155D0 | (a / b)·b (rounds toward 0 to a multiple of b); 0 if a or b is 0 |
| `SGN(x)` | 0x515660 | −1, 0, 1 |
| `ABS(x)` | 0x5156A0 | \|x\| |
| `NOT(x)` | 0x514940 | 1 if x = 0, else 0 |
| `IF(c,a,b)` | 0x514770 | a if c ≠ 0, else b (both a and b are evaluated, with their side effects) |
| `CHOOSE(i,a,b,c)` | 0x514720 | b if i = 2, c if i = 3, **a for any other i** (scripts use `CHOOSE(RESULT+1, …)` on ADDCND's 0/1/2) |
| `PACKBYTES(a,b)` | 0x515820 → 0x517C20 | **(a & 0xFF) \| (b >> 8)** as coded. SUMMON decodes its kind as low byte = type, `>> 8` = subtype, so the intent was `a \| b << 8`. See "Script bugs" |

### Reading the combatant

| Keyword | Handler | Result |
|---|---|---|
| `RACE(t)` `SEX(t)` `TYPE(t)` `SUBTYPE(t)` `LEVEL(t)` `LIFE(t)` | 0x5147A0 … 0x514840 | bytes +0x2A race, +0x2B sex (1 male, 2 female), +0x2C class / monster type, +0x2D subtype, +0x2E level, +0x2F life (times raised + 1) |
| `ISRACE(t,x)` `ISTYPE(t,x)` `ISSUBTYPE(t,x)` | 0x5151B0, 0x514900, 0x514920 | 1 if that byte = x |
| `ISCOMPONENT(t,x)` | 0x5151D0 | always 0 (stub; unused) |
| `ALLIED(t)` | 0x5156F0 | t's **side number** (+0x18 bit 3: 0 or 1), not a yes/no. Used as SUMMON's side |
| `FOE(t)` | 0x515710 | 1 − ALLIED(t): the other side |
| `ATTRIBUTE(t,a)` | 0x5153F0 | current attribute a (0x5F0280(a, 0): base + item bonus, × percents, form changes, clamp 0..200; character.md) |
| `CONDITION(t,c)` | 0x515370 | current value of condition c (0x5EFFF0: signed word +0x40 + 0xB·c) |
| `RESIST(t,r)` | 0x514BC0 | resistance r (0x5F0DC0; list NORES 0 … PARALYSIS 16, the `@RESISTANCES` order): base + items, × condition percent, + magic part, + skill multiplier for Sonic/Mental/Mesmeric/Luma/Toxin (combat.md). Not capped: can exceed 100 |

### Saves

- **`SAVEVS(t,r,a)`** (0x515170 → 0x5F0F10(r, a, 0)): 1 if t saves, 0 if not. The third argument is the
  **attack value**, not a kind: FULLSAVE 100, HALFSAVE 50, THIRDSAVE 33, QUARTERSAVE 25 are just numbers, often
  added to (`FULLSAVE+SPELLSKILL`). Saved when a < 1, or resistance R ≥ 240, else **saved iff random(1..R) ≥ a**
  (random 1..R is 0 when R < 1, so R ≤ 0 never saves against a ≥ 1). Chance of saving = (R − a + 1)/R for
  R ≥ a, else 0. A save may train Meditation and raise the base resistance by 1 (combat.md, "Resistances");
  that happens on the copy, which is written back.
- **`SAVREDUCT(d,r,a,f)`** (0x515480): **no target argument: always the CASTEE** (ECX fixed to 0x6C428A).
  p = clamp(1, 100, RESIST(CASTEE, r)); if CASTEE saves vs r at attack a (as SAVEVS): result = d − (d·f/100)·p/100
  (two truncating PERCENTs), and 1 if that is negative; if not saved: d unchanged. So f is the share of the
  damage a save can cut, the resistance % how much of that share it cuts.
- Before any script runs the cast's own save gate (spells.md, "Casting path") has already let the target through.

### Conditions

- **`ADDCND(t,c,n)`** (0x515310 → 0x5F17E0(n, c, 0)): condition c's current value += n, clamped to the slot's
  minimum..maximum (+0x42 / +0x44; maximum 100 for conditions 5..30 by default, HITPOINTS/SPIRIT/VITALITY/MAGIC
  have the character's own maxima). Negative n lowers (`ADDCND(CASTEE,HITPOINTS,-DAMAGE)` is damage). **Return
  value (scripts store it in RESULT):**
  - 0: applied (also when the clamp left the value unchanged);
  - 1: refused: the target's race or class/type is in the condition's immunity masks (CONDMODS), or HITPOINTS
    raised on someone dead more than 6 days (+0x30 > 6) or still at ≤ 0 after the change, or Disease lowered
    or Lycanthropy cured while Cursed;
  - 2: Destiny saved: HITPOINTS taken from > 0 to ≤ 0, or Petrified / Lycanthropy starting, and random 1..100
    < current Destiny (base Destiny −1, then HP stays or is set to 1, combat.md "Destiny"). Scripts pass bonus 0,
    so Luck Angel does not help against spells.
  - Side effects by condition: HITPOINTS to ≤ 0 kills (clears +0x18 bit 0, cures Curse, Lycanthropy, Disease,
    Blindness, Poison, Paralysis, Petrification, 0x5F2370); HITPOINTS from ≤ 0 to > 0 raises the dead (life
    +0x2F +1, days dead 0, base Constitution −10 but not below 10); VITALITY falling to 0 (or below a tenth
    `[?]` exact test) puts the target to Sleep unless a Constitution check passes; Morphed starting picks a
    random form (word +9 = 0..2). A value that reaches 0 clears the message word +9.
  - What an amount means: points of the condition. Over time (0x5F28F0, every effect tick; combat.md "Over time")
    a condition whose countdown has run out moves by max(10 % of its value, 2) toward 0 (HITPOINTS and MAGIC
    upward), so a value is roughly "strength and duration" together, not a number of rounds.
- **`ADDMAXCND(t,c,n)`** (0x515340 → 0x5F2280): the condition's maximum += n, unless the new maximum would be
  ≥ 999 (then nothing). Returns 0 done, 1 refused. Permanent.
- **`CLEARCND(t,c)`** (0x5153A0 → 0x5F00C0): value and message word set to 0; HITPOINTS also clears +0x18 bit 0
  (dead) and calls 0x609710 with 0x1F or 0x20 by sex (`[?]` sound or message). Returns 0.
- **`EFX(t,c,x)`** (0x515420): if x ≠ 0, condition c's word +9 = x (the text shown while the condition stops the
  target acting; scripts pass an `@SPELLTEXT` number, `IF(RESULT,0,(014))`). Returns 0.
- **`METARATE(t,c,v)`** (0x5153D0): condition c's byte +8 = v (the byte kept at 90 % per tick, `[?]` its use).
  Unused by the scripts.

### Lasting changes to the target

| Keyword | Handler | Effect |
|---|---|---|
| `ATTMAGIC(t,a,p)` | 0x5152D0 | attribute a's percent byte (+0x196 + 4a) = p: the attribute counts p % (overwrites; 0 = none); each tick moves it 10 toward 100 (cleared within 10). `ATTMAGIC(CASTEE,SPEED,150)` = Speed ×1.5, wearing off |
| `ATTADD(t,a,n)` | 0x5157C0 | **base** attribute a (+0x195 + 4a) = clamp(0, 100, base + n): permanent |
| `RESMAGIC(t,r,v)` | 0x5152F0 | resistance r's magic part (+0x1C7 + 4r) = v (overwrites; added to the resistance; 90 % kept per tick) |
| `ENHANCE(t,s,v)` | 0x515740 | skill s's temporary byte (+0x20B + 4s) = v (overwrites; decays 10 % per tick) |
| `BOOST(t,k,v)` | 0x515760 | temporary byte = v for every skill 1..49 whose category bits (+0x20C + 4s, bits 0..1) equal k: MARTIAL 1, PHYSICAL 2, mental 3 (but see MENTAL above) |
| `MATKS(t,n)` | 0x514860 | attack sets byte +0x36 = n (party members recompute it every round, combat.md; 90 % kept per tick) |
| `MTHAC(t,n)` | 0x514880 | magic to-hit byte +0x3D = n (signed, low byte of n, no clamp: Bless's n above 127 wrapped, game-fixes `armour_overflow` saturates it, combat.md "Byte overflow"; to-hit bonus 0x5F07B0 = clamp(0, 40, +0x3C..+0x3F summed); 90 % kept per tick, 0x5F3080) |
| `MAC(t,n)` | 0x5148A0 | magic armour byte +0x3B = n (signed, low byte of n, no clamp; saturated by `armour_overflow`; MAC, the last of the five AC bytes +0x37..+0x3B that 0x5F0870 sums into TAC; 90 % kept per tick, 0x5F3080) |
| `UNCURSE(t,n)` | 0x514BF0 | ADDCND(t, CURSED, −14n), then every worn item (11 slots at +0x2DD, 12 bytes each) whose curse level (copy flags bits 20..22) is 1..n loses it. Returns 0 |
| `ROTARMOR(t,n)` | 0x514CE0 | every worn item of type Armor (1) or Shield (3), unless def word +0 bit 0, 10 or 14 is set or def +9 ≠ 0, is **destroyed** when random(1..14n) > its SAVE (def +0x1A). Returns 1 if any was. (It also computes −clamp(10,125,14n) and never uses it) |
| `ROTWEAPONS(t,n)` | 0x514F30 | the same for Weapon (2), Missile (4) and Shield (3) |
| `LINKBEHOLDER(a,b)` | 0x515840 | a's "held by" field +0x3B9 = b's id (+0), if both ids are non-zero |
| `TEENAGE(t)` | 0x515890 | age byte +0x28 = 18 |

### Messages

Three message slots per run at 0x6C3E51 + 12·i (i = 0..2: target index, text number, value) plus slot 3
(TXTDEAD); all zero at the start of each run.
- `SETTEXT(slot,text,who,value)` (0x5148C0): stores the three. After the per-target run (0x5BBCD0 → 0x5BCAF0) each
  slot 0..2 with text ≠ 0 is shown for its `who` (0 caster, 1 target): the `@SPELLTEXT` line `text` (group 0x28)
  with `value` as a number, each followed by a 1000 ms wait (0x5A2340). Slot 3 (TXTDEAD) is shown only if the target
  is dead afterwards.
- `FREESLOT(i)` (0x5146D0): the first slot from i to 2 whose text is 0 or target −1; **0 if none** (so a fourth
  message overwrites slot 0).

### Effects that outlast the script

- **`PERSIST(e,n)`** (0x515280): array 0x6C3DF9[e] += n (22 dwords, cleared each run). Only the party-wide path
  (0x5BB090 → 0x5BDCC0) reads it: for each e with a non-zero value, the caster side's effect e (table at combat
  object +0x20A + 4·side, 8 bytes an effect) **+= n, or = n for IDENTIFY, IMPIDENTIFY, FIREWALKING and
  WATERWALKING** (mask game +0x316 = bits 5, 6, 10, 11), clamped 0..1000. In targeted spells PERSIST does nothing
  (0x5BDCC0 has no other caller). **Unit: effect ticks**: every tick takes 1 off every effect of both sides
  (0x5BDBB0): each attack step, each round end, the cast itself, combat start and end, and outside combat each move
  or turn (spells.md, "Time Stop"). The value is both the time left and, for the effects read as an amount, the
  strength.
- **`CLOUD(n,rate,x,y)`** (0x515240): marks the spell as a cloud (0x6C3DD0 = the spell id, n, rate; x and y are
  stored and never read). After a targeted cast that is not itself a cloud round, 0x5BD240 places it on the target
  group (10 cloud slots): duration += n (capped 0..10), DIMINISH 100, decay rate `rate`. At each round end
  (0x5BD4D0, called from the round end 0x5C5FB0 and from 0x574810 `[?]`) the spell is cast again on that group at
  the stored power and skill with DIMINISH = the slot's percent (at least 10; the first round after the cast is
  skipped), then the duration drops by 1 and the percent becomes percent × rate / 100 (at least 10).
  `CLOUD(POWER,50,0,0)`: POWER rounds (≤ 10) at 50, 25, 12 → 10, 10 … %.
- **`SUMMON(kind,count,level,side)`** (0x5156C0): stores the four (0x6C3DE4..F0). 0x5BB090 picks its path by the
  target block 0x5BA900 filled from SPELLDAT +9 (s40): +0x10 set (target kind 6, special) → the special-spell
  handler 0x5C10E0 by spell id, no script; +0x14 (kind 7, persist) → the party-wide path, which applies PERSIST and
  ignores SUMMON; +0x18 (kind 8, summon) → the script runs once, then the summon 0x5BCCE0 always; otherwise the
  targeted loop, and with +0x1C set (kind 9, illusion) the summon after it only if more targets BELIEVED than
  DISBELIEVED. 0x5BCCE0: kind's low byte = monster type, `>> 8` = subtype (0 = any; both 0 or
  count 0 → "nothing happens", `@GENERAL` 0x2E). Candidates are monsters with the summonable flag (record +0x98 bit
  13) of that type/subtype and level word +0x2A ≤ L, collected for L = level, level−1 … 1 (so lower-level ones are
  listed more often), up to 32; one is picked `[?]` (0x4DA700) and 0x5CAE80 places `count` of it on `side`
  (`ALLIED(CASTER)` = the caster's side, `FOE(CASTER)` the other). The monster becomes "known" (game +0x8C62
  bitset). 0x5CAE80(monster, count, side) on the combat object [0x6C36B8] (s40): side 1 (the monsters') adds a
  **new monster group** through 0x5CA6A0 and ignores `count` (the size is rolled from the monster record's
  +0x26..+0x28 by 0x569DE0(min, max, difficulty × 20) = min + a roll of 0..max−min−1 × difficulty × 20 / 100,
  so the minimum at difficulty 0), only while the group count +0x27A < 4 and the
  monster count +0x26A < the fight's cap +0x266 (0x5C57E0: 0x569DE0(6, 24, difficulty × 20), so 6 at
  difficulty 0; 6 in every rig fight). It counts the new group first and fills it only while +0x27A < 4
  (`cmp [edx+0x27A], 4; jge` at 0x5CA882), so a 4th group never gets a monster and is withdrawn: **the game holds
  at most three monster groups**, and a summon into a three-group fight says "NOTHING APPEARS!" (`@GENERAL` 46).
  An off-by-one, not a design limit (s42): everything else is built for four groups. The group records [combat
  +0x212] are 0x262 bytes = 5 × 0x7A (slot 0 = totals, groups 1..4; allocated in 0x56A390, cleared 0..4 by
  0x5C4DB0); the monster position table [+0x216] is 0xF0 = 5 × 0x30 (6 x and 6 y words a group, filled for groups
  1..4 by 0x5C44F0, used by 0x5CC530); the VERSUS list 0x5C74F0 draws groups 1..+0x27A and pads to four rows before
  "* REMAINING *"; the group loops 0x5C65F0, 0x5C6940, 0x5C6AA0 run 1..4; the target list 0x595530 holds up to 10
  rows (min(reach, groups)); the other users (0x5C6530 compaction, 0x5C6660, 0x5C67A0/0x5C6830 move and swap,
  0x5C9140 round end, 0x5CC050 names, 0x5C71D0 rows) loop to +0x27A or take a group number. The same 0x5CA6A0 is
  also the fight set-up 0x5C57E0 (the leader's group, then up to two companion groups from monster record +0x3A,
  recursively, each while +0x27A < 4) and the call for help 0x5CABB0 (callers 0x5CDCF0, 0x5DC740; stops at
  +0x27A > 3), so encounters never had a 4th group either. game-fixes `monster_groups` (s42) makes the fill test
  `cmp ..., 5`. Rig s42, a two-group fight (?Worms?, ?Bugs?; cap +0x266 raised to 20 in memory), three Summon
  Undead backfires in one round: fix on → groups 3 (Xombi 1) and 4 (Tomb Guardians 2), VERSUS lists all four plus
  REMAINING 9/6; a FIGHT target list (reach forced to 4 in memory at 0x56C987) shows four rows and the 4th pick is
  stored (+0x3A1 = 4); ten more rounds ran with four groups (monsters held). Second run, a one-group fight: three
  backfires → groups 2 Xombi, 3 Vampire Bat, 4 Tomb Guardians; Energy Bolt killed the bat, group 3 was emptied and
  the Tomb Guardians moved down to group 3 (compaction 0x5C6530), VERSUS then three rows; the next round's backfire
  made a new group 4 and the casts after it "NOTHING APPEARS!" (a 5th is refused, as it should be); two rounds with
  the monsters free in four groups (attacks, Brain Rot, Energy Bolt, Dancing Lights, bolts on group 4) ran
  normally. Fix off (`monster_groups = false`, same DLL) → group 3 (Tomb Guardians), then four casts in two rounds
  "NOTHING APPEARS!" with 8 of 20 monsters. Third run (fix on, one ?Flower? plus three backfires = four
  groups, monsters free): killed group 4 first, then 3, 2, 1 with Energy Bolt; each emptied group dropped out of
  VERSUS; the last kill gave VICTORY (865 EXP, 241 gold), the level-up and new-spell screens, then exploring:
  walking and the game menu worked. In the first run Energy Bolt at groups 1 and 3 later did nothing ("… CASTS
  ENERGY BOLT", no target line): a spell's target filter 0x5BC140 → 0x5BC9D0 never takes a combatant whose +0x18
  bit 8 (retreating) is set. Rig s42, fix off, two Tomb Guardians in group 1: bit 8 set on one → all three bolts
  hit the other; set on both → the bolts did nothing, the run-1 picture. The game's own rule, not the fix (run 1's
  flags were not read at the time, so that they were retreating is the likely cause `[?]`, the only per-target
  exclusion besides the group number; held monsters keep a RETREAT from before). Side 0 (the party's) adds allies only when none is present (+0x276 = 0), `count` of
  them, at most 6 (+0x276 > 5 stops). A monster caster's ALLIED/FOE are the other way round.

## Variables

| Name | Address | Meaning |
|---|---|---|
| POWER | 0x6C3DC4 | the cast power (per target: after the save gate, which may change it) |
| SPELLSKILL | 0x6C3DC8 | the caster's casting skill |
| EFFECTED | 0x6C3DCC | starts at 1. Targeted spells first run the script once with both combatant copies **zeroed** (the per-run memset 0x6C3DC0..0x6C4675 covers them), then read EFFECTED (0x5C3630): **the number of targets to affect**; targets are taken in order, those that pass the save gate don't count, 0 = none. Scripts set it to POWER, 1+POWER/3, 100 (= all) …; 178 of the 255 extracted scripts never set it (one target). Only Phantasm (75) sets it after a test (0 in its ELSE branch, which a zeroed target never reaches: `RAND(1,0)` = 0 < skill). So for the mod: EFFECTED is what the script's top-level `EFFECTED =` line gives, else 1. That dry run also counts: Illusion (110) adds one BELIEVED vote in it (IQ 0), and if every real target saves, the CLOUD / SUMMON values left by the dry run are what 0x5BB090 reads afterwards `[?]`. The info panel shows a top-level `EFFECTED` as the number reached per power (s45): Magic Missile (67) `1+POWER/3` reaches 1 enemy at power 1..2, 2 at 3..5, 3 at 6..7, where its SPELLTXT says "always targeted at a single monster" |
| DIMINISH | 0x6C3DE0 | 100 on a normal cast; on cloud rounds the cloud's current percent (10..100). Scripts scale with it (`PERCENT(DMG,DIMINISH)`) |
| EXIT | 0x6C3DF4 | non-zero stops the script after the current line |
| BELIEVED, DISBELIEVED | 0x6C4684, 0x6C4688 | counters outside the per-run memset, cleared once per cast (0x5C3650, when the target spec's +0x1C ≠ −1 `[?]`); the illusion scripts add 1 per target; SUMMON then happens only if BELIEVED > DISBELIEVED (0x5C3670) |

Everything else a script assigns is a script variable (20 slots of 0x18 bytes at 0x6C3B78, name + value; spells.md).
The script's title line is copied to 0x6C3E81.

## Constants

| Group | Values |
|---|---|
| targets | CASTER 0, CASTEE 1; TRUE 1, FALSE 0; MALE 1, FEMALE 2; NEGATIVE −1, POSITIVE 1, ZERO 0 |
| conditions | HITPOINTS 1, SPIRIT 2, VITALITY 3, MAGIC 4, ENCUMBRANCE 5, BEHOLDEN 6, COMA 7, SLEEP 8, SILENCE 9, FEAR 10, CONFUSION 11, IRRITATION 12, BERSERK 13, NAUSEA 14, BLINDNESS 15, CURSED 16, POISON 17, CHARM 18, DISEASE 19, INSANITY 20, PETRIFIED 21, PARALYZED 22, BLINK 23, LYCANTHROPY 24, INVISIBILITY 25, PROTECTION 26, MORPHED 27, MAGICSHIELD 28, MISSILESHIELD 29, FIZZLEFIELD 30 |
| attributes | IQ 1, WISDOM 2, WILL 3, STRENGTH 4, CONSTITUTION 5, SPEED 6, AGILITY 7, FELLOWSHIP 8, DEVOTION 9, METABOLISM 10, DESTINY 11 |
| classes (type byte) | WARRIOR 1, WIZARD 2, CLERIC 3, THAUMATURGE 4, NECROMANCER 5, RANGER 6, ROGUE 7, TEMPLAR 8, BERSERKER 9, JESTER 10, BARD 11, METALSMITH 12, PIRATE 13, ASSASSIN 14, SAGE 15 |
| monster types (type byte) | UNDEAD 16, ANIMAL 17, PLANT 18, INSECT 19, REPTILE 20, PARASITE 21, NONCORPOREAL 22, MYTHICAL 23, ELEMENTAL 24, DRAGON 25, GOLEM 26, ASTRAL 27, INFERNAL 28 |
| subtypes | NOSUBTYPE 0, FIRECLASS 1, WATERCLASS 2, EARTHCLASS 3, AIRCLASS 4, METAL 5, WOOD 6, ARACHNID 7, SERPENT 8, GHOST 9, WERE 10, VAMPIRE 11, GAZER 12, MARINE 13, ELECTRICAL 14, DEMIGORGON 15, AVIAN 16, CRYSTAL 17, ENCHANTED 18, RADARSIGHT 19, CARROLL 20, ALIEN 21, PSIONIC 22, MAGIK 23, ROBOT 24, ICECLASS 25 |
| resistances | NORES 0, SYSTEM 1, SOUL 2 (shown as Death), SORCERY 3, SONIC 4, MENTAL 5, MESMERIC 6, LUMA 7, TOXIN 8, FIRE 9, COLD 10, AIR 11, AQUA 12, EARTH 13, CAUSTIC 14, GALVANIC 15, PARALYSIS 16 |
| races | HUMAN 1, DROW 2, BARROWER 3, WOLFIN 4, FEYFOLK 5, SAURIAN 6, NAGA 7, DRAKE 8, RHATTU 9, LEONAR 10, AEORB 11, DURENDRIL 12, VAMPHYR 13, GIANT 14 |
| message slots | TXT1 0, TXT2 1, TXT3 2, TXTDEAD 3 |
| persistent effects | DIRECTION 0, DETECTSECRET 1, TRUESEEING 2, LIGHTING 3, FEATHERFALL 4, FIREWALKING 5, WATERWALKING 6, SPIDERSCALE 7, SONICBARRIER 8, TRAPGLUE 9, IDENTIFY 10, IMPIDENTIFY 11, DEFLECTION 12, MIRRORMIRAGE 13, ENCHANTWEAPON 14, MYSTICSHIELD 15, ARMORPLATE 16, TIMESTOP 17, MAGICBELLS 18, LUCKANGEL 19, SCARAB 20, MAGICMOTH 21 |
| fractions (percent) | QUARTER 25, ONETHIRD 33, HALF 50, TWOTHIRDS 66, THREEQUARTERS 75 |
| save attack values | FULLSAVE 100, HALFSAVE 50, THIRDSAVE 33, QUARTERSAVE 25, DOUBLESAVE −56 (byte 0xC8 read signed; unused) |
| skills | SLICE 14 (power multiplier: `POWER*SLICE`), MARTIAL 1, PHYSICAL 2, MENTAL 3 (unreachable), SCRIBE 39, BERSERKING 25 (skill numbers), GEM 18 `[?]` (unused) |

SOUL (2) is the resistance listed as "Death" among the save types in combat.md.

## Persistent effects: who reads them

The table, the ticks, what the common party spells add and cost, and the icons are in [party-buffs.md](party-buffs.md).
Readers of 0x5BD9E0(effect, side) with a constant id (what each does is traced only where noted; the rest `[?]`):

| Effect | Read by | Known use |
|---|---|---|
| 0 DIRECTION, 1 DETECTSECRET, 18 MAGICBELLS | no constant-id reader found | `[?]` (the icon pass 0x59B160 reads every effect by index, only to show or hide its icon; party-buffs.md) |
| 2 TRUESEEING | 0x574A80, 0x5754C0, 0x58A070, 0x5C4B30 and others | `[?]` |
| 3 LIGHTING | 0x585310 | `[?]` (exploring view) |
| 4 FEATHERFALL | 0x585EC0, 0x586400 | a fall (0x586400): added to the save's bonus, and cuts the damage by its value in percent (rig-queue-static.md); 0x585EC0 `[?]` (moves; Carpet of Levitation casts Feather Fall) |
| 5 FIREWALKING, 6 WATERWALKING | 0x586CB0 (6 also 0x597D00) | `[?]` terrain; set, not added |
| 7 SPIDERSCALE | 0x578820 | climbing: added to every member's score, which must reach 6 × the climb's difficulty (0x495460; wiki-checks-followup.md, "Climbing") |
| 8 SONICBARRIER, 13 MIRRORMIRAGE | save gate 0x5BB750 | added to the save bonus (Sonic / other types; spells.md) |
| 9 TRAPGLUE | 0x5754C0, 0x591FA0 | lock screen luck value `[?]` (character.md) |
| 10 IDENTIFY, 11 IMPIDENTIFY, 21 MAGICMOTH | 0x58F710, 0x5CB520, 0x5754C0 … | identify and monster names (skills.md, Assaying, Mythology); set, not added |
| 12 DEFLECTION, 15 MYSTICSHIELD | save gate 0x5BB750 and others | `[?]` |
| 14 ENCHANTWEAPON, 16 ARMORPLATE, 19 LUCKANGEL, 20 SCARAB | attack code 0x5CCDF0, 0x5CF0F0, 0x5CB880 … | ARMORPLATE adds to the armour in the penetration roll, LUCKANGEL to the Destiny chance against hits (combat.md); others `[?]` |
| 17 TIMESTOP | 0x5CCDF0, 0x5A0A80 | the other side skips turns (spells.md, "Time Stop") |

## Script bugs found on the way (s35)

Fixed in s36 by game-fixes `spell_scripts` (corrected lines in `mods/game-fixes/src/spells.rs`), except where
"not fixed" says otherwise. Rig s36 = Quick Start party, Zoltan casting at power 7 by a memory-written SPELL order
in a random encounter, fix off and on.

- **Hold Monsters (53), Hold Beasts (116), Hold Undead (117)**: `ADDCND(CASTEE,PARALYSIS,DEGREE)`. PARALYSIS is
  the resistance constant 16, which as a condition is **CURSED**: these spells curse instead of paralysing
  (spell 161 Paralysis writes PARALYZED, 22). Their `EFX(CASTEE,PARALYSIS,…)` lines, and the same line in Hold
  (205), Beholden (198) and Dragon Control (214) (which add BEHOLDEN), set Curse's message word instead. Every
  other script puts EFX on the condition its ADDCND just added, so the fix gives PARALYZED (Hold spells) and
  BEHOLDEN (the other three). Rig: off, two mudwasps Cursed 94/92, Paralyzed 0, Curse's message word 14 (the
  combat text still said "MUDWASP IS HELD!" from that word); on, three earwhiggs Paralyzed 85/85/82, Cursed 0.
- **Mental Law (153), Universal Law (154)**: `BOOST(CASTEE,MENTAL,…)` gets MENTAL = 5 (the resistance), no
  skill category is 5: mental skills are never boosted (Universal Law still boosts martial and physical). Fix:
  the number 3. Not cast on the rig.
- **Aquagenesis (182)**: `PACKBYTES(0,MARINE)` = low byte of 0 | (13 >> 8) = 0 (0x517C20 is the two unpack
  helpers 0x517C60 `& 0xFF` and 0x517C70 `>> 8` ORed, the wrong way round for packing), so SUMMON gets kind 0
  and says nothing happens: the spell never summons. Fix: `SUBCRITTER=MARINE*256` (type 0 = any, subtype 13;
  0x5BCCE0 filters on a type or subtype only when it is non-zero). PACKBYTES has no other caller in the scripts.
  Rig: off, SUBCRITTER 0, nothing summoned; on, SUBCRITTER 3328 and six Sandfleas joined the party's side (the
  view's caption became "Sandfleas 6/6", and they fought the earwhiggs next round). Both runs showed "ZOLTAN CASTS
  AQUAGENESIS / NOTHING HAPPENS" and no "… APPEAR!" line (`@GENERAL` 46..48) was captured. s44: the "NOTHING
  HAPPENS" is the cast check's result 2 (SPELLDAT flag bit 22, "only in water", spell-window.md 0x5BA190), which
  0x5BA4D0 prints and then goes on to the targets and the effect regardless; rig s44 on land (environment 1):
  "ZOLTAN CASTS AQUAGENESIS / NOTHING HAPPENS / HYDRA" and a Hydra group joined the fight. Not changed (open
  question in the s44 lane notes: enforce the terrain or drop the message).
- **Summon Elemental (109), Summon Hellspawn (111), Summon Undead (112)**: `RAND(1,100)<SPELLSKILL+MODIFIER`
  is `(RAND < SPELLSKILL) + MODIFIER`; for a caster of the matching type MODIFIER = skill/2 > 0, so the allied
  summon always succeeds. Harmless for others (MODIFIER 0). The matching type is a monster type, so only monster
  casters are affected (a character's type byte is its class). Fix: brackets round `SPELLSKILL+MODIFIER`.
- **Ventriloquism (178)**: `NOT(SAVEVS(…)) & ATTRIBUTE(CASTEE,IQ)>15` is `(NOT(…) & IQ) > 15`, at most 1:
  never true, the spell always takes its ELSEIF branch (text 049 only, no confusion, no fear). Fix: brackets
  round the comparison; the parser takes them (Mindflay 127 and Psyonic Blast 172 ship
  `IFTHEN((ATTRIBUTE(CASTEE,IQ)<20))`). Rig with the targets' base IQ set to 50: off, "MUDWASP DOES NOT BELIEVE
  ILLUSION!", no script variable set, Confusion and Fear 0; on, the first branch ran on all three earwhiggs
  (Confusion 11/18/17, Fear 21/36/23).
- **Crypt Clarion (17), Comet of Doom (45)**: `NOT(SAVEVS(…)) | ATTRIBUTE(CASTEE,IQ)<20` is `(NOT(…) | IQ) < 20`:
  the save is ignored, the effect lands iff IQ < 20 (IQ 19 or less; the `| 1` never lifts it past 19). Fix:
  brackets (effect lands on a failed save or IQ < 20; when monsters cast them, party members with IQ ≥ 20 can
  now be hit too, on a failed save). Comet of Doom's description (SPELLTXT 45) ends "Less intelligent monsters
  will be unaffected by this portent", the opposite of `| IQ<20`; by user decision (s37) its line follows the
  description since s38: `IFTHEN(NOT(SAVEVS(CASTEE,MENTAL,FULLSAVE)) & (ATTRIBUTE(CASTEE,IQ)>19))`, a failed
  save **and** IQ 20 or more. Crypt Clarion's description (SPELLTXT 17) says nothing of intelligence, so it keeps
  "failed save or IQ < 20" (Ventriloquism's `& IQ>15` agrees with its own text). Rig s38 (one ?Flower?, IQ set
  to 10, Mental 3, Zoltan's Sorcery set to 100, power 7): base, Comet landed (Confusion 54, Fear 18); fixed,
  "?FLOWER? DOES NOT BELIEVE ILLUSION!" (the ELSE text), Confusion 0. Rig s40 (Zoltan, skills 100, power 7,
  targets' Mental set to 3): fixed, a target with IQ 50 → landed (Confusion 46, Fear 24), IQ 10 → the ELSE text,
  nothing added; fix off (`spell_scripts = false` on the s40 build, three ?Worm?s with IQ 50, 10, 50 in one cast) → only the IQ 10
  one hit (Confusion 55, Fear 28), the two with IQ 50 "DOES NOT BELIEVE ILLUSION!".
- **Crypt Clarion, Devil Wind (31), Dread (39), Comet of Doom, Ventriloquism**: `RESIST(CASTEE,FEAR)`: FEAR is
  condition 10, as a resistance **Cold**: the fear these spells add was cut by the target's Cold resistance. No
  fear resistance exists. Fixed since s38 (user decision s37): the lines read `RESIST(CASTEE,MENTAL)` (MENTAL's
  first keyword entry is the resistance 5, which RESIST wants; Ventriloquism's description names "the resistance
  of the monsters to mental attacks", and the Hold spells read MENTAL for the same reduce-by-resistance step).
  Rig s38, Dread on a ?Flower? with Cold 90 and Mental 3: base, the script variable `RES` = 90 (Cold), the
  resisted part cut from 14 to 2; fixed, `RES` = 3 (Mental), the resisted part 18 kept (`DEDUCT` 18).
- **Death Cloud (123)**: `ISRACE(CASTEE,GOLEM)`: GOLEM is type 26, no race has that number: never true (the
  type test `ISTYPE` was meant, as Suffocate has it). **Suffocate (106)**: `ISSUBTYPE(CASTEE,ELEMENTAL)` tests
  subtype 24, ROBOT, which its line before already excludes: elementals are not excluded (`ISTYPE` meant). Fix:
  `ISTYPE` in both. Not cast on the rig, nor were Hold Beasts/Undead, Hold, Beholden, Dragon Control, Mental and
  Universal Law, the Summon spells, Crypt Clarion and Comet of Doom: same kinds of line as the three checked.
  Beholden, Hold and Dragon Control now show "IS HELD!" on a beholden target (by the pattern of every other
  script; never seen in play before, since the text sat on Curse).
- **Summon Elemental (109), Summon Undead (112), Summoning II (150)**: after the allied roll fails, a second roll
  **below** the skill brings the summons in hostile (`IFTHEN(RAND(1,100)<SPELLSKILL)` then
  `SUMMON(…,FOE(CASTER))`), so the better the caster, the likelier the backfire; Summon Hellspawn (111) and
  Aquagenesis (182) backfire when it is **above** the skill. Fixed since s38 (user decision s37): the three get
  `>` (Summon Undead `RAND(1,25)>SPELLSKILL`; Summoning II has the same `IFTHEN(RAND(1,100)<SPELLSKILL)` line
  twice, allied roll first, so only its second occurrence changes: `spell_scripts` rows carry an occurrence
  number). Rig s38, Zoltan casting in a random fight with Sorcery set to 1 (so the allied roll always fails;
  SPELLDAT 112 difficulty 0, never fizzles), power 3, three Summon Undead casts per run: base DLL and this
  branch with `spell_scripts = false`, nothing summoned (the old backfire roll `RAND(1,25)<1` never passes);
  branch with the fix, the first cast brought a hostile "XOMBI" group in (VERSUS: ?WORMS? 3/3, XOMBI 1/1; the
  next two added none), log line `IFTHEN(RAND(1,25)>SPELLSKILL)`. Rig s40 (three casters with every skill 1,
  monsters held asleep and paralyzed each round): round 1 brought the Tomb Guardians (group 2) and a Vampire Bat
  (group 3), the third cast "NOTHING APPEARS!"; round 2, all three "NOTHING APPEARS!" with 4 of 6 monsters: the
  three-group limit of 0x5CA6A0 (SUMMON above), the game's own off-by-one (game-fixes `monster_groups` since s42). Casting alone, Zoltan was put to sleep, stunned
  and killed after his first summon and never cast again. s38's two empty casts (two groups only, so not the
  cap) stay unexplained `[?]`: a disabled caster, Magic run out (Summon Undead at power 3 costs 36; Quick Start
  Zoltan has 7) or the 1-in-25 roll failing; its frames were not kept. Summoning II (s40): skills 100, power 7 → six Silver Dragons on the party's
  side (count capped at 6); skills 25 → one backfire, a hostile Earth Golem, the other two casts fizzled.
- **Summon Elemental (109) never runs its script** (base game, not the mods): SPELLDAT 109 has target type 6
  (byte +9; Summon Undead, Summoning II, Hellspawn and Aquagenesis have 8). For type 6, 0x5BA900 sets the target
  block's +0x10, and 0x5BB090 then calls the special-spell handler 0x5C10E0 (by spell id, as for Recharge and
  Astral Travel) instead of the script; 0x5C10E0 has no case for 109 (0x6D), so it falls to its default,
  "NOTHING HAPPENS" (`@GENERAL` 8). Rig s38 (base, `spell_scripts` off and on, Sorcery 1 and 30): "ZOLTAN CASTS
  SUMMON ELEMENTAL" and nothing else, no script run logged. The default draws its line through 0x6118B0 with no
  pause after it (the summon's own texts wait 1000 ms through 0x5A2340), so the next combatant's line replaces it
  at once: s40 took frames about 0.3 s apart and the line never showed `[?]` (that it is drawn at all).
  Its SPELLDAT cost (+7) and school (+8) are 0, flag bit 14 (not learnable) is set, no spellbook circle and no
  SPELLGRP group has it, and SPELLTXT 109 is "<No Description>": an **item spell**. The **Sack Of Elementals**
  (item 766) INCANTs it (+0x5C, power 3, use kind 2 in combat, skill Invocation, 3..9 charges), the twin of the
  Sack Of Evil (765), which INCANTs Summon Hellspawn (target kind 8, works). "The Krell Foozle" (801) has it in
  its INCANT byte too (power 7) but no use kind, so it never casts. The sack is in no map hoard (`ITEMCHECK 766`
  Count 0), no shop stock seen and no monster record; it is in SUPERMIX.DBS table 5, row 10 (index 27): the random
  treasure 0x4FD820(table, level) picks one id per row among indices max(level−3, 1)..min(level+3, 30)−1, called
  through 0x571F00 (the TAKE ITEM / LEAVE ITEM window 0x5720C0) by the scene-script command 0x68 (table, level)
  (0x57C620), so a scripted find with table 5 at level 25..30 can give it (which scripts do `[?]`). The item's
  INCANT (0x56E7B0) builds its target block with the same 0x5BA900 and reads 0x5B3290 itself, so the fix covers
  it; the sack itself was not used on the rig (no save holds one). Players can get it: a plain bug. **Fixed (s40)** in
  `spell_scripts`: the target-kind getter 0x5B3290 gives 8 (summon) for spell 109 where the data has 6, so the
  cast takes the summon path and its script runs. Rig s40: fix off (`spell_scripts = false`), "AGATHA CASTS
  SUMMON ELEMENTAL" and nothing else; fixed, skills 100, power 7: four Earth Titans joined the party's side (log "Summon
  Elemental cast as a summon (target kind 6 -> 8)", then the script's corrected lines). Every other spell of
  target kind 6 has a case in 0x5C10E0 except **Revealer Mist (90)**, fixed in s42 the same way with kind 4
  (below).

- **Rainbow Rays (84, s54; community B22 "heals instead of damaging", 2019 and 2021)**: its first line is
  `RESULT=ADDCND(CASTEE,HITPOINTS,DAMAGE)` where every other damage spell writes `-DAMAGE`: the target gains the
  damage the cast line reports ("… DAMAGE n!") and can never be killed by it. The positive lines in Energy Bolt,
  Leaping Sparks and Lightning Bolt sit inside `CASE(ELECTRICAL)` (electrical creatures are healed on purpose), so
  only Rainbow Rays is wrong. **Fixed** in `spell_scripts`: `-DAMAGE` (unit test `rainbow_rays_damages`). Checked against the data (the
  shipped script, pack entry 3023, has exactly that line under `"RAINBOW RAYS"`), not cast: s54's walk to a random
  encounter never left two or three squares of the Quick Start start (trees and the "not sure you want to go
  wandering" message in the way), so no fight came. The patcher logs each corrected line at its first cast.
- **Rainbow Rays Arcana (item 718) crash on scribing (2019-01-01 report: "ASSERT FAILED! 'Miniitem.cpp' Line 67",
  worked after dropping the tome and picking it up)**: not a bug of the current build. The developer answered the
  next day that a tome taken from a hoard with quantity 0 was the likely cause and that the next update handles
  it. In the current exe, 0x53F750 (take one from a stack, Miniitem.cpp line 67 = 0x43) asserts only that the id
  is non-zero, lowers the quantity only when it is above 0 and clears the record at 0. Scribing (0x56E7B0, kind 1)
  calls it after a successful roll. Rig s54 (Quick Start): a planted tome 718 with quantity 0 (charges 1,
  identified) used by Zoltan, Agatha and Galen: "IS NOT IN <NAME>'s SPELLBOOK" (text 1,0xD: shown when the class
  mask test 0x550720 (class record byte +0x677) fails, 0x5B3250(spell) is 11 and character flag +0x18 bit 22 is
  clear; a quantity-1 tome the same); with that bit and Arcanum (+0x219) 100 poked on Zoltan, two "FAILED TO SCRIBE SPELL" (power 60) and then "LEARNED "RAINBOW RAYS"": spell bit set (+0x35D), the
  tome gone, no assert, no crash. Nothing to fix.

## Target kinds (s42)

SPELLDAT +9, read through 0x5B3290. What the code does with each, which is not always what the `@TARGET` labels
say (4 is labelled ROW, 5 ENEMIES):
- 0x5BA900 fills the target block (nine dwords, all −1 first, 0x5B2BA0): [0] a combatant, [1] a side, [3] a group
  (+0x31 of a combatant; the party's are its four pairs of characters, 1..4), [4]..[7] the special, persist,
  summon and illusion marks. Kind 3 sets the ordered target (+0x39D) or the other side and group +0x3A1; **kind 4
  sets only the other side**; kind 5 the other side and group +0x3A1 (−1 if none); on a backfire 3 → the
  caster, 4/5 → the caster's own side.
- The targeted loop of 0x5BB090 tests every combatant with 0x5BC140: each set field must match (side +0x18 bit 3,
  group +0x31, monster id +0x20 for [8]), then 0x5BC9D0 (+0x18 bit 8 clear, then +0x18 bit 0 weighed against
  the spell's 0x5C37D0, presumably alive against a spell for the dead `[?]`). No concealment test. So kind 4 = **every combatant of the other side**,
  kind 5 = one group of it. Rig s42: monsters casting Detect Invisible (kind 4, `EFFECTED = 100`) reached all
  eight party members.
- The monsters' spell choice 0x5C95A0(combatant, category) picks a spell from the monster's SPELLGRP row (group =
  monster id; 16 entries: spell, category +0x10, cast verb +0x20, power min +0x30 and max +0x40, rolled by 0x569DE0),
  lowers the power until the Magic pays (0x5B4210), then picks a target only for kind 1 (a comrade), 3 (0x5D2590(…,
  4, current target)) and 5 (0x5D2590(…, 4, 0), its group into +0x3A1). 0x5D2590 runs the concealment test
  0x5C4B30, so with no visible target the order is dropped. Kinds 4 and 6 need no target.
- **Cast verbs (s45):** the +0x20 byte is an `@SPELLTAG` entry. 0x5B9580 copies (spell, power, verb) triples;
  actions 4/5 (0x5C9D50 category 4, 0x5C9F80) store the verb in +0x3E1 and their line 0x5B9AA0 prints it, but
  0x5C95A0 (categories 5..10, 13) drops it and the SPELL line 0x5B97D0 prints SPELLDAT +0. Almost every entry is
  1 (CASTS), also where SPELLDAT has a better verb (Finger of Death POINTS, Summon ... CONJURES); seven
  category-7 entries name the monster's own: Crusher Brother (74) Dread 39 YELLS, Dark Fairy (75) Enchanted Stones 73 INVOKES,
  DreamDuster (86) Insanity 194 and Confusion 21 SING, Brain Rot 15 BLOWS KISS, Siren (204) Charm 18 SINGS, Torpedo-Bot (220)
  Magic Missile 67 FIRES CANNONS. game-fixes `spell_scripts` (the same 0x5B993A stub as the 0 → 1 fix): in
  combat, for a monster, the verb of the first entry of its row (the combat object [0x6C36B8] + 0x1FE table, the
  one 0x5C95A0 reads) with this spell in categories 5..10, when it is 2..56; otherwise SPELLDAT's. Lines without
  `[des]` ("[sub] SINGS") don't name the spell. Rig s45 (row forced): Earwhigg "?WORM? SINGS"; fix off
  "@SPELLTAG" (Insanity) and "?WORM? CASTS CONFUSION"; a verb-1 entry of Finger of Death still "POINTS".
- **Revealer Mist (90)** gets kind 4 (s42): it reveals, so it must not need a visible target (kind 5 would, through
  0x5D2590), Detect Invisible next to it in the monsters' lists has 4, and Destroyer Vortex and Earthquake are
  kind-4 clouds too. Its cloud is stored with group −1 (0x5BD240) and recast on the whole side at each round end
  (0x5BD4D0 reads side and group as signed bytes; rig s42: a round-end run at DIMINISH 50). Its script sets
  no `EFFECTED`, so each run reached one member; `spell_scripts` adds `EFFECTED = 100` (s43, docs/re/spells.md). 0x5BD4D0's end test
  after a recast indexes the group table with that group, so for a −1 group it reads the entry before the first;
  how long kind-4 clouds last `[?]`.
- Monster action numbers (the monster record's list at +0x45, read by 0x5C7EC0; the switch in 0x5C80D0): 11 casts
  from category 7, 12 from 9, 13 from 6, 14 from 10 (all from the SPELLGRP row of the monster's id), and **15 a
  counter-spell**: SPELLGRP rows serve twice, categories 1..10 for the monster of that id and **category 13 for
  the spell of that id** (127 rows have one), the monsters' answer to it: Invisibility (81), Shadow Phase (94),
  Blur (131) and Phantasmal Cloak (166) → Detect Invisible, Revealer Mist, True Seeing; Silence (95) → Cure Light
  Cond, Cure Paralysis; Shrill Sound (6) → Sonic Shield (164) ... The Psychopomp (monster 182; actions 11, 5, 15,
  11, 5, 9 in MONSTERS.DBS +0x45) also has Revealer Mist in its own category-7 list.
- **Counter-spell choice 0x5BAC70** (s42): 0x5BB090 first records every cast of a party member in a ring of eight
  0x26-byte records at the combat object's +0x206 (0x5BAB40: spell id, power, the target block; the oldest
  dropped when full). 0x5BAC70 lists the used entries, draws one (0x4DA700 returns the drawn element), and asks
  0x5B9580 for that spell's row in category 13, one of which (0x4A6EA0) is cast with its rolled power; an empty
  ring means no cast. **Bug:** at 0x5BAD81 it reads the loop counter [ebp−0x84] (8 after the loop) instead of the
  draw [ebp−0x88], so it took the byte just past the ring as the spell: on the rig always 6 (Shrill Sound), so
  monsters answered every party spell with Sonic Shield. **Fixed** in `spell_scripts` (s42): the displacement
  byte 0x7C → 0x78 (six bytes checked). Rig s42 (a fight's ring set to Invisibility and Silence, the monsters'
  action forced to 15, Magic 999): fix off, all 15 choices over five rounds Sonic Shield (164); fixed, ten
  choices over five rounds from both rows: Detect Invisible ×2, Revealer Mist ×2 (Invisibility), Cure Paralysis
  ×4, Cure Light Cond ×2 (Silence). So Revealer Mist mostly reaches play as the answer to the party's
  Invisibility, Shadow Phase, Blur or Phantasmal Cloak.
