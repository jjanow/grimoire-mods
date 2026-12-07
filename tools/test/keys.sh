#!/bin/bash
# keys.sh KEY... : held key presses on :41
for k in "$@"; do DISPLAY=:41 xdotool keydown $k; sleep 0.08; DISPLAY=:41 xdotool keyup $k; sleep 0.25; done
