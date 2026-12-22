# Combat orders (s29, PLAN 2.18)

How the party's combat orders are given, stored, checked and carried from round to round. Static trace of build
3.0.0.0-R (addresses at the image base 0x400000) plus what the s29 Time Stop rig showed on the orders screen
(Quick Start party, hummingbirds and worms/bugs in Briarpatch Woods). Note: 0x593550, named "the orders screen"
in earlier notes and PLAN 2.18, is the USE POWER handler; the orders screen is 0x5C5CE0. Action icon basics (the per-mode lists,
the stored index, the right-click list): `action-icon.md`.

## The orders phase

- The combat loop 0x5C5FB0 runs per round: the orders screen 0x5C5CE0, then the round 0x5CCDF0 (combat-timing.md),
  then the round's end (monster groups advance or retreat 0x5C9140, effect tick 0x5A0E20 with the round counter
  at combat object +0x262; the object's pointer is in the global 0x6C36B8).
- 0x5C5CE0 is a loop of passes. Each pass enables or greys BATTLE (0x497D30(0, on)): **BATTLE is on when every
  party member who can act has a valid order**: 0x5F6630 counts characters with flag +0x18 bit 1 (in the party
  `[?]` exact meaning) for whom 0x5F3EC0(0x10) holds (able to act: alive, none of the stopping conditions),
  0x5F66C0 counts those of them with +0x18 bit 6 (valid order); equal = on. Then each panel's clicked element
  (0x557910) goes to 0x597840(character, element); 0x5D81D0 is the button row: 0 BATTLE (the round starts),
  1 REVIEW (0x5C5A70), 2 ENDGAME (confirmed by 0x595990).
- 0x597840 by panel element: 2 = left click on the action icon → 0x594370 (perform the shown action), 12 =
  right click → 0x594CF0 (the list of the mode's actions; a pick stores the index, and in mode 2 a changed pick
  clears bit 6, then performs it), 7 / 8 = the arrows (0x594930 with 1 / 0), 5, 6, 9, 10 → 0x594510,
  0x594720, 0x594980, 0x594B80 `[?]` (portrait, hand slots, the small buttons: not traced). Elements 2 and 12
  also set the combat object's +0x2E5 (the "tick effects" flag of 0x5A0E20); the Time Stop rig (s29) saw no
  effect tick from giving orders `[?]` where the flag is consumed in this phase.

## The eight combat actions

Mode 2's list (action ids 3, 11, 12, 9, 7, 13, 14, 16) goes through the dispatcher 0x594370 to one handler each.
Each handler but FIGHT, EQUIP and SPELL first asks 0x5F3EC0(character, capability) whether the character can do it now; if not,
0x58ECB0 prints "<name> can't …" (text 0x44 by action and mode) and nothing is stored. Otherwise it fills the
order and calls 0x5D2D30 to validate it.

| Action | Id | Handler | Gate (0x5F3EC0) | Order type (+0x399) | What it asks for |
|---|---|---|---|---|---|
| FIGHT | 3 | 0x58F010 | none at the handler | 1 | per hand: the attack list, then the target group |
| USE | 11 | 0x5925E0 | 7 | 8 | an item `[?]` |
| SHIELD | 12 | 0x592AB0 | 0x14 | 7 | a party member to shield (0x56C550) |
| EQUIP | 9 | 0x5912B0 | none at the handler | 11 | an item to equip `[?]` |
| SPELL | 7 | 0x590DD0 | none at the handler | 3 | spell and power `[?]` (book pop-ups) |
| RETREAT | 13 | 0x592E00 | 0x11 | 10 | nothing |
| HIDE | 14 | 0x592E90 | 0x16 | 6 | nothing |
| USE POWER | 16 | 0x593550 | 0xC | 5 | nothing, or Berserk vs the racial power (a list when both) |

