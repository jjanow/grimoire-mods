//! The guide's text pack, embedded in the DLL (build.rs): the pages in the guide's order and the index from an
//! area (the party block's area byte, the number the game looks the area's name up by) to the page and section
//! that describe it. Made by tools/guide/build_guide.py and tools/guide/pack.py from the published guide only.

use std::sync::OnceLock;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/pack.rs"));
}

/// A page of the guide.
#[derive(Debug)]
pub struct Page {
    pub slug: &'static str,
    pub part: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

/// Where an area is described: the page and the heading's anchor ("" = the page's top).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AreaRef {
    pub area: u8,
    pub name: &'static str,
    pub slug: &'static str,
    pub anchor: &'static str,
}

struct Pack {
    pages: Vec<Page>,
    areas: Vec<AreaRef>,
}

fn pack() -> &'static Pack {
    static P: OnceLock<Pack> = OnceLock::new();
    P.get_or_init(|| {
        let mut pages = Vec::new();
        for line in embedded::PAGES_TSV.lines() {
            let f: Vec<&'static str> = line.split('\t').collect();
            if f.len() != 4 {
                continue;
            }
            if let Some(&(_, text)) = embedded::PAGE_TEXT.iter().find(|(s, _)| *s == f[0]) {
                pages.push(Page {
                    slug: f[0],
                    part: f[1],
                    title: f[3],
                    text,
                });
            }
        }
        let areas = embedded::AREAS_TSV
            .lines()
            .filter_map(|line| {
                let f: Vec<&'static str> = line.split('\t').collect();
                Some(AreaRef {
                    area: f.first()?.parse().ok()?,
                    name: f.get(1)?,
                    slug: f.get(2)?,
                    anchor: f.get(3)?,
                })
            })
            .collect();
        Pack { pages, areas }
    })
}

/// Every page, in the guide's order.
pub fn pages() -> &'static [Page] {
    &pack().pages
}

pub fn page(slug: &str) -> Option<&'static Page> {
    pack().pages.iter().find(|p| p.slug == slug)
}

/// The page and section for an area (None: area 0, or an area the guide doesn't describe).
pub fn area(area: u8) -> Option<AreaRef> {
    pack().areas.iter().find(|a| a.area == area).copied()
}

/// By the area's name as the game shows it (case ignored): for a caller that has only the name.
pub fn area_by_name(name: &str) -> Option<AreaRef> {
    let n = name.trim();
    pack()
        .areas
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(n))
        .copied()
}

/// The page the guide opens on when no area applies.
pub const START: &str = "how-to-use";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_is_whole() {
        assert!(pages().len() > 50);
        assert!(page(START).is_some());
        // Every area points at a page of the pack, and its anchor is a heading of that page.
        for a in &pack().areas {
            let p = page(a.slug).unwrap_or_else(|| panic!("area {} -> {}", a.area, a.slug));
            if !a.anchor.is_empty() {
                assert!(
                    p.text.contains(&format!("{{{}}}", a.anchor)),
                    "{}#{}",
                    a.slug,
                    a.anchor
                );
            }
        }
        let b = area(1).unwrap();
        assert_eq!(b.name, "Briarpatch Woods");
        assert!(b.slug.starts_with("regions/"));
        assert_eq!(area_by_name("briarpatch woods"), Some(b));
        assert_eq!(area(0), None);
    }

    #[test]
    /// (The Steam handle is checked by tools/guide/pack.py and the builder; the public tree may not spell it.)
    fn no_names_or_addresses() {
        for p in pages() {
            let low = p.text.to_lowercase();
            for bad in ["jjanow", "github", "http://", "https://"] {
                assert!(!low.contains(bad), "{} holds {bad}", p.slug);
            }
        }
    }
}
