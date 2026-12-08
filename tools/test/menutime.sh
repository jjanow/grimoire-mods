#!/bin/bash
# usage: menutime.sh N LABEL -- launches the scratch game, prints wall seconds until a fresh grimoire.log says
# "Main Menu Display", then stops the game
S=${GRIM_TEST_DIR:?}; N=$1; L=$2; cd $S
for p in $(pgrep -x Grimoire.exe); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" \
  && { echo "this copy's game is already running ($p)"; exit 1; }; done
T0=$(date +%s.%N); M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash tools/run_on.sh $N 240 $L WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 2400); do
  [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" game/grimoire.log && break; sleep 0.1; done
echo "$L: menu at $(echo "$(date +%s.%N) - $T0" | bc | cut -c1-5) s wall, log $(grep 'Main Menu' game/grimoire.log | cut -c1-20 | sed 's/^0*//')"
[ -n "$KEEP" ] && exit 0
# stop only this scratch copy's game (other rigs may run the game too), then its wine helpers through wineserver -k
# (killing the wineserver itself orphans them: they then keep their X connections until the display is full)
for p in $(pgrep -x Grimoire.exe); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && kill $p; done
for i in $(seq 40); do
  pgrep -x Grimoire.exe | while read p; do tr '\0' '\n' </proc/$p/environ 2>/dev/null; done | grep -q "^WINEPREFIX=$S/compat/pfx" || break
  sleep 0.3; done; WINEPREFIX=$S/compat/pfx "$HOME/.local/share/Steam/steamapps/common/Proton Hotfix/files/bin/wineserver" -k; sleep 4
