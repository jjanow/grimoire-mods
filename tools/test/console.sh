#!/bin/bash
# console.sh "TEXT" : open console, type TEXT with held keys, screenshot, Enter
cd ${GRIM_TEST_DIR:?}
bash tools/keys.sh grave; sleep 0.5
t="$1"; keys=()
for ((i=0;i<${#t};i++)); do c="${t:i:1}"; case "$c" in " ") keys+=(space);; *) keys+=("$(echo "$c" | tr A-Z a-z)");; esac; done
bash tools/keys.sh "${keys[@]}"; sleep 0.3; bash tools/fsshot.sh runs/con.png; bash tools/keys.sh Return; sleep 1
