# shop.py PID CMD (run with sudo; scratch copies only: writes go straight into the running game). Helpers for the
# shop check (docs/re/items.md, "Shop check"):
#   gold [N]            party gold (game object +0xA389); with N, set it (a Quick Start party has 0)
#   known               item types the party knows (bitset at game object +0x8B62), as ids
#   learn ID...         mark item types known (e.g. every spellbook, from tools/re/rsf.py GAME items Spellbook)
#   npcflag N BIT 0|1   clear or set a flag bit (dword +1) of NPC record N; bit 22 = the shop identifies with no roll
import re, struct, sys

pid = int(sys.argv[1]); cmd = sys.argv[2]
f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)
def wr(a, b): f.seek(a); f.write(b); f.flush()
P = struct.unpack('<I', rd(0x6C34B0, 4))[0]

def world():
    # As world.py: the NPC table copy the world object points at (+0x222).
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
    for rec1 in scan(bytes.fromhex('0e8713020e010000050a0101')):
        for p in scan(struct.pack('<I', rec1 - 0x94)):
            return p - 0x222
    sys.exit('world object not found')

if cmd == 'gold':
    if len(sys.argv) > 3: wr(P + 0xA389, struct.pack('<i', int(sys.argv[3])))
    print('gold', struct.unpack('<i', rd(P + 0xA389, 4))[0])
elif cmd == 'known':
    d = rd(P + 0x8B62, 256); print(' '.join(str(i) for i in range(2048) if d[i // 8] >> (i % 8) & 1))
elif cmd == 'learn':
    for i in map(int, sys.argv[3:]):
        b = rd(P + 0x8B62 + i // 8, 1)[0]; wr(P + 0x8B62 + i // 8, bytes([b | 1 << (i % 8)]))
    print('learned', len(sys.argv) - 3)
elif cmd == 'npcflag':
    n, bit, v = map(int, sys.argv[3:6])
    a = struct.unpack('<I', rd(world() + 0x222, 4))[0] + n * 0x94 + 1
    old = struct.unpack('<I', rd(a, 4))[0]; new = old | 1 << bit if v else old & ~(1 << bit)
    wr(a, struct.pack('<I', new)); print('npc', n, 'flags %08x -> %08x' % (old, new))
