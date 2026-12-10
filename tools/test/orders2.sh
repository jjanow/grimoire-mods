#!/bin/bash
# orders2.sh : each of the 8 characters its first attack and, when a target list opens, its first target
cd ${GRIM_TEST_DIR:?}
for k in 0 1 2 3; do y=$((45+190*k))
  for x in "170 140" "848 880"; do set -- $x
    bash tools/fsclick.sh $1 $y; sleep 0.3; bash tools/fsclick.sh $2 $((y-10)); sleep 0.4; bash tools/fsclick.sh $2 $((y-10)); sleep 0.3
  done
done
