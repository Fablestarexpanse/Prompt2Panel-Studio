//! Prompt2Panel's first start: PromptWaffle's comics and what they use are
//! copied once into the new data folder; its own folder is only read.

use pw_core::paths::{copy_from_promptwaffle, Copy};
use pw_core::store::Store;
use std::fs;

fn old_library(root: &std::path::Path) -> std::path::PathBuf {
    let old = root.join("promptwaffle/data/prompt-waffle");
    fs::create_dir_all(old.join("comics/projects/a")).unwrap();
    fs::write(old.join("comics/projects/a/comic.json"), "{}").unwrap();
    fs::create_dir_all(old.join("snippets/characters")).unwrap();
    fs::write(old.join("snippets/characters/Dex.json"), "{}").unwrap();
    fs::write(old.join("snippets/a-board-snippet.txt"), "x").unwrap();
    fs::create_dir_all(old.join("boards")).unwrap();
    fs::write(old.join("boards/boards.json"), "[]").unwrap();
    // PromptWaffle keeps its settings with its boards.
    fs::write(old.join("boards/app-state.json"), r#"{"settings":{"comicPageFormat":"Manga"}}"#).unwrap();
    old
}

#[test]
fn comics_and_characters_are_copied_once_and_boards_stay_behind() {
    let dir = tempfile::tempdir().unwrap();
    let old = old_library(dir.path());
    let new = dir.path().join("prompt2panel/data");
    let copied = copy_from_promptwaffle(&old, &new).unwrap();
    assert_eq!(copied, Copy::Done(vec!["comics", "snippets/characters", "app-state.json"]));
    assert!(new.join("comics/projects/a/comic.json").is_file());
    assert!(new.join("snippets/characters/Dex.json").is_file());
    assert!(new.join("copied-from.txt").is_file());
    assert_eq!(fs::read_to_string(new.join("app-state.json")).unwrap(), r#"{"settings":{"comicPageFormat":"Manga"}}"#);
    assert!(!new.join("boards").exists());
    assert!(!new.join("snippets/a-board-snippet.txt").exists());
    // The old folder is left as it was.
    assert!(old.join("boards/boards.json").is_file());
    assert!(old.join("comics/projects/a/comic.json").is_file());
    // A second start copies nothing, even after the old comic changed.
    fs::write(old.join("comics/projects/a/comic.json"), "{\"changed\":true}").unwrap();
    assert_eq!(copy_from_promptwaffle(&old, &new).unwrap(), Copy::NotNeeded);
    assert_eq!(fs::read_to_string(new.join("comics/projects/a/comic.json")).unwrap(), "{}");
}

#[test]
fn nothing_is_copied_while_promptwaffle_is_open() {
    let dir = tempfile::tempdir().unwrap();
    let old = old_library(dir.path());
    let new = dir.path().join("prompt2panel/data");
    let _open = Store::new(old.clone()).lock().unwrap().expect("lock");
    assert_eq!(copy_from_promptwaffle(&old, &new).unwrap(), Copy::OldOpen);
    assert!(!new.exists());
}

#[test]
fn a_copy_stopped_part_way_is_made_again() {
    let dir = tempfile::tempdir().unwrap();
    let old = old_library(dir.path());
    let new = dir.path().join("prompt2panel/data");
    let half = new.with_file_name("data.copying");
    fs::create_dir_all(half.join("comics")).unwrap();
    fs::write(half.join("comics/half-written.json"), "{").unwrap();
    assert!(matches!(copy_from_promptwaffle(&old, &new).unwrap(), Copy::Done(_)));
    assert!(!half.exists());
    assert!(!new.join("comics/half-written.json").exists());
    assert!(new.join("comics/projects/a/comic.json").is_file());
}

#[test]
fn no_promptwaffle_folder_means_nothing_to_copy() {
    let dir = tempfile::tempdir().unwrap();
    let new = dir.path().join("prompt2panel/data");
    assert_eq!(copy_from_promptwaffle(&dir.path().join("missing"), &new).unwrap(), Copy::NotNeeded);
    assert!(!new.exists());
}
