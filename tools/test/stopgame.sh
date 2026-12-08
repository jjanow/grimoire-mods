#!/bin/bash
# stopgame.sh: stop this scratch copy's game (GRIM_TEST_DIR) and its Wine helpers (GRIM_PROTON: the Proton it ran under).
S=${GRIM_TEST_DIR:?}
[ -n "$KEEP" ] && exit 0
# stop only this scratch copy's game (other rigs may run the game too), then its wine helpers through wineserver -k
# (killing the wineserver itself orphans them: they then keep their X connections until the display is full)
for p in $(pgrep -x Grimoire.exe); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && kill $p; done
for i in $(seq 40); do
  pgrep -x Grimoire.exe | while read p; do tr '\0' '\n' </proc/$p/environ 2>/dev/null; done | grep -q "^WINEPREFIX=$S/compat/pfx" || break
  sleep 0.3; done; WINEPREFIX=$S/compat/pfx "${GRIM_PROTON:-$HOME/.local/share/Steam/steamapps/common/Proton Hotfix}/files/bin/wineserver" -k; sleep 4
