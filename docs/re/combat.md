# Combat formulas, armour, resistances, conditions (2026-12-08)

Static trace of build 3.0.0.0 (Grimoire.exe, the current Steam build) plus the data pack, for the review-screen
help mod: what an attack, the armour values, the resistances and the conditions really do, with the routines that
compute them. Not run in game; every claim below is read from the code unless it says "data" (a pack value).
Timing of rounds is in `combat-timing.md`; saves and the casting path in `spells.md`; orders in `orders.md`.

Conventions: `rand(n)` = 0x496450, a uniform roll 1..n (0 when n < 1); `d100` = 0x4FDFA0 = rand(100);
`NdS` = 0x569CD0(N, S), N rolls of 1..S summed. `clamp(lo, hi, v)` = 0x419830. `pct(a, b)` = 0x41DD50 = a × b / 100
(integer). Character record = game object [0x6C34B0] + i × 0x43C (party i = 0..7); monsters in combat use the
same record layout. Text groups (runtime ids, table at file 0x2B3654): 9 EQUIP, 10 HITLOCS, 0x12 CONDITIONS,
0x15 RESISTANCES, 0x16 SKILLS, 0x1D MELEE. Skill numbers are the `@SKILLS` order (1 Alchemistry … 35 Accuracy,
41 Shield, 42 Hand-to-Hand); attribute numbers the `@ATTRIBUTES` order (1 IQ … 7 Agility … 11 Destiny);
condition numbers the `@CONDITIONS` order (1 Hitpoints … 30 FizzleField); resistance numbers the `@RESISTANCES`
order (1 System … 16 Paralytic). Attack modes (`@ATKTYPE`, 0-based in the code): 0 BASH, 1 JAB, 2 SWING,
3 LASH, 4 THROW, 5 SHOOT, 6 MELEE (the frenzy mode, offered only with Berserking), 7 USE.

## Findings at a glance

- Armour (TAC) never lowers damage; it only decides whether a hit gets through. Damage is weapon dice only (no
  Strength bonus); Strength × Vitality is the "strike" that beats parries and armour.
- Review labels: TAC total, NAC race, BAC class, CAC conditions, IAC items, MAC magic. No DAC in this build.
- **Bug: condition modifiers land on the wrong stats** (0x5F14F0): e.g. Encumbrance halves Constitution instead
  of Speed and Agility, Berserk gives +75 System resistance instead of Strength and Speed ×1.5, and conditions
  17..30 overwrite skill flag bytes (Disease makes Ancient History known, Charm can make Alchemistry unknown …).
  Seen on the rig (s36); game-fixes `condition_modifiers`.
- **Evasion does nothing** (its only use is unreachable, 0x5C4AA0): a retreating combatant (+0x18 bit 8) is never
  a valid target at all; the unreachable test would have let an attacker strike it when the retreater fails
  rand(Agility + Evasion) ≥ attacker's Agility. Fixed outright by game-fixes (s38, `je` → `jmp` at 0x5C4AC5;
  rig: monsters held retreating with Evasion 0 were never hit on the unchanged game, and were hit with the fix).
- **Concealment check inverted** (0x5C4B30): an attacker who passes the IQ/Agility test against an invisible,
  blinking or hidden target may *not* target it; one who fails may. Rig s36: monsters held hidden 250 took
  damage, hidden 1 none. Fixed by game-fixes `concealment` (rig: the reverse).
- Any Curse, or Encumbrance ≥ 60 %, loses every turn (save against the empty resistance slot 0; only a past
  Irritation fills it). game-fixes `curse_encumbrance_turns` (s38): the empty resistance counts as 100, the
  turn is lost with a chance of the condition's percent. Silence only stops talking (and monsters' spells), not
  party casting; game-fixes `silence_blocks_spells` (s38, s39) stops a silenced party member's SPELL and Autoheal, in and out of combat.
- Encumbrance capacity is 150 % of Strength (not Constitution); Metabolism is not read by the upkeep at all.
- Hit locations: for most races the piece struck is the Lower armour (named "Chest"), on weak rolls the Upper;
  Head, Arms and Feet armour is never the piece struck. Names (race table) don't match the slot checked.
  game-fixes `hit_locations` (s38): party members are struck by a fixed spread, named by slot (step 9).
- METABOL.DBS rows are 45 bytes but read with a 44-byte stride (live records match stride 44, s36). game-fixes
  `metabol_rows` (s38) reads 45-byte rows and refreshes party members' delays at game start (since s42 all
  thirty, as creation sets them: Hitpoints 200 − CON and Vitality CON, the rest from the table).
- Iron Hands / Ninjitsu / Berserking give extra *sets* of attacks (0x5F0540); the Berserk branch reads inverted:
  Fixed outright by game-fixes (s38, `jne` → `je` at 0x5F064A; rig: sets per round, below at Berserking).
- The weapon's to-hit bonus counts twice (game-fixes `weapon_to_hit_once`, s38: once, inside the cap); some
  condition to-hit "penalties" in the data are positive.

## Getters a mod can call (all thiscall, ECX = character record)

| Value | Call | Formula |
|---|---|---|
| attribute n (1..11) | 0x5F0280(n, 0), ret 8 | base byte +0x195+4n, plus signed item modifier +0x198+4n; then × percent +0x196+4n and × percent +0x197+4n (each only if non-zero, unsigned bytes); Lycanthrope form (+0x18 bit 11, set by 0x59AE60 for a party member with condition 24): IQ, Wisdom, Fellowship, Devotion ÷2, Strength, Constitution, Speed, Agility ×2; Vamphyr weakness (+0x18 bit 12, 0x59AFF0, race 13): all ÷2; clamp 0..200 |
| skill n (0..49) | 0x5F0020(n, 0), ret 8 | 0 unless flag byte +0x20C+4n has bit 0 or 1 (known); else clamp(0, 200, three signed bytes +0x209, +0x20A, +0x20B (+4n) summed); +0x20A+4n holds item bonuses (0x5F3B40, each item adds def +0x17 to skill def +0x16, clamp 0..100) |
| resistance n (1..16) | 0x5F0DC0(n), ret 4 | see Resistances |
| condition n current | 0x5EFFF0(n), ret 4 | signed word +0x40+0xB·n (minimum +0x42, maximum +0x44) |
| condition n percent | 0x5F13F0(n), ret 4 | current × 100 / maximum (0 if either is 0) |
| TAC (total armour) | 0x5F0870(), ret 0 | clamp(−125, 125, NAC + BAC + CAC + IAC + MAC) |
| to-hit bonus | 0x5F07B0(), ret 0 | clamp(0, 40, +0x3C (unsigned) + +0x3D + +0x3E + +0x3F) |
| strike force | 0x5F0BC0(), ret 0 | 0 if Strength or current Vitality is 0, else clamp(10, 200, Strength × current Vitality / 100) |
| can do capability c | 0x5F3EC0(c), ret 4 | see Conditions (capability gate) |
| attacks per round | +0x33 after 0x5F03F0() | max(1, 2 × Speed / 100) |

Party effects (spells that last for a side) are read by 0x5BD9E0(effect, side) on the combat object (ECX =
[combat +…], side = +0x18 bit 3 of a combatant): the `PERSIST` constants of `spells.md` — 2 TRUESEEING,
12 DEFLECTION, 13 MIRRORMIRAGE, 14 ENCHANTWEAPON, 15 MYSTICSHIELD, 16 ARMORPLATE, 17 TIMESTOP, 19 LUCKANGEL,
20 SCARAB.

## Attacks per round (0x5CCDF0, 0x5D34E0)

The round loop 0x5CCDF0 takes combatants in initiative order. One who has orders (+0x18 bit 6), is not lost to a
condition this turn (0x5CD400, see Conditions) and whose enemies have no Time Stop running acts:
- 0x5D34E0 sets the counts. A party member (+0x18 bit 1): 0x5F03F0, 0x5F0440, 0x5F0540; a monster: its data
  (0x549B60: monster def +0x42, +0x43, +0x44, +0x59). Any order other than FIGHT (and FIGHT with the USE mode)
  gets 1 attack and no extra attacks.
  - **Attacks** +0x33 = max(1, 2 × Speed / 100): 1 below Speed 100, 2 at 100–149, 3 at 150–199, 4 at 200.
  - **Extra attacks** +0x34 = max(1, 4 × Speed / 100), taken with a chance +0x35 = 80 × min(100, B + 2 × level
    (+0x2E, level `[?]`)) / 100 percent, B by class (+0x2C): Assassin 60, Jester 50, Berserker 25, Templar 20, Metalsmith 20,
    Pirate 20, all others 10.
  - **Sets** +0x36 (0x5F0540, recomputed every round), how many times the whole sequence repeats (1 + sets):
    - both hands empty (0x5F3880): if Ninjitsu (skill 3) > 0 and an Agility check against d50 passes
      (0x5F1260(7, rand(50))), 4 × min(100, Ninjitsu) / 100 (0..4);
    - something in the left hand (+0x331) and not Berserk: Iron Hands (40) i > 0 gives 4 × clamp(1, 100,
      rand(i)) / 100 (0..4);
    - something in the left hand and Berserk (condition 13): with Berserking (25) > 0 nothing (`jne` at
      0x5F064A); with Berserking 0, an Agility check against d50 gives 1..2 (0x49A260(1, 2)), a failed one 0.
      The branch reads inverted (it rolls rand(Berserking) when Berserking is 0) `[?]` intent.
    - The `MATKS` spell keyword writes +0x36 too, but for party members 0x5F0540 overwrites it each round.
- Per set, the extra attacks join when the capability 0x1B holds (+0x34 and +0x35 non-zero, Vitality ≥ 25 %,
  not petrified, unconscious, asleep, paralysed, beholden, morphed, encumbrance ≤ 90 %, not retreating) and
  d100 < +0x35 + the side's ENCHANTWEAPON value, or the side has SCARAB or LUCKANGEL running (then always).
  Text "[sub] GETS EXTRA ATTACKS!" (MELEE 55). Attacks stop when the attacker can no longer act (0x5F3EC0(0x10)).
