#!/bin/bash
# keys.sh KEY... : held key presses on :$GRIM_DISPLAY (default 41)
for k in "$@"; do DISPLAY=:${GRIM_DISPLAY:-41} xdotool keydown $k; sleep 0.08; DISPLAY=:${GRIM_DISPLAY:-41} xdotool keyup $k; sleep 0.25; done
