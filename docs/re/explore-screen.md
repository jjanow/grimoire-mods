# The exploring screen: bottom icons, resting, panel elements, item bar (s35)

What each control on the exploring screen does, for the `info` mod's hover texts. Traced statically in Grimoire.exe
3.0.0.0 (current Steam build) in s35; **nothing here was checked on the rig**. Conventions and helpers as in
[character.md](character.md) (record = [0x6C34B0] + i × 0x43C; conditions 1..30 in `@CONDITIONS` order, slot
0xB bytes from +0x40 + 0xB·n: current, minimum, maximum, period +6, countdown +7). Text ids: group 1 = `@GENERAL`,
0x20 = `@GUI` (the id is the entry number the `rsf.py group` listing prints).

## Game object fields used here

- +0x170 the screen's widget container; +0x178 + 4·i the eight character panels (0x5548E0 builds them, two per
  row, left column even slots).
- +0x198 + 4·n, n = 0..4: the five picture icons; +0x1AC the gold widget (read as a sixth icon by the click loop);
  +0x1B0 a second text widget (party statistics, below); +0x1B4 the item bar (0x5082D0); +0x1B8 the square button
  right of the bar; +0x1BC a widget under the view (0x50CF20) `[?]`; +0x4F9 the 3D view (0x615C60); +0x4FD the
  message area under the view (0x60FFC0).
- +0x2E2 = 1 while the exploring screen takes input; +0x2E5 "advance the clock" (0x5A0E20 runs one step when set);
  +0x2E7 = 1 while resting; +0x2EA a timed-event id that fired during a rest.
- Party: +0xA37F current cell; +0xA389 party gold; +0xA39E "standing on a detected safe haven"; +0xA39F terrain
  (0 land, 2 water, 1 and 3 other kinds `[?]`, 3 hurts each step); +0xA3A1 "this cell entered for the first time";
  +0xA3A2 the wandering-monster counter; +0x4C10 play mode (0 exploring, 2 combat).
- `**(game + 0x4F1)`: the flag dword of the cell the party stands on, refreshed on entering a cell from the cell
  type's flag byte (map +0x279C + type × 0xC): bit 6 ← type bit 1, bit 9 ← type bit 5 ("no sleeping here"),
  bit 8 cleared. Bits 11 and 12 are read by regeneration (below) but no code was found that sets them `[?]`.

## Bottom icons

