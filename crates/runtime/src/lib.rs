//! Grimoire mod runtime: runs inside the game, started by the `version.dll` proxy when Windows (or Wine) loads it,
//! before the game's own code runs.
//!
//! Startup ([`start`]): log, find the exe in memory, build guard ([`build`]; an unknown build loads no mod),
//! settings ([`config`]), then each enabled mod's `init` with a [`ModCtx`]. Everything happens in `DllMain` of the
//! proxy, under the loader lock: mods may only patch, hook and read files at init, never load a library or wait on
//! another thread. The exe's imports are already bound at that point (its import DLLs load first).
//!
//! What a mod gets ([`ModCtx`]):
//! - addresses at the exe's preferred base (0x400000, as in the docs), moved to the real base by [`va`];
//! - [`ModCtx::patch`]: a byte patch that states the bytes it replaces and refuses on a mismatch;
//! - [`ModCtx::hook`]: a function hook (5-byte `jmp` to the detour, trampoline to call the original); hooks of
//!   one function by several mods chain, the later mod first;
//! - [`ModCtx::hook_import`]: an import table hook of the exe;
//! - [`swap_vtable`]: a COM vtable slot hook, for objects the game creates later;
//! - its settings, and [`log`] (`mods\loader.log`).
//!
//! If a mod's init fails or panics, everything it changed is put back and the mod stays off. Two mods can't
//! change the same bytes (chained function and import hooks aside).

pub mod addr;
pub mod build;
pub mod config;
pub mod crash;
pub mod guard;
pub mod mem;
pub mod pace;
pub mod pe;
pub mod shot;
pub mod text;
pub mod x86;

pub use toml;

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, Once, OnceLock};
use std::time::Instant;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version as a marker in the DLL's bytes, so the manager can tell which
/// build a `version.dll` is (`install --dll`, a hand-copied build) and record
/// it instead of "unknown". Format: the prefix, the version, a NUL.
#[used]
pub static VERSION_MARKER: &[u8] = concat!(
    "grimoire-mods-runtime-version=",
    env!("CARGO_PKG_VERSION"),
    "\0"
)
.as_bytes();

/// A mod linked into the loader DLL.
pub struct ModDef {
    /// Table name in the settings file, and the name in the log.
    pub id: &'static str,
    /// One line for the settings file.
    pub about: &'static str,
    /// On unless the settings file says otherwise.
    pub enabled: bool,
    /// Default settings, as TOML lines (may be empty).
    pub defaults: &'static str,
    /// Applies the mod's patches and hooks. On `Err`, everything it changed is undone.
    pub init: fn(&mut ModCtx) -> Result<(), String>,
}

/// The exe as loaded.
pub struct Image {
    pub base: usize,
    pub headers: pe::Headers,
    /// RVAs of the 32-bit fields the loader relocates.
    pub relocs: Vec<u32>,
}

impl Image {
    /// The whole image in memory.
    pub fn bytes(&self) -> &'static [u8] {
        // SAFETY: a loaded image is mapped for SizeOfImage bytes for the life of the process (the exe).
        unsafe {
            std::slice::from_raw_parts(self.base as *const u8, self.headers.size_of_image as usize)
        }
    }

    /// How far the loader moved the image from its preferred base.
    pub fn delta(&self) -> u32 {
        (self.base as u32).wrapping_sub(pe::PREFERRED_BASE)
    }

    /// Live address of `addr`, given at the preferred base 0x400000.
    pub fn va(&self, addr: u32) -> usize {
        addr.wrapping_add(self.delta()) as usize
    }
}

static IMAGE: OnceLock<Image> = OnceLock::new();

/// The exe, once [`start`] has found it.
pub fn image() -> Option<&'static Image> {
    IMAGE.get()
}

/// Live address of `addr` (given at 0x400000). Before [`start`] found the image, the address as given.
pub fn va(addr: u32) -> usize {
    image().map_or(addr as usize, |i| i.va(addr))
}

