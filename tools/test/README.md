# Test rig (s1 scratch versions)

Saved as used in s1 to trace the music stall. The shell scripts read the scratch folder from `GRIM_TEST_DIR`
(holding `game/`, a copy of the install; `compat/`, an empty compat-data folder; `tools/`, these scripts). Still
rough; tidy before wider use.

- `kwin.sh N` — headless `kwin_wayland --virtual` in its own `dbus-run-session` (its built-in Xwayland did not start;
  s1 ran `Xwayland :N -geometry 3440x1440` on its socket by hand, then `metacity --replace` with `CANBERRA_DRIVER=null`).
- `run.sh N SECS LABEL [ENV=...]` — scratch game copy on its own Xvfb under Proton Hotfix (no 1024x768 mode there).
- `run_on.sh N SECS LABEL [ENV=...]` — same on an existing display (the Xwayland above).
- `glide.py DISPLAY ax ay bx by HZ SECS` — XTEST pointer glide at a set rate.
- `track2.py DISPLAY 0 0 0 0 0 mask`, then `track2.py DISPLAY HZ ax ay bx by` — glide and track the game's yellow cursor.
- `flood.py DISPLAY HZ SECS` — raw motion flood.
