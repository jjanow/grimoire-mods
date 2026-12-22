# The Proton/Wine "slow mouse": a music restart in every frame

Found 2026-12-06 on Steam build 4388404 (`Grimoire.exe` 3.0.0.0-R, sha256 `85889efb…16e8`), Proton Hotfix 11.0-100.
Addresses are virtual addresses at the preferred image base 0x400000. The exe is relocatable (ASLR on), so code
must add `module_base - 0x400000`.

## Symptom

The game's own cursor drifts towards the pointer at a few pixels a second and keeps moving long after the mouse
stops. Menus react seconds late. The process can't be quit from the menu because the Exit click is buried behind the
queued moves.

## Cause

1. The per-frame sound update at **0x609560** checks whether music is available (byte flag **0x6C5068**, set to 1 at
   0x609533 once DirectMusic started) and whether a track is current (`[music+0x404] != -1`). It then calls the
   "is it playing?" check at **0x490F10** (via thunk 0x401FDC).
2. 0x490F10 calls `IDirectMusicPerformance::IsPlaying` (vtable slot 0x38) on the performance at `[music+0x40C]`.
3. If that returns failure or `S_FALSE`, 0x609560 calls the "play track" routine at **0x490BB0** (via thunk
   0x401AD7). That routine stops the old segment, calls `IDirectMusicPerformance::PlaySegment` (vtable slot 0x10),
   and then calls **`Sleep(200)`** (the push of 0xC8 at 0x490C80, the call at 0x490C85).
4. Under Wine's built-in `dmime` the game takes the restart branch on every frame: the relay trace shows a
   `Sleep(200)` from 0x490C8B in every pass of the main loop. Not yet seen directly: what `IsPlaying` returns
   (`S_FALSE`, an error, or a segment that really did stop) and whether any music is audible `[?]`. A `+dmime`
   trace is the first step of the fix.

The main loop (relay trace, `+relay` limited to the user32, gdi32 and kernel32 calls) repeats this for every message:
`PeekMessageA` → `GetMessageA` (one message) → `SetDIBitsToDevice` (whole 1025×769 frame) → `Sleep(200)`.
That gives about 4.5 messages a second. A 1000 Hz mouse adds about 1000 moves a second, so the queue never drains.
The mouse polling rate only changes how fast the backlog grows; at 125 Hz the game is just as unusable.

## Proof

On a scratch copy of the game, under Proton Hotfix 11.0-100, a headless KWin and Xwayland at 3440×1440, with
metacity:

| Run | Cursor after a 1 s, 1000 Hz glide |
|---|---|
| Stock | crawls ~5–6 px/s and is still moving 15 s later. Earlier glides' moves are still queued a minute later |
| `0x609604` `jne` → `jmp` (skip the restart) | stops within ~1 s, no backlog |
| Stock exe, `WINEDLLOVERRIDES=dmime,dmusic,dmloader,dmsynth,dmband,dmstyle,dmcompos=d` | stops within ~1 s. Hover highlight and the Credits click react at once |

With the DirectMusic DLLs disabled, DirectMusic init fails, flag 0x6C5068 stays 0, and the game runs without music.
Sound effects use DirectSound (`DSOUND.dll` ordinal 1) and are unaffected.

A 2022 ProtonDB report fixed laggy, erratic mouse movement by installing native `directmusic` and `gmdls`
with protontricks. That fits this cause, if native `dmime` answers `IsPlaying` as the game expects.

## Fix plan (mod 1, `music-fix`)

