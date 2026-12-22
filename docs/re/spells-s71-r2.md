# Purify Air, AntiMagic, Invisible Stalker on the rig (s71, lane r2; item 2.67)

Rig: display :173, scratch copy and prefix, current Steam build, Quick Start party. Explore: SUPACHEETA, MERLIN,
ZEUS, cast from the spell window (tools/test/README.md "s70 r5"). Fights: `rigstart.sh 173 fight
fast-combat.enabled=false` (?Flower? in Briarpatch Woods); Zoltan (party slot 1) given the spell's known bit
(+0x35D bitset), Magic 999 (+0x6C / +0x70 words) and Sorcery base 100 (+0x209 + 4 x 43), then a SPELL order poked
with `cast.sh` (everyone else HIDE/DEFEND). Lane r1 (docs/re/spells-s71-r1.md) has the static reading of all three
routines; this file adds what play showed.

## Purify Air (spell 83, 0x5BF020)

- **From explore** (Zoltan, Air row 6, power 3, CAST): `"PURIFY AIR"` / `CANNOT BE CAST IN THIS MODE` (combat
  only). Window text (summarised): it tries to clear the air around the party of
  clouds and vapours, and success depends on the spell's power level against that of the magical clouds. 18 Magic per power; fizzle 67% at power 3 for Quick Start Zoltan (Sorcery 6). [r]
- **In a fight, the cloud fully cleared** (the case r1 did not see): a Stinking Cloud poked into cloud slot 0
  (combat object `[0x6C36B8]`, pointer at +0x202; bytes `69 01 32 01 00 01 64 32 00 00 01`: 1 round left, side 0 =
  the party's) and Purify Air power 1: "ZOLTAN CASTS PURIFY AIR" / `"STINKING CLOUD" DISPELLED!`; the slot read
  all zero afterwards (0x5BF020's memset branch, text group 0x28 entry 0x61). Magic 943 -> 925 (18). [r]
- With r1: no cloud -> "NO EFFECT!"; a cloud with more rounds than the power -> `"STINKING CLOUD" DISSIPATES`
  and power fewer rounds. So the three messages are DISPELLED! (gone), DISSIPATES (shortened), NO EFFECT!.

## AntiMagic (spell 136, 0x5BEFB0)

- Combat only (spells page: Astral, "special, combat only"). Message: only "ZOLTAN CASTS ANTIMAGIC"; no line of
  its own after it. [r]
- **Effect seen:** the per-side lasting-effect tables (combat object +0x20A + 4 x side -> 22 entries of 8 bytes,
  value dword at +0). Poked the monsters' (side 1) entries 0, 5, 21 to 50, 30, 10 and the party's (side 0)
  entry 0 to 40, then AntiMagic:
  - Round 1 (Magic 999 -> 971): monsters 50 -> 26, 30 -> 6, 10 -> 0; party 40 -> 30.
  - Round 2 (monster entries 0 and 5 re-poked to 100; Magic 971 -> 943): monsters 100 -> 62 both; party 30 -> 20.
  - The party's entry fell by 10 each round with AntiMagic having no part in it, so every entry loses 10 per
    round on its own `[?]` (where; not traced). The rest on the monsters' side: 14 in round 1 and 28 in round 2,
    i.e. power x 14 as 0x5BDC50 reads (value - power x 14, floored at 0), and only on the caster's opposite side.
    Round 2's order was written as power 2, but the Magic paid was 28 both times (28 per power on the spells
    page) `[?]` why the poked power-2 order cost only 28.
  - In play: AntiMagic shortens or ends the enemies' lasting spells (which effect each of the 22 entries is: see
    r1 / combat.md, `[?]` here); it never touches the caster's own side; nothing shows on screen. [r]

## Invisible Stalker (spell 146, 0x5BE5B0)

- Not cast, by design of the game data: school 0 (docs/re/spell-window.md: the window never lists school 0),
  not on any class list, no item or monster spell list carries it (r1's scan). So no player can cast it; the
  routine (WIL test, then a fight against the Astral Stalker, NPC 63) is only reachable from code. Decompiled here
  only to confirm r1: 0x5BE5B0 calls 0x5F1260(3, power x 14, 0), sets NPC table +0x246D bit 0, pools to
  min(power x 14, 100)% and starts the encounter 0x5C4FF0. [d]
