#!/bin/bash
# start an isolated headless kwin_wayland (own dbus) with Xwayland on :$1 at 3440x1440 (GRIM_RIG_SIZE=WxH for another size)
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR to a scratch folder holding game/, compat/, tools/}
N=${1:?usage: kwin.sh DISPLAY_NUMBER}
RIG_SIZE=${GRIM_RIG_SIZE:-3440x1440}; RIG_W=${RIG_SIZE%x*}; RIG_H=${RIG_SIZE#*x}
# Never the user's desktop (item 11 of agent-efficiency): rigs use :10 and up, and never the session's own display.
case $N in ""|*[!0-9]*) echo "display must be a number"; exit 1;; esac
[ "$N" -ge 10 ] || { echo "display :$N refused: rigs use :10 and up"; exit 1; }
D0=${DISPLAY#*:}; D0=${D0%%.*}; [ -n "$D0" ] && [ "$D0" = "$N" ] && { echo "display :$N is this session's own display: refused"; exit 1; }
# Private XDG_RUNTIME_DIR: the private bus activates its own xdg-document-portal, which must not mount over the
# real /run/user/UID/doc (stopping it unmounted that and broke every Flatpak app, Steam included, 2026-12-06).
R=$S/xdg-run-$N; mkdir -p "$R"; chmod 700 "$R"
[ -e /tmp/.X11-unix/X$N ] && { echo busy; exit 1; }
# Private bus with no activatable services: otherwise it starts xdg-desktop-portal-kde, ksecretd and the like,
# which abort without a real session and fill the user's tray with crash notifications (s4).
mkdir -p "$S/dbus-empty"
sed 's#<standard_session_servicedirs */>#<servicedir>'"$S"'/dbus-empty</servicedir>#' /usr/share/dbus-1/session.conf >"$S/dbus-session-$N.conf"
env -u DISPLAY -u WAYLAND_DISPLAY XDG_RUNTIME_DIR="$R" KWIN_COMPOSE=Q CANBERRA_DRIVER=null nice -n 19 dbus-run-session --config-file="$S/dbus-session-$N.conf" -- kwin_wayland --virtual --no-lockscreen --no-global-shortcuts --socket grimtest-$N --xwayland --xwayland-display :$N --width ${RIG_W} --height ${RIG_H} >$S/kwin-$N.log 2>&1 &
echo $! > $S/kwin-$N.pid
# kwin's own --xwayland does not come up (s1, s3): start Xwayland on its socket by hand, then metacity (the game
# window gets no input without a window manager).
for i in $(seq 100); do [ -e "$R/grimtest-$N" ] && break; sleep 0.2; done
env -u DISPLAY XDG_RUNTIME_DIR="$R" WAYLAND_DISPLAY=grimtest-$N nice -n 19 Xwayland :$N -geometry ${RIG_W}x${RIG_H} >$S/xwl-$N.log 2>&1 &
echo $! > $S/xwl-$N.pid
for i in $(seq 100); do DISPLAY=:$N xdpyinfo >/dev/null 2>&1 && break; sleep 0.2; done
env -u WAYLAND_DISPLAY DISPLAY=:$N CANBERRA_DRIVER=null nice -n 19 metacity --replace >$S/metacity-$N.log 2>&1 &
echo $! > $S/metacity-$N.pid
DISPLAY=:$N xdpyinfo | grep -E 'dimensions|depth of root'; DISPLAY=:$N xrandr | head -5
# Teardown (by PID, in this order): metacity, Xwayland, kwin_wayland (`pgrep -P` of the dbus-run-session PID in kwin-N.pid; never `pgrep -x kwin_wayland`, which also finds the real session's KWin; its environ is not
# readable), then dbus-run-session and the private bus's dbus-daemon and xdg-* portals: the processes whose
# XDG_RUNTIME_DIR is $R. Then check `mount | grep /run/user/$(id -u)/doc`.
