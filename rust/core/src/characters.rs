//! Characters (src/utils/characterBuilder.js): one JSON file each in
//! `snippets/characters/`, a snippet whose `characterData` holds the form.

use crate::store::{now_ms, Store};
use serde_json::{json, Map, Value};
use std::io::{self, Result};
use std::path::Path;

/// The editor's fields, in getCharacterFromForm's order; ears and tail
/// (animal people, fantasy races) came later, so they are last, then body
/// (skin, build, height), which the image models need to draw the person.
pub const FIELDS: [&str; 15] = [
    "name",
    "gender",
    "age",
    "hair",
    "eyes",
    "clothing",
    "style",
    "personality",
    "genitals",
    "tags",
    "ears",
    "tail",
    "body",
    // The @ name shots use for the character ("@dex"); blank: the first name.
    "handle",
    // Build and figure (slim, plump, wide hips), apart from what the body is.
    "bodyType",
];

/// The editor's values, in FIELDS order.
pub type Form = [String; 15];

/// A field answered with "none", "human" or the like says there is nothing
/// to draw: in a prompt the word itself would be drawn ("none" became a
/// sign, "human" a second person).
pub fn says_nothing(value: &str) -> bool {
    matches!(value.trim().to_lowercase().trim_end_matches('.'), "" | "none" | "no" | "n/a" | "na" | "-" | "nothing" | "human" | "normal" | "regular" | "no tail" | "no ears" | "human ears")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Character {
    /// characterData as loaded, `filePath` set to "snippets/characters/<file>".
    pub data: Map<String, Value>,
}

impl Character {
    pub fn get(&self, key: &str) -> &str {
        text(&self.data, key)
    }

    pub fn id(&self) -> &str {
        self.get("id")
    }

    /// An empty project id puts the character in the shared library.
    pub fn project_id(&self) -> &str {
        self.get("projectId")
    }

    pub fn set_project_id(&mut self, id: &str) {
        if id.is_empty() {
            self.data.remove("projectId");
        } else {
            self.data.insert("projectId".into(), json!(id));
        }
    }

    pub fn display_image_path(&self) -> &str {
        self.get("imagePath1")
    }

    /// The first reference picture's path ("" with none).
    pub fn reference_sheet_path(&self) -> &str {
        self.references().first().map_or("", |r| self.get(&format!("imagePath{}", r.slot)))
    }

    /// The first reference picture whose file is there: what a use that
    /// is not told which one takes.
    pub fn reference_sheet_file(&self, library: &Path) -> Option<std::path::PathBuf> {
        self.references().iter().find_map(|r| self.reference_file(library, r.slot))
    }

    /// The reference pictures it has, in slot order (2 to 5), with their
    /// names. Slot 2 is the one older characters call their reference sheet.
    pub fn references(&self) -> Vec<RefPicture> {
        REFERENCE_SLOTS.into_iter().filter_map(|slot| {
            let path = self.get(&format!("imagePath{slot}"));
            (!path.is_empty()).then(|| RefPicture { slot, name: self.reference_name(slot), path: path.to_string() })
        }).collect()
    }

    /// A reference slot's name, or "Reference N" when it has none.
    pub fn reference_name(&self, slot: u8) -> String {
        match self.get(&format!("imageName{slot}")).trim() {
            "" => format!("Reference picture {}", slot - 1),
            name => name.to_string(),
        }
    }

    /// The file of the picture in `slot` (1 the display picture, 2-5 the
    /// references), when it is there.
    pub fn reference_file(&self, library: &Path, slot: u8) -> Option<std::path::PathBuf> {
        let path = self.get(&format!("imagePath{slot}"));
        (!path.is_empty()).then(|| image_file(library, path)).flatten().filter(|file| file.is_file())
    }

    /// generateCharacterDescription: gender, age, style.
    pub fn description(&self) -> String {
        let parts: Vec<&str> = ["gender", "age", "style"]
            .iter()
            .map(|k| self.get(k))
            .filter(|v| !v.is_empty())
            .collect();
        if parts.is_empty() {
            "No details set".into()
        } else {
            parts.join(", ")
        }
    }

    /// populateEditor: the fields, "" for any not set.
    pub fn form(&self) -> Form {
        FIELDS.map(|k| self.get(k).to_string())
    }
}

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or("")
}

/// loadCharacters: every `.json` in `snippets/characters/` (made if
/// missing), in directory order. New files hold the character under
/// `characterData`; older ones are the character itself. A file that does
/// not parse is skipped.
pub fn load(data: &Path) -> Vec<Character> {
    load_reporting(data, &mut Vec::new())
}

