# setrow.py PID BASE SPELL TAG ID... : SPELLGRP rows ID get SPELL in category 7, power 7, cast verb TAG
import sys
pid=int(sys.argv[1]); base=int(sys.argv[2],0); sp=int(sys.argv[3]); tg=int(sys.argv[4])
f=open(f'/proc/{pid}/mem','r+b')
for mid in map(int, sys.argv[5:]):
    f.seek(base+mid*0x50); f.write(bytes([sp]*16)+bytes([7]*16)+bytes([tg]*16)+bytes([7]*32)); f.flush(); print('row',mid,'set')
