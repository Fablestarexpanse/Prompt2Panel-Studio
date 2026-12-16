//! The data folder and first-run seeding.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Where characters live (as in PromptWaffle), and the starter characters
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

/// PromptWaffle's data folder, `%APPDATA%\promptwaffle\data\prompt-waffle`, which
/// Prompt2Panel copies from on its first start.
pub fn promptwaffle_data_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("promptwaffle").join("data").join("prompt-waffle"))
}

/// What Prompt2Panel takes from PromptWaffle, as (where it is there, where
/// it goes here): the comics and what they use, and the app's settings
/// (PromptWaffle kept them with its boards). Boards, wildcards, profiles and
/// the other snippets stay behind.
pub const COPIED_FROM_PROMPTWAFFLE: [(&str, &str); 7] = [
    ("comics", "comics"),
    ("style-library", "style-library"),
    ("style-lab", "style-lab"),
    ("comfyui", "comfyui"),
    ("assistant", "assistant"),
    (CHARACTERS, CHARACTERS),
    ("boards/app-state.json", "app-state.json"),
];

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
    for (there, here) in COPIED_FROM_PROMPTWAFFLE {
        let (from, to) = (old.join(there), copying.join(here));
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else if from.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&from, &to)?;
        } else {
            continue;
        }
        done.push(here);
    }
    fs::write(copying.join("copied-from.txt"), format!("Copied from {} at {}\n", old.display(), crate::store::now_ms()))?;
    fs::rename(&copying, new)?;
    Ok(Copy::Done(done))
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
