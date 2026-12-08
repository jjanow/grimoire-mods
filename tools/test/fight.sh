#!/bin/bash
# fight.sh LABEL : (game at exploring) walk until combat, then BATTLE rounds until combat ends; times each round
cd ${GRIM_TEST_DIR:?}; G=${GRIM_PID:-$(pgrep -x Grimoire.exe | head -1)}
for i in $(seq 1 60); do DISPLAY=:${GRIM_DISPLAY:-41} xdotool keydown Up; sleep 1.2; DISPLAY=:${GRIM_DISPLAY:-41} xdotool keyup Up
  [ "$(sudo python3 -I tools/mem.py $G mode)" = 2 ] && break; bash tools/keys.sh Left; sleep 0.2; done
sleep 1; bash tools/fsshot.sh runs/$1-enc.png; bash tools/keys.sh Return; sleep 1.5; bash tools/orders.sh
for r in 1 2 3 4 5 6; do [ "$(sudo python3 -I tools/mem.py $G mode)" = 2 ] || break; python3 -I tools/round.py $1-r$r; bash tools/fsshot.sh runs/$1-r$r.png; done
echo "$1: mode now $(sudo python3 -I tools/mem.py $G mode)"
