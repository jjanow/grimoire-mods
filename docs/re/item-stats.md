# Item stats: what the definition fields do, and what ASSAY shows (s34, 2026-12-08)

For the descriptions mod: which item numbers a player can be shown, what they mean in the code, and the exact
"identified" test. Static trace of build 3.0.0.0-R. Background: docs/re/items.md (the 8-byte item record, stacks,
identify bookkeeping, merges) and docs/re/data-pack.md (RPGITEMS.DBS, 0x4280A0); skills: docs/re/skills.md.
Text groups are named by their MASTER.TXT name (the code's group numbers are not the file order: e.g. code 0x20 =
@GUI, 0x31 = @NPCTAGS, 7 = @RACES, 0x10 = @MONSTYPE, 0x11 = @ITEMCLASSES, 0x12 = @CONDITIONS, 0x15 =
@RESISTANCES, 0x16 = @SKILLS, 9 = @EQUIP, 0x45 = @CONTAINER, 0x46 = @ULINK, 0x47 = @ATKTYPE, 4 = @ATTRIBUTES,
0xE = @SPELLS, 1 = @GENERAL).

## Item stats

### The definition record (0x72 bytes; address from 0x566340(0x13, 0, 0x72, id), cdecl; 0x4280A0 copies it, thiscall)

Readers in brackets. "Assay" = the ASSAYPANEL line routines below.

| Offset | Meaning |
|---|---|
| word +0 | flags: bit 0 `[?]` (spares armour from destruction spells), 1 *MAGICAL*, 2 two-handed (assay "Two-Handed"), 6 used up when charges run out, 7 can be SHARPENed, 8 INCANT may not backfire (0x56E7B0), 9 stacks by quantity, 10 INDESTRUCTIBLE, 11 can be POISONed, 12 FRAGILE (Iajitsu can shatter it, 0x5CF0F0), 13 its skill (+8) helps identify, 14 `[?]` (spared by destruction spells), 15 *LETHAL* |
| word +2 | races that may equip: bit (race − 1), 14 races; bit 14 = females only (0x5F48B0) |
| word +4 | classes that may equip: bit (class − 1), 15 classes (0x5F48B0) |
| +6 | item type (`@ITEMTYPE`): 1 Armor, 2 Weapon, 3 Shield, 4 Missile, 5 Magic Item, 6 Scroll, 7 Musical |
| +7 | item class (`@ITEMCLASSES` index; also as a character: `"` = 34 Spell Tome, `!` = 33 Book, `,` = 44 Carrier, `$` = 36 Viewable, `<` = 60 Map Fragment, `8` = 56 Ancient Bones) |
| +8 | the item's skill (`@SKILLS`): weapon skill, use skill, identify helper (with bit 13), Scribe/Arcanum for books |
| +9 | container kind (`@CONTAINER`); non-zero = a container ("CARRY #"), not sellable |
| +0xA | equip location (`@EQUIP`: 1 Head, 2 Arms, 3 Upper, 4 Lower, 5 Feet, 6 Prime, 7 Alter, 8 Ring, 9 Adorn, 10 Quill); 0 = cannot be equipped. Equipment slot = location (character +0x2DD + 12·location) |
| +0xB | range (weapons; shown as "RANGE n") |
| +0xC | monster id (`@MONSTERS`): bane target (below); for Ancient Bones, whose bones |
| +0xD | bane race (`@RACES`) |
| +0xE | bane class or monster type (`@MONSTYPE`) |
| +0xF | bane subtype (code group 0x29, presumably `@SUBTYPE` `[?]`) |
| +0x10, short +0x11 | attribute and bonus while equipped (→ character +0x198 + 4·attribute, 0x5F3B40) |
| +0x13, short +0x14 | resistance and bonus while equipped (→ +0x1C6 + 4·type) |
| +0x16, +0x17 | skill and bonus while equipped (→ +0x20A + 4·skill, capped 100) |
| +0x19 | identify difficulty (Assaying target; Super ID gate) |
| +0x1A | "SAVE": resistance to destruction (destroyed if random(1..power × 14) > it, 0x514CE0; Iajitsu shatter if random(1..skill) > it + 1 and FRAGILE) |
| +0x1B / +0x1C | use kind (spell slot 1..5) when used outside combat / in combat (0x56E7B0); 0 = no use there. The assay shows +0x1C, else +0x1B |
| word +0x1E | value ("COST"; shop prices, docs/re/skills.md Barter) |
| word +0x20 | flags: bit 13 can be FORGEd, 14 can be ENCHANTed, 15 merges by charges (negative = also *STACKABLE* and "equip" text GUI 0xC1) |
| short +0x22 | weight in tenths of a pound ("W.W LBS"; × quantity into character +0x26) |
| +0x24 | curse level (copied into the worn copy, bits 20..22, at equip 0x5F4A30; the slot then refuses another item, 0x5F48B0) |
| short +0x25 | armour ("AC n"; with the forge level into slot byte +0x2DB and character +0x3A) |
| short +0x27 | to-hit ("TOHIT n"): summed for all worn items into character +0x3F, and the weapon's is added again in the attack (below) |
| short +0x29 | to-hit against the bane targets ("HITVS n") |
| +0x2B, +0x2C | damage dice: count, sides ("DMG nDm") |
| +0x2D | attack kinds, bit k = `@ATKTYPE` k+1: 0 BASH, 1 JAB, 2 SWING, 3 LASH, 4 THROW, 5 SHOOT, 6 MELEE |
| +0x2E + k | attack name per kind (`@ATKMODE`/`@ATKDESC`, docs/re/orders.md) |
| shorts +0x36 + 2k | armour's defence change against attack kind k (k 0..5; e.g. Leather Armor JAB −20, SWING −10) |
| +0x42 | ammunition kind a launcher takes (docs/re/items.md) |
| +0x43..+0x5A | merge recipes: partners, products, **skill** (+0x53..; not a tier), needed value (docs/re/skills.md) |
| +0x5B..+0x5F | spell per use kind 1..5 (`@ULINK`: SCRIBE, INCANT, PEN, PEN VS (on hit), EQUIP) |
| +0x60..+0x64 | power per use kind |
| +0x65, +0x66 | charges: random range for a new item; assay shows "CHG" only if +0x66 > 1 |
| +0x67 | while worn, every condition tick (0x5F28F0): conditions 1..4 (Hitpoints, Spirit, Vitality, Magic) with bit k set change by +1, or −1 if bit k+4 is set |
| short +0x68 | charge regain period (−1 = never used up) |
| +0x6B, +0x6C | use effects `[?]` (animation/sound) |
| +0x6D | picture |
| +0x6E | map fragment / viewable index (class `<`) |

