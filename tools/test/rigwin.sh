#!/bin/bash
# rigwin.sh N [ROUNDS] -- at a fight's orders screen on rigstart.sh N's game: party-orders EVERYONE FIGHTS, BATTLE,
# round after round until the fight ends (play mode no longer 2) or ROUNDS (default 15) have run. With the fight
# spot (`encounter_every_step`) the next step then starts the next fight (s56: hummingbirds won in 5 rounds, the
# next step met a ?FLOWER?). Needs party-orders on (it is by default) and sudo for mem.py.
S=${GRIM_TEST_DIR:?}; N=${1:?usage: rigwin.sh N [ROUNDS]}; HERE=$(cd "$(dirname "$0")" && pwd); export GRIM_DISPLAY=$N
G=$(sed -n 's/.* game=\([0-9]*\) .*/\1/p' "$S/rig-$N.env"); [ -n "$G" ] || { echo "no rig-$N.env"; exit 1; }
mode() { sudo -n python3 -I "$HERE/mem.py" "$G" mode; }
for r in $(seq "${2:-15}"); do [ "$(mode)" = 2 ] || break
  bash "$HERE/keys.sh" p; sleep 0.5; bash "$HERE/fsclick.sh" 513 493; bash "$HERE/keys.sh" Escape
  bash "$HERE/fsclick.sh" 395 597; sleep 10; bash "$HERE/keys.sh" Return Return Return; done
echo "rigwin: mode $(mode) after $r rounds"
