# poke_wall.py PID X Y DIR VALUE (sudo; scratch copies only): write wall DIR (0 N, 1 E, 2 S, 3 W) of cell (X, Y) in the
# running game's map (map +0x3F9C + 12·cell + DIR), e.g. 51 81 0 0xb7 = the Alien Barracks glass broken (s44).
import re, struct, sys
pid=int(sys.argv[1]); x,y,d,v=(int(a,0) for a in sys.argv[2:6])
f=open(f'/proc/{pid}/mem','r+b')
def rd(a,n): f.seek(a); return f.read(n)
def u32(a): return struct.unpack('<I',rd(a,4))[0]
def scan(needle):
    hits=[]
    for line in open(f'/proc/{pid}/maps'):
        a,perm=line.split()[:2]; s,e=(int(t,16) for t in a.split('-'))
        if 'r' not in perm or s>0xFFFFFFFF or e-s>0x20000000: continue
        try: dd=rd(s,e-s)
        except OSError: continue
        hits+=[s+m.start() for m in re.finditer(re.escape(needle),dd)]
    return hits
for rec1 in scan(bytes.fromhex('0e8713020e010000050a0101')):
    ps=scan(struct.pack('<I',rec1-0x94))
    if ps: W=ps[0]-0x222; break
M=u32(W+0x4E9); a=M+0x3F9C+(y*180+x)*12+d
print('old', rd(a,1).hex(), 'area', rd(M+0x3FA4+(y*180+x)*12,1).hex())
f.seek(a); f.write(bytes([v])); f.flush(); print('new', rd(a,1).hex())
