#!/bin/bash
# fsclick.sh GX GY [BUTTON] : held click at game pixel (fit-screen calibration)
X=$(echo "760 + 1.875*$1" | bc | cut -d. -f1); Y=$(echo "1.875*$2" | bc | cut -d. -f1)
DISPLAY=:${GRIM_DISPLAY:-41} xdotool mousemove $X $Y; sleep 0.3; DISPLAY=:${GRIM_DISPLAY:-41} xdotool mousedown ${3:-1}; sleep 0.12; DISPLAY=:${GRIM_DISPLAY:-41} xdotool mouseup ${3:-1}; sleep 0.6