- Each swing is 0x5CEAA0(character, index, extra) → FIGHT (order +0x399 = 1) → 0x5CF0F0(character, hand). The
  right hand (slot 6) swings, except that an extra attack (or a monster's odd swing) uses the left hand when it has
  an attack mode (+0x38B > 0), and the left hand is used when the right has no mode (+0x37D < 1).

So a FIGHT order swings (attacks + extra if lucky) × (1 + sets) times.

## One melee or missile attack (0x5CF0F0)

`A` = attacker, `T` = target. Item definitions come from 0x4280A0(id) (`items.md`); the swinging item is the
hand slot (+0x2DD + slot × 0xC, slot 6 right, 7 left), the item bar, or the natural attack (+0x2D1); its 8-byte
record has a flags dword at +4 (bit 10 or 23 = counts as magic, bit 23 also "blessed" `[?]` name, bits 11–13
sharpening charges, bits 17–19 poison doses).

1. **Skill used** `sk` = A's skill 0x5F0020(item def +8); THROW always uses Throwing (47), SHOOT the launcher's
   +8. The skill number is kept in [ebp−0x108] (0x5CF6D1: 0x2F for THROW, mode 4; 0x5CF6F6 / 0x5CF72A: def +8 of
   the swinging item, the launcher for SHOOT, for the other modes) and is the one pushed with "Hit Monster" (33) at 0x5D1AF4 and with
   "Slayed Monster" (12) at the kill (read s78; on the rig the kill named the same skill as the hits). THROW and SHOOT add Accuracy (35). Halved in the MELEE mode or while A is Berserk (condition 13).
2. **Target** (+0x39D): it must be alive, not retreating (0x5C4AA0), visible to A (0x5C4B30) and in the ordered
   distance band (0x5C4C90, 0x5C4CD0: its group's distance +0x31 ≤ the attack's reach); otherwise, or when A's
   +0x18 bit 21 is clear, 0x5D2590 picks another. Concealment check 0x5C4B30: for each of T's Invisibility (25,
   test attribute 1 IQ, bonus = A's side TRUESEEING), Blink (23, Agility, same bonus) and hidden value (+0x3AD,
   IQ), A tests the attribute against the value (0x5F1260: pass if rand(attribute + bonus) ≥ value); **a pass
   makes T an invalid target** (`je` at 0x5C4C72 returns 0 on a pass). As coded an attacker who sees through the
   concealment must pick someone else, one who does not may attack it. Inverted (Detect Invisible's text, SPELLTXT
   32: invisible opponents are "seen and struck" once revealed); rig s36 confirmed both ways on monsters held at
   hidden 250 and 1; game-fixes `concealment` turns the `je` into `jne`.
   0x5C4AA0 (retreat): a combatant with +0x18 bit 8 returns 0 (never a target) before its Evasion test (thiscall on
   the target: 0x5F1260(7, attacker's Agility, target +0x3B1), a pass also 0), so the test never runs. Callers:
   the attack (0x5CF78A) and the target picker 0x5D2590 (0x5D2654) only. Bit 8 is set when a combatant
   retreats (0x5CDB68, 0x5CDBFD; monster groups 0x5C8EB1) and cleared at 0x5D38FF. game-fixes (outright, s38)
   turns the `je` at 0x5C4AC5 into `jmp`: a retreater that can act (capability 6) is struck when it fails
   rand(Agility + Evasion) ≥ the attacker's Agility; one that can't act stays a target.
3. **Shield** (order SHIELD, `orders.md`): if T is shielded (T +0x3BD = a guard whose target is T):
   - T guarding itself, able to (capability 0x14): T's deflection pool (step 7) gains T's Agility + T's Shield
     skill (41); line "[sub] DEFENDS [tgt]".
   - another guard G: A makes an Agility check against G's Shield skill (0x5F1260(7, Shield)); **if A fails**,
     G becomes the target ("DEFENDS"), else "FAILED!". G with Shield 0 never intercepts. G was never asked
     whether it can act (B18: a dead, asleep or paralysed guard still took the blows); game-fixes (outright, s44)
     tests G's capability 0x14 first at 0x5CFA98 (the self path's own test) and leaves the blow on T if it fails.
     Rig s44 (Kull SHIELDing Agatha with Shield 100, Kull asleep, worms forced to melee): unfixed, every bite
     "KING KULL DEFENDS AGATHA"; fixed, the worms bit Agatha; fixed with Kull awake, he still DEFENDS. Death is in
     every capability (alive bit) by the code; a memory-made death did not hold on the rig `[?]`.
4. **Attack roll.** Score `H` = A's Agility + to-hit bonus (0x5F07B0, 0..40) + `sk` + A's side ENCHANTWEAPON
   value + 32 if the weapon's bit 23 is set + weapon def +0x27 (signed) + weapon def +0x29 if the weapon slays
   T (def +0xE = T's class/type +0x2C, def +0xF = T's subtype +0x2D, def +0xD = T's race +0x2A, or for a monster
   def +0xC = its monster id +0x20) + the distance table 0x68D058[T distance][mode]; at least 1. Roll `a` =
   rand(H).

   | T distance (+0x31) | BASH | JAB | SWING | LASH | THROW | SHOOT | MELEE |
   |---|---|---|---|---|---|---|---|
   | 0 | +20 | 0 | +25 | +25 | +10 | 0 | +30 |
   | 1 | +10 | 0 | +20 | +20 | 0 | 0 | +20 |
   | 2 | 0 | −10 | 0 | 0 | −5 | −5 | −20 |
   | 3 | 0 | −25 | −10 | 0 | −10 | −10 | −30 |
   | 4 | 0 | −30 | −30 | 0 | −20 | −15 | −40 |

   Note the weapon's +0x27 is counted twice: once here and once inside the to-hit bonus (+0x3F is the sum of all
   equipped items' +0x27, 0x5F3B40), the latter capped with the rest at 40. 0x5F3B40 runs for monsters too
   (call at 0x54A248, monster creation; rig s38: a flower's +0x3F was its weapon's 25). game-fixes
   `weapon_to_hit_once` (s38) hooks the add at 0x5CFC40: when the attack's item record is one of the attacker's
   own equipment slots (+0x2DD + 12·s, s 0..10) the direct add is dropped, so the weapon counts once, inside the
   cap; natural attacks (+0x2D1) and item-bar items keep it.
5. **Missile screens** (THROW or SHOOT with a non-magic missile): T's side DEFLECTION value v: if `a` < v the
   missile bounces (`@GENERAL` 44) and the screen loses NdS of the weapon's dice (0x5BDC50); T's MissileShield
   (condition 29) value v: if `a` < v it is blocked (`@GENERAL` 41) and the condition ends.
6. **Protection** (condition 26) on T: T's word +0x167 names a class/type (low byte) and a subtype (high byte);
   if A matches either and rand(Protection value) ≥ `a`: "[tgt] PROTECTED FROM [des]", no hit.
7. **Dodge.** If T can dodge (capability 6: Vitality > 0, not petrified, unconscious, asleep, paralysed,
   beholden, not held +0x3B9) the defence is rand(the higher of T's Speed and Agility), else a flat 10. **Miss**
   if `a` < defence, or if T needs a magic weapon (+0x18 bit 7), E = ENCHANTWEAPON + 32 × weapon bit 23 is 0,
   and the weapon (for SHOOT the ammunition: def word bit 1 or record bit 23) is not magic ("[tgt] MISSED?"). On a miss A's weapon
   skill may learn ("Missed Monster", 11) if a Wisdom check against rand(250) passes.
8. **On a hit:** A's Invisibility ends ("BECOMES VISIBLE"). T may wake: Sleep (8) if T "saves" vs Mesmeric
   with attack = its Sleep value and bonus 100 (0x5F0F10; almost always), Paralysis (22) vs Paralytic bonus 50,
   Petrification (21) vs System bonus 25, Beholden (6) if its beholder is gone or T's Willpower < rand(Beholden).
9. **Hit location** s = 0x5F3280(A's Agility, `sk`) on T: r = rand(`sk`) + rand(Agility); among slots 1..4
   (loop bound at 0x5F3319) the last whose location chance (byte +0x2D9 + 0xC·s) is ≥ 100 − r, else the slot
   with the largest chance. The name shown is byte +0x2DA + 0xC·s (`@HITLOCS`). For party members both come from
   the race row of GPC.DBS (0x552A90, data: race × 0x5F, chances at +0x35.., names at +0x2D..): for a Human
   slots 1..4 are named Leg, Lower Body, Upper Body, Chest with chances 30, 60, 100, 90. The armour used in
   step 11 is the item in **equipment** slot s (1 Head, 2 Arms, 3 Upper, 4 Lower), so the name and the armour
   piece differ `[?]` intent. Worked through the rule: with chances 30, 60, 100, 90 (every race but Barrower
   and Giant) slot 3 always qualifies, so the result is slot 4 when r ≥ 10 and slot 3 otherwise: the Lower
   armour (shown as "Chest") almost always, the Upper ("Upper Body") on r < 10, Head and Arms never. Barrower
   (10, 50, 80, 70): slot 4 at r ≥ 30, else slot 3. Giant (70, 100, 40, 30): slot 4 at r ≥ 70, slot 3 at
   60..69, else slot 2 (Arms). Feet (slot 5) is never hit.
   The slot headers are 12 bytes from +0x2D9 + 0xC·s (chance, `@HITLOCS` id, ...) in front of each slot's item
   (+0x2DD + 0xC·s); the ids are 1-based as `rsf.py group HITLOCS` lists them (rig s38: a Human party member's
   slot 4 shows id 34 "Chest"). The only caller is the attack (call at 0x5D11D4, result at [ebp−0x13C]); the
   slot then picks the armour (0x5D161C, item word +0x2DD), wears it (0x5D1B1D..0x5D1B80, +0x2E1 bits 14..16)
   and names it (0x5D1BAA, +0x2DA). game-fixes `hit_locations` (s38) hooks the call and the name read: for a
   party member struck (+0x18 bit 1) the slot is Upper 30 %, Lower 30 %, Arms 15 %, Feet 15 %, Head 10 % (CRT
   rand 0x62C42A % 100) and the name is that slot's (`@HITLOCS` Head 20, Arm 1, Upper Body 48, Lower Body 26,
   Foot 16); monsters keep the game's slot and their own body-part names.
   **Rig s40 (log-based, game-fixes `hit_log` developer key, Quick Start in Briarpatch Woods, party held
   asleep, HP held):** option on, 37 blows on party members: Head 5, Arms 4, Upper 13, Lower 7, Feet 8; 11
   damage lines, every one named by its slot (Head, Arm, Upper Body, Lower Body, Foot), 26 "NO PENETRATION!".
   Option off, 27 blows (all asleep): the game's slot 3 ("Upper Body") 24 times, slot 4 3 times; 6 damage lines,
   21 "NO PENETRATION!" (slot 3 so often, against "Lower almost always" above: the flowers' r = rand(`sk`) +
   rand(Agility) probably stays below 10 `[?]` not measured). Unchanged game (game-fixes off, combat at 100 %): a sleeping Galen hit, "GALEN
   AWAKENS!", then "UPPER BODY 13 (97%)". So a sleeping party member does get the damage line; s38's missing
   lines were most likely "NO PENETRATION!" (step 11, the game's rule) or a line the next one replaced: the box shows the
   attack, "HIT!!" and one more row, and each later line (AWAKENS, the damage, "IS DISEASED") takes that row,
   which at fast-combat's 400 % lasts 0.25 s.
10. **Deflection** (only if T holds something: the left-hand item if its type def +6 is 3 = shield, else the
    right-hand item): pool D = [step 3 self-guard] + T's Deflection (14) if T can act (capability 0x10) + (mode
    < 6 only) the held item's def word +0x36 + 2·mode. Strike `P` = A's strike force (0x5F0BC0: Strength ×
    current Vitality / 100, 10..200) + rand(`sk`) + E (ENCHANTWEAPON + 32 × weapon bit 23) + (SHOOT: ammunition
    +0x27 and slay +0x29) + the table
    0x68D0F8[distance][mode]; at least 1. **Deflected** if rand(D) > `P` (no line, sound 8 `[?]`). Then A's
    Iajitsu (16): if rand(Iajitsu) > item def +0x1A + 1 and the item's def word bit 12 is set, T's item is
    destroyed (0x53F540) and Iajitsu learns ("Shattered Weapon", 23).

    | distance | BASH | JAB | SWING | LASH | THROW | SHOOT | MELEE |
    |---|---|---|---|---|---|---|---|
    | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
    | 1 | 0 | +20 | 0 | 0 | +20 | +40 | +20 |
    | 2 | −5 | +10 | 0 | 0 | +10 | +30 | +10 |
    | 3 | −10 | 0 | 0 | −15 | 0 | +10 | 0 |
    | 4 | −15 | −10 | 0 | −20 | 0 | +10 | 0 |

11. **Penetration.** Armour R = T's TAC (0x5F0870) + T's side ARMORPLATE + (mode < 6) the def word +0x36 + 2·mode
    of the item in T's equipment slot s. **No penetration** if rand(`P`) < rand(R): "NO PENETRATION!", no
    damage. Armour never reduces damage; it only stops whole hits.
12. **Damage.** One sharpening charge of the weapon is used. Dice N = weapon def +0x2B, +1 if the weapon slays T,
    is sharpened, or (SHOOT) the ammunition is sharpened; sides S = def +0x2C. Damage = NdS, plus for SHOOT the
    ammunition's own +0x2B d +0x2C. Then:
    - **Backstab**: if A is concealed (capability 0x17: hidden +0x3AD, Blink, Invisible, or encumbered ≥ 90 % `[?]`
      the last looks like a slip) and T is not (capability 0x18) and rand(T's Agility) < rand(Backstabbing):
      Backstabbing learns ("Backstabbed Foe"); a second such roll gives +2 × damage ("TRIPLE DAMAGE!!"), else
      +damage ("DOUBLE DAMAGE!!").
    - **Hand-to-Hand** weapons (skill 42, natural attacks): + 0x569D50(Ninjitsu, 4N, S) + 0x569D50(Iron Hands,
      8N, S); in MELEE mode also + 0x569D50(Berserking + `H`, 2N, S). 0x569D50(c, n, S) makes n tries, each
      adding 1dS when rand(c) > d100.
    - Other weapons in MELEE mode: + 0x569D50(Berserking + `H`, 2N, S), "BERSERK +n DAMAGE!"; Berserking learns
      ("Berserker Hit") when it added anything.
    - At least 1. The weapon skill is passed "Hit Monster" (33), which no skill's reason list holds, so a hit never trains (s78). The armour piece at slot s loses one "(F+n)"
      charge (flags bits 14–16). T takes it through 0x5F17E0(−damage, 1, side LUCKANGEL) (Destiny, below).
      Line "[location] [damage] ([HP %]%)", or "NO PENETRATION!" if T is immune to hitpoint loss, or "DESTINY
      PREVAILS!". A's damage total +0x3C1 grows.
13. **Crafted poison** (weapon doses, bits 17–19 > 0, T alive): T saves vs Toxin with attack `sk`; if not,
    Poison (17) + 3 × doses ("[tgt] POISONED BY CRAFT!"), else "SAVES VERSUS POISON!". One dose is used either way.
14. **Lethal Blow** (27): if the weapon def word +0 has bit 15 set, or A is an Assassin (14) or Jester (10)
    attacking with a natural weapon and Lethal Blow > 74; and Lethal Blow > 0, T alive, rand(Lethal Blow) > T's
    HP % after the hit, and T fails a System save (attack Lethal Blow, bonus HP %): T loses its whole
    pre-hit hitpoints (Destiny may still save) — "CRITICAL BLOW!!"; Lethal Blow learns ("Critical Hit"). Balance
    options (mod `lethal-blow`): lethal-blow.md.
15. **Kill:** A's kill count +0x3C9 grows, the weapon skill learns ("Slayed Monster", 12); a magic-only target
    clears the weapon's bit 23.
16. **Item spell:** weapons with a spell (def +0x5B + k, power +0x60 + k, k = 2, or 3 when slaying) cast it on T at
    skill 100 (0x5BB090), for thrown, shot and jabbing attacks, and other modes when def word bit 4 is clear.

Monsters attacking the party run the same routine with their own record: attributes, skills and the natural
attacks come from the monster data (0x549BD0; NAC = sum of the per-slot natural armour, 0x5F0810), attack
counts from monster def +0x42..+0x44, +0x59.

**Destiny** (0x5F17E0, hitpoints): when a hit would take HP from above 0 to 0 or less, chance c = Destiny
(0x5F14B0 = attribute 11) + the side's LUCKANGEL value; if d100 < c the character loses one point of base
Destiny (+0x1C1) and a second d100 < c cancels the damage, otherwise HP is left at 1 ("DESTINY PREVAILS!"). The
same chance prevents Petrification (21) and Lycanthropy (24) from starting. Death clears condition flag bit 0 of
+0x18 and the conditions Curse, Lycanthropy, Disease, Blindness, Poison, Paralysation, Petrification (0x5F2370).

## Training events (2.77, mod `training`, combat.rs)

Where the attack (and the retreat test) gives the training mod its combat events. Every site is a `call` the mod
points at a stub that makes the game's own call (so registers, flags and the stack after it are the game's) and
looks at the attack's frame: A = [ebp+8], T = [ebp−0x3C], mode [ebp−0x19C] (0-based, 4 THROW, 5 SHOOT). Each
event is for a party member only (+0x18 bit 1) against a foe (not a party member). Bytes checked at each site.

- **Dodge** (step 7): the miss block starts at 0x5D0D0C with a sound, `call 0x402FEA` (cdecl) at 0x5D0D31. The
  block is entered when the defence [ebp−0xD0] > the attack roll [ebp−0xCC], or for the needs-a-magic-weapon miss
  (flag [ebp−0x21A]). The defence is a flat 10 when T can't dodge (capability 6 fails), else the larger stat's
  roll; the two rolls [ebp−0xDC] (rand(Speed)) and [ebp−0xE0] (rand(Agility)) are zeroed before the capability
  test. The event: defence > roll and a roll was made (either roll non-zero) → T's Evasion, "Dodged Blow" (32).
- **Deflected** (step 10): the Deflected block starts at 0x5D148C with `push 1; push 8; call 0x402FEA` (the call
  at 0x5D1490). Nothing in the frame says what went into the pool [ebp−0x10C], so the mod re-asks: Deflection was
  in it when T can act (capability 0x10, as at 0x5D11FA) and has Deflection; Shield was in it when T guards itself
  (T +0x3BD = T's id, T +0x39D = T's id, capability 0x14: the self path 0x5CF9ED..0x5CFA24). The SHIELD guard
  that took the blow ("DEFENDS", 0x5CFAB8 puts the guard [ebp−0x44] into [ebp−0x3C]) trains Shield
  too when it parries (s81; before, only the self-guard did). It is told apart at the Deflected block: A +0x39D
  (written at 0x5CF8B0; s78 read it as 0, s81 read it right every time) is the aimed-at character's id, not T's,
  and [ebp−0x44] = T's record; with no guard looked up [ebp−0x44] holds the frame fill 0xCCCCCCCC. A party attacker whose blow a foe deflected gets Iajitsu's try (R_PARRY_TRY, 40) when its Iajitsu is
  above 0; the shatter roll follows as before (0x5D1569 learns Shattered Weapon 23 on a shatter).
- **Fist bonuses** (step 12, Hand-to-Hand branch, natural attacks with skill 42 [ebp−0x108] = 0x2A): Ninjitsu's
  dice `call 0x404B88` (0x569D50(Ninjitsu, 4N, S), thiscall on the dice object [ebp−0x31], `ret 0xC`) at 0x5D1920
  and Iron Hands' at 0x5D1952; their sum goes to [ebp−0x128]. The event: every fist hit that gets here
  (both calls are unconditional in the branch) → A's Ninjitsu and Iron Hands, R_FIST_HIT (42), one point in four (s116; before,
  only when the call returned more than 0, which came more often the higher the skill: 2.129). The Berserking dice at 0x5D1992 / 0x5D1A01 are left alone.
- **Ranged kill** (step 15): the kill's learn call (weapon skill, Slayed Monster 12) `call 0x4073BA` at 0x5D1FEB
  (A's kill count +0x3C9 has just grown). With mode THROW or SHOOT → A's Accuracy, R_RANGED_KILL (41), then the
  game's learn (its AL goes to [ebp−0x224]).
- **Rig s78** (fight spot, Quick Start party with the seven skills poked to 50, monsters held at 300 HP, Kull
  and Tryst in the front rank, Tryst retreating with Evasion 50, Kull guarding himself): per 6-round fight 7..19
  dodges, 0..2 Deflection parries, 1 Shield parry, about 7 Ninjitsu and 7 Iron Hands bonuses in 8 rounds (Galen
  bare-handed), 1 retreat save, 1 sling kill (Lucia). No Iajitsu try seen: foes given a knife and a shield parried
  no party blow in those rounds (seen s81, below). Points not measured (the core hook was not merged into this lane).
- **Rig s81** (fight spot, scratch memory pokes). *Iajitsu:* a flower with Deflection 200 and item 811 (fragile,
  SAVE 10) in its right hand, the party's Iajitsu 50: 7 tries, 1 point each; the 3 parries with item 811 held also
  shattered it, 3 more points (counter 0 → 1 → 4); class 3 counter 5 → 0, base 50 → 51 on the sixth point.
  *Guard:* Kull (back rank, Shield 100, Deflection 200, Speed and Agility 1) SHIELDs Agatha, eight hummingbirds
  aimed at Agatha: 37 blows taken and parried by Kull in 5 rounds, 37 Deflection points, 0 Shield points.
  With the fix (worms, 3 rounds a case): guarding Agatha 9 parries, 9 Shield points; worms aimed at Kull himself
  7 parries, 0 Shield points; Kull shielding himself 7 parries, 7 Shield points (base 50 → 51).
- **Retreat save** (0x5C4AA0, with game-fixes' retreat fix): the Evasion roll `call 0x403CD8` (0x5F1260(7,
  attacker's Agility, retreater +0x3B1), thiscall on the retreater, `ret 0xC`) at 0x5C4B0A; non-zero = the
  retreater passed and is no target. 0x5C4AA0 runs from the attack's own test of its ordered target (0x5CF78A)
  and from the target picker 0x5D2590 (0x5D2654), which the attack calls (0x5CF85E) whenever that target is not
  valid or A +0x18 bit 21 is clear, and which nine sites outside the attack also call (0x5C8269 .. 0x5CA548, order choice `[?]`). After a pass
  in the attack's own test the picker rolls the same retreater again, so only the picker's roll decides the blow.
  The event: a pass in the picker called by the attack (return addresses 0x5D2659 and 0x5CF863 on the frame
  chain) for the retreater that was the attack's ordered target (the attack's [ebp−0x3C], set at 0x5CF76B) →
  its Evasion, R_RETREAT_SAVE (43). Other retreaters the picker skips are not counted (they were not aimed at).

## Armour values on the review figure (widget 0x421F00)

The figure draws, per equipment slot 1..9 (labels `@EQUIP`: Head, Arms, Upper, Lower, Feet, Prime, Alter, Ring,
Adorn; positions 0x67AB14), the slot's armour byte +0x2DB + 0xC·slot and, when non-zero, "(F+n)" with n = the
slot record's flags bits 14–16. Two columns of totals (strings at 0x67AD58..6C): top left TAC, IAC; lower left
NAC, BAC, CAC, MAC. There is **no DAC** in this build (no such string in the exe or the texts).

| Label | Field | What it is | Set by |
|---|---|---|---|
| TAC | 0x5F0870() | total: clamp(−125, 125, NAC + BAC + CAC + IAC + MAC) | sum |
| NAC | +0x37 (signed) | natural armour of the race | 0x552A90 (creation): GPC.DBS race row short +0 (data: 0 Aeorb, 5 Durendril, 10 most, 12 Rhattu and Vamphyr, 16 Saurian, 20 Feyfolk and Naga, 22 Drake); monsters (0x549BD0 at 0x54A21E): 0x5F0810 = sum of the slot bytes +0x2DC + 0xC·slot (slots 1..10; 1..5 from `MONSTERS.DBS` bytes +0x5B, +0x5D … +0x63, one per body part), stored as a byte **with no clamp** (see below); 0x59D970 case 3 sets 125 for party members `[?]` (a cheat) |
| BAC | +0x38 | base armour of the class | 0x552A90: GPC.DBS class row (+0x671 + class × 0xDB) short +0 (data: 20 Jester and Assassin, 10 Warrior, Ranger, Rogue, Templar, Berserker, Metalsmith, Pirate, 0 casters and Bard) |
| CAC | +0x39 | conditions | 0x5F14F0: sum of CONDMODS word +0x54 over active conditions (data: Curse +50, Paralysation +125, Petrification +175), clamp ±127 |
| IAC | +0x3A | items | 0x5F3B40: sum over all 11 slots of the per-slot value; slot value = item def +0x25 (signed) + the slot's "(F+n)" charges, clamp ±125; the running total is clamped to ±125 after every slot too, so it cannot wrap |
| MAC | +0x3B | magic | spell keyword `MAC(target, n)` (0x5148A0) stores the low byte of n, no clamp; every upkeep pass (0x5F3080) keeps 90 % of it |

**Byte overflow (B17, s55).** TAC itself cannot wrap: 0x5F0870 sums the five signed bytes as ints and clamps.
The forum reports (2017-12..2018-03: IAC turns negative above 127, TAC shows 0) were about IAC; the best real gear
per slot (`RPGITEMS.DBS` +0x25 by location: NecroHelm 26, Golden Gauntlets 18, Golden Armor 56, Mithril Greaves
32, Seven Leagues 20, Stone Fists 20, Diamond Luna 64, Acme Service 18, Havoc Seed 25) sums to 279 before forge
levels, and the current build stores 125 (clamped per step, above). Two parts still wrapped in this build:
- **Monster NAC.** 14 of the 256 `MONSTERS.DBS` records have body-part armour summing above 127: Astral Stalker
  308 (kept as +52), | White Owl 495 (−17), Zurggoth 180 (−76), Minotaur 170 (−86), Library Policeman 160
  (−96), Leviathan 154 (−102), Necrospawn 152 (−104), Dragon Tyrant 132 (−124), Blood Leech and Wrokwyrm 130
  (−126), Kraken, Storm Dragon, Silver Dragon and Q'Orl 128 (−128). Rig s55 (Quick Start, every record's parts set to 60, 40, 40, 20, 10 in memory, a random
  encounter): fix off NAC −86 and TAC −86 on each worm; fix on NAC 127, TAC 125. What it did in play: the
  penetration roll draws rand(R) with 0x496450, which returns 0 for R < 1, so a monster whose TAC came out at or
  below 0 (and has no armour items) was never stopped by armour; at TAC 125 a strike-60 blow is stopped 76 % of
  the time. The Astral Stalker's 308 came out positive (52), still far below the clamp.
- **MAC and MTHAC from Bless (11).** Its script sets both to max(PERCENT(POWER × 14, SPELLSKILL), 100), so at
  least 100 and above 127 from power 7 with casting skill 131 (power 6: 153, power 5: 183; skill 0..200 from
  0x5F0020; SPELLSKILL is the class's casting skill, whatever the spell's book). Reachable: Litany trained to its
  base cap 100 + Holy Heater (+10, shield) + Psi Garland (+25, head) = 135 → INCREASE 132 at power 7, stored
  −124; Sorcery 100 + Wizard Cap or Hood (+10) = 110 stays below unless a spell adds to the skill (+0x20B). Skill 196 would store −60: negative magic armour, and to-hit bonus 0x5F07B0 = clamp(0, 40, …) loses
  everything. Whether `MAX(INCREASE,100)` was meant as a cap (MIN) is `[?]`; the script is left as it is. Item
  Bless casts (Holy Symbol 3, Lavaliere Of Swords 2, Holy Heater 3) stay at 100. Chilling Touch's
  `MAC(CASTEE,-POWER*14)` (Crystal targets only) wraps only from power 10, which no party cast reaches. Bless's
  target kind is 1 (comrade, order +0x39D = party index + 1). Rig s55 (fix on, Zoltan's Sorcery raised to about
  154 in memory, power 7, on himself): four upkeep passes later MAC 81 and MTHAC 81 (127 → 114 → 102 → 91 → 81)
  while the unsigned Soul magic resistance read 97 (150 → 135 → 121 → 108 → 97), so INCREASE was about 150 and
  the cap held it at 127; unfixed it would have stored −106. The unfixed cast itself was not seen on the rig
  (the fix-off run aimed the order at a monster group, which gave no effect).
- `game-fixes` `armour_overflow` (s55) hooks 0x5F0810 (sum capped at 127) and the two keyword handlers 0x5148A0,
  0x514880 (n saturated to −127..127).
- **Review figure:** every armour value is drawn by 0x4FC170(v, 3) = `sprintf("%0*i", 3, v)`: three digits with
  leading zeros, a minus sign for negatives (−60 → "-60"), wider numbers as they are. The same getter serves the
  review figure (0x4223E9), combat's penetration (0x5D15D6) and a sort by TAC (0x4EE9C0).

What armour does: only the penetration roll of step 11 (rand(strike) < rand(TAC + ARMORPLATE + the hit slot's
item value for that attack mode)); no damage reduction. The per-slot numbers on the figure are what the slot adds
to IAC; the per-mode value the hit slot adds again (def words +0x36.., one per BASH, JAB, SWING, LASH, THROW,
SHOOT) is not shown. Each penetrating hit on slot s costs one "(F+n)" charge there (lowering IAC by 1).
Higher AC is better. The penetration contest is two uniform rolls, rand(X) < rand(Y): exactly (Y − 1) / (2X) when
Y ≤ X, and 1 − (X + 1) / (2Y) when Y ≥ X. So with strike 60 and armour 30 a hit is stopped 24 % of the time, with
armour 60 49 %, with armour 120 75 %; never always.

## Resistances (0x5F0DC0, saves 0x5F0F10)

**Value** 0x5F0DC0(n), thiscall, ret 4 (bytes per resistance at +0x1C5 + 4n):
1. base +0x1C5 (unsigned) + item modifier +0x1C6 (signed; 0x5F3B40 adds def +0x14 of every worn item whose def
   +0x13 names this resistance, clamp ±127);
2. × the condition percent +0x1C8 if non-zero (unsigned; but see the Conditions bug: the percents land on the
   wrong resistances);
3. + the magic part +0x1C7 (unsigned; set by the spell keyword `RESMAGIC(target, n, value)` 0x5152F0, 90 % kept
   per upkeep pass by 0x5F3080);
4. + v × skill / 100: Sonic, Mental, Mesmeric × Meditation (31); Luma × Astral Vision (7); Toxin × Mephistics (30)
   (skills go to 200, so up to ×3);
5. halved in Vamphyr weakness (+0x18 bit 12). No cap here.

**Save** 0x5F0F10(type, attack, bonus), thiscall: attack < 1 → saved; resistance ≥ 240 → always saved; else
saved unless rand(resistance + bonus) < attack. After a save: Meditation learns on Mental ("Resisted PsiSpell")
and Mesmeric ("Resisted Hypnosis") saves; a party member then makes a Constitution check against a roll of
50..200 (0x49A260) and, passing it, gains **+1 base resistance permanently** if the value is below 60 (and below
the race's own limit for one type: GPC race byte +0x5C names it, short +0x5D the limit, 0x553200; other types
100).

**Who calls the save (s78, for the training mod's Astral Vision):** 0x5F0F10 is reached only through its thunk
0x407ED2, from 24 sites: the spell save gate 0x5BB750 (0x5BB84C; ECX = the target [ebp+8], the caster is
[ebp+0xC], type/attack/bonus from the spell, 0x5BB090 runs it per target of a targeted spell), the spell-script
keywords `SAVEVS` (0x515194, ECX = the CASTER/CASTEE copy at 0x6C3E9F + t × 0x3EB) and `SAVREDUCT` (0x5154EE,
always the CASTEE copy 0x6C428A), the melee attack 0x5CF0F0 (0x5D0EBB, 0x5D1083, 0x5D1126, 0x5D1D9A; 0x5D1EBC
is Lethal Blow's System save), turn loss 0x5CD400 (2), control 0x5C4670 (5), the controller's hold 0x5DAA50,
condition side effects 0x5F2D70, waking 0x5F2FF0, and 0x56E7B0, 0x57C620 (map event), 0x586170, 0x586400,
0x5F70F0, 0x5F7230 `[?]` (not read). Only the gate's call is "a spell cast at this character": the training mod
counts that one.

**Damage spells** use resistance as a percentage in their scripts: `RESIST(target, type)` is the value,
`REDUCE(d, r)` (0x515450) = d − d × r / 100 (not below 0), `SAVREDUCT(d, type, attack, full)` (0x515480) =
after a successful save d − d × full / 100 × clamp(1, 100, resistance) / 100. Fireball, for example: a quarter
of the damage is never resisted, three quarters are cut by Fire resistance % (all of it at 100 or more), then
+1..3. Which spells use which save (SPELLDAT byte +1, data): System 14 (Black Plague, Crushing Hand, Hailstorm,
Knockout, Slow, Life and Vitality Drain, Disintegrate …), Death 11 (Death Gaze, Finger of Death, Banish Undead,
Holy Word, Polymorph …), Sorcery 8 (Magic Missile, Silence, Fizzle Field, AntiMagic, Magic Drain …), Sonic 1
(Shrill Sound), Mental 9 (Confusion, Dread, Mind Flay, Nightmare, Psyonic Blast …), Mesmeric 9 (Charm, Sleep,
Phantasm, Rainbow Rays …), Luma 3 (Blinding Flash, Solar Flare, Midnight Sphere), Toxin 4 (Poison, Deadly
Poison, Venom, Toxic Vapours), Fire 4, Cold 8, Air 4 (Stinking Cloud, Suffocate …), Aqua 2, Earth 3 (Flesh to
Stone, Earthquake …), Caustic 3 (Acid Cloud, Insect Swarm, Irritation), Galvanic 3 (Lightning Bolt …),
Paralytic 4 (Paralysis, Hold Monsters/Beasts/Undead). Code paths with fixed types: Lethal Blow (System),
crafted poison (Toxin), waking on a hit (Mesmeric, Paralytic, System), keeping control under Confusion,
Insanity, Berserk (Mental) and Charm, Lycanthropy (Mesmeric) (0x5C4670), and the condition saves listed under
Conditions.

**Review bar** (0x5642B0): the value clamped to 0..100 on an 84-pixel bar, so the bar is full at 100 although
saves keep improving up to 239 and 240 is immunity. Four marks after it (characters `-`, `.`, `+` at 0x68C5E8):
the item modifier's sign, `+` when a magic part is present, `+` when a condition percent is set (even one that
lowers the value) and `-` in Vamphyr weakness.

## Conditions

**Storage.** Condition n has an 0xB-byte slot at +0x40 + 0xB·n: +0 current (signed word), +2 minimum, +4
maximum, +6 step delay, +7 countdown, +8 a byte kept at 90 % per pass `[?]` use, +9 a word (cleared when the
value reaches 0; Morphed keeps its form 0..2 there; Unconscious, Sleep, Petrification, Paralysis and the
turn-loss conditions use it as the text id of the "can't act" line). The pack table CONDMODS.DBS (code data
0xD entry 0, 0x4970C0; 0x65 bytes per condition, data) holds per condition: attribute percents (words at
(attr − 1) × 2), resistance percents (words at 0x14 + 2·res), an AC word +0x54 and a to-hit word +0x56, the
turn-loss save type +0x58, the side-effect threshold +0x59, the turn-loss threshold +0x5A, immunity masks (race
word +0x5B, class/type dword +0x5D), default minimum +0x61 and maximum +0x63 (100 for conditions 5..30 except
Blink 24), and up to six side effects (condition +0x36.., save type +0x3C.., dice count word +0x42.., sides
+0x4E..).

**Changing a condition** 0x5F17E0(delta, n, bonus) (thiscall, three arguments): refused (returns 1) if the
character's race (+0x2A) or class/type (+0x2C) bit is in the immunity masks; else the value becomes
clamp(minimum, maximum, current + delta) and, when it changed, 0x5F14F0 recomputes the condition modifiers.
Hitpoints, Petrification and Lycanthropy onset go through Destiny (above); returns 2 then.

**Modifiers while active** (0x5F14F0): CAC (+0x39) = sum of the AC words, the to-hit part +0x3E = sum of the
to-hit words (data: Fear +50, Curse +50, Poison +50, Blindness +10; positive, so these *raise* the to-hit bonus,
which is capped at 40 in total) `[?]` sign intended. **Bug (as coded, seen on the rig s36): the attribute and
resistance percents land on the wrong stats.** The loop writes the smallest non-zero percent of condition n into
+0x197 + 4·n and +0x1C8 + 4·n (index register = the condition, not the attribute or resistance: the loads at
0x5F160F/0x5F1634 and 0x5F167F/0x5F16A4 feeding the old-value reads and the stores at 0x5F163D and 0x5F16AD read
[ebp−0x20], the condition loop variable; the attribute and resistance loops use [ebp−0x24] and [ebp−0x28]). So
with the pack's data:

| Condition | Meant (CONDMODS) | What the code changes |
|---|---|---|
| Encumbrance | Speed, Agility ×50 % | Constitution ×50 % |
| Beholden | Mental, Mesmeric ×50 % | Mesmeric ×50 % |
| Unconscious | Speed, Agility ×1 %; all resistances ×25–50 % | Agility ×1 %; Luma ×25 % |
| Sleep | Speed, Agility ×1 %; all resistances ×25–50 % | Fellowship ×1 %; Toxin ×25 % |
| Fear | IQ 75, Willpower, Strength, Speed, Agility 50 %; Mental, Mesmeric 75 % | Metabolism ×50 %; Cold ×75 % |
| Confusion | IQ, Wisdom, Willpower 50 %, Agility 75 %; Mental, Mesmeric 50 % | Destiny ×50 %; Air ×50 % |
| Irritation | IQ, Strength 80 %; Caustic 75 % | Aqua ×75 %; resistance slot 0's magic part +80 (see Losing the turn) |
| Berserk | Strength, Speed 150 %, Agility 75 %; Mental 50 % | System +75 (magic part); Earth ×50 % |
| Nausea | Willpower 75, Strength 60, Speed 40, Agility 50 % | Death +40 (magic part) |
| Blindness | Luma 200 % | Galvanic ×200 % |
| Curse | Speed, Agility 50 %; all resistances 25 % | Sonic +50 (magic part); Paralytic ×25 % |
| Poison | Strength, Constitution, Speed, Agility 50 %; System 80 % | Mental +50 (magic part); the racial skill's flag byte |
| Charm | IQ, Wisdom 25, Willpower 1, Devotion 50 %; Mental 40, Mesmeric 50 % | Mesmeric +1 (magic part); Alchemistry's flag byte |
| Disease | Willpower 80 … Agility 40 %; System, Toxin 50, Paralytic 75 % | Luma +25 (magic part); Ancient History's flag byte |
| Insanity | Mental, Mesmeric 20 % | Ninjitsu's flag byte |
| Petrification | Speed, Agility 1, Metabolism 10 %; most resistances 150–200 % | Fire +1 (magic part); Arcanum's flag byte |
| Paralysis | Speed, Agility 1 %; Paralytic 25 % | Cold +1 (magic part); Archery's flag byte |
| Blink | System 110 % | Assaying's flag byte |
| Invisibility | Luma 100 % | Axe&Scimitar's flag byte |
| Morphed | Willpower 25 … Metabolism 10 %; all resistances 20 % | Galvanic +10 (magic part); Slings&Bolas's flag byte |

Conditions 12..28 hit the resistances' magic parts (+0x1C7 + 4·(n − 12), added after the percent, not cleared by
the recompute, decaying 10 % a pass for slots 1..16; slot 0, Irritation's, never decays); conditions 17..30 hit the
skill flag bytes +0x20C + 4·(n − 17) (bits 0–1 known, 2–6 training points, 7 "improved" pending): the value
written is the new percent, or the old byte if that is non-zero and smaller. An unknown skill can so become
"known" (Disease: Ancient History 0x32; Paralysis: Archery 0x19; rig s36), and a known skill whose byte is ≥ the
percent (training points, or bit 7 pending) takes the percent's bits (Charm → Alchemistry 0x28, Insanity →
Ninjitsu 0x14, Poison → racial skill 0x50: unknown; points reset). Blink (110) and Invisibility (100) leave
ordinary bytes alone. These skill writes are never cleared. game-fixes `condition_modifiers` (s36) points the four
loads at the right loop variables (rig: each percent on its own stat, skill bytes untouched). Knock-ons: monsters
use the same routine, so Curse, Sleep and Unconscious now lower their resistances as the data says; Irritation no
longer fills resistance slot 0, the only way past the Curse / Encumbrance turn-loss save (below).

**Over time** (0x5F28F0, called by 0x5A0A80 for every living character that is not petrified, skipped while
side 0 (the party, `spells.md`) has Time Stop running; whenever game time advances: after each combat action through 0x5A0E20 and on exploration turns from
0x5754C0; `[?]` the exact clock). First 0x5F3080: MAC, the magic to-hit, the sets, the magic resistance parts,
the condition bytes +8 and the skills' third bytes keep 90 %; the attribute percents +0x196 move 10 toward 100
(cleared within 10 of it). Then for each condition whose countdown is 0: the countdown restarts at
min(254, step delay + (Vitality only) 12 % of Constitution) and the value moves by max(10 % of the current
value, 2); a condition with a non-zero countdown just counts down:
- up for Hitpoints and Magic always, Spirit when the pass allows it (party +0xA39E, or the caller's bit 12
  `[?]`), Vitality when +0x98 > 0 or +0x18 bit 9 `[?]` (food, rest); doubled with the caller's bit 11 `[?]`;
- never for Petrification and Lycanthropy, nor for Disease and Curse unless the caller's bit 12 `[?]` (a cure);
- down (wearing off) for all others, to their minimum (0).

So a condition of value v loses about a tenth per step (at least 2): from 100 to 0 takes about 30 steps; each
step is (delay + 1) passes. Then, if the condition's percent ≥ its side-effect threshold (CONDMODS +0x59; 0 means
never), 0x5F2D70 applies its side effects, each only if the character fails a save of that type with attack =
the percent (data): Curse (≥ 10 %) → Disease +1d4 (System); Poison (≥ 1 %) → Hitpoints −4d6 (Toxin; a death
marks +0x18 bits 16/17); Disease (≥ 20 %) → Blindness, Insanity, Paralysis, Irritation +2d6 each (System,
Mental, System, System); Lycanthropy's Berserk 4d8 has threshold 0 and never fires. Items with def +0x67 bits
0..3 give +1 (or −1 with bits 4..7) Hitpoints, Spirit, Vitality, Magic per pass. Vitality reaching 0 makes a
Constitution check against d100; failing it adds Sleep 26..50 (0x5F17E0, Vitality case). A fall below 10 % of
the maximum was meant to make it too (the test reads the value just stored); game-fixes fixes it outright (s38).

