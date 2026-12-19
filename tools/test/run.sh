#!/bin/bash
# usage: run.sh DISPLAYNUM SECONDS LABEL [extra env...]  -- runs scratch Grimoire under Proton Hotfix on its own Xvfb
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/, tools/}
N=$1; SECS=$2; LABEL=$3; shift 3
case $N in ""|*[!0-9]*) echo "display must be a number"; exit 1;; esac
[ "$N" -ge 10 ] || { echo "display :$N refused: rigs use :10 and up"; exit 1; }
D0=${DISPLAY#*:}; D0=${D0%%.*}; [ -n "$D0" ] && [ "$D0" = "$N" ] && { echo "display :$N is this session's own display: refused"; exit 1; }
OUT=$S/runs/$LABEL; mkdir -p $OUT
[ -e /tmp/.X11-unix/X$N ] && { echo "display :$N busy"; exit 1; }
nice -n 19 Xvfb :$N -screen 0 ${GEOM:-3440x1440x24} -nolisten tcp >$OUT/xvfb.log 2>&1 & XPID=$!
for i in $(seq 50); do DISPLAY=:$N xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
DISPLAY=:$N xdpyinfo >/dev/null 2>&1 || { echo "xvfb failed"; kill $XPID; exit 1; }
pactl list short sinks | grep -q grim_mute || pactl load-module module-null-sink sink_name=grim_mute >/dev/null
P="$HOME/.local/share/Steam/steamapps/common/Proton Hotfix/proton"
cd $S/game
env -u WAYLAND_DISPLAY DISPLAY=:$N PULSE_SINK=grim_mute ALSOFT_DRIVERS=pulse \
  STEAM_COMPAT_DATA_PATH=$S/compat STEAM_COMPAT_CLIENT_INSTALL_PATH=$HOME/.local/share/Steam \
  SteamAppId=650670 SteamGameId=650670 "$@" \
  nice -n 19 ionice -c 3 timeout -s KILL $SECS python3 "$P" waitforexitandrun $S/game/Grimoire.exe >$OUT/proton.out 2>&1 &
GPID=$!
echo "$XPID $GPID" > $OUT/pids
echo started xvfb=$XPID game=$GPID
