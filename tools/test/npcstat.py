# npcstat.py PID [N...] (sudo, read-only): DIFFICULTY LEVEL (game.cfg in memory) and, per NPC N, the table's type
# and flag dword (bit 30 in the party, bit 31 away) and the live record's stats (current/max HP, vitality, magic;
# level +0x8E, INT +0x8F) and the join marker +0xA3. Without N: one line per NPC with a type.
# Layout: docs/re/difficulty.md "NPCs" (world [0x6C36B8], table +0x222 0x94 each, live +0x22E 0x1F0 each).
import struct, sys
f = open(f'/proc/{int(sys.argv[1])}/mem', 'rb')
def rd(a, n): f.seek(a); return f.read(n)
def u32(a): return struct.unpack('<I', rd(a, 4))[0]
W = u32(0x6C36B8); T = u32(W + 0x222); L = u32(W + 0x22E)
print('level', u32(0x6C34CC))
for n in (map(int, sys.argv[2:]) if len(sys.argv) > 2 else range(1, 64)):
    t = rd(T + n * 0x94, 0x94); l = rd(L + n * 0x1F0, 0x1F0)
    if len(sys.argv) == 2 and not t[0]: continue
    fl = struct.unpack_from('<I', t, 1)[0]
    hp, hpm, vit, vitm, mg, mgm = struct.unpack_from('<6h', l, 0)
    print(n, 'type', t[0], 'flags %08x' % fl, 'HP %d/%d VIT %d/%d MAG %d/%d' % (hp, hpm, vit, vitm, mg, mgm),
          'lvl', l[0x8E], 'INT', l[0x8F], 'A3 %08x' % struct.unpack_from('<I', l, 0xA3)[0])
