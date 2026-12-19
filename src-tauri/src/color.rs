//! Recoloring of Windows' own folder icon.
//!
//! A color is a `Tint`: the hue, saturation and lightness the folder's *front* should end up with.
//! Windows' folder is yellow (about hsl(42, 90%, 56%)); every chromatic pixel is moved from that
//! reference to the tint, so the shading, the highlights and the anti-aliased edges all survive.
//! White, gray and black pixels (the paper, the outline) are left alone.

use serde::{Deserialize, Serialize};

const REF_H: f32 = 42.0;
const REF_S: f32 = 0.90;
const REF_L: f32 = 0.56;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    /// 0..359
    pub h: u16,
    /// 0..100
    pub s: u8,
    /// 0..100
    pub l: u8,
}

impl Tint {
    pub fn clamped(self) -> Tint {
        Tint { h: self.h % 360, s: self.s.min(100), l: self.l.clamp(4, 96) }
    }
}

pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;
    (h, s.clamp(0.0, 1.0), l)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let h = h.rem_euclid(360.0) / 360.0;
    let chan = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (chan(h + 1.0 / 3.0), chan(h), chan(h - 1.0 / 3.0))
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Recolor straight (non-premultiplied) RGBA pixels in place. Alpha is never touched.
pub fn recolor(rgba: &mut [u8], tint: Tint) {
    let tint = tint.clamped();
    let shift = tint.h as f32 - REF_H;
    let s_scale = (tint.s as f32 / 100.0) / REF_S;
    let tl = tint.l as f32 / 100.0;
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let (r, g, b) = (px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
        let (h, s, l) = rgb_to_hsl(r, g, b);
        // Neutral pixels (paper, outline) stay; a soft ramp avoids a hard edge between the two.
        let w = smoothstep(0.06, 0.22, s);
        if w <= 0.0 {
            continue;
        }
        let nh = (h + shift).rem_euclid(360.0);
        let ns = (s * s_scale).clamp(0.0, 1.0);
        let nl = if tl <= REF_L { l * (tl / REF_L) } else { l + (1.0 - l) * ((tl - REF_L) / (1.0 - REF_L)) };
        let (nr, ng, nb) = hsl_to_rgb(nh, ns, nl.clamp(0.0, 1.0));
        let mix = |old: f32, new: f32| ((old + (new - old) * w) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[0] = mix(r, nr);
        px[1] = mix(g, ng);
        px[2] = mix(b, nb);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue_of(px: &[u8]) -> f32 {
        rgb_to_hsl(px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0).0
    }

    #[test]
    fn yellow_moves_to_the_target_hue() {
        let mut px = [250u8, 190, 40, 255];
        recolor(&mut px, Tint { h: 212, s: 78, l: 56 });
        assert!((hue_of(&px) - 212.0).abs() < 8.0, "hue was {}", hue_of(&px));
    }

    #[test]
    fn neutral_pixels_and_alpha_are_untouched() {
        let mut px = [240u8, 240, 240, 255, 10, 10, 10, 128];
        recolor(&mut px, Tint { h: 0, s: 80, l: 50 });
        assert_eq!(px, [240, 240, 240, 255, 10, 10, 10, 128]);
    }

    #[test]
    fn transparent_pixels_stay_transparent() {
        let mut px = [250u8, 190, 40, 0];
        recolor(&mut px, Tint { h: 120, s: 50, l: 50 });
        assert_eq!(px, [250, 190, 40, 0]);
    }

    #[test]
    fn dark_tint_darkens_and_desaturates() {
        let mut px = [250u8, 190, 40, 255];
        recolor(&mut px, Tint { h: 220, s: 10, l: 14 });
        let (_, s, l) = rgb_to_hsl(px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
        assert!(s < 0.25 && l < 0.3, "s={s} l={l}");
    }

    #[test]
    fn hsl_round_trip() {
        let (h, s, l) = rgb_to_hsl(0.2, 0.5, 0.8);
        let (r, g, b) = hsl_to_rgb(h, s, l);
        assert!((r - 0.2).abs() < 1e-4 && (g - 0.5).abs() < 1e-4 && (b - 0.8).abs() < 1e-4);
    }
}
