#!/bin/bash
# winrdp-stop.sh N XVFB_PID XFREERDP_PID -- stop what winrdp.sh N started (by PID). Log the Windows session off
# with `ssh HOST logoff SESSION_ID` (query user shows it).
N=${1:?usage: winrdp-stop.sh N XVFB_PID XFREERDP_PID}
for p in "${3:-}" "${2:-}"; do [ -n "$p" ] && kill "$p" 2>/dev/null; done
sleep 1; [ -e /tmp/.X11-unix/X$N ] && echo "display :$N still there" || echo "winrdp :$N stopped"
