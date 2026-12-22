#!/usr/bin/env python3
"""Print the wiki's data tables as Markdown, from the game's own data pack.

usage: tables_wiki.py GAME_DIR recipes          merge recipes, one row per pair, grouped by skill
       tables_wiki.py GAME_DIR spells [PAGE.md] spells by school (books, circles, cost, save); with PAGE.md the
                                                "Notes" column of that page's spell tables is carried over
       tables_wiki.py GAME_DIR classes          which spell lists each class learns, from which level
       tables_wiki.py GAME_DIR items            the strongest player weapons (6d6 average and up, plus two staves)
       tables_wiki.py GAME_DIR gear             per class: how many weapons, armour pieces, shields and instruments
                                                it may equip, and the items only one to three classes may equip
       tables_wiki.py GAME_DIR crafts           per class: the level each workshop craft comes at (Grimoire.exe
                                                table 0x68D3B0, docs/re/character.md level-up step 8)

Fields: docs/re/data-pack.md, docs/re/item-stats.md, docs/re/skills.md (MERGE recipes), docs/re/spell-window.md
(SPELLDAT), docs/re/character.md (GPC class rows). Run with `python3 -I`. Prints to stdout only; the tables go into
wiki pages (compiled facts), never a bulk dump into the repo.
"""

import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402

ITEM = 0x72
CLASS_ABBR = ["", "War", "Wiz", "Cle", "Thau", "Nec", "Ran", "Thief", "Tem", "Ber", "Jes", "Bard", "Met", "Pir",
              "Ass", "Sag"]
BOOK_LIST = ["Wiz", "Cle", "Nec", "Thau", "Sag"]  # SPELLDAT +2..+6: Sorcery, Holy, Unholy, Pagan, Sage
BOOK_CLASS = ["Wizard", "Cleric", "Necromancer", "Thaumaturge", "Sage"]
EXTRA_WEAPONS = ["Farulosonoth's Staff", "Apocalypse Stave"]
# older names in the wiki's spell tables, so their notes carry over
NOTE_ALIASES = {"dancing lights": "dancing light", "cure light cond": "cure light condition",
                "hold monsters": "hold monster", "devil wind": "devilwind",
                "undead ward": "ward undead / undead ward"}


class Data:
    def __init__(self, game: Path):
        self.p = Pack(game)
        self.s, self.g = self.p.texts()
        self.items = self.p.entry(self.p.find("RPGITEMS.DBS"))

    def grp(self, name: str) -> list[str]:
        a, c = next((a, c) for a, c in self.g if self.s[a] == "@" + name)
        return self.s[a : a + c]

    def item(self, i: int) -> bytes:
        return self.items[i * ITEM : (i + 1) * ITEM]


def clean(name: str) -> str:
    """`@ITEMS` strings are `identified name,unidentified name`; keep the first, without quotes."""
    return name.rsplit(",", 1)[0].strip().strip('"').strip()


def slots(d: Data, i: int):
    r = d.item(i)
    for k in range(4):
        pa = struct.unpack_from("<h", r, 0x43 + 2 * k)[0]
        pr = struct.unpack_from("<h", r, 0x4B + 2 * k)[0]
        yield k, pa, pr, r[0x53 + k], r[0x57 + k]


def resolve(d: Data, a: int, b: int):
    """The workshop's recipe check 0x61D040(a, b): slot k of a, then slot k of b, for k = 0..3."""
    for k in range(4):
        for x, y in ((a, b), (b, a)):
            _k, pa, pr, sk, v = list(slots(d, x))[k]
            if pa == y:
                return pr, sk, v
    return None


def recipes(d: Data) -> None:
    I, S = d.grp("ITEMS"), d.grp("SKILLS")
    stored = dead = 0
    pairs = set()
    for i in range(1, 1024):
        for _k, pa, pr, _sk, _v in slots(d, i):
            if pa > 0:
                stored += 1
                pairs.add((min(i, pa), max(i, pa)))
            elif pr > 0:
                dead += 1
    rows, notes, shadowed = [], [], []
    for a, b in sorted(pairs):
        ab, ba = resolve(d, a, b), resolve(d, b, a)
        pr, sk, v = ab
        ing = f"{clean(I[a])} + {clean(I[b])}" if a != b else f"2 × {clean(I[a])}"
        skill = S[sk] if sk else "none"
        if ba != ab:
            pr2, sk2, v2 = ba
            notes.append(f"{ing}: {clean(I[pr])} ({skill} {v}) when {clean(I[a])} is picked first, "
                         f"{clean(I[pr2])} ({S[sk2] if sk2 else 'none'} {v2}) when {clean(I[b])} is.")
            ing += " ¹"
        rows.append((skill if sk else "~none", clean(I[pr]), ing, v if sk else ""))
        for x, y in ((a, b), (b, a)):
            for _k, pa, pr3, sk3, v3 in slots(d, x):
                if pa == y and (pr3, sk3, v3) != ab:
                    shadowed.append(f"{clean(I[x])} lists {clean(I[y])} -> {clean(I[pr3])} "
                                    f"({S[sk3] if sk3 else 'none'} {v3}), never reached")
    print(f"<!-- tables_wiki.py recipes: {stored} stored recipe slots, {len(rows)} distinct pairs, "
          f"{dead} slots with no partner (never matched) -->")
    cur = None
    for skill, prod, ing, v in sorted(rows):
        if skill != cur:
            cur = skill
            name = "No skill (works on the item bar too)" if skill == "~none" else skill
            print(f"\n**{name}**\n\n| Makes | From | Need |\n|---|---|---|")
        print(f"| {prod} | {ing} | {v if v != '' else '-'} |")
    for n in notes:
        print(f"\n¹ {n}")
    for n in shadowed:
        print(f"<!-- {n} -->")
    for i in range(1, 1024):
        for _k, pa, pr, sk, v in slots(d, i):
            if pa <= 0 < pr:
                print(f"<!-- no partner: {clean(I[i])} -> {clean(I[pr])} ({S[sk] if sk else 'none'} {v}) -->")


