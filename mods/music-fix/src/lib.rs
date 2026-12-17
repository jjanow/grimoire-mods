//! music-fix: the Wine/Proton "slow mouse" (docs/findings/music-stall.md).
//!
//! Wine's `IDirectMusicPerformance::IsPlaying` always answers `S_FALSE`, so the game's per-frame sound update
//! restarts the music every frame, and each restart sleeps 200 ms. This mod:
//! - hooks the exe's `ole32!CoCreateInstance`; when it creates the DirectMusic performance, it wraps the
//!   performance's `PlaySegment`, `Stop` and `IsPlaying` (vtable swap);
//! - remembers when the last segment started and how long it lasts (`GetLength` x (`GetRepeats` + 1), converted
//!   with `MusicToReferenceTime`, or at 120 bpm if that fails);
//! - turns a real `S_FALSE` into `S_OK` while that segment is due to play, so the game restarts it only when it
//!   has really ended (it loops as intended). Once the real `IsPlaying` has said `S_OK` even once, the DirectMusic
//!   in use implements it (native DirectMusic, or a fixed Wine), and every answer is passed through unchanged;
//! - paces the game's message-pump pass to `frame_pace_fps` (default 60, 0 = off). Without the restart the game
//!   has no wait at all and spins its main loop. The wait ends early as soon as input arrives, and is skipped
//!   while input is queued, since the pump takes only one message per pass.
//!   fast-combat turns the pace off in a fight's animation waits and instant pauses (`grim_runtime::pace`).
//!
//! - under Wine only: downloads the instruments the music needs. The game asks each segment to download its band
//!   with `SetParam(GUID_Download)`, which Wine's band track ignores ("not handled yet"), so no instrument reached
//!   the synthesizer and the music was silent. The mod wraps the game's loader's `GetObject`, reads the program
//!   changes of every MIDI file the game loads from memory, and before each `PlaySegment` downloads the
//!   instruments not yet downloaded (plus piano and the GM drum kit, which Wine's MIDI band leaves out) from its
//!   own copy of the default GM collection, once per run, and keeps them. It never asks Wine's band code to
//!   download (s25-s43 did, per play: under Wine that reloaded each band's instruments at every track start and
//!   kept a new copy of them for every track; a crash in the synthesizer's wave list was seen once on that path,
//!   cause not pinned down, s44).
//!   Native DirectMusic is left alone.
//! - under Wine only: ends the old track's notes when the game stops it (2.19, a "mash of several songs"). Wine's
//!   `Stop` throws away the queued note-offs of notes already sounding, so at every track change (area, fight,
//!   menu) a few notes of the old track played on for good (on the rig, the menu track's synth strings for the
//!   rest of the run). After the game's `Stop`, the mod sends sustain off and All Notes Off on PChannels 0..15,
//!   timed just after the last event Wine may already have handed to the synthesizer (latency time plus the
//!   bumper); a `PlaySegment` that comes before that is held back and started from the next pump pass after it,
//!   so the new track's first notes are not cut (s77; a start at a later music time broke the music once
//!   changes came quickly).
//!
//! - track changes (0x609A40, 29 callers, twice in every combat round): the game's `Sleep(200)` after the new
//!   track's `PlaySegment` (0x490BB0) is removed on every system; `IsPlaying` counts a segment as playing for 1 s
//!   after it starts instead. Under Wine only, each MIDI track the game loads is kept and handed back at its next
//!   load (the game clears the loader's cache first, so Wine reread the GM collection at every change, s77).
//!
//! If `CoCreateInstance` fails for the performance (DirectMusic disabled), nothing is wrapped; the pace still runs.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use grim_runtime::{ModCtx, ModDef, guard, swap_vtable};

pub static MOD: ModDef = ModDef {
    id: "music-fix",
    about: "Fixes the slow mouse under Proton (music restarted every frame) and paces the main loop.",
    enabled: true,
    defaults: "# Main-loop pace in passes per second; 0 turns it off.\nframe_pace_fps = 60\n\
               # Developers: log call counts (and pump passes per calling site) every N seconds (0 = off).\nstats_secs = 0",
    init,
};

const ID: &str = "music-fix";

// ---- addresses (build 4388404, preferred base 0x400000; confirmed s5 unless noted) ----

/// One pass of the game's message pump: takes one message (0x60D600), handles it, then runs the per-frame sound
/// update (0x609560, called at 0x4BA1FB). Called from 71 places (main loop and modal loops). Prologue
/// `push ebp; mov ebp, esp; sub esp, 0x28`.
const PUMP_PASS: u32 = 0x004B_A180;
const PUMP_PASS_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];
/// Byte flag; the pump pass does nothing while it is 0 (its first test).
const PUMP_ACTIVE: u32 = 0x006C_3146;
/// In 0x490BB0 (play a track: Stop, PlaySegment, then `Sleep(200)`): the `push 200` of that Sleep. Made
/// `push 0`: the game stood still 200 ms at every track change, twice in every combat round (s77).
const TRACK_SLEEP_PUSH: u32 = 0x0049_0C80;
const TRACK_SLEEP_OLD: [u8; 5] = [0x68, 0xC8, 0x00, 0x00, 0x00];
const TRACK_SLEEP_NEW: [u8; 5] = [0x68, 0x00, 0x00, 0x00, 0x00];
// Not hooked, for reference (s4): 0x609560 per-frame sound update; 0x490F10 "is the music playing?" check;
// 0x490BB0 "play track" (Stop, PlaySegment, Sleep(200)). The performance is created at 0x4903AA with
// CLSID_DirectMusicPerformance and IID_IDirectMusicPerformance2.

// ---- COM ----

#[repr(C)]
#[derive(PartialEq, Eq)]
struct Guid(u32, u16, u16, [u8; 8]);

const CLSID_DIRECT_MUSIC_PERFORMANCE: Guid = Guid(
    0xD2AC_2881,
    0xB39B,
    0x11D1,
    [0x87, 0x04, 0x00, 0x60, 0x08, 0x93, 0xB1, 0xBD],
);

const CLSID_DIRECT_MUSIC_LOADER: Guid = Guid(
    0xD2AC_2892,
    0xB39B,
    0x11D1,
    [0x87, 0x04, 0x00, 0x60, 0x08, 0x93, 0xB1, 0xBD],
);
const IID_IDIRECT_MUSIC_LOADER: Guid = Guid(
    0x2FFA_ACA2,
    0x5DCA,
    0x11D2,
    [0xAF, 0xA6, 0x00, 0xAA, 0x00, 0x24, 0xD8, 0xB6],
);
const CLSID_DIRECT_MUSIC_COLLECTION: Guid = Guid(
    0x480F_F4B0,
    0x28B2,
    0x11D1,
    [0xBE, 0xF7, 0x00, 0xC0, 0x4F, 0xBF, 0x8F, 0xEF],
);
const IID_IDIRECT_MUSIC_COLLECTION: Guid = Guid(
    0xD2AC_287C,
    0xB39B,
    0x11D1,
    [0x87, 0x04, 0x00, 0x60, 0x08, 0x93, 0xB1, 0xBD],
);
const GUID_DEFAULT_GM_COLLECTION: Guid = Guid(
    0xF17E_8673,
    0xC3B4,
    0x11D1,
    [0x87, 0x0B, 0x00, 0x60, 0x08, 0x93, 0xB1, 0xBD],
);
const CLSCTX_INPROC_SERVER: u32 = 1;
const DMUS_OBJ_OBJECT: u32 = 1;
const DMUS_OBJ_CLASS: u32 = 2;
/// `DMUS_OBJ_MEMORY`: the object is loaded from `pbMemData` / `llMemLength`.
const DMUS_OBJ_MEMORY: u32 = 0x400;
/// `DMUS_OBJECTDESC.llMemLength` and `pbMemData`, as indexes into `ObjDesc::rest` (byte offsets 832 and 840).
const DESC_MEM_LENGTH: usize = 198;
const DESC_MEM_DATA: usize = 200;
/// Largest MIDI file read for its program changes (the game's largest is 51 070 bytes).
const MIDI_MAX: usize = 1 << 20;
/// The GM drum kit's patch (`F_INSTRUMENT_DRUMS`, bank 0, program 0), on MIDI channel 10.
const DRUM_KIT_PATCH: u32 = 0x8000_0000;
const DRUM_PCHANNEL: u32 = 9;
/// Index of the drum kit in the wanted/downloaded sets (0..127 are GM programs).
const DRUM_KIT: usize = 128;
const N_PATCHES: usize = 129;

