//! Character Builder (#characterBuilderModal, src/utils/characterBuilder.js):
//! the character library on the left, the editor with its live prompt
//! preview on the right.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use p2p_core::characters::{self as ch, Character, Form, ImageRole, Picked};
use std::collections::HashMap;

#[derive(Clone, Default, PartialEq)]
pub struct Builder {
    pub open: bool,
    pub characters: Vec<Character>,
    add_to_comic: Option<Callback<String, bool>>,
    /// None shows the whole library; an empty id shows shared characters.
    library_folder: Option<String>,
    project_folder: String,
    /// The character being edited (currentCharacter).
    current: Character,
    form: Form,
    /// Images picked for slots 1 (display) to 5 (the four references),
    /// written at the next save.
    pending: [Option<Picked>; ch::SLOTS],
    /// Slots emptied by Remove (Electron leaves the preview blank).
    cleared: [bool; ch::SLOTS],
    /// Each character image as a data: URL (None: no such file).
    urls: HashMap<String, Option<String>>,
    /// The open comic's characters, with the pages (1-based) whose cast
    /// has them; read when the builder opens.
    in_comic: Vec<(String, Vec<usize>)>,
    /// The open comic's project id ("" for none): a new character made
    /// with "All characters" shown is kept with it. It was "Shared
    /// characters", so one made by hand in a comic was not that comic's.
    comic: String,
    /// "From a picture…" is waiting for the model.
    reading: bool,
    /// "Keep the picture as a reference" unticked.
    leave_picture: bool,
}

impl Builder {
    /// A fresh editor: nothing picked or removed.
    fn reset_editor(&mut self, current: Character) {
        self.project_folder = current.project_id().to_owned();
        self.form = current.form();
        self.current = current;
        self.pending = Default::default();
        self.cleared = Default::default();
    }

    fn new_in_folder(&mut self) {
        let mut character = ch::new_character();
        character.set_project_id(self.library_folder.as_deref().unwrap_or(&self.comic));
        self.reset_editor(character);
    }

    /// Read the open character's reference pictures, for its slots.
    fn refresh_sheet(&mut self, data: &std::path::Path) {
        for r in self.current.references() {
            let url = ch::image_file(data, &r.path).and_then(|f| crate::images::file_data_url(&f, &r.path));
            self.urls.insert(r.path, url);
        }
    }

    /// Re-read the image files the characters point at.
    fn refresh_urls(&mut self, data: &std::path::Path) {
        self.urls.clear();
        let paths: Vec<String> = self
            .characters
            .iter()
            .chain(std::iter::once(&self.current))
            .map(|c| c.display_image_path().to_owned())
            .filter(|p| !p.is_empty())
            .collect();
        for p in paths {
            let url = ch::image_file(data, &p).and_then(|f| crate::images::file_data_url(&f, &p));
            self.urls.insert(p, url);
        }
        self.refresh_sheet(data);
    }

    /// What slot `n` (1 to 5) shows: an image URL, or None.
    fn slot_url(&self, n: usize) -> Option<String> {
        if let Some(p) = &self.pending[n - 1] {
            return Some(format!(
                "data:{};base64,{}",
                p2p_core::images::mime_for(&p.name),
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &p.bytes)
            ));
        }
        if self.cleared[n - 1] {
            return None;
        }
        self.urls.get(self.current.get(&format!("imagePath{n}"))).cloned().flatten()
    }
}

/// Electron's form: label, id, placeholder, in page order (FIELDS index).
const INPUTS: [(&str, &str, &str, usize); 15] = [
    (
        "Name",
        "characterName",
        "e.g., Remi",
        0,
    ),
    (
        "@ name (in shots)",
        "characterHandle",
        "Blank: the first name, e.g. @remi",
        13,
    ),
    (
        "Gender",
        "characterGender",
        "e.g., male, female, non-binary…",
        1,
    ),
    (
        "Age",
        "characterAge",
        "e.g., young adult, elderly…",
        2,
    ),
    (
        "Hair",
        "characterHair",
        "e.g., long blonde hair…",
        3,
    ),
    (
        "Eyes",
        "characterEyes",
        "e.g., blue eyes, cybernetic eyes…",
        4,
    ),
    (
        "Body",
        "characterBody",
        "e.g., dark brown skin, freckles, fox-person…",
        12,
    ),
    (
        "Body type",
        "characterBodyType",
        "e.g., slim, athletic, plump, wide hips…",
        14,
    ),
    (
        "Ears",
        "characterEars",
        "e.g., fox ears, pointed elf ears…",
        10,
    ),
    (
        "Tail",
        "characterTail",
        "e.g., fluffy orange cat tail, none…",
        11,
    ),
    (
        "Clothing",
        "characterClothing",
        "e.g., leather jacket, formal suit…",
        5,
    ),
    (
        "Style or theme",
        "characterStyle",
        "e.g., cyberpunk, medieval…",
        6,
    ),
    (
        "Personality",
        "characterPersonality",
        "e.g., confident, cheerful…",
        7,
    ),
    (
        "Genitals",
        "characterGenitals",
        "e.g., penis, vagina, both, none…",
        8,
    ),
    (
        "Tags",
        "characterTags",
        "e.g., warrior, mage",
        9,
    ),
];

/// openModal: the library read from disk, a new empty character, the
/// name field focused. (Electron reads the library once at startup.)
pub fn open(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let mut skipped = Vec::new();
    let characters = ch::load_reporting(&data, &mut skipped);
    if !skipped.is_empty() {
        ui.toast("warning", format!("Some character files could not be read and are not listed: {}. They are in the characters folder of your library.", skipped.join("; ")));
    }
    // Closing (Escape, x, backdrop) keeps an unsaved draft: it is still
    // here when the builder is opened again, until saved or cleared.
    {
        let mut b = ui.builder.write();
        b.characters = characters;
        b.comic = p2p_core::comic_projects::active(&data);
        if !dirty(&b) {
            b.new_in_folder();
        }
        b.refresh_urls(&data);
        b.add_to_comic = None;
        b.in_comic = in_comic(&data, &b.characters);
        b.open = true;
    }
    // The builder is the Comic view's Characters tab now, not a dialog.
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
    ui.comic_characters.set(true);
    document::eval(
        "const t = setInterval(() => {
           const n = document.getElementById('characterName');
           if (!n) return;
           clearInterval(t);
           n.focus();
         }, 20);
         setTimeout(() => clearInterval(t), 2000);",
    );
}

pub(crate) fn open_for_comic(mut ui: Ui, project: String, add: Callback<String, bool>) {
    open(ui);
    let mut b = ui.builder.write();
    b.library_folder = Some(project);
    if !dirty(&b) {
        b.new_in_folder();
    }
    b.add_to_comic = Some(add);
}

pub(crate) fn close_comic_editor(mut ui: Ui) {
    if let Ok(mut builder) = ui.builder.try_write() {
        if builder.add_to_comic.take().is_some() {
            builder.open = false;
            ui.comic_characters.set(false);
        }
    }
}

/// Escape leaves the builder only when it was opened to add someone to a
/// page; as a tab of its own it stays.
pub(crate) fn esc_closes(ui: Ui) -> bool {
    let b = ui.builder.peek();
    b.open && b.add_to_comic.is_some()
}

pub(crate) fn close(mut ui: Ui) {
    let mut b = ui.builder.write();
    b.open = false;
    b.add_to_comic = None;
    // Back to the tab it was opened from (Page, when adding to a page).
    ui.comic_characters.set(false);
}

/// The open comic's characters: those in a page's cast, with those pages
/// (1-based), then those kept in the comic's own folder, on no page yet.
fn in_comic(library: &std::path::Path, characters: &[Character]) -> Vec<(String, Vec<usize>)> {
    let id = p2p_core::comic_projects::active(library);
    let Some(data) = p2p_core::comic_projects::data_for(library, &id) else { return Vec::new() };
    let mut found: Vec<(String, Vec<usize>)> = Vec::new();
    for (n, page) in p2p_core::comic::pages(&data).iter().enumerate() {
        for member in &page.cast {
            match found.iter_mut().find(|(k, _)| *k == member.id) {
                Some((_, pages)) => pages.push(n + 1),
                None => found.push((member.id.clone(), vec![n + 1])),
            }
        }
    }
    found.retain(|(k, _)| characters.iter().any(|c| c.id() == k));
    for c in characters.iter().filter(|c| c.project_id() == id && !id.is_empty()) {
        if !found.iter().any(|(k, _)| k == c.id()) {
            found.push((c.id().to_string(), Vec::new()));
        }
    }
    found
}