Keep the music and drop the stall:
- Hook `CoCreateInstance` for `CLSID_DirectMusicPerformance` and wrap `IsPlaying`. Track each segment's start time
  and length (`IDirectMusicSegment::GetLength` plus `MusicToReferenceTime`, or the segment's repeat setting). Answer
  `S_OK` while it is still due to play.
- As a backstop, coalesce stacked `WM_MOUSEMOVE` messages in the game's message loop, so any other slow frame
  can't build a backlog.
- Check on the real desktop. The headless setup showed the game cursor at a fixed offset from the pointer
  (about +655,+255 at 3440×1440). That may only be the headless setup `[?]`.

## Test recipe

Scripts used, in `tools/test/` (s1 versions; set `GRIM_TEST_DIR` to a scratch folder holding `game/`, `compat/`
and `tools/`):
- `run_on.sh :N SECS LABEL [ENV=...]`: runs a scratch copy of the game with its own `STEAM_COMPAT_DATA_PATH`
  under Proton Hotfix, nice/ionice, sound to a null sink, killed by `timeout`.
- A headless `kwin_wayland --virtual` in its own `dbus-run-session`, `Xwayland :N -geometry 3440x1440` on it
  (provides the emulated 1024×768 mode the game asks for; plain Xvfb doesn't, and the game then logs "Cannot find
  matching screen mode for default 1024x768x16"), and `metacity` (without a window manager the game window never
  gets input).
- `glide.py`: XTEST pointer glide at a set rate. `track2.py`: finds the game's yellow cursor by masking static
  yellow pixels.
- Relay trace: add `RelayInclude` to `[Software\\Wine\\Debug]` in the scratch prefix's `user.reg` and run with
  `WINEDEBUG=+timestamp,+tid,+relay`.

## Other things seen

- Startup takes ~34 s: ~10.5 s after "Initialize Input Devices" and 14–21 s in "Creating lookup array for all text
  narrative". The exe is an MSVC **debug build** (run-time stack checks after every call, 0xCC stack fills), which
  likely explains much of it `[?]`.

## Wine DirectMusic trace (s4)

Two runs to the main menu on the s3 rig (headless KWin + Xwayland :71 + metacity), scratch copy and fresh scratch
prefix, Proton Hotfix (hotfix-20261110, prefix "11.0-100"), sound to the `grim_mute` null sink:
- trace1, 80 s: `run_on.sh 71 80 trace1 WINEDEBUG=+timestamp,+tid,+dmime,+dmusic,+dmsynth,+dmloader,+dsound`
  (1.7 M lines, 149 MB), null-sink monitor recorded 45 s from t≈28 s with
  `timeout 45 parec -d grim_mute.monitor --format=s16le --rate=44100 --channels=2`.
- trace2, 75 s: `run_on.sh 71 75 trace2 WINEDEBUG=+timestamp,+tid,+dmime,+dmsynth`, monitor recorded 30 s from
  t≈43 s, plus `pactl list sink-inputs` at t≈55 s.

Raw logs and recordings stay in the scratch folder (`runs/trace1`, `runs/trace2`), not in the repo.

**Setup.** `performance_Init` and one `AddPort` (semi-stub) at startup, the synth then renders 441-sample blocks per 10 ms, i.e. 22.05 kHz (inferred from the render calls). There is no
`gm.dls` in the prefix; dmloader falls back to the host's `/usr/share/sounds/sf2/default-GM.sf2` (FluidR3_GM, 189
instruments loaded) as the default collection: "Failed to find L"C:\\windows\\system32\\drivers\\gm.dls", using system
fallbacks". Proton also logs `err:dmloader:touch_soundfont_used_tag ... STEAM_COMPAT_TRANSCODED_MEDIA_PATH not set`
(harmless outside Steam). `GUID_PerfMasterVolume` is set to 0 (= 0 dB, full volume).

**Segment.** Loaded once at the menu (t≈34.5 s after the first log line) by `loader_GetObject` "loading from
resource": a 0x4CE7-byte (19 687 B) Standard MIDI File, format 1, 13 tracks, division 120, tempo 120. Wine sets its
length to 374 778 music ticks (= 488 quarter notes at 768 PPQ, about 4 min 4 s at 120 bpm). The game calls
`SetParam(GUID_IgnoreBankSelectForGM)` and `SetParam(GUID_Download)` on it; the band track logs "GUID_Download not
handled yet" for the latter, so nothing is downloaded explicitly. No `SetRepeats` call is traced, so it plays with the
default repeat count 0 `[?]` (Wine's `GetRepeats` is called but its value isn't logged). Wine's MIDI parser skips the
SMPTE-offset (0x54) and time-signature (0x58) meta events.

**PlaySegment.** Each call is `PlaySegment(seg, flags 0, start 0, &state)` with a non-NULL state out pointer; Wine
forwards it to `PlaySegmentEx`, which is marked "stub" in the log but does create and start a segment state
(`segment_state_create`, `segment_state_play`, then `segment_state_tick` on the message thread) with no warn/err on
the game thread, so it returns success (inferred from the code path, not logged). The tracks' `Play`/`InitPlay`/
`EndPlay` are fixme stubs for the sequence, band, chord and tempo tracks, but MIDI messages do reach the synth:
~26 300 `synth_PlayBuffer` calls in trace1 (about 120 per restart, mostly not note-ons; the `play_instrument`
warnings below show that note-ons arrive).

**IsPlaying.** Called as `IsPlaying(seg, NULL)`: the segment pointer is the one just played, the segment-state
argument is NULL:
`fixme:dmime:performance_IsPlaying (00EC2E00, 0468F688, 00000000): stub`.
In this build it is an unconditional stub: disassembly of Proton Hotfix's `i386-windows/dmime.dll`
(`_performance_IsPlaying@12` at 0x10010A50) loads `mov eax, 1` on both paths, so it **always returns S_FALSE (1)**,
whatever the arguments. That is why the game restarts the music every frame.

**Rate.** From the first `PlaySegment` on, the game thread does exactly this every frame: `IsPlaying` → `Stop(seg,
NULL, 0, 0)` (semi-stub, "flags parameter 0 not implemented") → `PlaySegment` (start time 0), at a steady **5 per
second** (4 in a few one-second buckets) for the whole run: 218 IsPlaying / 436 Stop log lines (two per call) /
219 PlaySegment in trace1's ~44 s of menu, 192 IsPlaying in trace2. The first IsPlaying comes 0.53 s after the
first PlaySegment. The rate is the same with the lighter trace2 channels, so tracing isn't what limits it.

