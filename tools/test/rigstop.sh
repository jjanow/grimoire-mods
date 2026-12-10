#!/bin/bash
# rigstop.sh N -- stop what rigstart.sh N started: this copy's game and its Wine helpers, the display (teardown.sh),
# the null sink. Leaves the scratch folder (the next start reuses it) and prints it with its symlink, to clear by
# literal path once the lane is done (s60: they live in /tmp, clean up promptly).
S=${GRIM_TEST_DIR:?}; N=${1:?usage: rigstop.sh N}; HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/stopgame.sh"
bash "$HERE/teardown.sh" "$N"
SINK=${GRIM_SINK:-grim_rig$N}
for m in $(pactl list short modules | awk -v s="sink_name=$SINK" '$2 == "module-null-sink" && $3 == s {print $1}'); do pactl unload-module "$m"; done
pactl list short sink-inputs | grep -q . && echo "note: sink inputs still listed (other sessions?)"
echo "rigstop :$N done"
echo "lane scratch, clear by literal path when the lane is done: $(readlink -f -- "$S") and the symlink $S"
