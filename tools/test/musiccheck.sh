#!/bin/bash
# musiccheck.sh N LABEL: launch the scratch game (GRIM_PROTON picks the Proton folder), wait for the main menu,
# record the null sink for 15 s and print RMS and peak of the recording (the menu plays only its music track, so
# silence there = no music). s23: is DirectMusic audible under a given Proton? KEEP=1 leaves the game running.
S=${GRIM_TEST_DIR:?}; N=$1; L=$2; SINK=${GRIM_SINK:-grim_mute}
KEEP=1 bash $S/tools/menu.sh $N 120 $L >/dev/null
sleep 6
timeout 15 parec -d $SINK.monitor --raw --format=s16le --rate=44100 --channels=2 >$S/runs/$L/menu.raw
python3 -I - $S/runs/$L/menu.raw <<'EOF'
import sys, array, math
a = array.array('h', open(sys.argv[1], 'rb').read())
if not a: print('no samples'); sys.exit()
rms = math.sqrt(sum(x * x for x in a) / len(a)); print(f'{len(a) // 2 / 44100:.1f} s recorded, RMS {rms:.0f}, peak {max(map(abs, a))}')
EOF
[ -n "$KEEP" ] || bash $S/tools/stopgame.sh