def spell_rows(d: Data):
    SP, PG, RS = d.grp("SPELLS"), d.grp("PAGES"), d.grp("RESISTANCES")
    dat = d.p.entry(d.p.find("SPELLDAT.DBS"))
    for i in range(1, len(SP)):
        r = dat[i * 16 : i * 16 + 16]
        fl = struct.unpack_from("<I", r, 12)[0]
        if fl & (1 << 14) or not r[8] or r[8] >= len(PG) or not SP[i].strip():
            continue  # not learnable, or no school (never listed in the spell window)
        books = [(r[2 + k], BOOK_LIST[k]) for k in range(5) if r[2 + k]]
        yield i, SP[i].strip(), PG[r[8]].title(), books, r[7], RS[r[1]] if r[1] else "none"


def page_notes(path: Path) -> dict[str, str]:
    notes = {}
    for line in path.read_text().splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if line.startswith("| ") and len(cells) >= 4 and cells[0] not in ("Spell", "---"):
            notes[cells[0].lower()] = cells[-1]
    return notes


def spells(d: Data, page: Path | None) -> None:
    notes = page_notes(page) if page else {}
    for new, old in NOTE_ALIASES.items():
        if new not in notes and old in notes:
            notes[new] = notes[old]
    teach = set()
    for i in range(1, 1024):
        teach.add(d.item(i)[0x5B])  # SCRIBE link: a spellbook item that teaches this spell
    order = ["Fire", "Frost", "Air", "Water", "Earth", "Spirit", "Psyche", "Astral", "Infernal", "Necromantic",
             "Arcanum", "Eldritch"]
    rows = sorted(spell_rows(d), key=lambda t: (order.index(t[2]), min([c for c, _ in t[3]] or [99]), t[1]))
    cur = None
    for _i, name, school, books, cost, save in rows:
        if school != cur:
            cur = school
            print(f"\n**{school}**\n\n| Spell | Learned by (circle) | Cost | Save | Notes |\n|---|---|---|---|---|")
        lb = ", ".join(f"{b} {c}" for c, b in sorted(books)) or ("book only" if _i in teach else "none")
        print(f"| {name} | {lb} | {cost} | {save} | {notes.get(name.lower(), '')} |")


def classes(d: Data) -> None:
    gpc = d.p.entry(d.p.find("GPC.DBS"))
    MT = d.grp("MONSTYPE")
    print("| Class | Spell lists | First spell level | Picks (max) |\n|---|---|---|---|")
    for c in range(1, 16):
        b = 0xDB * c
        mask, picks, first = gpc[0x677 + b], gpc[0x678 + b], gpc[0x67A + b]
        lists = " and ".join(BOOK_CLASS[k] for k in range(5) if mask >> k & 1) or "none"
        print(f"| {MT[c]} | {lists} | {first} | {picks} |")


def who(mask: int) -> str:
    have = [CLASS_ABBR[k + 1] for k in range(15) if mask >> k & 1]
    if len(have) == 15:
        return "all"
    if len(have) >= 9:
        return "all but " + ", ".join(CLASS_ABBR[k + 1] for k in range(15) if not mask >> k & 1)
    return ", ".join(have)


