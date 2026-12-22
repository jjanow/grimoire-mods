# Mouse input and the cursor lag on Windows (s23, 2026-12-07)

Traced for community item B4 (research/community-issues.md: ~31 posters on Windows, floaty cursor that trails
the mouse, worse with 1000 Hz gaming mice and scaling; 125 Hz polling, windowed mode or XP compatibility help;
the developer put the lag down to the screen blitting). Built on it: game-fixes `mouse_moves` (PLAN 2.16).

## Path

- **Window thread:** the window procedure 0x518240 forwards keys and mouse messages (0x200..0x20A, 0x20E) to the
  game thread with `PostThreadMessageA`, positions unchanged (display.md).
- **Game thread:** the pump pass 0x4BA180 (71 callers, music-stall.md) calls **0x60D600** once: `PeekMessageA`
  without removing, and if anything is there `GetMessageA`; it returns the message, wParam and lParam. So **one
  message per pass**. Also called from two waits at 0x4E46C4 and 0x4E4733. 0x60D6E0 empties the queue
  (`PeekMessageA` with `PM_REMOVE` until none), probably `ClearMouse`.
- **0x4B88D0(message, wParam, lParam)** keeps the state: `WM_MOUSEMOVE` sets the "moved" flag 0x6C3118 and the
  position 0x6C3108/0x6C310C (absolute, LOWORD/HIWORD of lParam); button messages set the level flags 0x6C3110
  (left) and 0x6C3114 (right) and the position; 0x203 (left double-click) sets 0x6C343A and 0x6C342C/0x6C3430
  (an earlier note had this as the wheel: **0x20A has no case, the game drops the wheel**; action-icon catches it
  here, s29); keys
  0x6C30F4/0x6C30F8 (down) and 0x6C30F0 (up). The position is copied to 0x6C311C/0x6C3120.
- **0x4B9AD0** turns the level flags into events (0x6C3428: 2 left down, 3 left held, 4 left up, 5..7 right) by
  comparing with the last state 0x6C28A0. **0x4B9A40** redraws the cursor (0x405EC0) when 0x6C311C/0x6C3120
  differ from the last drawn 0x6C3124/0x6C3128. The cursor is drawn at the newest position: no smoothing.

## Why it lags

Windows merges `WM_MOUSEMOVE` in a window's input queue, but **never merges posted messages**. The window thread
is idle, so it takes each move of a fast mouse at once and posts it on: a 1000 Hz mouse puts up to 1000 moves a
second into the game thread's queue. The game takes one per pass, and a pass that draws costs a frame (the
scaled full-screen blit on Windows). Whenever passes are slower than the mouse, the queue grows and the cursor
replays old positions, further and further behind; at 125 Hz it nearly keeps up. That matches every report.

## Fix

game-fixes `mouse_moves` replaces 0x60D600: it takes the message as the game does; if it is a move, it also takes
the moves queued right behind it with the same wParam (buttons held) and returns the newest. A run of moves with
the same buttons means only its last position; clicks, keys and their order are untouched.

## Rig (s23)

- XTEST floods at 1000 Hz don't build a queue on the rig (Wine's X11 driver merges pointer motion before the
  window procedure; checked with fast-blit off and the smooth filter too): no lag with the fix on or off.
- `tools/test/postflood.exe N` posts N moves straight to the game's threads, as the window procedure does on
  Windows. 3000 posted moves: fix off, the cursor caught up within one screenshot interval (this rig's passes are
  cheap, and music-fix's pace doesn't wait while input is queued); fix on, the log says "3000 queued mouse
  move(s) merged" and the cursor is at the last one. Quick Start's clicks work as before with the fix on.
- Not seen: native Windows with a 1000 Hz mouse (testing was on Linux).
- MOUSE SPEED (Configuration) `[?]`: not traced; nothing in the path above scales the position.
