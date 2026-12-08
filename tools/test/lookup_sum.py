#!/usr/bin/env python3
"""usage: sudo python3 -I lookup_sum.py PID  -- sha256 of the two text lookup tables the startup routine fills.

Run once the game is at the main menu. The master text lists (object at 0x6C34A8) and the narrative lookup array
(object at 0x6C34AC) are filled by 0x60F0B0; each object holds the table pointer (+0), two words passed to the
name search (+4, +8) and the entry count (+0xC); the table has 4 bytes per entry (two 16-bit numbers). Compares
fast-load on and off (docs/findings/startup.md). Wine maps the exe at 0x400000 (as mem.py assumes)."""
import hashlib
import struct
import sys

pid = int(sys.argv[1])
exe = [l for l in open(f"/proc/{pid}/maps") if l.split()[0].startswith("00400000-")]
if not exe:
    sys.exit("the exe is not mapped at 0x400000")
f = open(f"/proc/{pid}/mem", "rb")


def rd(a, n):
    f.seek(a)
    return f.read(n)


for name, at in (("master", 0x6C34A8), ("narrative", 0x6C34AC)):
    obj = struct.unpack("<I", rd(at, 4))[0]
    table, w4, w8, count = struct.unpack("<IIIi", rd(obj, 16))
    data = rd(table, 4 * count)
    zero = sum(1 for i in range(count) if data[4 * i : 4 * i + 4] == b"\0\0\0\0")
    print(f"{name}: count {count} args {w4:#x} {w8:#x} all-zero entries {zero} "
          f"sha256 {hashlib.sha256(data).hexdigest()[:16]}")
