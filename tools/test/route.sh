#!/bin/bash
# usage: route.sh N LABEL FPS  -- fresh game run on the rig :N with music-fix at frame_pace_fps=FPS and
# stats_secs=1: main menu, Quick Start (ready-made party, no save needed), the opening messages clicked through,
# 40 steps of walking. The new part of mods/loader.log goes to runs/LABEL/loader.log (per-site pump counts).
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/ and these scripts}
N=$1; LABEL=$2; FPS=$3; cd "$S"
printf '[music-fix]\nenabled = true\nframe_pace_fps = %s\nstats_secs = 1\n\n[selftest]\nenabled = false\n' "$FPS" \
  > game/mods/grimoire-mods.toml
L=game/mods/loader.log; N0=$(cat $L 2>/dev/null | wc -l)
bash run_on.sh $N 400 $LABEL WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 120); do tail -n +$((N0+1)) $L | grep -q "0x4cbd35" && break; sleep 1; done   # main menu site
sleep 3; echo "menu $(tail -1 $L | cut -c1-12)"
DISPLAY=:$N xdotool windowactivate $(DISPLAY=:$N xdotool search --name Grimoire | head -1)
bash click.sh $N 130 457 6                                   # QUICK START!
echo "in game $(tail -1 $L | cut -c1-12)"
for i in $(seq 10); do bash click.sh $N 650 850 1.2; done   # message box
echo "walk $(tail -1 $L | cut -c1-12)"
for i in $(seq 40); do DISPLAY=:$N xdotool key Up; sleep 0.6; [ $((i%4)) = 0 ] && bash click.sh $N 650 850 0.6; done
DISPLAY=:$N import -window root -crop 1300x980+1070+229 -resize 50% runs/$LABEL/end.png
tail -n +$((N0+1)) $L > runs/$LABEL/loader.log
G=$(pgrep -x Grimoire.exe); [ -n "$G" ] && kill $G
for i in $(seq 20); do pgrep -x Grimoire.exe >/dev/null || break; sleep 0.5; done
for p in $(pgrep -x wineserver); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "STEAM_COMPAT_DATA_PATH=$S/compat" && kill $p
done