/// "pages 1-3, 5" for the library row; "on no page yet" for none.
fn pages_text(pages: &[usize]) -> String {
    if pages.is_empty() {
        return "on no page yet".into();
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &p in pages {
        match runs.last_mut() {
            Some((_, end)) if p == *end + 1 => *end = p,
            Some((_, end)) if p == *end => {}
            _ => runs.push((p, p)),
        }
    }
    let text: Vec<String> = runs.iter().map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}–{b}") }).collect();
    format!("{} {}", if pages.len() == 1 { "page" } else { "pages" }, text.join(", "))
}

fn select(mut ui: Ui, i: usize) {
    let data = ui.data.peek().clone();
    let mut b = ui.builder.write();
    if let Some(c) = b.characters.get(i).cloned() {
        b.reset_editor(c);
        b.refresh_sheet(&data);
    }
}

/// The Clear button: unsaved changes are confirmed first; a saved,
/// unchanged character just leaves the editor.
fn ask_clear(mut ui: Ui) {
    if dirty(&ui.builder.peek()) {
        ui.modal.set(crate::ui::Modal::Confirm {
            title: "Discard changes".into(),
            message: "Clear the form? Unsaved changes to this character are lost.".into(),
            confirm: "Discard changes".into(),
            action: crate::ui::Pending::ClearCharacter,
        });
    } else {
        clear(ui);
    }
}

/// Edits not yet saved: fields, picked images, or cleared images.
fn dirty(b: &Builder) -> bool {
    // A reference picture's name is typed straight into the character.
    let renamed = b.characters.iter().find(|c| c.id() == b.current.id()).is_some_and(|saved| {
        ch::REFERENCE_SLOTS.into_iter().any(|n| saved.get(&format!("imageName{n}")) != b.current.get(&format!("imageName{n}")))
    });
    b.form != b.current.form() || b.project_folder != b.current.project_id()
        || b.pending.iter().any(Option::is_some) || b.cleared.iter().any(|c| *c) || renamed
}

/// clearEditor: a new empty character.
pub(crate) fn clear(mut ui: Ui) {
    ui.builder.write().new_in_folder();
}

/// saveCharacter: write the file, put it in the library and the sidebar.
fn save(mut ui: Ui) -> bool {
    let (mut current, form, pending, project, refused) = {
        let b = ui.builder.peek();
        let mut form = b.form.clone();
        ch::keep_handle(&b.current, &mut form);
        let refused = ch::check_save(&form, b.current.id(), &b.characters).err();
        (
            b.current.clone(),
            form,
            b.pending.clone(),
            b.project_folder.clone(),
            refused,
        )
    };
    if let Some(message) = refused {
        ui.toast("warning", message);
        return false;
    }
    let data = ui.data.peek().clone();
    let moved = current.project_id() != project;
    current.set_project_id(&project);
    if let Err(e) = ch::save(&data, &mut current, &form, &pending) {
        ui.toast("error", format!("Could not save the character: {e}. Check that the data folder is writable, then try Save again."));
        return false;
    }
    {
        let mut b = ui.builder.write();
        match b.characters.iter().position(|c| c.id() == current.id()) {
            Some(i) => b.characters[i] = current.clone(),
            None => b.characters.push(current.clone()),
        }
        b.current = current;
        // A kept @ name (a rename) shows in its box.
        b.form[13] = form[13].clone();
        if moved && b.library_folder.is_some() {
            b.library_folder = Some(project);
        }
        // The picked images are on disk now.
        for n in 0..ch::SLOTS {
            if b.pending[n].take().is_some() {
                b.cleared[n] = false;
            }
        }
        b.refresh_urls(&data);
    }
    ui.reload();
    let name = if form[0].is_empty() {
        "Unnamed"
    } else {
        &form[0]
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" saved"),
    );
    true
}


fn copy(mut ui: Ui) {
    let prompt = ch::prompt(&ui.builder.peek().form);
    if prompt.trim().is_empty() {
        ui.toast("warning", "Fill in at least one field to copy a prompt.");
        return;
    }
    if crate::ui::write_clipboard(&prompt) {
        ui.toast("success", "Character prompt copied to clipboard!");
    }
}

/// deleteCharacter's confirmation.
fn ask_delete(mut ui: Ui, id: String) {
    let name = ui
        .builder
        .peek()
        .characters
        .iter()
        .find(|c| c.id() == id)
        .map(|c| c.get("name").to_string());
    let Some(name) = name else { return };
    let name = if name.is_empty() {
        "this character".to_string()
    } else {
        name
    };
    ui.modal.set(crate::dialogs::delete_confirmation(
        &name,
        "character",
        crate::ui::Pending::DeleteCharacter(id),
    ));
}

/// deleteCharacter after the confirmation: the file (not its images), the
/// library entry, the sidebar entry; the editor starts over if it held it.
pub fn delete(mut ui: Ui, id: &str) {
    let Some(c) = ui
        .builder
        .peek()
        .characters
        .iter()
        .find(|c| c.id() == id)
        .cloned()
    else {
        return;
    };
    let data = ui.data.peek().clone();
    // A file that is still there would bring the character back at the
    // next start: say so, and leave it listed.
    if let Err(e) = ch::delete(&data, &c) {
        ui.toast("error", format!("Could not delete the character: {e}"));
        return;
    }
    {
        let mut b = ui.builder.write();
        b.characters.retain(|c| c.id() != id);
        if b.current.id() == id {
            b.new_in_folder();
        }
    }
    ui.reload();
    let name = match c.get("name") {
        "" => "Unnamed",
        n => n,
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" deleted successfully!"),
    );
}

fn duplicate(mut ui: Ui, id: String) {
    let (original, names) = {
        let b = ui.builder.peek();
        let names: Vec<String> = b
            .characters
            .iter()
            .map(|c| c.get("name").to_string())
            .collect();
        (b.characters.iter().find(|c| c.id() == id).cloned(), names)
    };
    let Some(original) = original else { return };
    let data = ui.data.peek().clone();
    let taken: Vec<&str> = names.iter().map(String::as_str).collect();
    match ch::duplicate(&data, &original, &taken) {
        Ok(copy) => {
            let name = copy.get("name").to_string();
            let lost: Vec<String> = (1..=2)
                .filter(|n| !original.get(&format!("imagePath{n}")).is_empty() && copy.get(&format!("imagePath{n}")).is_empty())
                .map(|n| n.to_string())
                .collect();
            if !lost.is_empty() {
                ui.toast("warning", format!("The copy was made without picture {}: it could not be copied.", lost.join(" and ")));
            }
            {
                let mut b = ui.builder.write();
                b.characters.push(copy);
                b.refresh_urls(&data);
            }
            ui.reload();
            // Electron redraws the library, dropping the clicked button's focus.
            document::eval("document.activeElement?.blur()");
            ui.toast(
                "success",
                format!("Character \"{name}\" duplicated successfully!"),
            );
        }
        Err(e) => ui.toast("error", format!("Error duplicating character: {e}")),
    }
}

/// Image file types the picker takes (`file.type.startsWith('image/')`).
const IMAGE_TYPES: [&str; 12] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif", "ico", "tif", "tiff", "jfif",
];

/// handleImageUpload: an image of 5 MB at most, kept for the next save.
fn picked(ui: Ui, n: usize, files: Vec<dioxus::html::FileData>) {
    let Some(file) = files.into_iter().next() else {
        return;
    };
    spawn(async move {
        let name = file.name();
        let size = file.size();
        let bytes = if accept(&name, size) {
            file.read_bytes()
                .await
                .map(|b| b.to_vec())
                .map_err(|e| e.to_string())
        } else {
            return;
        };
        keep_pick(ui, n, name, bytes);
    });
}