- The gate 0x5F3EC0 is not about class: it needs +0x18 bit 0 (alive `[?]`) and then rules out conditions per
  capability (0x5EFFF0(n) non-zero: e.g. 7, 8, 0x15, 0x16, 0x1B for most; HIDE (0x16) also needs vitality
  (condition 3) above 0 and not 0xD, 0xF; RETREAT (0x11) needs 0x5F13F0(5) ≤ 0x5A: Encumbrance at 90 % of its maximum or less; 0x5F13F0(n) is condition n's current × 100 / maximum (0x4AF4A0), 0 when either is 0 (s100)). The
  icon itself is greyed by the same routine on the per-action dword at 0x6B54E0 (action-icon.md), but a grey
  icon is only a picture: where the handler asks no gate (FIGHT, SPELL, EQUIP; Autoheal) the action still runs
  from a click on the grey icon, and only the order check (0x10) stops some of them in combat (rig s42).
- **A mage choosing HIDE:** allowed (no class or skill check). The order is type 6; in the round 0x5CD750 rolls:
  only if the character's side has more than one member standing (0x56C260) and the gate still holds, a roll
  of 1..(HIDE skill 12 + 2 × members) (0x496450) at or above a second roll 0x4FDFA0 `[?]` hides the character
  (+0x3AD = skill + 1, text 0x1D/0x28, the skill may train: 0x5F35E0(12, 0x1D)); otherwise "fails to hide"
  (text 0x1D/0x1E). With no Hide skill a mage still hides now and then `[?]` how often (0x4FDFA0 not decoded).
- FIGHT (0x58F010): for hand 0 then hand 1, 0x56D910(character, hand) builds the attack list from the item in
  that hand (slot +0x2DD + (hand + 6) × 0xC, or the natural attack at +0x2D1 if empty): the item's attack bits
  (item definition +0x2D, 8 kinds, names from text 0x39; bit 6 only for classes 9, 10, 14, with rules for
  class 9 and condition 0xD), one entry is taken without a list, several open 0x595040. Hand 1 is skipped for
  a two-handed weapon (item word bit 2) `[?]`. Then the target: 0x56C960 picks group 1 at once when there are
  fewer than two monster groups or the attack's reach (item definition +0xB, 4 for kind 8) is below 2,
  otherwise the group list 0x595530 (as many groups as the reach and the visible rows allow, 0x5C65F0).
  Either hand with an attack makes it order type 1.
- USE POWER (0x593550): offers Berserk (class 9) and the racial spell (+0x3ED), a list when there are both;
  stores order type 5, spell +0x3D9, power +0x3DD (from +0x3EF, or 0x5B9780 for Berserk: + byte +0x2E,
  clamped by 0x4B4AB0(·, 7)), +0x3E1 (from +0x3EE), then 0x56CA70 (target set-up from the spell's kind
  0x5B3290 `[?]`).

## Where an order is stored (character record, 0x43C bytes from `[0x6C34B0]`)

| Field | What |
|---|---|
| +0x18 bit 6 | the order is valid (BATTLE counts it); bit 1 in the party `[?]`, bit 3 the side (0 = party), bits 4..5 kind `[?]` |
| +0x399 | order type (1 fight, 3 spell, 4 targeted cast `[?]`, 5 power, 6 hide, 7 shield, 8 use, 10 retreat, 11 equip; 9, 13, 15, 17 `[?]`, monsters) |
| +0x37D + h × 0xE | hand h's attack kind (1..8; 0 = none), +0x381 its slot (h + 6), +0x385 the item id, +0x389 1 (in hand) / 3 (natural) |
| +0x39D | target combatant id (SHIELD, type 4) |
| +0x3A1 | target monster group (FIGHT) |
| +0x3A5, +0x3A9 | attacks this round, extra passes `[?]` (set by 0x5D3450 during validation `[?]`; the round loop reads them) |
| +0x3D9, +0x3DD, +0x3E1 | spell, power, kind byte (SPELL, USE POWER) |
| +0x3F0 + mode | the action icon's index in that mode's list |

## Validation and what stays from round to round

- 0x5D2D30(character) checks the stored order by type and sets or clears bit 6: FIGHT needs an attack whose
  item is still there (hand slot or natural); SPELL needs the magic (condition 4) for 0x5B4210(spell, power);
  USE POWER and type 4 the vitality (condition 3) for it; HIDE and type 13 are always valid; SHIELD needs the
  shielded one alive on the same side; USE the item still in its slot; RETREAT 0x5F3EC0(0x11). It also clears
  bit 6 when 0x5F3EC0(0x10) fails (asleep, paralysed, …). A change rings 0x5EFF70(0x264) (panel refresh `[?]`).
- It runs when an order is given and again in the round loop right after each combatant's action (0x5CCDF0,
  before the effect tick). No round-end routine traced (0x5C6C10, 0x5C6D90, 0x5C9140) touches the party's
  orders, and the only immediate stores to +0x399 are the handlers above and two monster sites (0x5C84E8,
  0x5C8602) `[?]` register stores or block copies not searched. So, as the rig shows, **orders and targets
  stay** for the next round as long as they validate: FIGHT carried over in every s29 fight. Galen's USE POWER
  (Time Stop, power 5, vitality 250) did not: after the round its spell and power fields read 0 and the order was
  gone `[?]` which routine zeroes them (not 0x5D2D30, which never writes them, nor 0x5B9AA0; 0x5BA4D0 not read).
  A "same as last round" preset should therefore snapshot the orders before the round starts.
