# Display set-up, fullscreen and scaling (s16, 2026-12-07)

Traced for the most-asked community item (research/community-issues.md, B1 and B3: a small fixed picture on modern
monitors, no usable scaling, no Alt-Tab). Built on it: `mods/fit-screen` (PLAN 2.11).

## What the game does

- **Settings** (game.cfg, read into 0x6C34C0 by 0x4C9FF0): +0 the screen mode number, +4 FULLSCREEN, +8 SCALE TO
  FIT. A real game.cfg: mode 0x46, fullscreen 1, scale 1. (The Configuration screen's option numbers are not these
  offsets: FULLSCREEN is option 2 there.)
- **Window** (WinMain 0x5188F0; it reads the cfg again through 0x518060): fullscreen = a `WS_POPUP | WS_VISIBLE`
  window with `WS_EX_TOPMOST`, the size of the screen (`GetSystemMetrics`); windowed = caption, system menu,
  minimise and maximise boxes, not resizable, 1030×796 (the game's guess at the borders around a 1024×768 client).
  The class has a black background brush and the window procedure 0x518240. The game logic runs on a second
  thread (started at 0x518DC0).
- **Window procedure 0x518240:** shows the window on `WM_CREATE`, quits on `WM_DESTROY`, ignores `WM_SIZE`,
  paints on `WM_PAINT` (`BeginPaint`, a redraw, `EndPaint`), invalidates the window on `WM_SETFOCUS`, keeps `WM_ACTIVATEAPP` in a flag, swallows the screen saver, and posts keys (0x100, 0x101) and
  mouse messages (0x200..0x20A, 0x20E) to the game thread with `PostThreadMessageA`, positions unchanged. No
  `GetCursorPos`, `ClipCursor`, `SetCursorPos` or `GetClientRect` are imported: the window messages are the only
  mouse input.
- **Mode list** (0x4E0120, kept at 0x6C3A18, 16 bytes an entry: width, height, bits, `EnumDisplaySettings` index):
  only modes **1024..2048 wide, 768..1536 high**, 16 bits or more, at the current refresh rate. Every 2560×1440,
  3440×1440 and 3840×2160 mode is left out.
- **Graphics init 0x4DF490** (called once from the startup routine 0x4CA380 with: the window DC, FULLSCREEN,
  SCALE TO FIT, the mode number, a cfg value, and the window DC's `HORZRES`, `VERTRES`, `BITSPIXEL`):
  - finds the mode: by number, else the "nearest to the desktop" (0x4DFD20; its exact-match test compares the
    width with both width and height, so it never matches exactly, a game bug), else 1024×768×16; "Boot
    Failure" if none;
  - scale is used only when the size is not 1024×768 (flag at 0x6C3A4D);
  - **fullscreen only:** sets the mode (0x625D00 looks it up with `EnumDisplaySettingsA`, 0x625C74 calls
    `ChangeDisplaySettingsA` with `CDS_FULLSCREEN`, 200 ms spins on each side), falls back to 32 bits, then to
    1024×768×16. With scale on and a mode wider than 1024, the picture is stretched to the full height, 4:3
    (0x6C3A44 × 0x6C3A48), centred (0x6C3A34, 0x6C3A38); without, it is drawn 1:1 in the middle;
  - Fastgraph is set up with `SetStretchBltMode(COLORONCOLOR)`: nearest-neighbour.
- **Frame copy 0x4E04A0:** `SetDIBitsToDevice` of the 8-bit DIB (1025×769 at the offsets) through 0x625E7C, or
  with scale `StretchDIBits` through 0x625EEC.
- **Shutdown 0x4DFAB0:** `ChangeDisplaySettingsA(NULL)` (back to the registry mode).

Consequences: on a monitor over 2048 wide the game can't use the desktop mode, so the picture is a 1024×768 box
or the desktop is switched to a lower mode; its scaling is nearest-neighbour; the window on top plus the mode
change are what break Alt-Tab and minimising. Under Proton the mode change is emulated: the monitor keeps its
mode and Wine stretches every window update with a halftone filter on the game's thread
([../findings/frame-cost.md](../findings/frame-cost.md)).

## The mod (fit-screen)

- The two flags pushed for 0x4DF490 are cleared: `movzx ecx, byte [ebp-0xA6]` at 0x4CA5CE (scale) and `movzx
  edx, byte [ebp-0xA5]` at 0x4CA5D6 (fullscreen) become `xor reg, reg` plus a 5-byte `nop`. No mode change, no
  offsets, no `StretchDIBits`: the game draws 1024×768 at the window's top-left. (In windowed mode this also
  avoids the game's scale path, whose sizes are only set in fullscreen.)
- `CreateWindowExA`: the fullscreen window loses `WS_EX_TOPMOST` (it already covers the screen at its own
  resolution); the windowed one gets `WS_THICKFRAME` (`resizable_window`) and a size from `AdjustWindowRectEx` for
  a 1024×768 × `window_zoom` client.
- `RegisterClassA`: the class gets the mod's window procedure in front of the game's; it maps mouse positions
  (0x200..0x209, 0x20B..0x20D) from the window to game pixels, held at the picture's edge outside it.
- `SetDIBitsToDevice`: each call of the game's picture is scaled into a 32-bit copy of the whole client area
  (`scale` fit / integer / stretch / off; `filter` sharp / nearest / smooth / xbr; black bars) and that rectangle is
  sent. fast-blit hooks the same import after it (the runtime chains import hooks since s16), so with it on
  fit-screen gets only what changed. fit-screen also keeps its own copy of the 8-bit picture and colour table and
  scales only what differs from it (without that, fast-blit off, the loading screen's ~1 200 unchanged full-screen
  copies a second were each scaled whole: 157 s to the menu); every `WM_PAINT` makes the next picture go out whole,
  bars included, so the screen comes back after Alt-Tab or minimising with fast-blit on or off. A client of
  exactly 1024×768 with the picture at the top-left passes everything through.

## Measured (headless rig, 3440×1440, Proton Hotfix, s16)

- Fullscreen: a 3440×1440 window, the picture 1920×1440 at x 760, sharp; the mouse lands where it points (the
  rig's old +655,+255 offset came from the emulated mode and is gone); QUICK START by its scaled position works;
  minimise and restore redraw the whole picture.
- Launch to the main menu (wall, `tools/test/menutime.sh`): ~9 s with fit-screen on, fast-blit on or off; ~84 s
  with fit-screen off, the same with v1.0.0's DLL (so the rig's emulated-mode path, not a regression). s8 measured
  11 s for that path on this rig (fast-blit and skip-intro); why it is slow now is not known `[?]` (Proton or
  Xwayland changed since?).
- Walking (Up held 10 s, perf at 999 Hz, fast-blit on in both): fit-screen off 12 K samples, 55 % in Wine's
  `halftone_888`; on 10 K samples, 8 % in the loader DLL (scaling plus fast-blit's diff), Wine's surface flush
  under 1 %; the rest is the game's own wait loop between step frames (0x60D770, 0x5981B8).
- Windowed: the window opens with a 1024×768 client (passes through); resized to 1600×1000 the picture scales to
  1333×1000 with bars and the buttons react under the pointer.

Not checked: native Windows (no rig), several monitors (the window is the primary screen's size, as before),
the Configuration screen's FULLSCREEN and SCREEN MODE options after the change (they still save; FULLSCREEN takes
effect at the next start `[?]`).

## The xbr filter (s58, item 2.47)

`filter = "xbr"`: `sharp`, with diagonal and curved edges smoothed the xBR way (no blur). Default stays `sharp`.

- **Algorithm.** Hyllian's xBR-lv2 (corner rule C, AA blending, colour threshold 0.32, lv2 coefficient 0.3), ported
  from `edge-smoothing/xbr/shaders/xbr-lv2-standalone.slang` in libretro/slang-shaders (commit 259ff81f). The
  edge rules (which of the four corners of a game pixel blends towards which neighbour along a 45°, 30° or 60°
  line) are worked out per game pixel from its 5×5 neighbourhood, with a 256×256 colour-distance table rebuilt
  per colour table. The shader is resolution-independent, so it is evaluated straight at each output pixel's
  position inside its game pixel; across game-pixel boundaries the result is blended with the `sharp` weights,
  so where no rule fires the picture is `sharp`'s bit for bit. This replaces the first plan (xBRZ at a whole
  multiple into a 1024k×768k buffer, then resampled down): no second resampling blur, no 28–57 MB buffer, less work.
- **Licence.** xBRZ (Zenju) is GPL-3, and so is its Rust port `xbrz-rs`; neither can go into this MIT project.
  `hqx` (LGPL-2.1) would need dynamic linking. The `xbr` crate (MIT) is fixed at 2× on RGBA bytes. Hyllian's
  xBR shaders are MIT: `mods/fit-screen/src/xbr.rs` carries his copyright and permission notice, as the MIT
  terms ask. So this is xBR (xBRZ's predecessor), not xBRZ: similar edges, its own look on fine texture.
- **Incremental.** After the change check, the rules of the changed box plus 2 game pixels are recomputed (a
  rule reads 2 pixels out) and the output pixels that read that wider box are redrawn; it reads the mod's own
  copy of the picture, not the game's DIB. A new colour table redraws everything, as for the other filters.
  Large areas (64 K output pixels or more) run on up to 8 threads (`par` in `xbr.rs`).
- **Tests.** Flat area stays flat, a straight edge stays a hard step, a 1-pixel staircase is smoothed and gives the
  mirrored output in all four orientations, the rotated neighbour names match the shader's, and a partial update
  (changes at corners, edges, inside shapes) equals a whole redraw at 3440×1440, 1500×1000 and 3840×2160.
- **Settings for measuring** (not in the defaults): `stats = true` writes the scaling work of each 10 s to the
  loader log (whole redraws by cause, partial ones, total and worst time, pixels); `threads = N` caps the threads.

Measured (headless rig, Proton Hotfix, fast-blit on, `stats = true`; per 10 s; s58). "Calls": pictures scaled;
"work": wall time inside the scaler; CPU: the game process over the run (all threads).

| | 3440×1440 sharp | 3440×1440 xbr | 3840×2160 sharp | 3840×2160 xbr |
|---|---|---|---|---|
| Walking (Up held 25 s): calls / work | 252 / 0.9–1.0 s | 184–212 / 2.0–3.4 s | 208–233 / 1.4–2.2 s | 179–189 / 2.7–3.8 s |
| Walking CPU | 28 % | 130 % | 43 % | 172 % |
| Fight round (BATTLE, 22 s): calls / work | 504–534 / 2.0–2.5 s | 519–535 / 5.3–5.8 s | 455–565 / 3.1–4.4 s | 313–566 / 5.8–7.7 s |
| Fight worst call, per run | 35 ms | 91 ms | 14–59 ms | 175–436 ms |
| Fight CPU | 50 % | 272 % | 75–82 % | 345–392 % |
| Colour-table change (fades, ~95 at start-up): each | 13 ms | 43 ms | 33 ms | 66 ms |
| Launch to main menu (`menutime.sh`, 2 runs) | 6.2–6.3 s | 8.1–8.8 s | 6.8–9.1 s | 11.7–13.3 s |

- Host (x86-64, 8 threads, nice 19) whole picture from a game screenshot: 3440×1440 rules 10 ms + drawing 23 ms
  (sharp 10 ms), 3840×2160 11 + 39 ms (sharp 15 ms). One thread in the game (`threads = 1`), a colour-table change
  at 3440×1440 took ~235 ms: the textured 3D view and panels fire rules almost everywhere, as much as noise does,
  so xbr leans on the threads.
- Colour-table changes: all ~95 come at start-up (logo and menu fades); none in Quick Start, walking, or entering
  and fighting an encounter (every 10 s window of these runs).
- Fewer threads, 3840×2160 (`threads = N`): 4 threads, a colour-table change ~145 ms, walking 150–173 calls per
  10 s (work 5.3–5.7 s), CPU 136 %; 2 threads, ~200 ms per change and the start-up fades still running ~20 s in
  (the rig's walk started before the game was playable, so no walking numbers); 1 thread at 3440×1440 the same.
- Verdict. 3440×1440 with 8 threads: usable; fights keep their rate, walking sends 16–27 % fewer pictures (the
  scaler's ~10–20 ms per step frame adds to the game's own wait), start-up 2 s longer, 1.3–2.7 cores busy.
  3840×2160 with 8 threads: walking ~15–20 % fewer pictures, but the busy start of a fight round stutters (313 vs
  565 pictures in that 10 s, worst call 175–436 ms in both runs), start-up 4–5 s longer, up to ~4 cores busy.
  With 4 threads or fewer, 4K is too slow (walking ~30 % fewer pictures, fades several times slower), and below 4
  threads not usable at either size. So it is an option for fast multi-core machines, not a default.
- Not done: keeping the rules through a fade (they would be wrong when the picture changes with the colours, and a
  fade-in from black would start with no rules at all, so that needs a "settled" redraw; rules are ~30 % of a
  whole redraw); a persistent thread pool (each large call starts up to 14 threads).

Comparison crops (400×300, sharp left, xbr right; not in the repo): `runs/cmp-3440-portrait-sharp-vs-xbr.png`,
`cmp-3440-view-…`, `cmp-3840-portrait-…`, `cmp-3840-view-…` (Quick Start square), `cmp-3440-monster-…` (two
different random encounters, for the look of outlines) in the s58 filter lane's scratch folder.
