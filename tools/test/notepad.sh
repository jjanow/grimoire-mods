#!/bin/bash
# notepad.sh N MODE LAYOUT LABEL KEYS... : the control for nbkeys.sh (s53). Wine's 32-bit notepad (syswow64) in the
# scratch prefix on display :N, MODE proton (through `proton waitforexitandrun`, as the game) or wine (Proton's
# wine directly); LAYOUT set first; KEYS as X keycodes (a+b holds a). Prints notepad's LC_ALL and saves a
# screenshot of the window in runs/LABEL/np.png; then stops the prefix's wine processes.
S=${GRIM_TEST_DIR:?}; export DISPLAY=:$1; MODE=$2; L=$3; LABEL=$4; shift 4
P="${GRIM_PROTON:-$HOME/.local/share/Steam/steamapps/common/Proton Hotfix}"
mkdir -p $S/runs/$LABEL; setxkbmap $L 2>/dev/null
xdpyinfo >/dev/null 2>&1 || { echo "display not reachable"; exit 1; }
if [ $MODE = proton ]; then
  env -u WAYLAND_DISPLAY PULSE_SINK=${GRIM_SINK:-grim_mute} STEAM_COMPAT_DATA_PATH=$S/compat STEAM_COMPAT_CLIENT_INSTALL_PATH=$HOME/.local/share/Steam SteamAppId=650670 SteamGameId=650670 \
    nice -n 19 ionice -c 3 timeout -s KILL 40 python3 "$P/proton" waitforexitandrun 'C:\windows\syswow64\notepad.exe' >$S/runs/$LABEL/out 2>&1 &
else
  env -u WAYLAND_DISPLAY PULSE_SINK=${GRIM_SINK:-grim_mute} WINEPREFIX=$S/compat/pfx nice -n 19 ionice -c 3 timeout -s KILL 40 "$P/files/bin/wine" 'C:\windows\syswow64\notepad.exe' >$S/runs/$LABEL/out 2>&1 &
fi
for i in $(seq 100); do W=$(xdotool search --name Notepad 2>/dev/null | head -1); [ -n "$W" ] && break; sleep 0.2; done
sleep 1.5; xdotool windowactivate --sync $W; xdotool windowsize $W 900 300; xdotool windowmove $W 0 0; sleep 0.5
for p in $(pgrep -x notepad.exe); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -q "^WINEPREFIX=$S/compat/pfx" && echo "notepad $p: $(tr '\0' '\n' </proc/$p/environ | grep -E '^LC_(ALL|CTYPE)=' | tr '\n' ' ')"; done
for k in "$@"; do case $k in *+*) a=${k%+*}; b=${k#*+}; xdotool keydown $a; sleep 0.03; xdotool keydown $b; sleep 0.08; xdotool keyup $b; sleep 0.03; xdotool keyup $a; sleep 0.2;; *) xdotool keydown $k; sleep 0.08; xdotool keyup $k; sleep 0.2;; esac; done
sleep 1; import -window root -crop 900x300+0+0 $S/runs/$LABEL/np.png
WINEPREFIX=$S/compat/pfx "$P/files/bin/wineserver" -k; sleep 3