/// `load`, with each file it skipped (and why) added to `skipped`, for the
/// Character Builder to tell the user.
pub fn load_reporting(data: &Path, skipped: &mut Vec<String>) -> Vec<Character> {
    let dir = data.join("snippets").join("characters");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        skipped.push(format!("the characters folder: {e}"));
    }
    // A character moved into a folder of its own under characters/ (in the
    // library) is still a character: its folders are read too, all but
    // images/. There a snippet that is not a character is passed over.
    let mut files = Vec::new();
    let mut folders = vec![(dir.clone(), String::new())];
    while let Some((folder, rel)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && !(rel.is_empty() && name == "images") {
                folders.push((entry.path(), format!("{rel}{name}/")));
            } else if kind.is_file() && name.ends_with(".json") {
                files.push((entry.path(), format!("{rel}{name}"), !rel.is_empty()));
            }
        }
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    let mut out = Vec::new();
    for (path, name, nested) in files {
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
        let mut data = match parsed {
            Ok(Value::Object(map)) if nested && map.get("type") != Some(&json!("character")) => continue,
            Ok(Value::Object(mut map)) => match map.remove("characterData") {
                Some(Value::Object(c)) if map.get("type") == Some(&json!("character")) => c,
                Some(c) => {
                    map.insert("characterData".into(), c);
                    map
                }
                None => map,
            },
            Ok(_) => {
                skipped.push(format!("{name}: not a character"));
                continue;
            }
            Err(e) => {
                skipped.push(format!("{name}: {e}"));
                continue;
            }
        };
        data.insert(
            "filePath".into(),
            json!(format!("snippets/characters/{name}")),
        );
        out.push(Character { data });
    }
    out
}

/// The lines of a character sheet as the Assistant writes one, in order:
/// (label, FIELDS index). The private field is never among them.
const SHEET: [(&str, usize); 14] = [
    ("Name", 0), ("@ name", 13), ("Gender", 1), ("Age", 2), ("Body", 12), ("Body type", 14), ("Hair", 3), ("Eyes", 4),
    ("Ears", 10), ("Tail", 11), ("Clothing", 5), ("Style", 6), ("Personality", 7), ("Tags", 9),
];

/// The FIELDS index a sheet line's label stands for, with the other words
/// a model uses for it. None for a label that is not a field, and for the
/// private one: that is filled by the user only.
fn sheet_field(label: &str) -> Option<usize> {
    let label = label.trim().trim_start_matches(['-', '*', ' ']).trim_end_matches('*').trim().to_lowercase();
    Some(match label.as_str() {
        "name" | "full name" => 0,
        "@ name" | "@name" | "@" | "handle" | "at name" | "short name" => 13,
        "gender" | "sex" => 1,
        "age" => 2,
        "body" | "species" | "kind" | "what they are" | "appearance" => 12,
        "body type" | "build" | "figure" | "body shape" | "physique" => 14,
        "hair" | "fur" => 3,
        "eyes" => 4,
        "ears" => 10,
        "tail" => 11,
        "clothing" | "clothes" | "outfit" | "usual outfit" | "wears" => 5,
        "style" | "style or theme" | "theme" => 6,
        "personality" => 7,
        "tags" => 9,
        _ => return None,
    })
}

/// A character written as "Label: value" lines (the Assistant's sheet) as
/// the editor's form. `name` is used when the sheet has no Name line. Lines
/// that are not a field, and a private one, are passed over.
pub fn form_from_sheet(name: &str, sheet: &str) -> Form {
    let mut form = sheet_lines(name, sheet);
    // "Clothing: none" for an animal, "Hair: none" for a robot: the field
    // is left empty, as one filled by hand would be (the prompt drops
    // them anyway). The name and @ name are kept as written.
    for (i, value) in form.iter_mut().enumerate() {
        if i != 0 && i != 13 && says_nothing(value) {
            value.clear();
        }
    }
    form
}

/// A picture file's width and height, read from its header.
pub fn picture_size(file: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(file).ok()
}

/// What a vision model read from a picture, as the editor's fields: the
/// sheet's lines, and its Chest line in the private field (the user asked
/// for it there, 2026-12-20; a sheet never fills that field otherwise).
pub fn picture_form(answer_block: &str) -> Form {
    let mut form = form_from_sheet("", answer_block);
    let chest = answer_block.lines().find_map(|l| {
        let (label, value) = l.split_once(':')?;
        let label = label.trim().trim_start_matches(['-', '*', ' ']).trim_end_matches('*').trim().to_lowercase();
        (label == "chest" || label == "bust").then(|| value.trim())
    });
    if let Some(chest) = chest.filter(|c| !c.is_empty() && !says_nothing(c)) {
        form[8] = if chest.to_lowercase().contains("chest") || chest.to_lowercase().contains("breast") || chest.to_lowercase().contains("bust") {
            chest.to_string()
        } else {
            format!("{chest} chest")
        };
    }
    form
}

