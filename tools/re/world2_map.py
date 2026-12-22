"""Walk GLOBAL.MAP's event records (prints to stdout only).

Layout: docs/re/scene-script.md and docs/re/crashes.md (cells of 12 bytes at +0x3F9C, area byte +8; per-cell head
words at +0x62E5C; 0x3000 records of 12 bytes at +0x72B7C). Cells are read as the game rebuilds them on a load. Action names: LOGFLAGS.TXT order (action n = n-th @).

usage: world2_map.py GAME_DIR ev [ACTION|NAME ...]   records of kind 9 with those actions (all if none)
       world2_map.py GAME_DIR cell X Y              every record on one cell
       world2_map.py GAME_DIR tag X Y TAG           kind-9 records with that tag on a cell (an event chain step)
       world2_map.py GAME_DIR area NAME             cells (bounding box) and event count of areas whose name has NAME
       world2_map.py GAME_DIR links NAME            moves and specials that leave or reach areas with NAME
       world2_map.py GAME_DIR text ID               a GAMETEXT text by id
       world2_map.py GAME_DIR grep WORD             GAMETEXT ids whose text contains WORD
Run with `python3 -I`.
"""
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402

CELLS, HEADS, RECS = 0x3F9C, 0x62E5C, 0x72B7C
# record kinds whose byte +2 is a scene-script action (9 the ordinary events; 11, 13, 16, 17, 20, 23 seen with the
# same action encoding, e.g. 11 = TEXTMSG + LOADITEM pairs; which trigger runs each kind is not traced [?])
ACT_KINDS = {9, 11, 13, 16, 17, 20, 23}


def rebuilt(m: bytes) -> bytes:
    """The map after the game's 0x5701B0: heads and cell bytes +0..+7 made again from the records of kinds 1..8."""
    o = bytearray(m)
    o[HEADS:HEADS + 180 * 180 * 2] = bytes(180 * 180 * 2)
    for i in range(1, 0x3000):
        r = RECS + i * 12
        prev = struct.unpack_from("<h", m, r + 8)[0]
        if not m[r + 7] & 0x7F or prev >= 0:
            continue
        cell, n = -prev, i
        struct.pack_into("<h", o, HEADS + cell * 2, i)
        for _ in range(0x3000):
            r = RECS + n * 12
            if 1 <= m[r] <= 8:
                o[CELLS + cell * 12 + m[r] - 1] = m[r + 1]
            n = struct.unpack_from("<h", m, r + 10)[0]
            if n <= 0:
                break
    return bytes(o)


