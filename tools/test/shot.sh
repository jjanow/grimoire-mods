#!/bin/bash
# usage: shot.sh OUT.png -- the game image on :${GRIM_DISPLAY:-41} as 1024x768 (crop as calibrated for gclick.sh).
DISPLAY=:${GRIM_DISPLAY:-41} import -window root -crop 1366x1025+1037+206 +repage -resize 1024x768! +repage "$1"
