#!/bin/bash
# usage: menutime.sh N LABEL -- launches the scratch game, prints wall seconds until a fresh grimoire.log says
# "Main Menu Display", then stops the game
S=${GRIM_TEST_DIR:?}; N=$1; L=$2; cd $S
T0=$(date +%s.%N); M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash tools/run_on.sh $N 240 $L WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 2400); do
  [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" game/grimoire.log && break; sleep 0.1; done
echo "$L: menu at $(echo "$(date +%s.%N) - $T0" | bc | cut -c1-5) s wall, log $(grep 'Main Menu' game/grimoire.log | cut -c1-20 | sed 's/^0*//')"
[ -n "$KEEP" ] && exit 0; G=$(pgrep -x Grimoire.exe | head -1); kill $G; while kill -0 $G 2>/dev/null; do sleep 0.3; done; sleep 4
