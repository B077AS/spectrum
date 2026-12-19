//! The list of folders Spectrum colored, kept in `%LOCALAPPDATA%\Spectrum\folders.json`.
//! It is what makes "reset" and a clean uninstall possible, and it remembers what each folder looked like before.

use crate::color::Tint;
use crate::paths;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Record {
    pub path: String,
    pub tint: Tint,
    /// Spectrum created the `desktop.ini`: reset may delete it.
    #[serde(default)]
    pub created_ini: bool,
    /// Spectrum set the folder's read-only flag (Explorer needs it to read `desktop.ini`): reset clears it.
    #[serde(default)]
    pub set_readonly: bool,
    /// The folder's own `IconResource` before Spectrum, restored on reset.
    #[serde(default)]
    pub original_icon: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Store {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub folders: Vec<Record>,
    #[serde(default = "yes")]
    pub menu_enabled: bool,
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}

impl Default for Store {
    fn default() -> Self {
        Store { version: 1, folders: Vec::new(), menu_enabled: true }
    }
}

impl Store {
    pub fn find(&self, path: &str) -> Option<usize> {
        self.folders.iter().position(|r| r.path.eq_ignore_ascii_case(path))
    }

    pub fn tints(&self) -> Vec<Tint> {
        self.folders.iter().map(|r| r.tint).collect()
    }
}

fn file() -> std::path::PathBuf {
    paths::data_dir().join("folders.json")
}

pub fn load() -> Store {
    let Ok(text) = std::fs::read_to_string(file()) else { return Store::default() };
    match serde_json::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            // Keep the unreadable file for inspection instead of silently overwriting it.
            paths::log(&format!("folders.json unreadable ({e}); moved to folders.json.bad"));
            let _ = std::fs::rename(file(), file().with_extension("json.bad"));
            Store::default()
        }
    }
}

pub fn save(store: &Store) -> Result<(), String> {
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    let tmp = file().with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("Cannot save the folder list: {e}"))?;
    std::fs::rename(&tmp, file()).map_err(|e| format!("Cannot save the folder list: {e}"))
}
