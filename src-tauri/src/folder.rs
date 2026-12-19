//! Coloring and un-coloring a folder: a hidden `desktop.ini` with `IconResource`, the right attributes, and a
//! shell notification so Explorer redraws at once. Everything lives on disk, so nothing has to keep running.

use crate::color::Tint;
use crate::ffi::{self, Lock};
use crate::ini::{self, Encoding};
use crate::store::{self, Record, Store};
use crate::{icons, paths};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
pub struct FolderView {
    pub path: String,
    pub name: String,
    pub tint: Tint,
    pub exists: bool,
}

fn view(r: &Record) -> FolderView {
    let p = Path::new(&r.path);
    FolderView {
        path: r.path.clone(),
        name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| r.path.clone()),
        tint: r.tint,
        exists: p.is_dir(),
    }
}

pub fn list() -> Vec<FolderView> {
    store::load().folders.iter().map(view).collect()
}

/// An existing folder, in its canonical spelling (so the same folder is never listed twice).
fn normalize(input: &str) -> Result<PathBuf, String> {
    let raw = PathBuf::from(input.trim().trim_matches('"'));
    let canon = std::fs::canonicalize(&raw).map_err(|_| format!("Folder not found: {input}"))?;
    if !canon.is_dir() {
        return Err(format!("Not a folder: {input}"));
    }
    let s = canon.to_string_lossy().into_owned();
    let dir = match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => canon,
    };
    if dir.parent().is_none() {
        return Err("Pick a folder, not a whole drive.".into());
    }
    Ok(dir)
}

fn read_ini(path: &Path) -> Option<(String, Encoding)> {
    std::fs::read(path).ok().map(|b| ini::decode(&b))
}

fn write_ini(path: &Path, text: &str, enc: Encoding) -> Result<(), String> {
    // A desktop.ini is Hidden+System, and a read-only one cannot be written: clear that first.
    if path.exists() {
        ffi::set_file_attrs(path, ffi::FILE_ATTRIBUTE_NORMAL);
    }
    std::fs::write(path, ini::encode(text, enc)).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    ffi::set_file_attrs(path, ffi::FILE_ATTRIBUTE_HIDDEN | ffi::FILE_ATTRIBUTE_SYSTEM);
    Ok(())
}

fn refresh_explorer(dir: &Path, ini_path: &Path) {
    ffi::notify(ffi::SHCNE_ATTRIBUTES, dir);
    ffi::notify(ffi::SHCNE_UPDATEITEM, ini_path);
    ffi::notify(ffi::SHCNE_UPDATEITEM, dir);
    if let Some(parent) = dir.parent() {
        ffi::notify(ffi::SHCNE_UPDATEDIR, parent);
    }
}

fn ours(icon_resource: &str) -> bool {
    let dir = icons::icons_dir().to_string_lossy().to_lowercase();
    icon_resource.to_lowercase().contains(&dir)
}

/// `IconResource=,0`: what Windows leaves behind when its own call is asked to clear the icon.
fn is_empty_icon(icon_resource: &str) -> bool {
    icon_resource.trim().trim_end_matches(",0").trim().is_empty()
}

