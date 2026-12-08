#!/bin/bash
# fsshot.sh OUT.png : game picture (fit-screen calibration) at 1024x768
DISPLAY=:${GRIM_DISPLAY:-41} import -window root -crop 1920x1440+760+0 -resize 1024x768! $1
