#!/usr/bin/env python3
"""Everything the data says about one MAPLIST region, area by area (guide pilot, s69). Stdout only.

usage: region.py GAME_DIR list                 every @CHKPOINTS area with its MAPLIST region (CHKPOINT.DBS +0)
       region.py GAME_DIR region N [--loot]    region N (`rsf.py GAME group MAPLIST`): per area its cells, graph
                                               neighbours, exits, random encounters, NPCs, then every map record
       region.py GAME_DIR area N... [--loot]   the same for single areas by @CHKPOINTS number

Sources: CHKPOINT.DBS records of 0x111 bytes (area k at k * 0x111): +0 the MAPLIST region, +1 `[?]`, +7..+0xD the
area graph the NPCs walk (docs/re/npcs.md), +0x10D the cache item (docs/re/wiki-checks-world2.md). GLOBAL.MAP
records (docs/re/scene-script.md; action names and their D1..D3 meanings in LOGFLAGS.TXT), cell specials (flags
0x2x/0x3x with a destination are exits; specials that point at (0, 0) are some other cell feature `[?]`), kind-5
records with byte +2 = 18 (MOVEXY on a floor object: ladders and stairs, word +3 the far cell; the pairs point at
each other) and the actions of wall and floor objects (kinds 1..5, byte +2),
RANDENC.DBS / MONSTERS.DBS through followup_enc.py, NPCDAT.DBS area bytes +0x58/+0x59/+0x5A, TREASURE.DBS hoard
tables with --loot (docs/re/items.md). Game text is cut to 400 characters. Run with `python3 -I`; never commit
its output (game data); the guide states facts from it in its own words.
"""
import struct
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from followup_enc import Enc  # noqa: E402
from world2_map import ACT_KINDS, CELLS  # noqa: E402

R = 0x111
TEXT = {"TEXTMSG", "NARRATIVE", "TXTMSGSFX", "SIGN", "NARRATELOG", "GLOBTEXT", "GLOBNARR", "AUTOHINT", "QUESTLOG",
        "LEVELUP", "CUTSCENE", "ORACLE"}
ITEMS = {"USEITEM", "VERIFYITEM", "LOADITEM", "GETITEM", "TAKEITEM", "UNLOCKITEM", "ITEMCHECK", "VERIFYEQUIP",
         "VPITEM"}
NPC_D1 = {"SUMMONNPC", "MODIFYNPC", "RECRUITNPC", "KILLNPC", "NPCACTIVE", "ACTIVENPC", "MOVENPC", "WEAKENNPC"}
MOVES = {"MOVEXY", "MOVESCENE", "ASCENT", "DESCENT", "ASCENDSCENE", "DESCENDSCENE", "MOONGATE"}
PACKED = {"GATERAISE", "ALTERCGX", "CRUMBLECGX", "FADECGX", "EXECGXSTATE", "CGXTHREAD", "INCCTRLID", "EXECTRL",
          "ID2IDXY", "DELIDXY", "CTRLCMP", "RNDCTRLID", "CMPCTRLID"}


