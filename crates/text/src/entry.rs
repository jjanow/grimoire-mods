//! A text entry as the game holds it after decoding (0x5651F0): `word longest; dword n; word m`, then n × (short
//! length, int offset), m × (int first, int count), then the strings, each followed by a NUL. All 77 text entries
//! of the supported build are laid out canonically (offsets in order, one NUL after each string, `longest` = the
//! longest length), so [`Entry::to_bytes`] of a parsed entry gives the same bytes back.

/// A decoded text entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    /// Header word +0: the length of the longest string (bytes).
    pub longest: u16,
    pub strings: Vec<Vec<u8>>,
    /// (first string, count) per group; the first string of a group is its label (`@00001`, `@ITEMS`).
    pub groups: Vec<(usize, usize)>,
}

fn rd16(b: &[u8], o: usize) -> Option<i16> {
    Some(i16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn rd32(b: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

impl Entry {
    /// Reads a decoded entry. `None` on a layout that doesn't hold together.
    pub fn parse(b: &[u8]) -> Option<Entry> {
        let longest = u16::from_le_bytes(b.get(0..2)?.try_into().ok()?);
        let n = usize::try_from(rd32(b, 2)?).ok()?;
        let m = usize::try_from(rd16(b, 6)?).ok()?;
        let base = 8usize.checked_add(n.checked_mul(6)?)?.checked_add(m * 8)?;
        if base > b.len() {
            return None;
        }
        let mut strings = Vec::with_capacity(n);
        for j in 0..n {
            let len = usize::try_from(rd16(b, 8 + j * 6)?).ok()?;
            let off = usize::try_from(rd32(b, 8 + j * 6 + 2)?).ok()?;
            let s = b.get(base + off..base + off + len)?;
            strings.push(s.to_vec());
        }
        let mut groups = Vec::with_capacity(m);
        for g in 0..m {
            let o = 8 + n * 6 + g * 8;
            let first = usize::try_from(rd32(b, o)?).ok()?;
            let count = usize::try_from(rd32(b, o + 4)?).ok()?;
            if first.checked_add(count)? > n {
                return None;
            }
            groups.push((first, count));
        }
        Some(Entry {
            longest,
            strings,
            groups,
        })
    }

    /// The decoded layout, canonical (see the module note). `longest` is written as stored; [`Self::fix_longest`]
    /// sets it from the strings. `None` if a string is longer than the layout's 16-bit length allows.
    pub fn to_bytes(&self) -> Option<Vec<u8>> {
        let n = self.strings.len();
        let m = self.groups.len();
        let body: usize = self.strings.iter().map(|s| s.len() + 1).sum();
        let mut o = Vec::with_capacity(8 + n * 6 + m * 8 + body);
        o.extend(self.longest.to_le_bytes());
        o.extend(i32::try_from(n).ok()?.to_le_bytes());
        o.extend(i16::try_from(m).ok()?.to_le_bytes());
        let mut off = 0usize;
        for s in &self.strings {
            o.extend(i16::try_from(s.len()).ok()?.to_le_bytes());
            o.extend(i32::try_from(off).ok()?.to_le_bytes());
            off += s.len() + 1;
        }
        for &(first, count) in &self.groups {
            o.extend(i32::try_from(first).ok()?.to_le_bytes());
            o.extend(i32::try_from(count).ok()?.to_le_bytes());
        }
        for s in &self.strings {
            o.extend_from_slice(s);
            o.push(0);
        }
        Some(o)
    }

    /// Sets `longest` to the longest string's length (at least what it was: the game may size buffers by it).
    pub fn fix_longest(&mut self) {
        let l = self.strings.iter().map(Vec::len).max().unwrap_or(0);
        self.longest = self.longest.max(u16::try_from(l).unwrap_or(u16::MAX));
    }

    /// The group each string belongs to, with that group's first string.
    pub fn group_of(&self) -> Vec<Option<(usize, usize)>> {
        let mut g = vec![None; self.strings.len()];
        for (gi, &(first, count)) in self.groups.iter().enumerate() {
            for slot in g.iter_mut().skip(first).take(count) {
                *slot = Some((gi, first));
            }
        }
        g
    }
}

/// The game's bytes as text: Latin-1, so every byte maps to one character (the game's own text is all ASCII).
pub fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample() -> Entry {
        let s = |x: &str| x.as_bytes().to_vec();
        Entry {
            longest: 13,
            strings: vec![
                s("*GAMETEXT"),
                s("@00001"),
                s("Trespassers"),
                s("Will be Eaten"),
                s("@00002"),
                s("[pag]"),
            ],
            groups: vec![(1, 3), (4, 2)],
        }
    }

    #[test]
    fn round_trip() {
        let e = sample();
        let b = e.to_bytes().unwrap();
        assert_eq!(Entry::parse(&b).unwrap(), e);
        // Canonical: one NUL after each string, offsets in order.
        let base = 8 + 6 * 6 + 2 * 8;
        assert_eq!(&b[base..base + 10], b"*GAMETEXT\0");
        assert_eq!(b.len(), base + 10 + 7 + 12 + 14 + 7 + 6);
    }

    #[test]
    fn rejects_bad_layout() {
        let mut b = sample().to_bytes().unwrap();
        b.truncate(30);
        assert!(Entry::parse(&b).is_none());
        let mut b = sample().to_bytes().unwrap();
        // Group past the end.
        let g = 8 + 6 * 6;
        b[g + 4..g + 8].copy_from_slice(&9i32.to_le_bytes());
        assert!(Entry::parse(&b).is_none());
    }

    #[test]
    fn longest_never_shrinks() {
        let mut e = sample();
        e.longest = 40;
        e.fix_longest();
        assert_eq!(e.longest, 40);
        e.strings[2] = vec![b'x'; 60];
        e.fix_longest();
        assert_eq!(e.longest, 60);
    }
}
