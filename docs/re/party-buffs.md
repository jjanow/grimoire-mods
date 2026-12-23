# Party effects, their icons, and what wears off on a character

What the `buffs` mod and the info mod's temporary values rest on (s122, items 2.134 and 2.135). Addresses are for the current build
(Grimoire.exe 3.0.0.0, image base 0x400000). The spell keywords are in [spell-scripts.md](spell-scripts.md) (`PERSIST`, "Persistent
effects: who reads them"), the attack steps in [combat.md](combat.md), the ticks in [spells.md](spells.md) "Time Stop".
`[?]` = not decoded.

## The effect table

- The global 0x6C36B8 points to the exploring and combat screen object. At +0x20A + 4 × side (0 = the party) it holds a pointer
  to that side's table: 22 entries of 8 bytes, the value first (32 bits), the other 4 bytes `[?]`. The reader is 0x5BD9E0(effect, side).
- **One number is both strength and time left.** Armorplate at 84 adds 84 armour now, 83 after the next tick.
- **A cast adds** (0x5BDCC0): value += amount, clamped to 0..1000. Effects 5 Fire Walking, 6 Water Walking, 10 Identify and 11 Improved
  Identify are replaced by the new amount instead. Who casts makes no difference, and casts by different members add up.
- **A tick takes 1 off every effect of both sides** (0x5BDBB0): each attack step, each round's end, each cast (whatever the
  spell) and each step or turn while exploring. So buffs run down faster in a big fight than on the road, and each buff cast costs
  the ones already running 1.
- The amounts don't depend on the casting skill: they are power × 14 (`SLICE`) or power × 28.

## The ten spells the mod can cast

| Spell | Id | Effect | Added per power | Magic per power (SPELLDAT) |
| --- | --- | --- | --- | --- |
| Armorplate | 125 | 16 | 14 | 4 |
| Magic Screen | 74 | 15 | 14 | 10 |
| Enchanted Blade | 120 | 14 | 14 | 14 |
| Deflection Screen | 140 | 12 | 14 | 16 |
| Mirror Mirage | 158 | 13 | 14 | 24 |
| Sonic Shield | 164 | 8 | 14 | 12 |
| Create Light | 168 | 3 | 28 | 2 |
| Feather Fall | 163 | 4 | 28 | 12 |
| Magic Bells | 7 | 18 | 28 | 3 |
| Spiderscale | 99 | 7 | 28 | 10 |

SPELLDAT +0xA is 0 for all ten: difficulty 0 and backfire 0, so the check 0x5BA190 never makes them fizzle or backfire. A cast
that raises nothing is taken by the mod as a place without magic, and it stops there.

**Armorplate** is added to the target's TAC (0x5F0870) in the penetration roll (combat.md, step 11), together with the
armour of the piece struck. It is not one of the five parts of TAC, so the figure on the review screen leaves it out, and it
isn't held to TAC's limit of 125. Example: TAC 14 and Armorplate at 84 meet a blow as 98.

## What wears off on a character

Nothing here has a timer: the record holds amounts that shrink. Both routines run on the clock step (a step on foot, a
round, a minute of rest) for living members who are not petrified; combat.md "Over time" has the exceptions.

**Conditions** (0x5F28F0). Record +0x40 + 0xB × n: current +0 (16 bits), maximum +4, period +6 (byte), countdown +7 (byte).
- Countdown below 1: it is reset to the period and the current value loses max(a tenth of it, 2). Otherwise the
  countdown goes down by 1. So the value moves once every period + 1 steps.
- Never by themselves: 16 Curse, 19 Disease, 21 Petrification, 24 Lycanthropy.

**Spell bonuses** (0x5F3080, every step):

| Where in the record | What | Each step |
| --- | --- | --- |
| +0x3B | MAC (Bless) | keeps 90 %, rounded toward 0 |
| +0x3D | magic to-hit (Bless) | the same |
| +0x36 | extra attack sets (combat.md "Attacks per round"; for party members worked out anew each round) | the same |
| +0x1C7 + 4n | magic part of resistance n (1..16) | the same |
| +0x20B + 4n | temporary part of skill n | the same |
| +0x196 + 4n | a spell's percent on attribute n (1 = INT .. 11 = DES) | moves 10 toward 100; dropped once it is at 91..109 |

