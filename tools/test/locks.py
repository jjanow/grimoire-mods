# locks.py PID [CMD] (run with sudo; scratch copies only; reads the running game, never writes):
#   (no CMD)  every lock record (kind 0xE) of the loaded map: cell x, y, record index, level (+5), trap tag (+6;
#             0xFF = jammed), key item (+3), 'V' vault flag (+2), and the map's kind-9 event records on the same
#             cell with that tag (their byte +2 = the event action 0x57C3D0/0x57C620 switch on)
#   trapped   only locks whose trap tag is not 0 or 0xFF
# Layout (s38, docs/re/skills.md "Inspection (18) and Lockpicking (28)"): map = world +0x4E9; per cell
# (y*180 + x) a word at map +0x62E5C = first record index; records of 12 bytes at map +0x72B7C: +0 kind,
# +7 & 0x7F tag, +10 next record index (0 ends).
import re, struct, sys

pid = int(sys.argv[1]); cmd = sys.argv[2] if len(sys.argv) > 2 else 'all'
f = open(f'/proc/{pid}/mem', 'rb')
def rd(a, n): f.seek(a); return f.read(n)
def u32(a): return struct.unpack('<I', rd(a, 4))[0]

def scan(needle):
    hits = []
    for line in open(f'/proc/{pid}/maps'):
        a, perm = line.split()[:2]
        s, e = (int(x, 16) for x in a.split('-'))
        if 'r' not in perm or s > 0xFFFFFFFF or e - s > 0x20000000: continue
        try: d = rd(s, e - s)
        except OSError: continue
        hits += [s + m.start() for m in re.finditer(re.escape(needle), d)]
    return hits

def world():
    for rec1 in scan(bytes.fromhex('0e8713020e010000050a0101')):
        for p in scan(struct.pack('<I', rec1 - 0x94)):
            return p - 0x222
    sys.exit('world object not found')

W = world(); M = u32(W + 0x4E9)
heads = rd(M + 0x62E5C, 180 * 180 * 2)
recs = rd(M + 0x72B7C, 0x3000 * 12)
def rec(i): return recs[i * 12:(i + 1) * 12]
print(f'world {W:#x} map {M:#x}')
for c in range(180 * 180):
    i = struct.unpack_from('<h', heads, c * 2)[0]
    cell = []
    n = 0
    while i > 0 and n < 64:
        cell.append((i, rec(i))); i = struct.unpack_from('<h', rec(i), 10)[0]; n += 1
    for i, r in cell:
        if r[0] != 0xE: continue
        trap = r[6]
        if cmd == 'trapped' and trap in (0, 0xFF): continue
        ev = [(j, e[2], e.hex()) for j, e in cell if e[0] == 9 and trap not in (0, 0xFF) and (e[7] & 0x7F) == trap]
        print(f'x {c % 180} y {c // 180} rec {i} level {r[5]} trap {trap} key {struct.unpack_from("<H", r, 3)[0]}'
              f' {"V" if r[2] == ord("V") else "-"} raw {r.hex()} events {ev}')