/// `DMUS_OBJECTDESC` (dmusici.h), 848 bytes on x86; every field after the two GUIDs is left zero.
#[repr(C)]
struct ObjDesc {
    size: u32,
    valid: u32,
    object: Guid,
    class: Guid,
    rest: [u32; 202],
}
const _: () = assert!(std::mem::size_of::<ObjDesc>() == 848);

/// `DMUS_MIDI_PMSG` (dmusici.h, default packing): `DMUS_PMSG_PART` with `rtTime` 8-aligned, then the MIDI bytes.
#[repr(C)]
struct MidiPMsg {
    size: u32,
    rt_time: i64,
    mt_time: i32,
    flags: u32,
    pchannel: u32,
    virtual_track: u32,
    tool: usize,
    graph: usize,
    kind: u32,
    voice: u32,
    group: u32,
    unk_user: usize,
    status: u8,
    byte1: u8,
    byte2: u8,
    pad: u8,
}
const _: () = assert!(std::mem::size_of::<MidiPMsg>() == 64 || std::mem::size_of::<usize>() != 4);
const DMUS_PMSGF_REFTIME: u32 = 1;
const DMUS_PMSGF_TOOL_IMMEDIATE: u32 = 4;
const DMUS_PMSGT_MIDI: u32 = 0;
const MIDI_CONTROL_CHANGE: u8 = 0xB0;
const MIDI_CC_SUSTAIN: u8 = 0x40;
const MIDI_CC_ALL_NOTES_OFF: u8 = 0x7B;
/// `DMUS_SEGF_REFTIME`: the start time is reference time.
const DMUS_SEGF_REFTIME: u32 = 0x40;
/// Reference time is in 100 ns units.
const RT_PER_MS: i64 = 10_000;
/// Margin after Wine's hand-over horizon for the All Notes Off, and again for the new track's start [?] (chosen,
/// not measured: synth events are ordered by position, so anything after the horizon is enough).
const NOTES_OFF_MARGIN_MS: i64 = 20;

const S_OK: i32 = 0;
const S_FALSE: i32 = 1;

/// `IDirectMusicPerformance` vtable slots (same in `IDirectMusicPerformance2/8`).
const PERF_PLAY_SEGMENT: usize = 4;
const PERF_GET_BUMPER_LENGTH: usize = 10;
const PERF_SEND_PMSG: usize = 11;
const PERF_ALLOC_PMSG: usize = 16;
const PERF_FREE_PMSG: usize = 17;
const PERF_GET_LATENCY_TIME: usize = 35;
const PERF_STOP: usize = 5;
const PERF_MUSIC_TO_REFERENCE_TIME: usize = 12;
const PERF_IS_PLAYING: usize = 14;
const PERF_DOWNLOAD_INSTRUMENT: usize = 29;
/// `IDirectMusicLoader::GetObject`, `IDirectMusicCollection::GetInstrument`.
const LOADER_GET_OBJECT: usize = 3;
const COLL_GET_INSTRUMENT: usize = 3;
/// `IDirectMusicSegment` vtable slots.
const SEG_GET_LENGTH: usize = 3;
const SEG_GET_REPEATS: usize = 5;
const DMUS_SEG_REPEAT_INFINITE: u32 = 0xFFFF_FFFF;
/// DirectMusic's ticks per quarter note.
const DMUS_PPQ: u64 = 768;

type CoCreateInstanceFn =
    extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
type PlaySegmentFn =
    extern "system" fn(*mut c_void, *mut c_void, u32, i64, *mut *mut c_void) -> i32;
type StopFn = extern "system" fn(*mut c_void, *mut c_void, *mut c_void, i32, u32) -> i32;
type IsPlayingFn = extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
type MusicToRefFn = extern "system" fn(*mut c_void, i32, *mut i64) -> i32;
type GetLengthFn = extern "system" fn(*mut c_void, *mut i32) -> i32;
type GetRepeatsFn = extern "system" fn(*mut c_void, *mut u32) -> i32;
type GetObjectFn =
    extern "system" fn(*mut c_void, *mut ObjDesc, *const Guid, *mut *mut c_void) -> i32;
type GetInstrumentFn = extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type DownloadInstrumentFn = extern "system" fn(
    *mut c_void,
    *mut c_void,
    u32,
    *mut *mut c_void,
    *mut c_void,
    u32,
    *mut *mut c_void,
    *mut u32,
    *mut u32,
) -> i32;
type GetBumperFn = extern "system" fn(*mut c_void, *mut u32) -> i32;
type SendPMsgFn = extern "system" fn(*mut c_void, *mut MidiPMsg) -> i32;
type AllocPMsgFn = extern "system" fn(*mut c_void, u32, *mut *mut MidiPMsg) -> i32;
type FreePMsgFn = extern "system" fn(*mut c_void, *mut MidiPMsg) -> i32;
type GetLatencyFn = extern "system" fn(*mut c_void, *mut i64) -> i32;

static CO_CREATE_ORIG: AtomicUsize = AtomicUsize::new(0);
static PLAY_ORIG: AtomicUsize = AtomicUsize::new(0);
static STOP_ORIG: AtomicUsize = AtomicUsize::new(0);
static IS_PLAYING_ORIG: AtomicUsize = AtomicUsize::new(0);
static GET_OBJECT_ORIG: AtomicUsize = AtomicUsize::new(0);

/// Running under Wine: download instruments ourselves (see the module notes).
static WINE: AtomicBool = AtomicBool::new(false);
/// Instruments downloaded (one per patch per run).
static N_DOWNLOADS: AtomicU32 = AtomicU32::new(0);

/// Under Wine: the instruments the music needs and the ones already downloaded (see `download_instruments`).
struct Instruments {
    /// Patches seen in the MIDI files the game loaded (GM program 0..127, `DRUM_KIT`).
    wanted: [bool; N_PATCHES],
    /// Patches already tried (downloaded or failed): each is tried once per run.
    tried: [bool; N_PATCHES],
    /// The last segments read from MIDI data; a segment played that isn't here gets every GM instrument.
    parsed: Vec<usize>,
    /// Our own loader's default GM collection, kept for the run (0 until loaded; `usize::MAX`: failed).
    collection: usize,
    logged: bool,
}
static INSTRUMENTS: Mutex<Instruments> = Mutex::new(Instruments {
    wanted: [false; N_PATCHES],
    tried: [false; N_PATCHES],
    parsed: Vec::new(),
    collection: 0,
    logged: false,
});
/// Segments remembered in `Instruments::parsed`.
const PARSED_KEEP: usize = 64;

/// Reference time of the last All Notes Off sent after a `Stop` (0 = none); the next `PlaySegment` starts after it.
static NOTES_OFF_AT: AtomicU64 = AtomicU64::new(0);
static NOTES_OFF_LOGGED: AtomicBool = AtomicBool::new(false);

/// The real `IsPlaying` has answered `S_OK` once: pass everything through from then on.
static TRUST_REAL: AtomicBool = AtomicBool::new(false);

/// The segment last started with `PlaySegment` and when it is due to end.
struct Playing {
    seg: usize,
    until: Option<Instant>, // None: repeats forever
    /// When `PlaySegment` returned; `IsPlaying` counts the segment as playing for `START_GRACE` after it.
    since: Instant,
}
/// A segment just started counts as playing this long, whatever `IsPlaying` says: the game used to sleep 200 ms
/// after `PlaySegment`, which music-fix removes, and a DirectMusic that reports a segment cued but not yet
/// sounding as not playing must not make the per-frame update restart it at once.
const START_GRACE: Duration = Duration::from_millis(1000);
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);
/// Last segment whose length was logged, so each is logged once.
static LOGGED_SEG: AtomicUsize = AtomicUsize::new(0);

