//! `export-text` (2.106): writes the game's text from the player's own
//! `BUNDLE-Z.RSF` into UTF-8 gettext files (`.po`) a translator can edit, the
//! export half of the translation plan (2.79). Nothing of the game's text is
//! shipped: the command reads the installed game.
//!
//! The pack format is in `docs/re/data-pack.md`: a header, a type table, an
//! entry table; the text entries (types `TXT` and `NTX`, flags bit 4) hold
//! strings that are each XORed with one of four keys kept in `Grimoire.exe`.
//!
//! Every string gets the stable id `ENTRY:index` (its index in the entry's
//! string table), as the PO `msgctxt`, so an import can map every line back.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::{install, paths, status, tr};
use grim_text::mlb::{self, Mlb};

pub const PACK: &str = "BUNDLE-Z.RSF";
/// Pointer table of the four XOR keys in the supported build's exe.
const KEY_TABLE: u32 = 0x6B_5620;
const HEADER_LEN: usize = 0xB4;
const TYPE_LEN: usize = 8;
const ENTRY_LEN: usize = 0x1A;
/// Entry flags bit 4: the sectioned text layout.
const FLAG_TEXT: u8 = 0x10;
/// The pack's text types: the `TXT` files and the NPC dialogue files.
const TEXT_TYPES: &[&str] = &["TXT", "NTX"];
/// Marks a folder this command wrote, so a re-run overwrites only its own folder.
pub const MARKER: &str = ".grimoire-text-export";
/// The default output folder below the game folder.
pub const DEFAULT_DIR: &str = "mods/translation/export";

/// The four XOR keys, read from the exe through the pointer table at 0x6B5620.
pub fn exe_keys(exe: &[u8]) -> Result<[Vec<u8>; 4], String> {
    let bad = || "Grimoire.exe: not a PE file of the expected shape".to_string();
    let u16_at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| {
        exe.get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let pe = u32_at(0x3C).ok_or_else(bad)? as usize;
    let nsec = u16_at(pe + 6).ok_or_else(bad)? as usize;
    let opt = u16_at(pe + 20).ok_or_else(bad)? as usize;
    let mut secs = Vec::new();
    for i in 0..nsec {
        let o = pe + 24 + opt + i * 40;
        let vsize = u32_at(o + 8).ok_or_else(bad)?;
        let va = u32_at(o + 12).ok_or_else(bad)?;
        let raw = u32_at(o + 20).ok_or_else(bad)?;
        secs.push((va.wrapping_add(0x40_0000), vsize, raw));
    }
    let off = |v: u32| {
        secs.iter()
            .find(|(va, vs, _)| *va <= v && v < va + vs)
            .map(|(va, _, raw)| (v - va + raw) as usize)
    };
    let mut keys: [Vec<u8>; 4] = Default::default();
    for (i, k) in keys.iter_mut().enumerate() {
        let p = off(KEY_TABLE + 4 * i as u32)
            .and_then(u32_at)
            .and_then(off)
            .ok_or_else(bad)?;
        let end = exe[p..].iter().position(|&b| b == 0).ok_or_else(bad)?;
        if end == 0 || end > 256 {
            return Err(bad());
        }
        *k = exe[p..p + end].to_vec();
    }
    Ok(keys)
}

/// The C string at `va` (preferred base) in the exe file.
pub fn exe_string(exe: &[u8], va: u32) -> Option<Vec<u8>> {
    let u16_at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| {
        exe.get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let pe = u32_at(0x3C)? as usize;
    let nsec = u16_at(pe + 6)? as usize;
    let opt = u16_at(pe + 20)? as usize;
    let off = (0..nsec).find_map(|i| {
        let o = pe + 24 + opt + i * 40;
        let (vs, v, raw) = (
            u32_at(o + 8)?,
            u32_at(o + 12)?.wrapping_add(0x40_0000),
            u32_at(o + 20)?,
        );
        (v <= va && va < v + vs).then(|| (va - v + raw) as usize)
    })?;
    let end = exe.get(off..)?.iter().position(|&b| b == 0)?;
    Some(exe[off..off + end].to_vec())
}

/// The PO file for the exe's labels (`grim_text::exe::UI`, read from the player's exe; ids `EXE:<index>`).
pub fn exe_po(exe: &[u8], build: &str) -> (String, usize) {
    let mut o = format!(
        "# Grimoire's own labels: buttons, headings and screen names built into Grimoire.exe, read from the\n\
         # player's copy by grimoire-mods {}. They are replaced where the game draws them; a label ending in a\n\
         # space or ( is also replaced at the start of a longer string (LEVEL  in LEVEL 3): keep that ending.\n\
         msgid \"\"\nmsgstr \"\"\n",
        env!("CARGO_PKG_VERSION")
    );
    for h in [
        "Project-Id-Version: Grimoire EXE\\n".to_string(),
        "Language: \\n".into(),
        "MIME-Version: 1.0\\n".into(),
        "Content-Type: text/plain; charset=UTF-8\\n".into(),
        "Content-Transfer-Encoding: 8bit\\n".into(),
        "X-Grimoire-Entry: EXE\\n".into(),
        format!("X-Grimoire-Build: {build}\\n"),
        "X-Grimoire-Kind: labels\\n".into(),
    ] {
        o.push_str(&format!("\"{h}\"\n"));
    }
    let mut n = 0;
    for (i, &va) in grim_text::exe::UI.iter().enumerate() {
        let Some(s) = exe_string(exe, va).filter(|s| grim_text::exe::plausible(s)) else {
            continue;
        };
        o.push_str(&format!("\n#. at {va:#X} in Grimoire.exe\n"));
        o.push_str(&format!(
            "msgctxt {}\nmsgid {}\nmsgstr \"\"\n",
            po_quote(&format!("{}:{i}", grim_text::exe::NAME)),
            po_quote(&text(&s))
        ));
        n += 1;
    }
    (o, n)
}

/// One entry of the pack's entry table.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub type_name: String,
    pub flags: u8,
    pub size: u32,
    pub offset: u32,
}

fn name_of(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    b[..end].iter().map(|&c| c as char).collect()
}

/// Parses the header, type table and entry table from the start of the pack.
/// `read(off, len)` returns `len` bytes at `off` (or an error).
pub fn parse_tables(
    mut read: impl FnMut(u64, usize) -> Result<Vec<u8>, String>,
) -> Result<Vec<Entry>, String> {
    let hdr = read(0, HEADER_LEN)?;
    let nt = i16::from_le_bytes([hdr[0xA6], hdr[0xA7]]);
    let ne = i16::from_le_bytes([hdr[0xA8], hdr[0xA9]]);
    if nt <= 0 || ne <= 0 {
        return Err(format!("{PACK}: bad header"));
    }
    let (nt, ne) = (nt as usize, ne as usize);
    let types = read(HEADER_LEN as u64, nt * TYPE_LEN)?;
    let ents = read((HEADER_LEN + nt * TYPE_LEN) as u64, ne * ENTRY_LEN)?;
    // Each type's entries are consecutive, from its first entry to the next type's.
    let firsts: Vec<(String, usize)> = types
        .chunks(TYPE_LEN)
        .map(|t| {
            (
                name_of(&t[..6]),
                i16::from_le_bytes([t[6], t[7]]).max(0) as usize,
            )
        })
        .collect();
    let mut out = Vec::with_capacity(ne);
    for (i, e) in ents.chunks(ENTRY_LEN).enumerate() {
        let type_name = firsts
            .iter()
            .rev()
            .find(|(_, first)| *first <= i)
            .map(|(n, _)| n.clone())
            .unwrap_or_default();
        out.push(Entry {
            name: name_of(&e[..13]),
            type_name,
            flags: e[0xD],
            size: u32::from_le_bytes([e[0xE], e[0xF], e[0x10], e[0x11]]),
            offset: u32::from_le_bytes([e[0x12], e[0x13], e[0x14], e[0x15]]),
        });
    }
    Ok(out)
}

/// A decoded text entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TextEntry {
    /// Word +0: the length of the longest string in the entry (true for all 77).
    pub longest: u16,
    pub strings: Vec<Vec<u8>>,
    /// (first string, count); the first string of a group is its `@NAME`.
    pub groups: Vec<(usize, usize)>,
}