Not placed: +1, +0x18, +0x1D, +0x6A, +0x6F..+0x71 `[?]`.

### The item copy (8 bytes) beyond docs/re/items.md

Dword +4 flags: bits 0..7 owner/origin id; **bits 8..9 origin**: 0 "ORIGINAL ISSUE", 1 made at place (code group
0xC name by the low byte `[?]` which list), 2 belongs to NPC (low byte = NPC id, shown in quotes; that NPC's own
items identify without a roll), 3 "MERGED"; bit 10 `[?]` (assay icon variant); bits 11..13 sharpen level;
14..16 forge level; 17..19 poison level; 20..22 curse level (worn copy); 23 enchanted; 24 critical
("*CRITICAL*"); 25 identified.

### What the stats do in play

- **Equip check** 0x5F48B0(char; id): location ≠ 0, the slot's current item not cursed (bits 20..22), race bit
  in +2, class bit in +4, not (+2 bit 14 and male).
- **Wearing** (0x5F3B40, run after every equip change): weight, to-hit sum (+0x3F, clamped ±127), attribute,
  resistance and skill bonuses, armour per slot (+0x2DB = +0x25 + forge level, clamped ±125) and total (+0x3A).
- **Attack** (0x5CF0F0, combat lane): attack score = Agility + 0x5F07B0 (clamp(0, 40, +0x3C..+0x3F), which
  includes every worn item's to-hit) + weapon skill (Accuracy added for THROW/SHOOT) + Enchant Weapon value + 32 if
  the weapon is enchanted + **the weapon's to-hit again** + HITVS if the target matches a bane field (its monster
  id +0xC, race +0xD, class/type +0xE or subtype +0xF). Defence includes the armour at the hit location's
  +0x36 + 2k for the attack kind. Damage = (+0x2B + 1 if sharpened or a bane hit) d (+0x2C), plus the
  ammunition's dice for SHOOT.
- **Craft levels** wear down: sharpen −1 per hit; forge −1 on the armour piece each time it is hit; poison −1
  per hit, and on a hit that leaves the target alive it makes a Toxin save against the attacker's weapon skill or
  gets 3 × level Poison; the enchantment is cleared when the blow kills a target whose flag +0x18 bit 7 is set
  `[?]` what that bit marks. Hit-location armour
  (0x5F08E0) adds the forge level a second time (it is already in +0x2DB) `[?]` bug or intent.
- **Charges, stacks, merges**: docs/re/items.md. Shops: value × mark-up (docs/re/skills.md, Barter).

### What ASSAY shows (the game's own stat panel)