- A right-click pick that changes the action clears bit 6 (0x594CF0), so changing a character's action always
  means giving the order again; picking the same action re-runs its handler.

## From fight to fight (s55, R10 and B18 remainders)

- **Before every orders screen** the combat loop 0x5C5FB0 runs 0x5C5F40: the order check 0x5D2D30 on each party
  record, but only seven (`cmp [ebp-0xC], 7` at 0x5C5F70; every other party loop walks eight). The eighth
  record's valid bit was therefore never re-checked there, only after its own action in the round (0x5CD21A).
  **Fixed** (game-fixes, outright, `shield_guard.rs`): the loop counts to eight.
- **A fight's end** (0x5C61A0, after the combat loop of both entries 0x5C5780 and 0x5C6210, so a won fight, a
  fled one and one the party lost alike) calls 0x5D3810 on each party member: the round's leftovers are zeroed
  (+0x39D target, +0x3A5/+0x3A9 attacks and passes, +0x3AD hidden, +0x3B1 evasion, +0x3B5, +0x3B9, +0x3C1,
  +0x3C5, +0x3C9 added to +0x40C and the party's total `[?]` what), flag bits 8 (retreating) and 2 cleared,
  conditions Beholden (6) and Blink (23) ended; a **RETREAT order is cleared** (type 10: bit 6 off, attack and
  spell blocks cleared). Nothing else: the order type, the attack blocks, the group +0x3A1, the spell fields,
  the icon entry, bit 6 and the shielded character's +0x3BD all stay.
- So into the next fight: **FIGHT, HIDE, USE carry over** (the first orders screen's check keeps them while
  they hold; a group beyond the new fight's groups is fitted by 0x5D3450). **SHIELD loses its target** (+0x39D
  is the same field the round writes a fighter's monster into, hence the zeroing), so the check drops it and the
  guard starts the fight with SHIELD on the icon and no order. **SPELL and USE POWER** are spent by their cast
  (`[?]` which routine; s29/s31 rigs) and come back only by hand or party-orders' presets. RETREAT is gone on
  purpose. Before the fix the eighth character's SHIELD kept bit 6: BATTLE lit, and in the round 0x5CDEF0 found
  no combatant 0 and the guard did nothing.
- **SHIELD rules** (0x592AB0 gives it, 0x5D2D30 case 7 keeps it): refused with a two-handed item in hand 0
  (+0x325, item word bit 2; text 0x20/0xA8) or without capability 0x14; the picker 0x56C550 takes any party
  member, the guard included (a click on a panel or keys 1..8); the target must be alive at that moment. The
  guard's +0x39D gets the target's combatant id (record +0), the target's +0x3BD the guard's. The check holds it
  while the hand-0 rule holds, +0x39D is set, the combatant is found (0x56BFD0, by id; no alive test) and **the
  two share a rank** (+0x31 equal). The rank is set by 0x5F5FC0 as index / 2 + 1: members 1-2, 3-4, 5-6, 7-8.
  So SHIELD holds only on oneself or the rank partner; any other target is accepted by the handler and then not
  valid (the s31 note "Kull's bit 6 stayed clear right after" is this: Kull and Agatha were in different ranks;
  shield.sh moves Agatha into Kull's rank). When a member dies the party is re-sorted (0x5C6440 → 0x5F6160:
  the dead go last, then 0x5F5FC0 renumbers +0x20 and +0x31), ranks change and SHIELD orders across the new
  ranks drop (rig s55: Flint died in round 1, went last; Zoltan's SHIELD on him and Lucia's on Robin, now in
  other ranks, dropped and BATTLE greyed). The combatant id at +0 moves with its record and is **not** index + 1
  for long: rig s55 read 1..8 in the run's first fight and 9..16 from its end on (the next fight used those)
  `[?]` where they are handed out. The fight's end leaves the old +0x3BD values (stale ids) on the shielded.
- **Berserk** (B18 "infinite berserk"): a Berserker's USE POWER Berserk runs 0x5B9AA0; when it succeeds and
  the character (class 9, in the party) has the Berserk condition (13), 0x5CEAA0 calls 0x5CEA00, which clears
  the order blocks, sets type 1 and the icon to FIGHT (0x5555F0(3)) and checks it: with no attack chosen the
  order is not valid, so the next round asks for FIGHT. USE POWER is not repeated by itself, and nothing
  re-casts Berserk; the condition itself is not ended by the fight's end (only Beholden and Blink are) and runs
  out on its own `[?]` rate. A successful EQUIP (type 11) ends the same way. The developer's 2019-02 change to
  berserking is the likely end of the "infinite berserk" reports; nothing left to fix.
- **REVIEW** (0x5C5A70) is a modal look-only window (0x54D170 over the party; hovering a character marks its
  panel by whether its order is valid, 0x556FA0(3/4)); orders can't be given while it is open, and it closes
  with one click. party-orders' PARTY ORDERS screen is the editable review (every order in one list, each
  changeable). Nothing built.
- **Defend / rest:** SHIELD on oneself is the defend order (0x5CDEF0 "DEFENDS", the character's Agility +
  Shield skill join its parry, combat.md step 3). There is no rest or pass action for the party; order type 13
  is an always-valid no-op in the engine (0x5CD9E0 returns at once) `[?]` who gives it (no party action does).
  HIDE (always valid, type 6) is the nearest harmless order. Nothing built.

## The round

0x5CCDF0 takes combatants in turn order (0x5B4630 pops the next). A combatant acts only with bit 6 set and not
stopped (0x5CD400: sleep and the like, with a message). Its order runs through 0x5CEAA0 by type: 1 0x5CF0F0, 3
0x5B97D0, 4 0x5B9DC0, 5 0x5B9AA0, 6 0x5CD750, 7 0x5CDEF0, 8 0x5CE0C0, 9 0x5CE300, 10 0x5CDA00, 11 0x5CE490,
13 0x5CD9E0, 17 0x5CDCF0; the attack loop repeats it +0x3A5 times (plus extra attacks under some effects),
and the whole for +0x3A9 + 1 passes.

## For a mod

**Hooks a party-orders screen would need:**
- Show and close: the orders loop 0x5C5CE0 (a pass hook, or a key read in it as key-map does elsewhere) to open
  an own panel; drawing over the 3D view as fit-screen's overlays do `[?]` (no overlay code for the orders
  screen yet).