/// Decodes a text entry (flags bit 4): `word ?; dword n at +2; word m at +6`,
/// n × (word length, dword offset), m × (dword first, dword count), then the
/// strings, each XORed on its own with key `length % 4`.
pub fn decode_text(raw: &[u8], keys: &[Vec<u8>; 4]) -> Result<TextEntry, String> {
    let bad = || "text entry: bad layout".to_string();
    if raw.len() < 8 {
        return Err(bad());
    }
    let longest = u16::from_le_bytes([raw[0], raw[1]]);
    let n = i32::from_le_bytes([raw[2], raw[3], raw[4], raw[5]]);
    let m = i16::from_le_bytes([raw[6], raw[7]]);
    if n < 0 || m < 0 {
        return Err(bad());
    }
    let (n, m) = (n as usize, m as usize);
    let base = 8 + n * 6 + m * 8;
    if base > raw.len() {
        return Err(bad());
    }
    let mut strings = Vec::with_capacity(n);
    for j in 0..n {
        let t = &raw[8 + j * 6..8 + j * 6 + 6];
        let len = i16::from_le_bytes([t[0], t[1]]);
        let off = i32::from_le_bytes([t[2], t[3], t[4], t[5]]);
        if len < 0 || off < 0 {
            return Err(bad());
        }
        let (len, off) = (len as usize, off as usize);
        let s = raw.get(base + off..base + off + len).ok_or_else(bad)?;
        let k = &keys[len % 4];
        strings.push(
            s.iter()
                .enumerate()
                .map(|(x, b)| b ^ k[x % k.len()])
                .collect(),
        );
    }
    let mut groups = Vec::with_capacity(m);
    for g in 0..m {
        let o = 8 + n * 6 + g * 8;
        let r = &raw[o..o + 8];
        let first = i32::from_le_bytes([r[0], r[1], r[2], r[3]]);
        let count = i32::from_le_bytes([r[4], r[5], r[6], r[7]]);
        if first < 0 || count < 0 || (first + count) as usize > n {
            return Err(bad());
        }
        groups.push((first as usize, count as usize));
    }
    Ok(TextEntry {
        longest,
        strings,
        groups,
    })
}

/// Reads one entry's raw bytes and decodes it as text.
fn read_text(f: &mut File, e: &Entry, keys: &[Vec<u8>; 4]) -> Result<TextEntry, String> {
    if e.flags & FLAG_TEXT == 0 {
        return Err(format!("{}: not a text entry", e.name));
    }
    let raw = read_at(f, e.offset as u64, e.size as usize)?;
    decode_text(&raw, keys).map_err(|err| format!("{}: {err}", e.name))
}

fn read_at(f: &mut File, off: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0; len];
    f.seek(SeekFrom::Start(off))
        .and_then(|_| f.read_exact(&mut b))
        .map_err(|e| format!("{PACK}: {e}"))?;
    Ok(b)
}