/// Put a character read from a picture into the editor's fields. The name
/// only when none is typed. On a saved character
/// only empty fields are filled, so its description is not written over;
/// on a new one every field the picture gave replaces what is there.
pub fn fill_from_picture(form: &mut Form, read: &Form, saved: bool) {
    for (i, value) in read.iter().enumerate() {
        let value = value.trim();
        let keep = value.is_empty() || (i == 0 && !form[0].trim().is_empty()) || (saved && !form[i].trim().is_empty());
        if !keep {
            form[i] = value.to_string();
        }
    }
}

/// The sheet's lines as written, "none" included: a change to "none"
/// says something.
pub fn sheet_lines(name: &str, sheet: &str) -> Form {
    let mut form: Form = Default::default();
    for line in sheet.lines() {
        let Some((label, value)) = line.split_once(':') else { continue };
        if let Some(i) = sheet_field(label) {
            form[i] = value.trim().trim_matches(['"', '\u{201c}', '\u{201d}']).trim().to_string();
        }
    }
    if form[0].is_empty() {
        form[0] = name.trim().to_string();
    }
    form[13] = form[13].trim().trim_start_matches('@').to_string();
    form
}

/// The sheet lines that say something of `form`, as `form_from_sheet` reads them.
pub fn sheet_of(form: &Form) -> String {
    SHEET.iter().filter(|(_, i)| !form[*i].trim().is_empty())
        .map(|(label, i)| format!("{label}: {}", form[*i].trim()))
        .collect::<Vec<_>>().join("\n")
}

/// What a change sheet (only the lines that change, "Hair: short and
/// grey") does to `c`: each line it changes as (label, old, new), and the
/// character's form with them in. The name, @ name and private details
/// are never changed this way.
pub fn changed(c: &Character, sheet: &str) -> (Vec<(&'static str, String, String)>, Form) {
    let given = sheet_lines("", sheet);
    let mut form = c.form();
    let mut lines = Vec::new();
    for (label, i) in SHEET {
        let new = given[i].trim();
        if i == 0 || i == 13 || new.is_empty() || new == form[i].trim() {
            continue;
        }
        lines.push((label, form[i].trim().to_string(), new.to_string()));
        form[i] = new.to_string();
    }
    (lines, form)
}

/// How many fields a sheet fills besides the name and the @ name: a sheet
/// with none says nothing that can be drawn.
pub fn described(form: &Form) -> usize {
    SHEET.iter().filter(|(_, i)| *i != 0 && *i != 13 && !form[*i].trim().is_empty()).count()
}

/// The @ name a form would give its character.
pub fn handle_of_form(form: &Form) -> String {
    handle_of(&form[13], &form[0])
}

/// Comma-split tags, trimmed, empties dropped.
fn tag_list(tags: &str) -> Vec<&str> {
    tags.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect()
}

/// generateCharacterPrompt: what can be drawn, in order: gender, age,
/// body, hair, eyes, ears, tail, clothing, style, genitals, then the tags.
/// The name and the personality are left out (a model draws words, not a
/// temper), and so is a field that says there is nothing ("none").
pub fn prompt(form: &Form) -> String {
    let mut parts: Vec<&str> = [1, 2, 12, 14, 3, 4, 10, 11, 5, 6, 8].iter().map(|&i| form[i].trim())
        .filter(|v| !says_nothing(v))
        .collect();
    parts.extend(tag_list(&form[9]));
    parts.join(", ")
}

/// createNewCharacter: a fresh id, every field empty.
pub fn new_character() -> Character {
    let at = now_ms();
    let mut data = Map::new();
    data.insert("id".into(), json!(format!("char_{at}_{}", random_suffix())));
    for k in [
        "name",
        "gender",
        "age",
        "hair",
        "eyes",
        "clothing",
        "style",
        "personality",
        "tags",
    ] {
        data.insert(k.into(), json!(""));
    }
    data.insert("created".into(), json!(at));
    data.insert("modified".into(), json!(at));
    Character { data }
}

/// Math.random().toString(36).substr(2, 9): nine base-36 digits.
fn random_suffix() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i64(now_ms());
    let mut n = h.finish();
    (0..9)
        .map(|_| {
            let d = (n % 36) as u32;
            n /= 36;
            char::from_digit(d, 36).unwrap()
        })
        .collect()
}

