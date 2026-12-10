#!/bin/bash
# fsshot.sh OUT.png : game picture (fit-screen calibration) at 1024x768 (GRIM_RIG_SIZE=WxH, default 3440x1440)
RS=${GRIM_RIG_SIZE:-3440x1440}; RW=${RS%x*}; RH=${RS#*x}; PW=$((RH * 4 / 3))
DISPLAY=:${GRIM_DISPLAY:-41} import -window root -crop ${PW}x${RH}+$(((RW - PW) / 2))+0 -resize 1024x768! $1
