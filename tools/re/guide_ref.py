#!/usr/bin/env python3
"""Tables for the guide's Reference part (2.58, lane ref, s69). Prints Markdown to stdout only.

usage: guide_ref.py GAME_DIR recipes             all merge recipes: product, pair, skill, need, product's use
       guide_ref.py GAME_DIR spells              learnable spells A-Z (school, lists, cost, save, target,
                                                 effect from the NNN.SPL script) and one circle table per list
       guide_ref.py GAME_DIR bestiary FAMILY     monsters of one @MONSTYPE family (people, beasts, uncanny), or
                                                 npcs: people with a record of their own who never join
       guide_ref.py GAME_DIR items KIND          items of one kind (weapons, armour, magic, consumables, other)
       guide_ref.py GAME_DIR companions          the joinable NPCs' monster records
       guide_ref.py GAME_DIR fountains           every fountain and magic pool: effects, amount, message

Fields: docs/re/item-stats.md (RPGITEMS), docs/re/spell-window.md (SPELLDAT), docs/re/spells.md and
docs/re/spell-scripts.md (scripts), docs/re/skills.md (MERGE), docs/re/npcs.md (NPCDAT), and the MONSTERS.DBS
record decoded in the ref lane (0x549BD0 monster build; layout in the comment of `Monster`). Rows are ordered by
our own keys (stated in each table's comment), never in a source's order. Run with `python3 -I`; the output goes
into guide/content/reference/ pages (facts as tables), never committed as a bulk dump.
"""
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from tables_wiki import BOOK_CLASS, Data, clean  # noqa: E402

ITEM = 0x72
MREC = 0xAA
LIST_NAME = ["Wizard", "Cleric", "Necromancer", "Thaumaturge", "Sage"]  # SPELLDAT +2..+6
TARGET = ["caster", "one ally", "party", "one foe", "all foes", "one foe group", "special", "party effect",
          "summon", "illusion"]


def short(d: Data, grp: str, i: int) -> str:
    g = d.grp(grp)
    return g[i].split(",")[0].strip() if 0 < i < len(g) else ""


# ---------------------------------------------------------------- items helpers

def use_spell(d: Data, i: int, combat: bool):
    """Spell and power an item casts when used (out of combat +0x1B / in combat +0x1C; spell +0x5A + kind)."""
    r = d.item(i)
    k = r[0x1C] if combat else r[0x1B]
    if not k:
        return None
    sp = r[0x5A + k]
    return (short(d, "SPELLS", sp), r[0x5F + k]) if sp else None


# ---------------------------------------------------------------- recipes

def recipes(d: Data) -> None:
    from tables_wiki import resolve, slots
    I, S = d.grp("ITEMS"), d.grp("SKILLS")
    pairs = set()
    for i in range(1, 1024):
        for _k, pa, _pr, _sk, _v in slots(d, i):
            if pa > 0:
                pairs.add((min(i, pa), max(i, pa)))
    rows = []
    for a, b in pairs:
        pr, sk, v = resolve(d, a, b)
        use = use_spell(d, pr, False) or use_spell(d, pr, True)
        u = f"{use[0]} {use[1]}" if use else ""
        x, y = sorted((clean(I[a]), clean(I[b])))
        rows.append((S[sk] if sk else "~", v if sk else 0, clean(I[pr]), f"{x} + {y}", u))
    print(f"<!-- guide_ref.py recipes: {len(rows)} recipes; order: skill, need, product, pair (our key) -->")
    cur = None
    for sk, v, prod, pair, u in sorted(rows):
        if sk != cur:
            cur = sk
            name = "No skill needed" if sk == "~" else sk
            print(f"\n### {name}\n\n| Need | Makes | Use (spell, power) | From |\n| --- | --- | --- | --- |")
        print(f"| {v if sk != '~' else '-'} | {prod} | {u} | {pair} |")


# ---------------------------------------------------------------- spells

COND = {}  # filled from @CONDITIONS


KW = {}   # script constant -> (kind, value), from docs/re/spell-script-keywords.tsv
NAMES = {}  # "condition" / "resistance" -> the game's text group, filled by spells()


def load_kw(d: Data) -> None:
    tsv = Path(__file__).resolve().parents[2] / "docs" / "re" / "spell-script-keywords.tsv"
    for line in tsv.read_text().splitlines()[1:]:
        f = line.split("\t")
        if len(f) >= 5 and f[1] == "c" and f[2].lstrip("-").isdigit():
            KW[f[0]] = (f[4], int(f[2]))
    NAMES["condition"], NAMES["resistance"] = d.grp("CONDITIONS"), d.grp("RESISTANCES")


def game_name(word: str, kind: str) -> str:
    """A script constant by the game's own name for its value (condition or resistance)."""
    if kind == "resistance" and word == "FEAR":
        return "Mental"  # the scripts' FEAR is read as resistance 10 (Cold); game-fixes makes it Mental
    k = KW.get(word)
    g = NAMES.get(kind)
    if k and g and k[0].startswith(kind) and 0 < k[1] < len(g):
        n = g[k[1]]
        return {"Insane": "Insanity", "FizzleField": "Fizzle Field", "MissileShield": "Missile Shield",
                "MagicShield": "Magic Shield", "Paralyzation": "Paralysis",
                "Unconscious": "Unconsciousness"}.get(n, n)
    return nice(word)


def nice(word: str) -> str:
    fix = {"HITPOINTS": "HP", "TRUESEEING": "True Seeing", "DETECTSECRET": "Detect Secret",
           "IMPIDENTIFY": "Improved Identify", "SONICBARRIER": "Sonic Barrier", "MAGICBELLS": "Magic Bells",
           "FIREWALKING": "Fire Walking", "WATERWALKING": "Water Walking", "LIGHTING": "Light", "MIRRORMIRAGE": "Mirror Mirage",
           "ENCHANTWEAPON": "Enchant Weapon", "MYSTICSHIELD": "Mystic Shield", "ARMORPLATE": "Armour Plate",
           "TIMESTOP": "Time Stop", "LUCKANGEL": "Luck Angel", "SPIDERSCALE": "Spider Scale",
           "FEATHERFALL": "Feather Fall", "MAGICSHIELD": "Magic Shield", "MISSILESHIELD": "Missile Shield",
           "FIZZLEFIELD": "Fizzle Field", "PARALYZATION": "Paralysis", "PETRIFIED": "Petrification",
           "INSANE": "Insanity", "INVISIBLE": "Invisibility", "UNCONSCIOUS": "Unconsciousness",
           "SLEEP": "Sleep", "NONCORPOREAL": "non-corporeal", "WATERCLASS": "water"}
    return fix.get(word, word.replace("_", " ").title())


