//! A language's translation: every `.po` file of its folder, by entry and string index.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::codepage::CodePage;
use crate::po;

/// The `.po` files of a language folder: its own and those one folder down, sorted.
pub fn po_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let scan = |d: &Path, out: &mut Vec<PathBuf>, sub: &mut Vec<PathBuf>| {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    sub.push(p);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("po")) {
                    out.push(p);
                }
            }
        }
    };
    let mut subs = Vec::new();
    scan(dir, &mut out, &mut subs);
    for s in subs {
        scan(&s, &mut out, &mut Vec::new());
    }
    out.sort();
    out
}

/// Every translated string of a language, by entry (upper-case name) and index.
#[derive(Debug, Default)]
pub struct Catalog {
    pub entries: HashMap<String, HashMap<usize, String>>,
    /// The language's single-byte code page, if its letters fit one (`grim_text::codepage`).
    pub page: Option<CodePage>,
    /// Lines for the log: files read, problems.
    pub notes: Vec<String>,
}

impl Catalog {
    /// Reads every `.po` file of `dir` (and one folder down). Files that aren't UTF-8 are noted and skipped.
    pub fn read(dir: &Path) -> Catalog {
        let mut c = Catalog::default();
        let files = po_files(dir);
        let mut strings = 0;
        for f in &files {
            let text = match std::fs::read(f) {
                Ok(b) => match String::from_utf8(b) {
                    Ok(t) => t,
                    Err(_) => {
                        c.notes.push(format!("{}: not UTF-8, skipped", f.display()));
                        continue;
                    }
                },
                Err(e) => {
                    c.notes.push(format!("{}: {e}", f.display()));
                    continue;
                }
            };
            c.add(&po::parse(&text), &mut strings);
        }
        c.page = CodePage::for_texts(
            c.entries
                .values()
                .flat_map(|m| m.values().map(String::as_str)),
        );
        c.notes.insert(
            0,
            format!(
                "{}: {} .po files, {} strings with a msgstr in {} entries; {}",
                dir.display(),
                files.len(),
                strings,
                c.entries.len(),
                match &c.page {
                    Some(p) => format!(
                        "{} letters outside ASCII, one byte each (code page {})",
                        p.len(),
                        p.name
                    ),
                    None => "more letters outside ASCII than one byte holds: UTF-8".into(),
                }
            ),
        );
        c
    }

    /// Adds the translated units (empty ones are left out; a fuzzy one as its English).
    pub fn add(&mut self, units: &[po::Unit], strings: &mut usize) {
        for u in units {
            // A fuzzy unit (marked for review) reads as the English, so a message keeps that line.
            let text = if u.fuzzy { &u.id } else { &u.text };
            if text.is_empty() {
                continue;
            }
            if let Some((e, i)) = u.key() {
                self.entries
                    .entry(e.to_ascii_uppercase())
                    .or_default()
                    .insert(i, text.clone());
                *strings += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_keys_by_entry() {
        let po = "msgctxt \"GAMETEXT.TXT:2\"\nmsgid \"a\"\nmsgstr \"б\"\n\n\
                  #, fuzzy\nmsgctxt \"GAMETEXT.TXT:3\"\nmsgid \"b\"\nmsgstr \"в\"\n\n\
                  msgctxt \"npc001.txt:4\"\nmsgid \"c\"\nmsgstr \"\"\n\n\
                  msgctxt \"NPC001.TXT:5\"\nmsgid \"d\"\nmsgstr \"г\"\n";
        let mut c = Catalog::default();
        let mut n = 0;
        c.add(&po::parse(po), &mut n);
        assert_eq!(n, 3);
        assert_eq!(c.entries["GAMETEXT.TXT"][&2], "б");
        assert_eq!(c.entries["GAMETEXT.TXT"][&3], "b");
        assert_eq!(c.entries["NPC001.TXT"].len(), 1);
    }
}
