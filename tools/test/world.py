# world.py PID CMD (run with sudo; scratch copies only; reads the running game, never writes):
#   npcs            NPC records: index, checkpoint (area), shop name number (+0x88; 0 = no shop), flag dword
#   stock N         the live shop stock of NPC N (item ids; names with tools/re/rsf.py GAME items)
#   area CHK        map cells (x, y) whose checkpoint is CHK (names: rsf.py GAME group CHKPOINTS)
#   pos             the party's x, y, facing
# Layout (s18, docs/re/items.md "Finding a shop"): the world object is found by its NPC table pointer (+0x222,
# 0x94-byte records as in NPCDAT.DBS); +0x22E the stock table (0x1F0 per NPC, 20 item records of 8 bytes at
# +0xB0); +0x4E9 the map, cells of 12 bytes at map +0x3FA4 + (y*180 + x)*12, byte 0 = checkpoint.
import re, struct, sys

pid = int(sys.argv[1]); cmd = sys.argv[2]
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
    # NPC record 1 starts with these bytes in the shipped NPCDAT.DBS; the table is the copy the world points at.
    for rec1 in scan(bytes.fromhex('0e8713020e010000050a0101')):
        for p in scan(struct.pack('<I', rec1 - 0x94)):
            return p - 0x222
    sys.exit('world object not found')

if cmd == 'pos':
    P = u32(0x6C34B0); print(struct.unpack('<hhB', rd(P + 0xA379, 5)))
    sys.exit()
W = world(); npc = u32(W + 0x222)
if cmd == 'npcs':
    for i in range(64):
        r = rd(npc + i * 0x94, 0x94)
        if any(r): print(i, 'checkpoint', struct.unpack_from('<H', r, 0x58)[0], 'shop', r[0x88],
                         'flags %08x' % struct.unpack_from('<I', r, 1)[0])
elif cmd == 'stock':
    d = rd(u32(W + 0x22E) + int(sys.argv[3]) * 0x1F0 + 0xB0, 160)
    print([struct.unpack_from('<H', d, k * 8)[0] for k in range(20) if struct.unpack_from('<H', d, k * 8)[0]])
elif cmd == 'area':
    m = u32(W + 0x4E9); d = rd(m + 0x3FA4, 180 * 180 * 12); want = int(sys.argv[3])
    print([(i % 180, i // 180) for i in range(180 * 180) if d[i * 12] == want])