// Counters for `stats_secs`.
static N_PASSES: AtomicU32 = AtomicU32::new(0);
static N_WAITS: AtomicU32 = AtomicU32::new(0);
static N_IS_PLAYING: AtomicU32 = AtomicU32::new(0);
static N_OVERRIDES: AtomicU32 = AtomicU32::new(0);
static N_REAL_OK: AtomicU32 = AtomicU32::new(0);
static N_PLAYS: AtomicU32 = AtomicU32::new(0);
static N_STOPS: AtomicU32 = AtomicU32::new(0);

// Developer timing (`stats_secs` > 0): microseconds spent in GetObject and PlaySegment (with the instrument
// downloads) during the current track change, and the last pump pass's time, for gaps between passes.
static T_GET_US: AtomicU64 = AtomicU64::new(0);
static T_PLAY_US: AtomicU64 = AtomicU64::new(0);
static LAST_PASS_US: AtomicU64 = AtomicU64::new(0);
static TRACK_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Pump-pass gaps at least this long are logged with `stats_secs` (milliseconds).
const GAP_LOG_MS: u64 = 120;
/// 0x609A40 "play track n" (cdecl, one argument): stop, load from the pack, Stop/PlaySegment/Sleep(200) at 0x490BB0.
const PLAY_TRACK: u32 = 0x0060_9A40;
const PLAY_TRACK_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x14];

/// # Safety
/// `obj` must be a live COM object with more than `slot` vtable entries.
unsafe fn method(obj: *mut c_void, slot: usize) -> usize {
    // SAFETY: the caller's contract.
    unsafe { *(*(obj as *const *const usize)).add(slot) }
}

extern "system" fn co_create_detour(
    clsid: *const Guid,
    outer: *mut c_void,
    ctx: u32,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    // SAFETY: the original, stored before the import slot was swapped.
    let orig: CoCreateInstanceFn =
        unsafe { std::mem::transmute(CO_CREATE_ORIG.load(Ordering::Relaxed)) };
    let hr = orig(clsid, outer, ctx, iid, out);
    guard::call_or(
        ID,
        || {
            // SAFETY: CoCreateInstance's arguments as the game passed them; `out` is valid on success.
            unsafe {
                if clsid.is_null() {
                    return;
                }
                if *clsid == CLSID_DIRECT_MUSIC_LOADER {
                    if hr >= 0
                        && !out.is_null()
                        && !(*out).is_null()
                        && WINE.load(Ordering::Relaxed)
                    {
                        wrap_loader(*out);
                    }
                    return;
                }
                if *clsid != CLSID_DIRECT_MUSIC_PERFORMANCE {
                    return;
                }
                if hr < 0 || out.is_null() || (*out).is_null() {
                    grim_runtime::log(&format!(
                        "{ID}: DirectMusic performance not created (hr {hr:#010x}); no music, nothing to fix"
                    ));
                    return;
                }
                wrap_performance(*out);
            }
        },
        || (),
    );
    hr
}

/// Wraps the game's DirectMusic loader's `GetObject` (under Wine only), to read the MIDI files it loads.
///
/// # Safety
/// `loader` is a live `IDirectMusicLoader`.
unsafe fn wrap_loader(loader: *mut c_void) {
    // SAFETY: a loader's vtable has more than 3 entries; the detour matches GetObject's signature.
    let r = unsafe {
        swap_vtable(
            *(loader as *const *const usize),
            LOADER_GET_OBJECT,
            get_object_detour as *const () as usize,
        )
    };
    match r {
        Ok(Some(orig)) => {
            GET_OBJECT_ORIG.store(orig, Ordering::Relaxed);
            grim_runtime::log(&format!(
                "{ID}: Wine: DirectMusic loader wrapped (GetObject)"
            ));
        }
        Ok(None) => {} // already wrapped (shared vtable)
        Err(e) => guard::fail(ID, &format!("loader vtable: {e}")),
    }
}

/// # Safety
/// `perf` is a live `IDirectMusicPerformance`.
unsafe fn wrap_performance(perf: *mut c_void) {
    // SAFETY: a performance's vtable has more than 14 entries; detours match the method signatures.
    unsafe {
        let vt = *(perf as *const *const usize);
        for (slot, detour, store) in [
            (
                PERF_PLAY_SEGMENT,
                play_detour as *const () as usize,
                &PLAY_ORIG,
            ),
            (PERF_STOP, stop_detour as *const () as usize, &STOP_ORIG),
            (
                PERF_IS_PLAYING,
                is_playing_detour as *const () as usize,
                &IS_PLAYING_ORIG,
            ),
        ] {
            match swap_vtable(vt, slot, detour) {
                Ok(Some(orig)) => store.store(orig, Ordering::Relaxed),
                Ok(None) => {} // already wrapped (shared vtable)
                Err(e) => {
                    guard::fail(ID, &format!("vtable slot {slot}: {e}"));
                    return;
                }
            }
        }
    }
    grim_runtime::log(&format!(
        "{ID}: DirectMusic performance wrapped (PlaySegment, Stop, IsPlaying)"
    ));
}

/// How long `seg` plays, or `None` for "forever". Logs the numbers once per segment.
///
/// # Safety
/// `perf` and `seg` are live DirectMusic objects.
unsafe fn segment_duration(perf: *mut c_void, seg: *mut c_void) -> Option<Duration> {
    // SAFETY: slots of IDirectMusicSegment / IDirectMusicPerformance.
    unsafe {
        let get_length: GetLengthFn = std::mem::transmute(method(seg, SEG_GET_LENGTH));
        let get_repeats: GetRepeatsFn = std::mem::transmute(method(seg, SEG_GET_REPEATS));
        let to_ref: MusicToRefFn = std::mem::transmute(method(perf, PERF_MUSIC_TO_REFERENCE_TIME));
        let mut len = 0i32;
        let hr_len = get_length(seg, &mut len);
        let mut repeats = 0u32;
        let hr_rep = get_repeats(seg, &mut repeats);
        if hr_rep < 0 {
            repeats = 0;
        }
        let len = if hr_len < 0 { 0 } else { len.max(0) as u64 };
        // At 120 bpm: ticks / PPQ quarter notes of 0.5 s.
        let at_120_ms = len * 500 / DMUS_PPQ;
        // Reference time is in 100 ns units; take the difference so the performance's time base cancels.
        let (mut r0, mut r1) = (0i64, 0i64);
        let hr0 = to_ref(perf, 0, &mut r0);
        let hr1 = to_ref(perf, len as i32, &mut r1);
        let ref_ms = (hr0 >= 0 && hr1 >= 0 && r1 > r0).then(|| ((r1 - r0) / 10_000) as u64);
        // Trust the conversion only within 1/8..8 of the 120 bpm figure [?] (guards against an unset tempo map).
        let one_ms = match ref_ms {
            Some(ms) if at_120_ms > 0 && ms >= at_120_ms / 8 && ms <= at_120_ms * 8 => ms,
            _ => at_120_ms,
        };
        let total = (repeats != DMUS_SEG_REPEAT_INFINITE)
            .then(|| Duration::from_millis(one_ms * (repeats as u64 + 1)));
        if LOGGED_SEG.swap(seg as usize, Ordering::Relaxed) != seg as usize {
            grim_runtime::log(&format!(
                "{ID}: segment {seg:p}: length {len} ticks (hr {hr_len:#x}), repeats {repeats} (hr {hr_rep:#x}), \
                 MusicToReferenceTime {ref_ms:?} ms, at 120 bpm {at_120_ms} ms; due to play {total:?}"
            ));
        }
        total
    }
}

