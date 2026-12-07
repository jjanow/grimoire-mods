#!/bin/bash
# usage: minrestore.sh N OUT.png -- minimises the game window, restores it and saves a 25 % screenshot
N=$1; W=$(DISPLAY=:$N xdotool search --name GRIMOIRE | head -1)
DISPLAY=:$N xdotool windowminimize $W; sleep 2; DISPLAY=:$N xdotool windowactivate $W; sleep 3
DISPLAY=:$N import -window root -resize 25% "$2"
