// No console window in release builds: the context-menu verbs (`Spectrum.exe --set ...`) run headless.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    spectrum_lib::run()
}
