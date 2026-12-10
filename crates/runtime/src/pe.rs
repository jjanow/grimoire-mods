//! Reading a PE32 image laid out as in memory (each section at its RVA): headers, imports and base relocations.
//! Pure byte-slice code, tested on any host.

/// Preferred image base of `Grimoire.exe`; addresses in docs and mods are given at this base.
pub const PREFERRED_BASE: u32 = 0x40_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Headers {
    pub timestamp: u32,
    pub image_base: u32,
    pub size_of_image: u32,
    /// Data directories: (RVA, size).
    pub dirs: Vec<(u32, u32)>,
}

const DIR_IMPORT: usize = 1;
const DIR_BASERELOC: usize = 5;

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

pub(crate) fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn cstr_at(b: &[u8], o: usize) -> Option<&[u8]> {
    let s = b.get(o..)?;
    Some(&s[..s.iter().position(|&c| c == 0)?])
}

/// Parses the DOS, file and optional headers (PE32 only: magic 0x10B).
pub fn parse(img: &[u8]) -> Result<Headers, &'static str> {
    if img.get(..2) != Some(b"MZ") {
        return Err("no MZ header");
    }
    let pe = u32_at(img, 0x3C).ok_or("truncated DOS header")? as usize;
    if img.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("no PE signature");
    }
    let fh = pe + 4;
    let timestamp = u32_at(img, fh + 4).ok_or("truncated file header")?;
    let opt = fh + 20;
    if u16_at(img, opt) != Some(0x10B) {
        return Err("not a PE32 image");
    }
    let image_base = u32_at(img, opt + 28).ok_or("truncated optional header")?;
    let size_of_image = u32_at(img, opt + 56).ok_or("truncated optional header")?;
    let n = u32_at(img, opt + 92)
        .ok_or("truncated optional header")?
        .min(16) as usize;
    let mut dirs = Vec::with_capacity(n);
    for i in 0..n {
        let o = opt + 96 + i * 8;
        dirs.push((
            u32_at(img, o).ok_or("truncated data directories")?,
            u32_at(img, o + 4).ok_or("truncated")?,
        ));
    }
    Ok(Headers {
        timestamp,
        image_base,
        size_of_image,
        dirs,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    /// DLL name as written in the image (case kept).
    pub dll: String,
    /// Function name, or `None` for an import by ordinal.
    pub name: Option<String>,
    /// RVA of the import's slot in the import address table.
    pub slot_rva: u32,
}

/// Every import with its IAT slot. Names come from the lookup table (`OriginalFirstThunk`), which stays intact
/// after the loader binds the IAT.
pub fn imports(img: &[u8], h: &Headers) -> Result<Vec<Import>, &'static str> {
    let Some(&(rva, _)) = h.dirs.get(DIR_IMPORT) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut d = rva as usize;
    loop {
        let lookup = u32_at(img, d).ok_or("truncated import descriptor")?;
        let name = u32_at(img, d + 12).ok_or("truncated import descriptor")?;
        let iat = u32_at(img, d + 16).ok_or("truncated import descriptor")?;
        if name == 0 && iat == 0 {
            break;
        }
        let dll = String::from_utf8_lossy(cstr_at(img, name as usize).ok_or("bad DLL name")?)
            .into_owned();
        if lookup == 0 {
            return Err("import descriptor without a lookup table");
        }
        for i in 0.. {
            let t = u32_at(img, lookup as usize + i * 4).ok_or("truncated lookup table")?;
            if t == 0 {
                break;
            }
            let name = if t & 0x8000_0000 != 0 {
                None
            } else {
                let s = cstr_at(img, t as usize + 2).ok_or("bad import name")?;
                Some(String::from_utf8_lossy(s).into_owned())
            };
            out.push(Import {
                dll: dll.clone(),
                name,
                slot_rva: iat + i as u32 * 4,
            });
        }
        d += 20;
    }
    Ok(out)
}

/// RVA of the IAT slot of `dll!func` (DLL name compared without case).
pub fn find_import(img: &[u8], h: &Headers, dll: &str, func: &str) -> Result<u32, String> {
    imports(img, h)
        .map_err(str::to_owned)?
        .into_iter()
        .find(|i| i.dll.eq_ignore_ascii_case(dll) && i.name.as_deref() == Some(func))
        .map(|i| i.slot_rva)
        .ok_or_else(|| format!("the game does not import {dll}!{func}"))
}

/// RVAs of every 32-bit (HIGHLOW) field the loader adjusts when the image is not at its preferred base. Sorted.
pub fn relocs(img: &[u8], h: &Headers) -> Result<Vec<u32>, &'static str> {
    let Some(&(rva, size)) = h.dirs.get(DIR_BASERELOC) else {
        return Ok(Vec::new());
    };
    let (mut o, end) = (rva as usize, rva as usize + size as usize);
    let mut out = Vec::new();
    while o + 8 <= end {
        let page = u32_at(img, o).ok_or("truncated relocation block")?;
        let len = u32_at(img, o + 4).ok_or("truncated relocation block")? as usize;
        if len < 8 {
            break;
        }
        for e in (o + 8..o + len).step_by(2) {
            let v = u16_at(img, e).ok_or("truncated relocation block")?;
            match v >> 12 {
                0 => {}
                3 => out.push(page + u32::from(v & 0xFFF)),
                _ => return Err("relocation type other than HIGHLOW"),
            }
        }
        o += len;
    }
    out.sort_unstable();
    Ok(out)
}

