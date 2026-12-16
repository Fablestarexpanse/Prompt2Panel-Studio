//! The data folder and first-run seeding.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Folders copied from the bundled defaults on first run.
pub const SEED_FOLDERS: [&str; 4] = ["snippets", "boards", "profiles", "wildcards"];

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

/// PromptWaffle's data folder, `%APPDATA%\promptwaffle\data\prompt-waffle`, which
/// Prompt2Panel copies from on its first start.
pub fn promptwaffle_data_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("promptwaffle").join("data").join("prompt-waffle"))
}

/// What Prompt2Panel takes from PromptWaffle: the comics and what they use.
/// Boards, wildcards, profiles and the other snippets stay behind.
pub const COPIED_FROM_PROMPTWAFFLE: [&str; 7] =
    ["comics", "style-library", "style-lab", "comfyui", "assistant", "snippets/characters", "app-state.json"];

#[derive(Debug, PartialEq)]
pub enum Copy {
    /// Copied; the parts that were there.
    Done(Vec<&'static str>),
    /// Nothing to do: Prompt2Panel has its data folder, or there is no
    /// PromptWaffle folder.
    NotNeeded,
    /// PromptWaffle is open on its folder: copying now could copy a file
    /// half written.
    OldOpen,
}

/// First start: copy PromptWaffle's comics, characters, styles and settings
/// into Prompt2Panel's data folder `new`. Copied into `data.copying` and
/// renamed in one step, so a start that stops part way leaves no half
/// folder and the next start tries again. The old folder is only read:
/// PromptWaffle keeps working on it, and the two go their own ways after.
pub fn copy_from_promptwaffle(old: &Path, new: &Path) -> io::Result<Copy> {
    if new.exists() || !old.is_dir() {
        return Ok(Copy::NotNeeded);
    }
    let Some(_held) = crate::store::Store::new(old.to_path_buf()).lock()? else {
        return Ok(Copy::OldOpen);
    };
    let copying = new.with_file_name("data.copying");
    if copying.exists() {
        // Our own copy from a start that stopped part way.
        fs::remove_dir_all(&copying)?;
    }
    fs::create_dir_all(&copying)?;
    let mut done = Vec::new();
    for part in COPIED_FROM_PROMPTWAFFLE {
        let (from, to) = (old.join(part), copying.join(part));
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else if from.is_file() {
            fs::copy(&from, &to)?;
        } else {
            continue;
        }
        done.push(part);
    }
    fs::write(copying.join("copied-from.txt"), format!("Copied from {} at {}\n", old.display(), crate::store::now_ms()))?;
    fs::rename(&copying, new)?;
    Ok(Copy::Done(done))
}

/// First run: copy each bundled folder into `data` if it is not there yet.
/// Existing user data is never overwritten. Returns the folders it seeded.
pub fn seed_data_dir(data: &Path, bundled: &Path) -> io::Result<Vec<&'static str>> {
    fs::create_dir_all(data)?;
    let mut seeded = Vec::new();
    for folder in SEED_FOLDERS {
        let dest = data.join(folder);
        if dest.exists() {
            continue;
        }
        let src = bundled.join(folder);
        if src.is_dir() {
            copy_dir(&src, &dest)?;
            seeded.push(folder);
        } else {
            fs::create_dir_all(&dest)?;
        }
    }
    // Read on every start; packaged builds may drop the .gitkeep that holds it.
    fs::create_dir_all(data.join("snippets").join("characters"))?;
    Ok(seeded)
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

/// "Add example library": the bundled snippets, characters, example boards,
/// wildcards and profiles copied into a library that already exists. A file
/// already there is left as it is, so a second run adds nothing. An example
/// board whose id or name the library already uses gets a new id, and
/// " (example)" after its name. Returns (files added, boards among them).
pub fn add_examples(
    data: &Path,
    bundled: &Path,
    taken_ids: &[String],
    taken_names: &[String],
    ms: i64,
) -> io::Result<(usize, usize)> {
    let lower = |s: &str| s.trim().to_lowercase();
    let mut names: Vec<String> = taken_names.iter().map(|n| lower(n)).collect();
    let mut ids: Vec<String> = taken_ids.to_vec();
    let (mut files, mut boards) = (0, 0);
    for folder in ["snippets", "wildcards", "profiles"] {
        let mut dirs = vec![bundled.join(folder)];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for entry in entries {
                let entry = entry?;
                let from = entry.path();
                if entry.file_type()?.is_dir() {
                    dirs.push(from);
                    continue;
                }
                let Ok(rel) = from.strip_prefix(bundled) else { continue };
                let to = data.join(rel);
                if to.exists() || entry.file_name() == ".gitkeep" {
                    continue;
                }
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent)?;
                }
                let board = (folder == "snippets" && from.extension().is_some_and(|e| e == "json"))
                    .then(|| fs::read_to_string(&from).ok())
                    .flatten()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .filter(|v| v.get("cards").is_some_and(|c| c.is_array()));
                match board {
                    Some(mut b) => {
                        let id = b["id"].as_str().unwrap_or("").to_string();
                        if id.is_empty() || ids.contains(&id) {
                            b["id"] = serde_json::json!(format!("board-example-{ms}-{boards}"));
                        }
                        let mut name = b["name"].as_str().unwrap_or("Example").to_string();
                        if names.contains(&lower(&name)) {
                            name += " (example)";
                        }
                        while names.contains(&lower(&name)) {
                            name += " 2";
                        }
                        b["name"] = serde_json::json!(name);
                        ids.push(b["id"].as_str().unwrap_or("").to_string());
                        names.push(lower(&name));
                        fs::write(&to, serde_json::to_string_pretty(&b)?)?;
                        boards += 1;
                    }
                    None => {
                        fs::copy(&from, &to)?;
                    }
                }
                files += 1;
            }
        }
    }
    Ok((files, boards))
}
