#!/bin/bash
# rigstart.sh N SPOT [mod.key=value ...] -- start the rig on display :N and bring the game to SPOT (s56, item 2.39).
#
# SPOT: menu (main menu), explore (Quick Start, opening messages cleared), creation (Library -> CREATE: CHOOSE RACE,
# the first step), fight (the orders screen of a random encounter; the next one starts a step after it ends), tabernacle
# (Quick Start party inside the Tabernacle of Music, by console WARP), shop (NPC 4's BUY ITEM list, for Agatha),
# levelup (Zoltan's level-up, review screen in level-up mode).
# No saves: the spots come from Quick Start plus the selftest mod (`encounter_every_step`, `shop_npc`,
# `levelup_test`) and the console, so the kit holds no game data.
#
# GRIM_TEST_DIR: the lane's scratch folder (a short /tmp symlink to /tmp/grimoire-<session>-<lane>/,
# for the Wayland socket length; not on the SSD, s60). Made on first use: game/ (a copy of the install, without its mods folder),
# compat/ (its own prefix), tools -> this folder. The real install and prefix are only read.
# GRIM_DLL: the version.dll to run (default: the repo's i686 release build). Settings: the manager's
# default-config with the selftest mod on, plus the spot's settings and the mod.key=value arguments
# (e.g. game-fixes.unlimited_bonus_rolls=true; text values quoted as TOML: 'lethal-blow.tuning_targets="foes"',
# a bare word breaks the whole file and no mod loads); written to game/mods/grimoire-mods.toml at every start.
# GRIM_REBASE: a hex load address for the copy's exe (e.g. 1000000), to test the mods with the exe moved as Windows
# may move it (loader.log: "exe loaded at 0x1000000"); unset, the exe stays at 0x400000.
# GRIM_SINK: the null sink (default grim_rig<N>, made if missing). GRIM_SECS: the game's lifetime (default 3600).
#
# Prints one line `RIG display=:N game=PID kwin=... xwl=... metacity=... sink=... spot=...`, also kept in
# $GRIM_TEST_DIR/rig-N.env, and a screenshot of the spot in runs/rig-N-SPOT.png. Stop everything with rigstop.sh N.
set -u
S=${GRIM_TEST_DIR:?set GRIM_TEST_DIR (a short /tmp symlink to the lane scratch folder on the disk)}
N=${1:?usage: rigstart.sh N SPOT [mod.key=value ...]}; SPOT=${2:?spot: menu explore creation fight tabernacle shop levelup}
shift 2
case $SPOT in menu|explore|creation|fight|tabernacle|shop|levelup) ;; *) echo "unknown spot $SPOT"; exit 2;; esac
HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../.." && pwd)
INSTALL=${GRIM_INSTALL:-$HOME/.local/share/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar}
DLL=${GRIM_DLL:-$REPO/target/i686-pc-windows-gnu/release/version.dll}
MANAGER=$REPO/target/release/grimoire-mods
export GRIM_SINK=${GRIM_SINK:-grim_rig$N} GRIM_DISPLAY=$N
say() { echo "rigstart: $*" >&2; }
[ -f "$DLL" ] || { say "no DLL at $DLL (cargo build --release --target i686-pc-windows-gnu -p grim-proxy)"; exit 1; }
[ -x "$MANAGER" ] || { say "no manager at $MANAGER (cargo build --release -p grim-manager)"; exit 1; }

# Scratch copy (once). Only the game's own files: the install's mods folder holds the user's settings and logs.
mkdir -p "$S/runs" "$S/compat"
if [ ! -f "$S/game/Grimoire.exe" ]; then
  mkdir -p "$S/game/mods"
  for f in Grimoire.exe BUNDLE-Z.RSF game.cfg fast.qst; do cp -- "$INSTALL/$f" "$S/game/$f"; done
fi
[ -e "$S/tools" ] || ln -s "$HERE" "$S/tools"
# Before the DLL copy: overwriting the DLL a running game has loaded kills it without a log line (s62).
# Our game only: match this copy's prefix (other lanes and sessions run games too).
ourgame() { for p in $(pgrep -x Grimoire.exe); do
  tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -qx "WINEPREFIX=$S/compat/pfx/\?" && echo $p; done | head -1; }
