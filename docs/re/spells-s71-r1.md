# Special spells, lane s71 r1 (item 2.67)

Rig and static notes; build 3.0.0.0-R. Merged into spells.md.

Handlers of 0x5C10E0 by spell id (called from 0x5BB090 at 0x5BB14F; its arguments: 2 = the caster, 3 = spell
id, 4 = power, 5 = 0x5BB090's fourth argument `[?]` which value). Modes from SPELLDAT +0xC bits 0..5. Rig:
Quick Start Zoltan after SUPACHEETA, MERLIN, magic poked to 999 (character +0x6C / +0x70 words).
- **Knock Knock (58, exploring) → 0x5BE2A0(power, arg5):** the first lock record (kind 0xE) on the party's own
  cell (G+0xA37F), not the faced wall. None: "? NOTHING TO UNLOCK ?" (`@GENERAL` 94). Lock level 0: "LOCK CANNOT
  BE PICKED!" (117). Else random(arg5 + power × 30) ≥ level × 10 + 10 opens it (the record is unlinked, 0x5602F0,
  sound 0x16, "SUCCESS!" 36); otherwise "FAILED!" (32) and, unless 0x5C3A50(arg5 + power × 30, level) saves, the
  lock's trap routine 0x574810(level) `[?]` what it does on a lock without a trap. The key word is not read. Rig:
  at (3, 12) "? NOTHING TO UNLOCK ?"; the level-1 chest at (2, 0) in Briarpatch Woods, power 1: "SUCCESS!" and the
  record gone; the level-15 chest at (166, 13) (Moravia Level VII), power 1: "FAILED!", record kept, no trap
  message (trap tag 0).
- **MindRead (19, meetings only: flags bit 3) → 0x5E48D0(caster, power):** from exploring the window refuses it
  ("MINDREAD" / "CANNOT BE CAST IN THIS MODE"). In a meeting: script event 11 (`OnMindRead`, 0x5D8350(11,
  power)) if the NPC's script has one (NPC06, 10, 38, 50, 55, 61); otherwise it lists the NPC's talk keywords
  (0x4D7070 count, 0x4D70A0 each) whose level (0x4D7020) is 1..power, one message `..."Word"...` each, skipping
  keywords with bit 0x1A in their record `[?]` meaning and all of them when the NPC's flags bit 4 is set; no
  keywords: `@MULTICHOICE`-like group 0x31 text 0x30, none shown: 0x31 `[?]` wording. Rig (Little Rosy, met at
  the spot cell (2, 2) with her away bit cleared): power 1 → `..."Cauldron"...`; power 7 → nine: Cauldron,
  Black Pierre, George, Holy Road, Lich, Little Daisy, Museum Of Magic, Trimestes, Wand.
- **Wizard Eye (122, exploring) → 0x5C1080(power, mode 0) → 0x5C0030(power × 31, 0):** the orb map over the
  view, radius power × 31 px, the area's cells shown as on the automap (visited or revealed), no marks, the
  party's square marked; a click closes it. At power 7 (> 6, the same for 63, 80, 91, 157, 171) 0x5C10E0 first
  reveals the whole area (0x58E7C0: revealed bitset G+0x7B90). Rig: power 1 → a small orb with the few cells
  around the start; power 7 → the full Briarpatch Woods map in a large orb, and the automap afterwards showed the
  whole area at "(0%)" explored.
- **Psychometry (80) → 0x5C1080(power, mode 1):** the same map as Locate Item (cells with a kind-10 record get the
  item's +0x6D colour). Not castable in play: school 0 (never listed by the spell window), flags bit 14 (not
  learnable), no item links it (RPGITEMS +0x5B..+0x5F scan: none), no monster casts it.
- **Purify Air (83, combat only) → 0x5BF020(power, caster side):** each of the 10 cloud slots (game +0x202,
  11 bytes: +0 spell, +3 rounds left, +4 side the cloud lies on) on the caster's own side loses power rounds;
  at 0 the slot is cleared and text group 0x28 entry 0x61 shows with the cloud's name, else 0x62; no cloud on
  that side: entry 1. Rig (fight from explore with `selftest.encounter_every_step`, `fast-combat.enabled=false`
  so the messages can be read; party and monster HP poked high; Zoltan's Sorcery base poked to 100: at 0 the
  power-1 cast fizzled, difficulty nibble 2): power 1, no cloud → "NO EFFECT!" (entry 1); a Stinking Cloud poked
  into slot 0 (`69 01 32 05 00 01 64 32 00 00 01`: 5 rounds, side 0, group 1) and power 1 → `"STINKING CLOUD"
  DISSIPATES` (entry 0x62, the partial case), slot 5 → 4, then 3 after the round end; power 7 the next round
  fizzled ("!!FIZZLE!!"), so entry 0x61 (cloud cleared) was not seen `[?]` wording. The cloud then hit the party
  ("STINKING CLOUD 50%", "ZOLTAN GAGS UNCONTROLLABLY!").
- **AntiMagic (136, combat only) → 0x5BEFB0(power, caster side):** for each of the 22 party effects (table
  game +0x20A + 4 × side, 8 bytes each, value dword +0) of the **other** side (0x5B31A0), value −= power × 14,
  floored at 0: shortens or ends the enemies' Mystic Shield, Mirror Mirage, Time Stop and the rest. No message
  of its own.
- **Invisible Stalker (146) → 0x5BE5B0(caster, power):** a WIL test 0x5F1260(3, power × 14, 0): passes when
  random(1..WIL) ≥ power × 14 (so a higher power is harder). On a pass NPC 63 (the Astral Stalker, record at NPC
  table +0x246C) is made alive (flags bit 0) and placed in the party's area, its three pools set to
  min(power × 14, 100) % of their maximum (NPC table +0x7A10/12.. words, 0x41DD50 = a × b / 100), and a fight
  starts at once (0x5C4FF0(0, the NPC's group byte, ...) → 0x5C57E0, the encounter set-up) against the
  stalker's group (34) `[?]` on which side the stalker stands. The script function SummonStalker (0x5DB910) does
  the same set-up with full pools and no fight. Not castable in play: school 0, no item, no monster list.