/// The bytes `expect` (as they read in the file, at the preferred base) will have at `rva` once the loader has
/// moved the image by `delta`: every relocated 32-bit field in the range gets `delta` added. `None` if a relocated
/// field straddles either end of the range (the caller must state whole fields).
pub fn relocated(expect: &[u8], rva: u32, relocs: &[u32], delta: u32) -> Option<Vec<u8>> {
    let mut out = expect.to_vec();
    if delta == 0 {
        return Some(out);
    }
    let end = rva + expect.len() as u32;
    let first = relocs.partition_point(|&r| r + 4 <= rva);
    for &r in relocs[first..].iter().take_while(|&&r| r < end) {
        if r < rva || r + 4 > end {
            return None;
        }
        let o = (r - rva) as usize;
        let v = u32::from_le_bytes(out[o..o + 4].try_into().unwrap()).wrapping_add(delta);
        out[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    Some(out)
}

/// Lays a PE file out as the loader would (headers, then each section's raw data at its RVA). For tests and
/// tools; the runtime reads the mapped image instead.
pub fn map_file(file: &[u8]) -> Result<Vec<u8>, &'static str> {
    let h = parse(file)?;
    let pe = u32_at(file, 0x3C).unwrap() as usize;
    let nsec = u16_at(file, pe + 6).ok_or("truncated")? as usize;
    let opt_size = u16_at(file, pe + 20).ok_or("truncated")? as usize;
    let size_hdr = u32_at(file, pe + 24 + 60).ok_or("truncated")? as usize;
    let mut img = vec![0u8; h.size_of_image as usize];
    let n = size_hdr.min(file.len()).min(img.len());
    img[..n].copy_from_slice(&file[..n]);
    let mut s = pe + 24 + opt_size;
    for _ in 0..nsec {
        let va = u32_at(file, s + 12).ok_or("truncated section")? as usize;
        let raw_size = u32_at(file, s + 16).ok_or("truncated section")? as usize;
        let raw = u32_at(file, s + 20).ok_or("truncated section")? as usize;
        let vsize = u32_at(file, s + 8).ok_or("truncated section")? as usize;
        let n = raw_size
            .min(vsize.max(raw_size))
            .min(file.len().saturating_sub(raw))
            .min(img.len().saturating_sub(va));
        img[va..va + n].copy_from_slice(&file[raw..raw + n]);
        s += 40;
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relocated_adds_delta_to_whole_fields() {
        // mov eax, [0x6C5068] at rva 0x1000; the field at 0x1001 is relocated.
        let e = [0xA1, 0x68, 0x50, 0x6C, 0x00, 0x90];
        let r = [0x1001];
        assert_eq!(
            relocated(&e, 0x1000, &r, 0x10000).unwrap(),
            [0xA1, 0x68, 0x50, 0x6D, 0x00, 0x90]
        );
        assert_eq!(relocated(&e, 0x1000, &r, 0).unwrap(), e);
        // A range that cuts the field in half is refused.
        assert!(relocated(&e[..3], 0x1000, &r, 0x10000).is_none());
        assert!(relocated(&e[2..], 0x1002, &r, 0x10000).is_none());
        // Fields outside the range are ignored.
        assert_eq!(relocated(&[0x90], 0x1005, &r, 0x10000).unwrap(), [0x90]);
    }

    /// The real exe, when this machine has the game (skipped otherwise).
    pub(crate) fn game_file() -> Option<Vec<u8>> {
        let home = std::env::var_os("HOME")?;
        let p = std::path::Path::new(&home)
            .join(".local/share/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar/Grimoire.exe");
        std::fs::read(p).ok()
    }

    #[test]
    fn game_exe_headers_imports_relocs() {
        let Some(f) = game_file() else { return };
        let img = map_file(&f).unwrap();
        let h = parse(&img).unwrap();
        assert_eq!(h.timestamp, crate::build::KNOWN_TIMESTAMP);
        assert_eq!(h.image_base, PREFERRED_BASE);
        assert_eq!(h.size_of_image, crate::build::KNOWN_SIZE_OF_IMAGE);
        let sleep = find_import(&img, &h, "kernel32.dll", "Sleep").unwrap();
        let cci = find_import(&img, &h, "OLE32.dll", "CoCreateInstance").unwrap();
        assert!((0x2C8000..0x2CA000).contains(&sleep), "{sleep:#x}");
        assert!((0x2C8000..0x2CA000).contains(&cci), "{cci:#x}");
        let r = relocs(&img, &h).unwrap();
        assert!(r.len() > 1000, "{}", r.len());
        // The flag the sound update tests (0x6C5068) is reached through relocated absolute addresses.
        assert!(
            r.iter()
                .any(|&a| u32_at(&img, a as usize) == Some(0x6C5068))
        );
    }
}
