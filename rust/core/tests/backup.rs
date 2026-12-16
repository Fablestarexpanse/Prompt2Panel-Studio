use p2p_core::backup;
use std::fs;
use std::io::Write;
use std::path::Path;

fn data() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fs::create_dir_all(p.join("snippets/characters/images")).unwrap();
    fs::create_dir_all(p.join("comics/pages")).unwrap();
    fs::create_dir_all(p.join("style-library/comics/styles/1-0")).unwrap();
    fs::create_dir_all(p.join("boards")).unwrap();
    fs::write(p.join("snippets/a.json"), r#"{"text":"a"}"#).unwrap();
    fs::write(p.join("snippets/characters/Ann.json"), "{}").unwrap();
    fs::write(p.join("snippets/characters/images/ann_1.png"), [1, 2, 3]).unwrap();
    fs::write(p.join("comics/comic.json"), "{}").unwrap();
    fs::write(p.join("comics/pages/Page 1.json"), "{}").unwrap();
    fs::write(p.join("style-library/comics/styles/1-0/style.json"), "{}").unwrap();
    fs::write(p.join("boards/app-state.json"), "{}").unwrap();
    fs::write(p.join("stray.txt"), "not backed up").unwrap();
    d
}

fn names(zip: &Path) -> Vec<String> {
    let mut z = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
    (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect()
}

#[test]
fn file_name_is_the_utc_date() {
    // 2025-12-24T02:15:05Z
    assert_eq!(
        backup::file_name(1_766_542_505_000),
        "Prompt2Panel_Backup_20251224.zip"
    );
}

#[test]
fn export_holds_the_comic_folders_and_a_manifest() {
    let d = data();
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 1_766_542_505_000, "9.9.9").unwrap();
    let mut n = names(&out);
    assert_eq!(n.pop().unwrap(), "export_manifest.json");
    assert!(n.contains(&"snippets/".to_string()));
    assert!(n.contains(&"snippets/characters/".to_string()));
    assert!(n.contains(&"snippets/characters/images/ann_1.png".to_string()));
    assert!(n.contains(&"comics/pages/Page 1.json".to_string()));
    assert!(n.contains(&"style-library/comics/styles/1-0/style.json".to_string()));
    // Boards, loose snippets and strays stay out.
    assert!(!n.iter().any(|x| x.contains("stray") || x.contains("out.zip") || x.starts_with("boards") || x == "snippets/a.json"));
    // Parents before children.
    let dir = n.iter().position(|x| x == "snippets/characters/").unwrap();
    let file = n.iter().position(|x| x == "snippets/characters/Ann.json").unwrap();
    assert!(n.iter().position(|x| x == "snippets/").unwrap() < dir && dir < file);
    // The manifest lists only folders that exist (no Style Lab here).
    let m = backup::manifest(d.path(), 1_766_542_505_000, "9.9.9");
    assert_eq!(m["folders"], serde_json::json!(["comics", "style-library", "snippets/characters"]));
    assert_eq!(m["exportDate"], "2025-12-24T02:15:05.000Z");
    assert_eq!(m["appVersion"], "9.9.9");
}

#[test]
fn export_leaves_comic_renders_out_and_keeps_pages() {
    let d = data();
    for scope in ["comics", "comics/projects/0123456789abcdef/comics"] {
        let comics = d.path().join(scope);
        std::fs::create_dir_all(comics.join("pages")).unwrap();
        std::fs::create_dir_all(comics.join("renders/aaaa/0000000001")).unwrap();
        std::fs::write(comics.join("pages/Page 1.json"), "{}").unwrap();
        std::fs::write(comics.join("renders/aaaa/0000000001/image.png"), "png").unwrap();
    }
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 0, "x").unwrap();
    let n = names(&out);
    assert!(n.contains(&"comics/pages/Page 1.json".to_string()));
    assert!(n.contains(&"comics/projects/0123456789abcdef/comics/pages/Page 1.json".to_string()));
    assert!(!n.iter().any(|x| x.contains("renders")));
    assert!(!d.path().join("out.zip.part").exists());
}

#[test]
fn export_keeps_imported_pictures_and_leaves_generated_ones() {
    use p2p_core::comic;
    let d = data();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 6, image::Rgb([9, 9, 9])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let png = png.into_inner();
    let mut page = comic::load_page(d.path());
    page.name = "Page 1".into();
    comic::save_page(d.path(), &page).unwrap();
    let made = comic::save_render(d.path(), page.id(), comic::Output::Art, "p", 1, None, &png).unwrap();
    let brought = comic::save_render(d.path(), page.id(), comic::Output::Imported, "", 0, None, &png).unwrap();
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 0, "x").unwrap();
    let n = names(&out);
    let folder = format!("comics/renders/{}/{}", page.id(), brought.id);
    assert!(n.contains(&format!("{folder}/render.json")), "{n:?}");
    assert!(n.iter().any(|x| x.starts_with(&format!("{folder}/image."))));
    assert!(!n.iter().any(|x| x.contains(&format!("/{}/{}/", page.id(), made.id))));
    // Restored into an empty library, the page has its imported picture again.
    let fresh = tempfile::tempdir().unwrap();
    backup::import(fresh.path(), &out, 1).unwrap();
    let back = comic::renders(fresh.path(), page.id());
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].output, comic::Output::Imported);
    assert!(comic::render_image(fresh.path(), page.id(), &back[0].id).is_some());
}

