//! Tests of the live-memory parts, run on Windows or under Wine:
//! `CARGO_TARGET_I686_PC_WINDOWS_GNU_RUNNER=wine cargo test -p grim-runtime --target i686-pc-windows-gnu`.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use super::*;

fn ctx(id: &'static str) -> ModCtx {
    let image: &'static Image = Box::leak(Box::new(find_image().unwrap()));
    ModCtx {
        id,
        settings: toml::Table::new(),
        image,
    }
}

/// Address of `f` as the API takes it (at the preferred base).
fn at(c: &ModCtx, f: usize) -> u32 {
    (f as u32).wrapping_sub(c.image.delta())
}

// push ebp; mov ebp, esp; mov eax, [ebp+8]; add eax, 1; pop ebp; ret
#[unsafe(naked)]
extern "C" fn plus_one(_a: u32) -> u32 {
    // As bytes: the assembler would pick another encoding of `mov ebp, esp`.
    core::arch::naked_asm!(".byte 0x55, 0x8B, 0xEC, 0x8B, 0x45, 0x08, 0x83, 0xC0, 0x01, 0x5D, 0xC3")
}
const PLUS_ONE_HEAD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x8B, 0x45, 0x08];

static TRAMP: AtomicUsize = AtomicUsize::new(0);

extern "C" fn times_ten(a: u32) -> u32 {
    // SAFETY: the trampoline of `plus_one`, same signature.
    let orig: extern "C" fn(u32) -> u32 =
        unsafe { std::mem::transmute(TRAMP.load(Ordering::SeqCst)) };
    orig(a) * 10
}

#[test]
fn hook_patch_claim_undo() {
    let f: extern "C" fn(u32) -> u32 = std::hint::black_box(plus_one);
    assert_eq!(f(4), 5);
    let mut c = ctx("t-hook");
    let a = at(&c, plus_one as *const () as usize);
    // Wrong expected bytes: refused, nothing changed.
    assert!(
        c.patch(a, &[0x90, 0x90], &[0xCC, 0xCC])
            .unwrap_err()
            .contains("expected")
    );
    let e = unsafe { c.hook(a, &PLUS_ONE_HEAD[..3], times_ten as *const () as usize) }.unwrap_err();
    assert!(e.contains("covers 6"), "{e}");
    let tramp = unsafe { c.hook(a, &PLUS_ONE_HEAD, times_ten as *const () as usize) }.unwrap();
    TRAMP.store(tramp, Ordering::SeqCst);
    assert_eq!(f(4), 50);
    // Another mod can't touch the same bytes.
    let mut d = ctx("t-other");
    assert!(d.patch(a + 1, &[0xFF], &[0x90]).is_err());
    c.undo();
    assert_eq!(f(4), 5);
    // A patch: `add eax, 1` -> `add eax, 2`, then undone.
    let mut e = ctx("t-patch");
    e.patch(a + 6, &[0x83, 0xC0, 0x01], &[0x83, 0xC0, 0x02])
        .unwrap();
    assert_eq!(f(4), 6);
    e.undo();
    assert_eq!(f(4), 5);
}

// push ebp; mov ebp, esp; mov eax, [ebp+8]; add eax, 3; pop ebp; ret
#[unsafe(naked)]
extern "C" fn plus_three(_a: u32) -> u32 {
    core::arch::naked_asm!(".byte 0x55, 0x8B, 0xEC, 0x8B, 0x45, 0x08, 0x83, 0xC0, 0x03, 0x5D, 0xC3")
}

static CHAIN_A: AtomicUsize = AtomicUsize::new(0);
static CHAIN_B: AtomicUsize = AtomicUsize::new(0);

extern "C" fn chain_a(a: u32) -> u32 {
    // SAFETY: mod A's trampoline (the original), same signature.
    let orig: extern "C" fn(u32) -> u32 =
        unsafe { std::mem::transmute(CHAIN_A.load(Ordering::SeqCst)) };
    orig(a) * 10
}

extern "C" fn chain_b(a: u32) -> u32 {
    // SAFETY: mod B's trampoline (mod A's detour), same signature.
    let next: extern "C" fn(u32) -> u32 =
        unsafe { std::mem::transmute(CHAIN_B.load(Ordering::SeqCst)) };
    next(a + 100)
}

#[test]
fn hooks_chain() {
    let f: extern "C" fn(u32) -> u32 = std::hint::black_box(plus_three);
    assert_eq!(f(4), 7);
    let mut a = ctx("t-chain-a");
    let addr = at(&a, plus_three as *const () as usize);
    let t = unsafe { a.hook(addr, &PLUS_ONE_HEAD, chain_a as *const () as usize) }.unwrap();
    CHAIN_A.store(t, Ordering::SeqCst);
    assert_eq!(f(4), 70);
    let mut b = ctx("t-chain-b");
    // Wrong original bytes: refused.
    assert!(unsafe { b.hook(addr, &[0x90; 6], chain_b as *const () as usize) }.is_err());
    // A second mod on the same function runs first, then mod A, then the original.
    let t = unsafe { b.hook(addr, &PLUS_ONE_HEAD, chain_b as *const () as usize) }.unwrap();
    CHAIN_B.store(t, Ordering::SeqCst);
    assert_eq!(f(4), 1070);
    // Still no plain patch over the hook.
    assert!(b.patch(addr + 1, &[0x8B], &[0x90]).is_err());
    b.undo();
    assert_eq!(f(4), 70);
    a.undo();
    assert_eq!(f(4), 7);
}

