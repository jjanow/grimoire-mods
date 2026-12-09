#!/bin/bash
# usage: prof.sh N LABEL [SECS] [TOML_EXTRA_FILE]  -- like route.sh (menu, Quick Start, messages, walking) but samples
# the game with `perf record` (sudo; kernel.perf_event_paranoid blocks it otherwise) while walking, for SECS
# seconds (default 20), after IDLE seconds (default 10) standing still; prints the game's CPU % for both
# (PERF_ARGS: extra perf record flags, e.g. --call-graph fp). Settings: music-fix on at 60, plus TOML_EXTRA_FILE appended (other mods' tables).
# Output in runs/LABEL/: loader.log (new lines), perf.txt (one "ip dso" line per sample), end.png.
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/ and tools/ (these scripts)}
N=$1; LABEL=$2; SECS=${3:-20}; EXTRA=$4; cd "$S"; mkdir -p runs/$LABEL
{ printf '[music-fix]\nenabled = true\nframe_pace_fps = 60\nstats_secs = 5\n\n'
  [ -n "$EXTRA" ] && cat "$EXTRA"; } > game/mods/grimoire-mods.toml
L=game/mods/loader.log
M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
T0=$(date +%s.%N)
bash tools/run_on.sh $N 600 $LABEL WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 1800); do [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] &&
  grep -q "Main Menu Display" game/grimoire.log && break; sleep 0.1; done
echo "menu after $(echo "$(date +%s.%N) - $T0" | bc | cut -c1-5) s"
sleep 3
DISPLAY=:$N xdotool windowactivate $(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1)
key() { DISPLAY=:$N xdotool keydown $1; sleep 0.12; DISPLAY=:$N xdotool keyup $1; sleep ${2:-0.5}; }
# QUICK START! (fit-screen calibration, s17: game pixel (gx, gy) at screen (760 + 1.875 gx, 1.875 gy); the
# emulated 1024x768 mode with fit-screen off is shown the same way under Proton Hotfix 11)
DISPLAY=:$N xdotool mousemove 940 668; sleep 0.5; DISPLAY=:$N xdotool mousedown 1; sleep 0.12
DISPLAY=:$N xdotool mouseup 1; sleep 7; DISPLAY=:$N xdotool mousemove 100 700   # off the panels (no hover pop-ups)
for i in $(seq 8); do key Return 0.8; done                   # the opening messages
own() { for p in $(pgrep -x Grimoire.exe); do   # this copy's game only (another rig may run one)
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && echo $p; done; }
G=${GRIM_PID:-$(own | head -1)}
cpu() { awk '{print $14+$15}' /proc/$G/stat; }   # the game's user+system ticks (100 a second)
c0=$(cpu); sleep ${IDLE:-10}; c1=$(cpu)                  # standing still after the messages
echo "cpu standing $(( (c1-c0) / ${IDLE:-10} )) %"
c0=$(cpu)
sudo -n perf record -q -F 1999 $PERF_ARGS -p $G -o runs/$LABEL/perf.data -- sleep $SECS >/dev/null 2>&1 &
PP=$!
# Walk: from the Quick Start square (3,12) facing north, two steps forward and two back, over and over (all
# real moves; north of (3,9) the party bumps into trees, which is another wait).
for i in $(seq 12); do key Up 0.5; key Up 0.5; key Down 0.5; key Down 0.5; done
while kill -0 $PP 2>/dev/null; do sleep 0.5; done
c1=$(cpu); echo "cpu walking ~$(( (c1-c0) / SECS )) % (perf's own overhead included)"
echo "mode after walking: $(sudo -n python3 -I tools/mem.py $G mode 2>&1 | tr "\n" " ")"
hold() { DISPLAY=:$N xdotool keydown $1; sleep $2; DISPLAY=:$N xdotool keyup $1; }
c0=$(cpu); T1=$(date +%s.%N)   # keys held: two steps forward, two back, without a pause
for i in $(seq ${HOLD:-8}); do hold Up 0.45; hold Down 0.45; done
c1=$(cpu); T2=$(date +%s.%N)
echo "cpu holding the move keys $(echo "($c1-$c0) / ($T2-$T1)" | bc) %"
echo "party at $(sudo -n python3 -I tools/world.py $G pos 2>&1 | tr "\n" " "), play mode $(sudo -n python3 -I tools/mem.py $G mode 2>&1 | tr "\n" " ") (2 = combat: an encounter spoilt the run)"
sudo -n chown $(id -u) runs/$LABEL/perf.data
perf script -G -i runs/$LABEL/perf.data -F ip,dso 2>/dev/null | awk '{print $1, $2}' > runs/$LABEL/perf.txt
DISPLAY=:$N import -window root -crop 1920x1440+760+0 -resize 1024x768! runs/$LABEL/end.png
cp $L runs/$LABEL/loader.log   # each launch starts a fresh log (the old ones rotate)
kill $G 2>/dev/null
for i in $(seq 20); do kill -0 $G 2>/dev/null || break; sleep 0.5; done
# its wine helpers too (killing the wineserver itself orphans them)
WINEPREFIX=$S/compat/pfx "${GRIM_PROTON:-$HOME/.local/share/Steam/steamapps/common/Proton Hotfix}/files/bin/wineserver" -k
echo "samples $(wc -l < runs/$LABEL/perf.txt)"
