#!/bin/bash
# fsclick.sh GX GY [BUTTON] : held click at game pixel (fit-screen calibration; GRIM_RIG_SIZE=WxH, default 3440x1440)
RS=${GRIM_RIG_SIZE:-3440x1440}; RW=${RS%x*}; RH=${RS#*x}
X=$(echo "($RW - $RH*4/3)/2 + $RH/768*$1" | bc -l | cut -d. -f1); Y=$(echo "$RH/768*$2" | bc -l | cut -d. -f1)
DISPLAY=:${GRIM_DISPLAY:-41} xdotool mousemove ${X:-0} ${Y:-0}; sleep 0.3; DISPLAY=:${GRIM_DISPLAY:-41} xdotool mousedown ${3:-1}; sleep 0.12; DISPLAY=:${GRIM_DISPLAY:-41} xdotool mouseup ${3:-1}; sleep 0.6
