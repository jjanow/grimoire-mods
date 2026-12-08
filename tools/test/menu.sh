#!/bin/bash
# menu.sh N SECS LABEL: launch the scratch game (fit-screen calibration), wait for the main menu, activate the
# window. The game is killed after SECS. Prints the game's Windows PID line from pgrep.
S=${GRIM_TEST_DIR:?}; N=$1; cd $S
M0=$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0); sleep 1
bash tools/run_on.sh $N $2 $3 WINEDLLOVERRIDES="version=n,b" >/dev/null
for i in $(seq 1200); do [ "$(stat -c %Y game/grimoire.log 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" game/grimoire.log && break; sleep 0.1; done
sleep 2; W=$(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1); DISPLAY=:$N xdotool windowactivate $W
echo menu $(pgrep -x Grimoire.exe)
