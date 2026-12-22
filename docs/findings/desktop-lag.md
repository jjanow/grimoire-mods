# Desktop check of music-fix and the in-game lag (s7, 2026-12-07)

Measured on one desktop (KDE Wayland, 240 Hz): a 3440×1440 monitor at scale 1. Steam (Flatpak), Proton Hotfix
11.0-100, the real prefix (built-in `dm*.dll`, no `gm.dls`). The loader was installed with the manager
(`grimoire-mods install`) and the launch option set by `install --set-launch-option`: the manager does not replace
another launch option, so the old `dm*=d` value was cleared by hand first, with Steam closed. That was the first
time the manager wrote a real `localconfig.vdf`. Only the one line changed, and the backup was written.

The install's `mods\loader.log` keeps every run (it appends); the numbers are copied here.

## What the user saw

- **music-fix works.** Music starts once per screen change (5 `PlaySegment`s in 100 s), with no restart storm and
  no `Sleep(200)` per frame. CPU is fine.
- **Music heard:** a tune during the splash screen (the flying baby), a short jingle when Quick Start begins, and
  music on "quit without saving" in the system menu. The same splash and Quick Start sounds played with
  `dm*=d` (DirectMusic off, log: "performance not created, hr 0x80040154"), so these are sound files played over
  DirectSound, not the DirectMusic score. The score itself is probably still silent under Wine `[?]` (no
  instrument download, as on the rig).
- **Offset:** only on the main menu, and only below the buttons: a button reacts up to 10–20 px below its
  drawn bottom edge. One pointer is visible (the game's own). In-game it doesn't occur. That's the menu buttons'
  hit boxes in the original game, not a coordinate mapping. The +655,+255 offset of the headless rig does not
  occur on the real desktop: it came from rootful Xwayland's mode emulation on the rig.
- **Lag:** on the main menu only while the mouse is over a button (moving over the rest of the screen feels
  fine). After Quick Start, laggy everywhere on the screen. Same with the pace off and with DirectMusic off,
  so neither music-fix's pace nor music playback causes it. In the last run (pace 60, DirectMusic on, selftest
  on) the user found it much worse than the run before `[?]` (not explained; it may be the run-to-run spread).

## Runs

| Run | Launch option | Pace | Result |
|---|---|---|---|
| 1 | `version=n,b` | 60 | music-fix OK, lag in game |
| 2 | `version=n,b` | 0 | lag the same; 40 000–400 000 pump passes a second in every screen |
| 3 | `version=n,b;dm*=d` | 60 | lag the same or slightly better; 37–45 passes a second |
| 4 | `version=n,b`, selftest with blit timing | 60 | numbers below; lag felt worse |

## Where the time goes (run 4)

`selftest` now times the game's two screen blits, gdi32 `SetDIBitsToDevice` and `StretchDIBits` (import hooks),
and sums `Sleep` time. Only `SetDIBitsToDevice` is used, always for the full 1025×769 screen (from a 1025×804 DIB).
Per 10 s:

| Phase | Blits/s | Avg ms | Max ms | Share of the time in blits | Pump passes/s | Time in paced waits |
|---|---|---|---|---|---|---|
| Loading (before the menu) | 350–495 | 1.6–1.9 | 23 | **65–79 %** | (no pump) | — |
| Main menu | 53–179 | 1.9–4.6 | 22 | 24–34 % | 32–46 | 16–29 % |
| Quick Start messages | 31–36 | 3.0–4.2 | 23 | 11–13 % | 42–48 | 21–30 % |
| Exploring | 58 | 5.0 | 22 | 29 % | 50 | 10 % |

`Sleep`: only the 200 ms music restart, once per screen change. Nothing else sleeps.

Reading:
- **In game the game is busy, not waiting.** Exploring: 50 passes a second, 10 % of the time in the pace's
  waits, so each pass takes about 18 ms of the game's own work, 5 ms of it in the blit (up to 22 ms). With the
  pace off the pump ran 60 000+ times a second there, so the screen work isn't done every pass: it is done
  on a schedule or when something changed, and each such frame costs ~15–20 ms `[?]` (which routine is not
  traced). That caps the frame rate near 50 whatever the pace, and the 22 ms blit spikes come on top. The
  debug build (run-time checks, no optimisation; PLAN 2.4) is the main suspect for the 13 ms outside the blit.
- **Main menu:** hovering a button triggers redraws (blit rate up to 179 a second), each a full-screen blit:
  that's the lag over buttons.
- **Loading:** the loading screen blits the full screen ~500 times a second, which is 65–79 % of the loading
  time between "Initialize Input Devices" and the menu. Redrawing the bar at most ~30 times a second could cut
  most of that (PLAN 2.5, fast-load) `[?]` until the routine is found.

## Next steps

1. Profile one in-game frame: what the ~13 ms outside the blit is (debug checks, Fastgraph drawing, the cursor).
   PLAN 2.4's cheap global patches (`_RTC_CheckEsp` to `ret`, skip the 0xCC stack fills) are the first thing to
   measure against these numbers.
2. Blit cost: 5 ms average for a 1025×769 16-bit blit to Wine's X11 driver on Xwayland; the 22 ms spikes look
   like waits for the X server `[?]`. Compare windowed vs fullscreen, and Proton versions.
3. Loading-screen blits (fast-load).
