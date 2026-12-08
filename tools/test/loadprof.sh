#!/bin/bash
# usage: loadprof.sh N LABEL [SECS]  -- launches the scratch game (settings as they are), and once grimoire.log says
# "Creating lookup array" samples the game with `perf record` (sudo) for SECS seconds (default 3), i.e. the
# narrative registration loop behind the LOADING bar. Then stops this copy's game (only this copy: matched by
# WINEPREFIX; Proton rewrites STEAM_COMPAT_DATA_PATH). Output in runs/LABEL/: perf.txt (one "ip dso" line per sample).
# Exe samples show as dso [JIT]; bucket them by function with loadprof.py.
S=${GRIM_TEST_DIR:?}; N=$1; LABEL=$2; SECS=${3:-3}; cd "$S"; mkdir -p runs/$LABEL
mine() { for p in $(pgrep -x "$1"); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && echo $p; done; }
[ -n "$(mine Grimoire.exe)" ] && { echo "this copy's game is already running"; exit 1; }
M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash tools/run_on.sh $N 240 $LABEL WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 600); do
  [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Creating lookup" game/grimoire.log && break
  sleep 0.05; done
G=$(mine Grimoire.exe | head -1)
sudo -n perf record -q -F 4999 -p $G -o runs/$LABEL/perf.data -- sleep $SECS >/dev/null 2>&1
sudo -n chown $(id -u) runs/$LABEL/perf.data
perf script -i runs/$LABEL/perf.data -F ip,dso 2>/dev/null | awk '{print $1, $2}' > runs/$LABEL/perf.txt
for p in $(mine Grimoire.exe); do kill $p; done
for i in $(seq 40); do [ -z "$(mine Grimoire.exe)" ] && break; sleep 0.3; done
WINEPREFIX=$S/compat/pfx "$HOME/.local/share/Steam/steamapps/common/Proton Hotfix/files/bin/wineserver" -k  # its wine helpers (killing the wineserver orphans them)
echo "samples $(wc -l < runs/$LABEL/perf.txt)"
