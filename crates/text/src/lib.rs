//! The game's text entries and their translations (items 2.106 export, 2.79 import).
//!
//! Shared by the translation mod (inside the game: it builds a translated entry when the game loads one) and the
//! manager (export, and the check of a translation folder), so both read `.po` files and apply the same rules.
//!
//! - [`entry`]: the decoded layout of a text entry of `BUNDLE-Z.RSF` (docs/re/data-pack.md).
//! - [`catalog`]: a language folder's `.po` files read into strings by entry and index.
//! - [`po`]: reading gettext files (the subset `export-text` writes, plus what PO editors add).
//! - [`rules`]: which strings are labels, layout codes or compared with typed input.
//! - [`wrap`]: display columns and greedy line wrapping (spaces; CJK breaks between characters).
//! - [`build`]: an entry with a translation applied: tables by index, messages joined and re-wrapped.
//! - [`exe`]: the labels built into the exe (by address), replaced where they are drawn.
//! - [`mlb`]: the topic table `NPCWORDS.MLB` (typed topic words, what NPCs say about them).
//! - [`codepage`]: a language's own single-byte code page (one byte a letter, where its letters fit).

pub mod build;
pub mod catalog;
pub mod codepage;
pub mod entry;
pub mod exe;
pub mod mlb;
pub mod po;
pub mod rules;
pub mod winpages;
pub mod wrap;
