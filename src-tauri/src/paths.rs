use std::path::PathBuf;

/// `%LOCALAPPDATA%\Spectrum`: the list of colored folders, the generated icons, the log.
/// It is outside the install folder on purpose, so colors survive updates and re-installs.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Spectrum");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn log(message: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("spectrum.log")) {
        let _ = writeln!(f, "{message}");
    }
}
