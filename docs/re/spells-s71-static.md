# Seven special spells from the code (item 2.67, s71 static lane)

Static reading of Grimoire.exe (current Steam build), a Ghidra project of Grimoire.exe (program `Grimoire.exe`).
No game runs. All seven are target kind 6 ("special"): 0x5BB090 calls the handler **0x5C10E0(caster, spell,
power, skill)** (caster = the casting combatant from 0x56BFD0, skill = the casting skill value), which switches
on the spell id. Its default prints "NOTHING HAPPENS" (`@GENERAL` 8). Texts: `@GENERAL` = group 1,
`@SPELLTEXT` = 0x28, `@NPCTAGS` = 0x31, spell names = 0xE (lines as `rsf.py group` numbers them). "Side" =
combatant +0x18 bit 3. [d] = read from the decompiled code.

## 58 Knock Knock → 0x5BE2A0(power, skill)

- Target: the **first lock record (kind 0xE) on the party's own cell** (0x55FCF0(cell +0xA37F, 0xE, 0), any
  tag). Not the cell in front, no item, no choice. [d]
- No lock: "? NOTHING TO UNLOCK ?" (`@GENERAL` 94), sound 0x2E. Lock level (byte +5) 0: "LOCK CANNOT BE
  PICKED!" (`@GENERAL` 117). [d]
- Otherwise: **opens when random(1 .. skill + power × 30) ≥ level × 10 + 10**. [d] Success: sound 0x16, the
  lock record is unlinked (0x5602F0, same as a key), "SUCCESS!" (`@GENERAL` 36). The key word (+3) and the trap
  byte (+6) are read but **not used**: a trapped lock opens without its trap going off, unlike PICK LOCK. [d]
- Failure: sound 0x2E, "FAILED!" (`@GENERAL` 32); then a second roll random(1 .. skill + power × 30) ≥ level
  (0x5C3A50); if that also fails, 0x574810(level) springs a trap: it picks an entry for that level and the
  party's cell (0x5746A0), prints its line from text group 0x40, and casts that spell at the party through
  0x5BB090. [d] Which table, and whether group 0x40 is `@TRAPMSGS`: `[?]`.
- Each message is followed by a 1 s pause (0x5A2340(1000)).

## 19 MindRead → 0x5E48D0(caster, power)

- First it runs **script event 11 (OnMindRead)** of the NPC being met (0x5D8350(11, power) → 0x4D6CB0, power
  passed to the script). If the NPC's script has that handler and it returns non-zero, that is all: the NPC's
  own reaction (e.g. NPC55, guide fertile-crescent/wilderness.md). [d]
- Otherwise it reads the met NPC's (world +0x27E) **topic list**: world +0x23A + NPC × 0x200, up to 32 names of
  16 bytes, each with a level byte (+0xD). For each topic with level > 0 whose looked-up entry (0x5EFE60) does
  not have flag bit 26 (entry +0x20): it counts as readable; if the NPC's flag bit 4 (NPC table +1) is clear
  **and topic level ≤ power**, it prints `..."[des]"...` (`@NPCTAGS` 5) with that entry's text (+0x10). [d]
- Afterwards: no readable topic → "The mind of [npc] is completely blank!" (`@NPCTAGS` 48); readable topics but
  none shown (all above the power, or NPC flag bit 4 set) → "You fail to read the mind of [npc]." (49). [d]
- So: power sets how deep the read goes (topics up to that level); NPC flag bit 4 blocks the list entirely
  `[?]` what bit 4 means otherwise (not listed in npcs.md). What +0x27E holds when cast outside a meeting
  (last NPC met?) `[?]`; flag bit 26 of an entry and the entry record itself `[?]`.

## 80 Psychometry and 122 Wizard Eye → map routine 0x5C1080(power, mode) → 0x5C0030(power × 31, mode)

Mode mapping in 0x5C10E0, confirmed [d]: 63 Locate Item → 1, **80 Psychometry → 1**, 91 Safe Haven → 4,
**122 Wizard Eye → 0**, 157 FluoroScope → 2, 171 Danger Sense → 3.

- Common to all modes: sound 0x1D; an orb opens over the view and grows to **power × 31** px (0x4E2B40, `[?]`
  radius or diameter); it shows the **whole current area** (every cell whose area byte = the party's area, walls
  and floor types, 0x618C40 with no visited filter) and the party's position and facing; it stays until key code 1
  (Escape `[?]`) or 13 (Enter), or a click (0x5C3A90 == 2), then shrinks. [d]
