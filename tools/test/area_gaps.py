#!/usr/bin/env python3
"""area_gaps.py GAME_DIR: the steps onto cells of area 0 in the shipped map (s44, docs/re/crashes.md).

Reads GLOBAL.MAP from the data pack (tools/re/rsf.py; prints to stdout only, no game data written). Layout: cells
of 12 bytes from map +0x3F9C (+0..+3 N, E, S, W walls, +5 type, +8 area, +0xB special); type table 12 bytes
from +0x279C (byte 0 bit 1 = a blocking wall; specials are entries 0x100 + n, bits 2..4 = teleport kinds).
Lists, from every cell with an area and a floor that is not a teleport, each side the party can pass (both
walls checked as 0x519700 does; a blocking object in the own cell, which stops only a step ahead, is noted) onto a cell of area 0; then the map events (kind 9, action 25: set cell byte
+5 - 1 of cell (+3, +4) to +6, read from the records) that open a wall onto such a cell. Run with `python3 -I`.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "re"))
import rsf  # noqa: E402
from world2_map import rebuilt  # noqa: E402

p = rsf.Pack(Path(sys.argv[1]))
m = rebuilt(p.entry(p.find("GLOBAL.MAP")))
B, TT, HEAD, REC = 0x3F9C, 0x279C, 0x62E5C, 0x72B7C
D = [(0, -1), (1, 0), (0, 1), (-1, 0)]


def cell(x, y):
    o = B + (y * 180 + x) * 12
    return m[o : o + 12]


def flags(i):
    return m[TT + i * 12]


def blocks(w):
    return w != 0 and flags(w) >> 1 & 1


def teleport(s):
    return s != 0 and flags(s + 0x100) & 0x1C


def passable(x, y, d):
    X, Y = x + D[d][0], y + D[d][1]
    if not (0 <= X < 180 and 0 <= Y < 180):
        return False
    return not blocks(cell(x, y)[d]) and not blocks(cell(X, Y)[(d + 2) % 4])


for y in range(180):
    for x in range(180):
        c = cell(x, y)
        if c[8] == 0 or c[5] == 0 or teleport(c[11]):
            continue
        for d in range(4):
            X, Y = x + D[d][0], y + D[d][1]
            if 0 <= X < 180 and 0 <= Y < 180 and cell(X, Y)[8] == 0 and passable(x, y, d):
                print(f"step ({x}, {y}) area {c[8]} {'NESW'[d]} -> ({X}, {Y}) type {cell(X, Y)[5]}"
                      + (" (object blocks a step ahead)" if blocks(c[4]) else ""))
for y in range(180):
    for x in range(180):
        i = struct.unpack_from("<h", m, HEAD + (y * 180 + x) * 2)[0]
        n = 0
        while i > 0 and n < 64:
            r = m[REC + i * 12 : REC + i * 12 + 12]
            tx, ty, off, val = r[3], r[4], r[5], r[6]
            if r[0] == 9 and r[2] == 25 and 1 <= off <= 4 and tx < 180 and ty < 180 and not blocks(val):
                d = off - 1
                X, Y = tx + D[d][0], ty + D[d][1]
                if 0 <= X < 180 and 0 <= Y < 180 and cell(X, Y)[8] == 0:
                    print(f"event ({x}, {y}) record {i} opens ({tx}, {ty}) {'NESW'[d]} -> ({X}, {Y})")
            i = struct.unpack_from("<h", r, 10)[0]
            n += 1
