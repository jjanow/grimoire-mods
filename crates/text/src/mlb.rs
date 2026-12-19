//! `NPCWORDS.MLB`: the topics NPCs answer to (a table of the data pack the game reads with its own loader
//! 0x544570, not through the text loader). Layout (little-endian, the variant the supported build ships):
//! `MLB`, three version bytes, three shorts, a dword, a short, a string (dword length, bytes), dword field count,
//! dword record count; per field a type byte and its name; per record a dword id and one string per field.
//! Fields: TAG (the topic's internal name), SYNONYMS (the words typed or highlighted for it, comma-separated, lower
//! case), VERBOSE and BRIEF (what an NPC who knows the topic says; lines broken by CR LF, `[pag]` page breaks),
//! DISPATCH, KNOWLINK, KNOWINDEX, CONTEXT, NPCSKNOW (numbers and flags).

/// The pack entry's name.
pub const NAME: &str = "NPCWORDS.MLB";
/// The fields a translation may change.
pub const TEXT_FIELDS: &[&str] = &["SYNONYMS", "VERBOSE", "BRIEF"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mlb {
    /// Everything before the records, kept as it was.
    head: Vec<u8>,
    pub fields: Vec<String>,
    /// (id, one value per field).
    pub records: Vec<(u32, Vec<Vec<u8>>)>,
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn string_at(b: &[u8], o: &mut usize) -> Option<Vec<u8>> {
    let n = u32_at(b, *o)? as usize;
    let s = b.get(*o + 4..*o + 4 + n)?.to_vec();
    *o += 4 + n;
    Some(s)
}

impl Mlb {
    pub fn parse(b: &[u8]) -> Option<Mlb> {
        if b.get(..3)? != b"MLB" {
            return None;
        }
        let mut o = 3 + 3 + 6 + 4 + 2;
        string_at(b, &mut o)?;
        let nf = u32_at(b, o)? as usize;
        let nr = u32_at(b, o + 4)? as usize;
        o += 8;
        if nf > 64 || nr > 100_000 {
            return None;
        }
        let mut fields = Vec::with_capacity(nf);
        for _ in 0..nf {
            o += 1;
            fields.push(String::from_utf8_lossy(&string_at(b, &mut o)?).into_owned());
        }
        let head = b.get(..o)?.to_vec();
        let mut records = Vec::with_capacity(nr);
        for _ in 0..nr {
            let id = u32_at(b, o)?;
            o += 4;
            let mut vals = Vec::with_capacity(nf);
            for _ in 0..nf {
                vals.push(string_at(b, &mut o)?);
            }
            records.push((id, vals));
        }
        (o == b.len()).then_some(Mlb {
            head,
            fields,
            records,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = self.head.clone();
        for (id, vals) in &self.records {
            o.extend(id.to_le_bytes());
            for v in vals {
                o.extend((v.len() as u32).to_le_bytes());
                o.extend_from_slice(v);
            }
        }
        o
    }

    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f == name)
    }

    /// The id a translation uses for record `r`'s field `f` (`NPCWORDS.MLB:<index>`).
    pub fn index(&self, r: usize, f: usize) -> usize {
        r * self.fields.len() + f
    }
}

#[cfg(test)]
pub(crate) fn sample() -> Vec<u8> {
    let s = |o: &mut Vec<u8>, v: &[u8]| {
        o.extend((v.len() as u32).to_le_bytes());
        o.extend_from_slice(v);
    };
    let mut o = b"MLB\x02\x01\x00\x01\x00\x00\x00\x00\x00\x0e\x83\x01\x00\x00\x00".to_vec();
    s(&mut o, b"");
    o.extend(3u32.to_le_bytes());
    o.extend(2u32.to_le_bytes());
    for f in ["TAG", "SYNONYMS", "VERBOSE"] {
        o.push(2);
        s(&mut o, f.as_bytes());
    }
    for (id, vals) in [
        (134u32, ["WHO", "who,whom", ""]),
        (
            272,
            [
                "KRONE",
                "krone,captain krone",
                "Captain Krone is the iron-fisted\r\ncommander of Mantor Garrison.",
            ],
        ),
    ] {
        o.extend(id.to_le_bytes());
        for v in vals {
            s(&mut o, v.as_bytes());
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let b = sample();
        let m = Mlb::parse(&b).unwrap();
        assert_eq!(m.fields, ["TAG", "SYNONYMS", "VERBOSE"]);
        assert_eq!(m.records.len(), 2);
        assert_eq!(m.records[1].1[1], b"krone,captain krone");
        assert_eq!(m.to_bytes(), b);
        assert_eq!(m.index(1, 2), 5);
        assert!(Mlb::parse(&b[..b.len() - 1]).is_none());
    }
}