/// saveCharacter's refusals: no name, or the name of another saved one.
pub fn check_save(form: &Form, id: &str, saved: &[Character]) -> std::result::Result<(), String> {
    let name = form[0].trim();
    if name.is_empty() {
        return Err("Please enter a character name before adding the character".into());
    }
    if saved
        .iter()
        .any(|c| c.get("name") == name && c.id() != id && !c.get("filePath").is_empty())
    {
        return Err(format!(
            "Character \"{name}\" already exists! Use \"Update Character\" to modify it, or choose a different name."
        ));
    }
    // Two characters with one @ name: a shot could not say which is drawn.
    let mine = handle_of(&form[13], name);
    if let Some(other) = saved.iter().find(|c| c.id() != id && !c.get("filePath").is_empty() && handle(c) == mine) {
        return Err(format!("@{mine} is already the @ name of {}. Give this character its own in @ name.", other.get("name").trim()));
    }
    Ok(())
}

/// The @ name shots use for a character, without the @: its own, else its
/// first name; lower case, letters, digits, _ and - only.
/// A saved character renamed with no @ name of its own keeps the one its
/// shots use: "Mira" renamed "Mira Hale" stays @mira, and "Pip" renamed
/// "Pippa" stays @pip, not a new @pippa that no shot names (B7). The @ name
/// box shows it and can change it.
pub fn keep_handle(c: &Character, form: &mut Form) {
    if c.get("filePath").is_empty() || !form[13].trim().is_empty() {
        return;
    }
    let was = handle(c);
    if !was.is_empty() && handle_of("", &form[0]) != was {
        form[13] = was;
    }
}

pub fn handle(c: &Character) -> String {
    handle_of(c.get("handle"), c.get("name"))
}

fn handle_of(own: &str, name: &str) -> String {
    let own = own.trim().trim_start_matches('@');
    // "The Choir" is @choir and "Dr Mira Hale" @mira, not @the and @dr.
    let first = || {
        let words: Vec<&str> = name.split_whitespace().collect();
        words.iter().find(|word| !not_a_name(word)).or(words.first()).copied().unwrap_or_default()
    };
    let base = if own.is_empty() { first() } else { own };
    base.chars().filter(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '-').collect::<String>().to_lowercase()
}

/// The name typed into the editor. On a character never saved the @ name
/// follows it while the user has not typed one of their own ("June Marlow"
/// fills @june); a saved one keeps its @ name, which its pages use.
pub fn type_name(form: &mut Form, name: String, saved: bool) {
    let own = form[13].trim().trim_start_matches('@');
    if !saved && (own.is_empty() || own == handle_of("", &form[0])) {
        form[13] = handle_of("", &name);
    }
    form[0] = name;
}

/// Words in a name that nobody is called by: "The" of "The Choir", a title.
pub const NOT_A_NAME: &[&str] = &["the", "and", "of", "von", "van", "der", "de", "la", "le", "dr", "mr", "mrs", "ms", "miss", "sir", "lady", "lord", "captain", "doctor", "agent", "officer"];

fn not_a_name(word: &str) -> bool {
    NOT_A_NAME.contains(&word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str())
}

