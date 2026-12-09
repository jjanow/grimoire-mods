# counter.py PID setup|show : s42 counter-spell rig. setup: the party's cast-spell ring (combat +0x206, eight
# 0x26-byte records: spell, power, target block) gets Invisibility (81) and Silence (95), monsters Magic 999/999,
# action choice 0x5C7EC0 -> 15 (bytes checked). show: ring, 0x5BAD81 bytes, monsters' chosen spell.
import struct, sys
pid = int(sys.argv[1]); cmd = sys.argv[2]
f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)
def wr(a, b): f.seek(a); f.write(b); f.flush()
def u32(a): return struct.unpack('<I', rd(a, 4))[0]
C = u32(0x6C36B8); T = u32(C + 0x206); TB = u32(C + 0x4DD)
mons = []
for i in range(44):
    r = u32(TB + 13 * i)
    if r and r < 0x7FFF0000 and (u32(r + 0x18) >> 3) & 1: mons.append(r)
if cmd == 'setup':
    wr(T, bytes([81, 7]) + bytes(0x24)); wr(T + 0x26, bytes([95, 7]) + bytes(0x24))
    for r in mons: wr(r + 0x40 + 0xB * 4, struct.pack('<hh', 999, 0)); wr(r + 0x40 + 0xB * 4 + 4, struct.pack('<h', 999))
    cur = rd(0x5C7EC0, 8)
    if cur == bytes.fromhex('558bec6aff68e2fd'): wr(0x5C7EC0, bytes.fromhex('b80f000000c20400')); print('patched')
    else: print('5C7EC0', cur.hex())
print('0x5BAD81', rd(0x5BAD81, 6).hex(), 'ring', [rd(T + 0x26 * i, 2).hex() for i in range(9)])
for r in mons:
    print(hex(r), 'id', rd(r + 0x20, 1)[0], 'MAG', struct.unpack('<h', rd(r + 0x6C, 2))[0], 'order', u32(r + 0x399),
          'spell', u32(r + 0x3D9), 'power', u32(r + 0x3DD))
