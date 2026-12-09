#!/bin/bash
# usage: walkcpu.sh N SECS -- presses Enter a few times, holds Up for SECS, prints Grimoire.exe CPU % over that time.
# The game is this copy's (WINEPREFIX under GRIM_TEST_DIR; another rig may run one); GRIM_PID overrides.
N=$1; T=${2:-10}; S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR}
P=${GRIM_PID:-$(for p in $(pgrep -x Grimoire.exe); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && echo $p; done | head -1)}
W=$(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1)
DISPLAY=:$N xdotool windowactivate $W; for i in 1 2 3 4 5 6; do DISPLAY=:$N xdotool key Return; sleep 0.4; done
c0=$(awk '{print $14+$15}' /proc/$P/stat); t0=$(date +%s.%N)
DISPLAY=:$N xdotool keydown Up; sleep $T; DISPLAY=:$N xdotool keyup Up
c1=$(awk '{print $14+$15}' /proc/$P/stat); t1=$(date +%s.%N)
python3 -c "print('cpu %.0f%%' % (($c1-$c0)/100/($t1-$t0)*100))"
