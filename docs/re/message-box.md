# Message box and title card (quick-text)

Traced in s14 on the headless rig (Quick Start party, scratch copy) and in a fresh full decompile of the exe.

## Message box 0x570430

- 0x570430 shows a narrative text in the box under the 3D view, page by page. 15 call sites; the usual entry is
  0x5707E0 (looks up a text entry, then calls 0x570430). Every narrative box in the game goes through it, e.g. the
  four Quick Start messages ("You awaken in a verdant meadow…" to "…but then even this impression is gone..").
- Per page: the page's lines are drawn into a layer (0x610D30, or 0x610F40 when the 4th argument is set), then a
  fade loop runs up to 17 times: 0x610B90 (is the blend still unfinished), 0x610980 (one blend step and draw), then
  a spin on the clock wrapper 0x60D770 until 41 ms have passed (`add eax, 0x29` at 0x5705BF), pumping 0x4BA180.
  About 0.7 s a page. Then it waits: pump, read the last key with 0x4B88B0, and leave on a click on the box
  (0x428170) or Enter. Keys are only read in that wait, so a press during the fade is lost (seen: three Enters
  0.25 s apart advanced one page).
- After the last page the same 17-step loop fades the box out (`add eax, 0x29` at 0x5706ED).
- quick-text `instant_messages` sets both 41 ms spins to 0: all 17 blend steps run back to back with no pump, so
  the page appears at once and looks the same (clean screenshot, no ghosting). On the rig, three Enters 0.25 s
  apart advanced three pages; one 0.12 s or 0.5 s click advanced one page. Enter held 1.5 s auto-repeats through
  the remaining pages (the original does the same, slower).

## Title card 0x5A3E70

- 0x5A3E70 runs at every entry into the game (0x5A4140, the game session: new game, Quick Start, loading a save):
  it sets up the map and view, starts sound 0x47 (the jingle), shows the title card in the 3D view and waits
  3 000 ms or until Enter (`add eax, 3000` at 0x5A4011, spin at 0x5A4019). quick-text `skip_title_card` sets the
  wait to 0; the view then fades in (~0.6 s, a different fade, not touched) and the first message follows.
- Measured (video at 20 frames a second, click on QUICK START to the first page complete): 5.5 s → 1.8 s with
  both options on.

## Not changed

- No Configuration option sets text speed (its labels: music, sound, widget set, menu screen, tablet robbers,
  highlight keywords, journal hints, critical item lock, wandering monsters, difficulty, autoload, theme, game
  start, scale window, fullscreen, screen mode, synonyms, NPCs know, context).
- The timed pause 0x5A2340 (75 callers) and the 3D view's fade-in are untouched `[?]` which narrative paths use
  the timed pause.

## Yes / no questions (s54)

- The message box 0x570430 has no buttons. The game's yes / no questions are pick boxes (Pickbox.cpp, notes in
  orders.md): ENDGAME's and QUIT W/O SAVE's "ARE YOU SURE YOU WANT TO EXIT GAME?" (0x595990). Escape and the
  box's own last button answer no (escape-back.md, "Leaving the game during a fight").
