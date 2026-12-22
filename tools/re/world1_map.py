#!/usr/bin/env python3
"""Lane world1 helper: GLOBAL.MAP event records (docs/re/scene-script.md). Prints to stdout only.

usage: world1_map.py GAME word N [N...]      records whose word +3 is one of N (e.g. an item id), with cell and area
       world1_map.py GAME cell X Y           every record on a cell
       world1_map.py GAME area NAME          cells and records in areas whose @CHKPOINTS name contains NAME
       world1_map.py GAME kinds              count of records per (kind, action)
Run with python3 -I.
"""
import struct
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402
from world1_npc import group  # noqa: E402

HEADS, RECS, CELLS = 0x62E5C, 0x72B7C, 0x3FA4


def load(game):
    p = Pack(Path(game))
    m = p.entry(p.find("GLOBAL.MAP"))
    return p, m


def rec(m, i):
    r = m[RECS + i * 12: RECS + i * 12 + 12]
    kind, b1, act = r[0], r[1], r[2]
    w3 = struct.unpack_from("<H", r, 3)[0]
    prev, nxt = struct.unpack_from("<hh", r, 8)
    return dict(i=i, kind=kind, b1=b1, act=act, w3=w3, b5=r[5], b6=r[6], tag=r[7] & 0x7F, once=r[7] >> 7,
                prev=prev, next=nxt)


def cell_recs(m, c):
    i = struct.unpack_from("<h", m, HEADS + c * 2)[0]
    seen = 0
    while 0 < i < 0x3000 and seen < 500:
        r = rec(m, i)
        yield r
        i = r["next"]
        seen += 1


def area_of(m, c):
    return m[CELLS + c * 12]


def fmt(r):
    return (f"k{r['kind']:3} a{r['act']:3} w3={r['w3']:5} b5={r['b5']:3} b6={r['b6']:3} tag={r['tag']:3}"
            f"{' once' if r['once'] else ''} b1={r['b1']}")


def main():
    p, m = load(sys.argv[1])
    areas = group(p, "CHKPOINTS")
    an = lambda a: areas[a] if 0 < a < len(areas) else str(a)  # noqa: E731
    cmd = sys.argv[2]
    if cmd == "word":
        want = {int(x) for x in sys.argv[3:]}
        for c in range(180 * 180):
            for r in cell_recs(m, c):
                if r["w3"] in want:
                    print(f"({c % 180},{c // 180}) {an(area_of(m, c))}: {fmt(r)}")
    elif cmd == "cell":
        c = int(sys.argv[4]) * 180 + int(sys.argv[3])
        print(an(area_of(m, c)))
        for r in cell_recs(m, c):
            print(" ", fmt(r))
    elif cmd == "area":
        w = sys.argv[3].lower()
        for c in range(180 * 180):
            a = area_of(m, c)
            if w in an(a).lower():
                rs = list(cell_recs(m, c))
                if rs:
                    print(f"({c % 180},{c // 180}) {an(a)}")
                    for r in rs:
                        print("   ", fmt(r))
    elif cmd == "kinds":
        cnt = Counter()
        for c in range(180 * 180):
            for r in cell_recs(m, c):
                cnt[(r["kind"], r["act"] if r["kind"] == 9 else -1)] += 1
        for k, v in sorted(cnt.items()):
            print(k, v)


if __name__ == "__main__":
    main()
