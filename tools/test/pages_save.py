#!/usr/bin/env python3
"""Inventory pages in a save file (PLAN 2.94; docs/re/inventory-pages.md).

The save's container list sits at file 0x20EE5 (dword count, then 8-byte item records: word id, byte charges,
byte quantity, dword flags; the container kind in flags bits 26..31). The character mod keeps the inventory pages
there as records with flags bits 28..31 set (kinds 60..63). The header holds the byte sum of everything after it (+0x52) and the file length (+0x56).

  pages_save.py list SAVE              the container list and the party's 100 slots in use
  pages_save.py plant SAVE ID [KIND]   adds a record (default kind 63: a page record, bits 28..31 set) at the end
  pages_save.py check SAVE             checks the sum and the length
Writes only the file named (a scratch copy's save, never the real install's).
"""
import struct
import sys

HEADER = 0x4063
SUM_AT, LEN_AT = 0x52, 0x56
SLOTS_AT = HEADER + 0x48F0
LIST_AT = 0x20EE5


def fix(b):
    struct.pack_into("<I", b, SUM_AT, sum(b[HEADER:]) & 0xFFFFFFFF)
    struct.pack_into("<I", b, LEN_AT, len(b))


def records(b):
    n = struct.unpack_from("<I", b, LIST_AT)[0]
    return [struct.unpack_from("<HBBI", b, LIST_AT + 4 + 8 * i) for i in range(n)]


def main():
    cmd, path = sys.argv[1], sys.argv[2]
    b = bytearray(open(path, "rb").read())
    if cmd == "check":
        s, ln = struct.unpack_from("<II", b, SUM_AT)
        ok = s == sum(b[HEADER:]) & 0xFFFFFFFF and ln == len(b)
        print(f"sum {s:#x} length {ln} file {len(b)}: {'ok' if ok else 'BAD'}")
    elif cmd == "list":
        used = sum(1 for i in range(100) if struct.unpack_from("<H", b, SLOTS_AT + 8 * i)[0])
        rs = records(b)
        print(f"slots used {used}; list {len(rs)} records")
        for i, (id_, ch, q, fl) in enumerate(rs):
            print(f"  {i}: id {id_} charges {ch} qty {q} flags {fl:#010x} kind {fl >> 26}{' (page)' if fl >> 28 == 15 else ''}")
    elif cmd == "plant":
        id_ = int(sys.argv[3])
        kind = int(sys.argv[4]) if len(sys.argv) > 4 else 63
        n = struct.unpack_from("<I", b, LIST_AT)[0]
        at = LIST_AT + 4 + 8 * n
        b[at:at] = struct.pack("<HBBI", id_, 1, 1, (1 << 25) | (kind << 26))
        struct.pack_into("<I", b, LIST_AT, n + 1)
        fix(b)
        open(path, "wb").write(b)
        print(f"planted id {id_} kind {kind} as record {n}")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
