#!/bin/bash
# rigdir.sh SESSION LANE -- make a lane's scratch folder /tmp/grimoire-SESSION-LANE (marked by scratch-mk) and its
# short symlink /tmp/gSESSIONLANE, and print the GRIM_TEST_DIR line to use. `rigstop.sh N --clean` removes both
# (through scratch-rm, which only removes folders scratch-mk made). s60: lane scratch lives in /tmp, not on the SSD.
set -eu
SES=${1:?usage: rigdir.sh SESSION LANE (e.g. s61 frame)}; LANE=${2:?usage: rigdir.sh SESSION LANE}
case "$SES$LANE" in *[!A-Za-z0-9_-]*) echo "rigdir: SESSION and LANE: letters, digits, - and _ only" >&2; exit 2;; esac
NAME=grimoire-$SES-$LANE; DIR=/tmp/$NAME; LINK=/tmp/g${SES#s}$LANE
[ -e "$LINK" ] || [ -L "$LINK" ] && { echo "rigdir: $LINK already exists" >&2; exit 1; }
scratch-mk "$DIR" "$NAME" >/dev/null
ln -s -- "$DIR" "$LINK"
echo "export GRIM_TEST_DIR=$LINK"
