//! The character mod's inventory pages in save files (PLAN 2.94; docs/re/inventory-pages.md).
//!
//! A save (`001.SVG`..`012.SVG` in the game folder) holds the game's container list at file 0x20EE5: a dword
//! count, then 8-byte item records (word id, byte charges, byte quantity, dword flags; flags bits 26..31 the
//! bag kind). The mod keeps its pages there as records with flags bits 28..31 all set (kinds 60..63; bags use
//! 1..15; bits 26 and 27 are the item's own junk and lock marks), which the game saves and loads but never shows.
//! Without the mod those items sit unseen in the save; [`bring_back`] moves them into the party's free slots
//! (file 0x8953 + 8 × slot, 100 slots) as far as there is room, shortens the list, and rewrites the header's
//! byte sum (+0x52, of everything after the 0x4063-byte header) and file length (+0x56).

use std::path::{Path, PathBuf};

const HEADER: usize = 0x4063;
const SUM_AT: usize = 0x52;
const LEN_AT: usize = 0x56;
const SLOTS_AT: usize = HEADER + 0x48F0;
const SLOTS: usize = 100;
const LIST_AT: usize = 0x20EE5;
/// Flags bits 28..31 all set: a page record.
const PAGE_MASK: u32 = 0xF << 28;

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The container list: (count, its records' start), if the file is long enough to hold it.
fn list(b: &[u8]) -> Option<(usize, usize)> {
    let n = u32_at(b, LIST_AT)? as usize;
    let start = LIST_AT + 4;
    (n < 0x10000 && start + 8 * n <= b.len()).then_some((n, start))
}

fn is_page(b: &[u8], at: usize) -> bool {
    u32_at(b, at + 4).is_some_and(|f| f & PAGE_MASK == PAGE_MASK)
}

/// How many page items a save holds (None: not a save this build writes).
pub fn count(b: &[u8]) -> Option<usize> {
    if b.len() < LIST_AT + 4 || u32_at(b, LEN_AT)? as usize != b.len() {
        return None;
    }
    let (n, start) = list(b)?;
    Some((0..n).filter(|i| is_page(b, start + 8 * i)).count())
}

/// Moves page items into the party's empty slots, first page item first. Returns (moved, left on the pages).
pub fn bring_back(b: &mut Vec<u8>) -> Option<(usize, usize)> {
    count(b)?;
    let (n, start) = list(b)?;
    let free: Vec<usize> = (0..SLOTS)
        .filter(|&s| b[SLOTS_AT + 8 * s..SLOTS_AT + 8 * s + 2] == [0, 0])
        .collect();
    let mut free = free.into_iter();
    let mut put: Vec<(usize, [u8; 8])> = Vec::new();
    let mut keep: Vec<u8> = Vec::with_capacity(8 * n);
    let (mut moved, mut left) = (0, 0);
    for i in 0..n {
        let rec = &b[start + 8 * i..start + 8 * i + 8];
        if !is_page(b, start + 8 * i) {
            keep.extend_from_slice(rec);
            continue;
        }
        let mut r: [u8; 8] = rec.try_into().ok()?;
        let flags = u32::from_le_bytes(r[4..8].try_into().ok()?) & !PAGE_MASK;
        r[4..8].copy_from_slice(&flags.to_le_bytes());
        if r[0..2] == [0, 0] {
            continue;
        }
        match free.next() {
            Some(s) => {
                moved += 1;
                put.push((SLOTS_AT + 8 * s, r));
            }
            None => {
                left += 1;
                keep.extend_from_slice(rec);
            }
        }
    }
    for (at, r) in put {
        b[at..at + 8].copy_from_slice(&r);
    }
    let new_n = keep.len() / 8;
    b.splice(start..start + 8 * n, keep);
    b[LIST_AT..LIST_AT + 4].copy_from_slice(&(new_n as u32).to_le_bytes());
    let len = b.len() as u32;
    b[LEN_AT..LEN_AT + 4].copy_from_slice(&len.to_le_bytes());
    let sum = b[HEADER..]
        .iter()
        .fold(0u32, |s, &x| s.wrapping_add(u32::from(x)));
    b[SUM_AT..SUM_AT + 4].copy_from_slice(&sum.to_le_bytes());
    Some((moved, left))
}

/// The game folder's saves that hold page items, with their counts.
pub fn saves_with_pages(game: &Path) -> Vec<(PathBuf, usize)> {
    (1..=12)
        .filter_map(|n| {
            let p = game.join(format!("{n:03}.SVG"));
            let b = std::fs::read(&p).ok()?;
            let c = count(&b)?;
            (c > 0).then_some((p, c))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save-shaped buffer: header, 100 slots (`used` of them filled), the list, a map-change tail.
    fn save(used: usize, list: &[(u16, u32)]) -> Vec<u8> {
        let mut b = vec![0u8; LIST_AT];
        for s in 0..used {
            b[SLOTS_AT + 8 * s] = 7;
            b[SLOTS_AT + 8 * s + 3] = 1;
        }
        b.extend_from_slice(&(list.len() as u32).to_le_bytes());
        for &(id, flags) in list {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&[1, 1]);
            b.extend_from_slice(&flags.to_le_bytes());
        }
        b.extend_from_slice(&[2, 0, 0, 0, 9, 9, 9]);
        let len = b.len() as u32;
        b[LEN_AT..LEN_AT + 4].copy_from_slice(&len.to_le_bytes());
        b
    }

    const PAGE: u32 = 0xF << 28 | 1 << 25;
    const PAGE_MARKED: u32 = 0xF << 28 | 3 << 26 | 1 << 25;
    const BAG10: u32 = 10 << 26;

    #[test]
    fn counts_page_records_only() {
        let b = save(3, &[(5, PAGE), (6, BAG10), (7, PAGE)]);
        assert_eq!(count(&b), Some(2));
        assert_eq!(count(&b[..100]), None);
    }

    #[test]
    fn brings_back_as_far_as_room_allows() {
        let mut b = save(98, &[(5, PAGE), (6, BAG10), (7, PAGE_MARKED), (8, PAGE)]);
        let tail = b[b.len() - 7..].to_vec();
        assert_eq!(bring_back(&mut b), Some((2, 1)));
        assert_eq!(
            &b[SLOTS_AT + 8 * 98..SLOTS_AT + 8 * 98 + 2],
            &5u16.to_le_bytes()
        );
        assert_eq!(u32_at(&b, SLOTS_AT + 8 * 98 + 4), Some(1 << 25));
        assert_eq!(
            &b[SLOTS_AT + 8 * 99..SLOTS_AT + 8 * 99 + 2],
            &7u16.to_le_bytes()
        );
        // The junk and lock marks (bits 26, 27) come back with the item.
        assert_eq!(u32_at(&b, SLOTS_AT + 8 * 99 + 4), Some(3 << 26 | 1 << 25));
        // The bag record and the item that didn't fit stay, in order; the tail is untouched.
        let (n, start) = list(&b).unwrap();
        assert_eq!(n, 2);
        assert_eq!(&b[start..start + 2], &6u16.to_le_bytes());
        assert_eq!(&b[start + 8..start + 10], &8u16.to_le_bytes());
        assert_eq!(b[b.len() - 7..], tail[..]);
        assert_eq!(u32_at(&b, LEN_AT), Some(b.len() as u32));
        let sum = b[HEADER..]
            .iter()
            .fold(0u32, |s, &x| s.wrapping_add(u32::from(x)));
        assert_eq!(u32_at(&b, SUM_AT), Some(sum));
        assert_eq!(count(&b), Some(1));
    }
}