class World:
    def __init__(self, game: Path):
        self.p = Pack(game)
        self.m = rebuilt(self.p.entry(self.p.find("GLOBAL.MAP")))
        s, g = self.p.texts("MASTER.TXT")
        self.master = s
        self.groups = {s[a]: (a, n) for a, n in g}
        lf, _ = self.p.texts("LOGFLAGS.TXT")
        self.acts = [x.split()[0] for x in lf if x.startswith("@")]
        gt, _ = self.p.texts("GAMETEXT.TXT")
        self.gt = {}
        cur = None
        for line in gt:
            mm = re.match(r"@0*(\d+)$", line.strip())
            if mm:
                cur = int(mm.group(1))
                self.gt[cur] = []
            elif cur is not None:
                self.gt[cur].append(line.strip())

    def grp(self, name, i):
        a, n = self.groups["@" + name]
        return self.master[a + i] if 0 <= i < n else f"?{i}"

    def area(self, x, y):
        return self.m[CELLS + (y * 180 + x) * 12 + 8]

    def rec(self, r):
        return self.m[RECS + r * 12 : RECS + r * 12 + 12]

    def cell_recs(self, x, y):
        r = struct.unpack_from("<h", self.m, HEADS + (y * 180 + x) * 2)[0]
        seen = 0
        while r > 0 and seen < 500:
            yield r, self.rec(r)
            r = struct.unpack_from("<h", self.rec(r), 10)[0]
            seen += 1

    def all_cells(self):
        for y in range(180):
            for x in range(180):
                yield x, y

    def fmt(self, x, y, r, b):
        kind, act = b[0], b[2]
        w3 = struct.unpack_from("<H", b, 3)[0]
        name = self.acts[act - 1][1:] if kind in ACT_KINDS and 0 < act <= len(self.acts) else str(act)
        a = self.area(x, y)
        return (f"({x},{y}) {self.grp('CHKPOINTS', a)[:22]:22} r{r} k{kind} {name} d1={w3} "
                f"d2={b[5]} d3={b[6]} tag={b[7] & 0x7F}{'*' if b[7] & 0x80 else ''}")

    def text(self, i):
        return " ".join(self.gt.get(i, ["?"]))


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    w = World(Path(sys.argv[1]))
    cmd, args = sys.argv[2], sys.argv[3:]
    if cmd == "ev":
        want = {int(a) if a.isdigit() else w.acts.index("@" + a.upper()) + 1 for a in args}
        for x, y in w.all_cells():
            for r, b in w.cell_recs(x, y):
                if b[0] in ACT_KINDS and (not want or b[2] in want):
                    print(w.fmt(x, y, r, b))
    elif cmd == "cell":
        x, y = int(args[0]), int(args[1])
        for r, b in w.cell_recs(x, y):
            print(w.fmt(x, y, r, b))
    elif cmd == "tag":
        x, y, t = (int(a) for a in args[:3])
        for r, b in w.cell_recs(x, y):
            if b[0] in ACT_KINDS and b[7] & 0x7F == t:
                print(w.fmt(x, y, r, b))
    elif cmd == "area":
        pat = args[0].lower()
        a0, n = w.groups["@CHKPOINTS"]
        for i in range(n):
            if pat in w.master[a0 + i].lower():
                cs = [(x, y) for x, y in w.all_cells() if w.area(x, y) == i]
                if cs:
                    xs, ys = [c[0] for c in cs], [c[1] for c in cs]
                    ev = sum(1 for x, y in cs for _ in w.cell_recs(x, y))
                    print(i, w.master[a0 + i], len(cs), "cells x", min(xs), max(xs), "y", min(ys), max(ys), "records", ev)
                else:
                    print(i, w.master[a0 + i], "no cells")
    elif cmd == "links":
        # MOVEXY-type records whose source or target area name contains NAME (byte pack: x low byte, y high byte)
        pat = args[0].lower()
        moves = {"@MOVEXY", "@MOVESCENE", "@ASCENT", "@DESCENT", "@ASCENDSCENE", "@DESCENDSCENE", "@ID2IDXY"}
        for x, y in w.all_cells():
            for r, b in w.cell_recs(x, y):
                if b[0] not in ACT_KINDS or not 0 < b[2] <= len(w.acts) or w.acts[b[2] - 1] not in moves:
                    continue
                v = struct.unpack_from("<H", b, 3)[0]
                tx, ty = v & 0xFF, v >> 8
                src, dst = w.grp("CHKPOINTS", w.area(x, y)), w.grp("CHKPOINTS", w.area(tx, ty)) if ty < 180 else "?"
                if pat in src.lower() or pat in dst.lower():
                    print(w.fmt(x, y, r, b), "->", (tx, ty), dst)
        # cell specials (cell +0xB; entry 0x100 + special of the 12-byte table at +0x279C: flags +0, dest x +3, y +4)
        for x, y in w.all_cells():
            s = w.m[CELLS + (y * 180 + x) * 12 + 0xB]
            if not s:
                continue
            e = w.m[0x279C + (0x100 + s) * 12 : 0x279C + (0x101 + s) * 12]
            tx, ty = e[3], e[4]
            src = w.grp("CHKPOINTS", w.area(x, y))
            dst = w.grp("CHKPOINTS", w.area(tx, ty)) if tx < 180 and ty < 180 else "?"
            if pat in src.lower() or pat in dst.lower():
                print(f"({x},{y}) {src[:22]:22} special {s} flags {e[0]:#x} -> {(tx, ty)} {dst}")
    elif cmd == "text":
        print(w.text(int(args[0])))
    elif cmd == "grep":
        pat = args[0].lower()
        for i, t in w.gt.items():
            if pat in " ".join(t).lower():
                print(i, " ".join(t)[:160])


if __name__ == "__main__":
    main()
