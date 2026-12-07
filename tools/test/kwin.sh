#!/bin/bash
# start an isolated headless kwin_wayland (own dbus) with Xwayland on :$1 at 3440x1440
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/, tools/}
[ -e /tmp/.X11-unix/X$N ] && { echo busy; exit 1; }
env -u DISPLAY -u WAYLAND_DISPLAY KWIN_COMPOSE=Q CANBERRA_DRIVER=null nice -n 19 dbus-run-session -- kwin_wayland --virtual --no-lockscreen --no-global-shortcuts --socket grimtest-$N --xwayland --xwayland-display :$N --width 3440 --height 1440 >$S/kwin-$N.log 2>&1 &
echo $! > $S/kwin-$N.pid
for i in $(seq 100); do DISPLAY=:$N xdpyinfo >/dev/null 2>&1 && break; sleep 0.2; done
DISPLAY=:$N xdpyinfo | grep -E 'dimensions|depth of root'; DISPLAY=:$N xrandr | head -5