// ---- log ----

static T0: OnceLock<Instant> = OnceLock::new();
static LOG_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
/// Bytes written to this run's log (guarded by the lock).
static LOG_LOCK: Mutex<u64> = Mutex::new(0);

/// The log of this run; the runs before it are kept as `loader.1.log` (the last) and `loader.2.log`, older
/// ones are deleted, so the logs never take more than `LOG_FILES` × `LOG_MAX_BYTES`.
pub const LOG_NAMES: [&str; LOG_FILES] = ["loader.log", "loader.1.log", "loader.2.log"];
const LOG_FILES: usize = 3;
/// The most one run writes; after that one line says so and the rest is dropped.
pub const LOG_MAX_BYTES: u64 = 1 << 20;
/// The end of [`LOG_MAX_BYTES`] kept for crash blocks ([`crash`]): ordinary lines stop before it.
pub const CRASH_RESERVE: u64 = 16 << 10;

/// Seconds since the loader started (the log's time stamps).
pub fn elapsed() -> f64 {
    T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// This run's log file, once the first line was written.
pub fn log_path() -> Option<&'static std::path::Path> {
    LOG_PATH.get()?.as_deref()
}

/// Appends a ready block (crash reports) to this run's log through `file`, an open handle: no allocation, and
/// the lock is only tried (the crashing thread may hold it). It may use [`CRASH_RESERVE`], never more.
pub fn log_raw(text: &[u8], file: Option<&std::fs::File>) {
    let Some(mut f) = file else { return };
    let guard = LOG_LOCK.try_lock().ok();
    let written = guard.as_deref().copied().unwrap_or(0);
    let room = LOG_MAX_BYTES.saturating_sub(written) as usize;
    let _ = f.write_all(&text[..text.len().min(room)]);
    if let Some(mut g) = guard {
        *g += text.len().min(room) as u64;
    }
}

/// `mods` next to the exe.
pub fn mods_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("mods"))
}

/// Moves the earlier runs' logs one place down (`loader.log` → `loader.1.log` → `loader.2.log`), dropping the
/// oldest. Best effort: a file that can't be moved is left, and the new run appends to what is there.
fn rotate_logs(dir: &std::path::Path) {
    let _ = std::fs::remove_file(dir.join(LOG_NAMES[LOG_FILES - 1]));
    for i in (0..LOG_FILES - 1).rev() {
        let _ = std::fs::rename(dir.join(LOG_NAMES[i]), dir.join(LOG_NAMES[i + 1]));
    }
}

/// Appends a line to `mods\loader.log`, stamped with seconds since the loader started. Best effort. The first
/// line of a run rotates the earlier logs ([`LOG_NAMES`]); a run writes at most [`LOG_MAX_BYTES`].
pub fn log(line: &str) {
    let t = elapsed();
    let Some(path) = LOG_PATH.get_or_init(|| {
        let d = mods_dir()?;
        std::fs::create_dir_all(&d).ok()?;
        rotate_logs(&d);
        Some(d.join(LOG_NAMES[0]))
    }) else {
        return;
    };
    let mut written = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let cap = LOG_MAX_BYTES - CRASH_RESERVE;
    if *written >= cap {
        return;
    }
    let mut text = format!("[{t:8.3}] {line}\n");
    let full = *written + text.len() as u64 >= cap;
    if full {
        text = format!(
            "[{t:8.3}] log limit of {LOG_MAX_BYTES} bytes reached; later lines of this run are dropped\n"
        );
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(text.as_bytes());
    }
    *written = if full {
        cap
    } else {
        *written + text.len() as u64
    };
}

// ---- changes made by mods ----

/// A byte range a mod changed, with what was there before.
struct Change {
    addr: usize,
    old: Vec<u8>,
    owner: &'static str,
    /// An import slot: another mod may hook the same import on top (see [`ModCtx::hook_import`]).
    import: bool,
    /// A function hook's jump: another mod may hook the same function on top (see [`ModCtx::hook`]).
    hook: bool,
}

