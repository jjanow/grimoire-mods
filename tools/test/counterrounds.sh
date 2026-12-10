#!/bin/bash
# counterrounds.sh PID N LABEL : N rounds, party all DEFEND, after each the monsters' chosen spells (counter.py)
cd ${GRIM_TEST_DIR:?}; G=$1
for r in $(seq 1 $2); do
  [ "$(sudo python3 -I tools/mem.py $G mode)" = 2 ] || break
  bash tools/orders2.sh >/dev/null 2>&1
  for c in 0 1 2 3 4 5 6 7; do sudo python3 -I tools/m.py $G w32 "P+$c*0x43C+0x399" 6; done
  bash tools/fsclick.sh 395 597; sleep 8
  echo "round $r"; sudo python3 -I tools/counter.py $G show
done
