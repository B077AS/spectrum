mod cli;
mod color;
mod ffi;
mod folder;
mod icons;
mod ini;
mod paths;
mod presets;
mod shellmenu;
mod store;

use base64::Engine;
use color::Tint;
use folder::FolderView;
use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// A folder passed with `--pick` that the page has not asked for yet.
struct Pending(Mutex<Option<String>>);

#[tauri::command]
fn list_presets() -> Vec<presets::Preset> {
    presets::PRESETS.to_vec()
}

#[tauri::command(async)] // off the UI thread: checking a folder on a sleeping or network drive can take seconds
fn list_folders() -> Vec<FolderView> {
    folder::list()
}

#[tauri::command]
fn apply_color(path: String, tint: Tint) -> Result<FolderView, String> {
    folder::apply(&path, tint)
}

#[tauri::command]
fn reset_folder(path: String) -> Result<(), String> {
    folder::reset(&path)
}

#[tauri::command]
fn reset_all() -> Result<(), String> {
    folder::reset_all(false)
}

/// The recolored folder as a data URL: exactly what Explorer will draw.
#[tauri::command(async)]
fn preview(tint: Tint, size: u32) -> Result<String, String> {
    let png = icons::preview_png(tint, size)?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

#[derive(serde::Serialize)]
struct AppInfo {
    data_dir: String,
    store_file: String,
    icons_dir: String,
    log_file: String,
    exe: String,
}

/// Where Spectrum keeps things, shown in Settings.
#[tauri::command]
fn app_info() -> AppInfo {
    let data = paths::data_dir();
    AppInfo {
        store_file: data.join("folders.json").display().to_string(),
        icons_dir: icons::icons_dir().display().to_string(),
        log_file: data.join("spectrum.log").display().to_string(),
        exe: std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        data_dir: data.display().to_string(),
    }
}

/// Show a file or folder in Explorer. Only inside Spectrum's own data folder.
#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let data = paths::data_dir();
    let target = std::path::PathBuf::from(&path);
    let inside = target.canonicalize().ok().is_some_and(|t| data.canonicalize().is_ok_and(|d| t.starts_with(d)));
    if !inside {
        return Err("That location is outside Spectrum's data folder.".into());
    }
    let mut cmd = std::process::Command::new("explorer.exe");
    if target.is_file() {
        cmd.raw_arg(format!("/select,\"{}\"", target.display()));
    } else {
        cmd.raw_arg(format!("\"{}\"", target.display()));
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn take_pending_pick(state: tauri::State<Pending>) -> Option<String> {
    state.0.lock().unwrap().take()
}

#[tauri::command]
fn menu_enabled() -> bool {
    store::load().menu_enabled
}

#[tauri::command]
fn set_menu_enabled(enabled: bool) -> Result<(), String> {
    let _lock = ffi::Lock::acquire();
    let mut s = store::load();
    s.menu_enabled = enabled;
    store::save(&s)?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        shellmenu::register(&exe)
    } else {
        shellmenu::unregister();
        Ok(())
    }
}

/// `--disable-features` is wry's own default, repeated because setting any argument replaces it. The sandbox keeps injected DLLs
/// out of WebView2's network process, which otherwise holds back the first page load (see `ffi::refuse_injected_code`).
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --enable-features=NetworkServiceSandbox";

/// The page's own background (`--bg` in style.css) for the current Windows theme. The window is painted with it
/// until the page is ready; otherwise it is a white rectangle for as long as WebView2 takes to start.
fn window_background() -> tauri::window::Color {
    let light = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .map_or(true, |v| v != 0);
    if light {
        tauri::window::Color(0xff, 0xff, 0xff, 0xff)
    } else {
        tauri::window::Color(0x16, 0x16, 0x16, 0xff)
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::try_run(&args) {
        std::process::exit(code);
    }

    if !ffi::refuse_injected_code() {
        paths::log("Windows did not accept the request to refuse injected code");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = cli::pick_arg(&args) {
                let _ = app.emit("pick", path);
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Pending(Mutex::new(cli::pick_arg(&args))))
        .setup(|app| {
            // Created here instead of from the config ("create": false), because the background depends on the theme.
            let config = app.config().app.windows[0].clone();
            tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .background_color(window_background())
                .additional_browser_args(BROWSER_ARGS)
                .build()?;

            // Keep the right-click entry pointing at this exe (it moves when the app is installed elsewhere or updated).
            // Not for development runs, which would register a debug build.
            if !cfg!(debug_assertions) {
                std::thread::spawn(|| {
                    let _lock = ffi::Lock::acquire();
                    if store::load().menu_enabled {
                        match std::env::current_exe() {
                            Ok(exe) => {
                                if let Err(e) = shellmenu::register(&exe) {
                                    paths::log(&format!("right-click menu: {e}"));
                                }
                            }
                            Err(e) => paths::log(&format!("current_exe: {e}")),
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_presets,
            list_folders,
            apply_color,
            reset_folder,
            reset_all,
            preview,
            take_pending_pick,
            app_info,
            reveal,
            menu_enabled,
            set_menu_enabled,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spectrum");
}