static SLEEPS: AtomicU32 = AtomicU32::new(0);
static SLEEP_ORIG: AtomicUsize = AtomicUsize::new(0);

extern "system" fn counting_sleep(ms: u32) {
    SLEEPS.fetch_add(1, Ordering::SeqCst);
    // SAFETY: the original Sleep.
    let orig: extern "system" fn(u32) =
        unsafe { std::mem::transmute(SLEEP_ORIG.load(Ordering::SeqCst)) };
    orig(ms)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn Sleep(ms: u32);
}

#[test]
fn import_hook() {
    let mut c = ctx("t-iat");
    let orig = unsafe {
        c.hook_import(
            "kernel32.dll",
            "Sleep",
            counting_sleep as *const () as usize,
        )
    }
    .unwrap();
    SLEEP_ORIG.store(orig, Ordering::SeqCst);
    unsafe { Sleep(1) };
    assert!(SLEEPS.load(Ordering::SeqCst) >= 1);
    c.undo();
    let n = SLEEPS.load(Ordering::SeqCst);
    unsafe { Sleep(1) };
    assert_eq!(SLEEPS.load(Ordering::SeqCst), n);
    assert!(unsafe { c.hook_import("kernel32.dll", "NoSuchFunction", 1) }.is_err());
}

static PID_ORDER: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
static PID_A: AtomicUsize = AtomicUsize::new(0);
static PID_B: AtomicUsize = AtomicUsize::new(0);
/// The test's own thread: other test threads call GetCurrentProcessId too, so only its calls are recorded.
static PID_THREAD: AtomicUsize = AtomicUsize::new(0);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
}

fn pid_record(tag: u8) {
    if unsafe { GetCurrentThreadId() } as usize == PID_THREAD.load(Ordering::SeqCst) {
        PID_ORDER.lock().unwrap().push(tag);
    }
}

extern "system" fn pid_a() -> u32 {
    pid_record(b'a');
    // SAFETY: what the slot held before mod A's hook; same signature.
    let orig: extern "system" fn() -> u32 =
        unsafe { std::mem::transmute(PID_A.load(Ordering::SeqCst)) };
    orig()
}

extern "system" fn pid_b() -> u32 {
    pid_record(b'b');
    // SAFETY: as above, for mod B (mod A's detour).
    let orig: extern "system" fn() -> u32 =
        unsafe { std::mem::transmute(PID_B.load(Ordering::SeqCst)) };
    orig()
}

#[test]
fn import_hooks_chain() {
    PID_THREAD.store(unsafe { GetCurrentThreadId() } as usize, Ordering::SeqCst);
    let pid = unsafe { GetCurrentProcessId() };
    let mut a = ctx("t-ichain-a");
    let mut b = ctx("t-ichain-b");
    let o = unsafe {
        a.hook_import(
            "kernel32.dll",
            "GetCurrentProcessId",
            pid_a as *const () as usize,
        )
    };
    PID_A.store(o.unwrap(), Ordering::SeqCst);
    // A second mod hooks the same import: it gets mod A's detour and runs first.
    let o = unsafe {
        b.hook_import(
            "kernel32.dll",
            "GetCurrentProcessId",
            pid_b as *const () as usize,
        )
    };
    assert_eq!(o.as_ref().ok(), Some(&(pid_a as *const () as usize)));
    PID_B.store(o.unwrap(), Ordering::SeqCst);
    assert_eq!(unsafe { GetCurrentProcessId() }, pid);
    assert_eq!(std::mem::take(&mut *PID_ORDER.lock().unwrap()), b"ba");
    // A plain patch over the slot is still refused.
    let img = a.image;
    let slot = img.base
        + pe::find_import(
            img.bytes(),
            &img.headers,
            "kernel32.dll",
            "GetCurrentProcessId",
        )
        .unwrap() as usize;
    let mut c = ctx("t-ichain-c");
    assert!(c.write(slot, &[0, 0, 0, 0]).is_err());
    // Undoing B leaves A in place; undoing A restores the system's.
    b.undo();
    assert_eq!(unsafe { GetCurrentProcessId() }, pid);
    assert_eq!(std::mem::take(&mut *PID_ORDER.lock().unwrap()), b"a");
    a.undo();
    assert_eq!(unsafe { GetCurrentProcessId() }, pid);
    assert!(PID_ORDER.lock().unwrap().is_empty());
}

extern "system" fn method_a(_this: usize) -> u32 {
    1
}
extern "system" fn method_b(_this: usize) -> u32 {
    2
}

#[test]
fn vtable_swap() {
    // A vtable in read-only memory, as a COM class's would be.
    static VT: [extern "system" fn(usize) -> u32; 2] = [method_a, method_a];
    let vt = VT.as_ptr() as *const usize;
    let call = |i: usize| -> u32 {
        // SAFETY: entries are `extern "system" fn(usize) -> u32`.
        let f: extern "system" fn(usize) -> u32 =
            unsafe { std::mem::transmute(std::ptr::read_volatile(vt.add(i))) };
        f(0)
    };
    let old = unsafe { swap_vtable(vt, 1, method_b as *const () as usize) }.unwrap();
    assert_eq!(old, Some(method_a as *const () as usize));
    assert_eq!((call(0), call(1)), (1, 2));
    assert_eq!(
        unsafe { swap_vtable(vt, 1, method_b as *const () as usize) }.unwrap(),
        None
    );
}
