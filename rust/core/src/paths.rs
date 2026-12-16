//! The data folder and first-run seeding.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where characters live, and the starter characters
/// seeded on first run.
pub const CHARACTERS: &str = "snippets/characters";

/// `%APPDATA%\prompt2panel` on Windows, `~/Library/Application Support/prompt2panel`
/// on macOS, `~/.config/prompt2panel` on Linux. `user_data_dir` overrides it
/// (`--user-data-dir`).
pub fn user_data_dir(user_data_dir: Option<&Path>) -> io::Result<PathBuf> {
    match user_data_dir {
        Some(dir) => Ok(dir.to_path_buf()),
        None => dirs::config_dir()
            .map(|d| d.join("prompt2panel"))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no config directory")),
    }
}

/// `<userData>/data`: comics, characters, styles, ComfyUI and Assistant
/// settings.
pub fn data_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("data")
}

/// First run: copy the bundled starter characters into `data` if it has no
/// characters folder yet. Existing user data is never overwritten. Returns
/// what it seeded.
pub fn seed_data_dir(data: &Path, bundled: &Path) -> io::Result<Vec<&'static str>> {
    let dest = data.join(CHARACTERS);
    if dest.exists() {
        return Ok(Vec::new());
    }
    let src = bundled.join(CHARACTERS);
    if src.is_dir() {
        copy_dir(&src, &dest)?;
        return Ok(vec![CHARACTERS]);
    }
    fs::create_dir_all(&dest)?;
    Ok(Vec::new())
}

pub(crate) fn copy_dir(src: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