[ -n "$(ourgame)" ] && { say "this copy's game is already running ($(ourgame)); rigstop.sh $N first"; exit 1; }
# Resource guard (s69: an earlier run coincided with the OOM killer taking the user's Steam). Every Grimoire.exe on
# the machine counts, any session's; GRIM_MAX_GAMES (default 3, s71) and GRIM_MIN_MEM_GB (MemAvailable, default 6).
NG=$(pgrep -cx Grimoire.exe); MEMGB=$(awk '/^MemAvailable:/ {print int($2/1048576)}' /proc/meminfo)
[ "$NG" -ge "${GRIM_MAX_GAMES:-3}" ] && { say "$NG game(s) already running (cap ${GRIM_MAX_GAMES:-3}); wait for the other rig to stop"; exit 3; }
[ "$MEMGB" -lt "${GRIM_MIN_MEM_GB:-6}" ] && { say "only ${MEMGB} GB available (floor ${GRIM_MIN_MEM_GB:-6}); not starting"; exit 3; }
cp -- "$DLL" "$S/game/version.dll"
# GRIM_REBASE=HEX: the copy's exe rebased there, so Wine loads it away from 0x400000 as Windows may (issue 4);
# unset: back at 0x400000 (a no-op for a copy never rebased). After the running-game check, as for the DLL.
python3 "$HERE/rebase_exe.py" "$S/game/Grimoire.exe" "${GRIM_REBASE:-400000}" >/dev/null || { say "rebase failed"; exit 1; }

# Settings.
# fast-combat's stop_on_danger waits for Enter, which would hang scripted fights: off unless an argument asks.
SETS=("selftest.enabled=true" "fast-combat.stop_on_danger=false" "fast-combat.stop_on_lost_gear=false")
case $SPOT in
  fight) SETS+=("selftest.encounter_every_step=true");;
  shop) SETS+=("selftest.shop_npc=4");;
  levelup) SETS+=("selftest.levelup_test=true");;
esac
"$MANAGER" default-config | python3 -I "$HERE/rigset.py" "${SETS[@]}" "$@" >"$S/game/mods/grimoire-mods.toml" || exit 1

# Display: ours if kwin.sh N already ran here, else start it (refuses a display that is taken).
if ! { [ -f "$S/xwl-$N.pid" ] && kill -0 "$(cat "$S/xwl-$N.pid")" 2>/dev/null; }; then
  [ -e /tmp/.X11-unix/X$N ] && { say "display :$N is taken by someone else; pick another"; exit 1; }
  bash "$HERE/kwin.sh" "$N" >"$S/runs/kwin-$N.out" 2>&1
fi
DISPLAY=:$N xdpyinfo >/dev/null 2>&1 || { say "display :$N not reachable"; exit 1; }


X() { DISPLAY=:$N xdotool "$@"; }
click() { bash "$HERE/fsclick.sh" "$@"; }
keys() { bash "$HERE/keys.sh" "$@"; }
mode() { sudo -n python3 -I "$HERE/mem.py" "$G" mode 2>/dev/null; }

L=$S/game/grimoire.log; M0=$(stat -c %Y "$L" 2>/dev/null || echo 0); sleep 1
(cd "$S" && bash "$HERE/run_on.sh" "$N" "${GRIM_SECS:-3600}" "rig-$N" WINEDLLOVERRIDES="version=n,b" >/dev/null)
for i in $(seq 1200); do [ "$(stat -c %Y "$L" 2>/dev/null || echo 0)" -gt "$M0" ] && grep -q "Main Menu Display" "$L" && break; sleep 0.1; done
grep -q "Main Menu Display" "$L" 2>/dev/null || { say "no main menu after 120 s"; exit 1; }
G=$(ourgame); [ -n "$G" ] || { say "game not found"; exit 1; }
sleep 2; X windowactivate "$(X search --name GRIMOIRE | head -1)" 2>/dev/null

quickstart() { click 96 356; sleep 7; keys Return Return Return Return Return Return Return Return; sleep 1; }
console() { keys grave; sleep 0.5; local t=$1 k=() i c
  for ((i = 0; i < ${#t}; i++)); do c=${t:i:1}; [ "$c" = " " ] && k+=(space) || k+=("${c,,}"); done
  keys "${k[@]}"; sleep 0.3; keys Return; sleep 1; }

case $SPOT in
  menu) ;;
  creation) click 97 436; sleep 2; click 768 104 ;;
  explore) quickstart ;;
  fight) quickstart
    for i in $(seq 40); do [ "$(mode)" = 2 ] && break
      X keydown Up; sleep 0.4; X keyup Up; sleep 0.8; [ "$(mode)" = 2 ] && break
      keys Left; done
    [ "$(mode)" = 2 ] || say "no encounter after 40 tries (an area without random encounters?)";;
  tabernacle) quickstart; console SUPACHEETA; console "WARP 18 132"; keys Right; keys Up; sleep 2.5; keys Return;;
  shop) quickstart; X keydown ctrl; click 170 231; X keyup ctrl ;;
  levelup) quickstart; X keydown shift; click 850 45; X keyup shift ;;
esac
X mousemove 10 10; sleep 1.5
bash "$HERE/fsshot.sh" "$S/runs/rig-$N-$SPOT.png" 2>/dev/null
LINE="RIG display=:$N game=$G kwin=$(cat "$S/kwin-$N.pid") xwl=$(cat "$S/xwl-$N.pid") metacity=$(cat "$S/metacity-$N.pid") sink=$GRIM_SINK spot=$SPOT shot=$S/runs/rig-$N-$SPOT.png"
echo "$LINE" | tee "$S/rig-$N.env"
