//! Store writes: whole files, the library lock, the hold during a restore.

use p2p_core::store::{iso_time, to_json, Store};
use serde_json::json;
use std::fs;

#[test]
fn iso_time_matches_js_to_iso_string() {
    // Reference values from node: new Date(t).toISOString()
    assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso_time(1766542505248), "2025-12-24T02:15:05.248Z");
    assert_eq!(iso_time(951782400000), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso_time(4102444799999), "2099-12-31T23:59:59.999Z");
}

#[test]
fn json_text_matches_js_stringify_2_spaces() {
    let v = json!({"id": "page_1", "text": "a \"q\" ü\n", "tags": ["x", ""], "n": 1.5, "e": {}, "l": []});
    // Reference: node JSON.stringify(v, null, 2)
    let js = "{\n  \"id\": \"page_1\",\n  \"text\": \"a \\\"q\\\" ü\\n\",\n  \"tags\": [\n    \"x\",\n    \"\"\n  ],\n  \"n\": 1.5,\n  \"e\": {},\n  \"l\": []\n}";
    assert_eq!(to_json(&v), js);
}

#[test]
fn a_second_copy_cannot_lock_the_same_library() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    let first = Store::new(&data).lock().unwrap();
    assert!(first.is_some(), "the first copy gets the lock");
    assert!(Store::new(&data).lock().unwrap().is_none(), "a second copy is refused");
    // Another library is not affected.
    assert!(Store::new(d.path().join("other")).lock().unwrap().is_some());
    drop(first);
    assert!(Store::new(&data).lock().unwrap().is_some(), "free again once the first copy ends");
}

#[test]
fn write_file_replaces_whole_and_leaves_no_temp_file() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("deep/images/a.png");
    Store::write_file(&path, b"first").unwrap();
    Store::write_file(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    assert!(!d.path().join("deep/images/a.png.tmp").exists());
}

#[test]
fn a_held_data_folder_refuses_writes_except_the_restore_s_own() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("data"));
    let file = store.data.join("comics").join("comic.json");
    p2p_core::store::hold_writes(&store.data);
    assert!(Store::write_file(&file, b"[]").is_err(), "a save from the old library is refused");
    assert!(!file.exists());
    let (r, wrote) = p2p_core::store::while_held(|| Store::write_file(&file, b"[1]"));
    r.unwrap();
    assert_eq!(wrote, 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "[1]");
    assert!(Store::write_file(&file, b"[]").is_err(), "the restore's pass ends with it");
    p2p_core::store::release_writes(&store.data);
    Store::write_file(&file, b"[]").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "[]");
    let tmp_left = fs::read_dir(file.parent().unwrap()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp"));
    assert!(!tmp_left);
}
