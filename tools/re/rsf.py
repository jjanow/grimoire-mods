#!/usr/bin/env python3
"""Read Grimoire's data pack BUNDLE-Z.RSF (format: docs/re/data-pack.md). Prints to stdout only.

usage: rsf.py GAME_DIR types            resource types and their first entry
       rsf.py GAME_DIR entries [TYPE]   entries (name, size, flags), optionally of one type
       rsf.py GAME_DIR groups           MASTER.TXT groups (@NAME, first string, count)
       rsf.py GAME_DIR group NAME       the strings of one MASTER.TXT group (e.g. CHEATS, ITEMS)
       rsf.py GAME_DIR items [WORD]     item definitions: id, name, flag words (optionally names containing WORD)

The XOR keys are read from Grimoire.exe (pointer table at 0x6B5620), so the game folder must hold both files.
Run with `python3 -I`. What it prints is game data: don't commit or publish it in bulk.
"""
import struct
import sys
from pathlib import Path

KEY_TABLE = 0x6B5620
ITEM_RECORD = 0x72


def exe_keys(exe: bytes) -> list[bytes]:
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    nsec = struct.unpack_from("<H", exe, pe + 6)[0]
    opt = struct.unpack_from("<H", exe, pe + 20)[0]
    secs = []
    for i in range(nsec):
        o = pe + 24 + opt + i * 40
        vsize, va, _rsize, raw = struct.unpack_from("<IIII", exe, o + 8)
        secs.append((va + 0x400000, vsize, raw))

    def off(v: int) -> int:
        for va, vs, raw in secs:
            if va <= v < va + vs:
                return v - va + raw
        raise ValueError(hex(v))

    keys = []
    for i in range(4):
        p = struct.unpack_from("<I", exe, off(KEY_TABLE + 4 * i))[0]
        o = off(p)
        keys.append(exe[o : exe.index(b"\0", o)])
    return keys


class Pack:
    def __init__(self, game: Path):
        self.keys = exe_keys((game / "Grimoire.exe").read_bytes())
        self.f = open(game / "BUNDLE-Z.RSF", "rb")
        hdr = self.f.read(0xB4)
        nt, ne = struct.unpack_from("<hh", hdr, 0xA6)
        self.types = [self.f.read(8) for _ in range(nt)]
        self.ents = [self.f.read(0x1A) for _ in range(ne)]

    def type_list(self):
        for i, t in enumerate(self.types):
            yield i, t[:6].split(b"\0")[0].decode("latin1"), struct.unpack_from("<h", t, 6)[0]

    def name(self, i: int) -> str:
        return self.ents[i][:13].split(b"\0")[0].decode("latin1")

    def entry(self, i: int) -> bytes:
        e = self.ents[i]
        flags = e[0xD]
        size, offs = struct.unpack_from("<II", e, 0xE)
        self.f.seek(offs)
        d = bytearray(self.f.read(size))
        if flags & 0x10:  # sectioned: a table of (length, offset) pieces, each XORed on its own
            n = struct.unpack_from("<i", d, 2)[0]
            m = struct.unpack_from("<h", d, 6)[0]
            base = 8 + n * 6 + m * 8
            for j in range(n):
                ln, o = struct.unpack_from("<hi", d, 8 + j * 6)
                k = self.keys[ln % 4]
                for x in range(ln):
                    d[base + o + x] ^= k[x % len(k)]
        else:
            k = self.keys[size % 4]
            for x in range(size):
                d[x] ^= k[x % len(k)]
        return bytes(d)

    def find(self, name: str) -> int:
        for i in range(len(self.ents)):
            if self.name(i) == name:
                return i
        raise KeyError(name)

    def texts(self, name: str = "MASTER.TXT"):
        d = self.entry(self.find(name))
        n = struct.unpack_from("<i", d, 2)[0]
        m = struct.unpack_from("<h", d, 6)[0]
        base = 8 + n * 6 + m * 8
        strs = []
        for j in range(n):
            ln, o = struct.unpack_from("<hi", d, 8 + j * 6)
            strs.append(d[base + o : base + o + ln].decode("latin1"))
        groups = [struct.unpack_from("<ii", d, 8 + n * 6 + g * 8) for g in range(m)]
        return strs, groups


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    p = Pack(Path(sys.argv[1]))
    cmd = sys.argv[2]
    if cmd == "types":
        for i, n, first in p.type_list():
            print(i, n, first)
    elif cmd == "entries":
        want = sys.argv[3] if len(sys.argv) > 3 else None
        tl = list(p.type_list())
        for k, (_i, n, first) in enumerate(tl):
            end = tl[k + 1][2] if k + 1 < len(tl) else len(p.ents)
            if want and n != want:
                continue
            for i in range(first, end):
                e = p.ents[i]
                print(i, n, p.name(i), struct.unpack_from("<I", e, 0xE)[0], "flags", e[0xD])
    elif cmd in ("groups", "group"):
        s, g = p.texts()
        for start, count in g:
            if cmd == "groups":
                print(start, count, s[start])
            elif s[start] == "@" + sys.argv[3]:
                for j in range(start + 1, start + count):
                    print(j - start, s[j])
    elif cmd == "items":
        word = sys.argv[3].lower() if len(sys.argv) > 3 else ""
        s, g = p.texts()
        start = next(a for a, _c in g if s[a] == "@ITEMS")
        d = p.entry(p.find("RPGITEMS.DBS"))
        for i in range(1, len(d) // ITEM_RECORD):
            r = d[i * ITEM_RECORD : (i + 1) * ITEM_RECORD]
            nm = s[start + i]
            if word and word not in nm.lower():
                continue
            w0, w20 = struct.unpack_from("<H", r, 0)[0], struct.unpack_from("<H", r, 0x20)[0]
            print(f"{i} {nm!r} w0={w0:04x} w20={w20:04x} charges {r[0x65]}..{r[0x66]} recharge {struct.unpack_from('<h', r, 0x68)[0]}")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
