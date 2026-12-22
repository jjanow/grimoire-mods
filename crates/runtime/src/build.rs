//! Build guard: mods load only into the one `Grimoire.exe` they were written for (docs/plan/reference.md section 0). The in-memory header
//! (link timestamp, image size) is checked first, then the SHA-256 of the exe file on disk (3 MB, a few ms).

use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

/// `Grimoire.exe` 3.0.0.0-R, Steam build 4388404.
pub const KNOWN_SHA256: &str = "85889efb06fe23671e9abccc746686bea69023e012fbb68746d1019366e516e8";
pub const KNOWN_TIMESTAMP: u32 = 1_573_709_025;
pub const KNOWN_SIZE_OF_IMAGE: u32 = 0x2E_6000;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hex(&h.finalize()));
        }
        h.update(&buf[..n]);
    }
}

/// `Ok(())` for the known build, else why not (for the log).
pub fn check(timestamp: u32, size_of_image: u32, exe: &Path) -> Result<(), String> {
    if timestamp != KNOWN_TIMESTAMP || size_of_image != KNOWN_SIZE_OF_IMAGE {
        return Err(format!(
            "exe header: link timestamp {timestamp}, image size {size_of_image:#x}; expected {KNOWN_TIMESTAMP}, \
             {KNOWN_SIZE_OF_IMAGE:#x}"
        ));
    }
    match sha256_file(exe) {
        Ok(h) if h == KNOWN_SHA256 => Ok(()),
        Ok(_) if rebased_copy(exe) => Ok(()),
        Ok(h) => Err(format!("exe sha256 {h}, expected {KNOWN_SHA256}")),
        Err(e) => Err(format!("can't read {}: {e}", exe.display())),
    }
}

/// The supported exe rebased away from 0x400000 (the rig's stand-in for Windows' address randomisation, which Wine
/// never does): its hash once taken back to 0x400000.
fn rebased_copy(exe: &Path) -> bool {
    let Ok(mut f) = std::fs::read(exe) else {
        return false;
    };
    if crate::pe::parse(&f).map_or(true, |h| h.image_base == crate::pe::PREFERRED_BASE) {
        return false;
    }
    if crate::pe::rebase_file(&mut f, crate::pe::PREFERRED_BASE).is_err() {
        return false;
    }
    hex(&Sha256::digest(&f)) == KNOWN_SHA256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_checks() {
        let dir = std::env::temp_dir().join(format!("grim-build-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("abc");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(
            check(KNOWN_TIMESTAMP, KNOWN_SIZE_OF_IMAGE, &p)
                .unwrap_err()
                .contains("sha256 ba78")
        );
        assert!(
            check(1, KNOWN_SIZE_OF_IMAGE, &p)
                .unwrap_err()
                .contains("timestamp 1")
        );
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn game_exe_passes() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let p = Path::new(&home)
            .join(".local/share/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar/Grimoire.exe");
        if p.exists() {
            check(KNOWN_TIMESTAMP, KNOWN_SIZE_OF_IMAGE, &p).unwrap();
        }
    }

    #[test]
    fn rebased_game_exe_passes() {
        let Some(f) = crate::pe::tests::game_file() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("grim-rebase-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("Grimoire.exe");
        let mut g = f.clone();
        crate::pe::rebase_file(&mut g, 0x0100_0000).unwrap();
        std::fs::write(&p, &g).unwrap();
        let ok = check(KNOWN_TIMESTAMP, KNOWN_SIZE_OF_IMAGE, &p);
        // A rebased exe with one byte changed is refused.
        g[0x1000] ^= 1;
        std::fs::write(&p, &g).unwrap();
        let bad = check(KNOWN_TIMESTAMP, KNOWN_SIZE_OF_IMAGE, &p);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_dir(&dir);
        ok.unwrap();
        assert!(bad.unwrap_err().contains("sha256"));
    }
}
