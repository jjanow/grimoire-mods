#!/bin/bash
# qstart.sh N SECS LABEL: launch scratch game, wait for main menu, Quick Start, wait for first message
S=${GRIM_TEST_DIR:?}; N=$1; cd $S
M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash tools/run_on.sh $N $2 $3 WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 1200); do [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" game/grimoire.log && break; sleep 0.1; done
sleep 2; W=$(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1); DISPLAY=:$N xdotool windowactivate $W
DISPLAY=:$N xdotool mousemove 940 668; sleep 0.5; DISPLAY=:$N xdotool mousedown 1; sleep 0.12; DISPLAY=:$N xdotool mouseup 1; sleep 7
echo started $(pgrep -x Grimoire.exe)
