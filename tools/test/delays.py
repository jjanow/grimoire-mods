# delays.py PID OUT.json (sudo): party step delays/counters 1..30, race, class, CON; METABOL table found in memory;
# expected delays per 0x496F60 and as creation leaves them ('made') (loop n=1..30: max(10, T[n*S+race] + T[n*S+15+class]) as byte), S=45 and S=44.
import sys, struct, json, re
pid = int(sys.argv[1]); f = open(f'/proc/{pid}/mem', 'rb')
def rd(a, n): f.seek(a); return f.read(n)
P = struct.unpack('<I', rd(0x6C34B0, 4))[0]
# find the table: row 19 races 1..3 = 100,80,120 and row 4 classes 25..29 = 30,50,15,10,0
table = None; where = None
for line in open(f'/proc/{pid}/maps'):
    m = re.match(r'([0-9a-f]+)-([0-9a-f]+) (r)', line)
    if not m: continue
    a, b = int(m[1], 16), int(m[2], 16)
    if b - a > 64 << 20 or a >= 0x80000000: continue
    try: buf = rd(a, b - a)
    except OSError: continue
    for mm in re.finditer(re.escape(bytes([100, 80, 120])), buf):
        s = mm.start() - (19 * 45 + 1)
        if s >= 0 and buf[s + 4 * 45 + 40:s + 4 * 45 + 45] == bytes([30, 50, 15, 10, 0]):
            table = buf[s:s + 1395]; where = a + s; break
    if table: break
def exp(S, n, race, cls):
    v = table[n * S + race] + table[n * S + 15 + cls]
    return max(10, v) & 0xFF
out = {'table_at': hex(where) if where else None, 'members': []}
for i in range(8):
    r = rd(P + i * 0x43C, 0x43C)
    name = r[4:20].split(b'\0')[0].decode('latin1')
    race, cls, con = r[0x2A], r[0x2C], r[0x1A9]
    d = [r[0x46 + 0xB * n] for n in range(1, 31)]
    c = [r[0x47 + 0xB * n] for n in range(1, 31)]
    m = {'slot': i, 'name': name, 'race': race, 'class': cls, 'con': con, 'delay': d, 'counter': c}
    if table and 1 <= race <= 14 and 1 <= cls <= 29:
        m['exp45'] = [exp(45, n, race, cls) for n in range(1, 31)]
        m['exp44'] = [exp(44, n, race, cls) for n in range(1, 31)]
        # creation 0x4EB450 then overwrites Hitpoints (1) with 200 - CON (100..255) and Vitality (3) with CON
        m['made'] = list(m['exp45']); m['made'][0] = min(255, max(100, 200 - con)); m['made'][2] = con
    out['members'].append(m)
json.dump(out, open(sys.argv[2], 'w'))
print('table', out['table_at'])
for m in out['members']:
    ok = 'made' if m.get('made') == m['delay'] else 'match45' if m.get('exp45') == m['delay'] else ('match44' if m.get('exp44') == m['delay'] else 'differs')
    print(m['slot'], m['name'], 'r%d c%d CON %d' % (m['race'], m['class'], m['con']), 'd1..4', m['delay'][:4], 'd18', m['delay'][17], ok)