def dice(expr: str) -> str:
    expr = expr.replace(" ", "")
    m = re.search(r"MULTIDICE\(([^,()]+),(\d+),(\d+)\)", expr)
    if m:
        n = m.group(1)
        return f"{m.group(2)}d{m.group(3)}" + (" per power" if n == "POWER" else f" ×{n.lower()}")
    m = re.search(r"DICE\(([^,()]+(?:\([^()]*\))?[^,()]*),(\d+)\)", expr)
    if m:
        n = m.group(1)
        if n == "POWER":
            return f"(power)d{m.group(2)}"
        return f"({n.lower().replace('*', '×')})d{m.group(2)}"
    return ""


def spell_effect(script: str) -> str:
    """A terse own-words summary of what a NNN.SPL script does (keywords: docs/re/spell-scripts.md)."""
    s = re.sub(r"(?m)^\s*REM.*$", "", script)
    defs = defaultdict(list)
    for k, v in re.findall(r"(?m)^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.+?)\s*$", s):
        defs[k].append(v.replace(" ", ""))
    parts = []

    def chain(v):
        """Every definition reachable from v (variables followed), first to last."""
        out, todo, seen = [], [v], set()
        while todo:
            x = todo.pop(0)
            for name in re.findall(r"[A-Z_][A-Z0-9_]*", x):
                if name in defs and name not in seen:
                    seen.add(name)
                    out += defs[name]
                    todo += defs[name]
        return out

    def dice_of(v):
        for x in [v] + chain(v):
            dd = dice(x)
            if dd:
                return dd
        return ""

    def options(v):
        """Conditions a CHOOSE/IF variable can stand for."""
        if v not in defs:
            return [v]
        last = defs[v][-1]
        m = re.match(r"(?:CHOOSE|IF)\((.*)\)$", last)
        if not m:
            return [v]
        args = [a for a in re.split(r",(?![^()]*\))", m.group(1))[1:]]
        out = []
        for a in args:
            out += options(a) if a in defs else [a]
        return out

    save_types = []
    for t in re.findall(r"RESIST\(CASTEE,([A-Z]+)\)|SAVREDUCT\([^,]+,([A-Z]+)", s.replace(" ", "")):
        x = game_name(t[0] or t[1], "resistance")
        if x not in save_types:
            save_types.append(x)
    seen = set()
    for tgt, cond, amt in re.findall(r"ADDCND\(\s*(\w+)\s*,\s*(\w+)\s*,\s*(.+?)\)\s*$", s, re.M):
        amt = amt.replace(" ", "")
        who = "" if tgt == "CASTEE" else " the caster"
        if cond == "HITPOINTS":
            last = defs[amt][-1] if amt in defs else amt
            m = re.match(r"IF\((?:NOT\()?IS(?:SUB)?TYPE\(CASTEE,(\w+)\)\)?,(-?)\w+,(-?)\w+\)$", last)
            dd = dice_of(amt)
            if m:
                txt = f"damage {dd or '(varies)'}; heals {nice(m.group(1)).lower()} kinds"
            elif amt.startswith("-") or last.startswith("-"):
                txt = f"damage {dd or '(varies)'}" + (f" to{who}" if who else "")
            else:
                txt = f"heals {dd or 'HP'}" + (f" ({who.strip()})" if who else "")
            key = txt
        elif cond in ("SPIRIT", "VITALITY", "MAGIC", "MORALE"):
            neg = amt.startswith("-") or (amt in defs and defs[amt][-1].startswith("-"))
            c = "spirit" if cond == "MORALE" else nice(cond).lower()
            txt = ("lowers " if neg else "raises ") + c + (f" of{who}" if who else "")
            key = txt
        else:
            names = [game_name(o, "condition").lower() for o in options(cond)]
            neg = amt.startswith("-")
            txt = ("lessens " if neg else "") + " or ".join(dict.fromkeys(names))
            key = txt
        if key not in seen:
            seen.add(key)
            parts.append(txt)
    for tgt, cond in re.findall(r"CLEARCND\(\s*(\w+)\s*,\s*(\w+)\s*\)", s):
        parts.append("slays outright" if cond == "HITPOINTS" else "cures " + game_name(cond, "condition").lower())
    for eff in re.findall(r"PERSIST\(\s*(\w+)\s*,", s):
        parts.append("party effect " + nice(eff))
    for _t, att, inc in re.findall(r"ATTMAGIC\(\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)", s):
        low = any("-(POWER" in x or "-POWER" in x for x in defs.get(inc, []))
        parts.append(("lowers " if low else "raises ") + att.title())
    res = re.findall(r"RESMAGIC\(\s*\w+\s*,\s*(\w+)", s)
    if len(res) > 3:
        parts.append("changes resistances")
    else:
        parts += [game_name(r, "resistance") + " resistance up" for r in res]
    m = re.search(r"SUMMON\(\s*([A-Z_]+)", s)
    if m:
        parts.append("summons " + nice(m.group(1)).lower())
    for fn, txt in (("MAC(", "armour"), ("MTHAC(", "to-hit"), ("MATKS(", "attacks"), ("UNCURSE(", "uncurses items"),
                    ("ROTARMOR(", "rots armour"), ("ROTWEAPONS(", "rots weapons"), ("ENHANCE(", "raises a skill"),
                    ("BOOST(", "boosts")):
        if fn in s:
            parts.append(txt)
    if "CLOUD(" in s:
        parts.append("lingers as a cloud")
    if save_types and any(p.startswith("damage") for p in parts):
        parts.append(f"cut by {'/'.join(save_types)} resistance")
    only = sorted({nice(x).lower() for x in re.findall(r"IFTHEN\(NOT\(IS(?:SUB)?TYPE\(CASTEE,(\w+)\)\)\)", s.replace(" ", ""))})
    if only:
        parts.append("only on " + ", ".join(only))
    immune = sorted({nice(x).lower() for x in re.findall(r"EXIT\s*=\s*IS(?:SUB)?TYPE\(\s*CASTEE\s*,\s*(\w+)", s)})
    if immune:
        parts.append("not on " + ", ".join(immune))
    return "; ".join(dict.fromkeys(parts))


