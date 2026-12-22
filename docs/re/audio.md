# Sound, music and their volumes (s23, 2026-12-07)

Traced for community items B10 and R7 (research/community-issues.md: music audible at 0, saved volume not
applied, effects slider without effect, idle sounds too frequent and piling up, music on constant repeat). Built
on it: `mods/audio` and game-fixes `music_volume` / `effects_volume` (PLAN 2.16).

## Set-up (sound.cpp)

- **Settings:** game.cfg +0x18 music volume, +0x1C effects volume (0..100; a real game.cfg: 100, 100). Passed to
  the sound init 0x609040(window, effects, music) from the start-up routine (0x4CA61D), stored at 0x6C5074
  (effects) and 0x6C5070 (music).
- **Init 0x609040:** `CoInitialize`; a DirectSound object (0x74 bytes, 0x491630, kept at 0x6C5080; 0x4916E0 sets
  it up on the window); then the effects channels (0x6093C0) and the DirectMusic object (0x414 bytes, 0x490260,
  at 0x6C5084; 0x490340 creates the performance at +0x40C); if that worked, 0x609530 sets the "music on" byte
  0x6C5068 and applies the saved music volume through the setter. 0x6093C0 builds the channel table and calls the
  effects setter with the saved value. So both saved volumes are applied at start-up in this build (the 2017
  "saved volume not applied until the slider moves" reports predate it).
- **Channels 0x6093C0:** `count` = 0x6B59E4 entries of 0x11 bytes at the pointer 0x6C507C: +0 the channel object
  (0x35 bytes, 0x4925D0), +4 the sound playing, +8 active byte, +9 a priority (1000, halved for each next
  channel), +0xD the caller's tag. 0x6C5078 = number of sounds (data-pack type 0x1B). Byte 0x6C5069 = effects on.
- **Teardown 0x6091C0:** stops the track, frees the channels and both objects, `CoUninitialize`.

## Effects

- **Player 0x609710(sound, tag)** (cdecl): ignores sound 0 or out of range; updates the channels first; does
  nothing if every channel is busy or **the same sound is already playing** (so one sound can't stack with
  itself); else takes a free channel (reusing one that last held this sound, else loads the sound's data from type
  0x1B into it, 0x492FE0), marks it active, **sets its volume** (0x60A010 → 0x4937A0) and plays it (0x493370;
  looping only when tag < 1, `[?]` no caller found that loops).
- **Attenuation 0x60A010:** (100 − effects) × −30 hundredths of a dB, i.e. 0 to −29.7 dB over 100..1; at
  −30 dB or below (slider 0) −100 dB (`DSBVOLUME_MIN`, silence). Reads the global, not its argument.
- **0x4937A0** (thiscall: channel, attenuation): `IDirectSoundBuffer::SetVolume` (vtable +0x3C) on each of the
  channel's buffers.
- **Setter 0x609C60(volume):** only stores 0x6C5074 (when effects are on). Callers: the init above, the
  Configuration screen live (0x499452, 0x499633) and on leaving it (0x58E12E). So **a sound already playing keeps
  the volume it started with**: fixed by game-fixes `effects_volume` (the setter also runs 0x4937A0 on every
  channel).
- The `waveOutSetVolume` wrapper 0x491F40 and the `auxSetVolume` one 0x492030 have no callers in this build (a
  2018 report blamed `waveOutSetVolume` for the effects slider moving the music; not so in 3.0.0.0).

## Music

- **Setter 0x609BC0(volume):** when music is on: calls the clamp 0x419830(0, 100, v) but ignores its result;
  stores 0x6C5070; then
  1. 0x491E50 on the DirectSound object (thiscall, two bytes, `ret 8`): if `midiOutGetDevCapsA(0)` reports
     `MIDICAPS_VOLUME`, `midiOutSetVolume(0, left × 0xFFFF / 100 | right × 0xFFFF / 100 << 16)`. It expects
     percentages, but 0x609BC0 passes the **low byte of v × 655** (a 16-bit level) for both: v 100 → 220 → about
     20 % of full, v 50 → 238 → about 38 %, v 0 → 0; between, the level jumps about. Device 0 is the system MIDI
     synthesizer, not DirectMusic's; on Vista and later the call may act on the game's own session volume `[?]`
     (not seen: no native Windows test). Removed by game-fixes `music_volume`.
  2. 0x490FF0 (DirectMusic object): `IDirectMusicPerformance::SetGlobalParam(GUID_PerfMasterVolume, (100 − v) ×
     −30)`, −10000 (−100 dB) at −30 dB or below. This is the volume the music really plays at: 0 to −29.7 dB,
     silent at 0. Wine logs it (music-stall.md: 0 at a setting of 100).
- **Play a track 0x609A40(n):** stops the current one (0x6099B0), loads track n from data-pack type 0x1C (a
  Standard MIDI File), retries loading three times 20 ms apart, plays it (0x490BB0: Stop, PlaySegment, Sleep 200).
- **Per-frame update 0x609560** (from the pump pass 0x4BA180): frees finished effect channels; if music is on and
  a track is set (+0x404) and 0x490F10 ("playing?", `IDirectMusicPerformance::IsPlaying`) says no, restarts it
  (0x490BB0). That restart is the music loop; audio `loop_music = false` turns the `jne` at 0x609604 into `jmp`.
  Under Wine `IsPlaying` was a stub, which is music-fix's story (findings/music-stall.md).

## Idle sounds (animeng.cpp)

- The animated object update **0x41C3B0** (per frame, for every object the animation engine draws: monsters, scenery `[?]`): when
  the object's sound (+0x5B) is set and its timer (+0x6F) has passed the game clock (0x60D770), the timer is set to
  now + 2000 + rand % 3000 ms and the effects player is called (`call` at 0x41C483, tag 1). Every object has its
  own timer, so N such objects in view give N sounds every 2..5 s (the player only refuses a sound that is
  already playing, so different monsters' sounds overlap). The timer is on the game clock, which fast-combat runs
  at 4× in fights by default, so there each monster calls every 0.5..1.25 s.
- audio `idle_sounds` / `idle_gap_min_secs` / `idle_gap_max_secs` (default 6..15 s) put a gate shared by all
  objects in that call, in real time. Rig (s23, Quick Start, Briarpatch Woods): standing 40 s while exploring,
  no call at all; every logged call came in combat (play mode 2), one sound (9) about once a second from one
  group with fast-combat at 400 %; in a longer walk-and-fight run 10 played and 688 were held back. Whether
  scenery (the ATMOSPHERE animations) uses this path somewhere `[?]`.
- The "lamp burning sound continues on the surface" report (2018-12) `[?]`: no looping caller found; not traced.

## Not done

- Music under Proton was silent: Wine ignores the game's `GUID_Download`, leaves the drum kit out of MIDI files,
  and Steam's container has no General MIDI set. Fixed in s25 (music-fix plus `gm.dls` from the manager;
  findings/music-stall.md, "Silent music under Proton"); the music options can now be heard under Proton too
  (not yet checked by ear: `music_volume` and the slider through Wine's `GUID_PerfMasterVolume` `[?]`).
- Hardware MIDI / device choice (R7) and separate idle-sound volumes: not offered.
