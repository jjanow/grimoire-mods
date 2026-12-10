#!/bin/bash
# musicloop.sh N CYCLES LABEL: launch the scratch game (fit-screen calibration), then CYCLES times in one process:
# Quick Start, clear the opening messages, record 4 s of the null sink, Escape, QUIT W/O SAVE, YES (back to the
# main menu, so the music changes twice a cycle), record 4 s there. Prints per cycle: RMS in the game and at the
# menu, the game's resident memory (kB), and whether the game is still alive. Sink: GRIM_SINK (exact name).
S=${GRIM_TEST_DIR:?}; N=$1; CYC=$2; L=$3; SINK=${GRIM_SINK:?}
export GRIM_DISPLAY=$N
OUT=$S/runs/$L; mkdir -p $OUT
KEEP=1 bash $S/tools/menu.sh $N $((120 + CYC * 60)) $L >/dev/null
# This copy's game: the Grimoire.exe whose WINEPREFIX is our compat folder.
GP=
for p in $(pgrep -x Grimoire.exe); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -qE "^WINEPREFIX=$S/compat/pfx/?$" && GP=$p
done
[ -n "$GP" ] || { echo "game not found"; exit 1; }
echo "game pid $GP"
rms() { # rms SECONDS FILE
  timeout $1 parec -d $SINK.monitor --raw --format=s16le --rate=44100 --channels=2 >$2
  python3 -I -c 'import sys,array,math; a=array.array("h",open(sys.argv[1],"rb").read()); print(round(math.sqrt(sum(x*x for x in a)/len(a))) if a else "none")' $2
}
sleep 4
echo "menu0 rms $(rms 4 $OUT/m0.raw) rss $(awk '/VmRSS/{print $2}' /proc/$GP/status)"
for c in $(seq $CYC); do
  kill -0 $GP 2>/dev/null || { echo "cycle $c: game gone"; break; }
  bash $S/tools/fsclick.sh 96 356; sleep 8          # QUICK START
  bash $S/tools/keys.sh Return Return Return Return Return Return Return Return
  sleep 1; g=$(rms 4 $OUT/g$c.raw)
  bash $S/tools/keys.sh Escape; sleep 1.5
  bash $S/tools/fsclick.sh 512 424; sleep 1        # QUIT W/O SAVE
  bash $S/tools/fsclick.sh 512 362; sleep 5        # YES
  kill -0 $GP 2>/dev/null || { echo "cycle $c: game gone"; break; }
  m=$(rms 4 $OUT/m$c.raw)
  echo "cycle $c game rms $g menu rms $m rss $(awk '/VmRSS/{print $2}' /proc/$GP/status)"
done
DISPLAY=:$N import -window root -resize 25% $OUT/end.png 2>/dev/null
