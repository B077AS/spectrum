//! The named colors shown as swatches in the app and in the right-click menu (one list for both).

use crate::color::Tint;
use serde::Serialize;

#[derive(Serialize, Clone, Copy)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub tint: Tint,
}

const fn p(id: &'static str, name: &'static str, h: u16, s: u8, l: u8) -> Preset {
    Preset { id, name, tint: Tint { h, s, l } }
}

pub const PRESETS: [Preset; 12] = [
    p("red", "Red", 4, 78, 56),
    p("orange", "Orange", 24, 90, 56),
    p("yellow", "Yellow", 44, 92, 56),
    p("green", "Green", 140, 55, 50),
    p("teal", "Teal", 176, 60, 46),
    p("blue", "Blue", 212, 78, 58),
    p("indigo", "Indigo", 245, 70, 62),
    p("purple", "Purple", 275, 60, 58),
    p("pink", "Pink", 330, 72, 62),
    p("brown", "Brown", 25, 38, 38),
    p("gray", "Gray", 220, 6, 55),
    p("black", "Black", 220, 10, 22),
];

pub fn find(id: &str) -> Option<Preset> {
    PRESETS.iter().copied().find(|p| p.id.eq_ignore_ascii_case(id))
}

/// A preset id (`blue`) or `h,s,l` (`212,78,58`).
pub fn parse_tint(spec: &str) -> Option<Tint> {
    if let Some(p) = find(spec) {
        return Some(p.tint);
    }
    let mut it = spec.split(',').map(|v| v.trim().parse::<u16>().ok());
    let (h, s, l) = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() || h > 359 || s > 100 || l > 100 {
        return None;
    }
    Some(Tint { h, s: s as u8, l: l as u8 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ids_and_triples() {
        assert_eq!(parse_tint("Blue").unwrap().h, 212);
        assert_eq!(parse_tint("10, 20, 30"), Some(Tint { h: 10, s: 20, l: 30 }));
        assert_eq!(parse_tint("400,1,1"), None);
        assert_eq!(parse_tint("nope"), None);
    }
}
