#!/bin/bash
# orders.sh : give each of the 8 characters its first attack (left panels x 170, right 848; rows 45+190k)
cd ${GRIM_TEST_DIR:?}
for k in 0 1 2 3; do y=$((45+190*k))
  bash tools/fsclick.sh 170 $y; sleep 0.3; bash tools/fsclick.sh 140 $((y-10)); sleep 0.3
  bash tools/fsclick.sh 848 $y; sleep 0.3; bash tools/fsclick.sh 880 $((y-10)); sleep 0.3
done
