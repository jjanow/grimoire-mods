#!/bin/bash
# dmloop_cmp.sh MODE CHANGES LABEL EXE: one dmloop run (seed 1) with the process's RSS sampled every 5 s into
# harness/mem-LABEL.txt; log harness/out-LABEL.txt. MIDI files in $GRIM_TEST_DIR/midi. WD sets WINEDEBUG.
S=${GRIM_TEST_DIR:?}; cd $S/harness
W=$(echo "Z:$S" | tr / '\\')
EXE=$4 WINEDEBUG=${WD:--all,err+all} bash $(dirname $0)/dmloop_run.sh 1200 "$W\\midi" $2 1 $1 "$W\\harness\\out-$3.txt" >run-$3.log 2>&1 &
for i in $(seq 100); do P=$(pgrep -x $4 | head -1); [ -n "$P" ] && break; sleep 0.5; done
while kill -0 $P 2>/dev/null; do echo "$(date +%s) $(awk '/VmRSS/{print $2}' /proc/$P/status 2>/dev/null) $(tail -1 out-$3.txt)"; sleep 5; done >mem-$3.txt
wait
