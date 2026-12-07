# Test rig (s1 scratch versions)

Saved as used in s1 to trace the music stall. The shell scripts read the scratch folder from `GRIM_TEST_DIR`
(holding `game/`, a copy of the install; `compat/`, an empty compat-data folder; `tools/`, these scripts). Still
rough; tidy before wider use.

- `kwin.sh N` — headless `kwin_wayland --virtual` in its own `dbus-run-session` with a private `XDG_RUNTIME_DIR`,
  with a bus that has no activatable services (KDE's portal and ksecretd crash-loop there otherwise), then `Xwayland :N -geometry 3440x1440` on its socket (kwin's own Xwayland does not come up) and `metacity`. PIDs in
  `$GRIM_TEST_DIR/{kwin,xwl,metacity}-N.pid`; teardown order in the script.
- Keep `GRIM_TEST_DIR` short (e.g. a symlink in /tmp): the Wayland socket path under it must stay below 108 bytes,
  or kwin and Xwayland fail to start (s5, from a worktree path).
- `teardown.sh N` — stops what `kwin.sh N` started, by PID (metacity, Xwayland, kwin, the private bus and whatever
  still holds its runtime dir). Stop the game and its wineserver first.
- `run.sh N SECS LABEL [ENV=...]` — scratch game copy on its own Xvfb under Proton Hotfix (no 1024x768 mode there).
- `run_on.sh N SECS LABEL [ENV=...]` — same on an existing display (the Xwayland above).
- `glide.py DISPLAY ax ay bx by HZ SECS` — XTEST pointer glide at a set rate.
- `track2.py DISPLAY 0 0 0 0 0 mask`, then `track2.py DISPLAY HZ ax ay bx by` — glide and track the game's yellow cursor.
- `flood.py DISPLAY HZ SECS` — raw motion flood.
- `gclick.sh N X Y [BUTTON] [PAUSE]` — a held click at game pixels, calibrated s10 (image at 1.334x from
  (1037,206), cursor +446,+149). Screenshot of the game image: `import -window root -crop 1366x1025+1037+206
  -resize 1024x768!`. The older `click.sh` offsets no longer match the rig (s10).
- `click.sh N X Y [PAUSE]` — a held (0.12 s) left click at game-image coordinates (screenshot crop
  `1300x980+1070+229`), corrected for the rig's cursor offset. Instant `xdotool click`s are often missed.
- `route.sh N LABEL FPS` — scripted run with music-fix's pace at FPS and per-site pump stats: menu, Quick Start,
  messages, walking; used for the pace on/off comparison (s6). Combat comes from random encounters; at the orders
  screen, click a character's round action icon, then an option that lights up under the pointer.
- `prof.sh N LABEL [SECS] [TOML]` — the `route.sh` route with `perf record` (sudo) on the game while walking;
  TOML is appended to the settings (other mods' tables). `perf report -i runs/LABEL/perf.data --sort dso,sym`;
  exe addresses show as `[JIT]` (s8, `docs/findings/frame-cost.md`).
- `key.sh KEY [PAUSE]` — a held key press on the game window (display `GRIM_DISPLAY`, default 41).
- `shot.sh OUT.png` — the game image as 1024x768 (same calibration as `gclick.sh`). Click targets for the
  exploring screen (icons, portraits, action icon) are listed in `docs/re/escape-back.md` (s11).