- Give an order: call the action's own handler (0x594370 with the panel's index set, or the handler by
  address) so the game's lists, gates and 0x5D2D30 run as usual; or write the order fields and call 0x5D2D30
  directly for orders that need no picking (RETREAT, HIDE, a stored FIGHT attack and group).
- Offer only what can be done: 0x5F3EC0(character, capability) per action (the same answer that greys the
  icon), plus the type's own checks (an attack in hand for FIGHT, spells known and magic for SPELL, a racial
  power or Berserk for USE POWER, a party member to shield).
- Presets: record each character's order fields (+0x399, the two attack blocks, +0x39D/+0x3A1, +0x3D9..+0x3E1,
  +0x3F0 + 2) when BATTLE is clicked (a cast can clear its own order during the round) or on demand, write them back and run 0x5D2D30 on each; the ones that don't
  validate keep bit 6 clear and show as missing, as the game does today.

**Design options to put to the user:**
1. **"Repeat and fill" (small).** One key or button on the orders screen: every character without a valid order
   gets their last valid one back (as the game's carry-over, but also after a changed action or a dropped spell
   when it validates again), everyone else keeps theirs; a second key gives every melee-capable character
   FIGHT with their first attack and the first group. Uses the handlers and 0x5D2D30 only, no new screen.
   Cost: about a day; little risk. Covers "same as last round" and "everyone melee".
