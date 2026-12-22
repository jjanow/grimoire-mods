#!/usr/bin/env python3
"""Lane world1 helper: NPC table and script dump. Prints to stdout / writes to a scratch dir only.

usage: world1_npc.py GAME table            NPCDAT.DBS: n, name, flags, join bit, FEL needed, DEV, FEL, area, home
       world1_npc.py GAME scripts OUTDIR   write every NPCnn.CS (decoded) into OUTDIR (scratch, never the repo)
Run with python3 -I. See docs/re/npcs.md for the fields.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402


def group(p, name):
    s, g = p.texts()
    a, c = next((a, c) for a, c in g if s[a] == "@" + name)
    return s[a:a + c]


def main():
    p = Pack(Path(sys.argv[1]))
    cmd = sys.argv[2]
    if cmd == "table":
        names, areas = group(p, "NPCS"), group(p, "CHKPOINTS")
        d = p.entry(p.find("NPCDAT.DBS"))

        def an(i):
            return areas[i] if 0 < i < len(areas) else str(i)

        for n in range(1, len(d) // 0x94):
            r = d[n * 0x94:(n + 1) * 0x94]
            fl = struct.unpack_from("<I", r, 1)[0]
            nm = names[n] if n < len(names) else "?"
            print(f"{n:2} {nm[:22]:22} grp{r[0]:3} fl={fl:08x} join={fl >> 1 & 1} dorm={fl >> 7 & 1} "
                  f"wake={fl >> 8 & 1} back={fl >> 26 & 1} FELreq={r[6]} DEV={r[0x11]} FEL={r[0x1C]} por={r[5]} "
                  f"area={an(r[0x58])} home={an(r[0x5A])} per={struct.unpack_from('<H', r, 0x5E)[0]}")
    elif cmd == "scripts":
        out = Path(sys.argv[3])
        out.mkdir(parents=True, exist_ok=True)
        for i in range(len(p.ents)):
            nm = p.name(i)
            if nm.endswith(".CS"):
                (out / nm).write_bytes(p.entry(i))


if __name__ == "__main__":
    main()
