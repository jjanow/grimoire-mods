# What happens between launch and the main menu, and the skip-intro mod (s8, 2026-12-07)

Addresses are virtual addresses at the preferred base 0x400000. Calls go through the incremental-link thunks
(0x40xxxx `jmp`s); the targets are named here.

## The startup routine 0x4CA380

One long routine (its log lines live in `grimoire.log`) sets up the game and shows two screens before it falls
through to the main menu routine 0x4CABD0 ("Main Menu Display", string 0x684034, pushed at 0x4CAC59). In order:

1. Configuration, resource paks, graphics kernel, sound system, input ("Initialize Input Devices", ~1.0 s on the
   log clock).
2. **Golden Era Games splash (the flying baby).** Fade to black (0x4E0B00), show picture 0 (0x4E05B0 with 0), copy
   to the window (0x4E0560), fade in (0x4E0AC0), then start sound 0x9D (0x609710, the splash tune).
   Then **0x4CA6AE..0x4CA6CB spins on `GetTickCount` (wrapper 0x60D770) until 10 000 ms have passed**
   (`add eax, 0x2710` at 0x4CA6B3). Nothing else runs during the spin: no loading, not even the message pump.
   After it, `srand(GetTickCount())` and "Registering Master Text Lists" (a loop over the table at 0x6B4CB8,
   ~0.65 s), which is real work done only after the wait.
3. **Box-art screen with the LOADING bar.** Fade out, picture 1, fade in. "Creating lookup array for all text
   narrative", then a deadline of now + 3 000 ms (`add eax, 0xBB8` at 0x4CA807). The loop 0x4CA8A5..0x4CA965
   registers 9 998 narrative entries (0x60F0B0 per entry, names from the format `%05i`) and after each one redraws
   the bar ("LOADING", string 0x683E5C, drawn by 0x4E2000) and copies the screen to the window (0x4DE980,
   0x4E0560). After a final draw, **0x4CA991..0x4CA99E spins until the 3 000 ms deadline** (a minimum display
   time). Then a 0xEFB5-byte object is set up (0x403E31 via its thunk) and "Initializing GUI".
4. Main menu (0x4CABD0).

The fades (0x4E08A0) are 13 palette steps with a 20 ms `GetTickCount` spin each, about 0.26 s per fade; they are
the game's own effect and are left alone.

The bar tracks real work. Skipping only its redraw (a `jmp` from 0x4CA8D0 to the loop counter at 0x4CA956,
stack balanced at both ends) was tried: "Creating lookup array" to "Initializing GUI" went from ~4.55 s to ~3.7 s, so the registration itself is most
of the time, and the bar sat frozen. Not shipped as such (s22: fast-load takes that jump only between redraws,
and makes the registration itself fast; see the s22 section below). Before fast-load the loop took longer than
3 s on the rig, so the 3 s minimum never bound there; with it, it does.

`[?]` Whether the splash tune keeps playing over the box screen when the splash is cut (it's a sound file, the rig
plays to a null sink).

## The skip-intro mod

Options (both on by default):
- `skip_splash`: the 10 000 at 0x4CA6B3 becomes 0. The splash picture still fades in and out (~0.5 s) and its tune
  still starts.
- `skip_loading_screen`: the 3 000 at 0x4CA807 becomes 0. The bar and all loading still run.

Both patches check the bytes they replace (`05 10 27 00 00`, `05 B8 0B 00 00`).

## Timings

Headless rig (kwin/Xwayland :57, scratch copy and prefix, Proton Hotfix, `version=n,b`, null sink), music-fix and
fast-blit on. Wall = from starting `run_on.sh` to "Main Menu Display" appearing in `grimoire.log` (polled every
0.1 s). Log times are the game's own clock (starts ~1 s after launch), in seconds.

| Run | Wall | Input devices | Master text lists | Lookup array | Initializing GUI | Main menu |
|---|---|---|---|---|---|---|
| off 1 | 18.19 | 1.01 | 11.65 | 12.30 | 16.84 | 17.15 |
| off 2 | 18.30 | 1.02 | 11.67 | 12.31 | 16.91 | 17.24 |
| off 3 | 18.30 | 1.03 | 11.67 | 12.31 | 16.87 | 17.21 |
| on 1 | 8.18 | 1.02 | 1.66 | 2.31 | 6.85 | 7.17 |
| on 2 | 8.30 | 1.02 | 1.67 | 2.31 | 6.88 | 7.20 |
| on 3 | 8.29 | 1.02 | 1.66 | 2.31 | 6.85 | 7.19 |

`[?]` The log clock is not reliable across runs: a later check (same set-up, skip-intro off) had the wall time at
18.31 s but the log at 1.03 / 1.68 / 2.33 / 6.88 / 7.19 s, the same as with the mod on. Compare wall times only.

The launch is 10.0 s shorter (18.3 s to 8.3 s), all of it the splash wait. With fast-blit off the box screen's loop
took ~20 s in one earlier run (each of the 9 998 steps copies the whole screen), so fast-blit is what keeps that
screen short.

## Where the loading time goes, and the fast-load mod (s22)

### What 0x60F0B0 does per entry

0x60F0B0 (thiscall; `this` = the lookup object, 0x6C34AC for the narrative array, 0x6C34A8 for the master text
lists, which call it from 0x4CA78A; arguments: entry number, name) returns false if the number is past the
object's count (+0xC), otherwise looks the name up with 0x565FC0 (name, the object's +4 and +8) and stores the
result and a second number from 0x565DD0 as two 16-bit values in the object's table (+0, 4 bytes per entry).