/// `text` with the people it names written by @ name: "Mira Hale", "Mira"
/// and "Mira's" become "@mira" and "@mira's". A name counts where it starts
/// with a capital, as names do ("a black cat" is not Rose Black), and a
/// part of a name that two characters share names neither. What is already
/// an @ name stays.
pub fn by_handle(text: &str, people: &[Character]) -> String {
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    // (the name or part of it, lower case; the @ name; whether it is the whole name)
    let mut names: Vec<(Vec<char>, String, bool)> = Vec::new();
    for c in people {
        let (handle, name) = (handle(c), c.get("name").trim());
        if handle.is_empty() || name.is_empty() {
            continue;
        }
        names.push((name.chars().map(lower).collect(), handle.clone(), true));
        let parts: Vec<&str> = name.split_whitespace().collect();
        if parts.len() > 1 {
            for part in parts {
                let part = part.trim_matches(|c: char| !c.is_alphanumeric());
                if part.chars().count() >= 3 && !not_a_name(part) {
                    names.push((part.chars().map(lower).collect(), handle.clone(), false));
                }
            }
        }
    }
    // A whole name wins over a part of another's; a part two people share is nobody's.
    let whole: Vec<Vec<char>> = names.iter().filter(|n| n.2).map(|n| n.0.clone()).collect();
    let shared: Vec<Vec<char>> = names.iter().filter(|n| !n.2)
        .filter(|n| names.iter().any(|o| !o.2 && o.0 == n.0 && o.1 != n.1))
        .map(|n| n.0.clone()).collect();
    names.retain(|n| n.2 || (!whole.contains(&n.0) && !shared.contains(&n.0)));
    names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let starts = chars[at].is_uppercase() && (at == 0 || !(chars[at - 1].is_alphanumeric() || chars[at - 1] == '@'));
        let found = starts.then(|| names.iter().find(|(name, ..)| {
            let end = at + name.len();
            end <= chars.len()
                && chars[at..end].iter().zip(name).all(|(a, b)| lower(*a) == *b)
                && !chars.get(end).is_some_and(|c| c.is_alphanumeric())
        })).flatten();
        match found {
            Some((name, handle, _)) => {
                out.push('@');
                out.push_str(handle);
                at += name.len();
            }
            None => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}

/// The @ names written in a text, without the @, lower case, in order. An
/// @ inside a word (an e-mail address) is not one.
pub fn mentions(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    for (at, &c) in chars.iter().enumerate() {
        if c != '@' || at > 0 && chars[at - 1].is_alphanumeric() {
            continue;
        }
        let name: String = chars[at + 1..].iter().take_while(|ch| ch.is_alphanumeric() || **ch == '_' || **ch == '-').collect();
        let name = name.trim_end_matches('-').to_lowercase();
        if !name.is_empty() && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// The characters a text names by @ name, and the @ names nobody has.
pub fn mentioned<'a>(text: &str, people: &'a [Character]) -> (Vec<&'a Character>, Vec<String>) {
    let (mut known, mut unknown) = (Vec::new(), Vec::new());
    for name in mentions(text) {
        match people.iter().find(|c| handle(c) == name) {
            Some(c) => known.push(c),
            None => unknown.push(name),
        }
    }
    (known, unknown)
}

/// The text as a model reads it: each known @ name becomes the character's
/// name ("@dex" -> "Dex Okafor"); an unknown one loses its @.
pub fn spoken(text: &str, people: &[Character]) -> String {
    if !text.contains('@') {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c == '@' && (at == 0 || !chars[at - 1].is_alphanumeric()) {
            let word: String = chars[at + 1..].iter().take_while(|ch| ch.is_alphanumeric() || **ch == '_' || **ch == '-').collect();
            let word = word.trim_end_matches('-').to_string();
            if !word.is_empty() {
                let lower = word.to_lowercase();
                match people.iter().find(|p| handle(p) == lower) {
                    Some(p) if !p.get("name").trim().is_empty() => {
                        // "the @choir" is "the Choir", not "the The Choir".
                        let name = p.get("name").trim();
                        let said = name.split_once(' ').filter(|(first, _)| not_a_name(first) && out.to_lowercase().ends_with(&format!("{} ", first.to_lowercase())));
                        out.push_str(said.map_or(name, |(_, rest)| rest.trim_start()));
                    }
                    _ => out.push_str(&word),
                }
                at += 1 + word.chars().count();
                continue;
            }
        }
        out.push(c);
        at += 1;
    }
    out
}

/// `name.replace(/[^a-zA-Z0-9\s-]/g, '').trim() || 'character'`.
fn safe_name(name: &str) -> String {
    let js_space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let kept: String = name
        .chars()
        .filter(|&c| c.is_ascii_alphanumeric() || c == '-' || js_space(c))
        .collect();
    let kept = kept.trim_matches(js_space);
    if kept.is_empty() {
        "character".into()
    } else {
        kept.into()
    }
}

/// A picked reference image not yet saved: its bytes and file name.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub bytes: Vec<u8>,
    pub name: String,
}

/// The picture slots: 1 the display (profile) picture, 2 to 5 up to four
/// reference pictures (outfits, looks for other scenes), each with a name.
pub const SLOTS: usize = 5;
pub const REFERENCE_SLOTS: [u8; 4] = [2, 3, 4, 5];

/// One of a character's reference pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct RefPicture {
    /// 2 to 5: `imagePath<slot>`, `imageName<slot>`.
    pub slot: u8,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImageRole {
    Display,
    /// A reference picture slot, 2 to 5.
    Reference(u8),
}

impl ImageRole {
    fn key(self) -> String {
        match self {
            Self::Display => "imagePath1".into(),
            Self::Reference(slot) => format!("imagePath{slot}"),
        }
    }

    pub fn path(self, character: &Character) -> &str {
        character.get(&self.key())
    }
}

/// Assign a generated image to a saved character without changing the other
/// slot. A new filename keeps the old image available until the save succeeds.
pub fn assign_image(data: &Path, character: &Character, role: ImageRole, image: &Picked) -> Result<Character> {
    use std::io::Write;

    let ext = image.name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or_default();
    if character.get("filePath").is_empty() || image.bytes.is_empty()
        || ext.is_empty() || ext.len() > 8 || !ext.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "A saved character and a valid image are required."));
    }
    let rel = format!("snippets/characters/images/assigned_{}.{ext}", random_suffix());
    let file = data.join(&rel);
    std::fs::create_dir_all(data.join("snippets/characters/images"))?;
    let mut output = std::fs::OpenOptions::new().create_new(true).write(true).open(&file)?;
    let written = output.write_all(&image.bytes);
    drop(output);
    let result = written.and_then(|()| {
        let mut updated = character.clone();
        updated.data.insert(role.key(), json!(rel));
        save(data, &mut updated, &character.form(), &[None, None])?;
        Ok(updated)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(file);
    }
    result
}

