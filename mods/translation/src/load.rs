//! The language's text, swapped in at the data pack's loader.
//!
//! Folder: `mods\translation\<language>\`, every `.po` file in it and in its subfolders (one level: the export's
//! `npc\`). A string's id (msgctxt `ENTRY:index`) says which entry it belongs to, so file names don't matter.
//!
//! The loader 0x565470 (cdecl: slot, priority; returns the buffer) reads an entry into the buffer at slot +0x1E
//! when that is 0, and decodes it in place. The hook notes whether the slot was empty, calls the loader, and when a
//! text entry (flags +0xD bit 4) was just read that the language translates, it takes the buffer out of the slot
//! (+0x1E = 0, so the allocator's eviction 0x565A10 can't free it meanwhile), allocates one for the translated
//! entry with the game's own allocator 0x565910 (so the game's free 0x62B460 in 0x565980 fits it), copies it in,
//! puts it in the slot and frees the English one. Slot +0xE (the entry's size in the pack) is left: the loader
//! reads that many bytes again if the entry is ever evicted and loaded anew, and the hook swaps again then.

#[cfg(target_arch = "x86")]
use std::path::Path;
use std::path::PathBuf;

#[cfg(target_arch = "x86")]
use grim_text::catalog::Catalog;
#[cfg(target_arch = "x86")]
use grim_text::codepage::CodePage;

/// `mods\translation\<language>` (must exist).
pub fn language_dir(language: &str) -> Result<PathBuf, String> {
    if language.contains(['/', '\\', ':']) || language.starts_with('.') {
        return Err(format!(
            "language = \"{language}\": a folder name in mods\\translation"
        ));
    }
    let d = grim_runtime::mods_dir()
        .ok_or("no mods folder")?
        .join("translation")
        .join(language);
    if !d.is_dir() {
        return Err(format!("{}: no such folder", d.display()));
    }
    Ok(d)
}

#[cfg(target_arch = "x86")]
pub use hook::{has_letters, install, labels, page};

#[cfg(target_arch = "x86")]
mod hook {
    use super::*;
    use grim_runtime::{ModCtx, guard, log};
    use grim_text::exe::{self, Labels};
    use grim_text::mlb::{self, Mlb};
    use grim_text::{build, entry::Entry};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    // ---- addresses (build 4388404, preferred base 0x400000) ----

    /// Loader 0x565470 (cdecl: slot, priority → buffer): `push ebp; mov ebp, esp; push ecx; push esi`.
    const LOAD: u32 = 0x0056_5470;
    const LOAD_OLD: [u8; 5] = [0x55, 0x8B, 0xEC, 0x51, 0x56];
    /// The pack's allocator 0x565910 (cdecl: size → buffer; evicts cached entries until it succeeds).
    const ALLOC: u32 = 0x0056_5910;
    const ALLOC_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
    /// `free` 0x62B460 (cdecl), what the pack's eviction 0x565980 frees a buffer with.
    const FREE: u32 = 0x0062_B460;
    const FREE_OLD: [u8; 5] = [0x8B, 0xFF, 0x55, 0x8B, 0xEC];
    /// The entry slots' array (0x22 bytes a slot: name, +0xD flags, +0xE size, +0x1E buffer).
    const SLOTS: u32 = 0x006C_5008;
    const SLOT_LEN: usize = 0x22;
    const FLAG_TEXT: u8 = 0x10;

    static ORIG: AtomicUsize = AtomicUsize::new(0);
    static VA_ALLOC: AtomicUsize = AtomicUsize::new(0);
    static VA_FREE: AtomicUsize = AtomicUsize::new(0);
    static VA_SLOTS: AtomicUsize = AtomicUsize::new(0);
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    static CATALOG: OnceLock<Catalog> = OnceLock::new();

