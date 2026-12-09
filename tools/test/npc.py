# npc.py PID CMD (run with sudo; scratch copies only; writes the running game's NPC table):
#   show N...        flags dword, area +0x58, second area +0x59, home +0x5A, countdown +0x5C / period +0x5E, met bit
#   flags N HEX      set the flag dword of NPC N
#   area N A         set the area +0x58 of NPC N
#   count N V        set the countdown +0x5C of NPC N
#   met N 0|1        clear or set NPC N's bit in the met bitset (game +0x8C82)
#   party            the party's area (game +0xA387)
# Layout: docs/re/npcs.md. The world object is found as in world.py.
import re, struct, sys

pid = int(sys.argv[1]); cmd = sys.argv[2]; a = sys.argv[3:]
f = open(f'/proc/{pid}/mem', 'r+b', buffering=0)
def rd(at, n): f.seek(at); return f.read(n)
def wr(at, b): f.seek(at); f.write(b)
def u32(at): return struct.unpack('<I', rd(at, 4))[0]

def scan(needle):
    hits = []
    for line in open(f'/proc/{pid}/maps'):
        r, perm = line.split()[:2]
        s, e = (int(x, 16) for x in r.split('-'))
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

G = u32(0x6C34B0)
if cmd == 'party':
    print('party area', rd(G + 0xA387, 1)[0]); sys.exit()
T = u32(world() + 0x222)
n = int(a[0]) if a else 0
r = T + n * 0x94
if cmd == 'show':
    for x in map(int, a):
        q = T + x * 0x94; b = rd(q, 0x60); m = rd(G + 0x8C82 + x // 8, 1)[0] >> (x % 8) & 1
        print(x, 'flags %08x' % struct.unpack_from('<I', b, 1)[0], 'area', b[0x58], 'second', b[0x59], 'home', b[0x5A],
              'count', struct.unpack_from('<H', b, 0x5C)[0], 'period', struct.unpack_from('<H', b, 0x5E)[0], 'met', m)
elif cmd == 'flags': wr(r + 1, struct.pack('<I', int(a[1], 16)))
elif cmd == 'area': wr(r + 0x58, bytes([int(a[1])]))
elif cmd == 'count': wr(r + 0x5C, struct.pack('<H', int(a[1])))
elif cmd == 'met':
    at = G + 0x8C82 + n // 8; v = rd(at, 1)[0]; bit = 1 << (n % 8)
    wr(at, bytes([v | bit if a[1] == '1' else v & ~bit]))
else: sys.exit('unknown command')
