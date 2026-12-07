#!/bin/bash
# usage: prof.sh N LABEL [SECS] [TOML_EXTRA_FILE]  -- like route.sh (menu, Quick Start, messages, walking) but samples
# the game with `perf record` (sudo; kernel.perf_event_paranoid blocks it otherwise) while walking, for SECS
# seconds (default 20). Settings: music-fix on at 60, plus TOML_EXTRA_FILE appended (other mods' tables).
# Output in runs/LABEL/: loader.log (new lines), perf.txt (one "ip dso" line per sample), end.png.
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/ and these scripts}
N=$1; LABEL=$2; SECS=${3:-20}; EXTRA=$4; cd "$S"; mkdir -p runs/$LABEL
{ printf '[music-fix]\nenabled = true\nframe_pace_fps = 60\nstats_secs = 5\n\n'
  [ -n "$EXTRA" ] && cat "$EXTRA"; } > game/mods/grimoire-mods.toml
L=game/mods/loader.log; N0=$(cat $L 2>/dev/null | wc -l)
T0=$(date +%s.%N)
bash run_on.sh $N 600 $LABEL WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 180); do tail -n +$((N0+1)) $L | grep -q "0x4cbd35" && break; sleep 1; done   # main menu site
echo "menu after $(echo "$(date +%s.%N) - $T0" | bc | cut -c1-5) s"
sleep 3
DISPLAY=:$N xdotool windowactivate $(DISPLAY=:$N xdotool search --name Grimoire | head -1)
bash click.sh $N 130 457 6                                   # QUICK START!
for i in $(seq 10); do bash click.sh $N 650 850 1.2; done   # message box
G=$(pgrep -x Grimoire.exe | head -1)
sudo -n perf record -q -F 1999 -p $G -o runs/$LABEL/perf.data -- sleep $SECS >/dev/null 2>&1 &
PP=$!
for i in $(seq 40); do DISPLAY=:$N xdotool key Up; sleep 0.6; [ $((i%4)) = 0 ] && bash click.sh $N 650 850 0.6; done
while kill -0 $PP 2>/dev/null; do sleep 0.5; done
sudo -n chown $(id -u) runs/$LABEL/perf.data
perf script -i runs/$LABEL/perf.data -F ip,dso 2>/dev/null | awk '{print $1, $2}' > runs/$LABEL/perf.txt
DISPLAY=:$N import -window root -crop 1300x980+1070+229 -resize 50% runs/$LABEL/end.png
tail -n +$((N0+1)) $L > runs/$LABEL/loader.log
kill $G 2>/dev/null
for i in $(seq 20); do pgrep -x Grimoire.exe >/dev/null || break; sleep 0.5; done
for p in $(pgrep -x wineserver); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "STEAM_COMPAT_DATA_PATH=$S/compat" && kill $p
done
echo "samples $(wc -l < runs/$LABEL/perf.txt)"