    /// The language's code page, once its text has been read.
    pub fn page() -> Option<&'static CodePage> {
        CATALOG.get().and_then(|c| c.page.as_ref())
    }

    /// Whether the language's text has letters outside ASCII (false until it has been read, and with no language).
    pub fn has_letters() -> bool {
        CATALOG
            .get()
            .is_some_and(|c| c.page.as_ref().is_none_or(|p| !p.is_empty()))
    }

    static LABELS: OnceLock<Labels> = OnceLock::new();

    /// The exe's labels and their translations (`grim_text::exe`), once the language's text has been read.
    pub fn labels() -> Option<&'static Labels> {
        let c = CATALOG.get()?;
        let l = LABELS.get_or_init(|| {
            let mut l = Labels::default();
            let Some(tr) = c.entries.get(exe::NAME) else {
                return l;
            };
            for (i, &addr) in exe::UI.iter().enumerate() {
                let Some(t) = tr.get(&i).filter(|t| !t.trim().is_empty()) else {
                    continue;
                };
                // SAFETY: a NUL-terminated string in the exe's data (checked plausible before use).
                let en = unsafe {
                    std::ffi::CStr::from_ptr(grim_runtime::va(addr) as *const std::ffi::c_char)
                        .to_bytes()
                        .to_vec()
                };
                if !exe::plausible(&en) {
                    continue;
                }
                let t = t.replace(['\n', '\r', '\t'], " ");
                let b = match &c.page {
                    Some(p) if !t.is_ascii() => p.encode(&t),
                    _ => t.into_bytes(),
                };
                l.add(en, b);
            }
            log(&format!(
                "translation: {} labels of the exe translated",
                l.len()
            ));
            l
        });
        (!l.is_empty()).then_some(l)
    }

    /// Translated entries as built (`None`: nothing to change), by name.
    static BUILT: Mutex<Option<Built>> = Mutex::new(None);
    /// Entry name → its translated layout (`None`: nothing to change).
    type Built = HashMap<String, Option<Arc<Vec<u8>>>>;

    type LoadFn = unsafe extern "C" fn(i32, u32) -> usize;
    type AllocFn = unsafe extern "C" fn(usize) -> usize;
    type FreeFn = unsafe extern "C" fn(usize);

    fn catalog() -> &'static Catalog {
        CATALOG.get_or_init(|| {
            let c = Catalog::read(DIR.get().map_or(Path::new(""), PathBuf::as_path));
            for n in &c.notes {
                log(&format!("translation: {n}"));
            }
            if let Some(p) = &c.page {
                grim_runtime::text::set_code_page(p.letters().to_vec());
            }
            c
        })
    }

    /// The translated layout of entry `name`, given the English one.
    fn built(name: &str, english: &[u8]) -> Option<Arc<Vec<u8>>> {
        let mut g = BUILT.lock().unwrap_or_else(|e| e.into_inner());
        let map = g.get_or_insert_with(HashMap::new);
        if let Some(b) = map.get(name) {
            return b.clone();
        }
        // Nothing to change unless the build below finishes (a panic in it then isn't retried on every load).
        map.insert(name.to_string(), None);
        let b = (|| {
            let tr = catalog().entries.get(name)?;
            let Some(e) = Entry::parse(english) else {
                log(&format!(
                    "translation: {name}: layout not understood, left in English"
                ));
                return None;
            };
            let t0 = std::time::Instant::now();
            let measure = |s: &str| crate::draw::measure(s);
            let (mut out, rep) = build::apply(name, &e, tr, &measure);
            let page = catalog().page.as_ref();
            let table = !grim_text::rules::is_messages(name);
            for (i, s) in out.strings.iter_mut().enumerate() {
                if let (Some(p), Ok(t)) = (page, std::str::from_utf8(s))
                    && !t.is_ascii()
                {
                    *s = p.encode(t);
                }
                // The English of replaced table strings, for mods that sort lines by the game's words.
                if table && e.strings.get(i).is_some_and(|en| en != s) {
                    grim_runtime::text::add_english(s.clone(), e.strings[i].clone());
                }
            }
            out.longest = e.longest;
            out.fix_longest();
            let bytes = out.to_bytes()?;
            log(&format!(
                "translation: {name}: {} translated, {} re-wrapped, {} moved to the end; {} bytes -> {} ({} ms)",
                rep.translated,
                rep.rewrapped,
                rep.moved,
                english.len(),
                bytes.len(),
                t0.elapsed().as_millis()
            ));
            let few = |v: &[usize]| {
                let s: Vec<String> = v.iter().take(12).map(|i| format!("{name}:{i}")).collect();
                format!("{}{}", s.join(" "), if v.len() > 12 { " ..." } else { "" })
            };
            if !rep.kept_english.is_empty() {
                log(&format!(
                    "translation: {name}: do-not-translate strings kept in English: {}",
                    few(&rep.kept_english)
                ));
            }
            if !rep.codes_differ.is_empty() {
                log(&format!(
                    "translation: {name}: [codes] differ from the English: {}",
                    few(&rep.codes_differ)
                ));
            }
            if !rep.partial.is_empty() {
                log(&format!(
                    "translation: {name}: messages translated in part (their lines without a msgstr are left out): {}",
                    few(&rep.partial)
                ));
            }
            if !rep.unknown.is_empty() {
                log(&format!(
                    "translation: {name}: ids not in the game: {}",
                    few(&rep.unknown)
                ));
            }
            (bytes.as_slice() != english).then(|| Arc::new(bytes))
        })();
        map.insert(name.to_string(), b.clone());
        b
    }

    /// After the loader read slot `rec` afresh: swaps the translation in.
    unsafe fn swap(rec: usize) {
        // SAFETY: a slot of the pack's entry table (0x22 bytes); its buffer holds +0xE decoded bytes.
        unsafe {
            if *((rec + 0xD) as *const u8) & FLAG_TEXT == 0 {
                return;
            }
            let name_b = std::slice::from_raw_parts(rec as *const u8, 13);
            let end = name_b.iter().position(|&b| b == 0).unwrap_or(13);
            let name = String::from_utf8_lossy(&name_b[..end]).to_ascii_uppercase();
            if !catalog().entries.contains_key(&name) {
                return;
            }
            let buf = *((rec + 0x1E) as *const usize);
            let size = *((rec + 0xE) as *const u32) as usize;
            if buf == 0 || size == 0 {
                return;
            }
            let english = std::slice::from_raw_parts(buf as *const u8, size);
            let Some(new) = built(&name, english) else {
                return;
            };
            let alloc: AllocFn = std::mem::transmute(VA_ALLOC.load(Ordering::Relaxed));
            let free: FreeFn = std::mem::transmute(VA_FREE.load(Ordering::Relaxed));
            *((rec + 0x1E) as *mut usize) = 0;
            // At least the English size (+0xE, which stays): code that reads that many bytes stays inside.
            let len = new.len().max(size);
            let p = alloc(len);
            if p == 0 {
                *((rec + 0x1E) as *mut usize) = buf;
                return;
            }
            std::ptr::copy_nonoverlapping(new.as_ptr(), p as *mut u8, new.len());
            std::ptr::write_bytes((p + new.len()) as *mut u8, 0, len - new.len());
            *((rec + 0x1E) as *mut usize) = p;
            free(buf);
        }
    }

    unsafe extern "C" fn load_detour(slot: i32, prio: u32) -> usize {
        // SAFETY: the original's own arguments; the slot table pointer is the game's, read as the loader does.
        unsafe {
            let orig: LoadFn = std::mem::transmute(ORIG.load(Ordering::Relaxed));
            let table = *(VA_SLOTS.load(Ordering::Relaxed) as *const usize);
            let rec = table + slot as usize * SLOT_LEN;
            let fresh = table != 0 && slot >= 0 && *((rec + 0x1E) as *const usize) == 0;
            let r = orig(slot, prio);
            if !fresh {
                return r;
            }
            guard::call(crate::MOD.id, || swap(rec));
            *((rec + 0x1E) as *const usize)
        }
    }

    // ---- the topic table NPCWORDS.MLB ----

    /// The table loader 0x544570 (thiscall: table, file name, offset or −1 → bool; `ret 8`): reads an `MLB`
    /// table straight from a file (for NPCWORDS.MLB: the pack, at the entry's offset).
    const MLB_LOAD: u32 = 0x0054_4570;
    const MLB_LOAD_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x70];
    /// The pack header (word +0xA8: number of entries).
    const PACK_HEADER: u32 = 0x006C_5000;
    /// Where the translated table is written for the loader to read (below the game folder).
    const MLB_CACHE: &str = "mods\\translation\\.cache";

    static ORIG_MLB: AtomicUsize = AtomicUsize::new(0);
    static VA_HEADER: AtomicUsize = AtomicUsize::new(0);
    /// The translated table's file name (NUL-terminated), once written.
    static MLB_FILE: OnceLock<Option<Vec<u8>>> = OnceLock::new();

    type MlbFn = unsafe extern "thiscall" fn(usize, *const u8, i32) -> u8;

    /// The pack entry `name`'s (size, offset), from the game's entry table.
    unsafe fn entry_of(name: &str) -> Option<(usize, i32)> {
        // SAFETY: the pack's header and entry table as the game keeps them.
        unsafe {
            let head = *(VA_HEADER.load(Ordering::Relaxed) as *const usize);
            let table = *(VA_SLOTS.load(Ordering::Relaxed) as *const usize);
            if head == 0 || table == 0 {
                return None;
            }
            let n = *((head + 0xA8) as *const i16) as usize;
            (0..n).find_map(|i| {
                let rec = table + i * SLOT_LEN;
                let b = std::slice::from_raw_parts(rec as *const u8, 13);
                let end = b.iter().position(|&c| c == 0).unwrap_or(13);
                b[..end].eq_ignore_ascii_case(name.as_bytes()).then(|| {
                    (
                        *((rec + 0xE) as *const u32) as usize,
                        *((rec + 0x12) as *const i32),
                    )
                })
            })
        }
    }

    /// Builds and writes the translated topic table; its file name for the loader.
    fn translated_mlb(pack: &[u8], offset: i32, size: usize) -> Option<Vec<u8>> {
        let tr = catalog().entries.get(mlb::NAME)?;
        let pack = String::from_utf8_lossy(pack).into_owned();
        let mut raw = vec![0u8; size];
        {
            use std::io::{Read, Seek, SeekFrom};
            let mut f = std::fs::File::open(&pack).ok()?;
            f.seek(SeekFrom::Start(offset as u64)).ok()?;
            f.read_exact(&mut raw).ok()?;
        }
        let Some(m) = Mlb::parse(&raw) else {
            log(&format!(
                "translation: {}: layout not understood, left in English",
                mlb::NAME
            ));
            return None;
        };
        let measure = |s: &str| crate::draw::measure(s);
        let (mut out, rep) = build::apply_mlb(&m, tr, &measure);
        if let Some(p) = catalog().page.as_ref() {
            for (_, vals) in out.records.iter_mut() {
                for v in vals.iter_mut() {
                    if let Ok(t) = std::str::from_utf8(v)
                        && !t.is_ascii()
                    {
                        *v = p.encode(t);
                    }
                }
            }
        }
        log(&format!(
            "translation: {}: {} translated, {} re-wrapped",
            mlb::NAME,
            rep.translated,
            rep.rewrapped
        ));
        // Beside the pack's own name: relative to the game folder when the pack's name is.
        let rel = !(pack.contains(':') || pack.starts_with('\\'));
        let dir = if rel {
            PathBuf::from(MLB_CACHE)
        } else {
            grim_runtime::mods_dir()?.join("translation").join(".cache")
        };
        std::fs::create_dir_all(&dir).ok()?;
        let file = dir.join(mlb::NAME);
        std::fs::write(&file, out.to_bytes()).ok()?;
        let s = file.to_str()?;
        s.is_ascii().then(|| s.bytes().chain(Some(0)).collect())
    }

    unsafe extern "thiscall" fn mlb_detour(this: usize, path: *const u8, offset: i32) -> u8 {
        // SAFETY: the original's own arguments; the pack's tables as the game keeps them.
        unsafe {
            let orig: MlbFn = std::mem::transmute(ORIG_MLB.load(Ordering::Relaxed));
            if path.is_null() || offset < 0 || !catalog().entries.contains_key(mlb::NAME) {
                return orig(this, path, offset);
            }
            let Some((size, off)) = entry_of(mlb::NAME) else {
                return orig(this, path, offset);
            };
            if off != offset {
                return orig(this, path, offset);
            }
            let pack = std::ffi::CStr::from_ptr(path.cast()).to_bytes().to_vec();
            let file = MLB_FILE.get_or_init(|| {
                guard::call(crate::MOD.id, || translated_mlb(&pack, offset, size)).flatten()
            });
            match file {
                Some(f) => {
                    let r = orig(this, f.as_ptr(), -1);
                    if r != 0 {
                        return r;
                    }
                    log(&format!(
                        "translation: {}: the translated table didn't load; English",
                        mlb::NAME
                    ));
                    orig(this, path, offset)
                }
                None => orig(this, path, offset),
            }
        }
    }

    // ---- upper and lower case of the code page's letters ----

    /// The C library's `toupper` 0x6312D7 and `tolower` 0x632C2D (cdecl: int → int). The game upper-cases names,
    /// titles and typed words letter by letter with them (GString's upper case 0x4FBD30, picture-font text); in the
    /// C locale they change only a..z. With the language's code page the hooks change its letters too.
    const TOUPPER: u32 = 0x0063_12D7;
    const TOLOWER: u32 = 0x0063_2C2D;
    const CASE_OLD: [u8; 5] = [0x8B, 0xFF, 0x55, 0x8B, 0xEC];
    static ORIG_UPPER: AtomicUsize = AtomicUsize::new(0);
    static ORIG_LOWER: AtomicUsize = AtomicUsize::new(0);

    fn case(c: i32, up: bool) -> Option<i32> {
        let p = page()?;
        // The game passes `(int)(char)c`: bytes 0x80.. arrive negative.
        let b = match c {
            -128..=-1 => (c + 256) as u8,
            128..=255 => c as u8,
            _ => return None,
        };
        let r = p.case(b, up);
        Some(if c < 0 { r as i8 as i32 } else { r as i32 })
    }

    unsafe extern "C" fn upper_detour(c: i32) -> i32 {
        // SAFETY: the original's own argument.
        unsafe {
            match case(c, true) {
                Some(r) => r,
                None => std::mem::transmute::<usize, unsafe extern "C" fn(i32) -> i32>(
                    ORIG_UPPER.load(Ordering::Relaxed),
                )(c),
            }
        }
    }

    unsafe extern "C" fn lower_detour(c: i32) -> i32 {
        // SAFETY: the original's own argument.
        unsafe {
            match case(c, false) {
                Some(r) => r,
                None => std::mem::transmute::<usize, unsafe extern "C" fn(i32) -> i32>(
                    ORIG_LOWER.load(Ordering::Relaxed),
                )(c),
            }
        }
    }

    /// The typed line's filter 0x49BBC0 (stdcall, `ret 8`: source, destination): keeps letters (`isalpha`) and
    /// one space for each run of white space. In the C locale `isalpha` drops every byte from 0x80 up, so a typed
    /// or translated letter outside ASCII would vanish from a topic; the replacement keeps those bytes as letters
    /// (and writes the end mark at the destination, where the original wrote it at the source's end).
    const TOPIC_FILTER: u32 = 0x0049_BBC0;
    const TOPIC_FILTER_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];

    unsafe extern "stdcall" fn topic_filter(src: *const u8, dst: *mut u8) {
        // SAFETY: the caller's C string and its zeroed buffer of the same length plus one.
        unsafe {
            if src.is_null() || dst.is_null() {
                return;
            }
            let s = std::ffi::CStr::from_ptr(src.cast()).to_bytes();
            // A Windows code page's letter at 0xFF (typed under that locale) lives at another byte here.
            let moved = page().and_then(|p| p.moved_ff);
            let mut o = 0;
            let mut space = false;
            for &c in s {
                let c = if c == 0xFF { moved.unwrap_or(c) } else { c };
                if c.is_ascii_alphabetic() || (0x80..0xFF).contains(&c) {
                    *dst.add(o) = c;
                    o += 1;
                    space = false;
                } else if c.is_ascii_whitespace() && !space {
                    *dst.add(o) = c;
                    o += 1;
                    space = true;
                }
            }
            *dst.add(o) = 0;
        }
    }

    /// The topic lookup 0x49BAB0 (stdcall, `ret 4`: upper-case word → topic number, −1 if none); hooked only to
    /// log, with
    /// `GRIM_TRANSLATION_TRACE` set (a check that translated words reach the topic table).
    const TOPIC: u32 = 0x0049_BAB0;
    const TOPIC_OLD: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
    static ORIG_TOPIC: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "stdcall" fn topic_detour(word: *const u8) -> i32 {
        // SAFETY: the original's own argument, a C string.
        unsafe {
            let f: unsafe extern "stdcall" fn(*const u8) -> i32 =
                std::mem::transmute(ORIG_TOPIC.load(Ordering::Relaxed));
            let r = f(word);
            if !word.is_null() {
                let w = std::ffi::CStr::from_ptr(word.cast()).to_bytes();
                log(&format!(
                    "translation: trace topic {:?} -> {r}",
                    String::from_utf8_lossy(w)
                ));
            }
            r
        }
    }

    pub fn install(ctx: &mut ModCtx, dir: PathBuf) -> Result<(), String> {
        // SAFETY: stdcall (source, destination), as the replacement; the original is not called.
        unsafe {
            ctx.hook(
                TOPIC_FILTER,
                &TOPIC_FILTER_OLD,
                topic_filter as *const () as usize,
            )?
        };
        if std::env::var_os("GRIM_TRANSLATION_TRACE").is_some() {
            // SAFETY: stdcall (char*) → int, as the detour.
            let t = unsafe { ctx.hook(TOPIC, &TOPIC_OLD, topic_detour as *const () as usize)? };
            ORIG_TOPIC.store(t, Ordering::Relaxed);
        }
        let _ = DIR.set(dir);
        // The two helpers are only called; their first bytes must be what this build holds.
        crate::expect_bytes(ctx, ALLOC, &ALLOC_OLD)?;
        crate::expect_bytes(ctx, FREE, &FREE_OLD)?;
        VA_ALLOC.store(ctx.va(ALLOC), Ordering::Relaxed);
        VA_FREE.store(ctx.va(FREE), Ordering::Relaxed);
        VA_SLOTS.store(ctx.va(SLOTS), Ordering::Relaxed);
        // SAFETY: cdecl (slot, priority) → buffer, as the detour.
        let t = unsafe { ctx.hook(LOAD, &LOAD_OLD, load_detour as *const () as usize)? };
        ORIG.store(t, Ordering::Relaxed);
        VA_HEADER.store(ctx.va(PACK_HEADER), Ordering::Relaxed);
        // SAFETY: thiscall (table, file name, offset) → bool, as the detour.
        let t = unsafe { ctx.hook(MLB_LOAD, &MLB_LOAD_OLD, mlb_detour as *const () as usize)? };
        ORIG_MLB.store(t, Ordering::Relaxed);
        // SAFETY: cdecl int → int, as the detours.
        unsafe {
            let t = ctx.hook(TOUPPER, &CASE_OLD, upper_detour as *const () as usize)?;
            ORIG_UPPER.store(t, Ordering::Relaxed);
            let t = ctx.hook(TOLOWER, &CASE_OLD, lower_detour as *const () as usize)?;
            ORIG_LOWER.store(t, Ordering::Relaxed);
        }
        ctx.log(&format!(
            "text from {} (read at the first text the game loads)",
            DIR.get().map_or(String::new(), |d| d.display().to_string())
        ));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_names_stay_in_their_folder() {
        assert!(language_dir("../x").is_err());
        assert!(language_dir("a\\b").is_err());
        assert!(language_dir("..").is_err());
        assert!(language_dir(".cache").is_err());
    }
}