**Synthesis and output.** dmsynth renders the whole time at real-time rate (22 050 samples per second in both the
idle and the music phase; during music the same samples arrive in ~650 smaller `synth_Render` calls per second
instead of 50). No instrument is ever downloaded to the synth: trace1 has no `Download`/`DownloadInstrument` call at
all on any dm* channel (the game's `SetParam(GUID_Download)` goes to the band track, which ignores it, see above). So
when notes arrive, dmsynth finds no instrument: "Could not find instrument with patch 0x8" and "... patch 0x63"
(659 each in trace1, i.e. on every restart). Both patches *are* in the loaded default collection (its traced
instrument list has bank 0 programs 0x8 and 0x63, 127 distinct patches in all), they just never reach the synth.
The game's audio stream ("Grimoire Steam Release", float32 2ch 48 kHz) is connected to `grim_mute`, not corked, not
muted, 100 % volume. Yet the recorded monitor is **digital silence** in both runs (RMS 1, peak 1 out of 32 767, every
1 s window, 43 s and 28 s), while a test tone sent to the same sink recorded fine (peak 8000). In trace1 the
recording started about 5.6 s before the first `PlaySegment` (log time mapped to wall time via the log's last line and
the file's mtime), so it covers the first, uninterrupted 0.53 s of the segment too, and that was silent as well.
So under this Wine the music is silent independently of the restart loop: the likely cause is that no instruments are
downloaded (GUID_Download unhandled), so every note is dropped `[?]` (not proven by a run with a working download).
Whether music would sound once both IsPlaying and the download work is `[?]`. Whether any sound effects play at the
menu is `[?]`, so the silence says nothing about the effects path.

**Other.** `message_needs_flushing` logs "Unhandled message type 0xb" (DMUS_PMSGT_DIRTY) on each restart. No
segment load failures; the only loader warnings are the gm.dls fallback above.

## Loader self-test in the game (s4)

The runtime's `selftest` mod (off by default) counts calls of the "is it playing?" check 0x490F10 (function hook,
a naked counting stub) and the exe's `Sleep` calls (import hook), and logs them every 5 s; with
`skip_music_restart = true` it also patches 0x609604 `jne` → `jmp` (verified byte patch). Two 75 s runs on the
headless rig, `WINEDLLOVERRIDES="version=n,b"`, settings in `mods\grimoire-mods.toml`, log in `mods\loader.log`:

| Per 5 s at the main menu | music checks | Sleep(200) | other Sleep |
|---|---|---|---|
| Stock | 24–25 | 24–25 | 0 |
| `skip_music_restart = true` | ~3.44 million | 0 | 0 |

So the stall is exactly one `Sleep(200)` per check, and the game calls nothing else that sleeps. With the restart
gone, the main loop spins about 690 000 times a second with no wait at all: the game has no frame limiter of its
own, and the 200 ms sleep was its only pause `[?]` (CPU use not measured; the `dm*=d` workaround likely spins the
same way, since music init fails and the check is skipped). **For music-fix:** answering `IsPlaying` correctly is
not enough by itself to keep the CPU sane; add a short wait per main-loop pass (a frame cap, e.g. `Sleep(1)` or a
~60 fps pace, as an option) `[?]` until CPU use is measured.

Main menu reached at 33.4 s in both runs (unchanged). Unknown-build check: `tools/test/proxy_smoke.c` under Wine
logs "not the supported game build (exe header: link timestamp …); no mods loaded" and forwards all 16 exports.

## The music-fix mod (s5)

`mods/music-fix` (on by default). Addresses it uses, as constants in its `lib.rs`:
- **0x4BA180**, one pass of the game's message pump: it takes one message (0x60D600: `PeekMessageA` without
  removing, then `GetMessageA`), handles it, and runs the per-frame sound update 0x609560 (call at 0x4BA1FB). 71
  call sites (the main loop and modal loops). It does nothing while the byte at **0x6C3146** is 0.
- The performance is created at 0x4903AA with `CLSID_DirectMusicPerformance` and `IID_IDirectMusicPerformance2`.
- The pace point and call sites were found with objdump; the in-game counts below confirm one sound update (one
  `IsPlaying`) per pump pass, so no Ghidra project was needed.

What it does:
- Import hook on `ole32!CoCreateInstance`. When the DirectMusic performance is created, it swaps three slots of
  its vtable: `PlaySegment` (4), `Stop` (5) and `IsPlaying` (14). If creation fails (the `dm*=d` launch option),
  it logs "DirectMusic performance not created (hr 0x80040154)" and wraps nothing.
- `PlaySegment` records the segment and its end: `GetLength` × (`GetRepeats` + 1), converted with
  `MusicToReferenceTime` (difference of music time 0 and the length). Wine implements that conversion: 374 778
  ticks gave 243 996 ms, the same as the 120 bpm arithmetic. Infinite repeats count as "never ends". `Stop` on
  that segment (or on everything) clears the record.
