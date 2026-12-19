//! The classic right-click entry "Color with Spectrum" for folders, with the colors as a submenu.
//!
//! It is plain per-user registry keys (HKCU), no DLL in Explorer. On Windows 11 it appears under
//! "Show more options"; a top-level entry would need a signed sparse package with an IExplorerCommand handler.
//! Each color runs `Spectrum.exe --set "<folder>" <id>`, which colors the folder and exits without a window.

use crate::{icons, presets};
use std::path::Path;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const VERB: &str = r"Software\Classes\Directory\shell\Spectrum";
const SUBMENU: &str = r"Software\Classes\Directory\ContextMenus\Spectrum";
/// Relative to HKEY_CLASSES_ROOT, which merges HKCU\Software\Classes.
const SUBMENU_REF: &str = r"Directory\ContextMenus\Spectrum";

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("Registry: {e}")
}

pub fn register(exe: &Path) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    unregister();
    let exe_s = exe.display().to_string();

    let (verb, _) = hkcu.create_subkey(VERB).map_err(err)?;
    verb.set_value("MUIVerb", &"Color with Spectrum").map_err(err)?;
    verb.set_value("Icon", &format!("\"{exe_s}\",0")).map_err(err)?;
    verb.set_value("ExtendedSubCommandsKey", &SUBMENU_REF).map_err(err)?;

    let mut n = 0;
    for p in presets::PRESETS {
        n += 1;
        let (item, _) = hkcu.create_subkey(format!(r"{SUBMENU}\shell\{n:02}_{}", p.id)).map_err(err)?;
        item.set_value("MUIVerb", &p.name).map_err(err)?;
        if let Ok(icon) = icons::ensure_icon(p.tint) {
            item.set_value("Icon", &format!("\"{}\"", icon.display())).map_err(err)?;
        }
        let (cmd, _) = item.create_subkey("command").map_err(err)?;
        cmd.set_value("", &format!("\"{exe_s}\" --set \"%1\" {}", p.id)).map_err(err)?;
    }

    n += 1;
    let (custom, _) = hkcu.create_subkey(format!(r"{SUBMENU}\shell\{n:02}_custom")).map_err(err)?;
    custom.set_value("MUIVerb", &"Custom color\u{2026}").map_err(err)?;
    custom.set_value("CommandFlags", &0x20u32).map_err(err)?; // separator above
    let (cmd, _) = custom.create_subkey("command").map_err(err)?;
    cmd.set_value("", &format!("\"{exe_s}\" --pick \"%1\"")).map_err(err)?;

    n += 1;
    let (reset, _) = hkcu.create_subkey(format!(r"{SUBMENU}\shell\{n:02}_reset")).map_err(err)?;
    reset.set_value("MUIVerb", &"Reset to default").map_err(err)?;
    let (cmd, _) = reset.create_subkey("command").map_err(err)?;
    cmd.set_value("", &format!("\"{exe_s}\" --reset \"%1\"")).map_err(err)?;
    Ok(())
}

pub fn unregister() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(VERB);
    let _ = hkcu.delete_subkey_all(SUBMENU);
}
