#!/bin/bash
# mistround.sh PID LABEL : party all DEFEND, Invisibility 50, monsters forced to Revealer Mist, BATTLE, frames
cd ${GRIM_TEST_DIR:?}; G=$1
bash tools/orders2.sh >/dev/null 2>&1
for c in 0 1 2 3 4 5 6 7; do sudo python3 -I tools/m.py $G w32 "P+$c*0x43C+0x399" 6; done
sudo python3 -I tools/mist.py $G invis 50
[ -n "$NOFORCE" ] || sudo python3 -I tools/mist.py $G force spellgrp.bin
echo "--- before"; for r in $(sudo python3 -I tools/mist.py $G list | awk "/side 1/{print \$2}"); do sudo python3 -I tools/m.py $G w16 "$r+0x40+0xB*4" 999; sudo python3 -I tools/m.py $G w16 "$r+0x40+0xB*4+4" 999; done; sudo python3 -I tools/mist.py $G list
L0=$(wc -l < game/mods/loader.log)
bash tools/fsclick.sh 395 597
for i in $(seq 1 60); do sleep 0.08; bash tools/fsshot.sh runs/$2-$i.png; done
echo "--- after"; sudo python3 -I tools/mist.py $G list
echo "--- vars"; sudo python3 -I tools/mon.py $G vars
echo "--- log"; tail -n +$((L0+1)) game/mods/loader.log
echo "mode $(sudo python3 -I tools/mem.py $G mode)"
