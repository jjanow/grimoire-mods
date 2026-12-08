# records.py dump PID OUT (sudo) | diff A B | show A : the eight character records (0x43C bytes each from *(0x6C34B0));
# diff two dumps byte by byte per character, or show each one's order fields (docs/re/orders.md, s31).
import sys,struct
def load(pid):
    f=open(f'/proc/{pid}/mem','rb'); f.seek(0x6C34B0); P=struct.unpack('<I',f.read(4))[0]; f.seek(P); return f.read(8*0x43C)
c=sys.argv[1]
if c=='dump':
    open(sys.argv[3],'wb').write(load(int(sys.argv[2])))
elif c=='diff':
    a=open(sys.argv[2],'rb').read(); b=open(sys.argv[3],'rb').read()
    for ch in range(8):
        A=a[ch*0x43C:(ch+1)*0x43C]; B=b[ch*0x43C:(ch+1)*0x43C]
        name=A[4:20].split(b'\0')[0].decode('latin1')
        d=[i for i in range(0x43C) if A[i]!=B[i]]
        if d: print(ch,name,' '.join('+%03X:%02x>%02x'%(i,A[i],B[i]) for i in d))
elif c=='show':
    a=open(sys.argv[2],'rb').read()
    for ch in range(8):
        A=a[ch*0x43C:(ch+1)*0x43C]; name=A[4:20].split(b'\0')[0].decode('latin1')
        u=lambda o:struct.unpack_from('<I',A,o)[0]
        print(ch,name,'flags %08x'%u(0x18),'type',u(0x399),'h0',[u(0x37D+i*4) for i in range(4)],'h1',[u(0x38B+i*4) for i in range(4)],'tgt',u(0x39D),u(0x3A1),'n',u(0x3A5),u(0x3A9),'spell',u(0x3D9),u(0x3DD),A[0x3E1],'choice',list(A[0x3F0:0x3F5]))