- `IsPlaying`: a real `S_FALSE` becomes `S_OK` while the recorded segment is due to play. Once the real call
  answers `S_OK` even once, every answer is passed through for the rest of the session. Wine's stub never says
  `S_OK`, while native DirectMusic says it while the segment plays (the game would otherwise stall there too). The
  rule is sound in logic but has not been run against native `dmime` `[?]`. Upstream Wine fixed `IsPlaying`
  (merge request 12825, merged 2026-11-30, WineHQ bug 16096; it answers from the segment's play state), so
  wine-12.0-rc1 has it; Proton 11.0, experimental 11.0 and bleeding-edge still have the stub. A Proton with the fix
  answers `S_OK` right after the first `PlaySegment`, and from then on the mod changes nothing. Stopping by segment state alone is not
  matched `[?]` (the game always passes the segment).
- Pace (`frame_pace_fps`, default 60, 0 = off): a naked stub at the start of 0x4BA180 waits until the frame's
  deadline with `MsgWaitForMultipleObjectsEx(QS_ALLINPUT, MWMO_INPUTAVAILABLE)`, so the wait ends when input
  arrives. It skips the wait while a message is queued, because the pump takes only one message per pass, and it
  calls `timeBeginPeriod(1)` for Windows. The pump is not called during startup (0 passes until the menu), so the
  pace cannot slow loading. Its effect on the other callers is in "The pump's callers and the pace (s6)" below.
- `stats_secs` (developer option, default 0) logs the counts every N seconds, and with them the passes and paced
  wait time per calling site (the pump pass's return address, at the preferred base).

Results on the headless rig (:77; scratch copy, Proton Hotfix, `version=n,b`, null sink):

| Run (main menu) | pump passes / 5 s | `IsPlaying` / 5 s | PlaySegment | Grimoire.exe CPU (20 s) |
|---|---|---|---|---|
| music-fix, pace 60 | 304–313 | the same, all answered `S_OK` by the mod | 1 at the menu | 2 % |
| music-fix, pace 0 | 3.0–3.1 million | the same | 1 | 102 % (one core) |
| `dm*=d` + pace 60 | ~310 | 0 (no performance) | 0 | 1 % |
| `dm*=d`, pace 0 | ~3.45 million | 0 | 0 | 100 % |

wineserver stayed at about 1 % in every run. The `dm*=d` rows are the user's current workaround: it spins one
core at the menu, and the pace alone fixes that.

- **Looping:** in a 300 s run the segment started at 34.5 s (log time), and the game stopped and restarted it once,
  between 275 and 280 s, i.e. after its 244 s length. No other restart, and no `Sleep(200)` per frame.
- **Input** (pace 60): 1000 Hz XTEST glides of 1 s and a 125 Hz glide. In the first sample right after a glide
  the cursor was at most a few dozen pixels short (once ~130 px, the glide's last moves still in flight); by the
  next sample (about 1.3 s, the screenshot rate) it sat at its end position and stayed there. No backlog.
- **Cursor offset (headless rig only):** the game cursor follows the pointer exactly, with a fixed offset of
  **+655,+255** root pixels. The same pointer position gives the same cursor position whatever path led there,
  so this is a coordinate mapping, not a lag. The game image (1024×768) is shown scaled 1.25× at (1080,239) on
  the 3440×1440 rootful Xwayland, while the game's mouse coordinates map as if the image started at about
  (425,−16). The game reads the mouse only from window messages (no DirectInput, no `GetCursorPos`), so the
  mismatch comes from Wine or rootful Xwayland's mode emulation, not from the game. It does not occur on the
  user's real desktop (s7, `desktop-lag.md`).
- Music stays silent under Wine (no instruments downloaded, see above); with the restart gone that's unchanged `[?]`.

## The pump's callers and the pace (s6)

Question: does any of the 71 call sites of 0x4BA180 pump once per step of real work or of an animation? If so, the
60-a-second pace would stretch that work. Answer: no such site was found; the pace stays global.

**Static pass** (objdump of the exe; call sites go through the incremental-link thunk 0x408B7A). The 71 sites sit in
62 functions:
- 44 of them reach the game's clock within three calls (the `GetTickCount` wrapper 0x60D770, called through the
  thunk 0x407680, or the `timeGetTime` wrappers 0x4CDA50/0x4CDF90/0x4CE0A0). The two most shared ones are deadline
  loops: **0x58BCA0** ("WaitActiveAnimation", 13 callers) pumps until the animation ends or 10 s pass (it logs
  "WaitActiveAnimation Timed out!" past that), and **0x5A2340** (75 callers) pumps until a given number of
  milliseconds pass, Enter is pressed, or 0x419530 returns 4 `[?]`. Both measure time, not passes.
- The other 18 call no clock routine. Their loops poll input state set from window messages: 0x4B88B0 copies
  the last key from the bytes at 0x6C3438/0x6C3439, and 0x428170 tests whether a control was clicked (0x6C3424 is
  the control, 0x6C3420 = 1). Example: 0x496070 pumps until a flag in its object is set by the click handler.
  The largest, **0x499330**, is the Configuration screen (main menu > Settings; seen in the game at 0x4995BF).

**In the game** (s6, headless rig :73, scratch copy and prefix, Proton Hotfix, `version=n,b`, null sink,
`stats_secs = 1`). The same scripted route was run with `frame_pace_fps = 0` and `= 60`: main menu, Quick Start
(starts with a ready-made party in Briarpatch Woods, no save needed), the opening messages clicked through, then
walking. Sites seen (return address minus 5 = call site):

| Call site | Function | Screen | Passes/s, pace 0 | Passes/s, pace 60 |
|---|---|---|---|---|
| 0x4CBD30 | 0x4CABD0 | main menu | 460 000–625 000 | 62–66 |
| 0x5A4019 | 0x5A3E70 | Quick Start, before the first message (~4 s) | 590 000–827 000 | 62–63 |
| 0x5705CF, 0x570606, 0x5706FD | 0x570430 | message box waiting for a click | 30 000–360 000 | 4–45 |
| 0x5A237D | 0x5A2340 | timed pause between messages | 120 000 | 31–44 |
| 0x5A391C | 0x5A3900 | exploring (walking, turning) | 100 000–140 000 | 43–45 |
| 0x5C5D94 | 0x5C5CE0 | combat: orders screen | not run | 43–46 |
| 0x5953A8 | 0x595040 | combat: a character's attack menu | not run | 43–44 |
| 0x56C605 | 0x56C550 | combat: item picked up on the cursor | not run | 43 |
| 0x4995BF | 0x499330 | Configuration screen | not run | 63 |

With the pace off every site spins at tens of thousands of passes a second or more, so none does one step of work
per pass. Each phase of the route began and ended at the same log second in both runs (menu to 39 s, Quick
Start's first screen 39–43 s, messages 44–52 s, exploring from 53 s), and both runs ended at the same spot.
The combat rows come from a random encounter (a "?FLOWER?") in a longer first run.

Not covered: a combat round playing out (the orders UI was not driven far enough to start one), shops, spells
and the other screens. The round's animation waits go through 0x58BCA0 and 0x5A2340, which are clock-bound (above),
so the pace can only round each wait up to the next frame `[?]` (not watched in play).

**Wait length** `[?]`: at the menu and Quick Start's first screen each paced wait lasts about 15.7 ms (60 passes a
second, as asked). On every in-game screen the waits average 20–23 ms and the rate is 43–46 passes a second,
although the requested wait is at most 16.7 ms. Cause not traced (a slower `MsgWaitForMultipleObjectsEx` wake under
Wine while the game screen is up, or the CPU niced to 19 on the rig). Input still ends a wait at once. Worth
logging requested against actual wait if the user's desktop check finds the game less smooth than with pace 0.


## Silent music under Proton: the instruments (s25)

The "no instruments reach the synth" reading above was right. Three things kept the score silent, all on the
Wine/Proton side (Proton Hotfix hotfix-20261110; source: ValveSoftware/wine `proton_11.0`):

1. **`GUID_Download` is ignored.** The game asks the segment to download its band's instruments with
   `SetParam(GUID_Download, performance)`. Wine's band track (`dlls/dmband/bandtrack.c`) answers that with
   "GUID_Download not handled yet" and does nothing; it implements `GUID_DownloadToAudioPath`, which takes a
   performance or an audio path and downloads every band (`IDirectMusicBand::Download`, which unloads each
   instrument before loading it, so repeating it is safe).
2. **No drum kit.** Wine builds a MIDI file's band from its program changes only (`dlls/dmime/midi.c`); the drum
   channel (MIDI 10) has none in this file, so the kit (patch 0x80000000) is never downloaded: "Could not find
   instrument with patch 0x80000000" on every drum note.
3. **No instrument set in Steam's environment.** dmloader opens `GMFilePath` (`C:\windows\system32\drivers\gm.dls`
   in the prefix's registry) and falls back to `/usr/share/sounds/sf2/default-GM.sf2` or
   `/usr/share/soundfonts/default.sf2` on the host. A Proton prefix has no `gm.dls`, and inside the Flatpak Steam
   and the Steam Linux Runtime container neither host path exists (checked in the Flatpak: no such folders), so a
   game started from Steam has no default collection at all. (The rig runs Proton outside the container, so it saw
   the host's FluidR3 soundfont.) Proton's dmloader also writes a `soundfont-used` tag into
   `STEAM_COMPAT_TRANSCODED_MEDIA_PATH`; what Steam does with it `[?]`.

**Fix (s25–s43; replaced in s44, see "Instrument downloads per patch" below).** music-fix, under Wine only (`ntdll!wine_get_version` present): before each `PlaySegment` it calls the
segment's `SetParam(GUID_DownloadToAudioPath, group −1, performance)`, and once per run downloads the default GM
collection's drum kit (a new loader's `GetObject(GUID_DefaultGMCollection)`, `GetInstrument(0x80000000)`,
`IDirectMusicPerformance::DownloadInstrument` on PChannel 9, kept for the run). The manager (Linux) puts
Microsoft's `gm.dls` into the game's prefix (`gm16.dls` from the DirectX April 2006 redistributable, sha256
`3229b09b…f2c0`, 3 440 660 bytes; the same source and checksum as winetricks' `gmdls`), into `syswow64\drivers` (the
32-bit game's System32 in a 64-bit prefix) and `system32\drivers`. Wine's dmusic reads DLS and SF2 alike.

**Rig (scratch prefix, null sink, `tools/test/musiccheck.sh` and the same recording by hand, 13–15 s of the main
menu):** s23 (no fix) RMS 1, digital silence. Download fix, host FluidR3 soundfont: RMS 600–760 every second;
with the drum kit too: no "Could not find instrument" left (`WINEDEBUG=warn+dmsynth`). Download fix, drums and
Microsoft's `gm.dls` in the prefix: RMS 620–1 080 every second; dmsynth logs only "Unsupported connection" warnings
for some DLS articulation (unhandled modulators, sound not checked by ear). With `gm.dls` but without the loader's
fix the score stays silent (the download in point 1 is missing) `[?]`: not run, read from the code.


## Several songs at once: notes left sounding at a track change (s33)

The user heard jumbled music, as if more than one song were playing at once (PLAN 2.19).

**How the game changes tracks.** 0x609A40 (play track N) stops the current track (0x6099B0), loads the new MIDI
segment and calls 0x490BB0, which stops the slot's segment (0x490CB0, `IDirectMusicPerformance::Stop(seg, NULL,
0, 0)`) and plays the new one as the primary segment (`PlaySegment(seg, 0, 0, &state)`), then sleeps 200 ms. The
per-frame update 0x609560 uses the same 0x490BB0 to restart a track that has ended (the loop). Only one segment
plays at a time; the game uses no secondary segments.

**Wine's side** (ValveSoftware/wine `proton_11.0`, `dlls/dmime/performance.c`). A note goes to the synthesizer as
a note-on, and the same message is requeued for its note-off at the note's end. `Stop` with a segment flushes
that segment's queued messages, the pending note-offs included, and sends no note-off of its own (only a full
`Stop(NULL, NULL)` sends a MIDI system reset). So every note sounding when a track stops never ends: with a
sustained instrument it plays on for the rest of the session. Native DirectMusic ends them.

**Rig (s33, scratch copy, Proton Hotfix, null sink, `WINEDEBUG=+timestamp,trace+dmsynth,fixme+dmime`; every
event the synthesizer handled, note-ons matched with note-offs):** v1.11.0 from the main menu to Quick Start: 5
notes sounding at the `Stop`; two of them (channels 2 and 7, synth strings, programs 50 and 51) were still on
85–88 s later when the run ended. Each change leaves a few more, so after some area changes and fights several
chords of old tracks drone under the new one. In the user's own log three tracks started within 10 s (157 s,
164 s, 167 s).

**Fix (music-fix, under Wine only).** After the game's `Stop`, the mod sends sustain off (CC 64) and All Notes Off
(CC 123) on PChannels 0..15 (`SendPMsg`, `DMUS_MIDI_PMSG`, `TOOL_IMMEDIATE`, reference time = `GetLatencyTime` +
bumper length + 20 ms: after any event Wine may already have handed to the synthesizer, whose events are ordered by
time). If the game's next `PlaySegment` comes before that time, it is started 20 ms after it, so the notes-off
can't cut the new track's first notes. On the rig the game's next `PlaySegment` came 130–330 ms after the `Stop`
every time, so that late start was never needed `[?]` (not exercised). Rig with the fix: menu → Quick Start,
a fight (into combat music and back) and a track's natural end and restart (113 s): 0 notes left sounding after
every change (16 CC 123 handled per change). Not checked by ear; the user's desktop check decides.

## Instrument downloads per patch: the band-download crash (s44)

**Report.** On the rig (s44 crash lane, scratch copy, Proton Hotfix), one of three forward exits from the Tabernacle
of Music (area 53 → Raven Wildes, music 26 → 9) crashed: an access violation reading [0 + 0xC] in Wine's dmsynth
`synth_Download` (Proton Hotfix `i386-windows/dmsynth.dll` +0x3221A) while it walked its wave list, reached from the
area music 0x585310 → 0x609A40 → 0x490BB0 → `PlaySegment` → music-fix's `SetParam(GUID_DownloadToAudioPath)` →
dmband → dmusic → dmsynth. It came in a process on its third Quick Start after several track changes; fresh
processes did not repeat it. +0xC is `struct wave`'s `id` (list entry 8 bytes, ref 4), so a list link was NULL: a
wave freed (or overwritten) while still linked. dmsynth touches that list only under its lock, so it is not a plain
list race `[?]`.

**How the game loads and drops tracks** (Ghidra, s44). 0x609A40 copies the MIDI file out of the pack and calls
0x490940, which calls the loader's `ClearCache(GUID_DirectMusicAllTypes)` and then `GetObject` from memory
(`DMUS_OBJ_MEMORY`), and sets `GUID_StandardMIDIFile` and `GUID_Download` on the new segment, in the first free of 64
slots. 0x490BB0 plays it with `PlaySegment(seg, 0, 0, &slot+8)` and never releases that segment state (0x490940 and
0x490D70 just zero the field). 0x490E60 → 0x490D70 frees the first used slot: `SetParam(GUID_Unload)` (Wine ignores
it) and `Release`. Because of `ClearCache`, Wine's MIDI reader loads the default GM collection anew for every track,
so each segment's bands point at their own instrument objects.

**What music-fix did (s25–s43).** Before every `PlaySegment` (track changes and the loop restarts) it asked the
segment to download its bands. Wine's band download unloads each instrument entry and downloads it again; with a
new collection per track, every track change added a fresh copy of that track's instruments and waves to the
synthesizer, which are never freed (the segments live on through their leaked states).

**Harness** (`tools/test/dmloop.c`, s44): the game's call sequence above without the game, the 41 MIDI files from
the pack (extracted to the scratch folder), random tracks with a restart now and then, under Proton Hotfix in a
scratch prefix with Microsoft's `gm.dls`, null sink. Same seed, resident memory of the process:

| Mode | RSS at the end of 150 changes (mode 1: at 140) | at 360 changes | time for 140 / 360 changes | "Could not find instrument" (warn+dmsynth) |
|---|---|---|---|---|
| 0: no download (the game alone) | 231 MB | – | 125 s / – | 35 in the first 6 changes |
| 1: s25–s43 band download per play | 293 MB | 663 MB | 130 s / 870 s | 0 in 6 changes |
| 2: s44, each patch once | 233 MB | 535 MB | 127 s / 796 s | 0 in 150 changes |
| 3: 2 + the game's segment states released | 234 MB | – | 126 s / – | (not counted) |

So about 1.4 MB per track change, and the slowing down of later changes (all modes: about 1 s per change at first,
4–5 s by change 350), is Wine's and the game's own: the collection reloaded per track and kept by the leaked
segments; releasing the states doesn't free it (mode 3) `[?]` which object holds it. Mode 1 added about 0.35 MB per
change on top (128 MB by change 360) and about 9 % of the time. The C reader in the harness and the mod's Rust
reader give the same programs for all 41 files. **The access violation was not reproduced**: no crash in 380
changes of modes 1 and 2 or 150 of the others, nor in the game (below). Its cause stays `[?]`: the repeated
unload/reload of the same instruments while the synthesizer thread plays their waves is the one part of the path
that music-fix added and no longer uses, but the source shows no unlocked access to the wave list. The new code
still reaches `synth_Download` and the same list walk for each first-time patch, so a list damaged from elsewhere
(heap damage elsewhere in that process, where the crash lane poked memory, or the game's own heap) would fault there
too.

**Fix (music-fix, under Wine only).** music-fix no longer asks Wine's band code to download anything:
- It wraps the game's loader's `GetObject` (vtable slot 3, from the `CoCreateInstance` hook) and reads the program
  changes of every MIDI file the game loads from memory (Wine's MIDI reader makes the band from program numbers
  only, on any channel; the mod does the same). The reader stays inside the loaded data and stops at the first
  malformed event of a track (unit tests; the game's 41 files use 80 different programs).
- Before each `PlaySegment` it downloads, from its own loader's default GM collection (loaded once, kept), every
  program seen so far that isn't downloaded yet, plus piano (program 0, the default) and the drum kit, each once per
  run, on PChannel 0 (the kit on 9), and keeps them: nothing is ever unloaded or downloaded twice. Wine's synth looks
  instruments up by patch, whatever the channel. A segment whose MIDI data wasn't read gets every GM program once
  (a fallback; never logged on the rig). The one performance the game creates (once, at start-up; one "wrapped" line
  in a 6-cycle run) keeps them.

**Rig (s44, scratch copy, Proton Hotfix, `gm.dls` in the prefix, null sink, `tools/test/musicloop.sh`):** 6 cycles
of menu → Quick Start → menu in one process (12 track changes), RMS of 4 s of the sink after each change:

| DLL | game RMS | menu RMS | resident memory, start → after 6 cycles |
|---|---|---|---|
| s44 | 451–909 | 264–311 | 91 → 109 MB |
| before (main) | 309–911 | 263–283 | 91 → 115 MB |

Music plays after every change with the new download (s25: RMS 1 when silent). Loader log: "loader wrapped", one
"instruments downloaded" line (11 patches at the menu), no fallback. A menu → Quick Start → menu cycle with
`WINEDEBUG=warn+dmsynth` (DLL built from the final code): no dmsynth warning at all, so no "Could not find
instrument" (the harness's mode 0 shows the channel works). Old notes still end at a track change (s33
method, `WINEDEBUG=+timestamp,trace+dmsynth`, every synth event matched): the menu → Quick Start and Quick Start
→ menu changes ended 7 and 6 sounding notes, and no note of an earlier track was still on at the end. No crash in
either DLL's runs (the old one didn't crash here either).

## Track changes held the game up (s77, item 2.75)

**Report.** The user's extended play (s77, v2.7.0, `fast-combat` INSTANT): lag during ordinary play, most of all when
combat starts and ends. Their loader log shows the music changing twice in every combat round, and in pairs every few
seconds outside fights (screens with their own track).

**How a fight uses the music** (Ghidra). 0x609A40 (play track n) has 29 callers. The fight loop 0x5C5FB0 plays the
fight track (+0x26E: 2, or 3) at its start; each orders screen 0x5C5CE0 plays track 22; each round 0x5CCDF0 plays
the fight track again; the end 0x5C61A0 plays the area's track (+0x302). So a fight starts with two changes back to
back (2, then 22 at once) and every round has two.

**Cost of one change** (rig :77, music-fix `stats_secs` on: a timing hook on 0x609A40 and on `GetObject` /
`PlaySegment`): 335..480 ms each. About 135..400 ms of it is the game's loader `GetObject` from memory: the game
calls `ClearCache(GUID_DirectMusicAllTypes)` first (0x490940), so Wine's MIDI reader loads the default GM
collection anew for every track. Then 0x490BB0 sleeps 200 ms after `PlaySegment` (`push 0xC8` at 0x490C80, the
call at 0x490C85). A round at INSTANT logged 419..714 ms, of which ~340 ms was one change; the victory notices
360 ms, all of it the change to the area track.

**Fix (music-fix).**
- 0x490C80 `push 200` → `push 0`, on every system (a stall in the game). In its place `IsPlaying` counts a
  segment as playing for 1 s after its `PlaySegment` (`START_GRACE`), whatever DirectMusic answers, so a
  DirectMusic that reports a cued segment as not yet playing can't make the per-frame update 0x609560 restart it
  at once (the reason for the sleep is not known `[?]`; native Windows not tested).
- Under Wine: `GetObject` of a MIDI file from memory keeps each segment (one reference of ours, at most 64; key:
  FNV-1a of the file plus the interface asked for) and hands the same segment back, `AddRef`ed, the next time the
  same file is loaded. The game's `SetParam(GUID_Download / GUID_Unload)` and `Release` on it change nothing
  (Wine ignores the first two; our reference keeps it alive). Native DirectMusic is left alone.
- With the cache the game's next `PlaySegment` follows the `Stop` at once (before, the reload took longer than the
  All Notes Off's lead), so 2.19's late start, never exercised until then, ran at every change, and it broke the
  music: a `synth_preset_noteon` count per second (`WINEDEBUG=+timestamp,trace+dmsynth`) showed ~200 note-ons in
  the second of each change, then 6..7 s with no synthesizer call at all (also the silence in a null-sink
  recording). With the late start off the note-ons ran on evenly, so Wine's start at a music time was the cause
  `[?]` (not traced inside Wine). Replaced: a play that comes before the All Notes Off is due is held back
  (`PENDING`, the segment `AddRef`ed) and started with start 0 from the first pump pass whose latency time has
  reached it (a pass every ~16 ms); a `Stop` of it or a newer play drops it. Without the pump hook (pace and
  stats both 0) the play waits in place instead, at most 150 ms. The held-back play gets no segment state (the
  game zeroes that field and never uses it).
- Rig :78 with the trace (INSTANT, two fights, ~12 changes): note-ons every second throughout (6..35 a second),
  no burst and no silence. Notes left sounding after a change were not counted this time (the trace has no
  note-off line); the All Notes Off itself is unchanged from 2.19.

**Rig (:77, scratch copy, Proton Hotfix, null sink, INSTANT, eight Quick Start characters, `encounter_every_step`):**
the first load of each track 137..155 ms (no 200 ms after it), every later change 0 ms. Rounds 114..384 ms (were
419..714), victory notices 10..11 ms after the last round (were 360..393). Over five fights and ~40 changes the
game's VmRSS stayed at 965 MB (965 292 → 965 720 kB, before the hold-back above); without the cache the user's log showed segment addresses
climbing ~40 MB every ~30 changes. The replayed track sounds: 15 s of the orders screen's track 22 after a round
(cached), RMS 100..1400 every second with no idle sound played. Not checked by ear.

The developer timing stays behind `stats_secs` (> 0): a line per track change (total, `GetObject`,
`PlaySegment`, the rest) and any gap of 120 ms or more between pump passes.