2. **Per-character order list (medium).** Right-click on a portrait (or the icon with a modifier) opens one
   list with every order the character can take, attacks and spells spelled out ("FIGHT: Stab → group 1",
   "SPELL: Fireball 3", "HIDE"), built from the gates above; a pick sets the order in one step. Needs our own
   pop-up (0x595040 takes a list of strings, so it may be reusable) and the attack/spell enumeration that the
   handlers do. Cost: a few days; overlaps the action-icon lane's pop-up work (0x594CF0, 0x557540).
3. **Party plan screen with presets (large).** A whole-party panel listing the eight characters with their
   current orders, preset buttons (all melee; last round; by role from class; saved plans by name, e.g. "first
   round"), applied with the same routines as 1. Saved plans live in our settings file per party `[?]` how to
   key a party. Cost: a week or more (drawing a new screen over the game is the bulk); the most for the player.

**User s30: option 3, built s31 (below).** 1 then 2 can be built in steps, and 3 can reuse both. Overlaps with the action-icon lane (`mods/action-icon`:
wheel, hotkeys, pop-up around 0x557540 / 0x594CF0): a party-orders mod must not double-hook 0x594CF0, and a
changed index there clears bit 6 in combat, so both mods should give orders through the handlers.

## Built: mods/party-orders (s31, option 3)

**What an order writes (rig s31, Quick Start party, records diffed before and after each order given by hand):**
- FIGHT (Flint, Stab): +0x18 bit 6; hand 0 block kind 2, slot 6, item 0x87, in hand 1; type 1; group 1. Hand 1
  stays 0 with a one-handed attack; +0x3A5/+0x3A9 stay 0 until the round (then 1).
- SPELL (Zoltan, Energy Bolt 1): bit 6; type 3; group 1; spell 40 at +0x3D9, power 1 at +0x3DD; +0x3F6 = 1 (the
  spell window's school `[?]`, written by 0x590DD0 from the window's state). The handler also stores the spell at
  +0x3CD + 0xC × (mode is combat), so in combat the order's spell fields are that "last spell" too, and a changed
  action clears them (0x558B00).
- USE POWER (Galen, Mind Flay): bit 6; type 5; spell 0x7F, power 1, +0x3E1 = 0x0C; no group.
- HIDE (Agatha): bit 6; type 6. USE (Lucia, an item clicked on the bar): bit 6; type 8; +0x385 = 0x23C, +0x389 =
  2 (inside hand 0's block; the item and where it is `[?]`). EQUIP: no item in the Quick Start party could be
  equipped in a fight (the "? ITEM" pointer stayed), so its fields are `[?]`. SHIELD (King Kull on Agatha): type 7, +0x39D = 3 (Agatha's index + 1), and on
  **Agatha** +0x3BD = 5 (the shielder's index + 1). Kull's bit 6 stayed clear right after `[?]` (Agatha's HIDE?).
- The round writes +0x39D of fighters (the monster hit, e.g. 0x20) and +0x3A5 = 1; a SPELL order is gone after
  the cast (type 0, bit 6 clear: as with USE POWER in s29).

**Validator 0x5D2D30** (thiscall: screen, record; `ret 4`; a switch on type − 1) sets bit 6 to the result for
every type (not only clears it) and rings 0x5EFF70(0x264) when it changes. Type 3 (SPELL) holds while the spell is
set and the magic (0x5EFFF0(4)) covers 0x5B4210(spell, power), else it clears the order blocks; type 4 needs
+0x39D too and uses the vitality (0x5EFFF0(3)); type 5 (USE POWER) holds while the vitality covers the power's
cost; type 6 (HIDE) always holds; type 17 needs +0x381.

**Game routines the mod calls** (all checked against their callers' disassembly):
- Pick box (Pickbox.cpp; the ENDGAME confirm 0x595990 uses it): operator new 0x62B491(0x65); build 0x558FE0
  (thiscall: box, parent = screen +0x170, title C string, flags 3, x, y, width, height: 0 = automatic and centred;
  `ret 0x1C`); title GString at +0x0, the last button's label ("CANCEL") at +0x10; add a button 0x5591F0
  (thiscall: box, GString*, id, enabled byte, font -1 = 0x11; `ret 0x10`); lay out 0x559360 (one column of
  46-pixel rows, as wide as the widest label + 20, at least 200; +0x60 set = two columns); run 0x559EE0 (the
  clicked button's id, -1 for the last button or Escape); close 0x559E10; delete 0x4F0510(box, 1). Disabled buttons
  are drawn greyed and can't be clicked.
- GString: { vtable, buffer, capacity, length }, 0x10 bytes; 0x4FA340 construct, 0x4FA4E0 assign a C string,
  0x412A40 destroy (all thiscall).
- Text: thiscall on the text manager [0x6C34A8] (group, id, GString*; `ret 0xC`): 0x60E980 the raw entry,
  0x60EA00 the name form. Spell names: group 0xE by spell id. Attack names: group 0x39, id = the item
  definition's byte +0x2E + kind − 1 (as the attack list 0x56D910 builds it), definition = 0x566340(0x13, 0,
  0x72, item id) (cdecl; data pack record type 0x13, 0x72 bytes each).
- The right-click list's steps (0x594CF0 after a pick): store the index at +0x3F0 + mode; in combat, if it changed,
  clear bit 6, 0x558A10(record + 0x37D) (attack blocks) and 0x558B00(record + 0x3D9) (spell fields), dirty bits
  |= 0x260; 0x5EFF70(record, 4 | …); 0x5571B0(panel); 0x594370(screen, character).
- Combat object [0x6C36B8] +0x27A: the number of monster groups (1 for two hummingbirds in one group, "2/2").
- The button row (screen +0x505): its result at +0x95 is set by 0x497CA0 from its three widgets BATTLE +0xA1,
  REVIEW +0xA5, ENDGAME +0xA9 (0x428170: a left click released on the widget). The right button's state is the
  byte 0x6C3114 (0x4B88D0, messages 0x204/0x205).
- The list pop-up 0x595040 (thiscall, 5 arguments, `ret 0x14`) returns the picked index; the group list 0x595530
  (thiscall, 4 arguments, `ret 0x10`) returns the group number (1 = the first; 0x56C960 skips it with fewer than
  two groups or a reach below 2).

**How the mod works:** a call-through stub replaces the orders loop's `call` of the row result (0x5C5E95): at
BATTLE (result 0) it notes every valid order by character name (and each SPELL order as that character's last
spell); with no button clicked it opens the screen on the key (key byte of the pass, a fresh press) or on a
right-button release over BATTLE's rectangle. The screen is pick boxes run from that spot, as ENDGAME's confirm
is. Characters' own orders go through the right-click list's steps; while EVERYONE FIGHTS (or the by-role preset's
fighters) gives FIGHT, hooks on 0x595040 and 0x595530 answer 0 and 1 without showing anything. Recorded orders are
written back as the two blocks (+0x37D..+0x3A5, +0x3D9..+0x3E5) and the icon index, the group fitted to the fight,
SHIELD's +0x3BD set on the shielded character (found by name), then 0x5D2D30 decides.

**Rig (s31, Quick Start, fights in Briarpatch Woods):** the screen opens on P and on a right-click on BATTLE (BATTLE
greyed); EVERYONE FIGHTS gave all eight a valid FIGHT with no list shown (Lucia: Play + Fling, her lyre first);
Zoltan's row → SPELL ran the game's spell window and came back; plan 1 saved (file written) and used in the next
fight after a restart (all eight valid, the same blocks); after a round Zoltan's spell order was gone and SAME AS
LAST ROUND brought it back byte for byte (only +0x39D of the fighters differs: the round's monster, written again by
the round); with his magic used up the by-role preset gave him FIGHT instead (the spell didn't hold); EQUIP from
a character's list showed the game's "? ITEM" pointer, Escape cancelled it and the screen came back; Escape and
DONE close the screen with BATTLE lit; rounds played out and the fight ended normally (victory, a dead character's
panel moved last). Five more fights in a row run only with EVERYONE FIGHTS each round (all one group). Two groups
were planted (combat +0x27A = 2) in a one-group fight: EVERYONE FIGHTS gave all eight a valid FIGHT, the rows read
"> GROUP 1", the attack-list answer fired (log), the group-list answer did not (no attack with reach 2 or more in
the party) `[?]` not seen firing. Not tried: a real fight with two or more groups, SHIELD from a plan, USE and EQUIP
orders in a plan, fast-blit off.

**Rig, second pass (s31, after a review):** a plain right-click list and FIGHT gave the game's own attack list
(Stab / Flick) with the hooks in place, Flick stored as kind 5 (the hooks pass through when no preset runs). From
the screen: EVERYONE FIGHTS, then Galen USE POWER (Mind Flay 1), Agatha HIDE, Lucia USE (the bar's item pointer);
after a round Galen's power order was gone, SAME AS LAST ROUND brought it back valid. Saved as plan 2 in round 2,
used after a restart in a new fight: all eight valid (HIDE, USE POWER, USE, FIGHT), the round played. A recorded
FIGHT order drops +0x39D (the round's monster) so it is the given order's 0; only the order types seen here are
recorded (FIGHT, SPELL, USE POWER, HIDE, SHIELD, USE, RETREAT; not EQUIP or type 4).

**s55 (R10 and B18 remainders):** `remember_shield` (on): at BATTLE every valid SHIELD order is noted with the
shielded character's name; on a later orders-screen pass, a guard whose order is type 7 with +0x39D 0 (only the
fight's end leaves that: within a fight the handler always writes a target and a changed action clears the type)
gets it back through the same write-and-check as the presets, once per noted order (logged). SHIELD orders in
presets and plans now name the target by its combatant id (+0 of the record) instead of index + 1, which was
wrong from the second fight on (ids are handed out anew), and may name the guard itself (SHIELD on oneself); a
dead target is not written. Routes: a won, fled or lost fight all end through 0x5C61A0, so all three leave the
same state; after a load the record's own type decides (a save holds no target, as it is made outside combat), and
the noted order is this run's last BATTLE; a guard who died or can't act is skipped (its note waits for the next
BATTLE, which replaces all notes); a target gone from the party or dead is not found and the order stays unset; a
target moved to another rank fails the game's check and stays unset. Rig (s55, Quick Start, Briarpatch Woods,
worms; SHIELD orders poked over everyone's first attack, hit points raised so nobody died): Zoltan on Flint (rank
1), Tryst on herself (3), Lucia on Robin Hood (4, Lucia the eighth record); all held through the rounds; after the
won fight all three read type 7, target 0, bit 6 still set, ids 9..16; in fight 2 with the setting on all three
were valid with the new ids (log "shields ... again: holds"). The first try had Flint die in round 1: the re-sort
moved him last and dropped Zoltan's and Lucia's SHIELDs (other ranks), BATTLE greyed. With the setting off (fix on) fight 2
opened with all three SHIELDs unset (bit 6 clear, Lucia's too). The control with game-fixes off did not reach a
second fight: the scripted walk met Little Rosy and then a treasure screen (play mode 2 covers those too), so the
vanilla case (Lucia keeping bit 6 with target 0) rests on the static trace (`cmp …, 7`) and the fix-on run.
