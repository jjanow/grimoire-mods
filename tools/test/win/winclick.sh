#!/bin/bash
# winclick.sh N GX GY -- click game coordinates (1024x768) in the RDP view on :N. The game fills the 1280x1024
# session as 1280x960 (scale 1.25) under a 32-pixel bar. Small moves before the click: a jump alone can be missed.
N=${1:?usage: winclick.sh N GX GY}; X=$(( $2 * 5 / 4 )); Y=$(( $3 * 5 / 4 + 32 ))
DISPLAY=:$N xdotool mousemove $((X-6)) $((Y-6)) sleep 0.05 mousemove $((X-3)) $((Y-3)) sleep 0.05 \
  mousemove $X $Y sleep 0.15 mousedown 1 sleep 0.08 mouseup 1
