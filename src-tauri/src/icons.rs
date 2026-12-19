//! Making the colored folder icons: take Windows' own folder, recolor it, pack a multi-size `.ico`.
//!
//! File names carry the color and the engine version, never a counter: Explorer caches an icon by path,
//! so a changed picture must get a new name, and the same color may safely share one file.

use crate::color::{recolor, Tint};
use crate::{ffi, paths, presets};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Bump when the recoloring or the packing changes: old files keep working, new ones get new names.
pub const ENGINE_VERSION: u32 = 1;

const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

pub fn icons_dir() -> PathBuf {
    paths::data_dir().join("icons")
}

pub fn icon_path(t: Tint) -> PathBuf {
    icons_dir().join(format!("c{}-{}-{}-v{}.ico", t.h, t.s, t.l, ENGINE_VERSION))
}

/// The untouched folder at `size`: from Windows, or drawn here if Windows will not give it.
fn base(size: u32) -> Vec<u8> {
    static CACHE: OnceLock<Mutex<HashMap<u32, Vec<u8>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().unwrap().get(&size) {
        return v.clone();
    }
    let px = ffi::system_folder_rgba(size).unwrap_or_else(|| fallback_folder(size));
    cache.lock().unwrap().insert(size, px.clone());
    px
}

pub fn render(t: Tint, size: u32) -> Vec<u8> {
    let mut px = base(size);
    recolor(&mut px, t);
    px
}

pub fn encode_png(rgba: &[u8], size: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// An `.ico` whose frames are PNGs (supported since Windows Vista).
pub fn pack_ico(frames: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * frames.len() as u32;
    for (size, png) in frames {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in frames {
        out.extend_from_slice(png);
    }
    out
}

/// The `.ico` for a color; made once, then reused.
pub fn ensure_icon(t: Tint) -> Result<PathBuf, String> {
    let t = t.clamped();
    let path = icon_path(t);
    if path.is_file() {
        return Ok(path);
    }
    let mut frames = Vec::new();
    for size in SIZES {
        frames.push((size, encode_png(&render(t, size), size)?));
    }
    let ico = pack_ico(&frames);
    std::fs::create_dir_all(icons_dir()).map_err(|e| format!("Cannot create the icons folder: {e}"))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, ico).map_err(|e| format!("Cannot write the icon: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Cannot write the icon: {e}"))?;
    Ok(path)
}

/// A PNG for the app's own preview, so what you see is what Explorer will show.
pub fn preview_png(t: Tint, size: u32) -> Result<Vec<u8>, String> {
    let size = size.clamp(16, 256);
    encode_png(&render(t.clamped(), size), size)
}

/// Deletes icons nothing refers to. The presets stay: the right-click menu shows them.
pub fn gc(in_use: &[Tint], purge_presets: bool) {
    let mut keep: HashSet<PathBuf> = in_use.iter().map(|t| icon_path(t.clamped())).collect();
    if !purge_presets {
        keep.extend(presets::PRESETS.iter().map(|p| icon_path(p.tint)));
    }
    let Ok(entries) = std::fs::read_dir(icons_dir()) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "ico" || x == "tmp") && !keep.contains(&p) {
            let _ = std::fs::remove_file(&p);
        }
    }
    if purge_presets {
        let _ = std::fs::remove_dir(icons_dir());
    }
}

/// The folder drawn here (yellow, like Windows'), used only if the system's cannot be read.
fn fallback_folder(size: u32) -> Vec<u8> {
    fn inside(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return false;
        }
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    }
    let back = [204u8, 152, 8];
    let front = [250u8, 196, 44];
    let scale = size as f32 / 64.0;
    let off_y = (size as f32 - 52.0 * scale) / 2.0;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let (mut cb, mut cf) = (0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) / 4.0) / scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / 4.0 - off_y) / scale;
                    if inside(x, y, 2.0, 16.0, 62.0, 50.0, 4.0) {
                        cf += 1;
                    } else if inside(x, y, 4.0, 4.0, 60.0, 48.0, 4.0) || inside(x, y, 4.0, 2.0, 28.0, 12.0, 3.0) {
                        cb += 1;
                    }
                }
            }
            let total = cb + cf;
            if total == 0 {
                continue;
            }
            let i = ((py * size + px) * 4) as usize;
            for c in 0..3 {
                out[i + c] = ((back[c] as u32 * cb + front[c] as u32 * cf) / total) as u8;
            }
            out[i + 3] = (total * 255 / 16) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_header_is_valid() {
        let ico = pack_ico(&[(16, vec![1, 2, 3]), (256, vec![4, 5])]);
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6], 16); // first width
        assert_eq!(ico[6 + 16], 0); // 256 is stored as 0
        let off = u32::from_le_bytes(ico[6 + 12..6 + 16].try_into().unwrap());
        assert_eq!(off, 6 + 32);
        assert_eq!(&ico[off as usize..off as usize + 3], &[1, 2, 3]);
    }

    #[test]
    fn fallback_is_drawn_and_recolors() {
        let mut px = fallback_folder(48);
        assert!(px.chunks_exact(4).any(|p| p[3] == 255));
        recolor(&mut px, Tint { h: 212, s: 78, l: 58 });
        let png = encode_png(&px, 48).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }
}
