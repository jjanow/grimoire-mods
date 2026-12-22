# Where a frame's time goes under Proton, and the fast-blit fix (s8, 2026-12-07)

Follows [desktop-lag.md](desktop-lag.md), which found the in-game lag is the game's own frame cost (~50 frames a
second at most on the user's desktop, ~13 ms of work plus a ~5 ms blit per frame) and not music-fix.

## Method

`perf record` on the game's Wine process (needs root here: `kernel.perf_event_paranoid` is 4) while walking after
Quick Start, 20 s at 1999 Hz, on the headless rig (`kwin.sh` at 3440×1440, game fullscreen at an emulated
1024×768, Proton Hotfix 11.0, music-fix on with the pace at 60). Script: `tools/test/prof.sh N LABEL [SECS]
[TOML]` (the route of `route.sh` plus perf; `perf report -i runs/LABEL/perf.data --sort dso,sym`). Wine loads the
exe at its preferred base, so exe samples show as addresses (perf lists them as `[JIT]`, from Wine's perf map);
they were mapped to functions with Ghidra (import the whole PE: a load that takes only its DOS stub is no use for this
exe). `--call-graph fp` works too (the debug build keeps frame pointers).

## Finding: Wine's fullscreen scaling stretch

Walking, before the fix: **56 % of all samples in `halftone_888` (Wine's `win32u.so`)**, 2 % in
`x11drv_surface_flush`, 2 % `convert_to_8888`. The game's own code was 21 % (`_RTC_CheckEsp` alone 5 %).

Cause, from Proton's Wine source (`ValveSoftware/wine`, branch `proton_11.0`, `dlls/win32u/dce.c`,
`scaled_surface_flush`): the game asks for a 1024×768 mode; Wine emulates it, so the monitor keeps its real
resolution and reports a raw DPI of 96 × real / emulated (`monitor_get_dpi` in `sysparams.c`). The game's window
(96 DPI, not DPI-aware) then gets a *scaled* window surface, and every flush stretches the dirty area up to the
monitor with `STRETCH_HALFTONE`, on the game's own thread. There is no setting to turn that off or pick a cheaper
filter. The flush runs inside the message wait (`MsgWaitForMultipleObjectsEx`, music-fix's pace), which is why
music-fix's paced waits ran 20–23 ms instead of 16.7 ms (PLAN 2.1 `[?]`, now explained).

The game draws each frame into an **8-bit DIB with a 256-colour table** (1152×804, bottom-up; earlier notes said
16-bit, wrong) and copies the full 1025×769 screen to the window with `SetDIBitsToDevice` every frame, whether
anything changed or not. So the whole screen was stretched every frame, ~50–60 times a second, and on the loading
screen ~1 200 times a second.

## The fix: `mods/fast-blit` (on by default)

Hooks the game's `SetDIBitsToDevice` import, keeps a copy of what was sent, compares each new frame with it and
passes the original call only the bounding box of what changed (nothing when nothing changed). Wine's dirty area
is a single bounding rectangle per flush anyway, so one box per frame loses nothing. Details:
- The copy is keyed on the DIB (address, size, format) and where it sits on the window, not on the rectangle, so
  calls for any part of the DIB compare against one copy. Per memory row it records which columns are known to
  match the window; anything outside that is sent whole the first time.
- A change in the colour table (a palette fade) sends the frame whole. Seen: 24-frame fades at the splash and the
  menu.
- Every `BeginPaint` and any `TextOutA` / `StretchDIBits` on the window force the next frame whole (stats line
  `repaints N`, `other drawing on the window N`). None of these happened in the walking routes. Until s12 a
  `BeginPaint` the game had asked for itself (`InvalidateRect`) did not: but that is what the game does when it is
  reactivated after alt-tab, once the window's image is gone, and the frame it then redraws equals our copy, so
  nothing was sent and the screen stayed black except where the pointer made the game redraw (user's desktop, s12;
  reproduced on the rig by focusing another full-screen window, then the game again; fixed and checked there at
  the main menu and while exploring).
- Anything else (other pixel formats, palette-index colours, top-down DIBs, partial scan lines) passes through.
- `stats_secs = N` logs frames full / partial / unchanged and the share of pixels sent.

### Results (rig, same route, A/B in one sitting)

| | fast-blit off | fast-blit on |
|---|---|---|
| CPU samples while walking (20 s) | 20 276 | 8 847 (−56 %) |
| `halftone_888` share | 56 % | 18 % |
| Main-loop passes a second while walking | 40–41 | 58–59 (the pace's 60) |
| Pixels sent per frame while walking | 100 % | 8–14 % (the 3D view's scrolling sky changes every 33 ms) |
| Loading screen blits | ~1 200/s, all full | ~1 200/s, 99.6 % unchanged and skipped |
| `grimoire.log` "Main Menu Display" | 33.3 s | 7.0–7.2 s |
| Launch to the main menu loop (wall) | 36.2 s | 21.1 s |

The `grimoire.log` times are not reliable across runs (see [startup.md](startup.md)); the wall times are the
measure. "Creating lookup array for all text narrative" went from ~21 s to ~4.5 s: that phase was mostly the loading
screen's blits being stretched, not the text work.

The picture: end-of-route screenshots look the same. On a static main menu after hovering over the buttons,
on vs off differ in 20 148 of 4.95 M screen pixels, almost all by less than 2 %; 161 pixels differ more (up to
47/255), as single dots along the edges of rectangles that were updated alone: Wine's halftone filter treats the
edge of each stretched rectangle on its own. They go away when that area is redrawn. Not visible at a normal
glance `[?]` (to be confirmed on the user's desktop).

## What is left of a frame (walking, fast-blit on)

About 3.6 ms of CPU per frame at 58 frames a second (21 % of one core). The rest of the 17 ms is the pace's wait.
In the game's code: `_RTC_CheckEsp` 0x62B276 ~13 % of the remaining samples; 0x616EB0 ~12 %, the 3D view's
scrolling sky layer (copies a 540×450 layer each frame with a modulo per pixel, and advances the scroll every
33 ms of `GetTickCount`); 0x60D770 ~9 %, a `GetTickCount` wrapper called very often. None of these limit the frame
rate any more, so PLAN 2.4's debug-build patches are no longer needed for the lag; they could still cut CPU use. s47 re-measured this and
cut it: "CPU trim" below.

## CPU trim (s47, PLAN 2.4): `mods/cpu-trim`

Re-measured with every mod at its default (fit-screen on, fast-blit on, music-fix's pace at 60), Proton Hotfix
11, the headless rig. `tools/test/prof.sh` (rewritten for the current calibration): launch, Quick Start, the
opening messages, 10 s standing still, then 20 s of `perf record` while walking two steps forward and two back
from the Quick Start square (3,12) (all real steps; north of (3,9) the party bumps into trees, which is another
wait, 0x5980A0), then 8 rounds of the move keys held. CPU % is the game process's user+system time over each
phase (100 % = one core). Every leg ran from one DLL, toggled by settings only, three rounds in shuffled order.
A random encounter during a run shows as play mode 2 at the end; those numbers are marked.

### Where the time went (walking, all mods at default, before)

| Share of the game's samples | |
|---|---|
| Wine's PE side at 0x7B2E…/0x7B33… (perf map), called from the step waits | ~62 % |
| the sky layer 0x616EB0 (the `idiv` at 0x617013 alone 10.5 %) | 12.3 % |
| Proton's unix side | ~11 % |
| the rest of the exe | ~7 % |
| `_RTC_CheckEsp` 0x62B276 | 0.7–0.9 % |

A call-graph run (`PERF_ARGS="--call-graph fp"`) put the 0x7B… samples under the clock waits at 0x5981BD (the
bump wait, 62 ms) and 0x59882D (the forward step's frame wait). s8's "13 % `_RTC_CheckEsp`, 9 % `GetTickCount`
wrapper" was a bucketing of the exe's own samples only; of all the game's samples the stack check is under 1 %.

### The waits: what the game does

The game times its pauses by spinning on its clock 0x60D770 (`GetTickCount` through the import table; every
caller goes through the thunk 0x407680, 154 call sites): `call 0x407680; cmp [ebp+d], eax; jbe out; jmp back`
or `cmp eax, [ebp+d]; jae out; jmp back`, nothing else in the loop. A scan of .text for the call followed by
those bytes finds 26 such loops (12 bytes with an 8-bit displacement, 15 with a 32-bit one): the loading screen
0x4CA6BE/0x4CA991 (deadlines skip-intro cuts), the moves 0x597FFD, 0x5981B8 (the bump) and the six
step/turn/side-step frame waits 0x598602..0x598B7B (smooth-turn's deadlines), and 0x4E0A57, 0x570FD9..0x58BA5E
and 0x5E0066..0x5E08F9 in routines not decoded `[?]` (none of the 26 ran during a fight on the rig, below). Six more loops (0x5705C5, 0x5706F3, 0x58720C, 0x587392,
0x588517, 0x5A2027) call something else on each pass and are left alone. No branch in the exe targets the
inside of any of the 26 (checked against every direct jump and call in an objdump of .text), and the code
after each exit reads neither the flags nor EAX before setting them again.

**The clock under Proton is a ~16 ms tick, not a 1 ms clock.** A small test program in the same prefix
(`GetTickCount` polled for 100 ms) saw steps of 16, 16, 16, 4, 13, 16, 16 ms (and an odd 1 or 7): the value
follows Windows' ~15.6 ms tick, with an occasional update in between. `Sleep(n)` there is accurate (n ms plus
0.06–0.15 ms). A first attempt that slept "until 1 ms before the deadline" from the clock's apparent rate
overslept by ~16 ms per wait for that reason (all waits late). smooth-turn's premise (s15: "Wine's
`GetTickCount` counts single milliseconds", turns over in under 20 ms) may no longer hold under this Proton
`[?]`; it was not re-checked here. Closed s50 (the user found nothing wrong); no change.

### `sleep_waits` (on): read the clock once a millisecond

Each of the 26 loops becomes `push dword [ebp+d]; call wait_until` plus a 4-byte NOP (each site's bytes
checked; a site that differs is left spinning and the log says how many sleep: "26 of 26"). `wait_until` reads
the game's own clock (the thunk, so fast-combat's faster combat clock counts) and sleeps 1 ms between readings,
returning the first reading at or past the deadline in EAX, as the loop did. With a ~16 ms tick the reading it
returns is the one the spin would have seen; it sees it at most ~1.2 ms later in real time, and the game's next
deadline (that reading plus N) is the same. Only under Wine (Windows' `Sleep(1)` depends on the timer period and
can't be tested here). A panic falls back to the spin.

Timing check, `stats_secs = 5` with `spin_waits_for_stats = true` (the same patch, spinning like the game) against
the sleeping version, walking:

| | spin (as the game) | sleep |
|---|---|---|
| walking: waits per 5 s, time in them | 120 in 1 181–1 227 ms | 120 in 1 174–1 248 ms |
| walking: frames shown per 5 s (fast-blit's count) | 172–201 | 173–206 |
| walking: music-fix pump passes per 5 s | 188–204 | 188–206 |
| turning and side-stepping (`Left`×4, `Right`×4, `q`, `e`, 6 rounds): waits per 5 s, time in them | 112 in 1 263–1 308 ms | 112 in 1 270–1 299 ms |
| clock reading past the deadline, mean (walking / turning) | 0.7–1.1 / 1.6–1.9 ms | 0.7–1.2 / 1.7–1.8 ms |
| real time from the deadline's reading to return, worst | ~0 (0–2 µs) | 1.16–1.20 ms |
| CPU while turning | 47 %, 47 % | 22 % (32 % in a run an encounter cut short) |

(One sleep leg and one spin leg each had a 6–7 ms worst gap in a 5 s window while the machine was busy.) With
`sky_copy` on as well, the time spent in the waits grows (120 waits in 1 377–1 431 ms) while the frames per 5 s
stay the same: the frame work before each wait got shorter, the deadlines did not move.

### `sky_copy` (on): the sky without a division per pixel

0x616EB0 (`this` in [ebp-4]) advances the scroll offset (+0xC9, `(x+1) % 540` every 33 ms of the clock), then
copies the 540×450 sky image (from +0x101 via 0x4DE910) onto the layer (the argument, via 0x4DE910): per row the
column starts at the offset and steps `(c+1) % 540` (an `idiv` per pixel), skipping colour 0. The mod hooks
0x616F6D (`mov dword [ebp-0x14], 0`, the row loop's start) with a stub that calls `sky_rows(src, layer, this)`
and goes on at the epilogue 0x61702B. `sky_rows` copies each row in two straight runs (source columns
0..540−off to off..540, the rest to 0..off), non-zero bytes only; an offset outside 0..540 or overlapping
buffers run the original arithmetic. Unit tests compare it with the original loop (`sky_rows_reference`) on
random data at offsets 0, 1, 2, 17, 269–271, 538, 539. The layer holds 540×450 bytes; the fast copy reads and
writes back every byte of it (a zero source byte rewrites the layer's own value), the game's loop writes only
the non-zero ones, which ends the same. On the rig `sky_check_frames = 300` ran the original
loop on a copy of the layer for 300 live frames in each of three runs: 0 differed.

### Results (CPU % of one core; three rounds)

| leg | standing | walking (20 s, perf on) | move keys held | perf samples in 20 s |
|---|---|---|---|---|
| cpu-trim off | 12, 12, 12 | 77, 74*, 74* | 60, —*, —* | ~20 500 |
| `spin_waits_for_stats` (instrumented spin) | 12, 23†, 12 | 73*, 80, 77 | —*, 60, 61 | ~20 100–22 400 |
| `sky_copy` only | 10, 10, 11 | 74, 74, 74 | 59, 59, 60 | ~19 850 |
| `sleep_waits` only | 12, 14, 12 | 25*, 52, 41 | —*, 45, 31 | ~9 300–13 400 |
| both (the default) | 9, 9, 9 | 32, 32, 31 | 23, 23, 24 | ~8 500–9 300 |

\* a random encounter during or after the walk (the orders screen then waits for input). † the machine was busy.

- `sleep_waits` takes walking from ~75 % to ~45 % of a core and holding the keys from 60 % to ~38 %. Alone it
  is noisy: with the waits no longer filling every frame, how long the rest of a frame takes shows.
- `sky_copy` alone saves ~2 points standing and nothing visible while walking: there the time it saves was
  spent spinning in the next wait. With `sleep_waits` it is worth ~15 points (walking 45 → 32, held 38 → 23).
- Both together: walking 75 % → 32 %, keys held 60 % → 23 %, standing 12 % → 9 %; perf samples −56 %.

### Dropped

- **NOPing the `_RTC_CheckEsp` calls.** 7 622 call sites, all `cmp ebp/esi/edi, esp` + `call 0x62B276`
  (5 111 / 2 399 / 112; a byte scan and a linear disassembly agree; Ghidra lists 7 617 references). The callee is
  already `jnz; ret`. It is 0.7–0.9 % of the game's samples while walking, so at most about that much could be
  saved: not built.

### Not checked (CPU trim)

- Native Windows: `sleep_waits` stays off there (logged). Mac (Wine): same as Proton if its clock ticks the same.
- The user's desktop. A fight on the rig with both on (`fight.sh`): round 1 took 14.7 s (s17: 12–18 s with
  fast-combat), the fight ended in victory; no `stats_secs` line was written during it, so none of the 26 waits
  seems to run in a fight with fast-combat on `[?]` (its waits are the loops that call something per pass). Closed s50 (the user found nothing wrong).

## Not checked

- The user's desktop (240 Hz, 3440×1440, same Proton): expected the same, since the stretch is the same code.
- Native Windows: the mode change is real there and no stretch happens; the mod still only skips unchanged areas.
