//! `app-state.json`: the tour flag, the Settings dialog's choices, the
//! pane widths and other small settings.

use crate::store::Store;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StartupState {
    /// `tutorial.comicTutorialShown`: the tour has been shown.
    pub comic_tutorial_shown: bool,
}

/// `app-state.json` in the data folder.
pub(crate) fn app_state_path(data: &Path) -> PathBuf {
    data.join("app-state.json")
}

pub fn load_startup_state(data: &Path) -> StartupState {
    let v: Value = std::fs::read_to_string(app_state_path(data))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    StartupState {
        comic_tutorial_shown: v["tutorial"]["comicTutorialShown"] == true,
    }
}

/// Set `tutorial.comicTutorialShown`: the Comic view's tour opens by itself
/// only the first time the view is shown.
pub fn save_comic_tutorial_shown(data: &Path) -> std::io::Result<()> {
    save_tutorial(data, &[("comicTutorialShown", json!(true))])
}

/// App-wide choices made in the Settings dialog, kept in app-state.json's
/// `settings` object.
#[derive(Debug, Clone, PartialEq)]
pub struct AppSettings {
    /// `settings.comicPageFormat`: the name of the page format a new comic's
    /// first page gets (see `comic::FORMATS`); empty is the usual page.
    pub page_format: String,
    /// `settings.textSize`: "small", "large", "larger", or empty for normal.
    pub text_size: String,
    /// `settings.theme`: "light", or empty for dark.
    pub theme: String,
    /// `settings.comfyRunLimit`: minutes a ComfyUI run may take before it is
    /// stopped; 0 is no limit.
    pub comfy_limit_minutes: u64,
    /// `settings.assistantSilence`: minutes the Assistant's model server may
    /// send nothing before the answer is given up; 10 when unset.
    pub assistant_silence_minutes: u64,
    /// `settings.assistantShotLength`: how long the Assistant writes a
    /// shot, "short", "long", or empty for medium (`assistant::shot_words`).
    pub assistant_shot_length: String,
    /// `settings.assistantMostPanels`: most panels the Assistant writes on
    /// a page; 6 when unset.
    pub assistant_most_panels: u64,
    /// `settings.assistantBalloonWords`: most words it writes in a balloon;
    /// 25 when unset.
    pub assistant_balloon_words: u64,
    /// `settings.assistantFixTries`: how often a script or step the app
    /// refuses goes back to the model before the user is asked; 2 when unset.
    pub assistant_fix_tries: u64,
    /// `settings.assistantCheckAfterDraw`: step by step proposes a check
    /// after every Generate or Redraw; on when unset.
    pub assistant_check_after_draw: bool,
}

impl AppSettings {
    /// How much the window is scaled for `text_size`.
    pub fn zoom(&self) -> f64 {
        match self.text_size.as_str() {
            "small" => 0.9,
            "large" => 1.15,
            "larger" => 1.3,
            _ => 1.0,
        }
    }
}

pub fn load_app_settings(data: &Path) -> AppSettings {
    let settings = Store::read_object(&app_state_path(data)).ok().and_then(|mut root| root.remove("settings")).unwrap_or(Value::Null);
    AppSettings {
        page_format: settings["comicPageFormat"].as_str().unwrap_or_default().to_string(),
        text_size: settings["textSize"].as_str().unwrap_or_default().to_string(),
        theme: settings["theme"].as_str().unwrap_or_default().to_string(),
        comfy_limit_minutes: settings["comfyRunLimit"].as_u64().unwrap_or(0),
        assistant_silence_minutes: settings["assistantSilence"].as_u64().filter(|m| *m > 0).unwrap_or(10),
        assistant_shot_length: settings["assistantShotLength"].as_str().unwrap_or_default().to_string(),
        assistant_most_panels: settings["assistantMostPanels"].as_u64().filter(|n| (1..=24).contains(n)).unwrap_or(6),
        assistant_balloon_words: settings["assistantBalloonWords"].as_u64().filter(|n| *n > 0).unwrap_or(25),
        assistant_fix_tries: settings["assistantFixTries"].as_u64().map_or(2, |n| n.min(5)),
        assistant_check_after_draw: settings["assistantCheckAfterDraw"].as_bool().unwrap_or(true),
    }
}