/// "From a picture…": the file put on `#characterFromPicture`, by the file
/// window (`e.files()`) or by the page.
fn picked_to_read(mut ui: Ui, files: Vec<dioxus::html::FileData>) {
    let Some(file) = files.into_iter().next() else { return };
    spawn(async move {
        let (name, size) = (file.name(), file.size());
        if accept(&name, size) {
            match file.read_bytes().await {
                Ok(bytes) => read_picture(ui, name, bytes.to_vec()),
                Err(e) => ui.toast("error", format!("Could not read that picture: {e}.")),
            }
        }
    });
}

fn watch_read_input(mut ui: Ui) {
    spawn(async move {
        let mut ev = document::eval(
            "const input = document.getElementById('characterFromPicture');
             input.addEventListener('change', () => {
               const f = input.files && input.files[0];
               if (!f) return;
               const r = new FileReader();
               r.onload = () => { dioxus.send([f.name, f.size, String(r.result).split(',')[1] || '']); input.value = ''; };
               r.readAsDataURL(f);
             });",
        );
        while let Ok((name, size, b64)) = ev.recv::<(String, u64, String)>().await {
            if accept(&name, size) {
                match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64) {
                    Ok(bytes) => read_picture(ui, name, bytes),
                    Err(e) => ui.toast("error", format!("Could not read that picture: {e}.")),
                }
            }
        }
    });
}

/// Have the Assistant's model describe the character in a picture and put
/// what it saw in the editor, unsaved; the picture goes in the first free
/// reference slot unless "Keep the picture as a reference" is unticked.
fn read_picture(mut ui: Ui, name: String, bytes: Vec<u8>) {
    if ui.builder.peek().reading {
        return;
    }
    ui.builder.write().reading = true;
    dioxus::core::Runtime::current().spawn(ui.builder.origin_scope(), async move {
        let read = crate::assistant::read_character_picture(ui, bytes.clone()).await;
        ui.builder.write().reading = false;
        let read = match read {
            Ok(read) => read,
            Err(e) => return ui.toast("error", e),
        };
        let data = ui.data.peek().clone();
        let mut b = ui.builder.write();
        let saved = !b.current.get("filePath").is_empty();
        let before = b.form.clone();
        ch::fill_from_picture(&mut b.form, &read, saved);
        let filled = (1..b.form.len()).filter(|&i| b.form[i] != before[i]).count();
        let mut kept = "";
        if !b.leave_picture {
            let free = (1..ch::SLOTS).find(|&i| b.pending[i].is_none() && (b.cleared[i] || b.current.get(&format!("imagePath{}", i + 1)).is_empty()));
            match free {
                Some(i) => {
                    b.pending[i] = Some(Picked { bytes, name });
                    b.cleared[i] = false;
                    b.current.data.insert(format!("imageName{}", i + 1), serde_json::json!("Your picture"));
                    b.refresh_urls(&data);
                    kept = " The picture is kept as a reference picture.";
                }
                None => kept = " The picture was not kept: this character has four reference pictures.",
            }
        }
        let named = if b.form[0].trim().is_empty() { " Give them a name, then Save." } else { " Check them, then Save." };
        drop(b);
        ui.toast("success", format!("Read from the picture: {filled} fields filled in.{named}{kept}"));
    });
}

/// Open the builder with `bytes` as a reference picture: in the first free
/// image slot of the draft that is there, or of a new character. Returns
/// false (and says why) when both slots are taken.
pub fn open_with_image(mut ui: Ui, name: String, bytes: Vec<u8>) -> bool {
    open(ui);
    let free = {
        let b = ui.builder.peek();
        (0..ch::SLOTS).find(|&i| {
            b.pending[i].is_none() && (b.cleared[i] || b.current.get(&format!("imagePath{}", i + 1)).is_empty())
        })
    };
    let Some(i) = free else {
        ui.toast("warning", "This character already has a profile picture and four reference pictures. Remove one, or start a new character.");
        return false;
    };
    let mut b = ui.builder.write();
    b.pending[i] = Some(Picked { bytes, name });
    b.cleared[i] = false;
    let data = ui.data.peek().clone();
    b.refresh_urls(&data);
    true
}

pub(crate) fn assign_generated_image(ui: Ui, id: &str, role: ImageRole, image: Picked) -> bool {
    assign_named_image(ui, id, role, image, None)
}

/// As [`assign_generated_image`], a reference picture named `label`.
fn assign_named_image(mut ui: Ui, id: &str, role: ImageRole, image: Picked, label: Option<&str>) -> bool {
    let data = ui.data.peek().clone();
    let Some(mut character) = ch::load(&data).into_iter().find(|character| character.id() == id) else {
        ui.toast("error", "This character is no longer in the library.");
        return false;
    };
    if let (Some(label), ImageRole::Reference(slot)) = (label, role) {
        character.data.insert(format!("imageName{slot}"), serde_json::json!(label));
    }
    let updated = match ch::assign_image(&data, &character, role, &image) {
        Ok(updated) => updated,
        Err(error) => {
            ui.toast("error", format!("Could not assign the picture: {error}"));
            return false;
        }
    };
    {
        let mut builder = ui.builder.write();
        if builder.current.id() == id {
            builder.current = updated.clone();
        }
        if let Some(character) = builder.characters.iter_mut().find(|character| character.id() == id) {
            *character = updated;
        }
    }
    ui.reload();
    let what = match role {
        ImageRole::Display => "Profile picture".to_string(),
        ImageRole::Reference(slot) => character.reference_name(slot),
    };
    ui.toast("success", format!("{what} saved for {}", character.get("name")));
    true
}

/// handleImageUpload's checks: an image type, 5 MB at most.
fn accept(name: &str, size: u64) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if !name.contains('.') || !IMAGE_TYPES.contains(&ext.as_str()) {
        document::eval("alert('Please select a valid image file.')");
        return false;
    }
    if size > 5 * 1024 * 1024 {
        document::eval(
            "alert('Image file is too large. Please select an image smaller than 5MB.')",
        );
        return false;
    }
    true
}

fn keep_pick(mut ui: Ui, n: usize, name: String, bytes: Result<Vec<u8>, String>) {
    match bytes {
        Ok(bytes) => {
            let mut b = ui.builder.write();
            b.pending[n - 1] = Some(Picked { bytes, name });
            b.cleared[n - 1] = false;
        }
        Err(e) => ui.toast("error", format!("Could not read that picture: {e}. Please try again.")),
    }
}

/// A file put on the input by the page itself (not through Dioxus's own
/// file dialog, which reaches `picked`): read in the page and sent over.
fn watch_input(ui: Ui, n: usize) {
    spawn(async move {
        let mut ev = document::eval(&format!(
            "const input = document.getElementById('characterImage{n}');
             input.addEventListener('change', () => {{
               const f = input.files && input.files[0];
               if (!f) return;
               const r = new FileReader();
               r.onload = () => dioxus.send([f.name, f.size, String(r.result).split(',')[1] || '']);
               r.readAsDataURL(f);
             }});"
        ));
        while let Ok((name, size, b64)) = ev.recv::<(String, u64, String)>().await {
            if accept(&name, size) {
                let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
                    .map_err(|e| e.to_string());
                keep_pick(ui, n, name, bytes);
            }
        }
    });
}

fn ask_remove_image(mut ui: Ui, n: u8) {
    let label = image_label(n).to_lowercase();
    ui.modal.set(crate::ui::Modal::Confirm {
        title: "Delete image".into(),
        message: format!(
            "Permanently delete this character's {label}? This action cannot be undone."
        ),
        confirm: "Delete image".into(),
        action: crate::ui::Pending::RemoveCharacterImage(n),
    });
}

/// removeCharacterImage after the confirmation: the file, the slot, then a
/// save (with its own refusals).
pub fn remove_image(mut ui: Ui, n: u8) {
    let key = format!("imagePath{n}");
    let path = ui.builder.peek().current.get(&key).to_string();
    let data = ui.data.peek().clone();
    {
        let mut b = ui.builder.write();
        if !path.is_empty() && ch::delete_image(&data, &path) {
            b.current.data.insert(key, serde_json::Value::Null);
            b.current.data.remove(&format!("imageName{n}"));
        }
        let i = usize::from(n) - 1;
        b.pending[i] = None;
        b.cleared[i] = true;
    }
    save(ui);
}

