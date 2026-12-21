//! Crash logger (1.10). A crash used to leave `loader.log` simply stopping; now an unhandled exception in any
//! thread writes one block there (exception, faulting address as module + offset, registers, the bytes at the
//! fault, the frame chain and a stack scan, the mod whose code was running) and then goes on exactly as before:
//! the game's own filter, if it set one, and then the system's handling. A Rust panic logs its message and
//! location first (a panic in mod code is still caught by [`crate::guard`]).
//!
//! The game sets a filter of its own (it imports `SetUnhandledExceptionFilter`); its call is caught at the import
//! so ours stays first and calls the game's after logging. The filter allocates nothing on its paths that matter
//! (the block is formatted into a static buffer and written to a file handle opened at start), since a crash may
//! come with a broken heap. At most [`MAX_BLOCKS`] blocks a run; they may use the log's last
//! [`crate::CRASH_RESERVE`] bytes, so the run's log stays inside [`crate::LOG_MAX_BYTES`].

/// Crash blocks written in one run at most (a second thread can crash while the first is being handled).
pub const MAX_BLOCKS: u32 = 2;
/// The longest crash block (text past it is cut).
pub const BLOCK_MAX: usize = 6144;
/// Ordinary lines stop at `LOG_MAX_BYTES - CRASH_RESERVE`, so every block of a run fits in the reserve, with
/// room for the short lines written beside them (the game setting a filter, two of them, 192 bytes at most).
const _: () = assert!(MAX_BLOCKS as u64 * BLOCK_MAX as u64 + 4 * 192 <= crate::CRASH_RESERVE);

#[cfg(windows)]
pub use win::install;

/// Not on Windows: nothing to catch.
#[cfg(not(windows))]
pub fn install(_image: &'static crate::Image) {}

/// A fixed buffer that `write!` formats into; text past the end is dropped. No allocation.
pub struct Buf<const N: usize> {
    pub b: [u8; N],
    pub n: usize,
}

impl<const N: usize> Buf<N> {
    pub const fn new() -> Self {
        Buf { b: [0; N], n: 0 }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.b[..self.n]
    }
}

impl<const N: usize> Default for Buf<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> core::fmt::Write for Buf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let take = s.len().min(N - self.n);
        self.b[self.n..self.n + take].copy_from_slice(&s.as_bytes()[..take]);
        self.n += take;
        Ok(())
    }
}

/// Plain words for the exception codes a game meets.
pub fn code_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "access violation",
        0xC000_001D => "illegal instruction",
        0xC000_0094 => "integer divide by zero",
        0xC000_0095 => "integer overflow",
        0xC000_008C => "array bounds exceeded",
        0xC000_008E => "float divide by zero",
        0xC000_0090 => "float invalid operation",
        0xC000_00FD => "stack overflow",
        0xC000_0096 => "privileged instruction",
        0xC000_0006 => "in-page error",
        0xC000_0025 => "noncontinuable exception",
        0xC000_0409 => "stack buffer overrun / fast fail",
        0xC000_0374 => "heap corruption",
        0x8000_0003 => "breakpoint",
        0x8000_0002 => "datatype misalignment",
        0xE06D_7363 => "C++ exception (thrown, never caught)",
        _ => "exception",
    }
}

/// The access-violation detail: what the instruction tried to do.
pub fn access_kind(kind: usize) -> &'static str {
    match kind {
        0 => "read",
        1 => "write",
        8 => "execute",
        _ => "access",
    }
}

#[cfg(windows)]
mod win {
    use core::fmt::Write as _;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    use super::{BLOCK_MAX, Buf, MAX_BLOCKS, access_kind, code_name};

    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
    const MEM_COMMIT: u32 = 0x1000;
    const MEM_IMAGE: u32 = 0x0100_0000;
    const PAGE_NOACCESS: u32 = 0x01;
    const PAGE_GUARD: u32 = 0x100;
    const PAGE_EXEC_ANY: u32 = 0x10 | 0x20 | 0x40 | 0x80;

