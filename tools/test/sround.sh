#!/bin/bash
# sround.sh PID LABEL SPELL TAG : all party HIDE/DEFEND, monsters forced to cast SPELL with verb TAG, BATTLE, frames
# SGFILE: the spell-group table file mist.py force matches in memory (default spellgrp.bin; a shorter prefix of it
# when the whole file no longer matches, e.g. its first 160 bytes)
cd ${GRIM_TEST_DIR:?}; G=$1
bash tools/orders2.sh >/dev/null 2>&1
for c in 0 1 2 3 4 5 6 7; do sudo python3 -I tools/m.py $G w32 "P+$c*0x43C+0x399" 6; done
[ -n "$NOFORCE" ] || sudo python3 -I tools/mist.py $G force ${SGFILE:-spellgrp.bin} $3 $4
for r in $(sudo python3 -I tools/mist.py $G list | awk "/side 1/{print \$2}"); do sudo python3 -I tools/m.py $G w16 "$r+0x40+0xB*4" 999; sudo python3 -I tools/m.py $G w16 "$r+0x40+0xB*4+4" 999; done
echo "--- before"; sudo python3 -I tools/mist.py $G list | cut -c1-60
echo "env $(sudo python3 -I tools/m.py $G rd 'P+0xA39F' 1)"
L0=$(wc -l < game/mods/loader.log)
bash tools/fsclick.sh 395 597
for i in $(seq 1 50); do sleep 0.1; bash tools/fsshot.sh runs/$2-$i.png; done
echo "--- after"; sudo python3 -I tools/mist.py $G list | cut -c1-60
echo "--- log"; tail -n +$((L0+1)) game/mods/loader.log
echo "mode $(sudo python3 -I tools/mem.py $G mode)"
