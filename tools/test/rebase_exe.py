#!/usr/bin/env python3
"""rebase_exe.py EXE BASE -- rebase a scratch copy of Grimoire.exe to BASE (hex), in place (issue 4, 3.12.1).

Wine always loads the exe at its preferred base 0x400000; Windows may move it (address randomisation, a
player's log: "exe loaded at 0x6e0000"). A copy rebased like a linker would (ImageBase and every relocated
field moved by the same amount) loads at BASE under Wine, so the rig sees what such a player sees. The build
check takes it back to 0x400000 before hashing (crates/runtime/src/build.rs `rebased_copy`), so mods still load.
Idempotent: the copy is moved from whatever base it has. BASE 400000 restores the original bytes.
Only for the rig's copy under GRIM_TEST_DIR (rigstart.sh does it when GRIM_REBASE is set); never the install.
"""
import struct
import sys


def u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def sections(f):
    pe = u32(f, 0x3C)
    n, opt_size = u16(f, pe + 6), u16(f, pe + 20)
    s = pe + 24 + opt_size
    for i in range(n):
        o = s + 40 * i
        yield u32(f, o + 12), u32(f, o + 16), u32(f, o + 20)  # rva, raw size, raw offset


def offset(f, rva):
    pe = u32(f, 0x3C)
    if rva < u32(f, pe + 24 + 60):
        return rva
    for va, size, raw in sections(f):
        if va <= rva < va + size:
            return raw + rva - va
    raise ValueError(f"rva {rva:#x} not in the file")


def main():
    path, base = sys.argv[1], int(sys.argv[2], 16)
    f = bytearray(open(path, "rb").read())
    pe = u32(f, 0x3C)
    opt = pe + 24
    if f[:2] != b"MZ" or f[pe:pe + 4] != b"PE\0\0" or u16(f, opt) != 0x10B:
        sys.exit("not a PE32 file")
    old = u32(f, opt + 28)
    delta = (base - old) & 0xFFFFFFFF
    rva, size = u32(f, opt + 96 + 5 * 8), u32(f, opt + 96 + 5 * 8 + 4)
    o, end, n = offset(f, rva), offset(f, rva) + size, 0
    while o + 8 <= end:
        page, blen = u32(f, o), u32(f, o + 4)
        if blen < 8:
            break
        for e in range(o + 8, o + blen, 2):
            v = u16(f, e)
            if v >> 12 == 3:
                fo = offset(f, page + (v & 0xFFF))
                struct.pack_into("<I", f, fo, (u32(f, fo) + delta) & 0xFFFFFFFF)
                n += 1
            elif v >> 12 != 0:
                sys.exit(f"relocation type {v >> 12} not handled")
        o += blen
    struct.pack_into("<I", f, opt + 28, base)
    open(path, "wb").write(f)
    print(f"{path}: base {old:#x} -> {base:#x}, {n} fields moved")


if __name__ == "__main__":
    main()
