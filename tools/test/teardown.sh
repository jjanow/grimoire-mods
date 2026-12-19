#!/bin/bash
# usage: teardown.sh N -- stops what kwin.sh N started, by PID, in order: metacity, Xwayland, kwin_wayland (child of
# the dbus-run-session in kwin-N.pid; never `pgrep -x kwin_wayland`, which also finds the real session's KWin),
# dbus-run-session, then every process still holding the private XDG_RUNTIME_DIR (the private bus's dbus-daemon and
# anything it started). Stop the game and its wineserver first.
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR}
N=${1:?usage: teardown.sh DISPLAY_NUMBER}
R=$S/xdg-run-$N
stop() { [ -n "$1" ] && kill -0 "$1" 2>/dev/null && { kill "$1"; for i in $(seq 50); do kill -0 "$1" 2>/dev/null || return; sleep 0.1; done; kill -9 "$1"; }; }
stop "$(cat $S/metacity-$N.pid 2>/dev/null)"
stop "$(cat $S/xwl-$N.pid 2>/dev/null)"
D=$(cat $S/kwin-$N.pid 2>/dev/null)
if [ -n "$D" ]; then for c in $(pgrep -P "$D"); do stop "$c"; done; stop "$D"; fi
for p in /proc/[0-9]*; do
  { tr "\0" "\n" <"$p/environ"; } 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$R" && { echo "stopping ${p#/proc/} $(cat $p/comm)"; stop "${p#/proc/}"; }
done
mount | grep -q "/run/user/$(id -u)/doc" || { echo "doc portal mount missing: restarting xdg-document-portal"; systemctl --user restart xdg-document-portal; }
# Report only, after all cleanup (never aborts a teardown): crashes since this rig started. coredumpctl is
# user-wide, so a line here can be another session's; the rig's own are kwin, Xwayland, metacity, portals, ksecretd.
T0=$(stat -c %Y "$S/kwin-$N.pid" 2>/dev/null)
if [ -n "$T0" ] && command -v coredumpctl >/dev/null; then
  C=$(coredumpctl list --since "@$T0" --no-legend --no-pager 2>/dev/null | grep -v "^No coredumps")
  [ -n "$C" ] && { echo "note: coredumps since the rig started (check they are not the rig's):"; echo "$C"; }
fi
echo "teardown of :$N done"