- ASSAY action (0x58FEA0, explore/camp; needs capability 8): the item on the pointer or picked on the bar. If
  the copy is not identified it tries 0x58F710 (docs/re/skills.md, Assaying): "FAILED TO ID [itm]" or "IDENTIFIED
  [itm]". Then, for an item held on the pointer, it opens **ASSAYPANEL** (constructor 0x423690(parent, name,
  item record*, x, y, super-ID allowed); vtable ASSAYPANEL; the 8-byte copy at panel +0x99, page at +0xB9,
  super-ID allowed at +0xBD; a click toggles the page when allowed, 0x426F20). Also opened from the equipment
  screen (0x4EE4C0; where its flag comes from `[?]`) and the workshop list (0x620840, which always passes "not
  allowed").
- **Super ID page allowed** (0x58FEA0): party Improved Identify value (effect 11) ≥ definition +0x19, or the
  item's Super ID entry is already in the journal (0x5F6E20(0, id, id, 2) ≠ −1). The journal (game +0x21E0, 2000
  entries of 5 bytes, kind = byte +4 & 3; kind 2 = Super ID) gets the entry from 0x56E6A0 / 0x58FB30 (Super ID
  power ≥ +0x19; also script and NPC callers) with "NEW ENTRY IN QUEST JOURNAL".
- **Draw** 0x4266D0: picture (+0x6D), four header lines, seven body lines, then the race list (`@RACES` 1..14
  highlighted by word +2, "Female" for bit 14) and class list (`@MONSTYPE` 1..15 by word +4).
  - Header, page 0: 0x4238B0(line 1..4): weight; "COST n"; "CARRY #" / "QTY n" / "CHG n"; status
    (*CRITICAL* / *LETHAL* / *MAGICAL* / *STACKABLE / BUY/SELL).
    Page 1 (Super ID): 0x423DD0: "* SUPER ID *"; "SAVE n"; the +0x67 condition list ("Hitpoints+", ...);
    "CURSED n" or the craft it accepts (SHARPEN, POISON, ENCHANT, FORGE).
  - Body, page 0 (dispatcher 0x4264F0, lines 1..7): 0x424440 skill name (+8); 0x4245A0 "EQUIP TO <location>" /
    "Two-Handed" / GUI 0xC1 / "ITEM NOT EQUIPPED"; 0x424830 class name (+7) or container kind; 0x4249D0 by type:
    Armor/Shield "AC n", Weapon/Missile "DMG nDm" and "RANGE n", else the spell name; 0x424DB0 weapon attack
    kinds (first six letters, "-" between) or the spell's use kind and "POWER n"; 0x425180 FRAGILE! /
    INDESTRUCTIBLE!; 0x425340 origin (ORIGINAL ISSUE / place / "NPC" / MERGED).
    Page 1 (dispatcher 0x4265E0): 0x425590 attribute and resistance bonuses ("Str 5 Fir 10", three-letter names);
    0x425880 skill bonus; 0x425AB0 "TOHIT n", "HITVS n"; 0x425CF0 "VS <race>"; 0x425EA0 "VS <class/type>";
    0x426050 "VS <subtype>" or "These are bones of:"; 0x426280 "VS <monster>" or the bones' owner in quotes.
  - Each line routine is thiscall on the panel (`this` = panel, item at +0x99) and writes through 0x427EF0 /
    0x60DE50 into the panel's text; a mod that wants the game's wording can call them on its own panel object, but
    it is simpler to format from the definition fields above.
- So the game hides the bonus lines (attribute, resistance, skill, to-hit, banes, save, curse) behind Super ID;
  the always-visible page has weight, value, count, status, skill, location, class, AC or damage/range, attack
  kinds or spell and power, durability and origin.
- **LOOK** with an item on the pointer (0x590A80 → 0x5903D0) shows the item's ID.TXT text (group `@NNNNN` = id;
  0x4DA7D0(10, 6, line, group)). SUPERID.TXT (TXT entry 7) is the text the Quest Journal (Journal.cpp,
  0x50A2D0) shows for a Super ID entry (GAMETEXT for the other entry kinds).

### The test the mod should use

- **Show stats for this copy** iff `(copy dword +4 >> 25) & 1` (identified; what ASSAY requires before it opens
  the panel). The type bitset (`byte[game + 0x8B62 + id/8] >> (id % 8) & 1`, 0x613B70 / 0x5F5B00(id)) decides
  whether the *name* is shown (0x56E040 prints "?TYPE?" otherwise) and scribing; every identify except the shop's
  sets both (docs/re/items.md B8).
- **Super ID lines** (bonuses, banes, save, curse) iff party effect 11 value ≥ definition +0x19 or
  0x5F6E20(0, id, id, 2) ≠ −1, to match the game; or always, if the user decides the identified copy is enough
  `[?]` (a taste decision).

### Comparison (PLAN 2.86, s89)

What changes when an item goes on, read from the current build (retrore, `grim-spells`), for the info mod's
comparison (`mods/info/src/compare.rs`):