class Region:
    def __init__(self, game: Path, loot: bool):
        self.e = Enc(game)
        self.w = self.e.w
        self.chk = self.w.p.entry(self.w.p.find("CHKPOINT.DBS"))
        self.npcd = self.w.p.entry(self.w.p.find("NPCDAT.DBS"))
        self.tre = self.w.p.entry(self.w.p.find("TREASURE.DBS")) if loot else None
        self.cells = defaultdict(list)
        for x, y in self.w.all_cells():
            self.cells[self.w.area(x, y)].append((x, y))

    def c(self, i):
        return self.w.grp("CHKPOINTS", i)

    def item(self, i):
        return self.w.grp("ITEMS", i & 0xFFF)

    def mon(self, i):
        return self.e.names[i] if 0 <= i < len(self.e.names) else f"?{i}"

    def region_of(self, a):
        return self.chk[a * R] if (a + 1) * R <= len(self.chk) else -1

    def xy(self, v):
        return "here" if not v else f"({v & 0xFF},{v >> 8})"

    def hoard(self, t):
        if self.tre is None or not 0 <= t < len(self.tre) // 0x65:
            return ""
        r = self.tre[t * 0x65:(t + 1) * 0x65]
        out = []
        for i in range(20):
            it = struct.unpack_from("<H", r, 1 + 2 * i)[0] if 1 + 2 * i + 2 <= 0x29 else 0
            if it:
                lo, hi = r[0x3D + i], r[0x51 + i]
                out.append(f"{self.item(it)} {r[0x29 + i]}%" + (f" x{lo}-{hi}" if hi > lo else f" x{lo}" if lo > 1 else ""))
        return f" [picks {r[0] or 'up to 20'}: " + "; ".join(out) + "]"

    def desc(self, b):
        w = self.w
        k = b[0]
        d1 = struct.unpack_from("<H", b, 3)[0]
        d2, d3 = b[5], b[6]
        tag = f"tag{b[7] & 0x7F}{'*' if b[7] & 0x80 else ''}"
        if k == 10:
            return f"ITEM {self.item(d1)} ({d1 & 0xFFF}) x{d2} {tag}"
        if k == 14:
            kind = "VAULT" if b[2] == ord("V") else chr(b[2]) if 32 < b[2] < 127 else b[2]
            key = f"{self.item(d1)} ({d1})" if d1 else "-"
            return f"LOCK level {d2} trap {d3} key {key} {kind} {tag}"
        if k not in ACT_KINDS:
            return f"k{k} b2={b[2]} d1={d1} d2={d2} d3={d3} {tag}"
        a = w.acts[b[2] - 1][1:] if 0 < b[2] <= len(w.acts) else str(b[2])
        x = ""
        if a in TEXT and d1:
            x = w.text(d1)[:400]
        elif a in ("ENCOUNTER", "MEET"):
            g = d1 & 0xFF
            x = f"{self.mon(g)} (group {g}, levels {self.e.lv(g)[0]}-{self.e.lv(g)[1]}){f', level {d3}' if a == 'MEET' and d3 else ''}"
        elif a in ITEMS:
            x = self.item(d1)
        elif a in NPC_D1:
            x = "NPC " + w.grp("NPCS", d1)
        elif a == "CLEARNPCENC":
            x = "NPC " + w.grp("NPCS", d2)
        elif a == "PASSWORD":
            x = f"question {w.text(d1)[:200] if d1 else '-'} | answers {w.grp('PASSWORDS', d2)}"
        elif a in ("MULTICHOICE", "COMBOLOCK"):
            x = w.grp("MULTICHOICE", d1)
        elif a == "MINIQUEST":
            x = w.grp("MINIQUEST", d1)
        elif a in ("HOARD", "RNDHOARD", "VENDOR"):
            x = w.grp("HOARDS", d2) + self.hoard(d2)
        elif a in MOVES:
            tx, ty = d1 & 0xFF, d1 >> 8
            x = f"to ({tx},{ty}) {self.c(self.w.area(tx, ty)) if ty < 180 else '?'}"
        elif a in ("CACHECHEK", "CACHEROB", "CACHESWAP", "CHKPTTHIEF"):
            x = "area " + self.c(d1)
        elif a in ("SETGLOBAL", "CHEKGLOBAL"):
            x = w.grp("GLOBALS", d2)
        elif a in ("ADDSKILL",):
            x = w.grp("SKILLS", d2)
        elif a == "MODIFYATT":
            x = ("-" if d1 else "+") + f"{d3}d6 " + w.grp("ATTRIBUTES", d2)
        elif a == "SPELL":
            x = w.grp("SPELLS", d2) + f" power {d3}"
        elif a == "EXESKILCHEK":
            x = f"{w.grp('SKILLS', d1 & 0xFF)} vs {d1 >> 8}"
        elif a == "ATTRIBTEST":
            x = f"{w.grp('ATTRIBUTES', d1 & 0xFF)} vs {d1 >> 8}"
        elif a in PACKED:
            x = "at " + self.xy(d1)
        return f"k{k} {a} d1={d1} d2={d2} d3={d3} {tag}" + (f" :: {x}" if x else "")

    def npcs_of(self, a):
        w = self.w
        for n in range(1, len(self.npcd) // 0x94):
            r = self.npcd[n * 0x94:(n + 1) * 0x94]
            if a in (r[0x58], r[0x59], r[0x5A]):
                yield (f"NPC {n} {w.grp('NPCS', n)}: area {self.c(r[0x58])}, second area {self.c(r[0x59])}, "
                       f"home {self.c(r[0x5A])}")

    def show(self, a):
        w, e, cs, r0 = self.w, self.e, self.cells.get(a, []), a * R
        print(f"\n######## {a} {self.c(a)} (region {self.region_of(a)}), {len(cs)} cells", end="")
        if cs:
            print(f", x {min(c[0] for c in cs)}..{max(c[0] for c in cs)}, y {min(c[1] for c in cs)}..{max(c[1] for c in cs)}",
                  end="")
        print()
        print("  graph neighbours:", ", ".join(self.c(v) for v in self.chk[r0 + 7:r0 + 0xE] if v) or "none")
        cache = struct.unpack_from("<H", self.chk, r0 + 0x10D)[0]
        if cache:
            print("  cache item:", self.item(cache))
        gs = e.groups(a)
        print(f"  random monsters {e.span(gs)}: " + ", ".join(
            f"{e.names[g]} {e.lv(g)[0]}-{e.lv(g)[1]}{' (water)' if e.wet(g) else ''}" for g in sorted(gs, key=e.lv)))
        for line in self.npcs_of(a):
            print("  " + line)
        for x, y in sorted(cs, key=lambda c: (c[1], c[0])):
            s = w.m[CELLS + (y * 180 + x) * 12 + 0xB]
            if s:
                en = w.m[0x279C + (0x100 + s) * 12:0x279C + (0x101 + s) * 12]
                tx, ty = en[3], en[4]
                dst = self.c(w.area(tx, ty)) if tx < 180 and ty < 180 and (tx or ty) else "no destination [?]"
                print(f"  ({x},{y}) SPECIAL {s} flags {en[0]:#x} -> ({tx},{ty}) {dst}")
            for _r, b in w.cell_recs(x, y):
                if b[0] == 5 and b[2] == 18:
                    v = struct.unpack_from("<H", b, 3)[0]
                    print(f"  ({x},{y}) PASSAGE -> ({v & 0xFF},{v >> 8}) {self.c(w.area(v & 0xFF, v >> 8))}")
                    continue
                if b[0] in range(1, 6):
                    # wall objects (kinds 1..4, read as the N/E/S/W walls `[?]`) and floor objects (kind 5): byte +1
                    # the graphic, byte +2 an action run when clicked or stepped on (0 = none), tag +7 what a click
                    # queues; the actions use the same D1..D3 as the kind-9 events (CHEST, DOOR, FOUNTAIN, VENDOR,
                    # SARCOPHAGUS, BUTTONWALL, SIGN ...)
                    if b[2]:
                        side = "NESWF"[b[0] - 1]
                        print(f"  ({x},{y}) OBJECT {side} gfx {b[1]} " + self.desc(bytes([9]) + b[1:]))
                    continue
                print(f"  ({x},{y}) " + self.desc(b))
        # exits into this area from elsewhere (specials and move actions)
        for x, y in w.all_cells():
            src = w.area(x, y)
            if src == a:
                continue
            s = w.m[CELLS + (y * 180 + x) * 12 + 0xB]
            if s:
                en = w.m[0x279C + (0x100 + s) * 12:0x279C + (0x101 + s) * 12]
                if en[3] < 180 and en[4] < 180 and (en[3] or en[4]) and w.area(en[3], en[4]) == a:
                    print(f"  IN from ({x},{y}) {self.c(src)} special {s} -> ({en[3]},{en[4]})")
            for _r, b in w.cell_recs(x, y):
                if b[0] == 5 and b[2] == 18:
                    v = struct.unpack_from("<H", b, 3)[0]
                    if (v >> 8) < 180 and w.area(v & 0xFF, v >> 8) == a:
                        print(f"  IN from ({x},{y}) {self.c(src)} passage -> ({v & 0xFF},{v >> 8})")
                if (b[0] in ACT_KINDS or 0 < b[0] < 6) and 0 < b[2] <= len(w.acts) and w.acts[b[2] - 1][1:] in MOVES:
                    v = struct.unpack_from("<H", b, 3)[0]
                    if (v >> 8) < 180 and w.area(v & 0xFF, v >> 8) == a:
                        print(f"  IN from ({x},{y}) {self.c(src)} {w.acts[b[2] - 1][1:]} -> ({v & 0xFF},{v >> 8})")


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    loot = "--loot" in sys.argv
    args = [a for a in sys.argv[2:] if a != "--loot"]
    reg = Region(Path(sys.argv[1]), loot)
    if args[0] == "list":
        maplist = reg.w.groups["@MAPLIST"]
        for a in range(1, len(reg.chk) // R):
            n = reg.region_of(a)
            print(a, reg.c(a), "|", n, reg.w.master[maplist[0] + n] if 0 < n < maplist[1] else "-")
    elif args[0] == "region":
        n = int(args[1])
        for a in range(1, len(reg.chk) // R):
            if reg.region_of(a) == n:
                reg.show(a)
    elif args[0] == "area":
        for a in args[1:]:
            reg.show(int(a))


if __name__ == "__main__":
    main()
