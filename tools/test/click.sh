#!/bin/bash
# usage: click.sh N X Y [PAUSE]  -- a human-length left click (0.12 s held) on the game on display :N.
# X,Y are game-image pixels as seen in a screenshot cropped with `import -window root -crop 1300x980+1070+229`
# (the 1024x768 image shown at 1.25x on the 3440x1440 rig). On the rig the game draws its cursor +655,+255 from
# the pointer (music-stall.md), so the pointer is moved that much short. xdotool's instant click is often missed.
N=$1; X=$2; Y=$3
DISPLAY=:$N xdotool mousemove $(( X + 1070 - 655 )) $(( Y + 229 - 255 )); sleep 0.4
DISPLAY=:$N xdotool mousedown 1; sleep 0.12; DISPLAY=:$N xdotool mouseup 1; sleep ${4:-0.8}
