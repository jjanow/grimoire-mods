#!/bin/bash
# cast.sh PID CHAR SPELL POWER LABEL : give character CHAR a SPELL order at group 1, click BATTLE, screenshots
cd "${GRIM_TEST_DIR:?}"
R="P+$2*0x43C"
sudo python3 -I tools/m.py $1 w32 "$R+0x399" 3
sudo python3 -I tools/m.py $1 w32 "$R+0x3A1" 1
sudo python3 -I tools/m.py $1 w32 "$R+0x3D9" $3
sudo python3 -I tools/m.py $1 w32 "$R+0x3DD" $4
sudo python3 -I tools/m.py $1 w32 "$R+0x3CD+0xC" $3
sudo python3 -I tools/m.py $1 w32 "$R+0x3D1+0xC" $4
b=$(sudo python3 -I tools/m.py $1 rd "$R+0x18" 1); sudo python3 -I tools/m.py $1 w8 "$R+0x18" $((0x$b | 0x40))
echo "order: $(sudo python3 -I tools/m.py $1 rd "$R+0x18" 1) type $(sudo python3 -I tools/m.py $1 i32 "$R+0x399")"
for c in 0 2 3 4 5 6 7; do sudo python3 -I tools/m.py $1 w32 "P+$c*0x43C+0x399" 6; done
bash tools/fsclick.sh 395 597
for i in $(seq 1 40); do sleep 0.25; bash tools/fsshot.sh runs/$5-$i.png; done
echo "mode $(sudo python3 -I tools/mem.py $1 mode)"
