#!/bin/bash
# usage: qsmsg.sh N LABEL -- launch, Quick Start (fit-screen on: QUICK START at screen 940,668 on the 3440x1440 rig),
# screenshots of the message box after 0..4 Enters, then stops the game
S=${GRIM_TEST_DIR:?}; N=$1; L=$2; cd $S
KEEP=1 bash tools/menutime.sh $N $L; sleep 2
W=$(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1); DISPLAY=:$N xdotool windowactivate $W
DISPLAY=:$N xdotool mousemove 940 668; sleep 0.5; DISPLAY=:$N xdotool mousedown 1; sleep 0.12; DISPLAY=:$N xdotool mouseup 1; sleep 7
for i in 0 1 2 3 4; do DISPLAY=:$N import -window root -crop 720x300+1360+1140 runs/$L-msg$i.png; DISPLAY=:$N xdotool key Return; sleep 1.2; done
G=$(pgrep -x Grimoire.exe | head -1); kill $G; while kill -0 $G 2>/dev/null; do sleep 0.3; done; sleep 4