/// `file.name.split('.').pop()`.
fn extension(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or("")
}

/// Where a character's `imagePathN` (relative to the data folder) is.
/// None for a path that leaves the data folder.
pub fn image_file(data: &Path, rel: &str) -> Option<std::path::PathBuf> {
    let mut out = data.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty()) {
        match Path::new(part).components().next() {
            Some(std::path::Component::Normal(_)) if !part.contains(':') => out.push(part),
            _ => return None,
        }
    }
    Some(out)
}

/// The snippet file for `c`: name, text, tags, type, created, modified,
/// characterData.
fn snippet(c: &Map<String, Value>, name: &str, created: Value, modified: i64) -> Value {
    let form = Character { data: c.clone() }.form();
    let mut tags = vec!["character".to_string()];
    let trimmed = form[0].trim();
    if !trimmed.is_empty() {
        tags.push(trimmed.into());
    }
    tags.extend(tag_list(&form[9]).into_iter().map(String::from));
    json!({
        "name": name,
        "text": prompt(&form),
        "tags": tags,
        "type": "character",
        "created": created,
        "modified": modified,
        "characterData": c,
    })
}

/// The path relative to `snippets/` of a "snippets/..." filePath.
fn snippet_rel(file: &str) -> Result<String> {
    file.strip_prefix("snippets/")
        .map(String::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "character file outside snippets/",
            )
        })
}

/// saveCharacter after its checks: the form into the character, a file
/// path for a new one, the picked images written as
/// `images/<id>_<slot>.<ext>`, and the snippet file. Returns the path
/// relative to `snippets/`.
pub fn save(
    data: &Path,
    character: &mut Character,
    form: &Form,
    images: &[Option<Picked>],
) -> Result<String> {
    let at = now_ms();
    let c = &mut character.data;
    for (k, v) in FIELDS.iter().zip(form) {
        // No @ name of its own: none written, the first name stands. An empty
        // body type is not written either (older files have none).
        if (*k == "handle" || *k == "bodyType") && v.trim().is_empty() {
            c.remove(*k);
            continue;
        }
        c.insert((*k).into(), json!(v));
    }
    c.insert("modified".into(), json!(at));
    if text(c, "filePath").is_empty() {
        let file = format!("{}_{}.json", safe_name(text(c, "name")), text(c, "id"));
        c.insert(
            "filePath".into(),
            json!(format!("snippets/characters/{file}")),
        );
    }
    let rel = snippet_rel(text(c, "filePath"))?;
    let images_dir = data.join("snippets").join("characters").join("images");
    for (slot, picked) in images.iter().enumerate() {
        let Some(p) = picked else { continue };
        let file = format!("{}_{}.{}", text(c, "id"), slot + 1, extension(&p.name));
        // A picture that cannot be written fails the save, so the user is
        // told and can try again (Electron logged it and said "saved").
        std::fs::create_dir_all(&images_dir)?;
        match image_file(data, &format!("snippets/characters/images/{file}")) {
            Some(path) => Store::write_file(&path, &p.bytes)
                .map_err(|e| io::Error::new(e.kind(), format!("picture {} could not be saved: {e}", slot + 1)))?,
            None => return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad image name")),
        }
        c.insert(
            format!("imagePath{}", slot + 1),
            json!(format!("snippets/characters/images/{file}")),
        );
    }
    let created = match c.get("created") {
        Some(v)
            if v.as_f64().is_some_and(|n| n != 0.0)
                || v.as_str().is_some_and(|s| !s.is_empty()) =>
        {
            v.clone()
        }
        _ => json!(at),
    };
    let name = if form[0].is_empty() {
        "Character"
    } else {
        form[0].as_str()
    };
    let snippet = snippet(c, name, created, at);
    let store = Store::new(data);
    Store::write_json(&store.resolve(&rel)?, &snippet)?;
    Ok(rel)
}

