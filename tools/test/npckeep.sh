#!/bin/bash
# npckeep.sh PID STEP (GRIM_TEST_DIR, GRIM_DISPLAY; from the repo; sudo for m.py, world.py, npcroster.py): the s66
# rig steps for game-fixes `npc_keeps_learning` (2.53) after `rigstart.sh N explore`, Kroondergraf (NPC 51) as in
# docs/re/difficulty.md "Rig (s52)". Each step ends with a screenshot runs/STEP.png and npcroster.py.
#   first    SUPACHEETA, meet him (WARP 94 146, face 2, step, Return x6), RECRUIT, remove Lucia (party slot 7) and take
#            her items, then poke into his record (party slot 7): spell 40, skill 20 = 55 (flags 1), attribute 3 = 77,
#            experience 300,000
#   dismiss  DISMISS FOREVER on party slot 7, take his items
#   again    warp out of his area twice (npc_return brings him back), meet him again, RECRUIT (a full party: the
#            game asks whom to remove; this step does not answer)
# Saving and loading in between: tools/test/README.md, "Saving and loading on the rig".
P=$1; T=tools/test; S=$GRIM_TEST_DIR/runs
face2() { for i in 1 2 3 4; do case "$(sudo python3 -I $T/world.py $P pos)" in *", 2)") return;; esac; $T/keys.sh Right >/dev/null 2>&1; sleep 0.8; done; }
meet() { $T/console.sh "WARP 94 146" >/dev/null 2>&1; sleep 1; face2; $T/keys.sh Up >/dev/null 2>&1; sleep 2; for i in 1 2 3 4 5 6; do $T/keys.sh Return >/dev/null 2>&1; sleep 1.2; done; }
recruit() { $T/fsclick.sh 170 42 3 >/dev/null 2>&1; sleep 1; $T/fsclick.sh 140 161 >/dev/null 2>&1; sleep 3; }
away() { for w in "94 130" "90 120"; do $T/console.sh "WARP $w" >/dev/null 2>&1; sleep 1; $T/keys.sh Left >/dev/null 2>&1; $T/keys.sh Up >/dev/null 2>&1; sleep 1.5; done; }
case $2 in
first) $T/console.sh "SUPACHEETA" >/dev/null 2>&1; meet; recruit
  $T/fsclick.sh 958 640 >/dev/null 2>&1; sleep 1.2; $T/fsclick.sh 512 362 >/dev/null 2>&1; sleep 3; $T/fsclick.sh 652 723 >/dev/null 2>&1; sleep 2.5
  B="P+7*0x43C"; for a in "w8 $B+0x35D+5 0x05" "w8 $B+0x209+80 55" "w8 $B+0x20C+80 1" "w8 $B+0x195+12 77" "w32 $B+0x404 300000"; do sudo python3 -I $T/m.py $P $a; done ;;
dismiss) $T/fsclick.sh 965 630 3 >/dev/null 2>&1; sleep 1.2; $T/fsclick.sh 905 692 >/dev/null 2>&1; sleep 1.2; $T/fsclick.sh 512 362 >/dev/null 2>&1; sleep 3.5; $T/fsclick.sh 652 723 >/dev/null 2>&1; sleep 2.5 ;;
again) away; meet; recruit ;;
*) echo "npckeep.sh: STEP is first, dismiss or again" >&2; exit 2 ;;
esac
$T/fsshot.sh $S/$2.png >/dev/null 2>&1
sudo python3 -I $T/npcroster.py $P
sudo python3 -I $T/m.py $P rd "P+7*0x43C+0x195" 16
