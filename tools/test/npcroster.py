# npcroster.py PID (sudo, read-only): party records (name, flags +0x18, NPC +0x3F7, spell set +0x35D, experience
# +0x404, skill 20 base/flags), the roster of dismissed characters (world +0x21E, 8 × 0x43C: name, flags, NPC,
# the +0x41E string: "GRIMOIRE 1.0" or game-fixes' "grimoire-mods NPC" stash marker), and the tomb cells (action
# 0xA1 free, 0xA2 holding a roster slot). Layout: docs/re/npcs.md "Dismissed created characters" (s66).
import struct, sys
f = open(f'/proc/{int(sys.argv[1])}/mem', 'rb')
def rd(a, n): f.seek(a); return f.read(n)
def u32(a): return struct.unpack('<I', rd(a, 4))[0]
P = u32(0x6C34B0); W = u32(0x6C36B8); R = u32(W + 0x21E); M = u32(W + 0x4E9)
def name(c): return c[4:24].split(b'\0')[0].decode('latin-1')
for i in range(8):
    c = rd(P + i * 0x43C, 0x43C)
    print('party', i, name(c), 'flags %08x' % struct.unpack_from('<I', c, 0x18)[0], 'npc', c[0x3F7], 'class', c[0x2C],
          'spells', c[0x35D:0x37D].hex(), 'xp', struct.unpack_from('<I', c, 0x404)[0], 'sk20', c[0x209 + 80], c[0x20C + 80])
for i in range(8):
    c = rd(R + i * 0x43C, 0x43C)
    print('roster', i, name(c) or '-', 'flags %08x' % struct.unpack_from('<I', c, 0x18)[0], 'npc', c[0x3F7],
          'mark', c[0x41E:0x430].split(b'\0')[0].decode('latin-1'), 'spells', c[0x35D:0x37D].hex())
cells = rd(M + 0x3F9C, 0x7E90 * 12)
for k in range(1, 0x7E90):
    for j in range(4):
        b = cells[k * 12 + j]
        if b in (0xA1, 0xA2):
            print('tomb', (k % 180, k // 180), 'entry', j, 'free' if b == 0xA1 else 'holds')