- **Equip 0x5F4A30** (record; item*, curse*): swaps the item with whatever is at its place (definition +0xA)
  and nothing else. A two-handed weapon (word +0 bit 2) going to Prime leaves the Alter item worn; the check
  0x5F48B0 (place not cursed, race +2 / class +4 masks, bit 14 of +2 with sex 1) doesn't look at bit 2 either.
  Only the panel greys e8 for a two-handed Prime item (docs/re/quick-equip.md).
- **Fixed (PLAN 2.87, s90, game-fixes `twohand.rs`, always on):** the equip's callers are the equipment screen
  0x5915A0 (item from the pointer; the old item back onto the pointer), the combat EQUIP order 0x5CE490
  (rpggameb.cpp; equips straight from the pack slot, whose address is the item* argument, after the check at
  0x5CE660; the EQUIP action 0x5912B0 asks the check at 0x59138C when play mode is 2), and creation 0x4EB450
  (the starting kit, check then equip per item). The fix hooks the check and the equip at their entries (both
  `push ebp; mov ebp, esp; push -1`) and the game load 0x58DA30. For party members only: after the equip of a
  two-handed Prime item the Alter item comes off through 0x5F4C50 into the first empty pack slot other than
  item*, and the bar is rebuilt (screen global 0x6C36B8, bar +0x1B4: 0x508900, 0x5088C0; the equipment screen
  doesn't rebuild it). The check refuses such a weapon when the Alter item is cursed (0x5F4C10) or the pack
  has no empty slot, and any Alter item beside a two-handed Prime item. Rig s90 (:90, Quick Start, buckler id 42
  and Caliburnus 217 planted): workshop Shift + right-click (buckler into the sword's old cell, the knife into
  the next), the equipment screen with the sword on the pointer (knife onto the pointer, buckler into the pack,
  bar redrawn after the rebuild was added), the buckler beside the sword ("ITEM CANNOT BE EQUIPPED"), a full
  pack ("INVENTORY FULL!"), a cursed buckler ("Wooden Buckler IS CURSED!"), a save with both loaded (buckler in
  the pack). The combat order was not tried on the rig `[?]` (no Quick Start item could be equipped in a fight,
  orders.md).
- **Recompute 0x5F3B40**: over the 11 places, load (+0x26, tenths of a pound) = sum of weight +0x22 x quantity
  (copy byte 3); to-hit (+0x3F) = sum of +0x27, clamped -127..127; attribute / resistance / skill bonuses from
  +0x10/+0x11, +0x13/+0x14, +0x16/+0x17; a place's armour (record +0x2DB + 12 x place) = +0x25 + forged levels
  (copy bits 14..16), clamped -125..125, and IAC (+0x3A) is their sum (same clamp). So a shield left in the Alter
  hand beside a two-handed weapon kept adding its armour (until 2.87). Whether combat lets it parry there `[?]`.
- The enchantment's +32 to-hit (copy bit 23) is not in this sum: the attack adds it for the weapon used ("What the stats do in play" above).

Rig (s89, display :89, Quick Start, items planted with `mem.py`; one Wooden Buckler written into Flint's Alter
place): exploring bar (one line per member who can wear it; KING KULL can't wear Caliburnus and is left out;
Galen's and Lucia's unidentified worn items give "not identified: -"); an unidentified Caliburnus shows only "Not
identified" and "Can wear"; workshop with Flint selected (Leather Armor "Armour +6 (IAC 10) ... Better: more
armour"; Caliburnus vs his Hunting Knife +23.5 average damage, no verdict as it's magical), King Kull selected
("KING KULL can't wear it"; a second Wooden Buckler "Same armour"); equipment screen opened from Flint's hand
slot (Caliburnus with "Wooden Buckler stays in the Alter hand"; the worn buckler with the other members' lines)
and with Tab from the workshop (Robin Hood's), Tab back and Escape: the exploring bar's panel as before. The
panels' hand slots: the worn item with the other members' lines.

### Text for players

Line templates for an item tooltip (values from the definition; `{x}` filled by the mod; lines left out when the
field is 0):

```
{name} ({class}, {type})
{w} lbs  value {cost}  {QTY/CHG n}
Skill: {skill}  Equip: {location}
DMG {n}d{m}{+1 sharp} range {r}: {kinds}
AC {ac}{+forge}; vs JAB {-20} SWING {-10}
To-hit {+t} (counts twice when wielded)
{attr} {+a}  {res} {+r}  {skill} {+s}
Bane: {race/class/monster} hit {+h},
 +1 damage die
```
```
Spell: {spell} power {p} ({use kind})
Durability: save {s}{ FRAGILE/INDESTR.}
Cursed {c}: cannot be removed
While worn: {Hitpoints +1 per tick}
Crafts: can be {SHARPEN/POISON/
 FORGE/ENCHANT}ed; now {sharp 3, ...}
```
