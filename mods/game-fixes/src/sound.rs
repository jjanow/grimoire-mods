//! **Music slider also sets a garbled MIDI device volume** (community B10). The music setter 0x609BC0 does two
//! things: it sets DirectMusic's master volume (0x490FF0: (100 − v) × −0.3 dB, −100 dB at 0), which is what the
//! music actually plays through, and it calls 0x491E50, which hands Windows' MIDI out device 0 a volume through
//! `midiOutSetVolume`. 0x491E50 takes a percentage per channel, but 0x609BC0 passes the low byte of v × 655 (a
//! 16-bit level) instead: music 100 gives the device about 20 %, 50 about 38 %, and the level jumps around as the
//! slider moves. That device is not DirectMusic's synthesizer, but on Windows Vista and later the call can act on
//! the game's own volume in the mixer. `music_volume` removes the call (the `call` at 0x609C3A becomes `add esp,
//! 8`, the two arguments the thiscall would have taken); the DirectMusic volume is set as before.
//!
//! **The effects slider skips sounds already playing.** The effects volume (0x6C5074) is turned into a DirectSound
//! attenuation (0x60A010: the same −0.3 dB a step, −100 dB at 0) only when a sound starts (0x609710 calls
//! 0x4937A0, `SetVolume` on the channel's buffers). The setter 0x609C60 only stores the value, so a sound playing
//! while the slider moves keeps its old volume. `effects_volume` makes the setter also apply the new volume to
//! every channel.

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// In 0x609BC0: `call 0x4060E1` (thunk of 0x491E50, thiscall with two arguments, `ret 8`).
const MIDI_VOLUME_CALL: u32 = 0x0060_9C3A;
const MIDI_VOLUME_CALL_OLD: [u8; 5] = [0xE8, 0xA2, 0xC4, 0xDF, 0xFF];
/// `add esp, 8; nop; nop`.
const DROP_ARGS: [u8; 5] = [0x83, 0xC4, 0x08, 0x90, 0x90];

/// The effects volume setter (cdecl: volume 0..100). `push ebp; mov ebp, esp; movzx eax, byte [0x6C5069]`.
const SET_EFFECTS_VOLUME: u32 = 0x0060_9C60;
const SET_EFFECTS_VOLUME_PROLOGUE: [u8; 10] =
    [0x55, 0x8B, 0xEC, 0x0F, 0xB6, 0x05, 0x69, 0x50, 0x6C, 0x00];
/// Byte: the effects system is up.
const EFFECTS_ON: u32 = 0x006C_5069;
/// Pointer to the channel table: `CHANNEL_COUNT` entries of 0x11 bytes, +0 the channel object.
const CHANNELS: u32 = 0x006C_507C;
const CHANNEL_COUNT: u32 = 0x006B_59E4;
const CHANNEL_SIZE: usize = 0x11;
/// The current effects volume as a DirectSound attenuation (cdecl, no arguments that it reads).
const EFFECTS_ATTENUATION: u32 = 0x0060_A010;
/// `SetVolume` on every buffer of a channel (thiscall: channel, attenuation).
const CHANNEL_SET_VOLUME: u32 = 0x0049_37A0;

/// The first few times the volume went to the channels are logged.
static LOGGED: AtomicU32 = AtomicU32::new(0);
static SET_EFFECTS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EFFECTS_ON_VA: AtomicUsize = AtomicUsize::new(0);
static CHANNELS_VA: AtomicUsize = AtomicUsize::new(0);
static CHANNEL_COUNT_VA: AtomicUsize = AtomicUsize::new(0);
static ATTENUATION_VA: AtomicUsize = AtomicUsize::new(0);
static CHANNEL_SET_VOLUME_VA: AtomicUsize = AtomicUsize::new(0);

/// Applies the current effects volume to every channel.
#[cfg(target_arch = "x86")]
fn apply_to_channels() {
    type AttenFn = unsafe extern "C" fn() -> i32;
    type SetFn = unsafe extern "thiscall" fn(*mut u8, i32);
    // SAFETY: the game's globals and functions at their live addresses; the table and its objects are the game's
    // own, read on the game thread that also plays the sounds.
    unsafe {
        if *(EFFECTS_ON_VA.load(Ordering::Relaxed) as *const u8) == 0 {
            return;
        }
        let table = *(CHANNELS_VA.load(Ordering::Relaxed) as *const *mut u8);
        let count = *(CHANNEL_COUNT_VA.load(Ordering::Relaxed) as *const i32);
        if table.is_null() || !(0..=64).contains(&count) {
            return;
        }
        let atten: AttenFn = std::mem::transmute(ATTENUATION_VA.load(Ordering::Relaxed));
        let set: SetFn = std::mem::transmute(CHANNEL_SET_VOLUME_VA.load(Ordering::Relaxed));
        let v = atten();
        let mut n = 0;
        let mut loaded = 0;
        for i in 0..count as usize {
            let ch = (table.add(i * CHANNEL_SIZE) as *const *mut u8).read_unaligned();
            if !ch.is_null() {
                set(ch, v);
                n += 1;
                // +0x10: the channel's buffer list, set once a sound was loaded into it.
                if (ch.add(0x10) as *const usize).read_unaligned() != 0 {
                    loaded += 1;
                }
            }
        }
        if LOGGED.fetch_add(1, Ordering::Relaxed) < 6 {
            grim_runtime::log(&format!(
                "{ID}: effects volume applied to {n} channel(s), {loaded} with a sound loaded (attenuation {v})"
            ));
        }
    }
}

#[cfg(not(target_arch = "x86"))]
fn apply_to_channels() {}

extern "C" fn set_effects_volume(volume: i32) {
    type SetFn = unsafe extern "C" fn(i32);
    // SAFETY: the trampoline runs the game's setter with its argument.
    let orig: SetFn = unsafe { std::mem::transmute(SET_EFFECTS_TRAMP.load(Ordering::Relaxed)) };
    unsafe { orig(volume) };
    guard::call_or(ID, apply_to_channels, || ());
}

pub fn fix_music_volume(ctx: &mut ModCtx) -> Result<(), String> {
    ctx.patch(MIDI_VOLUME_CALL, &MIDI_VOLUME_CALL_OLD, &DROP_ARGS)?;
    ctx.log("music slider no longer sets a garbled MIDI device volume");
    Ok(())
}

pub fn fix_effects_volume(ctx: &mut ModCtx) -> Result<(), String> {
    EFFECTS_ON_VA.store(ctx.va(EFFECTS_ON), Ordering::Relaxed);
    CHANNELS_VA.store(ctx.va(CHANNELS), Ordering::Relaxed);
    CHANNEL_COUNT_VA.store(ctx.va(CHANNEL_COUNT), Ordering::Relaxed);
    ATTENUATION_VA.store(ctx.va(EFFECTS_ATTENUATION), Ordering::Relaxed);
    CHANNEL_SET_VOLUME_VA.store(ctx.va(CHANNEL_SET_VOLUME), Ordering::Relaxed);
    // SAFETY: `set_effects_volume` is cdecl with the setter's one argument; trampoline stored before the game runs.
    let t = unsafe {
        ctx.hook(
            SET_EFFECTS_VOLUME,
            &SET_EFFECTS_VOLUME_PROLOGUE,
            set_effects_volume as *const () as usize,
        )?
    };
    SET_EFFECTS_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("effects slider applies to sounds already playing");
    Ok(())
}