#[test]
fn verify_counts_comics_pages_characters_and_styles() {
    let d = data();
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 0, "x").unwrap();
    let v = backup::verify(&out);
    assert!(v.valid(), "{:?}", v.issues);
    assert!(v.warnings.is_empty());
    let got: Vec<u64> = ["comics", "pages", "characters", "characterImages", "styles"].iter().map(|k| v.count(k)).collect();
    assert_eq!(got, [1, 1, 1, 1, 1]);
}

#[test]
fn verify_reports_bad_json_missing_folders_and_no_manifest() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("bad.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&out).unwrap());
    z.start_file("snippets/characters/x.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"{nope").unwrap();
    z.finish().unwrap();
    let v = backup::verify(&out);
    assert_eq!(
        v.issues,
        [
            "Invalid JSON: snippets/characters/x.json",
            "Missing required folder: comics"
        ]
    );
    assert_eq!(
        v.warnings,
        ["No export manifest found (may be from older version)"]
    );
    fs::write(&out, b"not a zip").unwrap();
    let v = backup::verify(&out);
    assert!(!v.valid());
    assert!(v.issues[0].starts_with("Verification error: "));
}

#[test]
fn import_backs_up_then_writes_over_and_refuses_paths_outside() {
    let d = data();
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 0, "x").unwrap();
    // Change the data after the export; the import brings the old text back.
    fs::write(d.path().join("comics/pages/Page 1.json"), r#"{"changed":1}"#).unwrap();
    fs::write(d.path().join("comics/pages/Page 2.json"), "{}").unwrap();
    // A hostile backup entry is left out, and so are entries outside the
    // backup's folders (loose snippets).
    let evil = d.path().join("evil.zip");
    {
        let mut z = zip::ZipWriter::new(fs::File::create(&evil).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("snippets/characters/ok.json", o).unwrap();
        z.write_all(b"{}").unwrap();
        z.start_file("../escape.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.start_file("comics/../../escape2.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.start_file("other/x.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.start_file("boards/b.json", o).unwrap();
        z.write_all(b"{}").unwrap();
        z.start_file("snippets/s.json", o).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
    }
    let r = backup::import(d.path(), &out, 42).unwrap();
    assert_eq!(r.backup, d.path().join("backup_before_import_42"));
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(fs::read_to_string(d.path().join("comics/pages/Page 1.json")).unwrap(), "{}");
    assert!(d.path().join("comics/pages/Page 2.json").exists(), "files not in the backup stay");
    assert_eq!(fs::read_to_string(r.backup.join("comics/pages/Page 1.json")).unwrap(), r#"{"changed":1}"#);
    assert!(!d.path().join("export_manifest.json").exists());
    let r = backup::import(d.path(), &evil, 43).unwrap();
    assert_eq!(r.files, 1);
    assert_eq!(r.skipped, ["../escape.txt", "comics/../../escape2.txt", "other/x.txt", "boards/b.json", "snippets/s.json"]);
    assert!(!d.path().parent().unwrap().join("escape.txt").exists());
    assert!(!d.path().join("other").exists());
    assert!(!d.path().join("boards/b.json").exists());
    assert!(d.path().join("snippets/characters/ok.json").exists());
}

#[test]
fn backup_holds_comfyui_and_assistant_folders() {
    let d = data();
    let p = d.path();
    fs::create_dir_all(p.join("comfyui")).unwrap();
    fs::create_dir_all(p.join("assistant/tasks")).unwrap();
    fs::write(p.join("comfyui/edit-workflows.json"), "[]").unwrap();
    fs::write(p.join("assistant/settings.json"), "{}").unwrap();
    fs::write(p.join("assistant/tasks/mine.md"), "# Mine").unwrap();
    let out = p.join("out.zip");
    backup::export(p, &out, 0, "x").unwrap();
    let n = names(&out);
    for f in ["comfyui/edit-workflows.json", "assistant/settings.json", "assistant/tasks/mine.md"] {
        assert!(n.contains(&f.to_string()), "{f} missing from {n:?}");
    }
    let m = backup::manifest(p, 0, "x");
    assert_eq!(m["folders"], serde_json::json!(["comics", "style-library", "snippets/characters", "comfyui", "assistant"]));
    let fresh = tempfile::tempdir().unwrap();
    let r = backup::import(fresh.path(), &out, 1).unwrap();
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert_eq!(fs::read_to_string(fresh.path().join("assistant/tasks/mine.md")).unwrap(), "# Mine");
    assert!(fresh.path().join("comfyui/edit-workflows.json").exists());
    // The import's safety copy holds them too.
    fs::write(fresh.path().join("comfyui/edit-workflows.json"), "[1]").unwrap();
    let r = backup::import(fresh.path(), &out, 2).unwrap();
    assert_eq!(fs::read_to_string(r.backup.join("comfyui/edit-workflows.json")).unwrap(), "[1]");
}

#[test]
fn only_the_newest_safety_copies_are_kept() {
    let d = data();
    let out = d.path().join("out.zip");
    backup::export(d.path(), &out, 0, "x").unwrap();
    for ms in [10, 40, 20, 30] {
        backup::import(d.path(), &out, ms).unwrap();
    }
    fs::create_dir_all(d.path().join("backup_before_import_notanumber")).unwrap();
    assert_eq!(backup::prune_safety_copies(d.path(), 3).unwrap(), 1);
    assert!(!d.path().join("backup_before_import_10").exists());
    for ms in [20, 30, 40] {
        assert!(d.path().join(format!("backup_before_import_{ms}")).exists());
    }
    assert!(d.path().join("backup_before_import_notanumber").exists(), "only folders the app named are touched");
    assert!(d.path().join("comics/comic.json").exists());
}
