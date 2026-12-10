# m.py PID CMD ...: rd ADDR LEN | w32/w16/w8 ADDR VAL | i32/i16 ADDR | P ; ADDR may use P (party base)
import sys, struct
pid = int(sys.argv[1]); f = open(f'/proc/{pid}/mem', 'r+b')
def rd(a, n): f.seek(a); return f.read(n)
P = struct.unpack('<I', rd(0x6C34B0, 4))[0]
def addr(s): return eval(s, {'P': P})
c = sys.argv[2]
if c == 'P': print(hex(P))
elif c == 'rd': print(rd(addr(sys.argv[3]), int(sys.argv[4], 0)).hex())
elif c in ('w32', 'w16', 'w8'):
    fmt = {'w32': '<i', 'w16': '<h', 'w8': '<B'}[c]
    f.seek(addr(sys.argv[3])); f.write(struct.pack(fmt, int(sys.argv[4], 0))); f.flush()
elif c == 'i32': print(struct.unpack('<i', rd(addr(sys.argv[3]), 4))[0])
elif c == 'i16': print(struct.unpack('<h', rd(addr(sys.argv[3]), 2))[0])
