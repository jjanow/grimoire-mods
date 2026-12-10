# monarmour.py PID find|patch|nac [GAME_DIR] (sudo; scratch copies only; s55, B17 / game-fixes armour_overflow):
#   find GAME_DIR   where the decoded MONSTERS.DBS (0xAA-byte records) sits in the running game's memory
#   patch GAME_DIR  set every record's body-part armour (+0x5B, +0x5D .. +0x63) to 60, 40, 40, 20, 10 (sum 170);
#                   monsters made afterwards (the next encounter) get NAC from that sum
#   nac             each combatant: NAC BAC CAC IAC MAC (+0x37..+0x3B, signed), TAC and the slot-byte sum (+0x2DC)
import re, struct, sys
from pathlib import Path

pid, cmd = int(sys.argv[1]), sys.argv[2]
f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)

if cmd in ('find', 'patch'):
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 're'))
    import rsf
    p = rsf.Pack(Path(sys.argv[3])); d = p.entry(p.find('MONSTERS.DBS'))
    pat = d[0xAA:0xAA + 0x40]
    hits = []
    for line in open(f'/proc/{pid}/maps'):
        m = re.match(r'([0-9a-f]+)-([0-9a-f]+) r', line)
        if not m: continue
        a, b = int(m[1], 16), int(m[2], 16)
        if b - a > 256 << 20 or a >= 0x7fff0000: continue
        try: blob = rd(a, b - a)
        except OSError: continue
        i = blob.find(pat)
        while i >= 0:
            hits.append(a + i - 0xAA); i = blob.find(pat, i + 1)
    print('record-0 bases:', [hex(h) for h in hits])
    if cmd == 'patch':
        for base in hits:
            for r in range(1, 256):
                f.seek(base + r * 0xAA + 0x5B); f.write(bytes([60, 0, 40, 0, 40, 0, 20, 0, 10]))
        f.flush()
        print('patched', len(hits), 'copies')
elif cmd == 'nac':
    C = struct.unpack('<I', rd(0x6C36B8, 4))[0]; T = struct.unpack('<I', rd(C + 0x4DD, 4))[0]
    for i in range(44):
        r = struct.unpack('<I', rd(T + 13 * i, 4))[0]
        if r == 0 or r > 0x7FFF0000: continue
        rec = rd(r, 0x43C)
        ac = struct.unpack_from('5b', rec, 0x37)
        print(i, rec[4:20].split(b'\0')[0].decode('latin1'), 'NAC BAC CAC IAC MAC', ac,
              'TAC', max(-125, min(125, sum(ac))), 'MTHAC', struct.unpack_from('b', rec, 0x3D)[0],
              'slot sum', sum(rec[0x2DC + 0xC * k] for k in range(1, 11)))