static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());

fn changes() -> std::sync::MutexGuard<'static, Vec<Change>> {
    CHANGES.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a mod's `init` works with.
pub struct ModCtx {
    id: &'static str,
    settings: toml::Table,
    image: &'static Image,
}

impl ModCtx {
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// The mod's effective settings (defaults with the user's values on top).
    pub fn settings(&self) -> &toml::Table {
        &self.settings
    }

    pub fn bool(&self, key: &str) -> bool {
        self.settings
            .get(key)
            .and_then(toml::Value::as_bool)
            .unwrap_or(false)
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        self.settings.get(key).and_then(toml::Value::as_integer)
    }

    pub fn log(&self, msg: &str) {
        log(&format!("{}: {msg}", self.id));
    }

    pub fn image(&self) -> &'static Image {
        self.image
    }

    /// Live address of `addr` (given at 0x400000).
    pub fn va(&self, addr: u32) -> usize {
        self.image.va(addr)
    }

    /// Checks that the exe holds `expect` at `addr` (given at 0x400000; relocated fields are adjusted for the real
    /// base) and returns the live address.
    fn verify(&self, addr: u32, expect: &[u8]) -> Result<usize, String> {
        let img = self.image;
        let rva = addr.wrapping_sub(pe::PREFERRED_BASE);
        if expect.is_empty() || rva as usize + expect.len() > img.bytes().len() {
            return Err(format!("{addr:#x}: outside the exe image"));
        }
        let want = pe::relocated(expect, rva, &img.relocs, img.delta())
            .ok_or_else(|| format!("{addr:#x}: expected bytes cut through a relocated address"))?;
        let have = &img.bytes()[rva as usize..rva as usize + expect.len()];
        if have != want {
            return Err(format!(
                "{addr:#x}: found {} where {} was expected",
                build::hex(have),
                build::hex(&want)
            ));
        }
        Ok(img.va(addr))
    }

    /// Writes `new` at `at` after claiming the range, and records the old bytes for undo.
    fn write(&mut self, at: usize, new: &[u8]) -> Result<(), String> {
        self.write_change(at, new, false, false)
    }

    /// As [`Self::write`]; `import` marks an import slot and `hook` a function hook's jump, which a later mod's
    /// hook of the same kind may chain onto.
    fn write_change(
        &mut self,
        at: usize,
        new: &[u8],
        import: bool,
        hook: bool,
    ) -> Result<(), String> {
        let mut ch = changes();
        if let Some(c) = ch.iter().find(|c| {
            c.addr < at + new.len()
                && at < c.addr + c.old.len()
                && !(c.addr == at
                    && c.old.len() == new.len()
                    && ((import && c.import) || (hook && c.hook)))
        }) {
            return Err(format!("{at:#x} is already changed by {}", c.owner));
        }
        // SAFETY: within the exe image (checked by `verify` or `find_import`); at init no game thread runs.
        let old = unsafe { std::slice::from_raw_parts(at as *const u8, new.len()) }.to_vec();
        // SAFETY: as above.
        unsafe { mem::write(at, new)? };
        ch.push(Change {
            addr: at,
            old,
            owner: self.id,
            import,
            hook,
        });
        Ok(())
    }

    /// Replaces `expect` at `addr` with `new` (same length; `addr` and `expect` as at the preferred base
    /// 0x400000). Refuses, changing nothing, if the bytes differ. A relocated address field `new` leaves as it was
    /// keeps its live value; an address `new` puts anywhere must already be live (`ctx.va`) ([`pe::patched`]).
    pub fn patch(&mut self, addr: u32, expect: &[u8], new: &[u8]) -> Result<(), String> {
        if expect.len() != new.len() {
            return Err(format!(
                "{addr:#x}: patch of {} bytes over {} expected",
                new.len(),
                expect.len()
            ));
        }
        let at = self.verify(addr, expect)?;
        // The exe may be loaded away from 0x400000 (Windows' address randomisation; Wine never moves it):
        // address fields the patch leaves alone keep their relocated value; changed ones are written as given.
        let img = self.image;
        let bytes = pe::patched(
            expect,
            new,
            addr.wrapping_sub(pe::PREFERRED_BASE),
            &img.relocs,
            img.delta(),
        )
        .ok_or_else(|| format!("{addr:#x}: patch cuts through a relocated address"))?;
        self.write(at, &bytes)
    }

    /// Hooks the function at `addr` (given at 0x400000): its first instructions become a jump to `detour`.
    /// `expect` states the bytes replaced (whole instructions covering at least 5 bytes). Returns the trampoline:
    /// calling it runs the original function.
    ///
    /// If an earlier mod (in `MODS` order) already hooked the same function, the hooks chain as import hooks do:
    /// `expect` is checked against the original bytes, the jump now goes to `detour`, and the returned trampoline
    /// goes on to the earlier mod's detour, which calls the original in turn. So a mod listed later runs first.
    ///
    /// # Safety
    /// `detour` must have the hooked function's exact calling convention and arguments (or be a naked stub that
    /// preserves them), and must not let a panic unwind out (see [`guard::call_or`]).
    pub unsafe fn hook(
        &mut self,
        addr: u32,
        expect: &[u8],
        detour: usize,
    ) -> Result<usize, String> {
        let live = self.image.va(addr);
        let earlier = changes()
            .iter()
            .find(|c| c.hook && c.addr == live)
            .map(|c| c.old.clone());
        if let Some(old) = earlier {
            return self.chain_hook(addr, live, &old, expect, detour);
        }
        let at = self.verify(addr, expect)?;
        let tramp = mem::alloc_exec(64)?;
        let r = x86::relocate(
            &self.image.bytes()[at - self.image.base..][..expect.len().max(32)],
            at as u32,
            tramp as u32,
            x86::JMP_LEN,
        )?;
        if r.consumed > expect.len() {
            return Err(format!(
                "{addr:#x}: the hook covers {} bytes; state all of them",
                r.consumed
            ));
        }
        // SAFETY: our own fresh executable memory, 64 bytes; a relocated prologue of <= 15+5 bytes fits.
        unsafe { mem::write(tramp, &r.code)? };
        self.write_change(at, &x86::jmp_rel32(at as u32, detour as u32), false, true)?;
        Ok(tramp)
    }

    /// [`Self::hook`] on a function another mod hooked already; `old` is what that hook's jump replaced.
    fn chain_hook(
        &mut self,
        addr: u32,
        at: usize,
        old: &[u8],
        expect: &[u8],
        detour: usize,
    ) -> Result<usize, String> {
        let img = self.image;
        let rva = addr.wrapping_sub(pe::PREFERRED_BASE);
        if expect.len() < x86::JMP_LEN || rva as usize + expect.len() > img.bytes().len() {
            return Err(format!(
                "{addr:#x}: a hook states at least {} bytes",
                x86::JMP_LEN
            ));
        }
        // The original bytes: the earlier hook's saved ones, then the live rest of the stated range.
        let mut orig = old.to_vec();
        orig.extend_from_slice(
            &img.bytes()[at - img.base + old.len()..at - img.base + expect.len()],
        );
        let want = pe::relocated(expect, rva, &img.relocs, img.delta())
            .ok_or_else(|| format!("{addr:#x}: expected bytes cut through a relocated address"))?;
        if orig != want {
            return Err(format!(
                "{addr:#x}: found {} where {} was expected",
                build::hex(&orig),
                build::hex(&want)
            ));
        }
        // SAFETY: the jump the earlier hook wrote (checked as a hook change at this address).
        let cur = unsafe { std::slice::from_raw_parts(at as *const u8, x86::JMP_LEN) };
        if cur[0] != 0xE9 {
            return Err(format!("{addr:#x}: the earlier hook's jump is gone"));
        }
        let rel = i32::from_le_bytes([cur[1], cur[2], cur[3], cur[4]]);
        let prev = (at as u32)
            .wrapping_add(x86::JMP_LEN as u32)
            .wrapping_add(rel as u32);
        let tramp = mem::alloc_exec(x86::JMP_LEN)?;
        // SAFETY: our own fresh executable memory.
        unsafe { mem::write(tramp, &x86::jmp_rel32(tramp as u32, prev))? };
        self.write_change(at, &x86::jmp_rel32(at as u32, detour as u32), false, true)?;
        Ok(tramp)
    }

    /// Points the exe's import `dll!func` at `detour`. Returns the function the slot held: the system's, or the
    /// detour of a mod that hooked the same import earlier (in `MODS` order), which the new detour then calls on.
    /// So a mod listed later sees the game's calls first.
    ///
    /// # Safety
    /// `detour` must have the import's exact signature (`extern "system"` for Win32 APIs).
    pub unsafe fn hook_import(
        &mut self,
        dll: &str,
        func: &str,
        detour: usize,
    ) -> Result<usize, String> {
        let img = self.image;
        let slot = img.base + pe::find_import(img.bytes(), &img.headers, dll, func)? as usize;
        // SAFETY: an aligned IAT entry inside the image.
        let cur = unsafe { *(slot as *const usize) };
        let hooked = changes().iter().any(|c| c.import && c.addr == slot);
        if !hooked && (img.base..img.base + img.bytes().len()).contains(&cur) {
            return Err(format!("{dll}!{func}: import not bound yet"));
        }
        self.write_change(slot, &(detour as u32).to_le_bytes(), true, false)?;
        Ok(cur)
    }

    fn undo(&self) {
        let mut ch = changes();
        while let Some(i) = ch.iter().rposition(|c| c.owner == self.id) {
            let c = ch.remove(i);
            // SAFETY: restoring bytes we wrote ourselves.
            if let Err(e) = unsafe { mem::write(c.addr, &c.old) } {
                log(&format!(
                    "{}: could not restore {:#x}: {e}",
                    self.id, c.addr
                ));
            }
        }
    }
}

