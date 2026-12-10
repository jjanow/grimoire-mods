//! Live memory: the exe's base, writing code and data, executable memory for trampolines. Windows only; elsewhere
//! every call fails (the crate's pure parts still build and test on the host).

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
pub use other::*;

#[cfg(not(windows))]
mod other {
    pub fn exe_base() -> usize {
        0
    }
    /// # Safety
    /// Never called off Windows.
    pub unsafe fn write(_addr: usize, _bytes: &[u8]) -> Result<(), String> {
        Err("not supported on this platform".into())
    }
    pub fn alloc_exec(_len: usize) -> Result<usize, String> {
        Err("not supported on this platform".into())
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::sync::Mutex;

    const MEM_COMMIT: u32 = 0x1000;
    const MEM_RESERVE: u32 = 0x2000;
    const PAGE_EXECUTE_READWRITE: u32 = 0x40;
    const SLAB: usize = 0x10000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn VirtualAlloc(addr: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn VirtualProtect(addr: *mut c_void, size: usize, new: u32, old: *mut u32) -> i32;
        fn FlushInstructionCache(process: *mut c_void, addr: *const c_void, size: usize) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn GetLastError() -> u32;
    }

    /// Load address of the process's exe.
    pub fn exe_base() -> usize {
        // SAFETY: a null name returns the exe's handle, which is its base.
        unsafe { GetModuleHandleW(std::ptr::null()) as usize }
    }

    static WRITE_LOCK: Mutex<()> = Mutex::new(());

    /// Writes `bytes` at `addr`, lifting the page protection for the write and flushing the instruction cache.
    ///
    /// # Safety
    /// The range must be mapped, and no other thread may be executing or reading it mid-write.
    pub unsafe fn write(addr: usize, bytes: &[u8]) -> Result<(), String> {
        if bytes.is_empty() {
            return Ok(());
        }
        let _g = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut old = 0u32;
        // SAFETY: the caller guarantees the range is mapped; protection is restored after the copy.
        unsafe {
            if VirtualProtect(
                addr as *mut c_void,
                bytes.len(),
                PAGE_EXECUTE_READWRITE,
                &mut old,
            ) == 0
            {
                return Err(format!(
                    "VirtualProtect({addr:#x}, {}) failed: error {}",
                    bytes.len(),
                    GetLastError()
                ));
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len());
            let mut ignored = 0u32;
            VirtualProtect(addr as *mut c_void, bytes.len(), old, &mut ignored);
            FlushInstructionCache(GetCurrentProcess(), addr as *const c_void, bytes.len());
        }
        Ok(())
    }

    struct Slab {
        base: usize,
        used: usize,
    }

    static SLABS: Mutex<Vec<Slab>> = Mutex::new(Vec::new());

    /// `len` bytes of executable memory (16-byte aligned), never freed: a thread may still be in a trampoline.
    pub fn alloc_exec(len: usize) -> Result<usize, String> {
        let len = (len + 15) & !15;
        if len > SLAB {
            return Err(format!("{len} bytes of code is too much"));
        }
        let mut slabs = SLABS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = slabs.iter_mut().find(|s| s.used + len <= SLAB) {
            s.used += len;
            return Ok(s.base + s.used - len);
        }
        // SAFETY: fresh pages; failure is a null return.
        let p = unsafe {
            VirtualAlloc(
                std::ptr::null_mut(),
                SLAB,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_EXECUTE_READWRITE,
            )
        };
        if p.is_null() {
            // SAFETY: plain FFI call.
            return Err(format!("VirtualAlloc failed: error {}", unsafe {
                GetLastError()
            }));
        }
        slabs.push(Slab {
            base: p as usize,
            used: len,
        });
        Ok(p as usize)
    }
}
