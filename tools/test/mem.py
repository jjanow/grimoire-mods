# mem.py PID CMD (run with sudo; Wine maps the exe at 0x400000): slots | set SLOT HEX16 | get ADDR LEN | typebit ID | mode
# Party item slots at *(0x6C34B0)+0x48F0 (8 bytes: id, charges, quantity, flags); known item types at +0x8B62; play
# mode word at +0x4C10 (2 = combat). Writes go straight into the running game: scratch copies only.
import sys,struct
pid=int(sys.argv[1]); f=open(f'/proc/{pid}/mem','r+b')
def rd(a,n): f.seek(a); return f.read(n)
P=struct.unpack('<I',rd(0x6C34B0,4))[0]
cmd=sys.argv[2]
if cmd=='slots':
    d=rd(P+0x48f0,8*100)
    for i in range(100):
        r=d[i*8:i*8+8]
        if r[:2]!=b'\0\0': print(i,struct.unpack_from('<H',r)[0],'chg',r[2],'qty',r[3],'flags %08x'%struct.unpack_from('<I',r,4)[0])
elif cmd=='set':
    f.seek(P+0x48f0+int(sys.argv[3])*8); f.write(bytes.fromhex(sys.argv[4])); f.flush()
elif cmd=='get':
    print(rd(int(sys.argv[3],0),int(sys.argv[4],0)).hex())
elif cmd=='typebit':
    i=int(sys.argv[3]); b=rd(P+0x8b62+i//8,1)[0]; print('type',i,'known' if b>>(i%8)&1 else 'unknown')
if cmd=='mode':
    print(struct.unpack('<h',rd(P+0x4c10,2))[0])