/// Swaps entry `index` of the vtable at `vtable` (a COM object's first field) to `detour`. Returns the previous
/// entry, or `None` if it already is `detour` (objects of one class share their vtable). Not undone on failure:
/// use it from a detour, at run time, once the object exists.
///
/// # Safety
/// `vtable` must be a live vtable with more than `index` entries, and `detour` match the method's signature
/// (`extern "system"`, `this` first).
pub unsafe fn swap_vtable(
    vtable: *const usize,
    index: usize,
    detour: usize,
) -> Result<Option<usize>, String> {
    // SAFETY: the caller's contract.
    unsafe {
        let slot = vtable.add(index);
        let cur = *slot;
        if cur == detour {
            return Ok(None);
        }
        mem::write(slot as usize, &detour.to_le_bytes())?;
        Ok(Some(cur))
    }
}

// ---- startup ----

static START: Once = Once::new();

/// Starts the runtime with the built-in mods. Runs once; never panics.
pub fn start(mods: &'static [&'static ModDef]) {
    START.call_once(|| {
        let _ = std::panic::catch_unwind(|| run(mods));
    });
}

fn find_image() -> Result<Image, String> {
    let base = mem::exe_base();
    if base == 0 {
        return Err("no exe module".into());
    }
    // SAFETY: the exe's headers are mapped at its base; parse reads within the first page only, then SizeOfImage
    // bounds every later read.
    let hdr = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    let headers = pe::parse(hdr)?;
    // SAFETY: as above.
    let img =
        unsafe { std::slice::from_raw_parts(base as *const u8, headers.size_of_image as usize) };
    let relocs = pe::relocs(img, &headers)?;
    Ok(Image {
        base,
        headers,
        relocs,
    })
}

