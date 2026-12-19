#!/bin/bash
# look.sh OUT.png [look options] -- the game picture through `look` (agent-efficiency tools/look.py, on PATH), with the
# fit-screen calibration of fsshot.sh/fsclick.sh: game pixels 1024x768, so --region X,Y,W,H uses click coordinates.
#   look.sh runs/s07.png --region message                  only the text box, full scale (or X,Y,W,H)
#   look.sh runs/s08.png --ref runs/full-07.png            prints `same` (no file written) or `changed X,Y,W,H`
#   look.sh runs/s08.png --save-full runs/full-08.png      also keep the whole frame, unread, as the next --ref
# Display GRIM_DISPLAY (default 41), rig size GRIM_RIG_SIZE (default 3440x1440). `look --help` for the rest.
RS=${GRIM_RIG_SIZE:-3440x1440}; RW=${RS%x*}; RH=${RS#*x}; PW=$((RH * 4 / 3))
# Named regions (game pixels, fit-screen calibration, checked s15 of agent-efficiency on a 3440x1440 rig): view (the
# animated 3D view: birds and clouds move, so it never diffs `same`), message (the text box), location (the place name),
# icons (the action bar), left / right (the party panels), bottom (everything under the view).
region() { case $1 in view) echo 226,10,574,450;; message) echo 326,612,374,80;; location) echo 240,462,544,24;;
  icons) echo 240,488,544,56;; left) echo 0,0,222,768;; right) echo 806,0,218,768;; bottom) echo 222,460,584,308;;
  *) echo "$1";; esac; }
OUT=${1:?usage: look.sh OUT.png [--region X,Y,W,H] [--ref FULL.png] [--save-full FULL.png] [--scale S]}; shift
A=(); while [ $# -gt 0 ]; do if [ "$1" = --region ] && [ $# -gt 1 ]; then A+=(--region "$(region "$2")"); shift 2; else A+=("$1"); shift; fi; done
exec look "$OUT" --display "${GRIM_DISPLAY:-41}" --crop "${PW}x${RH}+$(((RW - PW) / 2))+0" --size 1024x768 "${A[@]}"