**Step delay** (0x496F60, at creation): max(10, METABOL.DBS[n × 0x2C + race] + [n × 0x2C + 0xF + class]) (code
data 0xD entry 5, 0x497100; its only reader). The file is 1395 bytes = 31 × 45 and its values line up in 45-byte
rows (a zero, races 1..14, a zero, classes 1..29); the code steps 44 bytes (`imul ecx,ecx,0x2c` at 0x496FA8 and
0x496FC8), so row n is read n bytes early: the race part of row n reads n columns to the left (the first n races
get the previous row's trailing zeros or class values) and the class part reads race or class columns of its own
row. Live (s36, Quick Start records, +0x46 + 0xB·n): Encumbrance delay 50 for a Human class 6 (stride 44: 50;
stride 45: 10), Disease 10 for a Barrower (stride 44: 10; 45: 120). Called at creation (0x4EB450) and for
monsters (0x549BD0). **Creation overwrites two (s42):** right after 0x496F60, 0x4EB450 sets, on its stack copy
of the new record (base CON at +0x1A9), Hitpoints (1) delay and counter = 200 − CON clamped to 100..255
(0x4EBDA7..0x4EBE46) and Vitality (3) delay and counter = CON (0x4EBE4C..0x4EBE93); Spirit (2), Magic (4) and
5..30 keep 0x496F60's values (none of the later creation calls writes +0x5C, +0x72 or +0x10C). So a made
character's Hitpoints and Vitality delays never came from METABOL, and the row bug never touched them. **Writers:**
those two stack stores and the byte store at 0x497012 in 0x496F60 are the only writes of a step delay (the s40
scan of stores to +0x46 + 0xB·n missed the stack copy; s42 objdump scan of byte stores at +0x51/+0x52/+0x67/+0x68
finds no other character-record writer). The Quick Start party (`fast.qst`: the eight records, 8 × 0x43C bytes,
loaded as they are) holds creation's Hitpoints (200 − CON) and Vitality (CON) delays for its CON, Spirit 10 (the
table's), but Magic 10..128 and Charm 39..70, which match no reading of the table `[?]` what produced them.
game-fixes `metabol_rows` (s38): `imul` 0x2C → 0x2D at both sites (creation and monsters), and at each game start
(0x5A3E70: new game, Quick Start, a loaded save) every party member's delays are set to what creation gives a
character made with the fix, the counter cut to the new delay (not reset): 5..30 but 18 in s38; since s42 (user
s41) every row-made delay: 2, 4 and 5..30 get 0x496F60's 45-byte value; Hitpoints (1) and Vitality (3) are left
as they are (s42 call: they never came from the rows, and the game keeps creation's values even when CON changes
later). Rig (s42, Quick Start, and a save made on v1.14.0 then loaded): all 240 delays equal an independent
recomputation (0x496F60 on the METABOL table found in memory, plus creation's two overwrites); counters within
their delays. Quick Start changes beyond s38's: Magic 10..128 → 10..50 (Flint 128 → 45, Agatha 38 → 15, Galen
33 → 10, Tryst 108 → 50, Lucia 38 → 25 faster; Zoltan 10 → 30, about 3× slower; Kull 38 → 40 and Robin Hood
48 → 45 about the same) and Charm 39..70 → 10 (wears off 3.6..6.5× as fast); Hitpoints, Spirit and Vitality
unchanged (already creation's). **Wrap (s40):** the 16-bit sum is stored as a byte, so sums over 255 wrap; that
is the game's code. With the 45-byte rows only monster classes (Insect 19, NonCorporeal 22, Elemental 24, Dragon 25,
Golem 26, Astral 27, Infernal 28) with a race of 1 or more reach it, and no MONSTERS.DBS record (0xAA bytes,
class +0, race +4 as 0x549BD0 copies them; the size inferred from the data `[?]`) has such a pair: nothing wraps
in play. With the game's 44-byte reading Charm wraps for a Warrior who is a Leonar, Durendil or Giant (fixed by
the 45-byte rows for characters made since). The only indexed read besides 0x496F60's own copy into the counter
is the countdown in 0x5F28F0 (0x5F2AC0: reload with min(delay + 12 % CON for Vitality, 254); a step when the
counter is 0); whole-record copies (saves, fast.qst) aside. Metabolism (attribute 10) is read by none of this; no combat or upkeep code reads it by number
(`[?]` what the attribute's description claims).

**Losing the turn** (0x5CD400, before each combatant acts): Unconscious, Sleep, Petrification, Paralysis and
Morphed always; Encumbrance, Fear, Confusion, Irritation, Nausea, Blindness, Curse, Poison, Charm, Disease and
Insanity when the condition's percent ≥ CONDMODS +0x5A and the character fails a save of type +0x58 with attack
= percent (data: Encumbrance 60 % none, Fear 50 % Mental, Confusion 25 % Mental, Irritation 60 % Caustic,
Nausea 30 % System, Blindness 75 % Luma, Curse any none, Poison 90 % Toxin, Charm any Mesmeric, Disease 90 %
System, Insanity 75 % Mental). Type "none" is resistance slot 0: base +0x1C5 (`[?]` presumably 0) plus its
magic part +0x1C7, which only Irritation writes (80, through the bug above) and which never fades (0x5F3080
decays slots 1..16 only). So an Encumbrance of 60 % or more, or any Curse, loses every turn for a character
never Irritated; after an Irritation the save is rand(80) ≥ percent, i.e. (81 − percent) / 80 (as coded).
game-fixes `curse_encumbrance_turns` (s38) replaces the save's two calls here (0x5CD513, 0x5CD55C): for type 0
the turn is lost when d100 ≤ percent (exactly the percent; slot 0 is not read, so an old Irritation's 80 counts
as 100 too, and no resistance growth runs on it); other types go to 0x5F0F10 as before. Monsters pass through
0x5CD400 too and get the same rule.

**Out of control** (0x5C4670; `[?]` where the round uses it): Beholden: the victim acts for its beholder unless
the beholder is gone (the Willpower check there, rand(Willpower) ≥ d100 + Willpower, can never pass);
Confusion, Insanity: Mental save with attack d100 + value; Charm, Lycanthropy: Mesmeric save, same attack;
Berserk: Mental save with attack d50 and bonus = Berserking. A failed save means the character is not under the
player's control this turn.

**Capability gate** 0x5F3EC0(c) (thiscall, one argument; returns 1 or 0; reads only the record: conditions
through 0x5EFFF0/0x5F13F0, +0x18, +0x3B9, +0x3AD): all need +0x18 bit 0 (alive). The action icon greys
action id n with capability dword 0x6B54E0[n] (`action-icon.md`; ids from there and `orders.md`; condition
numbers in the gate: 7 Unconscious, 8 Asleep, 0xD Berserk, 0xF Blind, 0x14 Insane, 0x15 Petrified,
0x16 Paralysed, 0x18 Lycanthrope, 0x1B Morphed `[?]` names of 0xF, 0x14, 0x15, 0x18, 0x1B matched to the
table below, not checked one by one; 8 and 0xD from character.md); callers found
by a scan of every call site:

| Cap. | Used for | Refused when |
|---|---|---|
| 1 (also 8, 9) | Assay (5), Look (6); 0x574A80, 0x5754C0, 0x590A80 | Blind, Petrified, Unconscious, Insane, Asleep, Paralysed |
| 4 | SPELL (7) | Petrified, Paralysed, Unconscious, Asleep, Lycanthrope, Morphed |
| 5 | action 1 and 15 (talking: 0x58EE80 opens the NPC dialogue; 0x5E3460, 0x5DAD00) | Petrified, Unconscious, Asleep, Paralysed, Morphed, **Silenced** |
| 6 | dodging (attack step 7) | Vitality ≤ 0, Petrified, Unconscious, Asleep, Paralysed, Beholden, held (+0x3B9) |
| 7, 10 | USE (11); Autoheal (4) | Petrified, Berserk, Unconscious, Asleep, Morphed, Paralysed |
| 0xC, 0xE | USE POWER (16); action 2 | Petrified, Unconscious, Asleep, Lycanthrope, Morphed, Paralysed |
| 0x10 | FIGHT (3), keep attacking, order validation | Petrified, Unconscious, Morphed, Asleep, Paralysed, held, retreating |
| 0x11 | RETREAT (13) | Petrified, Beholden, Unconscious, Asleep, Paralysed, encumbrance > 90 % |
| 0x12, 0x13 | EQUIP (9), Pick Lock (10) | Blind, Berserk, Petrified, Asleep, Unconscious, Paralysed, Lycanthrope, Morphed, encumbrance > 90 % |
| 0x14 | SHIELD (12) | Blind, Berserk, Petrified, Asleep, Unconscious, Paralysed, Morphed, encumbrance > 90 % |
| 0x16 | HIDE (14) | Blind, Asleep, Vitality ≤ 0, Unconscious, Berserk, Petrified, Paralysed, encumbrance > 90 % |
| 0x17 / 0x18 | concealed / not concealed (Backstab, step 2) | see the attack |
| 0x19, 0x1A, 0x1C | 0x578820, 0x5C80D0 `[?]` | Vitality ≤ 0 (0x1A: < 10 %), Petrified, Unconscious, Asleep, Paralysed, Beholden, encumbrance > 90 % (and others) |
| 0x1B | extra attacks | see Attacks per round |

Silence is in no gate but 5: it stops talking; a party member's SPELL order and cast have no Silence check
(the only other reads: a monster's spell choice 0x5C8680 for monsters flagged def +0x98 bit 16, and the racial
power 0x5B9AA0 for characters with +0x18 bit 23). The SPELL handler 0x590DD0 asks no gate, and the order
check's type 3 tests only the magic. Autoheal (action 4, 0x58F6B0) has no gate call: outside meetings 0x58F500,
in meetings (modes 3, 4) 0x5D86C0; both pick the spell with 0x58F260 (thiscall, party index, `ret 4`, -1 = "NO
HEALING MAGIC") and cast through 0x5B97D0 (calls at 0x58F651 and 0x5D8957). game-fixes `silence_blocks_spells`
(s38; outside combat too since s39, user), for party records (by address in the party array) with Silence > 0:
gates 4 and 10 refuse (SPELL and Autoheal greyed on the icon, SPELL in party-orders lists; since s40 also
SPELL and AUTOHEAL in the icon's right-click list, through 0x595040's disabled mask, action-icon.md; since s42
game-fixes `action_list_grey` greys every entry the gate refuses there, Silence being one refusal), the SPELL handler
calls the "can't" routine 0x58ECB0 (action 7; no line seen on the rig in combat) instead of CHOOSE SPELL, 0x58F260
returns -1 (Autoheal: "NO HEALING MAGIC", nothing cast), 0x5D2D30 clears bit 6 of a SPELL order (presets, saved
plans, SAME AS LAST ROUND, carried-over orders), and the round's SPELL call at 0x5CEBC8 is skipped for one
silenced after ordering (nothing shown). Monsters, items (USE) and the racial power unchanged.

**Other conditions** (no turn-loss or upkeep rule beyond the general ones):
- Beholden (6): controlled by its beholder (above); can't dodge or retreat; ends when a hit lands on the victim
  and its Willpower < rand(Beholden), or the beholder is gone.
- Blink (23, maximum 24) and Invisibility (25): concealment (attack step 2: Blink tested with Agility,
  Invisibility with IQ, both + the attacker side's TRUESEEING; the check reads inverted; game-fixes `concealment` turns it round). Invisibility ends when
  the invisible one lands a hit. Both make Backstab possible. No bar.
- Lycanthropy (24): never wears off by itself (a cure is the caller's bit 12 `[?]`); onset can be stopped by
  Destiny; a party member with it is switched into beast form by 0x59AE60 (`[?]` when) — IQ, Wisdom, Fellowship,
  Devotion halved, Strength, Constitution, Speed, Agility doubled; out-of-control Mesmeric save each turn; no
  SPELL, USE POWER, EQUIP. Its data side effect (Berserk 4d8) never fires (threshold 0).
- Morphed (27): loses every turn; refuses most actions; the form (0..2) is rolled on onset.
- MagicShield (28): in the spell save gate 0x5BB750, against spells of the magic kind (0x5C3750) when the
  side has no MYSTICSHIELD: rand(spell attack) < MagicShield blocks the spell and ends the condition.
- MissileShield (29): blocks a non-magic thrown or shot missile when the attack roll is below its value, and
  missile-kind spells (0x5C36D0) when rand(spell attack) is below it; ends on a block.
- FizzleField (30): on a caster it raises the fizzle chance (fizzle when rand(skill) < difficulty + power +
  FizzleField, `spells.md`); on a target it blocks a spell of kind 0x5C3710 when rand(spell attack) <
  FizzleField and then ends.
- Protection (26): against melee, step 6 (holds when rand(Protection) ≥ the attack roll); against spells
  (0x5BB750) it holds when rand(Protection) < rand(spell attack), the other way round `[?]` intent.

**Review bars** (0x4972B0): 17 bars, conditions 7..22 and 26 (table 0x67DFB0), each 117 pixels × the
condition's percent of its maximum (0x5F13F0); with the usual maximum 100 the bar is the value itself. Blink,
Lycanthropy, Invisibility, Morphed and the shields have no bar.

**Encumbrance** (condition 5, set by 0x5F3510 after every equipment change): capacity = 150 % of **Strength**
(0x5F33F0; not Constitution as the attribute text says), load = total weight (+0x26 = item def +0x22 × quantity
summed by 0x5F3B40) / 10; the condition is 0 up to capacity, then (load − capacity) × 100 / capacity, clamped to
its range (0..100). The level shown (+0x80) is value / 25, 0..3. Effects: any value: the misplaced ×50 %
(Constitution, see the table); 60 % and up: loses every turn; above 90 %: most actions refused.

## Combat skills

Skill values are 0x5F0020(n, 0) (0..200). Where a skill is "rolled", rand(skill) is added to a contest.

| Skill | What it does (code) |
|---|---|
| Weapon skills: Axe&Scimitar 8, Bladesmanship 13, Hammer&Mace 20, Lash&Chain 26, Swordsmanship 29, Spear&Lance 37, Staff&Rod 44, Slings&Bolas 10, Archery 5, Firearms 38 (whichever the weapon's def +8 names; launchers for SHOOT) | `sk` in the attack: added in full to the to-hit score H; rand(`sk`) added to the strike P (deflection and penetration); rand(`sk`) + rand(Agility) picks the hit location; the attack for crafted poison. Halved in MELEE mode or while Berserk. Learns on a kill (12, 3 points) and a miss (11, 1 point, if a Wisdom check against rand(250) passes); a hit passes 33, in no list, and teaches nothing (s78). |
| Throwing 47 | the skill of every THROW attack, whatever the weapon names |
| Accuracy 35 | added to `sk` for THROW and SHOOT (so it counts everywhere `sk` does) |
| Hand-to-Hand 42 | the weapon skill of natural/fist attacks; also unlocks the Ninjitsu and Iron Hands damage below |
| Ninjitsu 3 | with both hands empty: an Agility check against d50 each round gives 4 × min(100, Ninjitsu) / 100 extra sets (0..4) of all attacks; Hand-to-Hand damage + 4N tries of 1dS, each landing when rand(Ninjitsu) > d100 |
| Iron Hands 40 | Hand-to-Hand damage + 8N tries of 1dS (rand(Iron Hands) > d100); with an item in the left hand and not Berserk, 4 × clamp(1, 100, rand(Iron Hands)) / 100 extra sets (0..4) |
| Berserking 25 | MELEE mode exists only with it (0x5F38C0 drops mode 6 at 0); MELEE damage + 2N tries of 1dS, each landing when rand(Berserking + H) > d100 ("BERSERK +n DAMAGE!"), learns on a bonus; bonus to the Mental save that keeps a Berserk character under control. Extra sets (0x5F0540, Berserk with something in the left hand): the branch was inverted, only Berserking 0 got sets (1..2 on an Agility check against d50); fixed outright (s38): with Berserking 1..2 on a passed check, else 4 × clamp(1, 100, d(Berserking)) / 100, none without it. Rig s38 (King Kull, Berserk 50, sets +0x36 sampled each round): unchanged game, Berserking 100 → 0 in 6 rounds, Berserking 0 → 2 once in 4; fixed, Berserking 100 → 1, 2, 3 in 2 rounds, Berserking 0 → 0 in 4 |
| Backstabbing 9 | while hidden / invisible / blinking and the target is not: rand(target Agility) < rand(Backstabbing) → learns; a second such roll triples, else doubles the weapon dice damage |
| Lethal Blow 27 | with a lethal weapon (def word bit 15), or as an Assassin or Jester bare-handed at 75+: rand(Lethal Blow) > target's HP % after the hit and a failed System save (attack Lethal Blow, bonus HP %) kills outright (Destiny may save) |
| Iajitsu 16 | when the target deflects your blow: rand(Iajitsu) > the deflecting item's def +0x1A + 1 destroys it (breakable items, def word bit 12) |
| Deflection 14 | added to the deflection pool while holding a weapon or shield (step 10): deflected when rand(pool) > the attacker's strike P |
| Shield 41 | SHIELD order on an ally: an attacker failing an Agility check against your Shield skill hits you instead; on yourself: Agility + Shield join your deflection pool (needs something in hand) |
| Evasion 21 | stored when a party member RETREATs (+0x3B1) and read by a test in 0x5C4AA0 that could not run (retreating characters were excluded before it); fixed outright (s38): a retreater that can act is struck only when rand(Agility + Evasion) < the attacker's Agility. Rig s38 (monsters held retreating by memory): unchanged game, Evasion 0, 6 worms untouched in 10 rounds; fixed, Evasion 0, a flower 16 → 5 → 0 HP in 2 rounds; Evasion 250, 3 damage in 4 rounds |
| Stealth 12 (HIDE) | HIDE order, only with at least one other side member standing: hidden if rand(Stealth + 2 × members) ≥ d100; then +0x3AD = Stealth + 1 (enemies test IQ against it to see you, and Backstabbing works); learns on success (29) |

There is no to-hit or damage bonus from Strength except through the strike force P (penetration and the
deflection contest): damage itself is only dice.

## Text for players (drafts)

Plain wording, as the code behaves today (where game-fixes changes a behaviour, the text must follow it).
`{x}` = per-character value the mod fills in. Lines kept near 40 characters.

### Armour (review figure)

```
TAC  Total armour {tac} = NAC+BAC+CAC+IAC+MAC
A hit that is not dodged or parried must
still get through: it is stopped when a
roll of 1..(attacker's strike) is lower
than a roll of 1..(TAC + the armour hit,
for that kind of attack). Armour never
lowers damage, it stops whole hits.
Strike = Str x Vitality/100 + skill roll.
```
```
NAC  Natural armour {nac}: your race's hide
(Drake 22, Feyfolk and Naga 20, Saurian
16, most 10, Aeorb 0). Counts in TAC.
```
```
BAC  Base armour {bac}: from your class
(Jester, Assassin 20; fighters 10;
casters 0). Counts in TAC.
```
```
CAC  Condition armour {cac}: from current
conditions (Curse +50, Paralysis +125,
Petrification +175). Counts in TAC.
```
```
IAC  Item armour {iac}: the sum of the
numbers by each slot (item armour plus
its (F+n) reinforcement). Each hit that
lands on a slot uses up one (F+n).
```
```
MAC  Magic armour {mac}: from spells. It
fades: 10% is lost every time game time
passes (each combat action or turn).
```
```
Slot number: the armour this piece adds to
IAC (all pieces count, wherever a hit
lands). The piece struck adds its value
against that kind of attack once more;
for most races that is the Lower piece,
on weak attacks the Upper; Head, Arms
and Feet are never the piece struck.
```

### Resistances

```
{name} resistance {value}
Saves: a spell or effect needs a roll of
1..(resistance + its bonus) below its
attack to land; 240 or more always saves.
Many damage spells also cut their damage
by your resistance as a percentage (100
blocks that part). The bar is full at 100.
A save may raise it by 1 (up to 60).
```
Per type, one extra line (what it is used against):
- System: Lethal Blow, waking from stone, Nausea, Disease, Black Plague, Slow, Knockout, drains.
- Death: Death Gaze, Finger of Death, Banish Undead, Polymorph.
- Sorcery: Magic Missile, Silence, Fizzle Field, AntiMagic, Magic Drain.
- Sonic: Shrill Sound. Raised by Meditation (+{med}%).
- Mental: Fear, Confusion, Insanity, Mind Flay, Dread, keeping control when Berserk. Raised by Meditation.
- Mesmeric: Sleep, Charm, Phantasm, Rainbow Rays, Lycanthrope fits. Raised by Meditation.
- Luma: Blindness, Blinding Flash, Solar Flare. Raised by Astral Vision (+{av}%).
- Toxin: Poison (spells, poisoned weapons, poison damage each turn). Raised by Mephistics (+{meph}%).
- Fire, Cold, Air, Aqua, Earth, Galvanic: the matching elemental spells (Fireball, Cone of Cold, Stinking
  Cloud, Wither, Earthquake, Lightning Bolt …).
- Caustic: Acid Cloud, Insect Swarm, Irritation.
- Paralytic: Paralysis and the Hold spells; also breaking free when hit.

### Conditions (review bars; bar = strength, 100 = full)

```
Unconscious {v}: loses every turn, can't
dodge. Wears off by a tenth (at least 2)
every few game-time steps.
```
```
Sleep {v}: loses every turn, can't dodge.
A hit usually wakes the sleeper. Falling
to 0 Vitality may put you to sleep.
```
```
Silence {v}: can't talk. Stops monsters'
spells; your own casting is not checked
for it in this version. Wears off.
```
```
Fear {v}: at 50+ a Mental save each turn
or the turn is lost. Wears off over time.
```
```
Confusion {v}: at 25+ a Mental save each
turn or the turn is lost; may also act
on its own (Mental save).
```
```
Irritation {v}: at 60+ a Caustic save
each turn or the turn is lost.
```
```
Berserk {v}: attack skill halved, unlocks
the frenzy (MELEE) attack with
Berserking; a Mental save (helped by
Berserking) keeps you under control.
Can't hide, shield, use or equip.
```
```
Nausea {v}: at 30+ a System save each turn
or the turn is lost.
```
```
Blindness {v}: at 75+ a Luma save each
turn or the turn is lost. Can't hide or
shield.
```
```
Curse {v}: armour +50. Never wears off
by itself; at 10+ it may bring Disease
(System save). The game makes a cursed
character skip turns unless it passes a
save it can hardly ever pass.
```
```
Poison {v}: each step at 1+, a Toxin save
or lose 4d6 hitpoints; at 90+ a Toxin
save each turn or the turn is lost.
Wears off over time.
```
```
Charm {v}: a Mesmeric save each turn or
lose the turn; may act for the charmer.
```
```
Disease {v}: never wears off by itself.
At 20+ it may bring Blindness, Insanity,
Paralysis, Irritation (saves); at 90+ a
System save each turn or the turn is lost.
```
```
Insanity {v}: at 75+ a Mental save each
turn or the turn is lost; may act on its
own (Mental save).
```
```
Petrification {v}: loses every turn,
armour +175. Never wears off by itself;
a hit may break it (System save).
Destiny may stop it from setting in.
```
```
Paralyzation {v}: loses every turn,
armour +125. A hit may break it
(Paralytic save). Wears off over time.
```
```
Protection {v}: guards against one kind
of foe: its attacks miss when a roll of
1..{v} is at least their attack roll.
```

### Combat skills

```
Weapon skill {v} ({weapon}): added to your
to-hit; rolled into your strike (beats
parries and armour) and into where you
hit. Halved in frenzy or while Berserk.
Learns on kills and (rarely) misses; hits teach nothing.
```
```
Accuracy {v}: added to your weapon skill
for thrown and shot attacks.
```
```
Throwing {v}: the skill for every thrown
attack, whatever the item.
```
```
Hand-to-Hand {v}: weapon skill for fists
and natural attacks. Ninjitsu and Iron
Hands add extra damage dice to them.
```
```
Ninjitsu {v}: bare hands only. Each round
an Agility check may give up to {sets}
extra sets of attacks; fist hits get 4x
the dice count in extra dice, each
landing when 1..{v} beats 1..100.
```
```
Iron Hands {v}: fist hits get 8x the dice
count in extra dice, each landing when
1..{v} beats 1..100. With something in
the left hand: up to 4 extra sets.
```
```
Berserking {v}: unlocks the frenzy attack:
2x the dice count in extra dice, each
landing when 1..({v}+to-hit) beats 1..100.
Helps keep control while Berserk.
```
```
Backstabbing {v}: when you are hidden or
invisible and the foe is not, beat its
Agility with 1..{v} to double damage;
win twice to triple it.
```
```
Lethal Blow {v}: with a lethal weapon (or
an Assassin or Jester bare-handed at 75+),
after a hit: if 1..{v} beats the foe's
hitpoint %, it must make a System save
or die outright.
```
```
Iajitsu {v}: when a foe parries you with a
breakable item, 1..{v} above its
toughness shatters it.
```
```
Deflection {v}: while holding a weapon or
shield, adds to your parry: a blow is
parried when 1..(parry) beats the
attacker's strike.
```
```
Shield {v}: SHIELD an ally and attackers
who fail Agility vs {v} hit you instead.
Shielding yourself adds Agility + {v} to
your parry (needs something in hand).
```
```
Evasion {v}: has no effect in this version
of the game (it is stored on retreat but
never used).
```
```
Stealth {v}: HIDE succeeds if 1..({v} + 2x
allies standing) is at least 1..100.
While hidden you can backstab; foes
test their IQ against {v}+1 when they
pick you as a target.
```
```
Attacks: {n} per round (2 per 100 Speed,
at least 1), plus {x} extra ({p}% chance
a round; class and level raise it).
```
