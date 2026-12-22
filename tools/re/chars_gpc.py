#!/usr/bin/env python3
"""Print GPC.DBS race, class, skill and XP tables (layout: docs/re/wiki-checks-chars.md).

usage: chars_gpc.py GAME_DIR races|classes|skills|xp|raw
Run with `python3 -I` from the repo root. Prints to stdout only; never commit its output in bulk.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402

RACE, CLS, CLS_BASE, SKL, SKL_BASE, XP_BASE = 0x5F, 0xDB, 0x5F0, 0x78, 0x13A0, 0x2B88
ATTR = "INT WIS WIL STR CON SPE AGI FEL DEV MET DES".split()


def group(p, name):
    s, g = p.texts()
    for a, c in g:
        if s[a] == "@" + name:
            return s[a : a + c]
    raise KeyError(name)


def main():
    p = Pack(Path(sys.argv[1]))
    d = p.entry(p.find("GPC.DBS"))
    races, classes = group(p, "RACES"), group(p, "MONSTYPE")
    res, skills, locs = group(p, "RESISTANCES"), group(p, "SKILLS"), group(p, "HITLOCS")
    cmd = sys.argv[2]
    sh = lambda o: struct.unpack_from("<h", d, o)[0]  # noqa: E731
    if cmd == "races":
        for r in range(1, 15):
            b = r * RACE
            print(f"{races[r]}: NAC {sh(b)} base " + " ".join(f"{ATTR[i]}{d[b + 2 + i]}" for i in range(10)))
            print("  res " + " ".join(f"{res[i + 1]}={sh(b + 0xC + 2 * i)}" for i in range(16)))
            print("  hit " + " ".join(f"{locs[d[b + 0x2C + i]] if d[b + 0x2C + i] < len(locs) else d[b + 0x2C + i]}:{d[b + 0x34 + i]}" for i in range(1, 8)))
            print("  class% " + " ".join(f"{classes[c][:5]}{sh(b + 0x3C + 2 * c):+d}" for c in range(1, 16) if sh(b + 0x3C + 2 * c)))
            print(f"  +0x3C {sh(b + 0x3C)}  limit type {res[d[b + 0x5C]] if 0 < d[b + 0x5C] < 17 else d[b + 0x5C]} = {sh(b + 0x5D)}")
    elif cmd == "classes":
        for c in range(1, 16):
            b = CLS_BASE + c * CLS
            mins = " ".join(f"{ATTR[i]}{d[b + 0x75 + i]}" for i in range(10) if d[b + 0x75 + i])
            chg = sh(b + 0xD9)
            to = [classes[k + 1][:5] for k in range(15) if chg & (1 << k)]
            print(f"{classes[c]}: min {mins} | HP {d[b + 0x7F]}d{d[b + 0x80]} BAC {sh(b + 0x81)} t {d[b + 0x83]}/{d[b + 0x84]}/{d[b + 0x85]}"
                  f" book {d[b + 0x87]:#x} picks {d[b + 0x88]} cast {skills[d[b + 0x89]] if d[b + 0x89] else '-'} first {d[b + 0x8A]}")
            print(f"  change to: {', '.join(to) or '-'}")
    elif cmd == "skills":
        for n in range(1, 50):
            b = SKL_BASE + n * SKL
            unl = [f"{classes[c][:5]}{d[b + 8 + c]}" for c in range(1, 16) if d[b + 8 + c]]
            thr = [f"{classes[c][:5]}{d[b + 0x18 + c]}" for c in range(1, 16) if d[b + 0x18 + c]]
            print(f"{n} {skills[n]} cat{d[b + 7]}: unlock {' '.join(unl) or '-'} | train {' '.join(thr) or '-'}")
    elif cmd == "xp":
        for c in range(1, 16):
            print(classes[c], [struct.unpack_from("<i", d, XP_BASE + c * 0x20 + 4 * i)[0] for i in range(8)])
    elif cmd == "creatable":
        # smallest bonus roll (6d8 or 8d6, at most 48) that opens each class at creation (0x4EC850, 0x550D10, 0x550940)
        for sex in ("male", "female"):
            print("==", sex)
            for r in range(1, 15):
                b = r * RACE
                a = [d[b + 2 + i] for i in range(10)]
                if sex == "female":  # 0x4EB892: STR -25 %, FEL +20 % (clamped 10..100)
                    a[3] = max(10, min(100, a[3] - a[3] * 25 // 100))
                    a[7] = max(10, min(100, a[7] + a[7] * 20 // 100))
                row = []
                for c in range(1, 16):
                    need = sum(max(0, d[CLS_BASE + c * CLS + 0x75 + i] - a[i]) for i in range(10))
                    pct = sh(b + 0x3C + 2 * c)
                    roll = next((x for x in range(0, 49) if x + int(x * pct / 100) >= need), None)
                    row.append(f"{classes[c][:5]}:{roll if roll is not None else '-'}")
                print(races[r], " ".join(row))
    elif cmd == "raw":
        o, n = int(sys.argv[3], 16), int(sys.argv[4], 16)
        print(d[o : o + n].hex(" "))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
