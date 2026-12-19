#!/bin/bash
# usage: run.sh DISPLAYNUM SECONDS LABEL [extra env...]  -- runs scratch Grimoire under Proton Hotfix on its own Xvfb
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/, tools/}
N=$1; SECS=$2; LABEL=$3; shift 3
case $N in ""|*[!0-9]*) echo "display must be a number"; exit 1;; esac
[ "$N" -ge 10 ] || { echo "display :$N refused: rigs use :10 and up"; exit 1; }
D0=${DISPLAY#*:}; D0=${D0%%.*}; [ -n "$D0" ] && [ "$D0" = "$N" ] && { echo "display :$N is this session's own display: refused"; exit 1; }
OUT=$S/runs/$LABEL; mkdir -p $OUT

XPID=0
for i in $(seq 50); do DISPLAY=:$N xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
DISPLAY=:$N xdpyinfo >/dev/null 2>&1 || { echo "display :$N not reachable"; exit 1; }
SINK=${GRIM_SINK:-grim_mute}
# Exact name: a substring test matched another rig's grim_mute44 and sent the game to the speakers (s29).
pactl list short sinks | awk -v s="$SINK" '$2 == s {f=1} END {exit !f}' || pactl load-module module-null-sink sink_name=$SINK >/dev/null
P="${GRIM_PROTON:-$HOME/.local/share/Steam/steamapps/common/Proton Hotfix}/proton"
cd $S/game
# GRIM_PLAINWINE=1: Proton's wine directly, without steam.exe (no LC_ALL=C; s53). GRIM_CMD: another command line.
if [ -n "$GRIM_PLAINWINE" ]; then LAUNCH=(env WINEPREFIX=$S/compat/pfx "${P%/proton}/files/bin/wine"); else LAUNCH=(python3 "$P" waitforexitandrun); fi
env -u WAYLAND_DISPLAY DISPLAY=:$N PULSE_SINK=$SINK ALSOFT_DRIVERS=pulse \
  STEAM_COMPAT_DATA_PATH=$S/compat STEAM_COMPAT_CLIENT_INSTALL_PATH=$HOME/.local/share/Steam \
  SteamAppId=650670 SteamGameId=650670 "$@" \
  nice -n 19 ionice -c 3 timeout -s KILL $SECS "${LAUNCH[@]}" ${GRIM_CMD:-$S/game/Grimoire.exe} >$OUT/proton.out 2>&1 &
GPID=$!
echo "$XPID $GPID" > $OUT/pids
echo started xvfb=$XPID game=$GPID
