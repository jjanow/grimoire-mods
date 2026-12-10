# mon.py PID CMD (sudo; scratch copies only):
#   list               combatant slots (combat object [0x6C36B8] +0x4DD, 13-byte entries, a record pointer first):
#                      slot, record, name (+4), IQ base (+0x199), Mental and Cold resistance bases (+0x1D9, +0x1ED),
#                      Fear and Confusion (condition n current: word at +0x40 + 0xB·n)
#   set SLOT OFF VAL   write a byte at record + OFF for one slot (e.g. 0x199 IQ, 0x1D9 Mental, 0x1ED Cold)
#   vars               the spell script variables of the last run (0x6C3B78: 20 × 0x18, name then i32 at +0x14)
import struct, sys

pid = int(sys.argv[1]); cmd = sys.argv[2]
f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)
def u32(a): return struct.unpack('<I', rd(a, 4))[0]

def slots():
    C = u32(0x6C36B8); T = u32(C + 0x4DD)
    out = []
    for i in range(44):
        r = u32(T + 13 * i)
        if r == 0 or r > 0x7FFF0000: continue
        out.append((i, r))
    return out

if cmd == 'list':
    for i, r in slots():
        d = rd(r, 0x43C)
        name = d[4:0x14].split(b'\0')[0].decode('latin1', 'replace')
        print(i, hex(r), repr(name), 'IQ', d[0x199], 'Mental', d[0x1D9], 'Cold', d[0x1ED],
              'Fear', struct.unpack_from('<h', d, 0x40 + 0xB * 10)[0],
              'Confusion', struct.unpack_from('<h', d, 0x40 + 0xB * 11)[0])
elif cmd == 'set':
    s, off, v = int(sys.argv[3]), int(sys.argv[4], 0), int(sys.argv[5], 0)
    r = dict(slots())[s]; f.seek(r + off); f.write(bytes([v])); f.flush(); print('ok', hex(r + off))
elif cmd == 'vars':
    for i in range(20):
        d = rd(0x6C3B78 + 0x18 * i, 0x18)
        n = d[:0x14].split(b'\0')[0]
        if n: print(n.decode('latin1'), struct.unpack_from('<i', d, 0x14)[0])