/// generateDuplicateName: "<base>_<n+1>" (two digits at least) after any
/// "_<n>" the name ends with, the first not already taken.
pub fn duplicate_name(name: &str, taken: &[&str]) -> String {
    // /^(.+?)(_(\d+))?$/: the shortest base that leaves "_<digits>" or nothing.
    let split = name
        .char_indices()
        .skip(1)
        .filter(|&(i, ch)| {
            ch == '_' && name.len() > i + 1 && name[i + 1..].bytes().all(|b| b.is_ascii_digit())
        })
        .map(|(i, _)| i)
        .next();
    let (base, mut n) = match (name.is_empty(), split) {
        (true, _) => (name, 0u64),
        (false, Some(i)) => (
            &name[..i],
            name[i + 1..].parse::<u64>().unwrap_or(u64::MAX - 1),
        ),
        (false, None) => (name, 0),
    };
    loop {
        n += 1;
        let candidate = format!("{base}_{n:02}");
        if !taken.contains(&candidate.as_str()) {
            return candidate;
        }
    }
}

/// duplicateCharacter: a copy under a new id and name, its images copied
/// to `images/<new id>_<slot>.<ext>` (Electron's copy mangles them), saved
/// as `characters/<name>_copy_<ms>_<suffix>.json`.
pub fn duplicate(data: &Path, original: &Character, taken: &[&str]) -> Result<Character> {
    let at = now_ms();
    let fresh = new_character();
    let id = fresh.id().to_string();
    let name = duplicate_name(original.get("name"), taken);
    // Characters a Windows file name cannot hold become "_".
    let file_name: String = original
        .get("name")
        .chars()
        .map(|ch| {
            if "<>:\"/\\|?*".contains(ch) || ch.is_control() {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let file = format!(
        "snippets/characters/{file_name}_copy_{at}_{}.json",
        random_suffix()
    );
    let mut c = original.data.clone();
    c.insert("id".into(), json!(id));
    c.insert("name".into(), json!(name));
    // A copy takes an @ name of its own ("mira2"): with the original's, a
    // shot could not say which of the two is drawn.
    let taken: Vec<String> = load(data).iter().map(handle).collect();
    let base = handle_of("", &name);
    let own = (2..).map(|n| format!("{base}{n}")).find(|h| !taken.contains(h)).unwrap_or_default();
    c.insert("handle".into(), json!(if taken.contains(&base) { own } else { String::new() }));
    c.insert("filePath".into(), json!(file));
    c.insert("created".into(), json!(at));
    c.insert("modified".into(), json!(at));
    for slot in 1..=SLOTS {
        c.insert(format!("imagePath{slot}"), Value::Null);
    }
    for slot in 1..=SLOTS {
        let old = original.get(&format!("imagePath{slot}")).to_string();
        if old.is_empty() {
            continue;
        }
        let new = format!("snippets/characters/images/{id}_{slot}.{}", extension(&old));
        let copied = match (image_file(data, &old), image_file(data, &new)) {
            (Some(from), Some(to)) => std::fs::copy(from, to).map(|_| ()),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bad image path",
            )),
        };
        match copied {
            Ok(()) => {
                c.insert(format!("imagePath{slot}"), json!(new));
            }
            Err(e) => eprintln!("Failed to copy image {slot}: {e}"),
        }
    }
    let rel = snippet_rel(&file)?;
    let snippet = snippet(&c, &name, json!(at), at);
    let store = Store::new(data);
    Store::write_json(&store.resolve(&rel)?, &snippet)?;
    Ok(Character { data: c })
}

/// deleteCharacter's file delete (its images stay, as in Electron).
pub fn delete(data: &Path, c: &Character) -> Result<()> {
    let rel = snippet_rel(c.get("filePath"))?;
    std::fs::remove_file(Store::new(data).resolve(&rel)?)
}

/// deleteImage: true if the file was removed.
pub fn delete_image(data: &Path, rel: &str) -> bool {
    image_file(data, rel).is_some_and(|p| std::fs::remove_file(p).is_ok())
}

/// generateMarkdown; `date` is YYYY-MM-DD.
pub fn markdown(form: &Form, date: &str) -> String {
    let name = if form[0].is_empty() {
        "Unnamed Character"
    } else {
        &form[0]
    };
    let mut md = format!("# {name}\n\n*Generated on {date}*\n\n## Character Prompt\n\n```\n{}\n```\n\n## Character Details\n\n", prompt(form));
    let labels = [
        "Gender",
        "Age",
        "Hair",
        "Eyes",
        "Clothing",
        "Style",
        "Personality",
        "Genitals",
        "Tags",
        "Ears",
        "Tail",
        "Body",
        "@ name",
        "Body type",
    ];
    for (label, value) in labels.iter().zip(&form[1..]) {
        if !value.is_empty() {
            md.push_str(&format!("- **{label}:** {value}\n"));
        }
    }
    md.push_str("\n---\n\n*Exported from PromptWaffel Character Builder*\n");
    md
}

#[cfg(test)]
mod sheet_tests {
    use super::*;

    #[test]
    fn a_picture_fills_a_new_character_and_only_gaps_of_a_saved_one() {
        let mut read: Form = Default::default();
        read[0] = "Pip".into();
        read[3] = "short ginger fur".into();
        read[5] = "red scarf".into();
        read[8] = "large chest".into();
        let mut new: Form = Default::default();
        new[0] = "Marmalade".into();
        new[5] = "blue coat".into();
        fill_from_picture(&mut new, &read, false);
        assert_eq!((new[0].as_str(), new[3].as_str(), new[5].as_str(), new[8].as_str()), ("Marmalade", "short ginger fur", "red scarf", "large chest"));
        let mut saved: Form = Default::default();
        saved[5] = "blue coat".into();
        fill_from_picture(&mut saved, &read, true);
        assert_eq!((saved[0].as_str(), saved[3].as_str(), saved[5].as_str()), ("Pip", "short ginger fur", "blue coat"));
    }

    #[test]
    fn a_picture_answer_gives_body_type_and_chest() {
        let form = picture_form("Gender: female\nBody: pale skin\nBody type: plump, wide hips, thick thighs\nChest: very large\nClothing: black hoodie");
        assert_eq!((form[12].as_str(), form[14].as_str(), form[8].as_str()), ("pale skin", "plump, wide hips, thick thighs", "very large chest"));
        assert_eq!(picture_form("Bust: large breasts")[8], "large breasts");
        assert_eq!(picture_form("Chest: none\nBuild: stocky")[8], "");
        assert_eq!(picture_form("Build: stocky")[14], "stocky", "Build is the body type");
        // A sheet from the Assistant never fills the private field.
        assert_eq!(form_from_sheet("", "Chest: large")[8], "");
    }

    #[test]
    fn a_new_name_fills_the_at_name_until_one_is_typed() {
        let mut form: Form = Default::default();
        for typed in ["J", "Ju", "June", "June Marlow"] {
            type_name(&mut form, typed.into(), false);
        }
        assert_eq!(form[13], "june");
        type_name(&mut form, "The Choir".into(), false);
        assert_eq!(form[13], "choir", "The is passed over");
        type_name(&mut form, String::new(), false);
        assert_eq!(form[13], "", "no name, no @ name");
        form[13] = "@juju".into();
        type_name(&mut form, "June Marlow".into(), false);
        assert_eq!(form[13], "@juju", "one typed by the user stays");
        let mut saved: Form = Default::default();
        saved[0] = "June".into();
        type_name(&mut saved, "Juniper".into(), true);
        assert_eq!(saved[13], "", "a saved character keeps its @ name");
    }

    #[test]
    fn a_renamed_character_keeps_its_at_name() {
        let mut pip = Character::default();
        pip.data.insert("name".into(), json!("Pip"));
        let mut form = pip.form();
        form[0] = "Pippa".into();
        keep_handle(&pip, &mut form);
        assert_eq!(form[13], "", "never saved: nothing to keep");
        pip.data.insert("filePath".into(), json!("snippets/characters/Pip_1.json"));
        keep_handle(&pip, &mut form);
        assert_eq!(form[13], "pip");
        let mut same = pip.form();
        same[0] = "Pip Lark".into();
        keep_handle(&pip, &mut same);
        assert_eq!(same[13], "", "the @ name it would have is the same");
    }

    #[test]
    fn a_sheet_reads_as_the_editor_form_and_back() {
        let form = form_from_sheet("Rusty", "Name: Rusty\n@ name: @rusty\n- **Species**: small copper robot dog\nOutfit: a red collar\nGenitals: anything\nMood: cheerful\nEyes: \"glowing blue\"");
        assert_eq!((form[0].as_str(), form[13].as_str(), form[12].as_str(), form[5].as_str(), form[4].as_str()),
            ("Rusty", "rusty", "small copper robot dog", "a red collar", "glowing blue"));
        // The private field is the user's to fill; a label that is not a field is passed over.
        assert!(form[8].is_empty() && form[7].is_empty());
        assert_eq!(described(&form), 3);
        assert_eq!(form_from_sheet("", &sheet_of(&form)), form);
        // No Name line: the step line's name; no @ name: the first name.
        let june = form_from_sheet("June Marlow", "Age: 9");
        assert_eq!((june[0].as_str(), handle_of_form(&june).as_str()), ("June Marlow", "june"));
        // "none" for an animal's clothes leaves the field empty; a change
        // to "none" is still read.
        let fox = form_from_sheet("Pip", "Clothing: none\nHair: n/a\nBody: a small red fox");
        assert!(fox[5].is_empty() && fox[3].is_empty() && !fox[12].is_empty(), "{fox:?}");
        assert_eq!(sheet_lines("", "Clothing: none")[5], "none");
    }
}
