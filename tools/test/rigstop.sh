#!/bin/bash
# rigstop.sh N [--clean] -- stop what rigstart.sh N started: this copy's game and its Wine helpers, the display
# (teardown.sh), the null sink. Without --clean the scratch folder stays for the next start. With --clean (the lane
# is done) it also removes the GRIM_TEST_DIR symlink and the folder it points to, through scratch-rm, which only
# removes a /tmp folder that rigdir.sh made (scratch-mk marker named after the folder; s60).
S=${GRIM_TEST_DIR:?}; N=${1:?usage: rigstop.sh N [--clean]}; HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/stopgame.sh"
bash "$HERE/teardown.sh" "$N"
SINK=${GRIM_SINK:-grim_rig$N}
for m in $(pactl list short modules | awk -v s="sink_name=$SINK" '$2 == "module-null-sink" && $3 == s {print $1}'); do pactl unload-module "$m"; done
pactl list short sink-inputs | grep -q . && echo "note: sink inputs still listed (other sessions?)"
echo "rigstop :$N done"
DIR=$(readlink -f -- "$S")
if [ "${2:-}" = --clean ]; then
  NAME=$(basename -- "$DIR")
  if [ -L "$S" ]; then scratch-rm --link "$S" "$NAME" || exit 1; fi
  scratch-rm "$DIR" "$NAME" || exit 1
  echo "lane scratch removed: $DIR and the symlink $S"
else
  echo "lane scratch kept for the next start: $DIR (rigstop.sh $N --clean removes it once the lane is done)"
fi
