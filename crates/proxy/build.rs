//! Generates the export stubs for version.dll from `version.exports`.
//!
//! Each export becomes a stub that loads its index into `eax` and jumps to a shared routine, which resolves the
//! system version.dll on first use and jumps to the real function. The export is declared with a `.drectve`
//! `-export:` directive. On i686 the linker looks the name up with the C underscore, so the label is `_Name`.
//! Each export also gets a stand-in (`xor eax, eax; ret N`) used if the system DLL lacks it.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=version.exports");
    let list = fs::read_to_string("version.exports").expect("read version.exports");
    let entries: Vec<(&str, u32)> = list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next().unwrap();
            let bytes: u32 = it
                .next()
                .expect("arg bytes")
                .parse()
                .expect("arg bytes number");
            assert!(
                name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "bad export name {name:?}"
            );
            assert!(
                bytes.is_multiple_of(4),
                "arg bytes of {name} not a multiple of 4"
            );
            (name, bytes)
        })
        .collect();

    let mut asm = String::new();
    let mut rs = String::new();
    writeln!(rs, "pub const COUNT: usize = {};", entries.len()).unwrap();
    writeln!(rs, "pub static NAMES: [&[u8]; COUNT] = [").unwrap();
    for (name, _) in &entries {
        writeln!(rs, "    b\"{name}\\0\",").unwrap();
    }
    writeln!(rs, "];").unwrap();
    for (i, (_, bytes)) in entries.iter().enumerate() {
        writeln!(
            rs,
            "#[unsafe(naked)] extern \"stdcall\" fn missing_{i}() {{ core::arch::naked_asm!(\"xor eax, eax\", \"ret {bytes}\") }}"
        )
        .unwrap();
    }
    writeln!(
        rs,
        "pub static MISSING: [extern \"stdcall\" fn(); COUNT] = ["
    )
    .unwrap();
    for i in 0..entries.len() {
        writeln!(rs, "    missing_{i},").unwrap();
    }
    writeln!(rs, "];").unwrap();

    for (i, (name, _)) in entries.iter().enumerate() {
        // `{{`/`}}` are escapes: this text is a `global_asm!` template.
        write!(
            asm,
            ".section .drectve,\"yn\"\n\
             .ascii \" -export:{name}\"\n\
             .text\n\
             .p2align 4\n\
             .globl _{name}\n\
             _{name}:\n\
             \x20   mov eax, {i}\n\
             \x20   jmp {{common}}\n"
        )
        .unwrap();
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("stubs.s"), asm).unwrap();
    fs::write(out.join("names.rs"), rs).unwrap();
}
