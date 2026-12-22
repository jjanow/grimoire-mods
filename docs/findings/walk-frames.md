# Frames per step and per turn (PLAN 2.4)

Question (user s9, desktop, fast-blit on): walking looks slightly choppy, like a low frame rate rather than input
lag. Is that the frame rate, or the walk animation itself?

## Method

Headless rig (`tools/test/kwin.sh 41`, scratch copy, Proton Hotfix, `version=n,b`, null sink), Quick Start, the
opening messages closed with Enter, then single key presses (`key.sh`) and held keys (`xdotool keydown`, 1.5–2.5 s).
fast-blit's developer option `trace_frames = true` logs one line per `SetDIBitsToDevice` call with the changed
area (DIB columns and memory rows; the DIB is 1152×804, bottom-up). The 3D view is memory rows ~353..780; frames
whose change starts at row 353/354 are frames of a move. To find the code, a temporary build also logged the exe
return addresses found on the stack (each one right after a `call rel32`); both moves draw from 0x598490.

## Results (music-fix pace 60, fast-blit on)

| What | Frames | Time | Per frame |
|---|---|---|---|
| Step forward or back (Up/Down) | 16 | 0.24 s | 16 ms |
| Held Up | 16 per step | 0.25 s per step, steps back to back after the key-repeat delay | 16 ms |
| Turn (Left/Right), the game as it is | 16 | 0.016–0.020 s | ~1 ms |
| Held Left, the game as it is | 16 per turn | ~0.04 s per turn (25 turns a second) | ~1 ms |
| Standing still | sky and plants | — | 65 ms (15 updates a second) |
| Turn with smooth-turn (`frame_ms = 15`) | 16 | 0.23 s | 15 ms |
| Side-step (End, Page Down) with smooth-turn | 12 counted | 0.17 s | 15 ms |

Every frame of a step changes the whole 3D view, so the step really is 16 different pictures at 60 a second: the
walk itself is smooth. Turns were the outlier: 16 pictures in under 20 ms, which a 60 Hz screen shows as one or
two, so the view jumps a quarter turn. Walking into a wall with Up held draws two frames every ~77 ms (the bump),
not traced further.

## Cause

0x598490 plays every move of the exploring screen (called from 0x598350, the move handler; the direction comes
from 0x6179C0). Cases: 1 turn left, 3 turn right, 2 forward, 5 back, 4 and 6 the side-steps. Each case draws its
frames in a loop and, after each frame, spins on the `GetTickCount` wrapper 0x60D770 until a deadline: the end of
the previous frame's wait plus **16 ms** for forward and back (`add eax, 0x10` at 0x598799, 0x598839, 0x59886E,
0x59890E) and plus **1 ms** for turns and side-steps (`add eax, 1` at 0x59858F, 0x598613, 0x5986DE, 0x598764,
0x5989B1, 0x598A4D, 0x598AF0, 0x598B8C). These loops don't pump messages, so music-fix's pace doesn't touch them.

On Windows, `GetTickCount` moves in ticks of ~15.6 ms (15 or 16 ms each), so "plus 1 ms" waits for the next tick:
a turn takes ~0.25 s there, like a step. Wine's `GetTickCount` counts single milliseconds, so under Proton the
turn's frames go out as fast as they are drawn. Before fast-blit each frame cost 5–20 ms (Wine's full-screen
stretch), which hid this; with fast-blit a frame costs ~1 ms and the turn became a jump.
Forward and back under Windows take 16 or 31 ms a frame depending on where the deadline falls between ticks
`[?]` (not measured; no Windows machine).

## Fix

`mods/smooth-turn` (on by default): the eight `add eax, 1` become `add eax, frame_ms` (default 15; 1 = the game's
own value). 15 keeps Windows as it was (a 15 or 16 ms tick still passes the deadline in one tick) and gives
0.23 s turns under Proton. Checked on the rig (table above). The user's desktop check is open.

Standing still the view updates 15 times a second (sky, plants): that is the game's own idle tick, not a lag.
