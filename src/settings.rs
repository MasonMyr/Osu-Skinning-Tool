//! Small choices remembered between runs, one file each in `%APPDATA%/osu-skin-editor`.
use std::path::PathBuf;

fn file(name: &str) -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join(env!("CARGO_PKG_NAME")).join(name))
}

pub fn load(name: &str) -> Option<String> {
    std::fs::read_to_string(file(name)?).ok()
}

/// Failing to remember is harmless: the next run uses the default or asks again.
pub fn save(name: &str, value: &str) {
    if let Some(f) = file(name) {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, value);
    }
}
