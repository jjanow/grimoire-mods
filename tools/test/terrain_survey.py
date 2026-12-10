#!/usr/bin/env python3
"""terrain_survey.py GAME_DIR: environment per cell of the shipped map, per area (s45, docs/re/spell-window.md).

Reads GLOBAL.MAP from the data pack (tools/re/rsf.py; prints to stdout only, no game data written). Environment as
0x5199F0 computes it: zone = cell byte +5 (map +0x3FA1 + cell x 12), zone table byte 0 (map +0x279C + zone x 12):
zone 0 -> 0 (no floor), bit 3 -> 2 (water), bit 4 -> 3 (hazard floor), else 1. Counts cells with an area (cell
byte +8), not only the ones a party can reach. Area names from @CHKPOINTS (the @ENCOUNTER name in brackets where it
differs). Run with `python3 -I`.
"""
import collections
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "re"))
import rsf  # noqa: E402

p = rsf.Pack(Path(sys.argv[1]))
strs, groups = p.texts()
G = {strs[a]: strs[a : a + n] for a, n in groups}
names, enc = G["@CHKPOINTS"], G["@ENCOUNTER"]
m = p.entry(p.find("GLOBAL.MAP"))
B, TT = 0x3F9C, 0x279C


def env(z):
    if z == 0:
        return 0
    f = m[TT + z * 12]
    return 2 if f >> 3 & 1 else 3 if f >> 4 & 1 else 1


per = collections.defaultdict(lambda: [0, 0, 0, 0])
for i in range(180 * 180):
    c = m[B + i * 12 : B + i * 12 + 12]
    if c[8]:
        per[c[8]][env(c[5])] += 1
tot = [sum(v[e] for v in per.values()) for e in range(4)]
print("cells with an area", sum(tot), "environment 0..3", tot)
for a in sorted(per):
    v = per[a]
    nm = names[a] if a < len(names) else "?"
    if a < len(enc) and enc[a] != nm:
        nm += f" [{enc[a]}]"
    print(f"{a:3} {nm[:44]:44} n={sum(v):4} env0={v[0]:4} env1={v[1]:4} env2={v[2]:4} env3={v[3]:4}")
