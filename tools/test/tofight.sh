#!/bin/bash
# tofight.sh PID: clear the opening messages, walk until an encounter, write the SPELLGRP base to runs/sgbase
cd ${GRIM_TEST_DIR:?}; G=$1
bash tools/keys.sh Return Return Return Return Return Return Return Return >/dev/null 2>&1
W=$(DISPLAY=:$GRIM_DISPLAY xdotool search --name GRIMOIRE | head -1); DISPLAY=:$GRIM_DISPLAY xdotool windowactivate $W
for i in $(seq 1 60); do DISPLAY=:$GRIM_DISPLAY xdotool keydown Up; sleep 1.2; DISPLAY=:$GRIM_DISPLAY xdotool keyup Up
  [ "$(sudo python3 -I tools/mem.py $G mode)" = 2 ] && { echo combat at $i; break; }; bash tools/keys.sh Left >/dev/null 2>&1; sleep 0.2; done
sudo python3 -I tools/mist.py $G tbl | head -1 | awk '{print $4}' > runs/sgbase; cat runs/sgbase
sudo python3 -I tools/mist.py $G list | grep "side 1" | cut -c1-60
