//! Command line, used by the right-click menu and the uninstaller. These run without a window and exit.
//!
//!   Spectrum.exe --set "<folder>" <blue | h,s,l>   color a folder
//!   Spectrum.exe --reset "<folder>"                back to the default color
//!   Spectrum.exe --reset-all                       every folder Spectrum colored (the uninstaller asks first)
//!   Spectrum.exe --pick "<folder>"                 open the app with this folder selected (not headless)

use crate::{folder, paths, presets};

/// `Some(exit code)` if the arguments were a headless command that has now run.
pub fn try_run(args: &[String]) -> Option<i32> {
    let result = match args.first().map(String::as_str)? {
        "--set" => {
            let (Some(path), Some(spec)) = (args.get(1), args.get(2)) else { return Some(2) };
            match presets::parse_tint(spec) {
                Some(tint) => folder::apply(path, tint).map(|_| ()),
                None => Err(format!("Unknown color: {spec}")),
            }
        }
        "--reset" => match args.get(1) {
            Some(path) => folder::reset(path),
            None => return Some(2),
        },
        "--reset-all" => folder::reset_all(true),
        _ => return None,
    };
    Some(match result {
        Ok(()) => 0,
        Err(e) => {
            paths::log(&format!("{}: {e}", args.join(" ")));
            1
        }
    })
}

/// The folder of a `--pick` argument, if there is one.
pub fn pick_arg(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--pick")?;
    args.get(i + 1).cloned()
}
