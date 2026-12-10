# mist.py PID CMD (sudo; scratch copies only) -- s42 Revealer Mist rig
#   list            combatants: slot, monster id (+0x20), side (+0x18 bit 3), group (+0x31), Invisibility
#                   (condition 25: 0xB-byte slot at +0x40 + 0xB*25), Magic (condition 4)
#   invis VAL       party (side 0) Invisibility current = VAL (slot dumped before)
#   force SPELLGRP_FILE [SPELL [TAG]]  every monster in the fight casts SPELL (default 90): their SPELLGRP rows
#                   (found in memory by the decoded table) get SPELL in category 7 at power 7 with cast verb TAG
#                   (@SPELLTAG entry, default 1), their Magic 999, and the action choice 0x5C7EC0 returns 11 (cast
#                   a category-7 spell): `mov eax,11; ret 4` (bytes checked first)
#   force15 SPELLGRP_FILE SPELL... same, but the row gets SPELL... (cycled) in category 13 and the action choice
#                   returns 15 (the reveal-spell action, 0x5BAC70)
#   tbl             the combat object's table at +0x206 (eight 0x26-byte records, and the ninth read by the
#                   unfixed 0x5BAC70), +0x1FE (SPELLGRP pointer)
#   unforce         restores 0x5C7EC0's first 8 bytes
import struct, sys, re
pid = int(sys.argv[1]); cmd = sys.argv[2]
f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)
def wr(a, b): f.seek(a); f.write(b); f.flush()
def u32(a): return struct.unpack('<I', rd(a, 4))[0]
def slots():
    C = u32(0x6C36B8); T = u32(C + 0x4DD); out = []
    for i in range(44):
        r = u32(T + 13 * i)
        if r == 0 or r > 0x7FFF0000: continue
        out.append((i, r))
    return out
def cond(r, n): return struct.unpack('<h', rd(r + 0x40 + 0xB * n, 2))[0]
ORIG = bytes.fromhex('558bec6aff68e2fd')
PATCH = bytes.fromhex('b80b000000c20400')
PATCH15 = bytes.fromhex('b80f000000c20400')
if cmd == 'list':
    for i, r in slots():
        d = rd(r, 0x43C)
        name = d[4:0x14].split(b'\0')[0].decode('latin1', 'replace')
        side = (struct.unpack_from('<I', d, 0x18)[0] >> 3) & 1
        print(i, hex(r), repr(name), 'id', d[0x20], 'side', side, 'grp', d[0x31],
              'INVIS', cond(r, 25), 'slot25', d[0x40 + 0xB * 25:0x40 + 0xB * 26].hex(), 'MAG', cond(r, 4),
              'HP', cond(r, 1), 'order', struct.unpack_from('<I', d, 0x399)[0], 'spell', struct.unpack_from('<I', d, 0x3D9)[0])
elif cmd == 'invis':
    v = int(sys.argv[3])
    for i, r in slots():
        d = rd(r, 0x20)
        if (struct.unpack_from('<I', d, 0x18)[0] >> 3) & 1 == 0:
            wr(r + 0x40 + 0xB * 25, struct.pack('<h', v))
    print('ok')
elif cmd in ('force', 'force15'):
    tbl = open(sys.argv[3], 'rb').read()
    key = tbl[:0x50 * 2]
    base = None
    for line in open(f'/proc/{pid}/maps'):
        a, b = [int(x, 16) for x in line.split()[0].split('-')]
        if 'rw' not in line.split()[1] or b - a > 0x10000000: continue
        try: blob = rd(a, b - a)
        except OSError: continue
        k = blob.find(key)
        if k >= 0 and blob[k:k + len(tbl)] == tbl: base = a + k; break
    print('SPELLGRP at', hex(base) if base else None)
    ids = sorted({rd(r + 0x20, 1)[0] for i, r in slots() if (u32(r + 0x18) >> 3) & 1})
    for mid in ids:
        if cmd == 'force':
            sp = int(sys.argv[4]) if len(sys.argv) > 4 else 90
            tg = int(sys.argv[5]) if len(sys.argv) > 5 else 1
            row = bytes([sp] * 16) + bytes([7] * 16) + bytes([tg] * 16) + bytes([7] * 16) + bytes([7] * 16)
        else:
            sp = [int(x) for x in sys.argv[4:]]
            row = bytes(sp[i % len(sp)] for i in range(16)) + bytes([13] * 16) + bytes([1] * 16) + bytes([7] * 32)
        wr(base + mid * 0x50, row); print('row', mid, 'set')
    for i, r in slots():
        if (u32(r + 0x18) >> 3) & 1: wr(r + 0x40 + 0xB * 4, struct.pack('<h', 999))
    cur = rd(0x5C7EC0, 8)
    patch = PATCH if cmd == 'force' else PATCH15
    if cur == ORIG: wr(0x5C7EC0, patch); print('0x5C7EC0 patched', patch.hex())
    else: print('0x5C7EC0 bytes', cur.hex(), '(not patched)')
elif cmd == 'tbl':
    C = u32(0x6C36B8); T = u32(C + 0x206)
    print('combat', hex(C), '+0x1FE', hex(u32(C + 0x1FE)), '+0x206', hex(T), '0x5BAD81', rd(0x5BAD81, 6).hex())
    for i in range(9): print(i, rd(T + 0x26 * i, 0x26).hex())
elif cmd == 'unforce':
    cur = rd(0x5C7EC0, 8)
    if cur in (PATCH, PATCH15): wr(0x5C7EC0, ORIG); print('restored')
    else: print('bytes', cur.hex())