/// GM programs (0..127) a Standard MIDI File selects with program changes, as Wine's MIDI reader turns them into
/// band instruments (program number only, any channel). Reads only within `data`; stops at the first malformed
/// event of a track.
fn midi_programs(data: &[u8], out: &mut [bool; N_PATCHES]) {
    fn be32(d: &[u8], o: usize) -> Option<usize> {
        d.get(o..o + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    /// A variable-length quantity at `*p`, advancing `*p`.
    fn vlq(d: &[u8], p: &mut usize) -> Option<usize> {
        let mut v = 0usize;
        for _ in 0..4 {
            let b = *d.get(*p)?;
            *p += 1;
            v = (v << 7) | (b & 0x7F) as usize;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    if data.len() < 14 || &data[..4] != b"MThd" {
        return;
    }
    let Some(hlen) = be32(data, 4) else { return };
    let mut o = 8usize.saturating_add(hlen);
    while let (Some(id), Some(len)) = (data.get(o..o + 4), be32(data, o + 4)) {
        let start = o + 8;
        let end = start.saturating_add(len).min(data.len());
        if id == b"MTrk" {
            let trk = &data[..end];
            let (mut p, mut running) = (start, 0u8);
            while p < end {
                if vlq(trk, &mut p).is_none() {
                    break;
                }
                let Some(&b) = trk.get(p) else { break };
                let status = if b & 0x80 != 0 {
                    p += 1;
                    if b < 0xF0 {
                        running = b;
                    }
                    b
                } else {
                    running
                };
                match status {
                    0xFF => {
                        p += 1; // meta type
                        match vlq(trk, &mut p) {
                            Some(l) => p = p.saturating_add(l),
                            None => break,
                        }
                    }
                    0xF0 | 0xF7 => match vlq(trk, &mut p) {
                        Some(l) => p = p.saturating_add(l),
                        None => break,
                    },
                    0xC0..=0xCF => {
                        let Some(&prog) = trk.get(p) else { break };
                        out[(prog & 0x7F) as usize] = true;
                        p += 1;
                    }
                    0xD0..=0xDF => p += 1,
                    0x80..=0xEF => p += 2,
                    _ => break, // data byte without a running status, or a system common message
                }
            }
        }
        o = start.saturating_add(len);
    }
}

/// The MIDI file a `GetObject` call loads from memory (`DMUS_OBJ_MEMORY`, starting with `MThd`), if it is one.
///
/// # Safety
/// `desc` is null or the caller's `DMUS_OBJECTDESC`, whose memory block (if any) is readable.
unsafe fn midi_of<'a>(desc: *const ObjDesc) -> Option<&'a [u8]> {
    if desc.is_null() {
        return None;
    }
    // SAFETY: the caller's contract; the size is checked before the rest is read.
    unsafe {
        let d = &*desc;
        if d.size as usize != std::mem::size_of::<ObjDesc>() || d.valid & DMUS_OBJ_MEMORY == 0 {
            return None;
        }
        let len = d.rest[DESC_MEM_LENGTH] as usize;
        let hi = d.rest[DESC_MEM_LENGTH + 1];
        let ptr = d.rest[DESC_MEM_DATA] as usize as *const u8;
        if ptr.is_null() || hi != 0 || !(14..=MIDI_MAX).contains(&len) {
            return None;
        }
        let data = std::slice::from_raw_parts(ptr, len);
        (&data[..4] == b"MThd").then_some(data)
    }
}

/// FNV-1a over the MIDI file, with its length: the key of `SEGMENTS`.
fn midi_key(data: &[u8]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64 ^ data.len() as u64;
    for &b in data {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    h
}

/// Under Wine: the segments loaded so far, by MIDI file (key, interface asked for, segment). Each holds one
/// reference of ours, kept for the run, so the game's `Release` never frees it.
struct SegmentCache {
    list: Vec<(u64, [u8; 16], usize)>,
    hits: u32,
}
static SEGMENTS: Mutex<SegmentCache> = Mutex::new(SegmentCache {
    list: Vec::new(),
    hits: 0,
});
/// At most this many segments kept (the game has about 30 tracks); past it, loads are no longer kept.
const SEGMENTS_KEEP: usize = 64;
const UNKNOWN_ADDREF: usize = 1;

/// `IDirectMusicLoader::GetObject` of the game's loader. Under Wine, for a segment loaded from a MIDI file in
/// memory (every track change, 0x490940):
/// - a track loaded before is handed back from `SEGMENTS` (one more reference) instead of being loaded again.
///   Wine's MIDI reader loads the default GM collection anew for every load, since the game clears the loader's
///   cache first: about 135..400 ms a track change on the rig (s77), twice in every combat round;
/// - notes the programs the file selects (see `download_instruments`).
extern "system" fn get_object_detour(
    loader: *mut c_void,
    desc: *mut ObjDesc,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> i32 {
    // SAFETY: the original method, stored before the slot was swapped.
    let orig: GetObjectFn = unsafe { std::mem::transmute(GET_OBJECT_ORIG.load(Ordering::Relaxed)) };
    let wine = WINE.load(Ordering::Relaxed);
    // SAFETY: the game's DMUS_OBJECTDESC and its memory block.
    let midi = if wine && !out.is_null() && !iid.is_null() {
        guard::call_or(ID, || unsafe { midi_of(desc) }, || None)
    } else {
        None
    };
    let key = midi.map(|m| {
        // SAFETY: a GUID is 16 readable bytes.
        let i = unsafe { *(iid as *const [u8; 16]) };
        (midi_key(m), i)
    });
    if let Some((k, i)) = key {
        let cached = guard::call_or(
            ID,
            || {
                let mut c = SEGMENTS.lock().unwrap_or_else(|e| e.into_inner());
                let seg = c.list.iter().find(|e| e.0 == k && e.1 == i).map(|e| e.2)?;
                c.hits += 1;
                if c.hits == 1 {
                    grim_runtime::log(&format!(
                        "{ID}: Wine: a track loaded before was taken from memory (no reload at each track change)"
                    ));
                }
                Some(seg)
            },
            || None,
        );
        if let Some(seg) = cached {
            // SAFETY: a live segment we hold a reference on; slot 1 is IUnknown::AddRef.
            unsafe {
                let add_ref: extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(method(seg as *mut c_void, UNKNOWN_ADDREF));
                add_ref(seg as *mut c_void);
                *out = seg as *mut c_void;
            }
            note_programs(midi, seg);
            return S_OK;
        }
    }
    let t = now_us();
    let hr = orig(loader, desc, iid, out);
    T_GET_US.fetch_add(now_us() - t, Ordering::Relaxed);
    if hr >= 0
        && let Some((k, i)) = key
    {
        // SAFETY: `out` was checked above; the loader has just written it.
        let seg = unsafe { *out } as usize;
        if seg != 0 {
            guard::call_or(
                ID,
                || {
                    let mut c = SEGMENTS.lock().unwrap_or_else(|e| e.into_inner());
                    if c.list.len() < SEGMENTS_KEEP {
                        // SAFETY: the segment the loader has just returned; slot 1 is IUnknown::AddRef.
                        unsafe {
                            let add_ref: extern "system" fn(*mut c_void) -> u32 =
                                std::mem::transmute(method(seg as *mut c_void, UNKNOWN_ADDREF));
                            add_ref(seg as *mut c_void);
                        }
                        c.list.push((k, i, seg));
                    }
                },
                || (),
            );
            note_programs(midi, seg);
        }
    }
    hr
}

/// Notes the programs a MIDI file selects, for the segment loaded from it (see `download_instruments`).
fn note_programs(midi: Option<&[u8]>, seg: usize) {
    let Some(data) = midi else { return };
    guard::call_or(
        ID,
        || {
            let mut ins = INSTRUMENTS.lock().unwrap_or_else(|e| e.into_inner());
            midi_programs(data, &mut ins.wanted);
            if !ins.parsed.contains(&seg) {
                if ins.parsed.len() >= PARSED_KEEP {
                    ins.parsed.remove(0);
                }
                ins.parsed.push(seg);
            }
        },
        || (),
    );
}

/// Downloads to the performance every wanted instrument not yet tried, from our own loader's default GM
/// collection, and keeps them for the rest of the run (never unloaded). Piano and the drum kit are always
/// wanted; a segment whose MIDI data wasn't read gets every GM program. Called before each `PlaySegment`.
///
/// # Safety
/// `perf` is a live `IDirectMusicPerformance`; COM is initialised on this thread (the game made the performance).
unsafe fn download_instruments(perf: *mut c_void, seg: *mut c_void) {
    let mut ins = INSTRUMENTS.lock().unwrap_or_else(|e| e.into_inner());
    ins.wanted[0] = true;
    ins.wanted[DRUM_KIT] = true;
    if !ins.parsed.contains(&(seg as usize)) && !ins.tried[1..DRUM_KIT].iter().all(|&t| t) {
        grim_runtime::log(&format!(
            "{ID}: Wine: segment {seg:p} wasn't read from MIDI data; downloading every GM instrument"
        ));
        ins.wanted[..DRUM_KIT].fill(true);
    }
    if (0..N_PATCHES).all(|i| !ins.wanted[i] || ins.tried[i]) {
        return;
    }
    if ins.collection == 0 {
        // SAFETY: the caller's contract.
        ins.collection = match unsafe { load_gm_collection() } {
            Ok(c) => c,
            Err(e) => {
                grim_runtime::log(&format!("{ID}: Wine: no instruments downloaded: {e}"));
                usize::MAX
            }
        };
    }
    if ins.collection == usize::MAX {
        return;
    }
    let coll = ins.collection as *mut c_void;
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for i in 0..N_PATCHES {
        if !ins.wanted[i] || ins.tried[i] {
            continue;
        }
        ins.tried[i] = true;
        let (patch, pchannel) = if i == DRUM_KIT {
            (DRUM_KIT_PATCH, DRUM_PCHANNEL)
        } else {
            (i as u32, 0)
        };
        // SAFETY: slots of IDirectMusicCollection and IDirectMusicPerformance per dmusici.h / dmusicc.h. The
        // instrument and its download are kept (never released), so Wine never unloads them.
        let hr = unsafe {
            let get_instrument: GetInstrumentFn =
                std::mem::transmute(method(coll, COLL_GET_INSTRUMENT));
            let mut inst = std::ptr::null_mut();
            let hr = get_instrument(coll, patch, &mut inst);
            if hr < 0 || inst.is_null() {
                hr
            } else {
                let download: DownloadInstrumentFn =
                    std::mem::transmute(method(perf, PERF_DOWNLOAD_INSTRUMENT));
                let (mut dl, mut port, mut group, mut mch) =
                    (std::ptr::null_mut(), std::ptr::null_mut(), 0, 0);
                download(
                    perf,
                    inst,
                    pchannel,
                    &mut dl,
                    std::ptr::null_mut(),
                    0,
                    &mut port,
                    &mut group,
                    &mut mch,
                )
            }
        };
        if hr < 0 {
            failed.push(format!("{patch:#x} (hr {hr:#010x})"));
        } else {
            N_DOWNLOADS.fetch_add(1, Ordering::Relaxed);
            done.push(format!("{patch:#x}"));
        }
    }
    let first = !std::mem::replace(&mut ins.logged, true);
    if first || !failed.is_empty() {
        grim_runtime::log(&format!(
            "{ID}: Wine: instruments downloaded: {}{}",
            done.join(" "),
            if failed.is_empty() {
                String::new()
            } else {
                format!("; failed: {}", failed.join(" "))
            }
        ));
    }
}

/// Our own loader's default GM collection (the game's loader drops its cache before every track, so its
/// collection changes with each segment). Kept for the run.
///
/// # Safety
/// COM is initialised on this thread.
unsafe fn load_gm_collection() -> Result<usize, String> {
    // SAFETY: the original CoCreateInstance; slot 3 of IDirectMusicLoader.
    unsafe {
        let co_create: CoCreateInstanceFn =
            std::mem::transmute(CO_CREATE_ORIG.load(Ordering::Relaxed));
        let mut loader = std::ptr::null_mut();
        let hr = co_create(
            &CLSID_DIRECT_MUSIC_LOADER,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IDIRECT_MUSIC_LOADER,
            &mut loader,
        );
        if hr < 0 || loader.is_null() {
            return Err(format!("loader not created (hr {hr:#010x})"));
        }
        let mut desc = ObjDesc {
            size: std::mem::size_of::<ObjDesc>() as u32,
            valid: DMUS_OBJ_OBJECT | DMUS_OBJ_CLASS,
            object: GUID_DEFAULT_GM_COLLECTION,
            class: CLSID_DIRECT_MUSIC_COLLECTION,
            rest: [0; 202],
        };
        let get_object: GetObjectFn = std::mem::transmute(method(loader, LOADER_GET_OBJECT));
        let mut coll = std::ptr::null_mut();
        let hr = get_object(loader, &mut desc, &IID_IDIRECT_MUSIC_COLLECTION, &mut coll);
        if hr < 0 || coll.is_null() {
            return Err(format!("GM collection not loaded (hr {hr:#010x})"));
        }
        Ok(coll as usize)
    }
}

/// Under Wine: a `PlaySegment` that came before the last All Notes Off was due, held back until it is (see
/// `play_detour`). Played from the next pump pass whose latency time has reached `due`.
struct Pending {
    perf: usize,
    seg: usize,
    flags: u32,
    /// Reference time (100 ns) the track may start at.
    due: i64,
}
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
/// The pump pass is hooked (`frame_pace_fps` or `stats_secs` > 0): held-back plays start from there.
static PUMP_HOOKED: AtomicBool = AtomicBool::new(false);
static DEFER_LOGGED: AtomicBool = AtomicBool::new(false);
const UNKNOWN_RELEASE: usize = 2;

/// # Safety
/// `perf` is a live `IDirectMusicPerformance`.
unsafe fn latency_time(perf: *mut c_void) -> Option<i64> {
    let mut now = 0i64;
    // SAFETY: slot 35 is IDirectMusicPerformance::GetLatencyTime.
    let hr = unsafe {
        let get_latency: GetLatencyFn = std::mem::transmute(method(perf, PERF_GET_LATENCY_TIME));
        get_latency(perf, &mut now)
    };
    (hr >= 0).then_some(now)
}

/// Plays a held-back track once its time has come (`force`: now, whatever the time). Game thread only.
fn run_pending(force: bool) {
    let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(pend) = p.as_ref() else { return };
    let perf = pend.perf as *mut c_void;
    // SAFETY: the game's live performance.
    if !force && unsafe { latency_time(perf) }.is_some_and(|now| now < pend.due) {
        return;
    }
    let Some(pend) = p.take() else { return };
    drop(p);
    let seg = pend.seg as *mut c_void;
    // SAFETY: the original method; the segment is alive (our reference from `play_detour`), released after.
    unsafe {
        let orig: PlaySegmentFn = std::mem::transmute(PLAY_ORIG.load(Ordering::Relaxed));
        let hr = orig(perf, seg, pend.flags, 0, std::ptr::null_mut());
        if hr < 0 {
            grim_runtime::log(&format!(
                "{ID}: Wine: held-back track not started (hr {hr:#010x})"
            ));
        }
        let release: extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(method(seg, UNKNOWN_RELEASE));
        release(seg);
    }
}

/// Drops a held-back track (the game stopped it, or everything, before it started).
fn cancel_pending(seg: *mut c_void) {
    let mut p = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if p.as_ref()
        .is_some_and(|q| seg.is_null() || q.seg == seg as usize)
        && let Some(q) = p.take()
    {
        // SAFETY: our reference from `play_detour`.
        unsafe {
            let release: extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(method(q.seg as *mut c_void, UNKNOWN_RELEASE));
            release(q.seg as *mut c_void);
        }
    }
}

/// `PlaySegment`. Under Wine, after a `Stop` the All Notes Off goes to the synthesizer a little ahead
/// (`notes_off`); a track started before then would lose its first notes to it. Such a play is held back and
/// started from the pump pass once the latency time has passed that point (a pass every ~16 ms; the game doesn't
/// wait). Starting it at a later music time instead (s33) went wrong once track changes came quickly (s77,
/// segments kept): a burst of the track's notes at once, then seconds of silence.
extern "system" fn play_detour(
    perf: *mut c_void,
    seg: *mut c_void,
    flags: u32,
    start: i64,
    state: *mut *mut c_void,
) -> i32 {
    let t_play = now_us();
    let wine = WINE.load(Ordering::Relaxed);
    if wine && !seg.is_null() {
        // SAFETY: the game's live performance, on the game's thread.
        guard::call_or(ID, || unsafe { download_instruments(perf, seg) }, || ());
    }
    // A track still held back is replaced (only one primary segment plays at a time).
    if wine {
        guard::call_or(ID, || cancel_pending(std::ptr::null_mut()), || ());
    }
    // SAFETY: the original method, stored before the slot was swapped.
    let orig: PlaySegmentFn = unsafe { std::mem::transmute(PLAY_ORIG.load(Ordering::Relaxed)) };
    let off_at = NOTES_OFF_AT.swap(0, Ordering::Relaxed) as i64;
    let due = off_at + NOTES_OFF_MARGIN_MS * RT_PER_MS;
    // SAFETY: the game's live performance.
    let early = wine
        && off_at > 0
        && !seg.is_null()
        && start == 0
        && flags & DMUS_SEGF_REFTIME == 0
        && guard::call_or(
            ID,
            || unsafe { latency_time(perf) }.is_some_and(|now| now < due),
            || false,
        );
    let hr = if early && PUMP_HOOKED.load(Ordering::Relaxed) {
        guard::call_or(
            ID,
            || {
                // SAFETY: slot 1 is IUnknown::AddRef; released when the play runs or is dropped.
                unsafe {
                    let add_ref: extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(method(seg, UNKNOWN_ADDREF));
                    add_ref(seg);
                }
                *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending {
                    perf: perf as usize,
                    seg: seg as usize,
                    flags,
                    due,
                });
                if !DEFER_LOGGED.swap(true, Ordering::Relaxed) {
                    grim_runtime::log(&format!(
                        "{ID}: Wine: a track started right after a Stop waits for the All Notes Off (from the next frame)"
                    ));
                }
            },
            || (),
        );
        if !state.is_null() {
            // SAFETY: the caller's out pointer (the game zeroes and never uses it).
            unsafe { *state = std::ptr::null_mut() };
        }
        S_OK
    } else {
        if early {
            // No pump hook (pace and stats off): wait here, at most 150 ms.
            let until = Instant::now() + Duration::from_millis(150);
            // SAFETY: the game's live performance.
            while Instant::now() < until
                && unsafe { latency_time(perf) }.is_some_and(|now| now < due)
            {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        orig(perf, seg, flags, start, state)
    };
    T_PLAY_US.fetch_add(now_us() - t_play, Ordering::Relaxed);
    guard::call_or(
        ID,
        || {
            N_PLAYS.fetch_add(1, Ordering::Relaxed);
            if hr < 0 || seg.is_null() {
                return;
            }
            let now = Instant::now();
            // SAFETY: the game's live performance and segment.
            let dur = unsafe { segment_duration(perf, seg) };
            *PLAYING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Playing {
                seg: seg as usize,
                until: dur.map(|d| now + d),
                since: now,
            });
        },
        || (),
    );
    hr
}

extern "system" fn stop_detour(
    perf: *mut c_void,
    seg: *mut c_void,
    state: *mut c_void,
    mt: i32,
    flags: u32,
) -> i32 {
    guard::call_or(
        ID,
        || {
            N_STOPS.fetch_add(1, Ordering::Relaxed);
            if seg.is_null() && state.is_null() {
                cancel_pending(std::ptr::null_mut());
            } else if !seg.is_null() {
                cancel_pending(seg);
            }
            let mut p = PLAYING.lock().unwrap_or_else(|e| e.into_inner());
            // A NULL segment (and NULL state) stops everything. Stopping by segment state alone isn't matched [?].
            if (seg.is_null() && state.is_null())
                || p.as_ref().is_some_and(|p| p.seg == seg as usize)
            {
                *p = None;
            }
        },
        || (),
    );
    // SAFETY: the original method, stored before the slot was swapped.
    let orig: StopFn = unsafe { std::mem::transmute(STOP_ORIG.load(Ordering::Relaxed)) };
    let hr = orig(perf, seg, state, mt, flags);
    if WINE.load(Ordering::Relaxed) && hr >= 0 {
        guard::call_or(
            ID,
            || {
                // SAFETY: the game's live performance.
                let r = unsafe { notes_off(perf) };
                match r {
                    Ok(at) => {
                        NOTES_OFF_AT.store(at as u64, Ordering::Relaxed);
                        if !NOTES_OFF_LOGGED.swap(true, Ordering::Relaxed) {
                            grim_runtime::log(&format!(
                                "{ID}: Wine: the stopped track's notes ended (All Notes Off on PChannels 0..15)"
                            ));
                        }
                    }
                    Err(e) => {
                        NOTES_OFF_AT.store(0, Ordering::Relaxed);
                        if !NOTES_OFF_LOGGED.swap(true, Ordering::Relaxed) {
                            grim_runtime::log(&format!("{ID}: Wine: All Notes Off not sent: {e}"));
                        }
                    }
                }
            },
            || (),
        );
    }
    hr
}

/// Sends sustain off and All Notes Off on PChannels 0..15, positioned just after the last event Wine may already
/// have handed to the synthesizer. Returns that reference time.
///
/// # Safety
/// `perf` is a live `IDirectMusicPerformance` (Wine's).
unsafe fn notes_off(perf: *mut c_void) -> Result<i64, String> {
    // SAFETY: slots of IDirectMusicPerformance per dmusici.h; the messages come from the performance's AllocPMsg
    // and are either sent (the performance owns them) or freed.
    unsafe {
        let get_latency: GetLatencyFn = std::mem::transmute(method(perf, PERF_GET_LATENCY_TIME));
        let get_bumper: GetBumperFn = std::mem::transmute(method(perf, PERF_GET_BUMPER_LENGTH));
        let alloc: AllocPMsgFn = std::mem::transmute(method(perf, PERF_ALLOC_PMSG));
        let free: FreePMsgFn = std::mem::transmute(method(perf, PERF_FREE_PMSG));
        let send: SendPMsgFn = std::mem::transmute(method(perf, PERF_SEND_PMSG));
        let mut latency = 0i64;
        let hr = get_latency(perf, &mut latency);
        if hr < 0 {
            return Err(format!("GetLatencyTime hr {hr:#010x}"));
        }
        let mut bumper = 0u32;
        if get_bumper(perf, &mut bumper) < 0 {
            bumper = 50; // Wine's default
        }
        let at = latency + (bumper as i64 + NOTES_OFF_MARGIN_MS) * RT_PER_MS;
        for pchannel in 0..16u32 {
            for (cc, value) in [(MIDI_CC_SUSTAIN, 0u8), (MIDI_CC_ALL_NOTES_OFF, 0u8)] {
                let mut msg = std::ptr::null_mut();
                let hr = alloc(perf, std::mem::size_of::<MidiPMsg>() as u32, &mut msg);
                if hr < 0 || msg.is_null() {
                    return Err(format!("AllocPMsg hr {hr:#010x}"));
                }
                let m = &mut *msg;
                m.rt_time = at;
                m.flags = DMUS_PMSGF_REFTIME | DMUS_PMSGF_TOOL_IMMEDIATE;
                m.pchannel = pchannel;
                m.kind = DMUS_PMSGT_MIDI;
                m.status = MIDI_CONTROL_CHANGE;
                m.byte1 = cc;
                m.byte2 = value;
                let hr = send(perf, msg);
                if hr < 0 {
                    free(perf, msg);
                    return Err(format!("SendPMsg hr {hr:#010x} (PChannel {pchannel})"));
                }
            }
        }
        Ok(at)
    }
}

extern "system" fn is_playing_detour(
    perf: *mut c_void,
    seg: *mut c_void,
    state: *mut c_void,
) -> i32 {
    // SAFETY: the original method, stored before the slot was swapped.
    let orig: IsPlayingFn = unsafe { std::mem::transmute(IS_PLAYING_ORIG.load(Ordering::Relaxed)) };
    let real = orig(perf, seg, state);
    guard::call_or(
        ID,
        || {
            N_IS_PLAYING.fetch_add(1, Ordering::Relaxed);
            if real == S_OK {
                N_REAL_OK.fetch_add(1, Ordering::Relaxed);
                if !TRUST_REAL.swap(true, Ordering::Relaxed) {
                    grim_runtime::log(&format!(
                        "{ID}: IsPlaying answered S_OK itself; passing its answers through from now on"
                    ));
                }
                return real;
            }
            if real != S_FALSE || seg.is_null() {
                return real;
            }
            let p = PLAYING.lock().unwrap_or_else(|e| e.into_inner());
            if p.as_ref()
                .is_some_and(|p| p.seg == seg as usize && p.since.elapsed() < START_GRACE)
            {
                N_OVERRIDES.fetch_add(1, Ordering::Relaxed);
                return S_OK;
            }
            if TRUST_REAL.load(Ordering::Relaxed) {
                return real;
            }
            match p.as_ref() {
                Some(p) if p.seg == seg as usize && p.until.is_none_or(|t| Instant::now() < t) => {
                    N_OVERRIDES.fetch_add(1, Ordering::Relaxed);
                    S_OK
                }
                _ => real,
            }
        },
        || real,
    )
}

// ---- pace ----

#[cfg(windows)]
mod win {
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetQueueStatus(flags: u32) -> u32;
        pub fn MsgWaitForMultipleObjectsEx(
            n: u32,
            handles: *const isize,
            ms: u32,
            wake: u32,
            flags: u32,
        ) -> u32;
    }
    #[link(name = "winmm")]
    unsafe extern "system" {
        pub fn timeBeginPeriod(ms: u32) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const u8) -> *mut core::ffi::c_void;
        fn GetProcAddress(
            module: *mut core::ffi::c_void,
            name: *const u8,
        ) -> *mut core::ffi::c_void;
    }
    /// True under Wine (ntdll exports `wine_get_version`).
    pub fn is_wine() -> bool {
        // SAFETY: plain Win32 calls with NUL-terminated names.
        unsafe {
            let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
            !ntdll.is_null()
                && !GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()).is_null()
        }
    }
    pub const QS_ALLINPUT: u32 = 0x04FF;
    pub const MWMO_INPUTAVAILABLE: u32 = 0x0004;

    /// True if a message is waiting in the thread's queue.
    pub fn input_queued() -> bool {
        // SAFETY: plain Win32 call.
        unsafe { GetQueueStatus(QS_ALLINPUT) >> 16 != 0 }
    }
    /// Waits up to `ms`, or until a message is in the queue.
    pub fn wait(ms: u32) {
        // SAFETY: no handles; plain Win32 call.
        unsafe {
            MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        };
    }
    pub fn fine_timer() {
        // SAFETY: plain Win32 call.
        unsafe { timeBeginPeriod(1) };
    }
}
#[cfg(not(windows))]
mod win {
    pub fn input_queued() -> bool {
        false
    }
    pub fn wait(ms: u32) {
        std::thread::sleep(std::time::Duration::from_millis(ms.into()));
    }
    pub fn fine_timer() {}
    pub fn is_wine() -> bool {
        false
    }
}

static FRAME_US: AtomicU64 = AtomicU64::new(0);
static PUMP_ACTIVE_VA: AtomicUsize = AtomicUsize::new(0);
static PUMP_TRAMP: AtomicUsize = AtomicUsize::new(0);
static T0: OnceLock<Instant> = OnceLock::new();
/// Start of the current frame, in microseconds since `T0`.
static FRAME_START_US: AtomicU64 = AtomicU64::new(0);

fn now_us() -> u64 {
    T0.get_or_init(Instant::now).elapsed().as_micros() as u64
}

/// Per-caller tallies for `stats_secs`: return address into the caller (at the preferred base), passes, and
/// microseconds spent in paced waits. Open addressing; a full table just stops adding callers.
const CALLER_SLOTS: usize = 128;
struct CallerSlot {
    ret: AtomicU32,
    passes: AtomicU32,
    wait_us: AtomicU64,
}
#[allow(clippy::declare_interior_mutable_const)]
const EMPTY_SLOT: CallerSlot = CallerSlot {
    ret: AtomicU32::new(0),
    passes: AtomicU32::new(0),
    wait_us: AtomicU64::new(0),
};
static CALLERS: [CallerSlot; CALLER_SLOTS] = [EMPTY_SLOT; CALLER_SLOTS];
static CALLER_STATS: AtomicBool = AtomicBool::new(false);
/// Load address minus preferred address of the exe.
static IMAGE_DELTA: AtomicUsize = AtomicUsize::new(0);

fn caller_slot(ret: u32) -> Option<&'static CallerSlot> {
    let start = (ret.wrapping_mul(0x9E37_79B1) >> 25) as usize % CALLER_SLOTS;
    for i in 0..CALLER_SLOTS {
        let slot = &CALLERS[(start + i) % CALLER_SLOTS];
        match slot
            .ret
            .compare_exchange(0, ret, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => return Some(slot),
            Err(k) if k == ret => return Some(slot),
            Err(_) => {}
        }
    }
    None
}

/// `ret`: the pump pass's return address (into its caller), at the real load address.
extern "C" fn pace(ret: usize) {
    guard::call_or(ID, || pace_body(ret), || ());
}

fn pace_body(ret: usize) {
    N_PASSES.fetch_add(1, Ordering::Relaxed);
    run_pending(false);
    let slot = if CALLER_STATS.load(Ordering::Relaxed) {
        let r = ret.wrapping_sub(IMAGE_DELTA.load(Ordering::Relaxed)) as u32;
        let t = now_us();
        let last = LAST_PASS_US.swap(t, Ordering::Relaxed);
        if last > 0 && t - last >= GAP_LOG_MS * 1000 {
            grim_runtime::log(&format!(
                "{ID}: {} ms between pump passes (this pass from {r:#08x})",
                (t - last) / 1000
            ));
        }
        caller_slot(r).inspect(|s| {
            s.passes.fetch_add(1, Ordering::Relaxed);
        })
    } else {
        None
    };
    let frame = FRAME_US.load(Ordering::Relaxed);
    // SAFETY: a byte in the exe's data section.
    if frame == 0 || unsafe { *(PUMP_ACTIVE_VA.load(Ordering::Relaxed) as *const u8) } == 0 {
        return;
    }
    let now = now_us();
    // fast-combat's animation waits and instant pauses: passes run as fast as the game draws them (its waits pace them).
    if grim_runtime::pace::unpaced() {
        FRAME_START_US.store(now, Ordering::Relaxed);
        return;
    }
    let due = FRAME_START_US.load(Ordering::Relaxed) + frame;
    if now >= due || win::input_queued() {
        FRAME_START_US.store(now, Ordering::Relaxed);
        return;
    }
    N_WAITS.fetch_add(1, Ordering::Relaxed);
    win::wait((due - now).div_ceil(1000) as u32);
    let after = now_us();
    if let Some(s) = slot {
        s.wait_us.fetch_add(after - now, Ordering::Relaxed);
    }
    // Keep the average rate unless the wait ran a whole frame late.
    FRAME_START_US.store(
        if after >= due && after - due < frame {
            due
        } else {
            after
        },
        Ordering::Relaxed,
    );
}

/// Calls `pace` with every register and flag preserved, then continues in the pump pass.
#[cfg(target_arch = "x86")]
#[unsafe(naked)]
extern "C" fn pump_detour() {
    core::arch::naked_asm!(
        "pushfd",
        "pushad",
        // The pump pass's return address, above the 32 bytes of pushad and 4 of pushfd.
        "push dword ptr [esp + 36]",
        "call {pace}",
        "add esp, 4",
        "popad",
        "popfd",
        "jmp dword ptr [{t}]",
        pace = sym pace,
        t = sym PUMP_TRAMP,
    )
}

/// Host builds (tests on x86_64): `pushad`/`popad` don't exist there, and the game is 32-bit only.
#[cfg(not(target_arch = "x86"))]
extern "C" fn pump_detour() {
    // Keeps `pace` and what it calls compiled (and linted) on the host too.
    let _ = pace as extern "C" fn(usize);
    unreachable!("the pump hook is only installed in the 32-bit game");
}

/// `stats_secs`: times each track change and its parts.
extern "C" fn play_track_detour(n: i32) {
    // SAFETY: the trampoline runs the original 0x609A40 (cdecl, one argument).
    let orig: extern "C" fn(i32) =
        unsafe { std::mem::transmute(TRACK_TRAMP.load(Ordering::Relaxed)) };
    T_GET_US.store(0, Ordering::Relaxed);
    T_PLAY_US.store(0, Ordering::Relaxed);
    let t = now_us();
    orig(n);
    let all = now_us() - t;
    let (g, p) = (
        T_GET_US.load(Ordering::Relaxed),
        T_PLAY_US.load(Ordering::Relaxed),
    );
    grim_runtime::log(&format!(
        "{ID}: track {n}: {} ms (GetObject {} ms, PlaySegment {} ms, the rest {} ms)",
        all / 1000,
        g / 1000,
        p / 1000,
        all.saturating_sub(g + p) / 1000
    ));
    LAST_PASS_US.store(now_us(), Ordering::Relaxed);
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: `co_create_detour` has CoCreateInstance's signature.
    let orig = unsafe {
        ctx.hook_import(
            "ole32.dll",
            "CoCreateInstance",
            co_create_detour as *const () as usize,
        )?
    };
    CO_CREATE_ORIG.store(orig, Ordering::Relaxed);
    WINE.store(win::is_wine(), Ordering::Relaxed);
    ctx.patch(TRACK_SLEEP_PUSH, &TRACK_SLEEP_OLD, &TRACK_SLEEP_NEW)?;
    ctx.log("track changes: no 200 ms wait after the new track starts");

    let fps = ctx.int("frame_pace_fps").unwrap_or(60).clamp(0, 1000) as u64;
    FRAME_US.store(
        1_000_000u64.checked_div(fps).unwrap_or(0),
        Ordering::Relaxed,
    );
    PUMP_ACTIVE_VA.store(ctx.va(PUMP_ACTIVE), Ordering::Relaxed);
    T0.get_or_init(Instant::now);
    let stats = ctx.int("stats_secs").unwrap_or(0).clamp(0, 3600) as u64;
    CALLER_STATS.store(stats > 0, Ordering::Relaxed);
    IMAGE_DELTA.store(
        ctx.va(0x0040_0000).wrapping_sub(0x0040_0000),
        Ordering::Relaxed,
    );
    if fps > 0 || stats > 0 {
        // SAFETY: the naked stub preserves registers, flags and the stack; the trampoline is stored before the
        // game runs.
        let tramp = unsafe {
            ctx.hook(
                PUMP_PASS,
                &PUMP_PASS_PROLOGUE,
                pump_detour as *const () as usize,
            )?
        };
        PUMP_TRAMP.store(tramp, Ordering::Relaxed);
        PUMP_HOOKED.store(true, Ordering::Relaxed);
    }
    if fps > 0 {
        win::fine_timer();
        ctx.log(&format!(
            "main loop paced to {fps} passes a second (waits end early on input)"
        ));
    } else {
        ctx.log("main loop pace off");
    }
    if stats > 0 {
        // SAFETY: the detour has 0x609A40's cdecl signature and calls the trampoline.
        let tramp = unsafe {
            ctx.hook(
                PLAY_TRACK,
                &PLAY_TRACK_PROLOGUE,
                play_track_detour as *const () as usize,
            )?
        };
        TRACK_TRAMP.store(tramp, Ordering::Relaxed);
        std::thread::Builder::new()
            .name("grim-music-fix-stats".into())
            .spawn(move || stats_loop(stats))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn stats_loop(secs: u64) {
    let all = [
        &N_PASSES,
        &N_WAITS,
        &N_IS_PLAYING,
        &N_OVERRIDES,
        &N_REAL_OK,
        &N_PLAYS,
        &N_STOPS,
        &N_DOWNLOADS,
    ];
    let mut last = [0u32; 8];
    loop {
        std::thread::sleep(Duration::from_secs(secs));
        let now: Vec<u32> = all.iter().map(|c| c.load(Ordering::Relaxed)).collect();
        let d: Vec<u32> = now
            .iter()
            .zip(last)
            .map(|(a, b)| a.wrapping_sub(b))
            .collect();
        last.copy_from_slice(&now);
        grim_runtime::log(&format!(
            "{ID}: last {secs} s: pump passes {}, paced waits {}, IsPlaying {} (S_OK by us {}, real S_OK {}), \
             PlaySegment {}, Stop {}, instrument downloads {}",
            d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
        ));
        let mut by_caller: Vec<(u32, u32, u64)> = CALLERS
            .iter()
            .filter_map(|s| {
                let ret = s.ret.load(Ordering::Relaxed);
                let n = s.passes.swap(0, Ordering::Relaxed);
                let w = s.wait_us.swap(0, Ordering::Relaxed);
                (ret != 0 && n > 0).then_some((ret, n, w))
            })
            .collect();
        by_caller.sort_by_key(|c| std::cmp::Reverse(c.1));
        let list: Vec<String> = by_caller
            .iter()
            .map(|(r, n, w)| format!("{r:#08x}:{n}/{}ms", w / 1000))
            .collect();
        if !list.is_empty() {
            grim_runtime::log(&format!(
                "{ID}: pump callers (return address: passes/paced wait): {}",
                list.join(" ")
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smf(tracks: &[&[u8]]) -> Vec<u8> {
        let mut v = b"MThd\0\0\0\x06\0\x01".to_vec();
        v.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        v.extend_from_slice(&[0, 120]);
        for t in tracks {
            v.extend_from_slice(b"MTrk");
            v.extend_from_slice(&(t.len() as u32).to_be_bytes());
            v.extend_from_slice(t);
        }
        v
    }

    fn programs(data: &[u8]) -> Vec<usize> {
        let mut out = [false; N_PATCHES];
        midi_programs(data, &mut out);
        (0..N_PATCHES).filter(|&i| out[i]).collect()
    }

    #[test]
    fn program_changes_with_running_status_meta_and_sysex() {
        let t: &[u8] = &[
            0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, // tempo
            0x00, 0xC0, 0x30, // program 48 on channel 1
            0x00, 0x90, 0x40, 0x7F, 0x10, 0x40, 0x00, // note on, running status
            0x00, 0xF0, 0x03, 0x7E, 0x09, 0xF7, // sysex
            0x00, 0xC9, 0x05, // channel 10: program 5
            0x81, 0x00, 0xB0, 0x07, 0x64, // two-byte delta, controller
            0x00, 0xD0, 0x10, // channel pressure
            0x00, 0xC3, 0x63, 0x00, 0x00, // program 99, then program 0 under running status
            0x00, 0xFF, 0x2F, 0x00,
        ];
        assert_eq!(programs(&smf(&[t])), vec![0, 5, 48, 99]);
    }

    #[test]
    fn malformed_input_stops_without_panicking() {
        assert!(programs(b"").is_empty());
        assert!(programs(b"RIFF\0\0\0\x06\0\0\0\x01\0\x78").is_empty());
        // A chunk length running past the end of the data.
        let mut v = smf(&[&[0x00, 0xC0, 0x0A]]);
        let n = v.len();
        v[18..22].copy_from_slice(&0xFFFF_FFF0u32.to_be_bytes());
        assert_eq!(programs(&v), vec![10]);
        // Truncated in the middle of an event, a meta length and a delta.
        for cut in 14..n {
            programs(&v[..cut]);
        }
        assert!(programs(&smf(&[&[0x00, 0xFF, 0x01, 0xFF, 0xFF, 0xFF, 0xFF]])).is_empty());
        assert!(programs(&smf(&[&[0x80, 0x80, 0x80, 0x80, 0x80]])).is_empty());
    }

    /// The game's own MIDI files, extracted to a scratch folder (never into the repo): `MIDI_DIR=... cargo test
    /// -p grim-mod-music-fix -- --ignored --nocapture`. Prints each file's programs.
    #[test]
    #[ignore]
    fn game_midis() {
        let dir = std::env::var("MIDI_DIR").expect("MIDI_DIR");
        let mut all = [false; N_PATCHES];
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        for p in names {
            let d = std::fs::read(&p).unwrap();
            let mut out = [false; N_PATCHES];
            midi_programs(&d, &mut out);
            midi_programs(&d, &mut all);
            let list: Vec<usize> = (0..N_PATCHES).filter(|&i| out[i]).collect();
            println!("{} {:?}", p.display(), list);
        }
        println!(
            "all {:?}",
            (0..N_PATCHES).filter(|&i| all[i]).collect::<Vec<_>>()
        );
    }
}