def weapons(d: Data) -> None:
    I, SK, SP, UL, IC = d.grp("ITEMS"), d.grp("SKILLS"), d.grp("SPELLS"), d.grp("ULINK"), d.grp("ITEMCLASSES")
    MO, RA, MT = d.grp("MONSTERS"), d.grp("RACES"), d.grp("MONSTYPE")
    ammo = {"Arrow", "Bullet", "Power Cell", "Projectile", "Dart"}
    rows = []
    for i in range(1, 1024):
        r = d.item(i)
        n, sides, nm = r[0x2B], r[0x2C], clean(I[i])
        if not r[7] or not n or IC[r[7]] in ammo:  # item class 0: monsters' body parts
            continue
        if n * (sides + 1) / 2 < 21 and nm not in EXTRA_WEAPONS:  # 6d6 and up
            continue
        w0 = struct.unpack_from("<H", r, 0)[0]
        tags = [t for t, bit in (("Lethal", 15), ("two-handed", 2)) if w0 >> bit & 1]
        if r[0x24]:
            tags.append(f"cursed ({r[0x24]})")
        bane = [g[r[o]].split(",")[0].strip() for o, g in ((0xC, MO), (0xD, RA), (0xE, MT)) if r[o] and r[o] < len(g)]
        if bane:
            hv = struct.unpack_from("<h", r, 0x29)[0]
            tags.append(f"bane: {', '.join(bane)}" + (f" ({hv:+d} to hit)" if hv else ""))
        uses = [f"{UL[k + 1]} {SP[r[0x5B + k]].strip()} {r[0x60 + k]}" for k in range(5) if r[0x5B + k]]
        th = struct.unpack_from("<h", r, 0x27)[0]
        users = who(struct.unpack_from("<H", r, 4)[0])
        races = struct.unpack_from("<H", r, 2)[0]  # bit (race - 1); bit 14 = females only
        barred = [RA[k + 1] for k in range(14) if not races >> k & 1]
        if barred:
            users += "; not " + ", ".join(barred)
        if races >> 14 & 1:
            users += "; females only"
        rows.append((-n * (sides + 1), nm, SK[r[8]], f"{n}d{sides}", th, ", ".join(tags), users, "; ".join(uses)))
    print("| Weapon | Skill | Damage | To hit | Traits | Who can use | Spells (link, power) |\n|---|---|---|---|---|---|---|")
    for _k, nm, sk, dmg, th, tags, w, uses in sorted(rows):
        print(f"| {nm} | {sk} | {dmg} | {th:+d} | {tags} | {w} | {uses} |")


def gear(d: Data) -> None:
    """Equip masks (definition word +4, bit class - 1) of items that can be equipped (+0xA) and have a class (+7)."""
    I, IC, MT, IT = d.grp("ITEMS"), d.grp("ITEMCLASSES"), d.grp("MONSTYPE"), d.grp("ITEMTYPE")
    kinds = {2: "Weapons", 1: "Armour", 3: "Shields", 7: "Instruments"}
    total, per, few = {}, {c: {} for c in range(1, 16)}, {}
    for i in range(1, 1024):
        r = d.item(i)
        if len(r) < ITEM or not r[7] or not r[0xA]:
            continue
        mask = struct.unpack_from("<H", r, 4)[0]
        if not mask:
            continue
        users = [c for c in range(1, 16) if mask >> (c - 1) & 1]
        k = kinds.get(r[6])
        if k:  # counted kinds; the few-classes list below takes every equippable item (talismans too)
            total[k] = total.get(k, 0) + 1
            for c in users:
                per[c][k] = per[c].get(k, 0) + 1
        if len(users) <= 3:
            few.setdefault(" and ".join(MT[c] for c in users), []).append(f"{clean(I[i])} ({IC[r[7]]})")
    cols = ["Weapons", "Armour", "Shields", "Instruments"]
    print("| Class | " + " | ".join(f"{c} (of {total.get(c, 0)})" for c in cols) + " |")
    print("|---" * (len(cols) + 1) + "|")
    for c in range(1, 16):
        print(f"| {MT[c]} | " + " | ".join(str(per[c].get(k, 0)) for k in cols) + " |")
    print()
    for who_, items in sorted(few.items()):
        print(f"- {who_}: {', '.join(items)}")


def crafts(d: Data, game: Path) -> None:
    """Grimoire.exe 0x68D3B0: 7 bytes per class (class 1 first), byte k = the level craft k + 1 comes at, 0 = never."""
    b = (game / "Grimoire.exe").read_bytes()
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    nsec, osz = struct.unpack_from("<H", b, pe + 6)[0], struct.unpack_from("<H", b, pe + 20)[0]
    base = struct.unpack_from("<I", b, pe + 24 + 28)[0]
    off = None
    for s in range(nsec):
        vs, va, rs, ro = struct.unpack_from("<IIII", b, pe + 24 + osz + 40 * s + 8)
        if va <= 0x68D3B0 - base < va + max(vs, rs):
            off = 0x68D3B0 - base - va + ro
    MT, G = d.grp("MONSTYPE"), d.grp("GUI")
    names = [G[152 + k] for k in range(5)] + ["craft 6"]
    print("| Class | " + " | ".join(names) + " |\n" + "|---" * 7 + "|")
    for c in range(1, 16):
        row = b[off + (c - 1) * 7: off + (c - 1) * 7 + 6]
        print(f"| {MT[c]} | " + " | ".join(str(x) if x else "-" for x in row) + " |")


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    d = Data(Path(sys.argv[1]))
    cmd = sys.argv[2]
    if cmd == "recipes":
        recipes(d)
    elif cmd == "spells":
        spells(d, Path(sys.argv[3]) if len(sys.argv) > 3 else None)
    elif cmd == "classes":
        classes(d)
    elif cmd in ("items", "weapons"):
        weapons(d)
    elif cmd == "gear":
        gear(d)
    elif cmd == "crafts":
        crafts(d, Path(sys.argv[1]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
