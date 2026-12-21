#!/bin/bash
# winrdp.sh N HOST USER -- open an RDP session to a Windows test machine on a private Xvfb display :N (never the
# user's screen), the password read from stdin. The session gives the game a desktop on that machine. Sound stays
# off (audio-mode 2). Prints the Xvfb and xfreerdp3 PIDs; winrdp-stop.sh N stops them.
# The RDP view on :N does not redraw reliably: take pictures with winshot.sh (from inside the session).
N=${1:?usage: winrdp.sh N HOST USER < password}; HOST=${2:?}; USER_=${3:?}
case $N in ""|*[!0-9]*) echo "display must be a number"; exit 1;; esac
[ "$N" -ge 10 ] || { echo "display :$N refused: use :10 and up"; exit 1; }
[ -e /tmp/.X11-unix/X$N ] && { echo "display :$N busy"; exit 1; }
command -v xfreerdp3 >/dev/null || { echo "needs xfreerdp3 (apt install freerdp3-x11)"; exit 1; }
LOG=${WIN_RDP_LOG:-/dev/null}
nice -n 19 Xvfb :$N -screen 0 1280x1024x24 -nolisten tcp >/dev/null 2>&1 &
XV=$!; sleep 1.5
DISPLAY=:$N setsid nice -n 19 xfreerdp3 /v:"$HOST" /u:"$USER_" /from-stdin:force /cert:ignore /size:1280x1024 \
  /bpp:24 /audio-mode:2 -clipboard /log-level:WARN <&0 >"$LOG" 2>&1 &  # <&0: a script's background job gets /dev/null as stdin otherwise
echo "WINRDP display=:$N xvfb=$XV xfreerdp=$!"