- **Power 7 or more** (spells 63, 80, 91, 122, 157, 171 only): before the orb, 0x58E7C0 sets the "revealed" bit
  (G + 0x7B90) of every cell of the current area, so the **automap keeps the whole area** afterwards. [d]
- **Mode 0 (Wizard Eye):** the map only, no marks (wall colour 0x11, floor 0x12, orb 5). [d]
- **Mode 1 (Locate Item, Psychometry):** plus, on each cell of the area that holds an item lying on the floor
  (map record kind 10; first such record per cell), that **item's picture** (definition +0x6D). [d] Mode 2
  (FluoroScope) runs the same item pass with other colours. So Psychometry and Locate Item behave the same in
  this routine; no other Psychometry code path was found in 0x5C10E0. [d]
- (For reference: mode 3 marks unvisited cells with a kind-9 record tag 0x21 of action 2 or 61; mode 4 marks
  unvisited cells whose byte +0x3FA3 is 0 and adds them to the set at G + 0x6BBE. [d])

## 83 Purify Air → 0x5BF020(power, caster side)

- Needs a caster combatant (0x5C10E0 falls to "NOTHING HAPPENS" without one); spell data says combat only.
- Goes through the **10 cloud slots** (combat object +0x202, 11 bytes each; filled by 0x5BD240 when a cloud spell
  lands: +0 spell id, +3 rounds left, +4 the side it hangs over). For **each cloud over the caster's own side**:
  rounds left −= power. [d]
  - ≤ 0: sound 0x6E, `"[tag]" DISPELLED!` (`@SPELLTEXT` 97, tag = the cloud spell's name), slot cleared. [d]
  - else: sound 0xBA, `"[tag]" DISSIPATES` (98), the cloud keeps the rest. [d]
- No cloud over the caster's side: "NO EFFECT!" (`@SPELLTEXT` 1). Clouds over the enemy side are left alone.
  Cloud durations are capped at 10 rounds, so power 10 clears any cloud. [d]

## 136 AntiMagic → 0x5BEFB0(power, caster side)

- Needs a caster combatant (else "NOTHING HAPPENS"). No message of its own. [d]
- For all **22 persistent effects** of the **opposing side** (0x5B31A0(side) = the other side; table at combat
  object +0x20A + 4 × side), the value (time left in effect ticks, and the strength for effects read as an
  amount) drops by **power × 14**, not below 0 (0x5BDC50). [d] The effects: Direction, Detect Secret, True
  Seeing, Lighting, Feather Fall, Fire Walking, Water Walking, Spider Scale, Sonic Barrier, Trap Glue, Identify,
  Improved Identify, Deflection, Mirror Mirage, Enchant Weapon, Mystic Shield, Armorplate, Time Stop, Magic
  Bells, Luck Angel, Scarab, Magic Moth (spell-scripts.md). PERSIST values are capped at 1000. [d]
- Not touched: clouds, conditions on characters, spells already in effect on single targets. [d]
- Monsters that cast it (Celestian Watchman, Lord Ahriman) would do the same to the party's effects, if their casts reach this handler (`[?]` not traced).

## 146 Invisible Stalker → 0x5BE5B0(caster, power)

- Check: the caster's **WIL** (attribute 3) via 0x5F1260(3, power × 14, 0): passes when random(1 .. WIL) ≥
  power × 14. **Higher power makes it harder** (power 7 needs a roll of 98). [d] On failure nothing is printed
  by this routine and the cast returns false `[?]` what the caller shows.
- Success brings in **NPC 63, the Astral Stalker** (`@NPCS` 63; monster group 34, levels 16-20, dormant in the
  data, never joins): NPC flags bit 0 (alive) set; area (+0x58) = the party's area (+0xA387); behaviour program
  1 = kind 2 with word 15000 (+0x4C/+0x4E; kind 2 `[?]`); countdown (+0x5C) 1500. Its live hit points, vitality
  and magic (live record +0/+4/+8) are set to **min(power × 14, 100) % of their maxima**. Then 0x5C4FF0(0,
  group, 0, −1, 0) opens the **meeting with it at once**, as a map "meet" event does. [d]
- What the meeting then does is NPC63.CS's business; its header says the Stalker, when summoned, goes after
  another NPC to kill him, goes inactive when a timer runs out, and the Deathstone confuses it. `[?]` how
  the spell-summoned Stalker behaves (ally, pursuer or foe) without a rig cast.
