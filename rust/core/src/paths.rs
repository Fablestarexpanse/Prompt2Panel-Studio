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

/// The file in `<userData>` that names a library moved elsewhere
/// (Settings, Move data folder): one line, the folder's full path.
pub const LIBRARY_LOCATION: &str = "library-location.txt";

/// The library: the folder `<userData>/library-location.txt` names, when it
/// names a folder that is there; else `<userData>/data` (comics,
/// characters, styles, ComfyUI and Assistant settings).
pub fn data_dir(user_data_dir: &Path) -> PathBuf {
    moved_library(user_data_dir).unwrap_or_else(|| user_data_dir.join("data"))
}

/// Where the library was moved to, if it was and that folder is there.
pub fn moved_library(user_data_dir: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(user_data_dir.join(LIBRARY_LOCATION)).ok()?;
    let dir = PathBuf::from(text.trim());
    (dir.is_absolute() && dir.is_dir()).then_some(dir)
}

/// Copy the library at `from` into `to` (missing or empty), check that
/// every file arrived whole, then make `to` the library from the next
/// start. `from` is left as it was. Returns how many files were copied.
/// The lock file of the running app is not copied.
pub fn move_library(user_data_dir: &Path, from: &Path, to: &Path) -> io::Result<usize> {
    if !to.is_absolute() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Pick a folder with a full path."));
    }
    if to.starts_with(from) || from.starts_with(to) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Pick a folder outside the library, not inside it or around it."));
    }
    if to.is_dir() && fs::read_dir(to)?.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "That folder is not empty. Pick an empty folder, or make a new one."));
    }
    let mut files = Vec::new();
    list_files(from, from, &mut files)?;
    files.retain(|rel| !rel.extension().is_some_and(|e| e == "lock"));
    for rel in &files {
        let target = to.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(from.join(rel), &target)?;
    }
    for rel in &files {
        let (a, b) = (fs::metadata(from.join(rel))?.len(), fs::metadata(to.join(rel))?.len());
        if a != b || fs::read(from.join(rel))? != fs::read(to.join(rel))? {
            return Err(io::Error::other(format!("{} did not copy whole; the library was not moved.", rel.display())));
        }
    }
    fs::write(user_data_dir.join(LIBRARY_LOCATION), to.to_string_lossy().as_bytes())?;
    Ok(files.len())
}

/// Go back to `<userData>/data` from the next start. The moved copy stays.
pub fn use_default_library(user_data_dir: &Path) -> io::Result<()> {
    match fs::remove_file(user_data_dir.join(LIBRARY_LOCATION)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn list_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            list_files(root, &entry.path(), out)?;
        } else if let Ok(rel) = entry.path().strip_prefix(root) {
            out.push(rel.to_path_buf());
        }
    }
    Ok(())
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
