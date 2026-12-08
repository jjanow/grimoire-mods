#!/bin/bash
# kt.sh KEY... : for each key: position before, held press, position after (sudo world.py pos)
P=$(pgrep -x Grimoire.exe | head -1)
for k in "$@"; do
  a=$(sudo python3 -I tools/world.py $P pos 2>&1 | tr '\n' ' ')
  DISPLAY=:${GRIM_DISPLAY:-41} xdotool keydown $k; sleep 0.08; DISPLAY=:${GRIM_DISPLAY:-41} xdotool keyup $k; sleep 1.2
  b=$(sudo python3 -I tools/world.py $P pos 2>&1 | tr '\n' ' ')
  echo "$k: $a -> $b"
done
