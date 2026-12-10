#!/bin/bash
# rigstop.sh N -- stop what rigstart.sh N started: this copy's game and its Wine helpers, the display (teardown.sh),
# the null sink. Leaves the scratch folder (remove it by literal path once the lane is merged).
S=${GRIM_TEST_DIR:?}; N=${1:?usage: rigstop.sh N}; HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/stopgame.sh"
bash "$HERE/teardown.sh" "$N"
SINK=${GRIM_SINK:-grim_rig$N}
for m in $(pactl list short modules | awk -v s="sink_name=$SINK" '$2 == "module-null-sink" && $3 == s {print $1}'); do pactl unload-module "$m"; done
pactl list short sink-inputs | grep -q . && echo "note: sink inputs still listed (other sessions?)"
echo "rigstop :$N done"