/// Write the field, leaving every other field of the file as it was.
pub fn save_app_settings(data: &Path, s: &AppSettings) -> std::io::Result<()> {
    save_fields(data, "settings", &[
        ("comicPageFormat", json!(s.page_format)),
        ("textSize", json!(s.text_size)),
        ("theme", json!(s.theme)),
        ("comfyRunLimit", json!(s.comfy_limit_minutes)),
        ("assistantSilence", json!(s.assistant_silence_minutes)),
        ("assistantShotLength", json!(s.assistant_shot_length)),
        ("assistantMostPanels", json!(s.assistant_most_panels)),
        ("assistantBalloonWords", json!(s.assistant_balloon_words)),
        ("assistantFixTries", json!(s.assistant_fix_tries)),
        ("assistantCheckAfterDraw", json!(s.assistant_check_after_draw)),
    ])
}

/// The widths the panes were dragged to (app-state.json's `layout` object):
/// `pages`, `inspector`, `editSide`, `assistant`, in pixels; a missing one
/// keeps its usual width.
pub fn load_layout(data: &Path) -> Map<String, Value> {
    Store::read_object(&app_state_path(data)).ok()
        .and_then(|mut root| root.remove("layout"))
        .and_then(|v| match v { Value::Object(m) => Some(m), _ => None })
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, v)| LAYOUT_KEYS.contains(&k.as_str()) && v.as_f64().is_some_and(|w| (0.0..=4000.0).contains(&w)))
        .collect()
}

const LAYOUT_KEYS: [&str; 4] = ["pages", "inspector", "editSide", "assistant"];

/// Keep the dragged widths; a key not in `widths` goes back to its usual width.
pub fn save_layout(data: &Path, widths: &Map<String, Value>) -> std::io::Result<()> {
    let fields: Vec<(&str, Value)> = LAYOUT_KEYS.iter()
        .map(|k| (*k, widths.get(*k).filter(|v| v.as_f64().is_some_and(|w| (0.0..=4000.0).contains(&w))).cloned().unwrap_or(Value::Null)))
        .collect();
    save_fields(data, "layout", &fields)
}

/// A choice kept as text in app-state.json's `settings` object, such as
/// Comic Edit's `editModelFile` (the redraw model) and `editInstructModel`
/// (`ideogram` or `fibo`); empty when none was made.
pub fn load_setting(data: &Path, key: &str) -> String {
    Store::read_object(&app_state_path(data)).ok()
        .and_then(|mut root| root.remove("settings"))
        .and_then(|s| s[key].as_str().map(String::from))
        .unwrap_or_default()
}

pub fn save_setting(data: &Path, key: &str, value: &str) -> std::io::Result<()> {
    save_fields(data, "settings", &[(key, json!(value))])
}

fn save_tutorial(data: &Path, fields: &[(&str, Value)]) -> std::io::Result<()> {
    save_fields(data, "tutorial", fields)
}

/// Set `fields` in the object `section` of app-state.json. A file that
/// cannot be read (cut short by a crash, say) is first copied beside it as
/// `app-state (damaged <time>).txt` and a new one started: settings go back
/// to their defaults, and saving them works again.
fn save_fields(data: &Path, section: &str, fields: &[(&str, Value)]) -> std::io::Result<()> {
    let path = app_state_path(data);
    let mut root = match Store::read_object(&path) {
        Ok(map) => map,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof) => {
            Store::set_aside(&path, data)?;
            Map::new()
        }
        Err(e) => return Err(e),
    };
    let t = root.entry(section).or_insert_with(|| json!({}));
    if !t.is_object() {
        *t = json!({});
    }
    let t = t.as_object_mut().expect("just set");
    for (key, value) in fields {
        t.insert((*key).into(), value.clone());
    }
    Store::write_json(&path, &Value::Object(root))
}
