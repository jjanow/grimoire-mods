#!/usr/bin/env python3
"""usage: vt.py Grimoire.exe CLASS... -- finds each class's vtable through its RTTI (MSVC type descriptor
and complete object locator) and prints a few slots (0, 4, 8, 0xC, 0x10, 0x13C, 0x140, 0x144). Slots usually point at
incremental-link thunks (0x40xxxx): look the thunk up in the decompile for the real function. Used s11."""
import sys,struct
d=open(sys.argv[1],'rb').read()
pe=struct.unpack_from('<I',d,0x3c)[0]; ns=struct.unpack_from('<H',d,pe+6)[0]; oh=struct.unpack_from('<H',d,pe+20)[0]
secs=[]
for i in range(ns):
    o=pe+24+oh+40*i
    vs,va,rs,ra=struct.unpack_from('<IIII',d,o+8)  # VirtualSize, VirtualAddress, SizeOfRawData, PointerToRawData
    secs.append((va,vs,ra,rs))
def o2v(o):
    for va,vs,ra,rs in secs:
        if ra<=o<ra+rs: return 0x400000+va+o-ra
def v2o(v):
    v-=0x400000
    for va,vs,ra,rs in secs:
        if va<=v<va+rs: return ra+v-va
for name in sys.argv[2:]:
    td=d.find(('.?AV%s@@'%name).encode()); tdv=o2v(td)-8
    p=struct.pack('<I',tdv); i=0
    while True:
        i=d.find(p,i+1)
        if i<0: break
        colv=o2v(i)-12
        if struct.unpack_from('<I',d,i-12)[0]!=0: continue
        j=d.find(struct.pack('<I',colv))
        while j>=0:
            vt=o2v(j)+4
            slots=[struct.unpack_from('<I',d,j+4+4*k)[0] for k in range(0x60)]
            print(name,'vftable %x'%vt, ' '.join('%x:%x'%(k*4,s) for k,s in enumerate(slots) if k*4 in (0,4,8,0xc,0x10,0x13c,0x140,0x144)))
            j=d.find(struct.pack('<I',colv),j+1)
