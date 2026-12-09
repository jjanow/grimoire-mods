#!/bin/bash
# dmloop_run.sh SECS ARGS... : dmloop.exe (built into $GRIM_TEST_DIR/harness) under Proton Hotfix in the scratch
# prefix $GRIM_TEST_DIR/compat, sound to $GRIM_SINK, on display :$GRIM_DISPLAY. EXE picks another build.
S=${GRIM_TEST_DIR:?}; SECS=$1; shift
P="${GRIM_PROTON:-$HOME/.local/share/Steam/steamapps/common/Proton Hotfix}/proton"
cd $S/harness
env -u WAYLAND_DISPLAY DISPLAY=:${GRIM_DISPLAY:?} PULSE_SINK=${GRIM_SINK:?} ALSOFT_DRIVERS=pulse \
  STEAM_COMPAT_DATA_PATH=$S/compat STEAM_COMPAT_CLIENT_INSTALL_PATH=$HOME/.local/share/Steam \
  SteamAppId=650670 SteamGameId=650670 WINEDEBUG=${WINEDEBUG:--all,err+all} \
  nice -n 19 ionice -c 3 timeout -s KILL $SECS python3 "$P" waitforexitandrun $S/harness/${EXE:-dmloop.exe} "$@"
