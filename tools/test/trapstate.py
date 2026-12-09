# trapstate.py dump PID OUT | diff A B | npc PID N  (sudo for dump/npc; scratch copies only; read-only)
#   dump  the state a lock trap can change: the NPC table (64 x 0x94 at [screen +0x222]), the table at
#         [screen +0x242] (64 x 0x4E), the map records (0x3000 x 12 at map +0x72B7C), the eight party records
#         (0x43C each at [0x6C34B0]) and the game block P+0xA370..+0xA3A0; written as one file
#   diff  byte differences between two dumps, by part (NPC n +offset, record n +offset, party slot +offset)
#   npc   one NPC's flags dword (+1), Amity (+0x2C + p) and Enmity (+0x3C + p) for parties 0..9, +0x58
# The screen object is found as in locks.py (s38). Layout notes: docs/re/scene-script.md (s40).
import re, struct, sys

PARTS = [('npc', 64 * 0x94, 0x94), ('npc242', 64 * 0x4E, 0x4E), ('rec', 0x3000 * 12, 12),
         ('party', 8 * 0x43C, 0x43C), ('game', 0x30, 0x30)]


def attach(pid):
    f = open(f'/proc/{pid}/mem', 'rb')

    def rd(a, n):
        f.seek(a)
        return f.read(n)

    def scan(needle):
        hits = []
        for line in open(f'/proc/{pid}/maps'):
            a, perm = line.split()[:2]
            s, e = (int(x, 16) for x in a.split('-'))
            if 'r' not in perm or s > 0xFFFFFFFF or e - s > 0x20000000:
                continue
            try:
                d = rd(s, e - s)
            except OSError:
                continue
            hits += [s + m.start() for m in re.finditer(re.escape(needle), d)]
        return hits

    for rec1 in scan(bytes.fromhex('0e8713020e010000050a0101')):
        for p in scan(struct.pack('<I', rec1 - 0x94)):
            return rd, p - 0x222
    sys.exit('screen object not found')


def u32(rd, a):
    return struct.unpack('<I', rd(a, 4))[0]


def dump(pid, out):
    rd, W = attach(pid)
    P = u32(rd, 0x6C34B0)
    srcs = [u32(rd, W + 0x222), u32(rd, W + 0x242), u32(rd, W + 0x4E9) + 0x72B7C, P, P + 0xA370]
    with open(out, 'wb') as o:
        for (name, n, _), a in zip(PARTS, srcs):
            o.write(rd(a, n))
    print(f'screen {W:#x} party {P:#x} -> {out}')


def diff(a, b):
    A, B = open(a, 'rb').read(), open(b, 'rb').read()
    off = 0
    for name, n, size in PARTS:
        for i in range(n):
            if A[off + i] != B[off + i]:
                print(f'{name} {i // size} +{i % size:#x}: {A[off + i]:#04x} -> {B[off + i]:#04x}')
        off += n


def npc(pid, n):
    rd, W = attach(pid)
    r = rd(u32(rd, W + 0x222) + n * 0x94, 0x94)
    print(f'npc {n} flags {struct.unpack_from("<I", r, 1)[0]:#010x} amity {list(r[0x2C:0x36])} '
          f'enmity {list(r[0x3C:0x46])} +0x58 {r[0x58]}')


if __name__ == '__main__':
    c = sys.argv[1]
    if c == 'dump':
        dump(int(sys.argv[2]), sys.argv[3])
    elif c == 'diff':
        diff(sys.argv[2], sys.argv[3])
    elif c == 'npc':
        npc(int(sys.argv[2]), int(sys.argv[3]))
