#!/bin/bash
# nbkeys.sh N LAYOUT LABEL KEYS... : the notebook's key check (s53). Sets LAYOUT on display :N (setxkbmap, before
# the game starts: Wine reads the layout at start), launches the scratch copy (GRIM_TEST_DIR) with
# GRIM_NOTEBOOK_KEYLOG=1, Quick Start, Enter x8, then KEYS, stops the game and summarises the loader log.
# GRIM_PLAINWINE=1 runs it without steam.exe (see run_on.sh); GRIM_DLL copies that version.dll in first;
# GRIM_SINK is the null sink; EXTRA_ENV adds env (e.g. WINEDEBUG=+keyboard).
# KEYS: 57 (an X keycode of two or more digits, held 80 ms, via xdotool; a single digit is that digit's keysym, so
#   use names such as Escape for keycode 9), 108+46 (hold the first, press the second), w (1 s),
#   G1 / G0 (lock XKB group 1 / 0 with xk.py: xdotool resets the group, so after G1 use R keys),
#   R42 (keycode 42 by raw XTEST, keeps the group).
S=${GRIM_TEST_DIR:?}; N=$1; L=$2; LABEL=$3; shift 3
T=$(dirname "$0"); export DISPLAY=:$N
xdpyinfo >/dev/null 2>&1 || { echo "display :$N not reachable"; exit 1; }
setxkbmap $L 2>/dev/null; setxkbmap -query | grep layout
[ -n "$GRIM_DLL" ] && cp "$GRIM_DLL" $S/game/version.dll
M0=$(stat -c %Y $S/game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash $T/run_on.sh $N 150 $LABEL WINEDLLOVERRIDES="version=n,b" GRIM_NOTEBOOK_KEYLOG=1 ${EXTRA_ENV} >/dev/null
for i in $(seq 1200); do [ "$(stat -c %Y $S/game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" $S/game/grimoire.log && break; sleep 0.1; done
for p in $(pgrep -x Grimoire.exe); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && echo "game $p: $(tr '\0' '\n' </proc/$p/environ | grep -E '^LC_(ALL|CTYPE)=' | tr '\n' ' ')"; done
sleep 2; W=$(xdotool search --name GRIMOIRE | head -1); xdotool windowactivate $W
xdotool mousemove 940 668; sleep 0.5; xdotool mousedown 1; sleep 0.12; xdotool mouseup 1; sleep 7
for i in 1 2 3 4 5 6 7 8; do xdotool keydown 36; sleep 0.08; xdotool keyup 36; sleep 0.4; done
sleep 1
for k in "$@"; do
  case $k in
    w) sleep 1;;
    G*) python3 -I $T/xk.py g ${k#G} s;;
    R*) python3 -I $T/xk.py k ${k#R};;
    *+*) a=${k%+*}; b=${k#*+}; xdotool keydown $a; sleep 0.03; xdotool keydown $b; sleep 0.08; xdotool keyup $b; sleep 0.03; xdotool keyup $a; sleep 0.3;;
    *) xdotool keydown $k; sleep 0.08; xdotool keyup $k; sleep 0.3;;
  esac
done
sleep 1.5
import -window root -resize 25% $S/runs/$LABEL/end.png
bash $T/stopgame.sh 2>/dev/null
LOG=$S/runs/$LABEL/loader.log; cp $S/game/mods/loader.log $LOG
grep -a 'code page is' $LOG | cut -c1-100
echo "open key: $(grep -a 'game key' $LOG | grep -v 'vk 0xd ' | head -1 | sed 's/.*game key //')"
grep -a 'opened\|key: layout' $LOG | cut -c12-120
echo "keydowns (vk:scan): $(grep -a 'loop msg 0x100 ' $LOG | sed -E 's|.*wparam (0x[0-9a-f]+) lparam 0x..(..).*|\1:\2|' | tr '\n' ' ')"
echo "chars: $(grep -a 'loop msg 0x102 ' $LOG | sed -E 's/.*wparam (0x[0-9a-f]+).*/\1/' | python3 -c "import sys; print(''.join(chr(int(x,16)) for x in sys.stdin.read().split()))")"