/// The game's bytes as text: Latin-1, so every byte maps to one character
/// (the game's text is all ASCII).
fn text(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

#[cfg(test)]
use grim_text::rules::{is_end_label, is_markup};
pub use grim_text::rules::{is_messages, no_translate};

/// Quotes a string for a PO file.
fn po_quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The PO file for one entry. `build` is the exe's sha256.
pub fn po_file(entry: &str, t: &TextEntry, build: &str) -> String {
    let mut group_of: Vec<Option<(usize, usize)>> = vec![None; t.strings.len()];
    for (gi, &(first, count)) in t.groups.iter().enumerate() {
        for slot in group_of.iter_mut().skip(first).take(count) {
            *slot = Some((gi, first));
        }
    }
    let mut o = String::new();
    o.push_str(&format!(
        "# Grimoire game text: {entry} from {PACK}, exported by grimoire-mods {} from the player's own copy.\n\
         # Translate the msgstr lines; leave msgctxt (the string's id) and msgid (the English) as they are.\n\
         # The game's empty strings are left out (ids skip them). See README.txt in this folder.\n",
        env!("CARGO_PKG_VERSION")
    ));
    let messages = is_messages(entry);
    o.push_str(if messages {
        "# Kind: messages (each group is one message, wrapped by hand; the translation mod wraps it again\n\
         # where a paragraph doesn't fit). An empty msgstr keeps the English, except in a message where some\n\
         # line not marked DO NOT TRANSLATE has a msgstr: there an empty msgstr is left out.\n"
    } else {
        "# Kind: table (each string stands on its own). An empty msgstr keeps the English.\n"
    });
    if entry == "LOGFLAGS.TXT" {
        o.push_str("# [?] Where the game shows these strings is not traced; they read like the script editor's notes.\n");
    }
    o.push_str("msgid \"\"\nmsgstr \"\"\n");
    for h in [
        format!("Project-Id-Version: Grimoire {entry}\\n"),
        "Language: \\n".into(),
        "MIME-Version: 1.0\\n".into(),
        "Content-Type: text/plain; charset=UTF-8\\n".into(),
        "Content-Transfer-Encoding: 8bit\\n".into(),
        format!("X-Grimoire-Entry: {entry}\\n"),
        format!("X-Grimoire-Build: {build}\\n"),
        format!("X-Grimoire-Strings: {}\\n", t.strings.len()),
        format!("X-Grimoire-Longest-Line: {}\\n", t.longest),
        format!(
            "X-Grimoire-Kind: {}\\n",
            if messages { "messages" } else { "table" }
        ),
    ] {
        o.push_str(&format!("\"{h}\"\n"));
    }
    for (i, raw) in t.strings.iter().enumerate() {
        // Nothing to translate, and PO tools take an empty msgid for a header.
        if raw.is_empty() {
            continue;
        }
        let s = text(raw);
        let (group, is_name, note) = match group_of[i] {
            Some((gi, first)) => {
                let name = text(&t.strings[first]);
                let count = t.groups[gi].1;
                let note = if i == first {
                    format!(
                        "{name} (group label, {} lines follow)",
                        count.saturating_sub(1)
                    )
                } else {
                    format!("{name} line {} of {}", i - first, count.saturating_sub(1))
                };
                (Some(name), i == first, note)
            }
            None => (None, false, "no group".to_string()),
        };
        o.push('\n');
        o.push_str(&format!("#. {note}\n"));
        let why = no_translate(entry, group.as_deref(), is_name, &s);
        // Sure ones hold the English already; guesses stay empty, so a wrong guess stays visible.
        let keep = why.filter(|w| !w.starts_with("[?]"));
        if entry == "MASTER.TXT" && group.as_deref() == Some("@PASSWORDS") && !is_name {
            o.push_str(
                "#. Typed answers (comma-separated): yours are accepted as well as the English ones, also typed\n\
                 #. without accents.\n",
            );
        }
        match (why, keep) {
            (Some(w), Some(_)) => o.push_str(&format!("#. DO NOT TRANSLATE: {w}\n")),
            (Some(w), None) => o.push_str(&format!("#. PROBABLY DO NOT TRANSLATE: {w}\n")),
            _ => {}
        }
        o.push_str(&format!("msgctxt {}\n", po_quote(&format!("{entry}:{i}"))));
        o.push_str(&format!("msgid {}\n", po_quote(&s)));
        o.push_str(&format!(
            "msgstr {}\n",
            if keep.is_some() {
                po_quote(&s)
            } else {
                "\"\"".into()
            }
        ));
    }
    o
}

/// What an export wrote.
#[derive(Debug, Default, PartialEq)]
pub struct Summary {
    pub dir: PathBuf,
    pub files: usize,
    /// Strings written (the game's empty strings are left out).
    pub strings: usize,
}

/// Refuses a folder that exists, isn't empty and wasn't written by this command.
pub fn check_out_dir(out: &Path) -> Result<(), String> {
    match std::fs::read_dir(out) {
        Ok(mut rd) => {
            if rd.next().is_some() && !out.join(MARKER).is_file() {
                return Err(tr!("err_text_dir_foreign", out.display()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", out.display())),
    }
}

/// The relative file name an entry is written to.
pub fn file_for(e: &Entry) -> String {
    if e.type_name == "NTX" {
        format!("npc/{}.po", e.name)
    } else {
        format!("{}.po", e.name)
    }
}

/// Exports every text entry of the game in `game` into `out` (default:
/// `<game>/mods/translation/export`). Overwrites only files of its own folder.
pub fn export(game: &Path, out: Option<&Path>) -> Result<Summary, String> {
    let out = out.map_or_else(|| game.join(DEFAULT_DIR), Path::to_path_buf);
    let build = match status::check_build(game)? {
        status::Build::Supported => grim_runtime::build::KNOWN_SHA256.to_string(),
        status::Build::Other(h) => return Err(tr!("err_text_build", &h[..16])),
    };
    let exe = std::fs::read(game.join(paths::GAME_EXE))
        .map_err(|e| format!("{}: {e}", paths::GAME_EXE))?;
    let keys = exe_keys(&exe)?;
    let pack_path = game.join(PACK);
    let mut f = File::open(&pack_path).map_err(|e| format!("{}: {e}", pack_path.display()))?;
    let entries = parse_tables(|off, len| read_at(&mut f, off, len))?;
    let mut items = Vec::new();
    for e in entries
        .into_iter()
        .filter(|e| TEXT_TYPES.contains(&e.type_name.as_str()))
    {
        let t = read_text(&mut f, &e, &keys)?;
        items.push((e, t));
    }
    // The topic table is stored plain (the game reads it straight from the pack).
    let mlb = match parse_tables(|off, len| read_at(&mut f, off, len))?
        .into_iter()
        .find(|e| e.name == mlb::NAME)
    {
        Some(e) => Some(
            Mlb::parse(&read_at(&mut f, e.offset as u64, e.size as usize)?)
                .ok_or_else(|| format!("{}: layout not understood", mlb::NAME))?,
        ),
        None => None,
    };
    let labels = exe_po(&exe, &build);
    write_export(&out, &build, &items, mlb.as_ref(), Some(labels))
}

/// The PO file for the topic table `NPCWORDS.MLB`: each topic's SYNONYMS, VERBOSE and BRIEF (when not empty), ids
/// `NPCWORDS.MLB:<record × fields + field>`; CR LF line breaks as `\n`.
pub fn mlb_po(m: &Mlb, build: &str) -> (String, usize) {
    let mut o = String::new();
    o.push_str(&format!(
        "# Grimoire topics: {} from {PACK}, exported by grimoire-mods {} from the player's own copy.\n\
         # Each topic has the words the player types to ask about it (SYNONYMS, comma-separated: yours are added\n\
         # to the English ones, and also without accents, so both are understood) and what an NPC who knows it\n\
         # says (VERBOSE, BRIEF: messages, lines broken by hand, wrapped again like the other messages).\n",
        mlb::NAME,
        env!("CARGO_PKG_VERSION")
    ));
    o.push_str("msgid \"\"\nmsgstr \"\"\n");
    for h in [
        format!("Project-Id-Version: Grimoire {}\\n", mlb::NAME),
        "Language: \\n".into(),
        "MIME-Version: 1.0\\n".into(),
        "Content-Type: text/plain; charset=UTF-8\\n".into(),
        "Content-Transfer-Encoding: 8bit\\n".into(),
        format!("X-Grimoire-Entry: {}\\n", mlb::NAME),
        format!("X-Grimoire-Build: {build}\\n"),
        "X-Grimoire-Kind: topics\\n".into(),
    ] {
        o.push_str(&format!("\"{h}\"\n"));
    }
    let tag = m.field("TAG");
    let mut n = 0;
    for (r, (_, vals)) in m.records.iter().enumerate() {
        let name = tag.map_or(String::new(), |t| text(&vals[t]));
        for f in mlb::TEXT_FIELDS {
            let Some(fi) = m.field(f) else { continue };
            let v = text(&vals[fi]).replace("\r\n", "\n");
            let v = v.trim_end_matches('\n');
            if v.is_empty() {
                continue;
            }
            o.push_str(&format!("\n#. topic {name}: {f}\n"));
            o.push_str(&format!(
                "msgctxt {}\n",
                po_quote(&format!("{}:{}", mlb::NAME, m.index(r, fi)))
            ));
            o.push_str(&format!("msgid {}\nmsgstr \"\"\n", po_quote(v)));
            n += 1;
        }
    }
    (o, n)
}

/// Checks a translation folder against the player's game, as the translation mod would load it (wrapping by
/// columns here, by the drawn width in the game): per file what it changes, and what looks wrong. Lines to print.
pub fn check(game: &Path, dir: &Path) -> Result<Vec<String>, String> {
    use grim_text::{build, catalog::Catalog, entry, wrap};
    if !dir.is_dir() {
        return Err(format!("{}: no such folder", dir.display()));
    }
    let exe = std::fs::read(game.join(paths::GAME_EXE))
        .map_err(|e| format!("{}: {e}", paths::GAME_EXE))?;
    let keys = exe_keys(&exe)?;
    let pack_path = game.join(PACK);
    let mut f = File::open(&pack_path).map_err(|e| format!("{}: {e}", pack_path.display()))?;
    let entries = parse_tables(|off, len| read_at(&mut f, off, len))?;
    let cat = Catalog::read(dir);
    let mut out = cat.notes.clone();
    out.push(match &cat.page {
        Some(p) => format!(
            "letters outside ASCII: {} (the game gets one byte each, code page {})",
            p.len(),
            p.name
        ),
        None => "letters outside ASCII: more than 127, the game gets UTF-8 (byte-counting screens may cut letters)".into(),
    });
    let few = |name: &str, v: &[usize]| {
        let s: Vec<String> = v.iter().take(10).map(|i| format!("{name}:{i}")).collect();
        format!("{}{}", s.join(" "), if v.len() > 10 { " ..." } else { "" })
    };
    let mut names: Vec<&String> = cat.entries.keys().collect();
    names.sort();
    for name in names {
        let tr = &cat.entries[name];
        let mut line = |rep: &build::Report, total: usize, done: usize| {
            out.push(format!(
                "{name}: {done} of {total} translatable strings translated; {} changed, {} re-wrapped, {} moved",
                rep.translated, rep.rewrapped, rep.moved
            ));
            if !rep.kept_english.is_empty() {
                out.push(format!(
                    "  do-not-translate, English kept: {}",
                    few(name, &rep.kept_english)
                ));
            }
            if !rep.codes_differ.is_empty() {
                out.push(format!(
                    "  [codes] differ from the English: {}",
                    few(name, &rep.codes_differ)
                ));
            }
            if !rep.partial.is_empty() {
                out.push(format!(
                    "  messages translated in part (lines without a msgstr are left out): {}",
                    few(name, &rep.partial)
                ));
            }
            if !rep.unknown.is_empty() {
                out.push(format!(
                    "  ids not in the game: {}",
                    few(name, &rep.unknown)
                ));
            }
        };
        if name == mlb::NAME {
            let e = entries
                .iter()
                .find(|e| e.name == mlb::NAME)
                .ok_or("no topic table")?;
            let m = Mlb::parse(&read_at(&mut f, e.offset as u64, e.size as usize)?)
                .ok_or("topic table: layout not understood")?;
            let (_, rep) = build::apply_mlb(&m, tr, &wrap::columns);
            let total = m
                .records
                .iter()
                .flat_map(|(_, v)| {
                    mlb::TEXT_FIELDS
                        .iter()
                        .filter_map(|f| m.field(f))
                        .map(move |i| &v[i])
                })
                .filter(|v| !v.is_empty())
                .count();
            line(
                &rep,
                total,
                tr.values().filter(|t| !t.trim().is_empty()).count(),
            );
            continue;
        }
        if name == grim_text::exe::NAME {
            let total = grim_text::exe::UI.len();
            let done = tr
                .iter()
                .filter(|(i, t)| **i < total && !t.trim().is_empty())
                .count();
            out.push(format!("{name}: {done} of {total} labels translated"));
            continue;
        }
        let Some(e) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(name)) else {
            out.push(format!("{name}: not a text file of this game"));
            continue;
        };
        let t = read_text(&mut f, e, &keys)?;
        let en = entry::Entry {
            longest: t.longest,
            strings: t.strings.clone(),
            groups: t.groups.clone(),
        };
        let (_, rep) = build::apply(&e.name, &en, tr, &wrap::columns);
        let gof = en.group_of();
        let translatable: Vec<usize> = (0..en.strings.len())
            .filter(|&i| !en.strings[i].is_empty())
            .filter(|&i| {
                let s = text(&en.strings[i]);
                let why = match gof[i] {
                    Some((_, first)) => {
                        no_translate(&e.name, Some(&text(&en.strings[first])), i == first, &s)
                    }
                    None => no_translate(&e.name, None, false, &s),
                };
                why.is_none()
            })
            .collect();
        let done = translatable
            .iter()
            .filter(|i| tr.get(i).is_some_and(|t| !t.trim().is_empty()))
            .count();
        line(&rep, translatable.len(), done);
    }
    Ok(out)
}

/// Writes the decoded entries into `out`: refuses a foreign folder, and a file
/// of an earlier export that holds translations (a re-export would lose them).
pub fn write_export(
    out: &Path,
    build: &str,
    items: &[(Entry, TextEntry)],
    topics: Option<&Mlb>,
    labels: Option<(String, usize)>,
) -> Result<Summary, String> {
    check_out_dir(out)?;
    let mut files = Vec::with_capacity(items.len() + 1);
    let mut counts: Vec<usize> = items
        .iter()
        .map(|(_, t)| t.strings.iter().filter(|s| !s.is_empty()).count())
        .collect();
    for (e, t) in items {
        // The PO quoting handles \n, \r, \t only; the game's text has no control bytes.
        if let Some(i) = t
            .strings
            .iter()
            .position(|s| s.iter().any(|&b| b < 0x20 || b == 0x7F))
        {
            return Err(format!("{}: string {i} holds a control character", e.name));
        }
        let path = out.join(file_for(e));
        let po = po_file(&e.name, t, build);
        // Read as bytes: a file saved in another encoding must not slip past the check.
        if let Ok(old) = std::fs::read(&path)
            && has_translations(&String::from_utf8_lossy(&old), &po)
        {
            return Err(tr!("err_text_translated", path.display()));
        }
        files.push((path, po));
    }
    if let Some(m) = topics {
        let path = out.join(format!("{}.po", mlb::NAME));
        let (po, n) = mlb_po(m, build);
        if let Ok(old) = std::fs::read(&path)
            && has_translations(&String::from_utf8_lossy(&old), &po)
        {
            return Err(tr!("err_text_translated", path.display()));
        }
        files.push((path, po));
        counts.push(n);
    }
    if let Some((po, n)) = labels {
        let path = out.join(format!("{}.po", grim_text::exe::NAME));
        if let Ok(old) = std::fs::read(&path)
            && has_translations(&String::from_utf8_lossy(&old), &po)
        {
            return Err(tr!("err_text_translated", path.display()));
        }
        files.push((path, po));
        counts.push(n);
    }
    std::fs::create_dir_all(out).map_err(|e| tr!("err_write", out.display(), e))?;
    install::write_atomic(
        &out.join(MARKER),
        b"Written by grimoire-mods export-text; the next export overwrites this folder's files.\n",
    )?;
    let mut sum = Summary {
        dir: out.to_path_buf(),
        ..Default::default()
    };
    for ((path, po), n) in files.iter().zip(counts) {
        install::write_atomic(path, po.as_bytes())?;
        sum.files += 1;
        sum.strings += n;
    }
    install::write_atomic(&out.join("README.txt"), readme().as_bytes())?;
    Ok(sum)
}

/// The (msgctxt, msgid, msgstr) triples of a PO text (units with a context).
fn po_pairs(po: &str) -> Vec<(String, String, String)> {
    grim_text::po::parse(po)
        .into_iter()
        .filter_map(|u| Some((u.ctx?, u.id, u.text)))
        .collect()
}

/// Whether `old` (a file of an earlier export, maybe edited) holds a msgstr
/// that the fresh export `new` wouldn't write and that isn't the English
/// itself: someone's translation.
pub fn has_translations(old: &str, new: &str) -> bool {
    let fresh: std::collections::HashMap<String, String> =
        po_pairs(new).into_iter().map(|(c, _, v)| (c, v)).collect();
    po_pairs(old)
        .into_iter()
        .any(|(c, id, v)| !v.is_empty() && v != id && fresh.get(&c) != Some(&v))
}

/// README.txt written into the export folder.
pub fn readme() -> String {
    format!(
        "Grimoire game text, exported by grimoire-mods {ver} (export-text)
====================================================================

What this is
------------
The game's text, read from your own copy of the game (BUNDLE-Z.RSF), as
UTF-8 gettext files (.po), one file per text file of the game:

  MASTER.TXT.po      names and labels: items, spells, monsters, menus, ...
  GAMETEXT.TXT.po    the narrative messages of the maps
  ID.TXT.po, SUPERID.TXT.po   item descriptions (identify, full identify)
  SPELLTXT.TXT.po    spell descriptions
  RACEDESC.TXT.po, RACEENCY.TXT.po   race descriptions
  LOCKHINT.TXT.po    lock riddles
  CREDITS.LST.po, STORY.LST.po, HELP.LST.po, REGO.LST.po   the front-end pages
  LOGFLAGS.TXT.po    [?] reads like the script editor's notes
  npc/NPC000.TXT.po .. npc/NPC063.TXT.po   the NPCs' dialogue
  NPCWORDS.MLB.po    the topics you can ask NPCs about: the words typed
                     for each, and what an NPC who knows it says
  EXE.po             the labels built into Grimoire.exe (buttons, headings)

Translate in a copy: copy the files to a folder of your own outside the
game folder (uninstalling with --purge clears the mods folder). The next
export rewrites this folder, but it stops instead if a file here holds
translations.

Format
------
Every string is one entry:

  #. @00002 line 1 of 3
  msgctxt \"GAMETEXT.TXT:5\"
  msgid \"The bottom of the shallow pool has\"
  msgstr \"\"

- msgctxt is the string's id: the game file and the string's number in it.
  Leave it as it is; it maps your line back to the game.
- msgid is the English. Leave it as it is.
- msgstr is yours. Empty means: keep the English (in message files, see
  \"Line length\" below for the one exception).
- The #. line says which group (message) the string belongs to and where.
  The first string of every group is its label (@00002, @ITEMS, ...).

Any PO editor works (Poedit, Lokalize, Weblate, ...), or a plain text editor
saving UTF-8. Every script is welcome.

Do not translate
----------------
Entries marked \"DO NOT TRANSLATE\" already hold the English in msgstr; leave
them so. They are group labels, layout codes, picture file names and the
console cheat words (@CHEATS).

Typed answers (MASTER.TXT @PASSWORDS, comma-separated): your msgstr adds
answers; the English ones stay accepted. Each of yours is also accepted
typed without its accents (EPEE for ÉPÉE).

Entries marked \"PROBABLY DO NOT TRANSLATE\" with [?] are a best guess
(MASTER.TXT @NPCTRIGS: WHO, WHAT, WHERE, ...; and names that look internal:
@GLOBALS, @SCENES, @SEFX, @LIGHTING, @LOGICFLAGS). Their msgstr is empty
so they stay visible; leave them empty unless you see one in the game.

Topics (NPCWORDS.MLB.po): SYNONYMS are the words a player types to ask
about a topic, comma-separated, lower case. Yours are added to the English
ones (and also understood without accents), so both work; use the words
your dialogue lines offer as topics. VERBOSE and BRIEF are what an NPC who
knows the topic says: messages like the others (see Line length).

Labels (EXE.po): replaced where the game draws them; a label ending in a
space or ( (LEVEL , QTY , QUANTITY () is also replaced at the start of a
longer one (LEVEL 3): keep that ending. A few screens build labels from
pieces the export doesn't hold [?].

Inside strings, keep the codes as they are: [pag] (page break), [new],
[npc], [des], [itm], [sub], [tgt], [num], [val], [act], [tag], [sal], [gpc]
(filled in by the game) and <B>, <BC>, <H>, <HC>, <S>, <C>, <I> (layout of
the front-end pages).

Line length
-----------
The narrative text (GAMETEXT, the NPC files, ID, RACEENCY, ...) is wrapped
by hand: each string is one line of a message box, at most 41 characters
in GAMETEXT and 38-39 in the NPC files. One message is the run of strings
after a group label. The message files (header X-Grimoire-Kind: messages)
are GAMETEXT, ID, SUPERID, RACEDESC, RACEENCY and the npc files; the others
are tables of strings that stand on their own.

The translation mod rebuilds every message you translate: a paragraph whose
lines all fit the box is kept as you wrote it; otherwise its lines are
joined and wrapped again to the box, so you may write a whole paragraph
into its first line and leave the rest empty. An empty msgstr means \"keep
the English\", but once any line of a message that is not marked DO NOT
TRANSLATE has a msgstr, that message's empty lines are left out (and end a
paragraph; check-text and the loader log list such messages). A line marked
fuzzy by your PO editor counts as its English. \\n inside a msgstr starts a new line; [pag] lines stay page
breaks. A message may get more lines than the English: the box shows six a
page and pages on.

Spell descriptions (SPELLTXT.TXT.po) are one string each: the game wraps them
to their box, and \\n starts a new line. Their letters are made as large as the
box allows, so a shorter text is easier to read. The game shows a
hyphen there as a space.

Using a translation
-------------------
1. Put the translated .po files in a folder named for the language in the
   game's mods\\translation folder, e.g. mods\\translation\\Deutsch\\
   (the npc folder may stay a subfolder; any .po file name works).
2. Pick the language: the app's translation mod, Language (or the settings
   file: [translation] language = \"Deutsch\").
3. Start the game. The loader log (mods\\loader.log) lists what was loaded
   and any string ids or [codes] that look wrong; grimoire-mods check-text
   FOLDER shows the same without starting the game.

Letters outside ASCII (accents, Cyrillic, Greek, Chinese ...) are drawn in
a font of Windows or of the Proton prefix (Georgia by default, with
fallbacks for other scripts); settings font, size, bold, own_font. Right-to-
left lines are laid out by Windows; typing letters outside Latin-1 under
Proton is not possible [?].
",
        ver = env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> [Vec<u8>; 4] {
        [
            b"0A".to_vec(),
            b"1B2".to_vec(),
            b"C".to_vec(),
            b"3D4E".to_vec(),
        ]
    }

    /// Builds a text entry in the pack's layout from plain strings and groups.
    fn build_text(strings: &[&str], groups: &[(i32, i32)], k: &[Vec<u8>; 4]) -> Vec<u8> {
        let longest = strings.iter().map(|s| s.len()).max().unwrap_or(0) as u16;
        let mut o = longest.to_le_bytes().to_vec();
        o.extend((strings.len() as i32).to_le_bytes());
        o.extend((groups.len() as i16).to_le_bytes());
        let mut body = Vec::new();
        for s in strings {
            o.extend((s.len() as i16).to_le_bytes());
            o.extend((body.len() as i32).to_le_bytes());
            let key = &k[s.len() % 4];
            body.extend(s.bytes().enumerate().map(|(x, b)| b ^ key[x % key.len()]));
        }
        for (a, c) in groups {
            o.extend(a.to_le_bytes());
            o.extend(c.to_le_bytes());
        }
        o.extend(body);
        o
    }

    #[test]
    fn decodes_strings_and_groups() {
        let k = keys();
        let strs = [
            "*HEAD",
            "@00001",
            "A line,",
            "a second [npc] line",
            "@CHEATS",
            "XYZZY",
            "",
        ];
        let raw = build_text(&strs, &[(1, 3), (4, 3)], &k);
        let t = decode_text(&raw, &k).unwrap();
        assert_eq!(t.longest, 19);
        assert_eq!(t.groups, vec![(1, 3), (4, 3)]);
        let got: Vec<String> = t.strings.iter().map(|s| text(s)).collect();
        assert_eq!(got, strs);
    }

    #[test]
    fn rejects_out_of_range() {
        let k = keys();
        let mut raw = build_text(&["abc"], &[(0, 1)], &k);
        // group count beyond the strings
        let g = 8 + 6;
        raw[g + 4] = 5;
        assert!(decode_text(&raw, &k).is_err());
        let mut raw = build_text(&["abc"], &[], &k);
        raw[8] = 50; // string longer than the data
        assert!(decode_text(&raw, &k).is_err());
        assert!(decode_text(&[0; 5], &k).is_err());
    }

    #[test]
    fn parses_tables() {
        let mut pack = vec![0u8; HEADER_LEN];
        pack[0xA6] = 2;
        pack[0xA8] = 3;
        for (n, first) in [("TXT", 0i16), ("NTX", 2)] {
            let mut t = [0u8; TYPE_LEN];
            t[..n.len()].copy_from_slice(n.as_bytes());
            t[6..8].copy_from_slice(&first.to_le_bytes());
            pack.extend(t);
        }
        for (n, size, off) in [
            ("MASTER.TXT", 10u32, 100u32),
            ("GAMETEXT.TXT", 20, 110),
            ("NPC001.TXT", 5, 130),
        ] {
            let mut e = [0u8; ENTRY_LEN];
            e[..n.len()].copy_from_slice(n.as_bytes());
            e[0xD] = FLAG_TEXT;
            e[0xE..0x12].copy_from_slice(&size.to_le_bytes());
            e[0x12..0x16].copy_from_slice(&off.to_le_bytes());
            pack.extend(e);
        }
        let ents = parse_tables(|o, l| Ok(pack[o as usize..o as usize + l].to_vec())).unwrap();
        assert_eq!(ents.len(), 3);
        assert_eq!(
            (ents[1].name.as_str(), ents[1].type_name.as_str()),
            ("GAMETEXT.TXT", "TXT")
        );
        assert_eq!(
            (ents[2].type_name.as_str(), ents[2].size, ents[2].offset),
            ("NTX", 5, 130)
        );
        assert_eq!(file_for(&ents[2]), "npc/NPC001.TXT.po");
        assert_eq!(file_for(&ents[0]), "MASTER.TXT.po");
    }

    #[test]
    fn keys_from_a_tiny_pe() {
        // One section mapping VA 0x6B5000.. to file offset 0x200.
        let mut exe = vec![0u8; 0x200 + 0x1000];
        let pe = 0x80usize;
        exe[0x3C..0x40].copy_from_slice(&(pe as u32).to_le_bytes());
        exe[pe + 6..pe + 8].copy_from_slice(&1u16.to_le_bytes());
        exe[pe + 20..pe + 22].copy_from_slice(&0u16.to_le_bytes());
        let s = pe + 24;
        exe[s + 8..s + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        exe[s + 12..s + 16].copy_from_slice(&0x2B_5000u32.to_le_bytes());
        exe[s + 20..s + 24].copy_from_slice(&0x200u32.to_le_bytes());
        let file = |va: u32| (va - 0x6B_5000 + 0x200) as usize;
        for (i, k) in ["AB", "CDE", "F", "0123"].iter().enumerate() {
            let at = 0x6B_5800 + 0x10 * i as u32;
            exe[file(KEY_TABLE) + 4 * i..][..4].copy_from_slice(&at.to_le_bytes());
            exe[file(at)..][..k.len()].copy_from_slice(k.as_bytes());
        }
        let k = exe_keys(&exe).unwrap();
        assert_eq!(k[1], b"CDE");
        assert_eq!(k[3], b"0123");
        assert!(exe_keys(&exe[..0x100]).is_err());
    }

    #[test]
    fn po_marks_and_quotes() {
        let k = keys();
        let strs = [
            "*HEAD",
            "@00001",
            "Say \"hi\" \\ there",
            "[pag]",
            "Next page.",
            "@CHEATS",
            "YZZYX",
            "@09999",
            "*ENDTEXT",
            "",
        ];
        let t = decode_text(&build_text(&strs, &[(1, 4), (5, 2), (7, 3)], &k), &k).unwrap();
        let po = po_file("MASTER.TXT", &t, "abc");
        assert!(po.contains("\"Content-Type: text/plain; charset=UTF-8\\n\""));
        assert!(po.contains("\"X-Grimoire-Build: abc\\n\""));
        // header string: no group, kept
        assert!(po.contains("#. no group\n#. DO NOT TRANSLATE: the file's own label\nmsgctxt \"MASTER.TXT:0\"\nmsgid \"*HEAD\"\nmsgstr \"*HEAD\"\n"));
        assert!(po.contains("msgctxt \"MASTER.TXT:1\"\nmsgid \"@00001\"\nmsgstr \"@00001\"\n"));
        // ordinary line: escaped, empty msgstr
        assert!(po.contains(
            "#. @00001 line 1 of 3\nmsgctxt \"MASTER.TXT:2\"\nmsgid \"Say \\\"hi\\\" \\\\ there\"\nmsgstr \"\"\n"
        ));
        assert!(po.contains(
            "DO NOT TRANSLATE: a layout code (page break, spacing)\nmsgctxt \"MASTER.TXT:3\""
        ));
        assert!(po.contains("msgid \"Next page.\"\nmsgstr \"\"\n"));
        assert!(po.contains("#. @CHEATS line 1 of 1\n#. DO NOT TRANSLATE: compared with what"));
        assert!(po.contains("msgid \"YZZYX\"\nmsgstr \"YZZYX\"\n"));
        assert!(po.contains("the file's own label\nmsgctxt \"MASTER.TXT:8\"\nmsgid \"*ENDTEXT\""));
        // the empty string is left out; the header is the only empty msgid
        assert!(!po.contains("MASTER.TXT:9"));
        assert_eq!(po.matches("msgid \"\"").count(), 1);
        assert!(!is_end_label("*ZAP*") && !is_end_label("* KEEP OUT *"));
        // the same group name in another file is ordinary text
        assert_eq!(
            no_translate("GAMETEXT.TXT", Some("@CHEATS"), false, "YZZYX"),
            None
        );
        assert!(
            is_markup("<BC>")
                && is_markup("<S>")
                && !is_markup("<BC>Text")
                && !is_markup("[Global, x]")
        );
    }

    #[test]
    fn guessed_marks_stay_empty() {
        let k = keys();
        let strs = ["@NPCTRIGS", "WHO"];
        let t = decode_text(&build_text(&strs, &[(0, 2)], &k), &k).unwrap();
        let po = po_file("MASTER.TXT", &t, "abc");
        assert!(
            po.contains("X-Grimoire-Kind: table")
                && !is_messages("MASTER.TXT")
                && is_messages("NPC001.TXT")
        );
        assert!(po.contains("#. PROBABLY DO NOT TRANSLATE: [?]"));
        assert!(po.contains("msgid \"WHO\"\nmsgstr \"\"\n"));
    }

    fn entry(name: &str, ty: &str) -> Entry {
        Entry {
            name: name.into(),
            type_name: ty.into(),
            flags: FLAG_TEXT,
            size: 0,
            offset: 0,
        }
    }

    #[test]
    fn export_writes_refuses_and_keeps_translations() {
        let k = keys();
        let mk =
            |strs: &[&str], g: &[(i32, i32)]| decode_text(&build_text(strs, g, &k), &k).unwrap();
        let items = vec![
            (
                entry("GAMETEXT.TXT", "TXT"),
                mk(&["*GAMETEXT", "@00001", "A \"line\"", ""], &[(1, 3)]),
            ),
            (
                entry("NPC001.TXT", "NTX"),
                mk(&["@00001", "Hello."], &[(0, 2)]),
            ),
        ];
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("export");
        let sum = write_export(&out, "abc", &items, None, None).unwrap();
        assert_eq!((sum.files, sum.strings), (2, 5));
        assert!(out.join(MARKER).is_file() && out.join("README.txt").is_file());
        let npc = out.join("npc/NPC001.TXT.po");
        let text = std::fs::read_to_string(&npc).unwrap();
        assert!(text.contains("msgctxt \"NPC001.TXT:1\"\nmsgid \"Hello.\"\nmsgstr \"\"\n"));
        // an untouched (or only reflowed) earlier export is rewritten
        std::fs::write(&npc, text.replace("msgstr \"\"\n", "msgstr \"\"\n\"\"\n")).unwrap();
        write_export(&out, "abc", &items, None, None).unwrap();
        // a translation in place stops the export, the file kept as it was
        let tr = text.replace(
            "msgid \"Hello.\"\nmsgstr \"\"",
            "msgid \"Hello.\"\nmsgstr \"\"\n\"Hallo.\"",
        );
        std::fs::write(&npc, &tr).unwrap();
        assert!(write_export(&out, "abc", &items, None, None).is_err());
        assert_eq!(std::fs::read_to_string(&npc).unwrap(), tr);
        // a pre-filled label is no translation
        let g = std::fs::read_to_string(out.join("GAMETEXT.TXT.po")).unwrap();
        assert!(!has_translations(&g, &g));
        assert!(g.contains("msgid \"A \\\"line\\\"\"\nmsgstr \"\"\n"));
        // a file saved in another encoding (not UTF-8) is still checked
        let mut latin = text
            .replace(
                "msgid \"Hello.\"\nmsgstr \"\"",
                "msgid \"Hello.\"\nmsgstr \"Gr\u{fc}\u{df}\"",
            )
            .into_bytes();
        let at = latin.windows(2).position(|w| w == [0xC3, 0xBC]).unwrap();
        latin.splice(at..at + 2, [0xFC]);
        std::fs::write(&npc, &latin).unwrap();
        assert!(write_export(&out, "abc", &items, None, None).is_err());
        // the English copied into msgstr (an older export's pre-fill) is no translation
        std::fs::write(
            &npc,
            text.replace(
                "msgid \"Hello.\"\nmsgstr \"\"",
                "msgid \"Hello.\"\nmsgstr \"Hello.\"",
            ),
        )
        .unwrap();
        write_export(&out, "abc", &items, None, None).unwrap();
        assert!(text.contains("X-Grimoire-Kind: messages"));
        assert!(
            std::fs::read_to_string(out.join("GAMETEXT.TXT.po"))
                .unwrap()
                .contains("# Kind: messages")
        );
        // control bytes are refused
        let bad = vec![(entry("X.TXT", "TXT"), mk(&["@1", "a\u{1}b"], &[(0, 2)]))];
        assert!(write_export(&d.path().join("other"), "abc", &bad, None, None).is_err());
    }

    #[test]
    fn out_dir_rules() {
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("export");
        assert!(check_out_dir(&out).is_ok()); // missing
        std::fs::create_dir(&out).unwrap();
        assert!(check_out_dir(&out).is_ok()); // empty
        std::fs::write(out.join("mine.txt"), "x").unwrap();
        assert!(check_out_dir(&out).is_err()); // someone else's
        std::fs::write(out.join(MARKER), "x").unwrap();
        assert!(check_out_dir(&out).is_ok()); // ours
    }
}