0x565FC0 is a plain linear search: it takes the entry count of a text directory (0x565CD0, a word at +6 of the
directory header), then for i = 0, 1, ... gets entry i's text through 0x565E30 and compares it with the name
(string compare 0x62CF30) until one matches (or returns -1). 0x565E30 finds the directory through 0x565320 and
the resource cache 0x565470 (in memory after the first load; on a hit it bumps an age counter, and every 50 000
uses it calls 0x407301, the age renormalisation 0x565870 (every slot's age divided by 10, nothing freed; s103); the kernel's ~2 % share of the samples suggests no
file reads), then indexes it. So the 9 998 lookups cost on the order of n²/2 directory steps.

The exe is an MSVC debug build, and each directory step runs about seven assertions: calls of 0x4CE1C0 through
the thunk 0x407AD1 (this = the log object 0x6C3568; condition byte, source file, line; 567 call sites in the
game). That routine opens an 800-byte frame filled with 0xCC, sets a security cookie and runs the run-time
stack-variable check (0x62B299) and the cookie check (0x62B267) **even when the condition holds**, which is all
it does then; only a failed condition formats, logs and reports the message.

### Profile (perf over the loading phase)

`tools/test/loadprof.sh` samples the game (perf, 4 999 Hz) from "Creating lookup array" on; `loadprof.py`
buckets exe samples by the nearest call/jump target (internal jump targets such as 0x4CE27F, 0x565E9A,
0x565F98 and 0x566025 were folded into their routines by hand for the table). Rig as below, other
lanes running games at the same time (shares, not times, are what to read).

| Share of all samples | fast-load off (3 s) | on, every redraw (1.2 s) |
|---|---|---|
| assertion 0x4CE1C0 (+ its tail 0x4CE27F, 0x62B299, 0x62B267, thunk) | 61 % | 4 % (thunk + stub) |
| name search (0x565FC0, 0x565E30, 0x565320, 0x565470, compare 0x62CF30) | 15 % | 32 % |
| Proton/wine side (bar redraw and screen copies to the window, other threads) | 17 % | 38 % |

### The fast-load mod

- `enabled` (on): a stub in front of 0x4CE1C0 (hook over its 9-byte prologue `55 8B EC 81 EC 20 03 00 00`)
  returns at once (`ret 0xC`, EAX = the condition byte and EDX unchanged, as the original leaves them on that
  path) when the condition byte is non-zero and otherwise goes on into the original. A passing assertion had no
  effect outside its own stack frame, so this changes nothing the game does; it applies
  to every assertion in the game, not only at launch.
- `loading_bar_fps` (60; 0 = after every entry, as the game does): at 0x4CA8D0 (`call 0x404F52`, the first call
  of the redraw, `E8 7D A6 F3 FF`) the loop either redraws as before or, if less than 1/fps s has passed since the
  last redraw, goes straight on to its counter at 0x4CA956 (the jump s8 tried, now taken only between redraws).
  Every entry is still registered, and the full bar after the loop is drawn as before. On the rig the bar is
  seen moving (screenshots 0.25 s apart: about a third, then nearly full).

Not done: replacing the linear search with a hashed lookup (it would save most of the remaining ~0.7 s but means
reimplementing the directory format; the remainder is now small).

### Checks

- Same data: `tools/test/lookup_sum.py PID` (sudo) at the main menu hashes both tables (master: 84 entries,
  narrative: 9 999, no empty entries); identical with fast-load off, on with `loading_bar_fps = 0`, and on with 60.
- Quick Start (`qstart.sh`), the opening messages cleared, movement keys sent (position not checked):
  `grimoire.log` (timestamps stripped) identical off and on; screenshots the same but for the drifting clouds.

### Timings (s22)

Rig :47 (kwin/Xwayland, scratch copy and prefix, Proton Hotfix, null sink), the shipped mods at their defaults
(fit-screen, fast-blit, skip-intro on); two other rigs ran the game meanwhile, so runs were interleaved
(off / on with `loading_bar_fps = 0` / on with 60) and medians of 3 are compared. Wall = launch to "Main Menu
Display" (`menutime.sh`); "loading" = "Creating lookup array" to "Initializing GUI" on the game's log clock.

| | wall runs (s) | wall median | loading runs (s) | loading median |
|---|---|---|---|---|
| fast-load off | 9.43, 9.32, 9.44 | 9.43 | 4.62, 4.58, 4.68 | 4.62 |
| on, `loading_bar_fps = 0` | 6.29, 6.40, 6.52 | 6.40 | 1.56, 1.68, 1.75 | 1.68 |
| on, `loading_bar_fps = 60` (default) | 5.44, 5.55, 5.56 | 5.55 | 0.71, 0.73, 0.72 | 0.72 |

So launch to menu drops by ~3.9 s (~41 %), nearly all of it the loading screen (4.6 s to 0.7 s). An earlier set
of three (off / on without the bar option) gave 9.68 / 6.50 s wall medians. "Registering Master Text Lists" to
"Creating lookup array" (~0.86 s, which includes a fade out, the box picture and a fade in) did not change
measurably. Left: ~1 s Proton start, ~1 s sound system and input, the two fades, the master lists and the
0.7 s loading screen.

Since the loop now takes well under 3 s, skip-intro's `skip_loading_screen` matters on the rig too: with it off,
the box screen stays up for its 3 s minimum.
