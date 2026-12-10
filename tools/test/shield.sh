#!/bin/bash
# shield.sh PID LABEL (sudo; scratch copies only): Kull SHIELDs Agatha (Shield 100, asleep unless SLEEP=0),
# the others HIDE and are invisible, Agatha 200 HP; BATTLE, 50 frames, runs/LABEL-sheet.png of the message box.
# Monsters only melee if forced: 0x5C7EC0 -> `mov eax,1; ret 4` (b801000000c20400; restore 558bec6aff68e2fd),
# and Agatha in the front rank (P+i*0x43C+0x31 = 1). s44 B18 check.
cd "${GRIM_TEST_DIR:?}"; G=$1; M="sudo python3 -I tools/m.py $G"
bash tools/orders2.sh >/dev/null 2>&1
for c in 0 1 2 3 4 5 6 7; do n=$($M rd "P+$c*0x43C+4" 4 | xxd -r -p); case "$n" in AGAT) A=$c;; KING) K=$c;; esac; done
AID=$($M i32 "P+$A*0x43C"); KID=$($M i32 "P+$K*0x43C"); echo "Agatha $A id $AID, Kull $K id $KID"
for c in 0 1 2 3 4 5 6 7; do $M w32 "P+$c*0x43C+0x399" 6; [ $c != $A ] && $M w16 "P+$c*0x43C+0x40+0xB*25" 100; done
R="P+$K*0x43C"; $M w32 "$R+0x399" 7; $M w32 "$R+0x39D" $AID; b=$($M rd "$R+0x18" 1); $M w8 "$R+0x18" $((0x$b | 0x40))
$M w32 "$R+0x209+4*41" 0x01000064; $M w16 "$R+0x40+0xB*8" ${SLEEP:-100}
$M w32 "P+$A*0x43C+0x3BD" $KID; $M w16 "P+$A*0x43C+0x40+0xB*1" 200
echo "Kull sleep $($M i16 "$R+0x40+0xB*8") shield-skill $($M rd "$R+0x209+4*41" 4)"
bash tools/fsclick.sh 395 597
for i in $(seq 1 50); do sleep 0.1; bash tools/fsshot.sh runs/$2-$i.png; done
cd runs; for i in $(seq 1 50); do convert $2-$i.png +repage -crop 360x110+335+630 +repage -depth 8 c-$i.png; done
montage $(for i in $(seq 1 36); do echo c-$i.png; done) -tile 6x6 -geometry +2+2 -depth 8 $2-sheet.png
echo "mode $(sudo python3 -I tools/mem.py $G mode)"