fn run(mods: &'static [&'static ModDef]) {
    log(&format!(
        "grimoire-mods {VERSION}: starting in process {}",
        std::process::id()
    ));
    let img = match find_image() {
        Ok(i) => i,
        Err(e) => {
            return log(&format!(
                "can't read the exe in memory ({e}); no mods loaded"
            ));
        }
    };
    log(&format!(
        "exe loaded at {:#x} (preferred {:#x}), {} relocations",
        img.base,
        pe::PREFERRED_BASE,
        img.relocs.len()
    ));
    let exe = std::env::current_exe().unwrap_or_default();
    if let Err(why) = build::check(img.headers.timestamp, img.headers.size_of_image, &exe) {
        return log(&format!(
            "not the supported game build ({why}). Only Grimoire.exe 3.0.0.0-R (Steam build 4388404) is supported; \
             no mods loaded, the game runs unchanged"
        ));
    }
    log("build check passed: Grimoire.exe 3.0.0.0-R, Steam build 4388404");
    let image: &'static Image = IMAGE.get_or_init(|| img);
    crash::install(image);

    let Some(dir) = mods_dir() else {
        return log("can't find the game folder; no mods loaded");
    };
    let path = dir.join(config::FILE_NAME);
    if !path.exists() {
        match std::fs::write(&path, config::default_text(mods)) {
            Ok(()) => log(&format!(
                "wrote default settings to mods\\{}",
                config::FILE_NAME
            )),
            Err(e) => log(&format!("could not write default settings: {e}")),
        }
    }
    let user: toml::Table = match std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|t| t.parse().map_err(|e: toml::de::Error| e.to_string()))
    {
        Ok(t) => t,
        Err(e) => {
            return log(&format!(
                "mods\\{}: {e}; no mods loaded (fix or delete the file)",
                config::FILE_NAME
            ));
        }
    };

    let mut on = 0;
    for m in mods {
        let (enabled, settings) = match config::effective(m, &user) {
            Ok(v) => v,
            Err(e) => {
                log(&format!("{}: settings: {e}; not loaded", m.id));
                continue;
            }
        };
        if !enabled {
            log(&format!("{}: off", m.id));
            continue;
        }
        let mut ctx = ModCtx {
            id: m.id,
            settings,
            image,
        };
        match guard::call(m.id, || (m.init)(&mut ctx)) {
            Some(Ok(())) => {
                on += 1;
                log(&format!("{}: on", m.id));
            }
            Some(Err(e)) => {
                ctx.undo();
                log(&format!("{}: not loaded: {e}", m.id));
            }
            None => ctx.undo(),
        }
    }
    log(&format!("{on} of {} mods on", mods.len()));
}

#[cfg(all(test, windows))]
mod win_tests;

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn rotation_keeps_three_runs() {
        let d = std::env::temp_dir().join(format!("grim-log-rotate-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (i, n) in LOG_NAMES.iter().enumerate() {
            std::fs::write(d.join(n), format!("run {i}")).unwrap();
        }
        rotate_logs(&d);
        assert!(!d.join(LOG_NAMES[0]).exists());
        assert_eq!(
            std::fs::read_to_string(d.join(LOG_NAMES[1])).unwrap(),
            "run 0"
        );
        assert_eq!(
            std::fs::read_to_string(d.join(LOG_NAMES[2])).unwrap(),
            "run 1"
        );
        // A first run with no earlier logs: nothing to move, nothing fails.
        for n in LOG_NAMES {
            let _ = std::fs::remove_file(d.join(n));
        }
        rotate_logs(&d);
        assert!(std::fs::read_dir(&d).unwrap().next().is_none());
        std::fs::remove_dir(&d).unwrap();
    }
}