Created by 0x58BD90 (the screen's build). Column x comes from the 3D view's getters (vtable +0xB0 left, +0xB8
width): icons 0..2 at the view's left edge, icons 3..4 and the gold widget at left + width − 0x4A; rows start at
y = 0x222 (546) and step 0x4A (74). Pictures (`local` table) 0x17, 0x18, 0x19, 0x1A, 0x52; widget class 0x4A9B70
with three picture states 0x2E/0x2F/0x30 `[?]` (normal, hover, pressed). Each gets a caption through vtable +0x110
(a `@GUI` text):

| n | Icon | Caption (`@GUI`) | Click (0x598BE0) | Key |
|---|------|------------------|------------------|-----|
| 0 | moon | 64 REST PARTY | 0x589D60 rest | F2 |
| 1 | map scroll | 57 ORIENTEER | 0x58E360(0) map | F3 |
| 2 | quest notes | 58 JOURNAL | 0x58E5B0 quest journal | F4 |
| 3 | dice | 59 GAME CONTROL | 0x58E6C0 game menu | F5 |
| 4 | backpack | 16 INVENTORY | 0x597210(0) workshop | (I, key-map.md) |
| 5 | gold coins + amount | 170 PARTY GOLD | 0x598BE0 has no case 5; the separate test on +0x1AC runs 0x5C5A70 | – |

- The exploring pass 0x5A3900 tests the six widgets +0x198..+0x1AC with 0x428170 (a left click released on that
  widget) and calls 0x598BE0(n). Every call, case or not, sets +0x2E5, so any icon click lets one clock step
  (one game minute) pass on the next pass `[?]` (0x5A0E20 tests +0x2E5).
- **Gold coins** (+0x1AC): one widget (class 0x4C1A00) showing the party's gold (+0xA389 as text) under the coin
  picture, caption `@GUI` 170 "PARTY GOLD". A click runs 0x5C5A70 between 0x58CB80(1,0,1)/(0,0,1): it opens the
  **Combat Orders** table (0x54D170, heading "Combat Orders", columns "Name,Voc,Order,With,Op,St"; rows built by
  0x54E1C0: name, class, the current order (text group 0x26 by record +0x399), and what it is used with: the attack
  name (group 0x39) or weapon, spell (group 0xE), item, with dice/power columns `[?]` the exact Op/St contents).
  Hovering a row highlights that character's panel (0x556FA0); a click closes it. The number under the coins is
  just the party's gold.
- **+0x1B0**: a second 0x4C1A00 text widget made at (300, 64) `[?]` what it shows on screen; a click on it runs
  0x59A3D0, the **ADVENTURE STATISTICS** box (`@STATISTICS`: clock, party name, party gold, global/local map %,
  secrets %, NPCs and monsters met, monsters killed, items identified, game turn).

## Resting

### Starting (0x589D60, the moon icon and F2)

- Refused with "PARTY CANNOT SLEEP HERE!" (`@GENERAL` 120; the message only when play mode +0x4C10 is 0) when the
  party is in water (+0xA39F = 2), on terrain 3, or the cell's type has the no-sleep flag (`**(+0x4F1)` bit 9).
- Otherwise 0x5888D0(0, 0x80) → 0x5883A0(0, 128): a rest of up to **128 × 10 = 1280 clock steps**. One clock step
  is one game minute (0x496920: 6 × 10 steps an hour), so a full rest is **21 h 20 min** of game time.
- The other caller: 0x5A1070 (the per-pass party check) forces 0x5888D0(0, 0x18) = **240 steps, 4 hours** when no
  living member is awake with Vitality > 0 (all asleep or exhausted) and the party is not in water (in water it
  drowns instead).

### The rest loop (0x5883A0)

1. Rest music (0x609A40(0x17)), the view fades, "... RESTING ..." (`@GUI` 67) is shown.
2. 0x5F6A20: every living, conscious member gets **Sleep (condition 8) raised by its maximum** (slot +4, record
   +0x9C) and the resting flag (record +0x18 bit 9, 0x200). +0x2E7 = 1.
3. Every ≥ 15 ms of real time (GetTickCount) one step: +0x2E5 = 1 and 0x5A0E20 advances the clock one minute,
   runs the timers, and ticks every living, non-petrified character through regeneration 0x5F28F0 (below). Every
   10th step (every 10 game minutes) the wandering-monster check 0x587F30 runs. So a full rest takes at least
   about 19 s of real time.
4. The loop ends on the first of: Escape, Space or Enter; a click on the view (+0x4F9) or the message area
   (+0x4FD); a timed event firing (+0x2EA, from the clock's alarms 0x496850); a wandering-monster encounter; the
   1280 steps running out; nobody left alive (0x5F6200 counts living members). It does **not** end when everyone
   is healed (the fix mod's `rest_until_restored` makes it, below). (This settles escape-back.md's `[?]`: Escape ends the rest.)
5. Afterwards 0x5F6B00: each living member loses the resting flag and makes a **waking check** (0x5F2FF0): no
   Sleep left → awake; otherwise a **Mesmeric save** (0x5F0F10(6, Sleep − Vitality %, 0)); saved → Sleep set to
   0, failed → the character stays asleep with what is left of Sleep (it wears off over time like other
   conditions). Then 0x5F68E0: each living member whose current CON is below the race's GPC byte +7 gains +1 base
   CON (once per rest, whatever its length; character.md). Music back, "... AWAKE ..." (`@GUI` 169) if anyone
   lives.
6. Then, if the party lives: a timed event that fired runs (0x584E80(event, 0x21, 0x17)); else an encounter
   starts combat (0x5C4FF0) and the current cell's after-rest event runs (0x584E80(cell, 0x21, 0x10)) `[?]` what
   cells use it.

Nothing in the rest code takes food, rations or other supplies.

**The loop in detail** (s108, objdump of build 4388404). Locals: `[ebp-4]` the screen, `[ebp-0x14]` steps left
(argument × 10), `[ebp-0x1c]` the wandering check's result, `[ebp-8]` the next step's deadline. Before the loop:
the music (0x609A40(0x17) via 0x40452A), the view greyed (0x4E0C40), "... RESTING ..." faded in by the message
box's blend loop (up to 16 steps of 0x610B90 / 0x610980, each followed by a 41 ms spin with the pump, `add eax,
0x29` at 0x588511; ~0.7 s), +0x2EA = 0, 0x588340 (the Sleep raise), +0x2E7 = 1, deadline = clock + 15. A pass
(0x5885A5): if the clock has reached the deadline (`cmp`/`jb` at 0x5885AD..0x5885B3), one step at 0x5885B5: steps
left − 1, +0x2E5 = 1, 0x5A0E20 (thunk 0x40501F), and when steps left % 10 = 0 (signed `idiv`) `[ebp-0x1c]` =
0x587F30(screen, 1) (thunk 0x402090); new deadline. Then (0x5885F7) the pump 0x4BA180 (music-fix paces it to 60 a
second), the key read, both boxes redrawn, the panels 0x56C4F0 and the view's 62 ms animation 0x5A1DE0 (draw only),
and the exit tests in the order of point 4. 0x5A0E20 does nothing unless +0x2E5 and +0x2E2 are set, clears +0x2E5,
and with +0x2E7 set (resting) stores a due timed event in +0x2EA instead of running it (0x5A0F18); that is the only
way an event stops the rest. The moon's 0x589D60 pauses (250, 250 and 1000 ms through 0x5A2340) only on its
refusal path, around "PARTY CANNOT SLEEP HERE!"; a rest it allows goes straight to 0x5888D0.

**Fast rests** (PLAN 2.123, s108, fix's `fast_rest`, on): the 27 bytes at 0x5885AD (deadline test and the step's
first instructions) become a call of the mod's step routine (screen, &steps left, &wandering result) and a jump to
0x5885F7, so every pass runs up to 128 steps, each exactly the game's step above. The batch stops after a step that
sets +0x2EA, an encounter or no steps left, and before a step once the living count is 0 or the mod's early end
(`rest_until_restored`, FIX's casters-ready) would answer; it also stops starting new steps after 8 ms of real time
in one pass. The loop's own exit tests then see the state of that minute. The fade-in spin at 0x588511 becomes
`add eax, 0` (as quick-text does for the message box). Rig s108 (:32, Quick Start, WANDERING MONSTERS index 0):
a full rest R, key to the last clock change, 23.5 s / 22.2 s off and 0.97 s / 0.81 s on (the loop itself 21.6 s →
0.12 s; about 0.3 s of that is the test's own key press), 1283 game minutes in each case; with index 3 an
encounter stopped the rest with 1240 steps left (a multiple of 10, so at the check's minute) and the fight
started; Escape held during the rest ended it at 728 of 1283 minutes; FIX with all eight at 1 HP and no magic:
48.8 s off (10 casts, 5 rests, 537 min), 33.5 s on (9 casts, 5 rests, 562 min; the rest is casting). The cast and minute counts differ because the
healing rolls are random (each run starts from the same state, but the casts' heal amounts and the rests' gains
differ); the rest steps themselves are the game's. One real difference: the mod tests the early end before the
first step, so a rest whose end already holds passes 0 minutes instead of 1. A timed event
(an EVENT timer poked into clock slot 0, word counter at +0x20, word cell at +0x22, cell 1) on a party at 1 HP and
no magic: 300 ticks stopped the rest after 300 steps and 40 after 40 ("a timed event with 980 / 1240 step(s)
left"), off and on, with the same clock change (300 and 46 minutes) and the same hit points and magic for all
eight afterwards (300: 3 HP each, magic full; 40: HP 3 or 1, magic 2..6 of max, identical). The rest's exit has no
fade spin (0x5886BF..0x5888C0); the patch is inside 0x5883A0, so every caller (moon, F2/R, FIX, the forced rest)
gets it.

### FIX and the rest's early end (PLAN 2.85, s90, mod `fix`)

- **Ending a rest:** the loop's exit condition tests last `0 < 0x5F6200(party)` (the living count, fastcall;
  the call `E8` to its thunk 0x40846D at 0x5886BF). The mod points that one call at its own routine, which
  answers 0 to end the rest: the code after the loop then runs as after an Escape (0x5B3580, wake checks
  0x588370 / 0x5F6B00, the CON gain 0x5F68E0, "... AWAKE ...", the after-rest cell event). The other three
  0x5F6200 calls after the loop are left alone. `rest_until_restored`: the state at the first test of a rest
  decides: someone to restore → it ends once all are; all restored → it runs as before.
- **Sleep after a short rest (2.138, s125):** the rest raised Sleep to its maximum (100), so after a rest of a few
  minutes the waking save is against about 100 − Vitality %: always made at full Vitality, mostly failed by a tired
  party. A rest the mod ends therefore sets the living members' Sleep (+0x98) to 0 before the wake checks, as
  0x5F2FF0 does on a save. FIX's rest ends for the casters only if they weren't ready at its start, or a healer
  slept before it.
- **Casting as AUTOHEAL does (0x58F500):** target id (record dword 0) → caster +0x39D, spell → +0x3CD, power →
  +0x3D1, then 0x5B97D0 (thiscall: screen, caster record; magic, fizzle, the spell's text), 0x5A1D70 (thiscall:
  screen), +0x39D = 0. AUTOHEAL's choice 0x58F260: spells 1..199 with SPELLDAT +0xC bit 6 (0x5B4250) that the
  caster knows (bitset +0x35D, bit `id & 7` of byte `id >> 3`, 0x613B70), the highest power 1..6 its Magic
  covers (0x60D390 over 0x5B4210 = SPELLDAT +7 × power), the costliest such spell; target 0x58F3F0: the living
  member with the lowest HP share below 100. Packed spell/power: `power << 8 | spell` (0x517C60 / 0x517C70).
- **Healing and curing spells usable while exploring** (SPELLDAT modes 63; scripts, SLICE = 14): Cure Light
  Wounds 27 (4 HP × power, cost 2), Cure Heavy Wounds 25 (14, cost 8), Refresh 8 (Vitality 28, cost 10), Sound
  Mind 93 (8 mind conditions incl. Unconscious and Sleep, 14, cost 6), Cure Light Cond 26 (Blindness, Nausea,
  Irritation, Silence; 14 − d(power), cost 4), Neutralize Poison 82 (14, cost 10), Cure Disease 24 (14, cost 8),
  Cure Paralysis 124 (14, cost 14), Stone To Flesh 28 (14, cost 16); Miracle 184 (party, HP/Vit/Magic/Spirit
  28 × power, cost 36) and Resurrection 89 (raises the dead) are not used by FIX.
- **Rig s90** (:90, Quick Start; Agatha knows 26, 27, 8, Galen 26; Neutralize Poison taught to Agatha by poke):
  Flint 2/8, King Kull 5/19, Tryst 1/7 HP, Lucia Blindness 30, Zoltan Poison 20; F: Galen CLC power 3 on Lucia,
  Agatha Neutralize Poison 1 (all she could pay) on Zoltan, CLW 2 on Tryst; rest until her magic was back
  (~3 s), CLW on Flint, King Kull, Zoltan, ...; "FIX: 7 SPELLS CAST, 3 RESTS. ALL RESTORED." R with Flint 7/8:
  the rest ended once he was full; R with everyone full ran on (until a wandering monster); right-click on the
  moon: FIX; again with nobody hurt: "NOBODY REQUIRES HEALING". A member poked to 1 HP survived a FIX rest. Once
  a member poked to 1 HP died during a FIX rest, with the poison-death marks (+0x18 bits 16/17) after a fight
  whose foe poisons and no one knowing Neutralize Poison `[?]` not reproduced (likely the game's poison damage).
  Not tried: a FIX refused for "PARTY CANNOT SLEEP HERE", a timed event ending FIX's rest.

### What comes back (0x5F28F0, every step for every living, non-petrified character)

Per condition: the countdown (slot +7) counts down one per step; at 0 it reloads with the period (slot +6;
Vitality adds 12 % of CON; at most 254; the period comes from METABOL by race and class, character.md) and the
value moves by **max(10 % of the current value, 2)**. So a condition changes once every (period + 1) game minutes.

- **Hitpoints, Magic**: always rise (rest only makes the minutes pass faster).
- **Spirit**: rises only when the first argument, party +0xA39E, is set, or with the `**(+0x4F1)` bit 12 `[?]`.
  +0xA39E is written only by 0x585B80, from the "safe haven found" bitset (party +0x6BBE) for the current cell:
  **Spirit regenerates only while standing on a detected safe haven**, resting or not; elsewhere it is frozen.
  (character.md and the mod's texts say "only while resting"; that is wrong by this trace.)
- **Vitality**: falls, except while Sleep > 0 or the resting flag is set, when it rises. So resting (or any sleep)
  turns the Vitality drain into recovery.
- **Doubling**: a rising step doubles when `**(+0x4F1)` bit 11 is set, the character's resting flag is set and
  its +0x18 bit 3 is clear; nothing found sets bit 11 `[?]` (likely an inn or bed cell flag never used).
- Frozen: Petrification, Lycanthropy, and Curse and Disease unless bit 12 `[?]`. Every other condition (Sleep,
  Poison, Fear, Blindness, …) wears off by the same step. Side effects of Poison, Disease etc. keep applying during
  the rest (combat.md).
- Worn items with definition byte +0x67 add +1 (bits 0..3) or −1 (bits 4..7) to HP/Spirit/Vitality/Magic each step.

### Wandering monsters (0x587F30; the same check runs on walking, 0x588180)

- First 0x5E4E10(+0xA387): a scripted encounter placed on this cell (map bitset +0xFD2) `[?]` details.
- Else, if the cell is in the map's bitset at map +0 and this is the party's first time on it (+0xA3A1): a roll on
  the cell's encounter table at once.
- Else the counter +0xA3A2 (shared with walking) goes up by one per check; when its old value exceeds the
  interval it resets and **d100 ≤ chance** rolls the table. Interval and chance by the WANDERING MONSTERS option
  (choices NEVER?, RARE, FREQUENT, ONSLAUGHT; options field 0x6C34C0 + 0x10 is an index 0..3 into the interval
  table {100, 20, 10, 3} of 0x5B3FC0 and the chance table of 0x5B3F00, s108; the rig's Quick Start game.cfg has 3):

| Option | Interval | Chance | Resting (check every 10 min) |
|--------|----------|--------|------------------------------|
| NEVER? | 100 | 20 % | one roll per 102 checks ≈ 17 h |
| RARE | 20 | 20 % | one roll per 22 checks ≈ 3 h 40 min |
| FREQUENT | 10 | 30 % | one roll per 12 checks = 2 h |
| ONSLAUGHT | 3 | 50 % | one roll per 5 checks = 50 min |

- The table (0x587D30): the cell's zone (cell byte +0x3FA3) picks a level table (+0x1D + zone × 7 of the level
  data); zone table 0 means no encounters there. d100 against four thresholds (a second set of four at night,
  0x496B70) picks the monster group; water monsters (flag 0x98 bit 6) only when the party is in water. Safe havens
  are cells with +0x3FA1 set and zone 0 (+0x3FA3 = 0; 0x585B80); no wandering monsters there if zone 0's table
  entry is 0 `[?]`.

## Character panel elements

Element widgets at panel +0xD1 + 4·n are copies of the panel's own fields (0x554xxx build): e0 +0x95 portrait,
e1 +0x99 bars, e2 +0xA1 action icon, e3 +0xA5 / e4 +0xA9 arrows, e5 +0xB5 RESISTANCE, e6 +0xB9 CONDITIONS,
e7 +0xAD Prime / e8 +0xB1 Alter hands (0x557000: e7 drawn by 0x556120, which also greys e8 for a two-handed item; e8 by 0x555DE0; s88), e9 +0xBD small icon, e10 +0x9D name plate. The panel update 0x557540 turns a hit into
an event code (= the element number; 0xC right-click on the icon, 0xD right-click on the portrait) and 0x597840
dispatches it (action-icon.md, orders.md). Exploring:

| Element | Left click | Notes |
|---------|------------|-------|
| e0 portrait | 0x5939E0 character sheet (exploring only) | right-click (0xD) → 0x597400 menu, below |
| e1 bars | 0x5540D0: panel +0x99 cycles 0 → 1 → 2 `[?]` what the three views show | handled inside 0x557540 |
| e2 action icon | 0x594370 performs the shown action | right-click (0xC) → 0x594CF0 the action list |
| e3 / e4 arrows | previous / next action (0x555D60 / 0x556540) | wrap round |
| e5 RESISTANCE | 0x594510: while the button is held, a resistance window (0x564140) at the panel | counts as hit while pressed |
| e6 CONDITIONS | 0x594720: while held, a conditions window (0x497140) | same |
| e7 / e8 hands | 0x594930 → 0x5915A0 the equipment screen (exploring only) | escape-back.md |
| e9 small icon | 0x594980: with unspent points (record +0x418 + 0x41A + 0x41C, skill points +0x414 or spells to scribe +0x3F8; 0x5F4D90) the character sheet, else the workshop 0x597210(character) | in combat: re-pick the target group of a FIGHT/USE-type order (0x56C960) |
| e10 name plate | 0x594B80: pick another member (0x56C550) and swap marching places (record byte +0x20) | not in play modes 1 and 5; needs 2+ members |

Clicks on e0, e2, 0xC, 0xD set +0x2E5 (one clock step).

**Portrait right-click menu (0x597400)**, `@GUI` labels in order: 99 CHANGE NAME, 98 CHANGE PORTRAIT (both greyed
when record byte +0x3F7 is set: the number of a joined NPC, written by recruiting 0x5E52F0; rig s46), 106 CHANGE PROFESSION (greyed below level 4, record byte +0x2E),
15 INVENTORY WORKSHOP, 9 MOVE TO ... (the e10 swap; greyed in play modes 1 and 5), 56 DISMISS FOREVER
(0x595B70). Handlers: name 0x596750, portrait 0x596FF0, profession 0x596950.

### Exploring actions (0x594370 by action id; mode 0 list: Autoheal, Look, Assay, Spell, Use, Pick Lock, Equip)

Each first checks a capability (0x5F3EC0(c), combat.md); failing it: "[sub] IN NO SHAPE TO "[tag]"" (`@GUI`
167, 0x58ECB0).

- **AUTOHEAL** (4; 0x58F6B0 → 0x58F500 outside meetings): target = the living, conscious member with the lowest
  Hitpoints percentage below 100 (0x58F3F0; ties → the first). None: "NOBODY REQUIRES HEALING" (`@GENERAL` 16).
  Spell (0x58F260): of the spells the caster knows (record bitset +0x35D) that are healing spells (SPELLDAT dword
  +0xC bit 6), each at the highest power 1..6 whose Magic cost (SPELLDAT byte +7 × power, 0x5B4210) the caster's
  current Magic covers (0x60D390); the spell and power with the **highest cost** win. None: "NO HEALING MAGIC"
  (`@GENERAL` 17). It casts that one spell once through the normal cast 0x5B97D0 (fizzle and amount as in
  spells.md), then "FINISHED ..." (`@GENERAL` 114). One click = one cast; cost = that spell's cost × power.
- **LOOK** (6; 0x590A80, capability 1): holding an item → 0x5903D0 describes it; empty-handed → a search of the
  cell ("... [sub] SEARCHING ...", `@GENERAL` 65; skills.md Scout: finds secrets and safe havens).
- **ASSAY** (5; 0x58FEA0, capability 8): pick an item; identify = Assaying (+8 for the item's skill) + Identify
  value ≥ definition +0x19, no roll (skills.md); "IDENTIFIED [itm]" / "FAILED TO ID [itm]" (`@GENERAL` 67 / 66).
- **SPELL** (7; 0x590DD0): the "Cast Spell" list of the character's spells, power, target, cast 0x5B97D0
  (spells.md).
- **USE** (11; 0x5925E0, capability 7): uses the held item, or empty-handed picks one from the item bar
  (0x56C7C0), through 0x56E7B0.
- **PICK LOCK** (10; 0x591FA0, capability 0x13): skills.md (lock puzzle; pick = Lockpicking + AGI/4, inspect =
  Inspection + INT/4, difficulty = level + 10 + Curse). "? NOTHING TO UNLOCK ?" (`@GENERAL` 94), "LOCK CANNOT BE
  PICKED!" (117), jammed: "FORCE OPEN" (89).
- **EQUIP** (9; 0x5912B0): empty-handed opens the equipment screen 0x5915A0; else equips the chosen item
  (0x5F48B0) or "[sub] CANNOT EQUIP THIS ITEM" (`@GENERAL` 21).

### RESISTANCE and CONDITIONS pictures (0x5565D0, 0x5567A0)

Both set a picture frame (0x4B4DA0(2, frame)) and a caption.
- **e5** exploring: frame = **encumbrance level + 3** (record short +0x80 = min(3, encumbrance/25), character.md),
  caption `@GUI` 83 "Resistance". In combat (mode 2) it is the STATUS button (`@GUI` 173): frame 0x10 when the
  character can't act, else 1 with a valid order (+0x18 bit 6), 2 without.
- **e6**: dead (+0x18 bit 0 clear) → frame 0x12, no caption. Retreating (+0x3B1) or +0x18 bit 8 `[?]` → 0x13.
  Otherwise, of conditions 5..30 with a non-zero value and an icon, the one with the **highest priority** (ties:
  the lower condition number) gives its icon (table 0x68B7B0 icon, 0x68B830 priority, by condition). None and
  hidden (+0x3AD > 0) → 0x22. Else frame 0, the "OK" picture. Caption `@GUI` 84 "Conditions".

| Priority | Conditions (icon frame) |
|----------|-------------------------|
| 12 | Petrification (21) |
| 11 | Paralyzation (20) |
| 10 | Unconscious (29) |
| 6 | Poison (33) |
| 4 | Sleep (28) |
| 3 | Curse (40), Disease (25) |
| 2 | Beholden (32), Silence (24), Fear (26), Confusion (30), Blindness (22), Charm (32), Insane (30) |
| 1 | Encumbrance (35), Irritation (23), Berserk (27), Nausea (31), Blink (34), Invisibility (34), Protection (54), MagicShield (58), MissileShield (57), FizzleField (56) |
| no icon | Lycanthropy, Morphed |

Beholden/Charm, Confusion/Insane and Blink/Invisibility share a frame. Hitpoints..Magic (1..4) are not considered.

## Item bar and the square button

- The bar (class ITEMWIN, 0x5082D0; game +0x1B4) sits under the view (x = view left, y = view bottom + 2) and
  shows 9 of the party's 100 item cells (party +0x48F0, 8 bytes each) from the first-shown index at party
  +0x4C12. Its four buttons, left to right in bar coordinates (y 6, 0x26 = 38 px apart from x 6): +0xD6 (frame
  0x4C, double left), +0xCE (0x29, single left), the nine cells, +0xD2 (10, single right), +0xDA (0x4D, double
  right). Update 0x508FA0:
  - single left: first − 1, wrapping 0 → 99; double left: first − 9 (+100 if below 0);
  - single right: (first + 1) mod 100; double right: first + 9, −100 only if **above** 100 (`cmp …, 100; jle`
    at 0x50911A), so from 91 it lands on 100, one past the last cell. The bar itself copes: the drawing
    (0x508900) takes (first + i) mod 100 and every later move gives what it gives from 0 (rig s36: 91 → 100 → 9).
    Other readers through the pointers built at 0x58C3EA and 0x59731F were not traced `[?]`. game-fixes
    `item_bar_wrap` makes the test `jl` (rig: 91 → 0 → 9). The `info` mod's bar hover reads first + cell without
    the mod 100, so it shows nothing for cells shown past 99 (first 92..99, or 100).
  - a cell click: 0x5B3170 → 0x599B50(cell, 1) on the screen.
- **Square button** (+0x1B8, class 0x4B4C40, 0x30 × 0x30, x = view left + view width − 0x28, y = bar y + 3): the
  **floor** of the party's cell. 0x58ABB0 refreshes it: nothing lying here → the door-and-arrow picture with
  caption `@GUI` 197 "DROP ITEM ON FLOOR"; otherwise the top floor item's picture (definition +0x6D) and its
  name as caption. Click (0x599E90): empty-handed → picks up the top item from the floor into the hand; holding
  an item → drops it here, except a critical item (copy bit 24) while CRITICAL ITEM LOCK is on (options
  0x6C34E4 ≠ 1, i.e. ALWAYS or ADAPTIVE): "CRITICAL!" (`@GUI` 30); docs/re/critical-items.md.

## The game's own captions (tooltips)

- Widget vtable +0x110 (0x4C8880) stores a caption string at widget +0x85; +0x118 (0x4C7E90) says whether there
  is one. The widget update (e.g. 0x4C0080; the same block is in ten widget classes) draws it when the pointer
  rests on the widget, no mouse button is down (0x6C3428 = 0), a hover time has passed (widget +0x7C against
  0x6C3446 `[?]` units) and no other pop-up is up (0x4AA740): 0x4B9DE0 lays the text out (at most 4 lines,
  wrapped at 0xBA = 186 px `[?]`) and places the box with its **bottom-left corner at the pointer** (above and to
  the right of it), clamped to 0..1023 × 0..767; it stays up to 10 s (0x6C313C = now + 10000 ms).
- So every bottom icon, the gold widget, the floor button, the RESISTANCE/CONDITIONS elements and the action
  icon have game captions that appear just above-right of the pointer. A mod panel placed below or to the left
  of the pointer avoids them.
- Positions are computed from the 3D view's getters at build time (not constants); only the steps are fixed:
  icon rows y = 0x222 + 0x4A·row, the right column at view left + width − 0x4A, the floor button at view left +
  width − 0x28.
