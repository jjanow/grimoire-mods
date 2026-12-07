#!/bin/bash
# usage: key.sh KEY [PAUSE] -- a held (0.12 s) key press (xdotool key name) on the game window on :${GRIM_DISPLAY:-41}.
D=:${GRIM_DISPLAY:-41}
W=$(DISPLAY=$D xdotool search --name Grimoire | head -1); DISPLAY=$D xdotool windowactivate $W; sleep 0.2
DISPLAY=$D xdotool keydown $1; sleep 0.12; DISPLAY=$D xdotool keyup $1; sleep ${2:-1}
