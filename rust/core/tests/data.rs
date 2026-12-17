//! The data folder: where it is, and the starter characters seeded on the
//! first run. Nothing here writes outside a temp folder.

use p2p_core::paths::{data_dir, seed_data_dir, user_data_dir, CHARACTERS};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

#[test]
fn seeding_copies_the_starter_characters_once_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(&user_data_dir(Some(dir.path())).unwrap());
    assert_eq!(data, dir.path().join("data"));
    let seeded = seed_data_dir(&data, &repo_root()).unwrap();
    assert_eq!(seeded, [CHARACTERS]);
    let mara = data.join(CHARACTERS).join("Mara_char_1796500001000_starter1.json");
    assert!(mara.is_file());
    // Nothing of the board comes along.
    for gone in ["boards", "wildcards", "profiles", "snippets/Places"] {
        assert!(!data.join(gone).exists(), "{gone} was seeded");
    }
    fs::write(&mara, r#"{"name":"edited by the user"}"#).unwrap();
    assert!(seed_data_dir(&data, &repo_root()).unwrap().is_empty());
    assert_eq!(fs::read_to_string(&mara).unwrap(), r#"{"name":"edited by the user"}"#);
}

#[test]
fn a_library_without_starters_still_gets_its_characters_folder() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    assert!(seed_data_dir(&data, &dir.path().join("nothing-bundled")).unwrap().is_empty());
    assert!(data.join(CHARACTERS).is_dir());
}

#[test]
fn a_damaged_app_state_is_set_aside_and_settings_save_again() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("app-state.json"), r#"{"settings":{"comicPag"#).unwrap();
    assert_eq!(p2p_core::state::load_setting(&data, "x"), "");
    p2p_core::state::save_setting(&data, "x", "kept").unwrap();
    assert_eq!(p2p_core::state::load_setting(&data, "x"), "kept");
    let aside: Vec<_> = fs::read_dir(&data).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("app-state (damaged ")).collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(fs::read_to_string(data.join(&aside[0])).unwrap(), r#"{"settings":{"comicPag"#);
}

#[test]
fn a_moved_library_is_copied_whole_and_used_from_the_next_start() {
    use p2p_core::paths::{data_dir, move_library, use_default_library};
    let user = tempfile::tempdir().unwrap();
    let from = data_dir(user.path());
    std::fs::create_dir_all(from.join("comics/a")).unwrap();
    std::fs::write(from.join("comics/a/page.json"), b"{\"name\":\"Page 1\"}").unwrap();
    std::fs::write(from.join("app-state.json"), b"{}").unwrap();
    std::fs::write(from.join("prompt2panel.lock"), b"1").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let to = elsewhere.path().join("Library");
    // Not an empty folder: refused, nothing changes.
    std::fs::create_dir_all(&to).unwrap();
    std::fs::write(to.join("x.txt"), b"x").unwrap();
    assert!(move_library(user.path(), &from, &to).is_err());
    assert_eq!(data_dir(user.path()), from);
    std::fs::remove_file(to.join("x.txt")).unwrap();
    // Inside the library: refused.
    assert!(move_library(user.path(), &from, &from.join("inner")).is_err());
    assert_eq!(move_library(user.path(), &from, &to).unwrap(), 2);
    assert_eq!(std::fs::read(to.join("comics/a/page.json")).unwrap(), b"{\"name\":\"Page 1\"}");
    assert!(!to.join("prompt2panel.lock").exists(), "the running app's lock stays behind");
    assert!(from.join("comics/a/page.json").exists(), "the old copy is left");
    assert_eq!(data_dir(user.path()), to);
    use_default_library(user.path()).unwrap();
    assert_eq!(data_dir(user.path()), from);
}