Played forward, a bonus of 12 is gone after 11 steps, and a percent of 150 or 50 after 6. The portrait badges count this way. The
count is an estimate: a cure, another cast or a stopped clock changes it.

The game keeps the amounts, not the spell that set them. The mods name a source from the spells and conditions that can write
that value, so two spells that write the same place can't be told apart.

## The icons in the view

- The pass 0x59B160 shows and hides the effect icons, through the object at screen +0x4F9, and then the tick 0x5BDBB0 runs. A
  value written straight into the table therefore shows no icon until the next tick. A loaded save is the same: the icons of the
  session before stay until the first step or turn (s123).
- Icon table 0x6B5AD8, 0x2E bytes an icon: id +0, shown +4 (byte), visible or animating +5 (byte), x +6, y +0xA, frame
  count +0xE; the rest `[?]`.
- Positions are relative to the icon window, whose corner is at (242, 10) on the 1024 × 768 picture. The icons are 48 pixels wide and
  high. Sonic Shield and Trap Glue (8, 9) share a place, and so do Identify and Improved Identify (10, 11).

| Effect | x, y | Effect | x, y |
| --- | --- | --- | --- |
| 0 Direction | 246, 22 | 11 Improved Identify | 446, 380 |
| 1 Detect Secret | 46, 22 | 12 Deflection Screen | 446, 22 |
| 2 True Seeing | 96, 22 | 13 Mirror Mirage | 196, 22 |
| 3 Light | 396, 380 | 14 Enchanted Blade | 296, 22 |
| 4 Feather Fall | 146, 22 | 15 Magic Screen | 396, 22 |
| 5 Fire Walking | 96, 380 | 16 Armorplate | 346, 22 |
| 6 Water Walking | 46, 380 | 17 Time Stop | 246, 330 |
| 7 Spiderscale | 146, 380 | 18 Magic Bells | 296, 380 |
| 8 Sonic Shield | 346, 380 | 19 Luck Angel | 246, 380 |
| 9 Trap Glue | 346, 380 | 20 Scarab of Ra | 246, 72 |
| 10 Identify | 446, 380 | 21 Magic Moth | 196, 380 |

- The icon layer's draw 0x6169A0 (thiscall, one argument, `ret 4`) copies each icon with shown = 1 to its x, y, read from the table
  every time. 0x616BD0 steps the animations. Nothing else reads the places, so writing new ones before the draw moves an icon at once.

## How the mod uses it

- **Icons side by side** (`icons.rs`, setting `gather_icons`): before 0x6169A0 draws, the shown icons get new places in the table,
  from (46, 22) in steps of 50, nine to a row, battle spells first. Each icon then has its own place, 8 to 11 too.

- **Which cast comes next** (`mods/buffs/src/plan.rs`): of the listed spells below the target, the lowest first. The power is what
  brings it to the target plus one point for each spell on the list (the later casts take those off again), 7 at most. The caster
  is the member who can pay for the most of that, then the one with the most magic to spare; the reserve is a share of
  the member's full magic. Then the values are read again, up to 40 casts a click.
- **The casts** are the game's own (0x5B97D0, after its test whether the member can cast), so they cost and tick as usual, and
  fast-combat's `casts` sets their pace ([combat-timing.md](combat-timing.md)).
- **Drawing** (`view.rs`): numbers, badges, buttons and the set-up window go onto a copy of the frame on its way to the
  window, never into the game's picture. Two ornaments of the view's frame, known by hashes, tell whether the view is
  uncovered, and the top edge of a portrait's frame whether that portrait is.
- The buttons need fit-screen, which hands their clicks over; without it the keys still work.

## Not known

- What the values of Direction, Detect Secret and Magic Bells do: no reader with a constant id was found `[?]`.
