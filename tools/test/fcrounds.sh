#!/bin/bash
# fcrounds.sh LABEL [MAXROUNDS] -- (rig at a fight's orders screen, rigstart.sh N fight) play the fight out: each
# round every character gets its first attack and first target (orders2.sh), BATTLE, then wait for fast-combat's
# "round played out" log line; screenshot per round. After the fight: the victory notices line, a screenshot, and
# the game log's WaitActiveAnimation time-outs. s63 (instant rounds).
set -u
cd "${GRIM_TEST_DIR:?}"; N=${GRIM_DISPLAY:?}; LABEL=${1:?label}; MAX=${2:-12}
L=game/mods/loader.log
G=$(for p in $(pgrep -x Grimoire.exe); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -qx "WINEPREFIX=$PWD/compat/pfx/\?" && echo $p; done | head -1)
G=${G:-$(for p in $(pgrep -x Grimoire.exe); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "WINEPREFIX=$(readlink -f .)/compat/pfx" && echo $p; done | head -1)}
[ -n "$G" ] || { echo "no game"; exit 1; }
mode() { sudo -n python3 -I tools/mem.py "$G" mode 2>/dev/null; }
mkdir -p runs
for r in $(seq "$MAX"); do
  [ "$(mode)" = 2 ] || break
  n0=$(grep -c "round played out" "$L")
  bash tools/orders2.sh; sleep 0.3
  t0=$(date +%s.%N); bash tools/fsclick.sh 395 597
  for i in $(seq 1200); do [ "$(grep -c "round played out" "$L")" -gt "$n0" ] && break; sleep 0.1; done
  t1=$(date +%s.%N)
  echo "$LABEL r$r: $(grep "round played out" "$L" | tail -1 | sed 's/.*fast-combat: //') (wall from click $(echo "$t1 - $t0" | bc) s)"
  sleep 0.5; bash tools/fsshot.sh "runs/$LABEL-r$r.png"
  sleep 2
done
sleep 3; bash tools/fsshot.sh "runs/$LABEL-end.png"
grep "victory notices" "$L" | tail -1
echo "$LABEL: mode now $(mode); time-outs in the game log: $(grep -c 'Timed out' game/grimoire.log 2>/dev/null)"