# Hand-read corrections where the keyword summary misreads a script (each read in the ref lane, s69) and the
# special spells, which have no script: SPELLDAT +9 = 6 sends them to the case table 0x5C10E0 (cases 0x13, 0x3A,
# 0x3F, 0x46, 0x50, 0x53, 0x58, 0x5B, 0x5C, 0x7A, 0x80, 0x88, 0x8F, 0x92, 0x9D, 0xAA, 0xAB, 0xAF, 0xBB, 0xDA).
SPECIAL = "special, coded in the game"
EFFECT_FIX = {
    "AntiMagic": SPECIAL, "MindRead": SPECIAL, "Knock Knock": SPECIAL, "Matter Clone": SPECIAL,
    "Purify Air": SPECIAL, "Dimension Door": SPECIAL, "Teleport": SPECIAL, "Divination": SPECIAL,
    "Raise Dead": SPECIAL,
    "Wizard Eye": SPECIAL + "; shares a map routine with Locate Item and Danger Sense",
    "Locate Item": SPECIAL + "; shares a map routine with Wizard Eye and Danger Sense",
    "Danger Sense": SPECIAL + "; shares a map routine with Wizard Eye and Locate Item",
    "Locate Person": SPECIAL,
    "Recharge": SPECIAL + ": adds power charges to the held item, up to its maximum",
    "Astral Travel": SPECIAL + ": if 1..power beats 1..5, moves the party to one fixed place",
    "Banish Undead": "only on undead: slays on a failed save; a ghost that saves may go berserk; fails if a roll "
                     "on the target's level beats the caster's level",
    "Bless": "raises spirit, armour, to-hit and Death resistance; curses Vamphyr, undead and necromancers instead",
    "Blight": "disease; full strength on plants, cut by System resistance on others",
    "Deep Freeze": "damage power×25..100, cut by Cold resistance",
    "Freezing Sphere": "damage power×25..100, cut by Cold resistance",
    "Drain Cloud": "lowers vitality (cut by Aqua resistance); may slay water kinds; lingers as a cloud",
    "Energy Bolt": "damage (power)d4, cut by Galvanic resistance; heals electric kinds; on water kinds the caster "
                   "takes it",
    "Leaping Sparks": "damage 2d2 per power, cut by Galvanic resistance; heals electric kinds; on water kinds the "
                      "caster takes it",
    "Lightning Bolt": "damage 3d4 per power, cut by Galvanic resistance; heals electric kinds; on water kinds the "
                      "caster takes it",
    "Fireball": "damage 3d4 per power, cut by Fire resistance; heals fire kinds",
    "FireStorm": "damage 4d8 per power, cut by Fire resistance; heals fire kinds; lingers as a cloud",
    "Iceball": "damage 3d4 per power, cut by Cold resistance; heals ice kinds",
    "Hurricane": "damage 4d6 per power, cut by Aqua resistance; heals water kinds; lingers as a cloud",
    "Shrill Sound": "damage (power)d4, cut by Sonic resistance; radar-sighted kinds take more and are blinded",
    "Magic Drain": "moves magic from the target to the caster; may slay magical kinds",
    "Vitality Drain": "moves vitality from the target to the caster; may slay water kinds and plants",
    "Wither": "moves vitality from the target to the caster",
    "Suffocate": "slays outright unless an Air save; not on golems, undead, astral, infernal, non-corporeal, "
                 "robots, vampires, elementals",
    "Life Drain": "damage scaled by power, cut by System resistance, given to the caster as HP; not on undead or "
                  "non-corporeal; a Death save avoids it",
    "Cosmic Gate": "slays astral and infernal foes outright",
    "Holy Word": "slays non-corporeal, undead and infernal foes outright",
    "Disintegrate": "slays outright unless a System save",
    "Summoning I": "summons mythical kinds; may turn hostile",
    "Summoning II": "summons mythical, elemental or dragon kinds; may turn hostile",
    "Aquagenesis": "summons marine kinds; may turn hostile",
    "Read Magic": "raises Scribe",
    "Haste": "raises Speed; more attacks",
    "Slow": "lowers Speed; fewer attacks",
    "Chilling Touch": "damage (power)d6, cut by Cold resistance; lowers the armour of crystal kinds",
    "Cone of Cold": "damage 3d4 per power, cut by Cold resistance; paralyses water kinds",
    "Fog of Frost": "paralysis, cut by Cold resistance; lingers as a cloud",
    "Hold Monsters": "paralysis unless the target's Will beats the spell",
    "Hold Undead": "paralysis of undead",
    "Resurrection": "heals HP, then vitality; not on Vamphyr or Aeorb",
    "Cure Light Wounds": "heals 4 HP per power",
    "Psyonic Blast": "damage (power)d2 and insanity, cut by Mental resistance; not on IQ below 20",
    "Rainbow Rays": "paralysis, petrification or insanity; damage 3d6 per power",
    "Dispel Magic": "strips shields, protection and spell boosts from the target",
    "Ventriloquism": "confusion or fear",
    "Illusion": "summons illusory monsters, real only if more foes believe than disbelieve",
    "Nightmare": "summons illusory monsters, real only if more foes believe than disbelieve",
    "VivoGenesis": "summons living creatures; may turn hostile",
}
# spells whose script is mended by game-fixes `spell_scripts` (docs/bugs-fixed.md)
FIXED = {"Suffocate", "Detect Invisible", "Drain Cloud", "Power Nimbus", "Cosmic Gate", "Holy Word",
         "Crypt Clarion", "Comet of Doom", "Magic Drain", "Life Drain", "Rainbow Rays", "Shrill Sound",
         "Hold Monsters", "Hold Undead", "Aquagenesis", "Ventriloquism", "Death Cloud", "Devil Wind", "Dread",
         "Summon Undead", "Summoning II", "Summon Hellspawn"}