    #[repr(C)]
    struct Mbi {
        base: usize,
        alloc_base: usize,
        alloc_protect: u32,
        size: usize,
        state: u32,
        protect: u32,
        kind: u32,
    }

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        next: *const ExceptionRecord,
        address: usize,
        nparams: u32,
        info: [usize; 15],
    }

    #[repr(C)]
    struct Pointers {
        record: *const ExceptionRecord,
        context: *const u8,
    }

    type Filter = unsafe extern "system" fn(*const Pointers) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(f: Option<Filter>) -> Option<Filter>;
        fn VirtualQuery(addr: *const c_void, mbi: *mut Mbi, len: usize) -> usize;
        fn GetModuleFileNameW(module: *mut c_void, buf: *mut u16, len: u32) -> u32;
        fn GetCurrentThreadId() -> u32;
    }

    /// The filter the game (or the system, before us) set: called after ours.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    static BLOCKS: AtomicU32 = AtomicU32::new(0);
    static BUSY: AtomicBool = AtomicBool::new(false);
    static FILE: OnceLock<std::fs::File> = OnceLock::new();
    static EXE: AtomicUsize = AtomicUsize::new(0);
    /// A filter another module (an overlay, a graphics wrapper) set past the game's import: called after ours,
    /// before the game's.
    static OTHER: AtomicUsize = AtomicUsize::new(0);
    /// Set while ours is calling [`OTHER`]: when that one chains to its predecessor (ours), the call that comes
    /// back goes straight on to the game's filter, with no second block.
    static CHAINING: AtomicBool = AtomicBool::new(false);
    /// Set once the game's filter has been called for this crash.
    static GAME_DONE: AtomicBool = AtomicBool::new(false);
    /// Times the game set a filter (the first two are logged).
    static GAME_SETS: AtomicU32 = AtomicU32::new(0);

    /// The block's buffers, used only by [`report`] under `BUSY`: static, so a stack overflow's last page isn't
    /// spent on them.
    struct Scratch {
        block: core::cell::UnsafeCell<Buf<BLOCK_MAX>>,
        name: core::cell::UnsafeCell<[u16; 260]>,
    }
    // SAFETY: only touched by the one thread that holds `BUSY`.
    unsafe impl Sync for Scratch {}
    static SCRATCH: Scratch = Scratch {
        block: core::cell::UnsafeCell::new(Buf::new()),
        name: core::cell::UnsafeCell::new([0; 260]),
    };

    /// Logs one short line without allocating or waiting on the log's lock.
    fn quiet_log(text: &str) {
        let mut b: Buf<192> = Buf::new();
        let _ = writeln!(b, "[{:8.3}] {text}", crate::elapsed());
        crate::log_raw(b.bytes(), FILE.get());
    }

    /// Installs the filter and the panic hook, and keeps the filter first when the game sets its own.
    pub fn install(image: &'static crate::Image) {
        EXE.store(image.base, Ordering::Relaxed);
        if let Some(path) = crate::log_path()
            && let Ok(f) = std::fs::OpenOptions::new().append(true).open(path)
        {
            let _ = FILE.set(f);
        }
        std::panic::set_hook(Box::new(|info| {
            let msg = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("(no message)");
            let at = info
                .location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_else(|| "unknown place".into());
            let inside = crate::guard::current();
            crate::log(&format!(
                "PANIC in thread {} ({}): {msg} at {at}{}",
                // SAFETY: plain FFI call.
                unsafe { GetCurrentThreadId() },
                std::thread::current().name().unwrap_or("unnamed"),
                if inside.is_empty() {
                    String::new()
                } else {
                    format!(", in mod {inside}")
                }
            ));
        }));
        // SAFETY: `filter` has the filter signature.
        let prev = unsafe { SetUnhandledExceptionFilter(Some(filter)) };
        NEXT.store(prev.map_or(0, |f| f as usize), Ordering::Relaxed);
        match crate::pe::find_import(
            image.bytes(),
            &image.headers,
            "KERNEL32.dll",
            "SetUnhandledExceptionFilter",
        ) {
            Ok(rva) => {
                let slot = image.base + rva as usize;
                let detour = set_filter_detour as *const () as u32;
                // SAFETY: an aligned IAT entry inside the image; the game's code hasn't run yet.
                match unsafe { crate::mem::write(slot, &detour.to_le_bytes()) } {
                    Ok(()) => crate::log("crash logger on"),
                    Err(e) => crate::log(&format!(
                        "crash logger on, but the game can replace it ({e})"
                    )),
                }
            }
            Err(e) => crate::log(&format!("crash logger on ({e})")),
        }
        // Another module (an overlay, a graphics wrapper) can set a filter through kernel32 directly, past the
        // import above: every 5 s ours is put back in front, the other one kept behind it.
        let _ = std::thread::Builder::new()
            .name("grim-crash-watch".into())
            .spawn(|| {
                let mut told = false;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    // SAFETY: `filter` has the filter signature.
                    let prev = unsafe { SetUnhandledExceptionFilter(Some(filter)) };
                    let prev = prev.map_or(0, |f| f as usize);
                    if prev != filter as *const () as usize {
                        OTHER.store(prev, Ordering::Relaxed);
                        if !told {
                            told = true;
                            quiet_log(
                                "another module set an exception filter; the crash logger is back in front of it",
                            );
                        }
                    }
                }
            });
    }

    /// The game's `SetUnhandledExceptionFilter`: its filter is kept to be called after ours, ours stays set.
    unsafe extern "system" fn set_filter_detour(f: Option<Filter>) -> Option<Filter> {
        let old = NEXT.swap(f.map_or(0, |f| f as usize), Ordering::Relaxed);
        // Quiet: the C runtime also calls this on its way down (abort, a failed check), with the process broken.
        if GAME_SETS.fetch_add(1, Ordering::Relaxed) < 2 {
            quiet_log(if f.is_some() {
                "the game set an exception filter (its own); kept behind the crash logger"
            } else {
                "the game cleared the exception filter; the crash logger stays"
            });
        }
        // SAFETY: `old` was a filter or 0.
        unsafe { std::mem::transmute::<usize, Option<Filter>>(old) }
    }

    unsafe extern "system" fn filter(ptrs: *const Pointers) -> i32 {
        if CHAINING.load(Ordering::Acquire) {
            // Back from the other module's filter, chaining to ours.
            // SAFETY: as for the outer call.
            return unsafe { call_game(ptrs) };
        }
        GAME_DONE.store(false, Ordering::Relaxed);
        if !BUSY.swap(true, Ordering::Acquire) {
            if BLOCKS.fetch_add(1, Ordering::Relaxed) < MAX_BLOCKS {
                // SAFETY: the system passes valid exception pointers.
                unsafe { report(ptrs) };
            }
            BUSY.store(false, Ordering::Release);
        }
        let other = OTHER.load(Ordering::Relaxed);
        if other != 0
            && other != filter as *const () as usize
            && !CHAINING.swap(true, Ordering::Acquire)
        {
            // SAFETY: a filter another module set.
            let r = unsafe { std::mem::transmute::<usize, Filter>(other)(ptrs) };
            CHAINING.store(false, Ordering::Release);
            if r != EXCEPTION_CONTINUE_SEARCH {
                return r;
            }
        }
        // SAFETY: as above.
        unsafe { call_game(ptrs) }
    }

    /// The game's (or the system's) filter, once per crash.
    unsafe fn call_game(ptrs: *const Pointers) -> i32 {
        let next = NEXT.load(Ordering::Relaxed);
        if next == 0
            || next == filter as *const () as usize
            || GAME_DONE.swap(true, Ordering::AcqRel)
        {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        // SAFETY: a filter the system or the game set.
        unsafe { std::mem::transmute::<usize, Filter>(next)(ptrs) }
    }

    fn query(addr: usize) -> Option<Mbi> {
        let mut m = Mbi {
            base: 0,
            alloc_base: 0,
            alloc_protect: 0,
            size: 0,
            state: 0,
            protect: 0,
            kind: 0,
        };
        // SAFETY: VirtualQuery only reads the address space map.
        let n = unsafe { VirtualQuery(addr as *const c_void, &mut m, size_of::<Mbi>()) };
        (n != 0).then_some(m)
    }

    /// `len` bytes at `addr` can be read.
    fn readable(addr: usize, len: usize) -> bool {
        let Some(m) = query(addr) else { return false };
        m.state == MEM_COMMIT
            && m.protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
            && m.protect != 0
            && addr.checked_add(len).is_some_and(|e| e <= m.base + m.size)
    }

    /// The module holding `addr` when it is code in a loaded module: (module base, true if executable).
    fn module_of(addr: usize) -> Option<(usize, bool)> {
        let m = query(addr)?;
        (m.state == MEM_COMMIT && m.kind == MEM_IMAGE)
            .then_some((m.alloc_base, m.protect & PAGE_EXEC_ANY != 0))
    }

    /// Writes `addr` as `module+0xOFF` (and the 0x400000-based address for the exe), or the bare address.
    fn where_is<const N: usize>(b: &mut Buf<N>, addr: usize) {
        let Some((base, _)) = module_of(addr) else {
            let _ = write!(b, "{addr:#010x} (not in a module)");
            return;
        };
        // SAFETY: only `report` gets here, under `BUSY`.
        let name = unsafe { &mut *SCRATCH.name.get() };
        // SAFETY: a module base is its handle; the buffer's length is passed.
        let n = unsafe { GetModuleFileNameW(base as *mut c_void, name.as_mut_ptr(), 260) } as usize;
        let full = &name[..n.min(260)];
        let short = full
            .iter()
            .rposition(|&c| c == b'\\' as u16 || c == b'/' as u16)
            .map_or(full, |i| &full[i + 1..]);
        for c in char::decode_utf16(short.iter().copied()) {
            let _ = b.write_char(c.unwrap_or('?'));
        }
        if n == 0 {
            let _ = write!(b, "module@{base:#x}");
        }
        let _ = write!(b, "+{:#x}", addr - base);
        if base == EXE.load(Ordering::Relaxed) {
            let _ = write!(
                b,
                " ({:#x})",
                addr - base + crate::pe::PREFERRED_BASE as usize
            );
        }
    }

    fn reg(ctx: *const u8, off: usize) -> usize {
        // SAFETY: an x86 CONTEXT is 0x2CC bytes; every offset used is inside it.
        unsafe { (ctx.add(off) as *const u32).read_unaligned() as usize }
    }

    unsafe fn report(ptrs: *const Pointers) {
        // SAFETY: the caller passes the system's exception pointers.
        let (rec, ctx) = unsafe { (&*(*ptrs).record, (*ptrs).context) };
        // SAFETY: under `BUSY` (see `Scratch`).
        let b = unsafe { &mut *SCRATCH.block.get() };
        b.n = 0;
        let mut pre: Buf<24> = Buf::new();
        let _ = write!(pre, "[{:8.3}] ", crate::elapsed());
        let p = core::str::from_utf8(pre.bytes()).unwrap_or("");
        // SAFETY: plain FFI call.
        let tid = unsafe { GetCurrentThreadId() };
        let _ = writeln!(
            b,
            "{p}CRASH: {} ({:#010x}) in thread {tid}",
            code_name(rec.code),
            rec.code
        );
        let _ = write!(b, "{p}  at ");
        where_is(b, rec.address);
        let _ = writeln!(b);
        if rec.code == 0xC000_0005 && rec.nparams >= 2 {
            let _ = writeln!(
                b,
                "{p}  tried to {} {:#010x}",
                access_kind(rec.info[0]),
                rec.info[1]
            );
        }
        let inside = crate::guard::current();
        if !inside.is_empty() {
            let _ = writeln!(b, "{p}  inside mod {inside}");
        }
        if ctx.is_null() {
            let _ = writeln!(b, "{p}  (no registers)");
        } else {
            let r = |o| reg(ctx, o);
            let _ = writeln!(
                b,
                "{p}  eax={:08x} ebx={:08x} ecx={:08x} edx={:08x} esi={:08x} edi={:08x}",
                r(0xB0),
                r(0xA4),
                r(0xAC),
                r(0xA8),
                r(0xA0),
                r(0x9C)
            );
            let (eip, esp, ebp) = (r(0xB8), r(0xC4), r(0xB4));
            let _ = writeln!(
                b,
                "{p}  eip={eip:08x} esp={esp:08x} ebp={ebp:08x} eflags={:08x}",
                r(0xC0)
            );
            if readable(eip, 16) {
                let _ = write!(b, "{p}  code at eip:");
                for i in 0..16 {
                    // SAFETY: checked readable.
                    let _ = write!(b, " {:02x}", unsafe { *((eip + i) as *const u8) });
                }
                let _ = writeln!(b);
            }
            // Frame chain: [ebp] = caller's ebp, [ebp+4] = return address (when the code keeps frames).
            let _ = writeln!(b, "{p}  frames (ebp chain):");
            let mut fp = ebp;
            let mut shown = 0;
            while shown < 16 && fp % 4 == 0 && readable(fp, 8) {
                // SAFETY: checked readable.
                let (up, ret) = unsafe { (*(fp as *const usize), *((fp + 4) as *const usize)) };
                if !module_of(ret).is_some_and(|(_, x)| x) {
                    break;
                }
                let _ = write!(b, "{p}    ");
                where_is(b, ret);
                let _ = writeln!(b);
                shown += 1;
                if up <= fp {
                    break;
                }
                fp = up;
            }
            if shown == 0 {
                let _ = writeln!(b, "{p}    (none)");
            }
            // Stack scan: dwords near esp that point into code. Some are stale; the first few usually tell.
            let _ = writeln!(b, "{p}  stack scan (values near esp that point into code):");
            let mut found = 0;
            let mut a = esp & !3;
            let end = esp.saturating_add(1024 * 4);
            while found < 16 && a < end && readable(a, 4) {
                // SAFETY: checked readable.
                let v = unsafe { *(a as *const usize) };
                if module_of(v).is_some_and(|(_, x)| x) {
                    let _ = write!(b, "{p}    [esp+{:#05x}] ", a - esp);
                    where_is(b, v);
                    let _ = writeln!(b);
                    found += 1;
                }
                a += 4;
            }
        }
        let _ = writeln!(
            b,
            "{p}  (passed on to the game and the system; anything logged below came after the crash)"
        );
        crate::log_raw(b.bytes(), FILE.get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write as _;

    #[test]
    fn buf_drops_overflow() {
        let mut b: Buf<8> = Buf::new();
        let _ = write!(b, "0123456789");
        assert_eq!(b.bytes(), b"01234567");
        assert_eq!(code_name(0xC000_0005), "access violation");
        assert_eq!(access_kind(1), "write");
    }
}