pub fn apply(path: &str, tint: Tint) -> Result<FolderView, String> {
    let _lock = Lock::acquire();
    let dir = normalize(path)?;
    let tint = tint.clamped();
    let icon = icons::ensure_icon(tint)?;
    let ini_path = dir.join("desktop.ini");
    let key = dir.to_string_lossy().into_owned();

    let mut store = store::load();
    let existing = read_ini(&ini_path);
    let (text, mut enc) = existing.clone().unwrap_or((String::new(), Encoding::Utf16Le));
    let attrs = ffi::file_attrs(&dir).unwrap_or(0);

    let mut record = match store.find(&key) {
        Some(i) => store.folders[i].clone(),
        None => Record {
            path: key.clone(),
            tint,
            created_ini: existing.is_none(),
            // A folder that is already System or Read-only (Documents, Downloads...) needs no flag from us.
            set_readonly: attrs & (ffi::FILE_ATTRIBUTE_READONLY | ffi::FILE_ATTRIBUTE_SYSTEM) == 0,
            original_icon: ini::get_icon_resource(&text).filter(|v| !ours(v)),
        },
    };
    record.tint = tint;

    let value = format!("{},0", icon.display());
    // First choice: Windows' own call, which the desktop reflects at once. Check what it wrote (a path with characters
    // outside the ANSI page could be mangled in a new ANSI file); if anything is off, write the file ourselves.
    let wrote_by_windows = ffi::set_folder_icon(&dir, &icon, 0)
        && read_ini(&ini_path).is_some_and(|(t, _)| ini::get_icon_resource(&t).as_deref() == Some(value.as_str()));
    if !wrote_by_windows {
        if !value.is_ascii() && enc != Encoding::Utf16Le {
            enc = Encoding::Utf16Le; // the shell reads a non-BOM file as ANSI
        }
        write_ini(&ini_path, &ini::set_icon_resource(&text, &value), enc)?;
        if record.set_readonly {
            ffi::set_file_attrs(&dir, attrs | ffi::FILE_ATTRIBUTE_READONLY);
        }
        refresh_explorer(&dir, &ini_path);
    }

    match store.find(&key) {
        Some(i) => store.folders[i] = record.clone(),
        None => store.folders.push(record.clone()),
    }
    store::save(&store)?;
    icons::gc(&store.tints(), false);
    Ok(view(&record))
}

pub fn reset(path: &str) -> Result<(), String> {
    let _lock = Lock::acquire();
    let mut store = store::load();
    reset_in(&mut store, path)?;
    store::save(&store)?;
    icons::gc(&store.tints(), false);
    Ok(())
}

pub fn reset_all(purge: bool) -> Result<(), String> {
    let _lock = Lock::acquire();
    let mut store = store::load();
    let paths_: Vec<String> = store.folders.iter().map(|r| r.path.clone()).collect();
    let mut first_error = None;
    for p in paths_ {
        if let Err(e) = reset_in(&mut store, &p) {
            paths::log(&format!("reset {p}: {e}"));
            first_error.get_or_insert(e);
        }
    }
    store::save(&store)?;
    icons::gc(&store.tints(), purge);
    first_error.map_or(Ok(()), Err)
}

fn reset_in(store: &mut Store, path: &str) -> Result<(), String> {
    let key = normalize(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string());
    let Some(i) = store.find(&key).or_else(|| store.find(path)) else { return Ok(()) };
    let record = store.folders[i].clone();
    let dir = PathBuf::from(&record.path);

    if dir.is_dir() {
        let ini_path = dir.join("desktop.ini");
        let mut state = read_ini(&ini_path);
        // Only undo our own edit: if someone pointed the folder somewhere else since, leave that alone.
        let is_ours = state
            .as_ref()
            .is_none_or(|(t, _)| ini::get_icon_resource(t).as_deref().is_none_or(|c| ours(c) || is_empty_icon(c)));
        // Clear the icon with Windows' own call first: the desktop shows the default folder at once. Then tidy the file.
        if is_ours && record.original_icon.is_none() && state.is_some() && ffi::set_folder_icon(&dir, Path::new(""), 0) {
            state = read_ini(&ini_path);
        }
        if let Some((text, enc)) = state {
            if is_ours {
                let new_text = match &record.original_icon {
                    Some(original) => ini::set_icon_resource(&text, original),
                    None => ini::clear_icon_resource(&text),
                };
                if ini::is_blank(&new_text) {
                    ffi::set_file_attrs(&ini_path, ffi::FILE_ATTRIBUTE_NORMAL);
                    std::fs::remove_file(&ini_path).map_err(|e| format!("Cannot remove {}: {e}", ini_path.display()))?;
                } else {
                    write_ini(&ini_path, &new_text, enc)?;
                }
            }
        }
        if record.set_readonly {
            if let Some(a) = ffi::file_attrs(&dir) {
                ffi::set_file_attrs(&dir, a & !ffi::FILE_ATTRIBUTE_READONLY);
            }
        }
        refresh_explorer(&dir, &ini_path);
    }
    store.folders.remove(i);
    Ok(())
}