def spells(d: Data) -> None:
    load_kw(d)
    SP, PG, RS = d.grp("SPELLS"), d.grp("PAGES"), d.grp("RESISTANCES")
    dat = d.p.entry(d.p.find("SPELLDAT.DBS"))
    rows, lists = [], defaultdict(list)
    teach = {d.item(i)[0x5B] for i in range(1, 1024)}  # SCRIBE link: a spellbook item teaches it
    for i in range(1, len(SP)):
        r = dat[i * 16: i * 16 + 16]
        fl = struct.unpack_from("<I", r, 12)[0]
        if fl & (1 << 14) or not r[8] or r[8] >= len(PG) or not SP[i].strip():
            continue
        name = SP[i].strip()
        try:
            eff = spell_effect(d.p.entry(d.p.find(f"{i:03d}.SPL")).decode("latin1"))
        except KeyError:
            eff = SPECIAL
        eff = EFFECT_FIX.get(name, eff) or SPECIAL
        if name in FIXED:
            eff += " (script mended by game-fixes)"
        circles = [(r[2 + k], LIST_NAME[k]) for k in range(5) if r[2 + k]]
        for c, ln in circles:
            lists[ln].append((c, name))
        modes = fl & 0x3F
        where = "combat only" if modes == 4 else ("exploring only" if modes == 1 else "")
        save = RS[r[1]] if r[1] else "-"
        tgt = TARGET[r[9]] if r[9] < len(TARGET) else "?"
        li = ", ".join(f"{ln[:3]} {c}" for c, ln in sorted(circles)) or ("book only" if i in teach else "none")
        rows.append((name, PG[r[8]].title(), li, r[7],
                     save, tgt + (f", {where}" if where else ""), eff, i))
    print(f"<!-- guide_ref.py spells: {len(rows)} learnable spells; order: name (A-Z) -->")
    print("| Spell | School | Lists (circle) | Mana per power | Save | Target | Effect (from its script) |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for n, sc, li, cost, sv, tg, eff, _i in sorted(rows):
        print(f"| {n} | {sc} | {li} | {cost} | {sv} | {tg} | {eff} |")
    print("\n<!-- per list: circle, then name -->")
    for ln in LIST_NAME:
        print(f"\n### {ln} list ({len(lists[ln])} spells)\n\n| Circle | Spells |\n| --- | --- |")
        by = defaultdict(list)
        for c, n in lists[ln]:
            by[c].append(n)
        for c in sorted(by):
            print(f"| {c} | {', '.join(sorted(by[c]))} |")


# ---------------------------------------------------------------- bestiary

# MONSTERS.DBS, 256 records of 0xAA bytes, names `@MONSTERS` (identified, plural, unidentified, plural, group).
# Read by the monster build 0x549BD0 (ref lane, s69) unless noted:
#   +0 class/type (`@MONSTYPE`, character +0x2C), +1 subtype (`@SUBTYPE`, +0x2D), +3 sex (+0x2B), +4 race (+0x2A)
#   +6 + 4k (min, max) shorts, rolled min + 0..(max-min-1) x difficulty x 20 / 100 (0x569DE0): k 0 IQ and WIS,
#      1 STR, 2 SPE, 3 AGI, 4 CON, 5 MET, 6 magic, 7 HP, 8 group size (0x5CA6A0), 9 level, 10 vitality,
#      11 skills (0x54A800), 12 WIL
#   +0x3A, +0x3D companion entries: byte +0 the monster (often itself), +1 the chance in percent, raised with the
#      fight level (0x5CAD10, from the group set-up 0x5CA6A0); +2 [?]; action 10 (0x5C8680) tests byte +0
#   +0x42, +0x43, +0x44, +0x59 attacks, extra attacks, extra-attack chance, 4th count (0x549B60; combat.md)
#   +0x45..+0x4E action list (0x5C7EC0, 0 ends it), short +0x4F conditional mask
#   +0x53..+0x57 hit-location names (`@HITLOCS`), +0x5B + 2s natural armour per location, +0x6B.. chances
#   +0x73 + k resistance k + 1 (`@RESISTANCES` 1..16; character +0x1C5 + 4k)
#   +0x84 + 2i ten item words: natural weapons and gear (0x54A480 equips them)
#   dword +0x98 flags: bit 6 water (only met in water; Swimming), 7 Iajitsu, 10 Deflection, 11 Lethal Blow,
#      13 summonable, 14 Diplomacy (skills set in 0x54A800); 12 -> character +0x18 bit 7, needs a magic weapon
#      (combat.md step 7); 0, 8, 15, 18, 20 copied to other character flags [?]
#   +0x9C treasure table (TREASURE.DBS), dword +0x9E and short +0xA2: value = int(+0xA2 x (1 + 0.1 x (level -
#      min level))) + dword +0x9E into character +0x22 [?] (presumably the experience it is worth), +0xA4 NPC
ACTION = {2: "advances", 3: "falls back", 8: "uses items", 10: "calls for help", 15: "counters spells"}
SPELL_CATS = {4: 4, 5: 1, 11: 7, 12: 9, 13: 6, 14: 10}  # action -> SPELLGRP category (0x5C9D50 4, 0x5C9F80 1)
FAMILIES = {"people": range(1, 16), "beasts": (17, 18, 19, 20, 21), "uncanny": (16, 22, 23, 24, 25, 26, 27, 28)}


class Monsters:
    def __init__(self, d: Data):
        self.d = d
        self.m = d.p.entry(d.p.find("MONSTERS.DBS"))
        self.sg = d.p.entry(d.p.find("SPELLGRP.DBS"))
        self.MO, self.IT = d.grp("MONSTERS"), d.grp("ITEMS")

    def rec(self, i):
        return self.m[i * MREC:(i + 1) * MREC]

    def pair(self, i, k):
        return struct.unpack_from("<hh", self.rec(i), 6 + 4 * k)

    def name(self, i):
        n = next((x.strip(" |") for x in self.MO[i].split(",") if x.strip(" |")), f"#{i}")
        return n.replace(" ~ ", " ").replace("'|'", "'").replace("|", "")

    def drops(self, i):
        """The group's TREASURE.DBS table (+0x9C; docs/re/items.md): 'item chance%' per slot; table 133 is the
        common one (the three magic keys at 2 % each) and is not listed."""
        t = self.rec(i)[0x9C]
        if not t or t == 133:
            return "-" if t == 133 else "none"
        tre = self.d.p.entry(self.d.p.find("TREASURE.DBS"))
        r = tre[t * 0x65:(t + 1) * 0x65]
        out = []
        for k in range(20):
            it = struct.unpack_from("<H", r, 1 + 2 * k)[0]
            if it:
                lo, hi = r[0x3D + k], r[0x51 + k]
                n = clean(self.IT[it]).split(",")[0]
                out.append(f"{n} {r[0x29 + k]}%" + (f" ×{lo}-{hi}" if hi > lo else f" ×{lo}" if lo > 1 else ""))
        return "; ".join(out) or "-"

    def unid(self, i):
        f = [x.strip() for x in self.MO[i].split(",")]
        return f[2] if len(f) > 2 and f[2] not in ("*", "") and f[2] != f[0] else ""

    def items(self, i):
        r = self.rec(i)
        return [x for x in (struct.unpack_from("<h", r, 0x84 + 2 * k)[0] for k in range(10)) if x > 0]

    def actions(self, i):
        out = []
        for a in self.rec(i)[0x45:0x4F]:
            if not a:
                break
            out.append(a)
        return out

    def spells(self, i):
        cats = {SPELL_CATS[a] for a in self.actions(i) if a in SPELL_CATS}
        g = self.sg[i * 0x50:(i + 1) * 0x50]
        out = []
        for k in range(16):
            sp, cat = g[k], g[0x10 + k]
            if sp and cat in cats:
                n = short(self.d, "SPELLS", sp)
                if n and n not in out:
                    out.append(n)
        return out

    def where(self, enc, chk):
        """monster -> MAPLIST region names (random tables, placed fights, companion groups)."""
        MAP = self.d.grp("MAPLIST")
        hit = defaultdict(set)
        for area in set(enc.zones) | set(enc.placed):
            reg = chk[area * 0x111] if (area + 1) * 0x111 <= len(chk) else 0
            rn = MAP[reg] if 0 < reg < len(MAP) else "other areas"
            for g in enc.groups(area) | enc.placed[area]:
                hit[g].add(rn)
        for _ in range(2):  # companion groups come with their leader
            for g in range(1, 256):
                r = self.rec(g)
                for o in (0x3A, 0x3D):
                    if r[o] and hit.get(g):
                        hit[r[o]] |= hit[g]
        return hit

    def abilities(self, i):
        r, d = self.rec(i), self.d
        out = []
        for it in self.items(i):
            ir = d.item(it)
            n = clean(self.IT[it]).split(",")[0]
            for k, verb in ((2, "on hit"), (3, "on a bane hit")):
                if ir[0x5B + k]:
                    out.append(f"{n}: {short(d, 'SPELLS', ir[0x5B + k])} {verb}")
            if struct.unpack_from("<H", ir, 0)[0] >> 15 & 1 and ir[0x2B]:
                out.append(f"{n} is lethal")
        sp = self.spells(i)
        if sp:
            out.append("casts " + ", ".join(sp))
        fl = struct.unpack_from("<I", r, 0x98)[0]
        if fl >> 12 & 1:
            out.append("hit only by magic weapons")
        if fl >> 11 & 1:
            out.append("Lethal Blow skill")
        for a in dict.fromkeys(self.actions(i)):
            if a in ACTION:
                out.append(ACTION[a])
        if fl >> 6 & 1:
            out.append("water only")
        return list(dict.fromkeys(out))


def dmg(d: Data, it: int) -> str:
    r = d.item(it)
    n = clean(d.grp("ITEMS")[it]).split(",")
    return f"{n[0]} {r[0x2B]}d{r[0x2C]}" if r[0x2B] else n[0]


def bestiary(d: Data, family: str) -> None:
    from followup_enc import Enc
    mo = Monsters(d)
    enc = Enc(GAME)
    chk = d.p.entry(d.p.find("CHKPOINT.DBS"))
    where = mo.where(enc, chk)
    MT, ST, RS = d.grp("MONSTYPE"), d.grp("SUBTYPE"), d.grp("RESISTANCES")
    types = FAMILIES.get(family, range(256))
    npcd = d.p.entry(d.p.find("NPCDAT.DBS"))
    joinable = {npcd[n * 0x94] for n in range(1, len(npcd) // 0x94)
                if struct.unpack_from("<I", npcd, n * 0x94 + 1)[0] >> 1 & 1 or n in (23, 33)}
    CK = d.grp("CHKPOINTS")
    npc_area = {}
    for n in range(1, len(npcd) // 0x94):
        a = npcd[n * 0x94 + 0x58] or npcd[n * 0x94 + 0x5A]
        npc_area.setdefault(npcd[n * 0x94], CK[a] if 0 < a < len(CK) else "-")
    rows = []
    for i in range(1, 256):
        r = mo.rec(i)
        if family == "npcs":  # people with their own record who do not join
            if not r[0xA4] or i in joinable:
                continue
        elif r[0xA4] or r[0] not in types:
            continue
        lv, hp, grp = mo.pair(i, 9), mo.pair(i, 7), mo.pair(i, 8)
        res = [(r[0x73 + k], RS[k + 1]) for k in range(16)]
        hi = ", ".join(f"{n} {v}" for v, n in sorted(res, key=lambda t: (-t[0], t[1])) if v >= 50)
        lo = ", ".join(f"{n} {v}" for v, n in sorted(res, key=lambda t: (t[0], t[1])) if v <= 5)
        nac = sum(r[0x5B + 2 * s] for s in range(5))
        weap = "; ".join(dmg(d, it) for it in mo.items(i) if d.item(it)[0x2B])
        kind = ST[r[1]].lower() if r[1] and r[1] < len(ST) else ""
        if family == "people" and r[4]:
            kind = ", ".join(x for x in (d.grp("RACES")[r[4]], kind) if x)
        un = mo.unid(i)
        atk = f"{r[0x42]}" + (f" (+{r[0x43]} at {r[0x44]}%)" if r[0x44] else "")
        rows.append((MT[r[0]], lv[0], lv[1], mo.name(i), un, kind, f"{lv[0]}-{lv[1]}", f"{hp[0]}-{hp[1]}",
                     f"{grp[0]}-{grp[1]}", atk, weap, nac, hi or "-", lo or "-", "; ".join(mo.abilities(i)) or "-",
                     mo.drops(i), npc_area.get(i) if family == "npcs" else
                     ", ".join(sorted(where.get(i, ()))) or "no table"))
    print(f"<!-- guide_ref.py bestiary {family}: {len(rows)} monsters; order: type, then level, then name -->")
    cur = None
    for t, _a, _b, name, un, kind, lv, hp, grp, atk, weap, nac, hi, lo, ab, dr, wh in sorted(rows):
        if t != cur:
            cur = t
            print(f"\n### {t}\n\n| Monster | Sub | Level | HP | Group | Attacks | Weapons | Armour | "
                  f"Resists 50+ | Resists 5- | Abilities | Drops | Met in |\n" + "| --- " * 13 + "|")
        nm = name + (f" ({un})" if un else "")
        print(f"| {nm} | {kind or '-'} | {lv} | {hp} | {grp} | {atk} | {weap or '-'} | {nac} | {hi} | {lo} | {ab} "
              f"| {dr} | {wh} |")


# ---------------------------------------------------------------- items

# Kinds: item type (+6, `@ITEMTYPE`) and class (+7, `@ITEMCLASSES`); class 0 = monsters' body parts (skipped).
CONSUMABLE = {"Potion", "Plant", "Reagent", "Food", "Drink", "Organic", "Crystal", "Gem", "Stone"}
KINDS = {
    "weapons": lambda t, c: t == "Weapon",
    "ranged": lambda t, c: t == "Missile",
    "armour": lambda t, c: t in ("Armor", "Shield"),
    "magic": lambda t, c: t in ("Magic Item", "Musical", "Scroll"),
    "consumables": lambda t, c: t not in ITYPES and c in CONSUMABLE,
    "tomes": lambda t, c: t not in ITYPES and c in ("Spell Tome", "Book"),
    "other": lambda t, c: t not in ITYPES and c not in CONSUMABLE | {"Spell Tome", "Book"},
}
ITYPES = {"Weapon", "Missile", "Armor", "Shield", "Magic Item", "Musical", "Scroll"}
CLASS_ABBR = ["", "War", "Wiz", "Cle", "Thau", "Nec", "Ran", "Thief", "Tem", "Ber", "Jes", "Bard", "Met", "Pir",
              "Ass", "Sag"]


def who(r) -> str:
    mask = struct.unpack_from("<H", r, 4)[0]
    have = [CLASS_ABBR[k + 1] for k in range(15) if mask >> k & 1]
    if not have:
        out = "none"
    elif len(have) == 15:
        out = "all"
    elif len(have) >= 9:
        out = "all but " + ", ".join(CLASS_ABBR[k + 1] for k in range(15) if not mask >> k & 1)
    else:
        out = ", ".join(have)
    races = struct.unpack_from("<H", r, 2)[0]
    RA = ["", "Human", "Drow", "Barrower", "Wolfin", "Feyfolk", "Saurian", "Naga", "Drake", "Rhattu", "Leonar",
          "Aeorb", "Durendil", "Vamphyr", "Giant"]
    barred = sorted(RA[k + 1] for k in range(14) if not races >> k & 1)
    allowed = sorted(RA[k + 1] for k in range(14) if races >> k & 1)
    if barred and allowed:
        out += ("; not " + ", ".join(barred)) if len(barred) <= 7 else ("; only " + ", ".join(allowed))
    if races >> 14 & 1:
        out += "; women only"
    return out


class Sources:
    """item -> where the data places it: floor items (kind 10), LOADITEM/GETITEM records, hoards (HOARD, RNDHOARD,
    VENDOR -> TREASURE table), shop tables (NPCDAT +0x88), monster drops (MONSTERS +0x9C, table 133 left out);
    and where keys and quest items are asked for (lock records kind 14, USEITEM/VERIFYITEM ...)."""

    def __init__(self, d: Data):
        from world2_map import World
        self.d = d
        w = self.w = World(GAME)
        tre = d.p.entry(d.p.find("TREASURE.DBS"))
        self.found, self.used = defaultdict(list), defaultdict(list)
        CK = d.grp("CHKPOINTS")

        def table(t):
            r = tre[t * 0x65:(t + 1) * 0x65]
            for k in range(20):
                it = struct.unpack_from("<H", r, 1 + 2 * k)[0]
                if it:
                    yield it & 0xFFF, r[0x29 + k]

        def add(dct, it, src):
            if src not in dct[it]:
                dct[it].append(src)

        for x, y in w.all_cells():
            area = CK[w.area(x, y)] if w.area(x, y) < len(CK) else "?"
            for _r, b in w.cell_recs(x, y):
                k, d1 = b[0], struct.unpack_from("<H", b, 3)[0]
                if k == 10 and d1:
                    add(self.found, d1 & 0xFFF, area)
                elif k == 14 and d1:
                    add(self.used, d1 & 0xFFF, "lock in " + area)
                elif k in (9, 11, 13, 16, 17, 20, 23) and 0 < b[2] <= len(w.acts):
                    a = w.acts[b[2] - 1][1:]
                    if a in ("LOADITEM", "GETITEM") and d1:
                        add(self.found, d1 & 0xFFF, area)
                    elif a in ("USEITEM", "VERIFYITEM", "TAKEITEM", "UNLOCKITEM", "ITEMCHECK", "VERIFYEQUIP") and d1:
                        add(self.used, d1 & 0xFFF, area)
                    elif a in ("HOARD", "RNDHOARD", "VENDOR"):
                        for it, ch in table(b[5]):
                            add(self.found, it, area + ("" if ch >= 100 else f" ({ch}%)"))
        npcd = d.p.entry(d.p.find("NPCDAT.DBS"))
        NP = d.grp("NPCS")
        for n in range(1, len(npcd) // 0x94):
            t = npcd[n * 0x94 + 0x88]
            if t:
                for it, _ch in table(t):
                    add(self.found, it, "shop: " + NP[n].split(",")[0].strip())
        mo = Monsters(d)
        for g in range(1, 256):
            t = mo.rec(g)[0x9C]
            if t and t != 133 and not mo.rec(g)[0xA4]:
                for it, ch in table(t):
                    add(self.found, it, "drop: " + mo.name(g) + ("" if ch >= 100 else f" ({ch}%)"))

    def where(self, it, n=4):
        f = self.found.get(it, [])
        out = "; ".join(f[:n]) + (f"; +{len(f) - n} more" if len(f) > n else "")
        return out or "-"


def bonuses(d: Data, r) -> str:
    AT, RS, SK = d.grp("ATTRIBUTES"), d.grp("RESISTANCES"), d.grp("SKILLS")
    out = []
    a, av = r[0x10], struct.unpack_from("<h", r, 0x11)[0]
    if a and av:
        out.append(f"{AT[a].split(',')[0].strip() if a < len(AT) else a} {av:+d}")
    rs, rv = r[0x13], struct.unpack_from("<h", r, 0x14)[0]
    if rs and rv:
        out.append(f"{RS[rs] if rs < len(RS) else rs} res {rv:+d}")
    sk, sv = r[0x16], struct.unpack_from("<b", r, 0x17)[0]
    if sk and sv:
        out.append(f"{SK[sk] if sk < len(SK) else sk} {sv:+d}")
    c = r[0x67]
    for k, nm in enumerate(("HP", "Spirit", "Vitality", "Magic")):
        if c >> k & 1:
            out.append(f"{nm} {'-' if c >> (k + 4) & 1 else '+'}1/tick")
    return ", ".join(out)


def traits(d: Data, r) -> str:
    w0 = struct.unpack_from("<H", r, 0)[0]
    MO, RA, MT = d.grp("MONSTERS"), d.grp("RACES"), d.grp("MONSTYPE")
    out = []
    if w0 >> 15 & 1 and r[0x2B]:
        out.append("lethal")
    if w0 >> 2 & 1:
        out.append("two-handed")
    if r[0x24]:
        out.append(f"cursed {r[0x24]}")
    if w0 >> 10 & 1:
        out.append("indestructible")
    if w0 >> 12 & 1:
        out.append("fragile")
    if w0 >> 0 & 1:
        out.append("critical")
    bane = [g[r[o]].split(",")[0].strip(" |") for o, g in ((0xC, MO), (0xD, RA), (0xE, MT)) if r[o] and r[o] < len(g)]
    if bane:
        hv = struct.unpack_from("<h", r, 0x29)[0]
        out.append(f"bane {'/'.join(bane)}" + (f" {hv:+d}" if hv else ""))
    w1 = struct.unpack_from("<H", r, 0x20)[0]
    crafts = [n for n, ok in (("sharpen", w0 >> 7 & 1), ("poison", w0 >> 11 & 1), ("forge", w1 >> 13 & 1),
                              ("enchant", w1 >> 14 & 1)) if ok]
    if crafts:
        out.append("takes " + "/".join(crafts))
    if r[9]:  # a container: CONTAIN.DBS record (kind) byte +0 = capacity (docs/re/items.md)
        out.append(f"holds {d.p.entry(d.p.find('CONTAIN.DBS'))[r[9] * 0x11]}")
    return ", ".join(out)


def spells_of(d: Data, r) -> str:
    UL = ["", "scribe", "use", "on hit", "on bane hit", "worn"]
    out = []
    for k in range(5):
        sp = r[0x5B + k]
        if sp:
            out.append(f"{UL[k + 1]}: {short(d, 'SPELLS', sp)} {r[0x60 + k]}")
    return "; ".join(out)


def charges(r) -> str:
    lo, hi = r[0x65], r[0x66]
    if hi <= 1:
        return ""
    reg = struct.unpack_from("<h", r, 0x68)[0]
    return f"{lo}-{hi}" + (" (never run out)" if reg == -1 else "")


def items(d: Data, kind: str) -> None:
    I, T, C, SK, EQ = d.grp("ITEMS"), d.grp("ITEMTYPE"), d.grp("ITEMCLASSES"), d.grp("SKILLS"), d.grp("EQUIP")
    AK = d.grp("ATKTYPE")
    src = Sources(d)
    test = KINDS[kind]
    rows = []
    for i in range(1, min(1024, len(I))):
        r = d.item(i)
        nm = clean(I[i]).split(",")[0].strip()
        if not r[7] or not nm:
            continue
        t = T[r[6]] if 0 < r[6] < len(T) else ""
        c = C[r[7]] if r[7] < len(C) else str(r[7])
        if not test(t, c):
            continue
        wt = struct.unpack_from("<h", r, 0x22)[0] / 10
        val = struct.unpack_from("<H", r, 0x1E)[0]
        base = [nm, c]
        if kind in ("weapons", "ranged"):
            kinds = "/".join(AK[k + 1].title() for k in range(7) if r[0x2D] >> k & 1)
            th = struct.unpack_from("<h", r, 0x27)[0]
            row = base + [SK[r[8]] if r[8] else "-", f"{r[0x2B]}d{r[0x2C]}" if r[0x2B] else "-",
                          str(r[0xB] or "-"), kinds or "-", f"{th:+d}" if th else "-", traits(d, r) or "-",
                          bonuses(d, r) or "-", spells_of(d, r) or "-", who(r), f"{wt:g}", str(val),
                          src.where(i)]
            key = (c, -(r[0x2B] * (r[0x2C] + 1)), nm)
        elif kind == "armour":
            ac = struct.unpack_from("<h", r, 0x25)[0]
            vs = ", ".join(f"{AK[k + 1].title()} {v:+d}" for k in range(6)
                           if (v := struct.unpack_from("<h", r, 0x36 + 2 * k)[0]))
            row = base + [EQ[r[0xA]] if r[0xA] < len(EQ) and r[0xA] else "-", str(ac), vs or "-",
                          traits(d, r) or "-", bonuses(d, r) or "-", spells_of(d, r) or "-", who(r), f"{wt:g}",
                          str(val), src.where(i)]
            key = (EQ[r[0xA]] if r[0xA] < len(EQ) else "", -ac, nm)
        elif kind in ("magic", "consumables"):
            row = base + [EQ[r[0xA]] if r[0xA] and r[0xA] < len(EQ) else "-", spells_of(d, r) or "-",
                          charges(r) or "-", bonuses(d, r) or "-", traits(d, r) or "-", f"{wt:g}", str(val),
                          src.where(i)]
            key = (c, nm)
        else:  # tomes, other
            used = "; ".join(src.used.get(i, [])[:3])
            row = base + [spells_of(d, r) or "-", traits(d, r) or "-", used or "-", f"{wt:g}", str(val),
                          src.where(i)]
            key = (c, nm)
        rows.append((key, row))
    heads = {
        "weapons": "Item | Class | Skill | Damage | Range | Attacks | To hit | Traits | Bonuses | Spells | Who | lbs | "
                   "Value | Found",
        "armour": "Item | Class | Slot | AC | Vs attack | Traits | Bonuses | Spells | Who | lbs | Value | Found",
        "magic": "Item | Class | Slot | Spells (power) | Charges | Bonuses | Traits | lbs | Value | Found",
        "tomes": "Item | Class | Spells (power) | Traits | Asked for at | lbs | Value | Found",
    }
    h = heads.get(kind) or heads["weapons" if kind == "ranged" else "magic" if kind == "consumables" else "tomes"]
    print(f"<!-- guide_ref.py items {kind}: {len(rows)} items; order: class, then strength or name (our key) -->")
    cur = None
    for key, row in sorted(rows):
        if key[0] != cur:
            cur = key[0]
            n = h.count("|") + 1
            print(f"\n### {cur or 'Unslotted'}\n\n| {h} |\n" + "| --- " * n + "|")
        print("| " + " | ".join(x.replace("|", "/") for x in row) + " |")


# ---------------------------------------------------------------- companions

# NPCDAT.DBS (64 x 0x94; docs/re/npcs.md): +0 MONSTERS group, dword +1 flags (bit 1 can join, 7 dormant, 14 Ego),
# +6 FEL needed to recruit, +0x58 area, +0x59 second area, +0x5A home, +0x60 20 carried item words, +0x88 shop.
# A join rolls the character from the group's (min, max) pairs (k 0 IQ and WIS, 1 STR, 2 SPE, 3 AGI, 4 CON,
# 5 MET, 6 magic, 7 HP, 9 level, 10 vitality, 12 WIL) and gives the SPELLGRP row's spells of kinds 5..13.
MADE_JOINABLE = {23: "game-fixes nefarge_joins", 33: "game-fixes boondoggle_joins"}
CHAPTER = {2: "great-dominion", 3: "kublai-axis", 4: "skulheim-plateau", 5: "gideon", 6: "fertile-crescent",
           8: "avian-mountains", 9: "waterport", 10: "inland-lochs", 12: "ravenlands"}


def companions(d: Data) -> None:
    mo = Monsters(d)
    npcd = d.p.entry(d.p.find("NPCDAT.DBS"))
    NP, CK, MT, RA = d.grp("NPCS"), d.grp("CHKPOINTS"), d.grp("MONSTYPE"), d.grp("RACES")
    chk, MAP = d.p.entry(d.p.find("CHKPOINT.DBS")), d.grp("MAPLIST")
    rows = []
    for n in range(1, len(npcd) // 0x94):
        r = npcd[n * 0x94:(n + 1) * 0x94]
        fl = struct.unpack_from("<I", r, 1)[0]
        if not (fl >> 1 & 1 or n in MADE_JOINABLE):
            continue
        g = r[0]
        m = mo.rec(g)
        lv, hp, mg = mo.pair(g, 9), mo.pair(g, 7), mo.pair(g, 6)
        cls = MT[m[0]] if m[0] < len(MT) else "?"
        race = RA[m[4]] if 0 < m[4] < len(RA) else "-"
        sg = mo.sg[g * 0x50:(g + 1) * 0x50]
        spdat = d.p.entry(d.p.find("SPELLDAT.DBS"))
        ids = {sg[k] for k in range(16) if sg[k] and 5 <= sg[0x10 + k] <= 13}
        # our order: mana cost per power (highest first), then name
        spells = [short(d, "SPELLS", i) for i in sorted(ids, key=lambda i: (-spdat[i * 16 + 7], -i))]
        spells = [x for x in spells if x]
        ws = [w & 0xFFF for w in (struct.unpack_from("<H", r, 0x60 + 2 * i)[0] for i in range(20)) if w]
        # our order: item value, highest first
        ws.sort(key=lambda w: -struct.unpack_from("<H", d.item(w), 0x1E)[0])
        carried = [clean(d.grp("ITEMS")[w]).split(",")[0] for w in ws]

        weap = [dmg(d, it) for it in mo.items(g)]
        both = list(dict.fromkeys(weap + carried))
        bags = sorted(c[7:] for c in both if c.startswith("Bag Of "))
        if len(bags) > 1:  # "Bag Of A; Bag Of B" -> "bags of A, B"
            both = [c for c in both if not c.startswith("Bag Of ")] + ["bags of " + ", ".join(bags)]
        name = NP[n].split(",")[0].strip()
        a = r[0x58] or r[0x5A]
        reg = chk[a * 0x111] if a else 0
        region = MAP[reg] if 0 < reg < len(MAP) else "-"
        if reg in CHAPTER:
            region = f"[{region}](../regions/{CHAPTER[reg]}/index.md)"
        rows.append((name, cls, race, f"{lv[0]}-{lv[1]}", f"{hp[0]}-{hp[1]}", f"{mg[0]}-{mg[1]}",
                     str(r[6]) if r[6] else "-", CK[r[0x58]] if r[0x58] < len(CK) and r[0x58] else "-",
                     CK[r[0x5A]] if r[0x5A] < len(CK) and r[0x5A] else "-", region,
                     "; ".join(both) or "-", ", ".join(spells) or "-",
                     ("dormant until woken; " if fl >> 7 & 1 else "") + MADE_JOINABLE.get(n, "")))
    print(f"<!-- guide_ref.py companions: {len(rows)} NPCs; order: name (A-Z); spells by mana cost (highest first), then spell number (highest first); "
          f"items by value -->")
    print("| Companion | Class | Race | Level | HP | Magic | FEL needed | Met in | Home | Region | Brings | Spells | "
          "Notes |")
    print("| --- " * 13 + "|")
    for row in sorted(rows):
        print("| " + " | ".join(x.strip("; ") or "-" for x in row) + " |")


# ---------------------------------------------------------------- fountains

# FOUNTAIN (pick a drinker, D1 effect flags, D2 amount, D3 `@FOUNTAIN` message) and MAGICPOOL (effects at once,
# D1 the same flags, D2 number of d6 per effect; a fountain's D2 is dice too, 0x576EF0, s70) per LOGFLAGS.TXT; the flag bits follow `@WATEREFX` (bit k-1 =
# entry k: +HP, +VIT, +MAG, -HP, -VIT, -MAG, cure mental, holy purify, cure light conditions, cure poison, cause
# disease, morph, poison, paralysis, stone). Checked against the shrine's two labelled fountains (HEALING! = 1,
# REFRESHING! = 2) and the TOXIC! fountain (4096 = cause poison). Records: kind-9 style events and wall or floor
# objects (kinds 1..5, byte +2 the action).
WATER = ["+HP", "+vitality", "+magic", "-HP", "-vitality", "-magic", "cures mind", "holy purify",
         "cures light conditions", "cures poison", "disease", "morph", "poison", "paralysis", "stone"]


def fountains(d: Data) -> None:
    from world2_map import ACT_KINDS, World
    w = World(GAME)
    CK, FT, MAP = d.grp("CHKPOINTS"), d.grp("FOUNTAIN"), d.grp("MAPLIST")
    chk = d.p.entry(d.p.find("CHKPOINT.DBS"))
    rows = []
    for x, y in w.all_cells():
        for _r, b in w.cell_recs(x, y):
            if not (b[0] in ACT_KINDS or 0 < b[0] < 6) or not 0 < b[2] <= len(w.acts):
                continue
            a = w.acts[b[2] - 1][1:]
            if a not in ("FOUNTAIN", "MAGICPOOL"):
                continue
            fl, amt, msg = struct.unpack_from("<H", b, 3)[0], b[5], b[6]
            eff = ", ".join(WATER[k] for k in range(15) if fl >> k & 1) or "nothing"
            area = w.area(x, y)
            reg = chk[area * 0x111] if (area + 1) * 0x111 <= len(chk) else 0
            rows.append((MAP[reg] if 0 < reg < len(MAP) else "Other areas", CK[area], x, y,
                         "fountain" if a == "FOUNTAIN" else "pool", eff,
                         f"{amt}d6",
                         FT[msg] if a == "FOUNTAIN" and 0 < msg < len(FT) else "-"))
    print(f"<!-- guide_ref.py fountains: {len(rows)} records; order: region, area, cell -->")
    print("| Region | Area | Cell | Kind | Effects | Dice | Message |\n| --- | --- | --- | --- | --- | --- | --- |")
    for reg, ar, x, y, k, eff, amt, msg in sorted(set(rows)):
        print(f"| {reg} | {ar} | ({x}, {y}) | {k} | {eff} | {amt} | {msg} |")


# ---------------------------------------------------------------- main

def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    global GAME
    GAME = Path(sys.argv[1])
    d = Data(GAME)
    cmd, args = sys.argv[2], sys.argv[3:]
    if cmd == "recipes":
        recipes(d)
    elif cmd == "spells":
        spells(d)
    elif cmd == "classes":
        from tables_wiki import classes
        classes(d)
    elif cmd == "bestiary":
        bestiary(d, args[0] if args else "all")
    elif cmd == "items":
        items(d, args[0] if args else "all")
    elif cmd == "fountains":
        fountains(d)
    elif cmd == "companions":
        companions(d)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