/// exportToMarkdown: the prompt and fields as `<name>_export.md`, where
/// the save dialog says.
fn export_markdown(mut ui: Ui) {
    let form = ui.builder.peek().form.clone();
    if ch::prompt(&form).trim().is_empty() {
        ui.toast("warning", "Fill in at least one field to export.");
        return;
    }
    let date = p2p_core::store::iso_time(p2p_core::store::now_ms())[..10].to_string();
    let md = ch::markdown(&form, &date);
    let name = if form[0].is_empty() {
        "character"
    } else {
        &form[0]
    };
    let file_name = format!("{name}_export.md");
    spawn(async move {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(file_name)
            .add_filter("Markdown", &["md"])
            .save_file()
            .await
        else {
            return;
        };
        match std::fs::write(file.path(), md) {
            Ok(()) => ui.toast("success", "Character exported to markdown!"),
            Err(e) => ui.toast("error", format!("Could not write the Markdown file: {e}. Pick another folder and try again.")),
        }
    });
}

/// The Character Builder, as the Comic view's Characters tab.
#[component]
pub fn CharacterBuilder() -> Element {
    let mut ui = use_context::<Ui>();
    // Words to find characters by (name or @ name): 223 characters made
    // one list about 24,000 px long.
    let mut search = use_signal(String::new);
    let b = ui.builder.read();
    if !b.open {
        return rsx! {};
    }
    let preview = ch::prompt(&b.form);
    let current_id = b.current.id().to_string();
    // Update and Copy act on a saved, selected character (a new
    // one already has an id, but no file yet).
    let none_selected = b.current.get("filePath").is_empty();
    // Why Save is off, shown beside it rather than after a click.
    let refused = ch::check_save(&b.form, b.current.id(), &b.characters).err();
    let can_clear = dirty(&b) || !none_selected;
    let blank = ch::prompt(&b.form).trim().is_empty();
    let unchanged = !none_selected && !dirty(&b);
    let add_to_comic = b.add_to_comic;
    let (reading, leave_picture) = (b.reading, b.leave_picture);
    let folders = p2p_core::comic_projects::list(&ui.data.read());
    let library_folder = b.library_folder.as_deref().unwrap_or("all").to_owned();
    let project_folder = b.project_folder.clone();
    let project_available = folders.iter().any(|(id, _)| *id == project_folder);
    let wanted = search.read().trim().trim_start_matches('@').to_lowercase();
    let characters: Vec<_> = b.characters.iter().enumerate()
        .filter(|(_, character)| b.library_folder.as_deref().is_none_or(|id| character.project_id() == id))
        .filter(|(_, character)| wanted.is_empty() || character.get("name").to_lowercase().contains(&wanted) || ch::handle(character).contains(&wanted))
        .map(|(i, character)| (i, character.clone()))
        .collect();
    let form = b.form.clone();
    // The open comic's characters first, with the pages they are on;
    // then the rest, with their @ names.
    let note = |c: &Character| format!("@{}", ch::handle(c));
    let mut comic_rows: Vec<(usize, Character, String)> = Vec::new();
    for (id, pages) in &b.in_comic {
        if let Some((i, c)) = characters.iter().find(|(_, c)| c.id() == id) {
            comic_rows.push((*i, c.clone(), format!("{} · {}", note(c), pages_text(pages))));
        }
    }
    let other_rows: Vec<(usize, Character, String)> = characters.iter()
        .filter(|(_, c)| !b.in_comic.iter().any(|(id, _)| id == c.id()))
        .map(|(i, c)| (*i, c.clone(), note(c)))
        .collect();
    let empty = characters.is_empty();
    rsx! {
        div {
            id: "characterBuilderModal",
            class: "character-builder-inline",
            div {
                class: "character-builder-modal-content",
                div { class: "character-builder-body",
                    div { class: "character-builder-left",
                        div { class: "character-builder-section",
                            div { class: "character-library-header",
                                h3 { "Library" }
                                // Starts a blank character; unsaved changes are
                                // confirmed first. (Was "Clear" in the footer.)
                                button {
                                    id: "clearCharacterBtn",
                                    class: "character-builder-btn character-builder-ghost",
                                    title: "Start a new, empty character",
                                    disabled: !can_clear,
                                    onclick: move |_| ask_clear(ui),
                                    Icon { name: "plus" }
                                    "New character"
                                }
                            }
                            div { class: "form-group character-library-folder",
                                label { r#for: "characterLibraryFolder", "Library folder" }
                                select {
                                    id: "characterLibraryFolder",
                                    value: "{library_folder}",
                                    onchange: move |e| {
                                        let folder = e.value();
                                        let mut builder = ui.builder.write();
                                        let fresh = builder.current.get("filePath").is_empty() && !dirty(&builder);
                                        builder.library_folder = (folder != "all").then_some(folder);
                                        if fresh {
                                            builder.new_in_folder();
                                        }
                                    },
                                    option { value: "all", selected: library_folder == "all", "All characters" }
                                    option { value: "", selected: library_folder.is_empty(), "Shared characters" }
                                    optgroup { label: "Comic projects",
                                        for (id, title) in &folders {
                                            option { key: "{id}", value: "{id}", selected: *id == library_folder, "{title}" }
                                        }
                                    }
                                }
                            }
                            input {
                                id: "characterSearch",
                                class: "character-search",
                                r#type: "search",
                                placeholder: "Find by name or @ name",
                                aria_label: "Find characters by name or @ name",
                                value: "{search}",
                                oninput: move |e| search.set(e.value()),
                            }
                            div { id: "characterLibrary", class: "character-library",
                                if empty {
                                    div { class: "character-item",
                                        div { class: "character-info",
                                            if wanted.is_empty() {
                                                div { class: "character-name", "No characters in this folder" }
                                                div { class: "character-description",
                                                    "Create a character here or browse another folder."
                                                }
                                            } else {
                                                div { class: "character-name", "No character matches \u{201c}{wanted}\u{201d}" }
                                                div { class: "character-description", "Search looks at names and @ names in the folder above." }
                                            }
                                        }
                                    }
                                }
                                if !comic_rows.is_empty() {
                                    div { class: "character-library-group", "In this comic" }
                                }
                                for (i, c, note) in comic_rows.clone() {
                                    LibraryItem { key: "{c.id()}", i, selected: c.id() == current_id, character: c, note }
                                }
                                if !comic_rows.is_empty() && !other_rows.is_empty() {
                                    div { class: "character-library-group", "Other characters" }
                                }
                                for (i, c, note) in other_rows {
                                    LibraryItem { key: "{c.id()}", i, selected: c.id() == current_id, character: c, note }
                                }
                            }
                        }
                    }
                    div { class: "character-builder-right",
                        div { class: "character-builder-section",
                            h3 { "Editor" }
                            div { class: "character-from-picture",
                                input { id: "characterFromPicture", r#type: "file", accept: "image/*", class: "sr-only",
                                    onchange: move |e| picked_to_read(ui, e.files()),
                                    onmounted: move |_| watch_read_input(ui) }
                                label { r#for: "characterFromPicture",
                                    class: if reading { "generate-btn disabled" } else { "generate-btn" },
                                    title: "Show the Assistant's model a picture of a character: it fills in what it sees (needs a model that can see pictures)",
                                    Icon { name: "image" }
                                    if reading { " Reading the picture\u{2026}" } else { " From a picture\u{2026}" }
                                }
                                label { class: "character-keep-picture",
                                    input { id: "characterKeepPicture", r#type: "checkbox", checked: !leave_picture,
                                        onchange: move |e| ui.builder.write().leave_picture = !e.checked() }
                                    "Keep the picture as a reference"
                                }
                            }
                            div { id: "characterEditor", class: "character-editor",
                                div { class: "character-form-section",
                                    for (label, id, placeholder, f) in INPUTS {
                                        div { class: "form-group",
                                            label { r#for: id, "{label}" }
                                            input {
                                                r#type: "text",
                                                id,
                                                // No browser list of past entries over the fields.
                                                autocomplete: "off",
                                                // Blank @ name: the one it gets, from the first name.
                                                placeholder: match form[0].split_whitespace().next() {
                                                    Some(first) if f == 13 => format!("@{} (blank: from the first name)", first.to_lowercase()),
                                                    _ => placeholder.to_string(),
                                                },
                                                value: "{form[f]}",
                                                oninput: move |e| {
                                                    let mut b = ui.builder.write();
                                                    if f == 0 {
                                                        let saved = !b.current.get("filePath").is_empty();
                                                        ch::type_name(&mut b.form, e.value(), saved);
                                                    } else {
                                                        b.form[f] = e.value();
                                                    }
                                                },
                                            }
                                        }
                                    }
                                    div { class: "form-group",
                                        label { r#for: "characterProjectFolder", "Project folder" }
                                        select {
                                            id: "characterProjectFolder",
                                            value: "{project_folder}",
                                            onchange: move |e| ui.builder.write().project_folder = e.value(),
                                            option { value: "", selected: project_folder.is_empty(), "Shared characters" }
                                            if !project_folder.is_empty() && !project_available {
                                                option { value: "{project_folder}", selected: true, "Unavailable project" }
                                            }
                                            for (id, title) in &folders {
                                                option { key: "{id}", value: "{id}", selected: *id == project_folder, "{title}" }
                                            }
                                        }
                                    }
                                }
                                // Second column: the prompt being built stays in
                                // view beside the fields, the images under it.
                                div { class: "character-side",
                                    div { class: "character-preview-section",
                                        h4 { "Prompt preview" }
                                        div { id: "characterPreview",
                                            class: if preview.trim().is_empty() { "character-preview-text empty" } else { "character-preview-text" },
                                            aria_live: "polite",
                                            if preview.trim().is_empty() { "Fill in the fields to build the character's prompt." } else { "{preview}" }
                                        }
                                    }
                                    div { class: "form-group",
                                        label { "Character images" }
                                        div { class: "character-image-sections",
                                            ImageSlot { n: 1 }
                                            for n in shown_reference_slots(&ui.builder.read()) {
                                                ImageSlot { key: "{n}", n }
                                            }
                                        }
                                    }
                                    // Drawn in the open comic's look; an unsaved character
                                    // is saved when Make tries is pressed.
                                    ReferenceMaker { key: "{current_id}", id: current_id.clone() }
                                }
                            }
                            // One footer: the outputs as quiet buttons, then the
                            // one primary, Save.
                            div { class: "character-builder-actions",
                                if let Some(why) = refused.clone().filter(|_| !blank) {
                                    span { id: "characterSaveHint", class: "promptkit-field-error", role: "status", "{why}" }
                                }
                                div { class: "main-actions",
                                    button {
                                        id: "copyToClipboardBtn",
                                        class: "character-builder-btn character-builder-ghost",
                                        title: "Copy the character prompt",
                                        disabled: blank,
                                        onclick: move |_| copy(ui),
                                        Icon { name: "copy" }
                                        "Copy character"
                                    }
                                    button {
                                        id: "exportMarkdownBtn",
                                        class: "character-builder-btn character-builder-ghost",
                                        title: "Export the character to a Markdown file",
                                        disabled: blank,
                                        onclick: move |_| export_markdown(ui),
                                        Icon { name: "file-text" }
                                        "Export"
                                    }
                                    // Opened to add someone to a page: Cancel goes back there.
                                    if add_to_comic.is_some() {
                                        button {
                                            id: "cancelCharacterBtn",
                                            class: "character-builder-btn character-builder-btn-secondary",
                                            title: "Back to the page without adding (Esc)",
                                            onclick: move |_| close(ui),
                                            "Cancel"
                                        }
                                    }
                                    button {
                                        id: "saveCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-primary",
                                        title: if add_to_comic.is_some() { "Add this character to the comic page" } else if none_selected { "Save as a new character in the library" } else if unchanged { "No changes to save" } else { "Save changes to this character" },
                                        // A saved character with no edits has nothing to save.
                                        disabled: refused.is_some() || (unchanged && add_to_comic.is_none()),
                                        aria_describedby: if refused.is_some() && !blank { "characterSaveHint" } else { "" },
                                        onclick: move |_| {
                                            if !unchanged && !save(ui) {
                                                return;
                                            }
                                            if let Some(add) = add_to_comic {
                                                if !*ui.comic_view.peek() {
                                                    ui.toast("info", "Open the comic page to add the saved character.");
                                                    return;
                                                }
                                                let character = ui.builder.peek().current.id().to_owned();
                                                if add.call(character) {
                                                    close(ui);
                                                }
                                            }
                                        },
                                        if add_to_comic.is_some() {
                                            if unchanged { "Add to page" } else { "Save and add to page" }
                                        } else if none_selected { "Save character" } else { "Save changes" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LibraryItem(i: usize, selected: bool, character: Character, note: String) -> Element {
    let ui = use_context::<Ui>();
    let name = match character.get("name") {
        "" => "Unnamed character".to_string(),
        n => n.to_string(),
    };
    let image = character.display_image_path().to_string();
    // loadCharacterImage: shown once loaded, hidden if the file is gone.
    let url = ui.builder.read().urls.get(&image).cloned().flatten();
    let (src, shown) = match url {
        Some(u) => (u, "display: block;"),
        None => (String::new(), "display: none;"),
    };
    let id = character.id().to_string();
    let (dup_id, del_id) = (id.clone(), id.clone());
    rsx! {
        div {
            class: if selected { "character-item selected" } else { "character-item" },
            onclick: move |_| select(ui, i),
            div { class: "character-image-container",
                if image.is_empty() {
                    div { class: "character-library-image-placeholder",
                        i { "data-feather": "user", Icon { name: "user" } }
                    }
                } else {
                    img {
                        src: "{src}",
                        alt: "{name}",
                        class: "character-library-image",
                        "data-image-path": "{image}",
                        style: shown,
                    }
                }
            }
            // The keyboard way in: the name and description are one
            // button that loads the character (the row also takes a click).
            button {
                r#type: "button",
                class: "character-info character-select",
                aria_current: if selected { "true" } else { "false" },
                aria_label: if selected { "{name}, in the editor" } else { "Edit {name}" },
                onclick: move |e| {
                    e.stop_propagation();
                    select(ui, i);
                },
                span { class: "character-name", "{name}" }
                span { class: "character-description", "{character.description()}" }
                span { class: "character-at", "{note}" }
            }
            div { class: "character-actions",
                button {
                    class: "character-action-btn secondary",
                    "data-action": "duplicate",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        duplicate(ui, dup_id.clone());
                    },
                    title: "Duplicate {name}",
                    aria_label: "Duplicate {name}",
                    Icon { name: "copy" }
                }
                button {
                    class: "character-action-btn danger",
                    "data-action": "delete",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        ask_delete(ui, del_id.clone());
                    },
                    title: "Delete {name}",
                    aria_label: "Delete {name}",
                    Icon { name: "trash-2" }
                }
            }
        }
    }
}

fn image_label(slot: u8) -> String {
    // The same names as everywhere else: the Generate panel's Use as list,
    // the toasts, the pickers.
    if slot == 1 { "Profile picture".into() } else { format!("Reference picture {}", slot - 1) }
}

/// Which reference slots to show: those with a picture, then one empty
/// one to add the next, up to four.
fn shown_reference_slots(b: &Builder) -> Vec<u8> {
    let filled = |n: u8| b.slot_url(usize::from(n)).is_some();
    let mut slots: Vec<u8> = ch::REFERENCE_SLOTS.into_iter().filter(|&n| filled(n)).collect();
    if let Some(free) = ch::REFERENCE_SLOTS.into_iter().find(|&n| !filled(n)) {
        slots.push(free);
    }
    slots
}

/// The display image (slot 1) and up to four named reference pictures
/// (slots 2-5; slot 2 is what older characters call the reference sheet).
#[component]
fn ImageSlot(n: u8) -> Element {
    let mut ui = use_context::<Ui>();
    let (url, cleared, name) = {
        let b = ui.builder.read();
        (b.slot_url(usize::from(n)), b.cleared[usize::from(n) - 1], b.current.get(&format!("imageName{n}")).to_string())
    };
    let shown = url.is_some();
    let label = image_label(n);
    let purpose = if n == 1 { "Shown in the library and cast." } else { "A look for model edits: an outfit, a scene, a character sheet." };
    rsx! {
        // No image yet: only the Choose button, in a small row.
        div { class: if shown { "character-image-section" } else { "character-image-section empty" },
            div { class: "character-image-role",
                strong { "{label}" }
                span { "{purpose}" }
            }
            if n > 1 && shown {
                // Its name shows wherever a picture is picked.
                input { class: "character-image-name", id: "characterImageName{n}", r#type: "text",
                    placeholder: "Name, e.g. Winter coat", value: "{name}", aria_label: "Name of {label}",
                    oninput: move |e| { ui.builder.write().current.data.insert(format!("imageName{n}"), serde_json::json!(e.value())); } }
            }
            div { class: "character-image-preview", id: "characterImagePreview{n}",
                if let Some(src) = url {
                    img {
                        src: "{src}",
                        alt: "{label}",
                        class: if n > 1 { "character-sheet-preview" } else { "character-display-preview" },
                    }
                } else if !cleared {
                    // feather.replace() swaps the <i> for the <svg>.
                    div { class: "image-placeholder",
                        Icon { name: "image" }
                        span { "No image" }
                    }
                }
            }
            input {
                r#type: "file",
                id: "characterImage{n}",
                accept: "image/*",
                style: "display: none",
                onchange: move |e| picked(ui, usize::from(n), e.files()),
                onmounted: move |_| watch_input(ui, usize::from(n)),
            }
            div { class: "image-section-buttons",
                button {
                    r#type: "button",
                    id: "characterImageBtn{n}",
                    class: "character-image-btn",
                    aria_label: if shown { "Change {label}" } else { "Choose {label}" },
                    onclick: move |_| {
                        document::eval(&format!("document.getElementById('characterImage{n}').click()"));
                    },
                    if shown { "Change" } else { "Choose image" }
                }
                button {
                    r#type: "button",
                    id: "removeImageBtn{n}",
                    class: "character-image-remove",
                    aria_label: "Remove {label}",
                    style: if shown { "display: inline-block;" } else { "display: none" },
                    onclick: move |_| ask_remove_image(ui, n),
                    "Remove"
                }
            }
        }
    }
}

/// The views a reference picture can show: label, words for the model,
/// and the picture's size.
const VIEWS: [(&str, &str, (f64, f64)); 5] = [
    ("Front", "Full-body picture of one person, drawn once: standing, facing the viewer, front view, arms relaxed", (832.0, 1216.0)),
    ("Side", "Full-body picture of one person, drawn once: standing in strict side profile, turned 90 degrees to the right, one eye seen", (832.0, 1216.0)),
    ("Back", "Full-body picture of one person, drawn once: standing, seen from behind, back view, face not seen", (832.0, 1216.0)),
    ("Face close-up", "Close-up portrait of one face: the whole head and the neck, hair included, cropped at the collar, the face filling most of the picture, no body, facing the viewer, neutral expression", (1024.0, 1024.0)),
    ("Turnaround sheet", "Character turnaround sheet: the same person drawn three times side by side, front view, side view and back view, full body, same outfit in each", (1536.0, 1024.0)),
];

/// The sizes a reference picture can be drawn at; each view starts at its own.
const SIZES: [(&str, u32, u32); 3] = [("Portrait", 832, 1216), ("Square", 1024, 1024), ("Wide", 1536, 1024)];

/// How many tries one press of Make tries draws.
/// Tries made by one press of Make, unless the user picks another count.
const TRIES: usize = 4;
/// The most tries one press may make.
const MOST_TRIES: usize = 8;

/// Where a comic keeps its reference tries: a folder of pages of its own,
/// one per character and view, so they never show among the comic's pages.
fn reference_folder(library: &std::path::Path) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let id = p2p_core::comic_projects::active(library);
    let scope = p2p_core::comic_projects::data_for(library, &id)?;
    Some((scope.join("character-references"), scope.join("style-lab/active-workflow.json")))
}

fn reference_page(folder: &std::path::Path, character: &str, view: usize, create: bool) -> Option<p2p_core::comic::Page> {
    use p2p_core::comic;
    let name = format!("Reference {character} {view}");
    if let Some(page) = comic::pages(folder).into_iter().find(|p| p.name == name) {
        return Some(page);
    }
    if !create {
        return None;
    }
    let (w, h) = VIEWS[view].2;
    let page = comic::Page::new(&name, comic::presets_for(w, h).remove(0));
    std::fs::create_dir_all(folder).ok()?;
    comic::save_page(folder, &page).ok()?;
    Some(page)
}

/// What a reference picture of `character` is drawn from: the view first
/// (after a long description the framing was not kept: a Face close-up came
/// back waist up), then who they are, a plain background, then the look.
/// No "character reference": models read it as a sheet of several views.
fn reference_prompt(character: &Character, view: usize, style: &str) -> String {
    let name = character.get("name").trim().to_string();
    // A face close-up without the outfit: "rubber boots" drew the whole body.
    let look = if view == 3 { p2p_core::comic::identity(character) } else { p2p_core::comic::look(character) };
    let mut parts = vec![VIEWS[view].1.to_string(), if look.is_empty() { name } else { format!("{name}: {look}") },
        "plain light grey background, nobody else, no text".to_string()];
    if !style.trim().is_empty() {
        parts.push(style.trim().to_string());
    }
    parts.join(". ")
}

/// Draw one try on a reference page and wait for it: true when it was
/// made, false when it failed or was not sent.
async fn draw_once(ui: Ui, folder: &std::path::Path, page_id: &str, prompt: &str, setup: &p2p_core::comfy::StyleSetup, refs: &[(String, std::path::PathBuf)]) -> bool {
    let sends = ui.gen.peek().sends;
    let setup = p2p_core::comfy::StyleSetup { seed: crate::generate::random_seed(), ..setup.clone() };
    crate::generate::generate_reference_try(ui, folder.to_path_buf(), page_id.to_string(), prompt.to_string(), setup, refs.to_vec());
    // The run is sent from a task of its own: wait for it to start.
    for _ in 0..30 {
        if ui.gen.peek().busy() || ui.gen.peek().sends != sends {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    while ui.gen.peek().busy() {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
    !ui.gen.peek().failed && ui.gen.peek().sends != sends
}

/// The picture a reference try of `view` follows: the one read by From a
/// picture… ("Your picture"), else one kept from a try of the same view,
/// else any other. The workflow copies its layout, so a single view never
/// follows a turnaround sheet (by name, or a picture much wider than tall):
/// every Front, Side or Face came back a whole sheet (2026-12-20).
fn followed_picture(character: &Character, library: &std::path::Path, view: usize) -> Option<(String, std::path::PathBuf)> {
    const SHEET: usize = 4;
    let found: Vec<(String, std::path::PathBuf)> = character.references().into_iter()
        .filter_map(|r| Some((r.name, character.reference_file(library, r.slot)?)))
        .collect();
    let a_sheet = |(name, file): &(String, std::path::PathBuf)| *name == VIEWS[SHEET].0
        || ch::picture_size(file).is_some_and(|(w, h)| w * 4 > h * 5);
    let fits = |r: &&(String, std::path::PathBuf)| view == SHEET || !a_sheet(r);
    let pick = found.iter().filter(fits).find(|(name, _)| name == "Your picture")
        .or_else(|| found.iter().filter(fits).find(|(name, _)| name == VIEWS[view].0))
        .or_else(|| found.iter().find(fits))?;
    Some((character.get("name").trim().to_string(), pick.1.clone()))
}

/// The character open in Characters, for the Assistant's "Make a
/// character": (its id, its fields as sheet lines). None when the tab is
/// closed or the character has no name or fields yet.
pub(crate) fn open_sheet(ui: Ui) -> Option<(String, String)> {
    let b = ui.builder.peek();
    let something = !b.form[0].trim().is_empty() || ch::described(&b.form) > 0;
    (b.open && *ui.comic_characters.peek() && something).then(|| (b.current.id().to_string(), ch::sheet_of(&b.form)))
}

/// Put a character the Assistant wrote in the Characters editor, unsaved.
/// `onto`: the character it was asked about, filled in where it is still
/// open (fields the answer leaves empty keep their words); otherwise a new
/// character, unless the editor holds unsaved work, which is kept.
pub(crate) fn fill_editor(mut ui: Ui, form: &ch::Form, onto: Option<&str>) {
    let onto_open = onto.is_some_and(|id| { let b = ui.builder.peek(); b.open && b.current.id() == id });
    if !onto_open {
        open(ui);
        let mut b = ui.builder.write();
        if dirty(&b) {
            drop(b);
            return ui.toast("warning", "Characters has a character you have not saved. Save or clear it first, then press Open in Characters again.");
        }
        b.new_in_folder();
    } else {
        ui.comic_view.set(true);
        ui.comic_characters.set(true);
    }
    let mut b = ui.builder.write();
    for (i, value) in form.iter().enumerate() {
        // The private field is the user's alone.
        if i != 8 && (!value.trim().is_empty() || !onto_open) {
            b.form[i] = value.trim().to_string();
        }
    }
}

/// Save a character the Assistant made, kept with the open comic (its
/// project id), as the Characters tab would save a new one.
pub(crate) fn save_made(mut ui: Ui, form: &ch::Form) -> Result<Character, String> {
    let data = ui.data.peek().clone();
    let mut character = ch::new_character();
    character.set_project_id(&p2p_core::comic_projects::active(&data));
    ch::save(&data, &mut character, form, &[]).map_err(|e| format!("{} could not be saved: {e}", form[0].trim()))?;
    ui.builder.write().characters = ch::load(&data);
    ui.reload();
    Ok(character)
}

/// The first reference picture slot with no picture.
pub(crate) fn free_reference_slot(character: &Character) -> Option<u8> {
    ch::REFERENCE_SLOTS.into_iter().find(|&n| character.get(&format!("imagePath{n}")).is_empty())
}

pub(crate) fn full_references(character: &Character) -> String {
    format!("{} has four reference pictures already; remove one in Characters first", character.get("name").trim())
}

/// The Assistant's picture step: one front view of the character in the
/// comic's Style Lab settings, kept as their first free reference picture,
/// and as their profile picture when they have none.
pub(crate) async fn make_reference(ui: Ui, id: &str) -> Result<String, String> {
    let library = ui.data.peek().clone();
    let (folder, workflow) = reference_folder(&library).ok_or("No comic is open.")?;
    // The comic's Style Lab settings; without them, the art workflow its
    // pages are drawn with, as a page's Generate does.
    let setup = p2p_core::comfy::StyleSetup::load(&workflow).or_else(|| {
        let gen = ui.gen.peek();
        let target = gen.target()?;
        Some(p2p_core::comfy::StyleSetup { nodes: gen.workflow.clone()?, target: Some((target.node, target.input)), name: gen.workflow_label(), seed: 0, seed_mode: Default::default() })
    }).ok_or("No art workflow is chosen and this comic has no Style Lab settings: pick a workflow first.")?;
    if ui.gen.peek().busy() || ui.gen.peek().batch.is_some() {
        return Err("A run is going already; wait for it or stop it first.".into());
    }
    let character = ch::load(&library).into_iter().find(|c| c.id() == id).ok_or("That character is no longer in the library.")?;
    let slot = free_reference_slot(&character).ok_or_else(|| full_references(&character))?;
    let page = reference_page(&folder, id, 0, true).ok_or("Could not make the folder for reference pictures.")?;
    let scope = folder.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let prompt = reference_prompt(&character, 0, &p2p_core::comic::load_comic(&scope).style);
    let before = p2p_core::comic::renders(&folder, page.id()).len();
    if !draw_once(ui, &folder, page.id(), &prompt, &setup, &[]).await {
        return Err(if ui.gen.peek().status.trim().is_empty() { "The picture was not made.".to_string() } else { ui.gen.peek().status.clone() });
    }
    let renders = p2p_core::comic::renders(&folder, page.id());
    let newest = renders.first().filter(|_| renders.len() > before).ok_or("The picture was not made.")?;
    let (file, _) = p2p_core::comic::render_image(&folder, page.id(), &newest.id).ok_or("The picture's file is missing.")?;
    let bytes = std::fs::read(&file).map_err(|e| format!("The picture could not be read: {e}"))?;
    let name = file.file_name().map_or_else(|| "reference.png".into(), |n| n.to_string_lossy().to_string());
    if !assign_generated_image(ui, id, ImageRole::Reference(slot), Picked { bytes: bytes.clone(), name: name.clone() }) {
        return Err("The picture could not be kept.".into());
    }
    let profile = character.display_image_path().is_empty() && assign_generated_image(ui, id, ImageRole::Display, Picked { bytes, name });
    Ok(format!("{} was drawn from the front and kept as their reference picture{}.", character.get("name").trim(), if profile { " and profile picture" } else { "" }))
}

/// Make a reference picture: the character drawn by the comic's Style Lab
/// workflow (Use settings for comic) in its look, in one of VIEWS; each try
/// can be kept as a reference picture or the profile picture.
#[component]
fn ReferenceMaker(id: String) -> Element {
    let mut ui = use_context::<Ui>();
    let mut view = use_signal(|| 0usize);
    let mut chosen = use_signal(|| None::<String>);
    // The picture's size, the view's own until changed.
    let mut size = use_signal(|| (VIEWS[0].2.0 as u32, VIEWS[0].2.1 as u32));
    // A saved style to draw in; None is this comic's Style Lab settings.
    let mut style_pick = use_signal(|| None::<String>);
    // Tries follow the character's reference picture.
    let mut follow = use_signal(|| true);
    // How many tries one press of Make draws.
    let mut count = use_signal(|| TRIES);
    let library = ui.data.read().clone();
    let saved_styles = p2p_core::style_library::styles(&library);
    // Bumped when a try is deleted, so the list is read again.
    let mut deleted = use_signal(|| 0u32);
    let _ = deleted();
    let gen = ui.gen.read();
    let busy = gen.busy() || gen.batch.is_some();
    let making = match gen.batch {
        Some((at, of)) if of > 1 => format!("Making {at} of {of}\u{2026}"),
        _ => "Making\u{2026}".to_string(),
    };
    // Re-read after every run ends.
    let _ = gen.sends;
    drop(gen);
    let Some((folder, workflow)) = reference_folder(&library) else { return rsx! {} };
    let has_workflow = workflow.is_file() || style_pick().is_some();
    let has_picture = ch::load(&library).iter().find(|c| c.id() == id).is_some_and(|c| followed_picture(c, &library, view()).is_some())
        || ui.builder.read().pending[1..].iter().any(Option::is_some);
    let page = reference_page(&folder, &id, view(), false);
    let mut tries: Vec<(String, String)> = page.as_ref().map(|page| {
        p2p_core::comic::renders(&folder, page.id()).into_iter().filter_map(|r| {
            let (file, _) = p2p_core::comic::render_image(&folder, page.id(), &r.id)?;
            let name = file.file_name()?.to_string_lossy().to_string();
            Some((r.id.clone(), crate::images::file_data_url(&file, &name)?))
        }).collect()
    }).unwrap_or_default();
    tries.reverse();
    tries.truncate(8);
    let delete_try = {
        let (id, folder) = (id.clone(), folder.clone());
        move |_| {
            let Some(render) = chosen() else { return };
            let Some(page) = reference_page(&folder, &id, view(), false) else { return };
            match p2p_core::comic::delete_render(&folder, page.id(), &render) {
                Ok(()) => { chosen.set(None); deleted += 1; }
                Err(e) => ui.toast("error", format!("Could not delete this try: {e}")),
            }
        }
    };
    let make = {
        let (folder, workflow, library) = (folder.clone(), workflow.clone(), library.clone());
        move |_| {
            let picked = style_pick().and_then(|pick| p2p_core::style_library::styles(&library).into_iter().find(|s| s.id == pick));
            let Some(setup) = picked.as_ref().map(|s| s.setup.clone()).or_else(|| p2p_core::comfy::StyleSetup::load(&workflow)) else {
                ui.toast("warning", "This comic has no Style Lab settings yet. In Style Lab, pick a test and press Use settings for comic, or pick a saved style here.");
                return;
            };
            // The picture is drawn from the saved character: a new or
            // changed one is saved first.
            let unsaved = { let b = ui.builder.peek(); b.current.get("filePath").is_empty() || dirty(&b) };
            if unsaved && !save(ui) {
                return;
            }
            let id = ui.builder.peek().current.id().to_string();
            let Some(character) = ch::load(&library).into_iter().find(|c| c.id() == id) else { return };
            let Some(mut page) = reference_page(&folder, &id, view(), true) else {
                ui.toast("error", "Could not make the folder for reference pictures.");
                return;
            };
            let (w, h) = size();
            if (page.layout.width as u32, page.layout.height as u32) != (w, h) {
                page.layout = p2p_core::comic::presets_for(f64::from(w), f64::from(h)).remove(0);
                if let Err(e) = p2p_core::comic::save_page(&folder, &page) {
                    ui.toast("error", format!("Could not set the picture size: {e}"));
                    return;
                }
            }
            let scope = folder.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
            let style = match &picked {
                Some(saved) => saved.prompt.trim().to_string(),
                None => p2p_core::comic::load_comic(&scope).style.trim().to_string(),
            };
            let prompt = reference_prompt(&character, view(), &style);
            // The picture it was read from first (From a picture…), else its
            // first reference picture.
            let refs: Vec<(String, std::path::PathBuf)> = if follow() { followed_picture(&character, &library, view()).into_iter().collect() } else { Vec::new() };
            let (folder, page_id) = (folder.clone(), page.id().to_string());
            let tries = count().clamp(1, MOST_TRIES);
            dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
                ui.gen.write().batch = Some((1, tries));
                for at in 0..tries {
                    // Cancel lets go of the batch: no more tries.
                    if ui.gen.peek().batch.is_none() {
                        return;
                    }
                    ui.gen.write().batch = Some((at + 1, tries));
                    if !draw_once(ui, &folder, &page_id, &prompt, &setup, &refs).await {
                        break;
                    }
                }
                ui.gen.write().batch = None;
            });
        }
    };
    let mut keep = {
        let (id, folder, library) = (id.clone(), folder.clone(), library.clone());
        move |role: Option<ImageRole>| {
            let Some(render) = chosen() else { return };
            let Some(page) = reference_page(&folder, &id, view(), false) else { return };
            let Some((file, _)) = p2p_core::comic::render_image(&folder, page.id(), &render) else { return };
            let Ok(bytes) = std::fs::read(&file) else { return };
            let Some(character) = ch::load(&library).into_iter().find(|c| c.id() == id) else { return };
            // A free reference slot, unless the profile picture was asked for.
            let role = match role {
                Some(role) => role,
                None => match ch::REFERENCE_SLOTS.into_iter().find(|&n| character.get(&format!("imagePath{n}")).is_empty()) {
                    Some(n) => ImageRole::Reference(n),
                    None => {
                        ui.toast("warning", "This character has four reference pictures. Remove one first, or use this one as the profile picture.");
                        return;
                    }
                },
            };
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "reference.png".into());
            // Named by its view, so a later try follows the right picture.
            if assign_named_image(ui, &id, role, Picked { bytes, name }, Some(VIEWS[view()].0)) {
                ui.builder.write().refresh_urls(&library);
            }
        }
    };
    let mut keep_profile = keep.clone();
    let free_slot = {
        let b = ui.builder.read();
        ch::REFERENCE_SLOTS.into_iter().find(|&n| b.current.get(&format!("imagePath{n}")).is_empty())
    };
    rsx! {
        div { class: "character-reference-maker",
            h4 { "Make a reference picture" }
            p { class: "character-reference-note",
                if has_workflow { "Drawn from the fields on the left, in the style chosen below. An unsaved character is saved first." }
                else { "First, in Style Lab, pick a test and press Use settings for comic: reference pictures are drawn with those settings." }
            }
            div { class: "character-reference-views", role: "group", aria_label: "View",
                for (i, (label, _, _)) in VIEWS.iter().enumerate() {
                    button { key: "{i}", r#type: "button", class: "character-builder-btn character-builder-btn-secondary",
                        aria_pressed: "{view() == i}",
                        onclick: move |_| { view.set(i); chosen.set(None); size.set((VIEWS[i].2.0 as u32, VIEWS[i].2.1 as u32)); },
                        "{label}" }
                }
            }
            div { class: "character-reference-options",
                if has_picture {
                    label { class: "character-keep-picture", title: "The tries are drawn from the character's reference picture as well as its words, when the workflow reads reference pictures (the bundled Ideogram 4.6 art workflow does)",
                        input { id: "referenceFollow", r#type: "checkbox", checked: follow(), onchange: move |e| follow.set(e.checked()) }
                        "Follow its reference picture"
                    }
                }
                label { class: "generate-field", span { "Style" }
                    select { id: "referenceStyle",
                        onchange: move |e| style_pick.set(Some(e.value()).filter(|v| !v.is_empty())),
                        option { value: "", selected: style_pick().is_none(), "This comic's style (Style Lab)" }
                        for saved in saved_styles.iter() {
                            option { key: "{saved.id}", value: "{saved.id}", selected: style_pick().as_deref() == Some(saved.id.as_str()), "{saved.name}" }
                        }
                    }
                }
            }
            div { class: "comic-start-formats character-reference-sizes", role: "radiogroup", aria_label: "Picture size",
                for (name, w, h) in SIZES {
                    button { key: "{name}", r#type: "button", role: "radio",
                        class: if size() == (w, h) { "comic-start-format chosen" } else { "comic-start-format" },
                        aria_checked: "{size() == (w, h)}",
                        onclick: move |_| size.set((w, h)),
                        span { class: "comic-start-shape-box",
                            // Drawn to the picture's shape, inside 64 × 48.
                            span { class: "comic-start-shape", style: "width:{(64.0 * w as f64 / w.max(h) as f64 * 0.75).round()}px;height:{(64.0 * h as f64 / w.max(h) as f64 * 0.75).round()}px" }
                        }
                        span { class: "comic-start-format-name", "{name}" }
                        small { "{w} × {h}" }
                    }
                }
            }
            div { class: "character-reference-run",
                button { r#type: "button", id: "makeReferenceBtn", class: "character-builder-btn character-builder-btn-primary",
                    disabled: busy || !has_workflow,
                    title: if busy { "A picture is being made; wait for it to finish" } else { "" },
                    onclick: make,
                    if busy { {making} } else if count() == 1 { "Make 1 try" } else { "Make {count()} tries" } }
                label { class: "generate-field character-reference-count", title: "How many tries one press of Make draws",
                    span { "Tries" }
                    select { id: "referenceCount", disabled: busy,
                        onchange: move |e| count.set(e.value().parse().unwrap_or(TRIES)),
                        for n in 1..=MOST_TRIES {
                            option { key: "{n}", value: "{n}", selected: count() == n, "{n}" }
                        }
                    }
                }
                if busy {
                    button { r#type: "button", id: "referenceCancelBtn", class: "character-builder-btn character-builder-btn-secondary",
                        title: "Stop this try and make no more",
                        onclick: move |_| crate::generate::cancel(ui),
                        Icon { name: "square" }
                        " Cancel" }
                }
            }
            if !tries.is_empty() {
                div { class: "character-reference-tries",
                    for (render, src) in tries {
                        button { key: "{render}", r#type: "button",
                            class: if chosen().as_deref() == Some(render.as_str()) { "character-reference-try chosen" } else { "character-reference-try" },
                            title: "Show this try full size; it stays chosen for Keep, Use or Delete",
                            // Shown full size to check it, and chosen for the
                            // buttons below.
                            onclick: { let (render, src) = (render.clone(), src.clone()); move |_| {
                                chosen.set(Some(render.clone()));
                                ui.viewer.set(Some(crate::images::Viewer {
                                    title: "Reference try".into(), alt: "A try".into(), path: String::new(), src: Some(src.clone()) }));
                            } },
                            img { src: "{src}", alt: "A try" }
                        }
                    }
                }
                div { class: "character-reference-run",
                    button { r#type: "button", class: "character-builder-btn character-builder-btn-secondary",
                        disabled: chosen().is_none(),
                        onclick: move |_| keep(None),
                        match free_slot { Some(n) => format!("Keep as reference {}", n - 1), None => "Keep as reference".to_string() } }
                    button { r#type: "button", class: "character-builder-btn character-builder-btn-secondary",
                        disabled: chosen().is_none(),
                        onclick: move |_| keep_profile(Some(ImageRole::Display)),
                        "Use as profile picture" }
                    button { r#type: "button", id: "referenceDeleteBtn", class: "character-builder-btn character-builder-btn-secondary",
                        disabled: chosen().is_none(),
                        title: "Delete the chosen try",
                        onclick: delete_try,
                        "Delete" }
                }
            }
        }
    }
}
