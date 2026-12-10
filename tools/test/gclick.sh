#!/bin/bash
# usage: gclick.sh N X Y [BUTTON] [PAUSE] -- a held (0.12 s) click at game pixel X,Y (0..1023, 0..767) on :N.
# Calibrated s10 on the kwin.sh rig: the 1024x768 image is shown at 1.334x from screen (1037,206), and the game
# draws its cursor +446,+149 game pixels from the pointer, so the pointer goes that much short (may leave the
# image; the game still takes it). Check with a screenshot that the drawn cursor lands on the target.
N=$1; B=${4:-1}
X=$(python3 -c "print(round(1037+1.334*($2-446)))"); Y=$(python3 -c "print(round(206+1.334*($3-149)))")
DISPLAY=:$N xdotool mousemove $X $Y; sleep 0.4
DISPLAY=:$N xdotool mousedown $B; sleep 0.12; DISPLAY=:$N xdotool mouseup $B; sleep ${5:-0.8}
