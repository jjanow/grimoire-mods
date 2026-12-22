#!/usr/bin/env python3
"""Random-encounter monsters and their levels per area (wiki follow-up lane, s68).

usage: followup_enc.py GAME_DIR region NAME...   per area of a wiki region page (names below), with monsters
       followup_enc.py GAME_DIR summary          one line per region: overall level range
       followup_enc.py GAME_DIR area N...        areas by @CHKPOINTS number

Chain (docs/re/wiki-checks-followup.md): cell byte +7 = zone; a new game maps zone z to encounter table z
(0x58CE90 loop); table t = RANDENC.DBS record t (16 bytes: groups +0..+7, d100 thresholds +8..+15, day/night
halves; 0x587D30); a group is a MONSTERS.DBS record (0xAA bytes), its level range the (min, max) shorts at
+0x2A/+0x2C (pair k = 9 of docs/re/npcs.md). Placed fights (actions 2 ENCOUNTER and 61) are listed apart.
Prints only names and numbers.
"""
import struct
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from world2_map import CELLS, World  # noqa: E402

# @CHKPOINTS area numbers per wiki region page (wiki/content/regions/*.md sections)
REGIONS = {
    "crowl": [6, 181, 9, 10, 172, 11, 8, 142, 178, 7, 179, 143, 12, 157],
    "briarpatch": [1, 5, 188, 2, 3],
    "midknight": [19, 4, 14, 15, 16, 25, 13, 17, 20, 18],
    "eerie-wastes": [176],
    "samhain": [21, 23, 130, 22, 139, 140, 138, 159, 24, 153, 128, 26, 141],
    "fertile-crescent": [27, 28, 129, 29, 31, 30, 124, 177, 180, 147],
    "waterport": [38, 185, 39, 42, 182, 183, 184, 41, 43],
    "lochs": [40, 48, 49, 44, 46, 47, 50, 45],
    "harradan": [125, 187, 127],
    "kublai-axis": [61, 65, 62, 155, 156, 135, 174, 68, 171, 69, 98],
    "royal-aviary": [146, 66, 137, 67, 63, 170, 64, 148, 149, 150, 151],
    "nerukzan": [81, 126, 34, 35, 37, 36],
    "nerukruel": [82, 83, 85, 86, 173, 84, 87],
    "gideon": [88, 154, 123, 186, 89, 90, 91, 92, 94, 131, 93, 95],
    "bahomet": [52, 51, 105, 106, 107, 108, 57, 58, 59, 60],
    "skull-wilderness": [70, 32, 33],
    "skulheim": [71, 72, 74, 132, 133, 134, 73, 75, 76, 77, 78, 79, 80],
    "raven-wildes": [103, 104, 53, 54, 55, 56],
    "moravia": [163, 162, 164, 165, 166, 167, 168, 169],
    "blackspike": [99, 136, 101, 100, 96, 97, 102, 114, 115, 175],
    "oblivion": [189, 113],
    "astral-plane": [111],
}


class Enc:
    def __init__(self, game: Path):
        self.w = w = World(game)
        self.mon = w.p.entry(w.p.find("MONSTERS.DBS"))
        self.enc = w.p.entry(w.p.find("RANDENC.DBS"))
        a, n = w.groups["@MONSTERS"]
        self.names = [w.master[a + i].split(",")[0] for i in range(n)]
        self.zones, self.placed = defaultdict(set), defaultdict(set)
        for x, y in w.all_cells():
            c = CELLS + (y * 180 + x) * 12
            area = w.m[c + 8]
            self.zones[area].add(w.m[c + 7])
            for _r, b in w.cell_recs(x, y):
                if b[0] in (9, 11, 13, 16, 17, 20, 23) and b[2] in (2, 61):
                    self.placed[area].add(b[3])

    def lv(self, g):
        return struct.unpack_from("<hh", self.mon, g * 0xAA + 0x2A)

    def groups(self, area, water=True):
        """Groups the d100 roll can reach: slot i wins when roll <= its threshold and above every later one's."""
        out = set()
        for z in self.zones[area]:
            if not z:
                continue
            rec = self.enc[z * 16 : z * 16 + 16]
            for half in (0, 4):
                thr = rec[8 + half : 12 + half]
                for i in range(4):
                    g = rec[half + i]
                    later = max(thr[i + 1 :], default=0)
                    if g and min(thr[i], 100) > later and (water or not self.wet(g)):
                        out.add(g)
        return out

    def wet(self, g):
        return bool(struct.unpack_from("<I", self.mon, g * 0xAA + 0x98)[0] & 0x40)

    def span(self, gs):
        if not gs:
            return "none"
        return f"{min(self.lv(g)[0] for g in gs)}..{max(self.lv(g)[1] for g in gs)}"

    def show(self, area):
        gs = self.groups(area)
        print(f"{area} {self.w.grp('CHKPOINTS', area)}: random {self.span(gs)}")
        for g in sorted(gs, key=self.lv):
            print(f"   {self.names[g]} {self.lv(g)[0]}..{self.lv(g)[1]}{' (water)' if self.wet(g) else ''}")
        for g in sorted(self.placed[area]):
            print(f"   placed {self.names[g]} {self.lv(g)[0]}..{self.lv(g)[1]}")


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    e = Enc(Path(sys.argv[1]))
    cmd, args = sys.argv[2], sys.argv[3:]
    if cmd == "summary":
        for name, areas in REGIONS.items():
            gs = set().union(*(e.groups(a) for a in areas))
            print(f"{name}: random {e.span(gs)}")
    elif cmd == "region":
        for name in args:
            for a in REGIONS[name]:
                e.show(a)
    elif cmd == "area":
        for a in args:
            e.show(int(a))


if __name__ == "__main__":
    main()
