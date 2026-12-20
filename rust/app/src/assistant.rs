//! The Assistant panel: a chat with a local model that writes comic scripts.
//! The model changes nothing in the library; a script it writes is checked
//! by the importer and becomes a comic only when the user presses Import.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use p2p_core::assistant::{self, Message, Settings};
use p2p_core::{comic_projects, comic_script};
use serde_json::Value;
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One entry of the conversation as shown.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    User(String),
    Reply(Reply),
    /// A request that failed: the server could not be reached, or refused.
    Problem(String),
    /// A step of "step by step" that ran, failed or was skipped: its title,
    /// what came of it, and what the model was told.
    /// `step`: the step itself, for Try again, Again and Undo on its row
    /// (None in chats saved before those buttons).
    Step { title: String, outcome: Result<String, String>, told: String, #[serde(default)] step: Option<assistant::Step> },
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Reply {
    /// Everything the model wrote, as sent back to it on the next turn.
    text: String,
    /// The script found in it.
    script: String,
    /// "2 pages · 7 panels", or the importer's "Line N — reason".
    check: Result<String, String>,
    /// How many times the importer's refusal was sent back first.
    retries: usize,
    /// Layout lines taken out because they did not match their panels.
    layouts_dropped: usize,
    /// The comic made from it, once imported; or the page revised with it.
    imported: bool,
    /// The id of the page this is a revision of; None for a new comic.
    page: Option<String>,
    /// A list of findings to read: nothing to import, apply or add.
    note: bool,
    /// The step this answer of "step by step" ends with.
    step: Option<assistant::Step>,
    /// Its card waits for Go, Skip or Stop.
    step_open: bool,
    /// An answer of "Make a character": `script` is the character's sheet.
    character: bool,
    /// The character open in Characters when it was asked about: Open in
    /// Characters fills that one in. None: a new character.
    for_character: Option<String>,
    /// Pages written for the open comic (Add pages): Review and import puts
    /// them there. False: a new comic, unless the open one is still empty.
    for_open: bool,
    /// Why the step this answer ends with cannot be used (step by step).
    unusable: Option<String>,
    /// The id of the page the step's number named when it was proposed:
    /// move or delete pages before Go, and that number names another one.
    target: Option<String>,
}

/// The `task` that checks the open page's render against its script.
const CHECK: &str = "check render";

/// The `task` that revises the open page.
const REVISE: &str = "revise page";

/// The `task` that works on the open comic one step at a time.
const STEPS: &str = "step by step";

/// The `task` that writes pages for the open comic. Write a new comic (the
/// empty task) is never told about the open comic: told, it wrote its new
/// story as pages of the open one, with Place lines.
const ADD: &str = "add pages";

/// The `task` that writes a character, for Characters.
const CHARACTER: &str = "make character";

#[derive(Clone, Default)]
pub struct Assistant {
    pub open: bool,
    comic_open: Option<bool>,
    /// Whether the model server answered the last check; None when the
    /// Assistant is off or it has not been asked.
    pub online: Option<bool>,
    pub settings: Settings,
    /// What each server in Settings answered when last asked, by its base
    /// address: its models, or why it could not be asked. Missing: being asked.
    pub looked: std::collections::HashMap<String, Result<Vec<assistant::ModelInfo>, String>>,
    /// How many of the chat's first messages the last request left out to
    /// fit the model's memory; shown under the chat until a new chat.
    left_out: usize,
    status: String,
    failed: bool,
    busy: bool,
    /// Counts requests; a reply to an older one (stopped, cleared) is dropped.
    run: u64,
    turns: Vec<Turn>,
    /// Ids of the library characters the script is to be written for.
    cast: Vec<String>,
    /// Step by step: the open comic has no Style Lab look, said on the
    /// cards of drawing steps.
    no_look: bool,
    /// The turn whose script is open in the import dialog.
    reviewing: Option<usize>,
    /// A key is saved for the current address.
    pub has_key: bool,
    /// The chosen task: "" writes a new comic, else `REVISE`, `CHECK` or
    /// `STEPS`.
    task: String,
    /// The answer so far, while it is being written.
    partial: String,
    /// Set to end the running request: its connection is closed, which is
    /// what makes the server stop writing.
    cancel: Option<Arc<AtomicBool>>,
    /// The comic whose chat `turns` is, saved in that comic's folder; None
    /// outside the Comic view.
    chat_comic: Option<String>,
    /// The page and render the Comic view shows now, for the model to see.
    pub shown: Option<(String, String)>,
    /// Send the shown page's picture with the next message.
    show_page: bool,
    /// The turn whose step is running now.
    running: Option<usize>,
    /// A run to the end that is on: steps are run without a Go.
    to_end: Option<assistant::Run>,
    /// The check list before a run to the end, open on a step card.
    run_setup: Option<RunSetup>,
}

/// What a run to the end is started with, chosen on its step card.
#[derive(Clone, Copy, PartialEq)]
struct RunSetup {
    /// The turn whose card it is on.
    index: usize,
    lettering: assistant::RunLettering,
    checks: bool,
    max_art: usize,
    max_steps: usize,
    /// Each character the run makes gets a reference picture.
    pictures: bool,
}

impl Default for Reply {
    fn default() -> Reply {
        Reply { text: String::new(), script: String::new(), check: Ok(String::new()), retries: 0, layouts_dropped: 0,
            imported: false, page: None, note: false, step: None, step_open: false, character: false, for_character: None, for_open: false, unusable: None, target: None }
    }
}

/// The chat as shown, for saving.
pub(crate) fn turns(a: &Assistant) -> Vec<Turn> {
    a.turns.clone()
}

/// Work in the comic `id` (opens it in the Comic view, where its chat and
/// pages are).
fn work_in(mut ui: Ui, id: String) {
    // The panel stays in view wherever the work moves.
    ui.assistant.write().set_panel_open(true, true);
    let library = ui.data.peek().clone();
    if let Err(e) = comic_projects::set_active(&library, &id) {
        return say(ui, format!("That comic could not be opened: {e}"), true);
    }
    ui.open_comic.set(Some(id));
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
}

/// Where a comic keeps its Assistant chat.
fn chat_file(library: &std::path::Path, comic: &str) -> Option<std::path::PathBuf> {
    comic_projects::data_for(library, comic).map(|data| data.join("comics/assistant-chat.json"))
}

/// Where a comic keeps the chats set aside by New chat, one file each,
/// named by when they were set aside.
fn chats_dir(library: &std::path::Path, comic: &str) -> Option<std::path::PathBuf> {
    comic_projects::data_for(library, comic).map(|data| data.join("comics/assistant-chats"))
}

/// Start afresh. In a comic the chat shown is kept as an earlier chat,
/// to open again from the list; elsewhere it is forgotten.
fn new_chat(mut ui: Ui) {
    let library = ui.data.peek().clone();
    let mut a = ui.assistant.write();
    a.halt();
    if let (Some(dir), false) = (a.chat_comic.as_deref().and_then(|id| chats_dir(&library, id)), a.turns.is_empty()) {
        let name = format!("{}.json", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
        let kept = serde_json::to_vec_pretty(&a.turns).map_err(std::io::Error::other)
            .and_then(|bytes| p2p_core::store::Store::write_file(&dir.join(name), &bytes));
        if let Err(e) = kept {
            a.status = format!("The chat was not set aside, so it stays: {e}");
            a.failed = true;
            return;
        }
    }
    a.turns.clear();
    a.left_out = 0;
    a.reviewing = None;
    a.status = String::new();
}

/// The open comic's earlier chats, newest first: (file, its first words,
/// how many messages).
fn earlier_chats(library: &std::path::Path, comic: &str) -> Vec<(std::path::PathBuf, String, usize)> {
    let Some(dir) = chats_dir(library, comic) else { return Vec::new() };
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files.reverse();
    files.into_iter().filter_map(|file| {
        let turns: Vec<Turn> = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
        let first = turns.iter().find_map(|t| match t { Turn::User(text) => Some(text.clone()), _ => None }).unwrap_or_default();
        let first: String = first.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(70).collect();
        Some((file, first, turns.len()))
    }).collect()
}

/// Open an earlier chat; the one shown is set aside in its place.
fn open_earlier(mut ui: Ui, file: std::path::PathBuf) {
    let Some(turns) = std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str::<Vec<Turn>>(&text).ok()) else {
        return say(ui, "That chat could not be read.", true);
    };
    new_chat(ui);
    // Not set aside (an error is shown): the chat shown stays.
    if !ui.assistant.peek().turns.is_empty() { return }
    let _ = std::fs::remove_file(&file);
    let mut a = ui.assistant.write();
    a.turns = turns;
    a.left_out = 0;
    stay_on_steps(&mut a);
}

/// Move an earlier chat to the comic's trash (Start ▸ Trash puts it back).
fn delete_earlier(ui: Ui, comic: &str, file: &std::path::Path, first: &str) {
    let library = ui.data.peek().clone();
    let (Some(data), Some(name)) = (comic_projects::data_for(&library, comic), file.file_name().and_then(|n| n.to_str())) else { return };
    let label = if first.is_empty() { "Assistant chat".to_string() } else { format!("Chat: {first}") };
    match p2p_core::comic::delete_assistant_chat(&data, name, &label) {
        Ok(()) => say(ui, "Chat moved to the trash. Start ▸ Trash puts it back.", false),
        Err(e) => say(ui, format!("The chat was not deleted: {e}"), true),
    }
}

/// Show the chat of `comic` (None: a chat kept only while the app is open,
/// before any comic is chosen). Each comic keeps
/// its own, so closing the app, or the model server stopping, does not
/// lose what was said; it is sent again with the next question. A request
/// still running for the chat being left is stopped.
pub(crate) fn follow_comic(mut ui: Ui, comic: Option<String>) {
    let library = ui.data.peek().clone();
    let mut a = ui.assistant.write();
    if a.chat_comic == comic { return }
    if a.busy {
        // A step running in the Comic view goes with it (leaving for the
        // Workflow view, or another comic). Its card showed Running for
        // ever and the chat said nothing; now its row says so, in the
        // chat being left, saved before another is shown.
        let running = a.running.and_then(|i| match a.turns.get(i) { Some(Turn::Reply(reply)) => reply.step.clone(), _ => None });
        if let Some(step) = running {
            let outcome = Err("The Comic view was closed while this step ran, so what came of it is not known. A ComfyUI run it started goes on and keeps its picture: open the page to see.".to_string());
            let told = assistant::step_result(&step, &outcome);
            a.turns.push(Turn::Step { title: step.title(), outcome, told, step: Some(step) });
        } else if matches!(a.turns.last(), Some(Turn::User(_))) {
            // An answer on its way: the message was left with no reply
            // and nothing said why.
            a.turns.push(Turn::Problem("Not answered: another comic was opened, or the Comic view closed, while the model was answering. Press Resend to ask again.".into()));
        }
        if a.running.is_some() || matches!(a.turns.last(), Some(Turn::Problem(_))) {
            let turns = a.turns.clone();
            drop(a);
            save_chat(ui, &turns);
            a = ui.assistant.write();
        }
        a.halt();
        a.running = None;
        a.status = String::new();
    }
    a.reviewing = None;
    a.left_out = 0;
    a.turns = comic.as_ref()
        .and_then(|id| chat_file(&library, id))
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    // The Cast ticks are the comic's: opening a comic ticks who is on its
    // pages, so they are still chosen after a restart.
    if let Some(data) = comic.as_ref().and_then(|id| comic_projects::data_for(&library, id)) {
        let mut ids: Vec<String> = Vec::new();
        for member in p2p_core::comic::pages(&data).into_iter().flat_map(|page| page.cast) {
            if !ids.contains(&member.id) {
                ids.push(member.id);
            }
        }
        a.cast = ids;
    }
    // A comic just made, with nothing written yet, starts on step by step:
    // "Write a new comic" there said nothing is added until Create comic.
    let empty = comic.as_ref().and_then(|id| comic_projects::data_for(&library, id))
        .is_some_and(|data| p2p_core::comic::pages(&data).iter().all(|page| (0..page.layout.panels.len()).all(|i| page.text(i).trim().is_empty())));
    if empty && a.turns.is_empty() && a.task.is_empty() {
        a.task = STEPS.into();
    }
    a.chat_comic = comic;
    stay_on_steps(&mut a);
}

/// A chat with steps in it goes on step by step: the task list starts
/// afresh with the app, and words typed then went to Write a new comic.
fn stay_on_steps(a: &mut Assistant) {
    if a.turns.iter().any(|turn| matches!(turn, Turn::Step { .. } | Turn::Reply(Reply { step: Some(_), .. }))) {
        a.task = STEPS.into();
    }
}

/// Save the shown chat in its comic's folder (nothing outside a comic).
pub(crate) fn save_chat(ui: Ui, turns: &[Turn]) {
    let library = ui.data.peek().clone();
    let Some(file) = ui.assistant.peek().chat_comic.clone().and_then(|id| chat_file(&library, &id)) else { return };
    let saved = if turns.is_empty() {
        match std::fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
    } else {
        serde_json::to_vec_pretty(turns).map_err(std::io::Error::other)
            .and_then(|bytes| p2p_core::store::Store::write_file(&file, &bytes))
    };
    if let Err(e) = saved {
        say(ui, format!("The chat could not be saved with the comic: {e}"), true);
    }
}

impl Assistant {
    fn panel_open(&self, comic: bool) -> bool {
        if comic {
            self.comic_open.unwrap_or(self.open || self.settings.enabled)
        } else {
            self.open
        }
    }

    fn set_panel_open(&mut self, comic: bool, open: bool) {
        if comic {
            self.comic_open = Some(open);
        } else {
            self.open = open;
        }
    }

    /// Give up the running request, if any.
    fn halt(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.run += 1;
        self.busy = false;
        self.partial.clear();
        self.to_end = None;
        self.run_setup = None;
    }

    pub fn load(data: &std::path::Path) -> Assistant {
        let settings = Settings::load(data);
        if settings.enabled {
            let _ = assistant::seed_tasks(data);
        }
        Assistant { has_key: settings.enabled && has_key(&settings.address), settings, ..Default::default() }
    }
}

/// How long a model may be silent: before it starts to answer, and between
/// one piece of its answer and the next. Local models answer slowly, more
/// so while ComfyUI holds the card; a long answer has no limit in total.
/// How long the server may send nothing (Settings, Give up an answer after).
fn silence() -> Duration {
    Duration::from_secs(crate::settings::ASSISTANT_SILENCE_SECS.load(std::sync::atomic::Ordering::Relaxed).max(60))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(silence()))
        .http_status_as_error(false)
        .build()
        .into()
}

fn read(address: &str, sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let at = p2p_core::comfy::base(address);
    let text = sent
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| crate::ui::plain_error(format!("Could not reach a model server at {at}: {e}")))?;
    serde_json::from_str(&text).map_err(|_| format!("{at} did not answer as a model server does."))
}

/// The system's credential store entry for a server's API key (Windows
/// Credential Manager, macOS Keychain). The key is never written to the
/// data folder. Kept under the address the requests go to (with "/v1"),
/// so a server written with or without it has one key.
fn key_entry(address: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("Prompt2Panel assistant", &assistant::url(address, "")).map_err(|e| e.to_string())
}

/// The key saved for `address`.
fn saved_key(address: &str) -> Option<String> {
    key_entry(address).ok()?.get_password().ok().filter(|key| !key.is_empty())
}

/// The key to send to `address`: the one saved for it, and only where
/// `key_allowed`.
fn key_for(address: &str) -> Option<String> {
    if !assistant::key_allowed(address) {
        return None;
    }
    saved_key(address)
}

/// One round of the Assistant's status light (see
/// `generate::use_status_lights`). Off, no server is asked; a server on
/// another machine is asked only while the panel is open (in the Prompt or
/// the Comic view); while it is closed its light is grey, not a stale answer.
pub async fn check_online(mut ui: Ui) {
    let comic = *ui.comic_view.peek();
    let (enabled, open, address) = {
        let a = ui.assistant.peek();
        (a.settings.enabled, a.panel_open(comic), a.settings.address.clone())
    };
    let here = assistant::key_allowed(&address) && !assistant::url(&address, "").starts_with("https://");
    let online = if !enabled {
        None
    } else if here || open {
        let asked = address.clone();
        let answered = tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(3)))
                .http_status_as_error(false)
                .build()
                .into();
            let mut ask = agent.get(&assistant::url(&asked, "/models"));
            if let Some(key) = key_for(&asked) {
                ask = ask.header("Authorization", format!("Bearer {key}"));
            }
            read(&asked, ask.call()).is_ok()
        })
        .await
        .unwrap_or(false);
        Some(answered)
    } else {
        None
    };
    if ui.assistant.peek().settings.address == address && ui.assistant.peek().online != online {
        ui.assistant.write().online = online;
    }
}

/// The models a server offers, with LM Studio's details where it gives them.
fn model_list(address: &str) -> Result<Vec<assistant::ModelInfo>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .build()
        .into();
    let key = key_for(address);
    let get = |path: String| {
        let mut ask = agent.get(&path);
        if let Some(key) = &key {
            ask = ask.header("Authorization", format!("Bearer {key}"));
        }
        read(address, ask.call())
    };
    let listed = get(assistant::url(address, "/models"))?;
    // LM Studio's own list (0.4 on, then the older one); other servers answer 404.
    let root = assistant::server_root(address);
    let details = ["/api/v1/models", "/api/v0/models"]
        .iter()
        .filter_map(|path| get(format!("{root}{path}")).ok())
        .find(|v| v["models"].is_array() || v["data"].is_array())
        .unwrap_or(Value::Null);
    Ok(assistant::model_details(&listed, &details))
}

/// Tells the thread reading an answer, when dropped, to stop and close the
/// connection after the piece it is waiting for.
struct HangUp(Arc<AtomicBool>);

impl Drop for HangUp {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// What a running request reports as it goes.
enum Heard {
    /// More of the answer.
    Text(String),
    /// The model is thinking; roughly this many words so far.
    Thinking(usize),
}

/// Ask for an answer and hand each piece to `heard` as it arrives. Ends
/// early once `cancel` is set, at once, without waiting for the next
/// piece; the connection is closed when that piece comes, which is what
/// makes the server stop writing. A server that answers in one piece all
/// the same is read as such.
fn chat(address: &str, model: &str, think: bool, temperature: Option<f64>, messages: &[Message], cancel: &AtomicBool, heard: impl Fn(Heard)) -> Result<String, String> {
    let at = p2p_core::comfy::base(address);
    let mut ask = agent().post(&assistant::url(address, "/chat/completions")).header("Content-Type", "application/json");
    if let Some(key) = key_for(address) {
        ask = ask.header("Authorization", format!("Bearer {key}"));
    }
    let response = ask
        .send(assistant::request(model, messages, think, temperature).to_string())
        .map_err(|e| crate::ui::plain_error(format!("Could not reach a model server at {at}: {e}")))?;
    // The answer is read on a thread of its own, so a Stop, or a model gone
    // silent, is seen while a read is still waiting.
    let (lines, read) = std::sync::mpsc::channel();
    let gone = Arc::new(AtomicBool::new(false));
    let _hang_up = HangUp(gone.clone());
    let reader = response.into_body().into_reader();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(reader).lines() {
            if gone.load(Ordering::Relaxed) || lines.send(line).is_err() {
                return;
            }
        }
    });
    let (mut text, mut plain, mut streamed, mut thought) = (String::new(), String::new(), false, 0);
    let mut heard_last = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        let line = match read.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => line,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if heard_last.elapsed() < silence() => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!("The model server at {at} stopped answering: nothing came for {} minutes.", silence().as_secs() / 60));
            }
        };
        heard_last = std::time::Instant::now();
        let line = line.map_err(|e| crate::ui::plain_error(format!("The answer from {at} broke off: {e}")))?;
        match assistant::piece(&line) {
            Some(assistant::Piece::Text(more)) => {
                streamed = true;
                text.push_str(&more);
                heard(Heard::Text(more));
            }
            Some(assistant::Piece::Thinking(more)) => {
                streamed = true;
                thought += more.split_whitespace().count().max(1);
                heard(Heard::Thinking(thought));
            }
            Some(assistant::Piece::Done) => break,
            Some(assistant::Piece::Problem(reason)) => return Err(reason),
            None if !streamed => plain.push_str(&line),
            None => {}
        }
    }
    if streamed {
        let text = assistant::without_thinking(&text);
        return if text.is_empty() { Err("The model answered with nothing.".into()) } else { Ok(text) };
    }
    // What it did say goes with the refusal: a server's own error text
    // (a model still loading, a full context) is the useful part.
    assistant::reply(&serde_json::from_str(&plain).map_err(|_| {
        let said: String = plain.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
        if said.is_empty() { format!("{at} answered with nothing. The model may still be loading: ask again in a moment.") } else { format!("{at} did not answer as a model server does. It said: {said}") }
    })?)
}

fn say(mut ui: Ui, status: impl Into<String>, failed: bool) {
    let mut a = ui.assistant.write();
    a.status = status.into();
    a.failed = failed;
}

impl Assistant {
    /// The status line and whether it is an error.
    pub fn status(&self) -> (&str, bool) {
        (&self.status, self.failed)
    }
}

/// Turn the Assistant on or off (its panel and Settings). Off ends a
/// request on its way; from then on no model server is contacted.
pub fn set_enabled(mut ui: Ui, on: bool) {
    {
        let mut a = ui.assistant.write();
        a.settings.enabled = on;
        if !on {
            a.halt();
            a.status = String::new();
            a.online = None;
        }
    }
    if on {
        let known = has_key(&ui.assistant.peek().settings.address);
        ui.assistant.write().has_key = known;
        let _ = assistant::seed_tasks(&ui.data.peek());
    }
    save_settings(ui);
}

pub fn set_unload(mut ui: Ui, on: bool) {
    ui.assistant.write().settings.unload = on;
    save_settings(ui);
}

fn save_settings(mut ui: Ui) {
    let saved = ui.assistant.peek().settings.save(&ui.data.peek());
    if let Err(e) = saved {
        ui.toast("error", format!("Could not save the Assistant settings: {e}"));
    }
}

/// Save `key` for the current server in the system's credential store.
pub(crate) fn save_key(mut ui: Ui, key: &str) -> bool {
    let address = ui.assistant.peek().settings.address.clone();
    match key_entry(&address).and_then(|entry| entry.set_password(key.trim()).map_err(|e| e.to_string())) {
        Ok(()) => {
            ui.assistant.write().has_key = true;
            say(ui, "Key saved in this computer's credential store, for this address only.", false);
            true
        }
        Err(e) => {
            say(ui, format!("The key could not be saved: {e}"), true);
            false
        }
    }
}

pub(crate) fn remove_key(mut ui: Ui) {
    let address = ui.assistant.peek().settings.address.clone();
    match key_entry(&address).and_then(|entry| entry.delete_credential().map_err(|e| e.to_string())) {
        Ok(()) => {
            ui.assistant.write().has_key = false;
            say(ui, "Key removed.", false);
        }
        Err(e) => say(ui, format!("The key could not be removed: {e}"), true),
    }
}

/// Whether a key is saved for `address`.
fn has_key(address: &str) -> bool {
    saved_key(address).is_some()
}

/// Ask every server Settings lists for its models. Off, none is asked.
pub fn look_at_servers(mut ui: Ui) {
    let a = ui.assistant.peek().clone();
    if !a.settings.enabled {
        return;
    }
    for (_, address, _) in a.settings.server_list() {
        look_at(ui, address);
    }
    ui.assistant.write().status = String::new();
}

fn look_at(mut ui: Ui, address: String) {
    let at = p2p_core::comfy::base(&address);
    ui.assistant.write().looked.remove(&at);
    spawn(async move {
        let asked = address.clone();
        let answer = tokio::task::spawn_blocking(move || model_list(&asked)).await.unwrap_or_else(|e| Err(e.to_string()));
        let mut a = ui.assistant.write();
        if p2p_core::comfy::base(&a.settings.address) == at {
            a.online = Some(answer.is_ok());
        }
        a.looked.insert(at, answer);
    });
}

/// Talk to `model` at `address` from now on.
pub fn choose(mut ui: Ui, address: &str, model: &str) {
    {
        let mut a = ui.assistant.write();
        a.settings.address = address.to_string();
        a.settings.model = model.to_string();
        a.settings.remember();
        a.online = Some(true);
        a.has_key = has_key(address);
        a.status = String::new();
    }
    save_settings(ui);
}

/// Add a server by hand and ask it for its models.
pub fn add_server(mut ui: Ui, name: &str, address: &str) {
    if address.trim().is_empty() {
        return;
    }
    let address = assistant::url(address, "");
    ui.assistant.write().settings.add(name, &address);
    save_settings(ui);
    look_at(ui, address);
}

/// Take a server added by hand off the list.
pub fn forget_server(mut ui: Ui, address: &str) {
    {
        let mut a = ui.assistant.write();
        a.settings.forget(address);
        a.looked.remove(&p2p_core::comfy::base(address));
    }
    save_settings(ui);
}

/// Set and save whether the model may think first.
pub fn set_think(mut ui: Ui, on: bool) {
    ui.assistant.write().settings.think = on;
    save_settings(ui);
}

/// Set and save the temperature as typed; anything but 0 to 2 leaves it to the server.
pub fn set_temperature(mut ui: Ui, typed: &str) {
    let read = assistant::temperature(typed);
    ui.assistant.write().settings.temperature = read;
    save_settings(ui);
    if read.is_none() && !typed.trim().is_empty() {
        say(ui, "Temperature is a number from 0 to 2. Left to the server.", true);
    }
}

/// The Comic view's open page as the model is to see it: its id, its panel
/// count, and the page written as a script.
fn open_page(library: &std::path::Path) -> Option<(String, usize, String)> {
    let id = comic_projects::active(library);
    let data = comic_projects::data_for(library, &id)?;
    let page = p2p_core::comic::load_page(&data);
    let title = comic_projects::list(library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    let script = comic_script::write_page(&title, &p2p_core::comic::load_comic(&data).style, &page, &p2p_core::characters::load(library));
    Some((page.id().to_string(), page.layout.panels.len(), script))
}

/// The render the open page shows (the chosen one, else the newest), as a
/// `data:` URL for a vision model, and whether it is lettered.
fn open_render(library: &std::path::Path, shown: Option<(String, String)>) -> Option<(String, bool)> {
    use base64::Engine;
    let data = comic_projects::data_for(library, &comic_projects::active(library))?;
    let page = p2p_core::comic::load_page(&data);
    let renders = p2p_core::comic::renders(&data, page.id());
    // The render on screen when it is of this page; else the preferred, else the newest.
    let on_screen = shown.filter(|(page_id, render)| page_id == page.id() && renders.iter().any(|r| &r.id == render)).map(|(_, render)| render);
    let id = on_screen.or_else(|| page.preferred_render.clone()).or_else(|| renders.first().map(|render| render.id.clone()))?;
    use p2p_core::comic::Output;
    let lettered = !renders.iter().any(|render| render.id == id && matches!(render.output, Output::Art | Output::CleanArt));
    let (file, mime) = p2p_core::comic::render_image(&data, page.id(), &id)?;
    Some((format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(file).ok()?)), lettered))
}

/// The reference pictures of the open page's cast, for a vision model shown
/// the page (B14): (label, `data:` URL), the first picture of each, at most
/// `REF_PICTURES`, each made small (`REF_SIDE`), from a file under `REF_BYTES`.
fn cast_pictures(library: &std::path::Path) -> Vec<(String, String)> {
    use base64::Engine;
    const REF_PICTURES: usize = 3;
    const REF_BYTES: u64 = 8 * 1024 * 1024;
    const REF_SIDE: u32 = 448;
    let Some(data) = comic_projects::data_for(library, &comic_projects::active(library)) else { return Vec::new() };
    let page = p2p_core::comic::load_page(&data);
    let people = p2p_core::characters::load(library);
    page.cast.iter()
        .filter_map(|on| people.iter().find(|c| c.id() == on.id))
        .filter_map(|c| {
            let slot = c.references().into_iter().find(|r| c.reference_file(library, r.slot).is_some())?;
            let file = c.reference_file(library, slot.slot)?;
            if std::fs::metadata(&file).ok()?.len() > REF_BYTES {
                return None;
            }
            let who = match p2p_core::characters::handle(c) {
                handle if handle.is_empty() => c.get("name").trim().to_string(),
                handle => format!("@{handle}"),
            };
            let named = if slot.name.starts_with("Reference picture") { String::new() } else { format!(" ({})", slot.name) };
            let label = format!("{who}'s reference picture{named}: how they are meant to look.");
            let small = assistant::small_picture(&file, REF_SIDE)?;
            Some((label, format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(small))))
        })
        .take(REF_PICTURES)
        .collect()
}

/// Ask the server to unload `model`, freeing its memory. LM Studio and
/// Ollama each have their own way; other servers have none. Each request
/// has `limit`: a few seconds for Generate, which waits on this before it
/// sends its run; longer for Settings' Unload now, as a big model can take
/// a while to leave the graphics card.
pub(crate) fn unload(address: &str, model: &str, limit: Duration) -> Result<&'static str, String> {
    let root = assistant::server_root(address);
    let key = key_for(address);
    let agent = || -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(limit))
            .http_status_as_error(false)
            .build()
            .into()
    };
    let json_of = |sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>| sent.ok().and_then(|mut r| r.body_mut().read_to_string().ok()).and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let get = |path: &str| {
        let ask = agent().get(&format!("{root}{path}"));
        json_of(match &key { Some(key) => ask.header("Authorization", format!("Bearer {key}")).call(), None => ask.call() })
    };
    let post = |path: &str, body: Value| {
        let ask = agent().post(&format!("{root}{path}")).header("Content-Type", "application/json");
        json_of(match &key { Some(key) => ask.header("Authorization", format!("Bearer {key}")).send(body.to_string()), None => ask.send(body.to_string()) })
    };
    // LM Studio lists what is loaded and unloads by instance.
    if let Some(listed) = get("/api/v1/models").filter(|listed| listed["models"].is_array()) {
        let instances = assistant::loaded_instances(&listed, model);
        if instances.is_empty() {
            return Ok("The model was not loaded.");
        }
        for instance in instances {
            let answer = post("/api/v1/models/unload", serde_json::json!({"instance_id": instance})).ok_or("The server did not answer the request to unload.")?;
            if let Some(problem) = answer["error"]["message"].as_str() {
                return Err(problem.to_string());
            }
        }
        return Ok("Model unloaded. The next request loads it again.");
    }
    // Ollama lists what is loaded, and unloads a model asked to stay
    // loaded for no time.
    let Some(running) = get("/api/ps").filter(|running| running["models"].is_array()) else {
        return Err("This server has no way to unload a model that Prompt2Panel knows; LM Studio and Ollama do.".into());
    };
    if !assistant::ollama_has_loaded(&running, model) {
        return Ok("The model was not loaded.");
    }
    let answer = post("/api/generate", serde_json::json!({"model": model, "keep_alive": 0})).ok_or("The server did not answer the request to unload.")?;
    match answer["error"].as_str() {
        Some(problem) => Err(problem.to_string()),
        None => Ok("Model unloaded. The next request loads it again."),
    }
}

/// For Generate: the server and model to unload first, when the user asked
/// for that and no answer is being written.
pub(crate) fn unload_before_generate(ui: Ui) -> Option<(String, String)> {
    let a = ui.assistant.peek();
    (a.settings.enabled && a.settings.unload && !a.busy && !a.settings.model.is_empty()).then(|| (a.settings.address.clone(), a.settings.model.clone()))
}

pub(crate) fn unload_now(ui: Ui) {
    // A server keeps a model loaded while it is answering, so an answer on
    // its way is stopped first.
    if ui.assistant.peek().busy {
        stop(ui);
    }
    let (address, model) = { let a = ui.assistant.peek(); (a.settings.address.clone(), a.settings.model.clone()) };
    say(ui, "Asking the server to unload the model…", false);
    spawn(async move {
        match tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(60))).await {
            Ok(Ok(done)) => say(ui, done, false),
            Ok(Err(e)) => say(ui, e, true),
            Err(e) => say(ui, e.to_string(), true),
        }
    });
}

/// "2 pages · 7 panels" for a script the importer reads, else its refusal.
/// A revision must also be one page; with another panel count than the
/// page's `revising`, the page is laid out again when it is applied.
fn check(script: &str, revising: Option<usize>) -> Result<String, String> {
    let parsed = comic_script::parse(script).map_err(|e| e.to_string())?;
    let pages = parsed.pages.len();
    let panels: usize = parsed.pages.iter().map(|page| page.layout.panels.len()).sum();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    if let Some(had) = revising {
        if pages != 1 {
            return Err(format!("A revision of this page must be one page; this has {pages} page{}", s(pages)));
        }
        if panels != had {
            return Ok(format!("{panels} panel{}; the page has {had}, so it is laid out again for {panels}", s(panels)));
        }
        return Ok(format!("{panels} panel{}, same as the page", s(panels)));
    }
    Ok(format!(
        "{pages} page{} · {panels} panel{}",
        if pages == 1 { "" } else { "s" },
        if panels == 1 { "" } else { "s" }
    ))
}

/// The chosen characters as (id, name, look), in the library's order.
fn chosen_cast(ui: Ui) -> Vec<(String, String, String)> {
    let chosen = ui.assistant.peek().cast.clone();
    if chosen.is_empty() {
        return Vec::new();
    }
    p2p_core::characters::load(&ui.data.peek())
        .iter()
        .filter(|c| chosen.iter().any(|id| id == c.id()) && !c.get("name").trim().is_empty())
        .map(|c| (c.id().to_string(), c.get("name").trim().to_string(), p2p_core::comic::sheet(c)))
        .collect()
}

/// Send the conversation with `text` added, and show what comes back. A
/// script the importer refuses goes back to the model with the reason.
/// Send a message; false when it was refused before it went (no picture,
/// no model), so the box can keep the words.
fn send(mut ui: Ui, text: String) -> bool {
    let chosen = ui.assistant.peek().task.clone();
    let checking = chosen == CHECK && *ui.comic_view.peek();
    // Step by step: the model proposes one step at a time; after a step ran
    // it is asked again with no words of the user's.
    // A step that ran is answered in step by step whatever task is chosen
    // (the task list starts afresh when the app does; the chat does not).
    let follow_up = *ui.comic_view.peek() && text.trim().is_empty() && matches!(ui.assistant.peek().turns.last(), Some(Turn::Step { .. }));
    let stepping = (chosen == STEPS && *ui.comic_view.peek()) || follow_up;
    // Make a character: the one open in Characters is worked on, if any.
    let making = chosen == CHARACTER && !stepping;
    let open_character = if making { crate::characters::open_sheet(ui) } else { None };
    // Shown the page: the model sees the picture on screen and revises the
    // page. Only in Revise: in Write a new comic it turned a new story into
    // a revision of the open page, and in step by step it did nothing.
    let looking = chosen == REVISE && !stepping && *ui.comic_view.peek() && ui.assistant.peek().show_page;
    let shown = ui.assistant.peek().shown.clone();
    let (picture, lettered) = match if checking || looking { open_render(&ui.data.peek(), shown) } else { None } {
        Some((picture, lettered)) => (Some(picture), lettered),
        None => (None, true),
    };
    if checking && picture.is_none() {
        say(ui, "This page has no picture to check. Generate or import one first.", true);
        return false;
    }
    // Show it the page on a page with nothing drawn yet: the words go
    // without a picture.
    let looking = looking && picture.is_some();
    // Shown the page, it also sees how the page's people are meant to look.
    let refs = if looking { cast_pictures(&ui.data.peek()) } else { Vec::new() };
    let text = match text.trim() {
        "" if checking => "Check the page.".to_string(),
        text => text.to_string(),
    };
    // Pages the message names are told in full in a long comic.
    let asked = assistant::named_pages(&text);
    let rules = assistant::script_rules(&ui.data.peek());
    // Characters the message names join the Cast: the model knew only the
    // ticked ones, and "Add Rosa" invented a Rosa though Characters had one.
    if !checking && !making {
        let people: Vec<(String, String, String)> = p2p_core::characters::load(&ui.data.peek()).iter()
            .map(|c| (c.id().to_string(), c.get("name").trim().to_string(), p2p_core::characters::handle(c)))
            .filter(|(_, name, _)| !name.is_empty())
            .collect();
        let mut a = ui.assistant.write();
        for id in assistant::named_people(&text, &people) {
            if !a.cast.contains(&id) {
                a.cast.push(id);
            }
        }
    }
    let library_people = p2p_core::characters::load(&ui.data.peek());
    let cast: Vec<(String, String, String)> = chosen_cast(ui).into_iter()
        .map(|(id, name, look)| (name, library_people.iter().find(|c| c.id() == id).map(p2p_core::characters::handle).unwrap_or_default(), look))
        .collect();
    // The look set in Style Lab for the comic the Assistant works in; with
    // none set, the model chooses, and Style Lab sets it afterwards.
    let look = ui.assistant.peek().chat_comic.clone()
        .and_then(|id| comic_projects::data_for(&ui.data.peek(), &id))
        .map_or_else(String::new, |data| p2p_core::comic::load_comic(&data).style);
    let revising = ((chosen == REVISE || looking) && *ui.comic_view.peek()).then(|| open_page(&ui.data.peek())).flatten();
    // Revise changes the open page only: words about another page stop here.
    if let Some((id, ..)) = &revising {
        let named = assistant::named_pages(&text);
        let library = ui.data.peek().clone();
        let open = comic_projects::data_for(&library, &comic_projects::active(&library))
            .and_then(|data| {
                let pages = p2p_core::comic::pages(&data);
                let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
                pages.iter().position(|page| page.id() == id.as_str()).map(|at| p2p_core::comic::step_number(&names, at))
            });
        if let (Some(open), Some(&other)) = (open, named.first()) {
            if !named.contains(&open) {
                let open = if open == 0 { "the cover".to_string() } else { format!("page {open}") };
                say(ui, format!("You named page {other}, but {open} is open, and Revise changes the open page. Open page {other}, then send again."), true);
                return false;
            }
        }
    }
    // In the Comic view, the open comic's pages, so "replace page 3" or "add
    // a cover" comes back with Place lines the import follows.
    let open_comic = if chosen == ADD && *ui.comic_view.peek() && revising.is_none() {
        let library = ui.data.peek().clone();
        let id = comic_projects::active(&library);
        comic_projects::data_for(&library, &id).map_or_else(String::new, |data| {
            let title = comic_projects::list(&library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
            let names: Vec<String> = p2p_core::comic::pages(&data).into_iter().map(|page| page.name).collect();
            assistant::open_comic_note(&title, &names)
        })
    } else {
        String::new()
    };
    // A note written for a character in a page's Cast is its description on
    // that page (an outfit for that scene); the Assistant is told so.
    let page_casts = if *ui.comic_view.peek() {
        let library = ui.data.peek().clone();
        let people = p2p_core::characters::load(&library);
        let name = |id: &str| people.iter().find(|c| c.id() == id).map(|c| c.get("name").to_string()).unwrap_or_default();
        comic_projects::data_for(&library, &comic_projects::active(&library)).map_or_else(String::new, |data| {
            let pages: Vec<(String, Vec<(String, String)>)> = p2p_core::comic::pages(&data).into_iter()
                .map(|page| (page.name.clone(), page.cast.iter().map(|c| (name(&c.id), cast_said(c))).collect()))
                .collect();
            assistant::page_cast_note(&pages)
        })
    } else {
        String::new()
    };
    let page_script = if checking { open_page(&ui.data.peek()).map(|(.., script)| script).unwrap_or_default() } else { String::new() };
    let (address, model, mut messages, run) = {
        let mut a = ui.assistant.write();
        if (text.is_empty() && !follow_up) || a.busy || !a.settings.enabled {
            return false;
        }
        if a.settings.model.is_empty() {
            a.status = "Choose a model first, in Settings.".into();
            a.failed = true;
            return false;
        }
        if !follow_up {
            // Words of the user's answer an open step card in its place.
            for turn in a.turns.iter_mut() {
                if let Turn::Reply(reply) = turn {
                    reply.step_open = false;
                }
            }
            // Words of the user's take over from a run to the end.
            if let Some(run) = a.to_end.take() {
                a.turns.push(Turn::Step { title: "Run to the end".into(), outcome: Err(format!("Stopped: you wrote a message. {}", run.summary())), told: String::new(), step: None });
            }
            a.run_setup = None;
            a.turns.push(Turn::User(text));
        }
        // The Cast list folds away once a message goes: it is a choice made
        // before asking, and open it takes the room the answer needs.
        document::eval("document.getElementById('assistantCast')?.removeAttribute('open');");
        a.busy = true;
        a.run += 1;
        a.partial.clear();
        a.status = "Writing…".into();
        a.failed = false;
        // How to write shots, and which image model draws this comic: told
        // with every task that writes shots.
        let writing = (!checking && !making).then(|| {
            let library = ui.data.peek().clone();
            let length = p2p_core::state::load_app_settings(&library).assistant_shot_length;
            let family = a.chat_comic.as_deref().and_then(|id| art_family(&library, id));
            assistant::writing_note(&assistant::shot_guide(&library), &length, family.as_deref())
        });
        let mut instructions = if checking {
            assistant::render_check_instructions(&page_script, lettered)
        } else if making {
            let taken: Vec<String> = p2p_core::characters::load(&ui.data.peek()).iter()
                .filter(|c| open_character.as_ref().is_none_or(|(id, _)| id != c.id()))
                .map(|c| c.get("name").trim().to_string()).filter(|n| !n.is_empty()).collect();
            assistant::character_instructions(open_character.as_ref().map(|(_, sheet)| sheet.as_str()), &taken)
        } else if stepping {
            let (mut note, no_look) = steps_note(&ui.data.peek(), &a.cast, &asked);
            a.no_look = no_look;
            if let Some(run) = &a.to_end {
                note.push_str(&assistant::run_note(run));
            }
            note
        } else {
            rules + &assistant::library_note(&cast, &look) + &open_comic + &page_casts
        };
        if let Some(writing) = &writing {
            instructions.push_str(writing);
        }
        if let Some((_, panels, script)) = &revising {
            instructions.push_str(&assistant::revision_note(script, *panels));
            if looking {
                instructions.push_str(assistant::look_note());
                if !refs.is_empty() {
                    instructions.push_str(assistant::refs_note());
                }
            }
        }
        // Settings ▸ Assistant: limits, own rules, checks only when asked.
        {
            let library = ui.data.peek().clone();
            let set = p2p_core::state::load_app_settings(&library);
            if stepping && !set.assistant_check_after_draw {
                instructions = assistant::without_checks(&instructions);
            }
            instructions.push_str(&assistant::settings_note(set.assistant_most_panels, set.assistant_balloon_words, &assistant::own_rules(&library)));
        }
        let mut messages = vec![Message { role: "system", content: instructions, image: None, refs: Vec::new() }];
        // (the user wrote it, the message)
        let said: Vec<(bool, Message)> = a.turns.iter().filter_map(|turn| match turn {
            Turn::User(text) => Some((true, Message { role: "user", content: text.clone(), image: None, refs: Vec::new() })),
            Turn::Reply(reply) => Some((false, Message { role: "assistant", content: reply.text.clone(), image: None, refs: Vec::new() })),
            // A row the model is told nothing of: a run's summary.
            Turn::Step { told, .. } if told.is_empty() => None,
            Turn::Step { told, .. } => Some((false, Message { role: "user", content: told.clone(), image: None, refs: Vec::new() })),
            Turn::Problem(_) => None,
        }).collect();
        // A run to the end sends the request and the newest results only:
        // the comic's state is in the instructions, told afresh each time.
        let typed: Vec<bool> = said.iter().map(|(typed, _)| *typed).collect();
        let keep: Vec<usize> = if a.to_end.is_some() {
            assistant::run_window(&typed, assistant::RUN_MEMORY)
        } else {
            // Any other chat sends what fits in the model's memory, as its
            // server reports it (the loaded size first), newest first.
            let context = a.looked.get(&p2p_core::comfy::base(&a.settings.address))
                .and_then(|listed| listed.as_ref().ok())
                .and_then(|models| models.iter().find(|m| m.id == a.settings.model))
                .and_then(|m| m.loaded_context.or(m.context))
                .unwrap_or(assistant::USUAL_CONTEXT);
            let sizes: Vec<usize> = said.iter().map(|(_, message)| message.content.len()).collect();
            // By role: the kept chat starts with a user message, which
            // some models' chat templates require.
            let asks: Vec<bool> = said.iter().map(|(_, message)| message.role == "user").collect();
            assistant::chat_window(&sizes, &asks, assistant::chat_room(context, messages[0].content.len()))
        };
        let left_out = keep.first().copied().unwrap_or(said.len());
        a.left_out = if a.to_end.is_none() { left_out } else { 0 };
        if a.left_out > 0 {
            messages[0].content.push_str(&assistant::left_out_note(left_out));
        }
        messages.extend(said.into_iter().enumerate().filter(|(i, _)| keep.contains(i)).map(|(_, (_, message))| message));
        // The picture goes with the newest words only.
        if let Some(last) = messages.iter_mut().rev().find(|m| m.role == "user") {
            last.image = picture;
            last.refs = refs;
        }
        (a.settings.address.clone(), a.settings.model.clone(), messages, a.run)
    };
    // Run for the lifetime of the app state, even if the panel closes.
    dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
        // A check looks at the picture first, without the script, and then
        // judges from what it saw: see assistant::blind_look_instructions.
        let picture = messages.iter().rev().find(|m| m.role == "user").and_then(|m| m.image.clone());
        if let (true, Some(image)) = (checking, picture) {
            say(ui, "Looking at the page before reading the script…", false);
            let look = vec![
                Message { role: "system", content: assistant::blind_look_instructions().into(), image: None, refs: Vec::new() },
                Message { role: "user", content: "Describe this page.".into(), image: Some(image), refs: Vec::new() },
            ];
            let (a, m) = (address.clone(), model.clone());
            let (think, temperature) = (ui.assistant.peek().settings.think, ui.assistant.peek().settings.temperature);
            let cancel = Arc::new(AtomicBool::new(false));
            ui.assistant.write().cancel = Some(cancel.clone());
            let seen = tokio::task::spawn_blocking(move || chat(&a, &m, think, temperature, &look, &cancel, |_| {})).await;
            if ui.assistant.peek().run != run {
                return;
            }
            // If the first look fails, the check goes on in one pass, as before.
            if let Ok(Ok(text)) = seen {
                messages[0].content.push_str(&assistant::described_note(&assistant::without_thinking(&text)));
                messages.iter_mut().for_each(|m| m.image = None);
            }
            say(ui, "Comparing what it saw with the script…", false);
        }
        let mut retries = 0;
        let mut reloads = 0;
        let turn = loop {
            let (a, m, sent) = (address.clone(), model.clone(), messages.clone());
            let cancel = Arc::new(AtomicBool::new(false));
            let (heard, mut pieces) = tokio::sync::mpsc::unbounded_channel::<Heard>();
            let (think, temperature) = (ui.assistant.peek().settings.think, ui.assistant.peek().settings.temperature);
            {
                let mut state = ui.assistant.write();
                if state.run != run {
                    return;
                }
                state.cancel = Some(cancel.clone());
                state.partial.clear();
            }
            let asked = tokio::task::spawn_blocking(move || chat(&a, &m, think, temperature, &sent, &cancel, |piece| { let _ = heard.send(piece); }));
            // Ends when the request does: its sender is dropped with it.
            let mut so_far = String::new();
            while let Some(piece) = pieces.recv().await {
                if ui.assistant.peek().run != run {
                    continue;
                }
                match piece {
                    Heard::Text(more) => {
                        so_far.push_str(&more);
                        let mut state = ui.assistant.write();
                        state.partial = assistant::without_thinking(&so_far);
                        if state.status.starts_with("Thinking") {
                            state.status = "Writing…".into();
                        }
                    }
                    // Every 25th word is often enough for a counter.
                    Heard::Thinking(words) if words % 25 == 0 => say(ui, format!("Thinking… {words} words so far."), false),
                    Heard::Thinking(_) => {}
                }
            }
            let answer = asked.await;
            if ui.assistant.peek().run != run {
                return;
            }
            ui.assistant.write().partial.clear();
            let text = match answer {
                Ok(Ok(text)) => text,
                // A step that ends at once asks again while "unload after
                // every answer" is still unloading the model: the server
                // says so. Wait for it and ask again.
                Ok(Err(e)) if reloads < 3 && e.to_lowercase().contains("unload") => {
                    reloads += 1;
                    say(ui, "The model was being unloaded. Asking again…", false);
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
                Ok(Err(e)) => break Turn::Problem(e),
                Err(e) => break Turn::Problem(e.to_string()),
            };
            if checking {
                let script = assistant::without_thinking(&text).trim().to_string();
                break Turn::Reply(Reply { text, script, note: true, ..Reply::default() });
            }
            if making {
                let sheet = assistant::script_in(&text);
                let form = p2p_core::characters::form_from_sheet("", &sheet);
                let fields = p2p_core::characters::described(&form);
                if (fields == 0 || form[0].trim().is_empty()) && retries < 1 {
                    retries += 1;
                    messages.push(Message { role: "assistant", content: text, image: None, refs: Vec::new() });
                    messages.push(Message { role: "user", content: "Write the character as Label: value lines (Name, Gender, Age, Body, Hair, Eyes, Clothing…) in a fenced text block.".into(), image: None, refs: Vec::new() });
                    say(ui, "No character in the answer. Asking again…", false);
                    continue;
                }
                let check = if fields == 0 || form[0].trim().is_empty() {
                    Err("no character in the answer: a Name line and at least one of Body, Hair, Eyes, Clothing".to_string())
                } else {
                    Ok(format!("{} \u{00b7} @{}", form[0].trim(), p2p_core::characters::handle_of_form(&form)))
                };
                // The open character is only the one meant when the answer
                // names them: asked for somebody new with Silas open, Open in
                // Characters filled Silas's editor and Save wrote over him.
                let same = |(_, open): &&(String, String)| {
                    p2p_core::characters::form_from_sheet("", open)[0].trim().eq_ignore_ascii_case(form[0].trim())
                };
                let for_character = open_character.as_ref().filter(same).map(|(id, _)| id.clone());
                break Turn::Reply(Reply { text, script: sheet, check, retries, character: true, for_character, note: false, ..Reply::default() });
            }
            if stepping {
                // One step an answer: what a model writes after its first
                // step line (a second step) is dropped, so it is not run in
                // the first one's place and is not in what it is sent next.
                let text = assistant::up_to_step(&text);
                // A shot with an @ name nobody has is sent back like a bad
                // line; so is a page script the importer cannot read.
                let step = assistant::step_in(&text).map(|read| read.and_then(|step| step_problem(ui, &step).map(|()| step)));
                // A character written out with no step line under it.
                let step = step.or_else(|| {
                    let form = p2p_core::characters::form_from_sheet("", &assistant::script_in(&text));
                    (!form[0].trim().is_empty() && p2p_core::characters::described(&form) > 0).then(|| {
                        Err(format!("the character {} has no step line under it: end with Step: character {}", form[0].trim(), form[0].trim()))
                    })
                });
                // In a run to the end nobody is there to ask again: one more try.
                // Settings ▸ Assistant ▸ Fix tries (2: one here, two in a run).
                let fix_tries = p2p_core::state::load_app_settings(&ui.data.peek()).assistant_fix_tries as usize;
                let tries = if ui.assistant.peek().to_end.is_some() { fix_tries } else { fix_tries.saturating_sub(1) };
                let most_words = assistant::shot_words(&p2p_core::state::load_app_settings(&ui.data.peek()).assistant_shot_length).1;
                // A step the app cannot use says why under the answer, with
                // Try again: it used to leave words promising a step and
                // nothing to press.
                let (step, unusable) = match step {
                    Some(Err(problem)) if retries < tries => {
                        retries += 1;
                        messages.push(Message { role: "assistant", content: text, image: None, refs: Vec::new() });
                        messages.push(Message { role: "user", content: assistant::step_refusal(&problem), image: None, refs: Vec::new() });
                        say(ui, format!("The step line could not be read ({problem}). Asking again…"), false);
                        continue;
                    }
                    // Shots well past the chosen length: once more, shorter.
                    // The card still flags one the second answer leaves long.
                    Some(Ok(ref step)) if retries < tries && assistant::too_long(step, most_words).is_some() => {
                        retries += 1;
                        let ask = assistant::too_long(step, most_words).unwrap_or_default();
                        messages.push(Message { role: "assistant", content: text, image: None, refs: Vec::new() });
                        messages.push(Message { role: "user", content: ask, image: None, refs: Vec::new() });
                        say(ui, "The shot is longer than the shot guide asks. Asking for a shorter one…".to_string(), false);
                        continue;
                    }
                    Some(Ok(step)) => (Some(step), None),
                    Some(Err(problem)) => (None, Some(format!("The step in this answer cannot be used: {problem}. Try again asks the model once more."))),
                    None => (None, Some("This answer has no step line, so there is nothing to press. Answer it, or Try again to ask for a step.".to_string())),
                };
                let said = assistant::without_thinking(&text).lines()
                    .filter(|line| !line.trim().trim_matches(|c| c == '*' || c == '`').trim().to_lowercase().starts_with("step:"))
                    .collect::<Vec<_>>().join("\n").trim().to_string();
                let step_open = step.as_ref().is_some_and(|step| *step != assistant::Step::Done);
                let target = step.as_ref().and_then(|step| step_target(ui, step));
                break Turn::Reply(Reply { text, script: said, note: true, step, step_open, retries, unusable, target, ..Reply::default() });
            }
            let (script, layouts_dropped) = assistant::without_bad_layouts(&assistant::script_in(&text));
            let check = check(&script, revising.as_ref().map(|(_, panels, _)| *panels));
            let fix_tries = p2p_core::state::load_app_settings(&ui.data.peek()).assistant_fix_tries as usize;
            if let (Err(problem), true) = (&check, retries < fix_tries) {
                retries += 1;
                messages.push(Message { role: "assistant", content: text, image: None, refs: Vec::new() });
                messages.push(Message { role: "user", content: assistant::refusal(problem), image: None, refs: Vec::new() });
                say(ui, format!("The importer refused the script ({problem}). Asking for a fix, try {retries} of {fix_tries}…"), false);
                continue;
            }
            break Turn::Reply(Reply { text, script, check, retries, layouts_dropped, page: revising.as_ref().map(|(id, ..)| id.clone()), for_open: chosen == ADD, ..Reply::default() });
        };
        let mut a = ui.assistant.write();
        a.failed = matches!(turn, Turn::Problem(_));
        a.status = String::new();
        a.turns.push(turn);
        a.busy = false;
        a.cancel = None;
        // Free the graphics card for ComfyUI until the next message.
        let unload_after = a.settings.unload.then(|| (a.settings.address.clone(), a.settings.model.clone()));
        drop(a);
        if let Some((address, model)) = unload_after {
            let _ = tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(30))).await;
        }
        // A run to the end goes on with the step just proposed, once the
        // card is free for the image model.
        run_on(ui);
    });
    true
}

/// Send the newest message again: it and everything after it (the answer,
/// or what went wrong) are taken off, then it goes out as if just written.
fn resend(mut ui: Ui) {
    let last = {
        let a = ui.assistant.peek();
        if a.busy { return }
        a.turns.iter().rposition(|t| matches!(t, Turn::User(_)))
    };
    let Some(at) = last else { return };
    // Steps that ran after it changed the comic: taking their rows away
    // would leave their changes with no word of them in the chat.
    if ui.assistant.peek().turns[at..].iter().any(|t| matches!(t, Turn::Step { .. })) {
        ui.toast("info", "Steps ran after this message and their changes stay, so it cannot be sent again. Write a new message (Undo takes a step back).");
        return;
    }
    let text = match ui.assistant.write().turns.drain(at..).next() {
        Some(Turn::User(text)) => text,
        _ => return,
    };
    // Refused (no picture now): the message stays in the chat.
    if !send(ui, text.clone()) {
        ui.assistant.write().turns.push(Turn::User(text));
    }
}

/// Ask again for the newest answer: it goes, and the words before it are
/// sent again; after a step's result, the model is asked for the next step.
fn try_again(mut ui: Ui) {
    {
        let mut a = ui.assistant.write();
        if a.busy || !matches!(a.turns.last(), Some(Turn::Reply(_))) {
            return;
        }
        a.turns.pop();
    }
    if matches!(ui.assistant.peek().turns.last(), Some(Turn::User(_))) {
        resend(ui);
    } else {
        send(ui, String::new());
    }
}

/// End the running request: its connection is closed, so the server stops
/// writing, and nothing of its answer is kept.
fn stop(mut ui: Ui) {
    if ui.assistant.peek().running.is_some() && ui.gen.peek().busy() {
        crate::generate::cancel(ui);
    }
    if ui.assistant.peek().to_end.is_some() {
        run_end(ui, Err("you pressed Stop".into()));
    }
    let mut a = ui.assistant.write();
    // A stopped answer leaves its model loaded on the server: with "unload
    // after every answer" on, the card is freed here as after an answer.
    let unload_after = (a.busy && a.settings.unload && !a.settings.model.is_empty()).then(|| (a.settings.address.clone(), a.settings.model.clone()));
    a.running = None;
    a.halt();
    a.status = "Stopped.".into();
    a.failed = false;
    drop(a);
    if let Some((address, model)) = unload_after {
        dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
            // The server sees the closed connection first.
            tokio::time::sleep(Duration::from_secs(1)).await;
            let _ = tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(30))).await;
        });
    }
}

/// What the model of "step by step" is told: how to write a step, and the
/// open comic page by page.
/// What a page's Cast says of a character, for the Assistant: what the
/// page has them wear when that is not their usual outfit, then the note.
fn cast_said(c: &p2p_core::comic::Cast) -> String {
    use p2p_core::comic::Wears;
    let wears = match c.wears {
        Wears::Other if !c.outfit.trim().is_empty() => format!("wears {}", c.outfit.trim()),
        Wears::Usual | Wears::Other => String::new(),
        Wears::Shots => "what they wear changes on this page; say it in each shot".into(),
        Wears::Nothing => "wears nothing".into(),
    };
    [wears, c.note.trim().to_string()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(". ")
}

fn steps_note(library: &std::path::Path, chosen: &[String], asked: &[usize]) -> (String, bool) {
    use p2p_core::comic::{self, Output};
    let id = comic_projects::active(library);
    let Some(data) = comic_projects::data_for(library, &id) else { return (String::new(), false) };
    let title = comic_projects::list(library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    let open = comic::load_page(&data);
    let pages = comic::pages(&data);
    let people = p2p_core::characters::load(library);
    let states: Vec<assistant::PageState> = pages.iter().map(|page| {
        let renders = comic::renders(&data, page.id());
        assistant::PageState {
            name: page.name.clone(),
            shots: page.layout.reading_order().into_iter().map(|i| page.text(i).to_string()).collect(),
            letters: page.layout.reading_order().into_iter().map(|i| comic_script::lettering_lines(page, i)).collect(),
            renders: renders.len(),
            lettered: renders.first().is_some_and(|render| matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay)),
            words: (0..page.layout.panels.len()).map(|i| page.lettering(i).iter().filter(|row| !row.text.trim().is_empty()).count()).sum(),
            approved: page.approved_render().is_some(),
            panel_by_panel: page.panel_by_panel,
            shapes: page.layout.reading_order().into_iter()
                .map(|i| page.layout.panels.get(i).map_or("square", |p| assistant::panel_shape(p.w, p.h))).collect(),
            wears: page.cast.iter().filter_map(|k| {
                let handle = people.iter().find(|c| c.id() == k.id).map(p2p_core::characters::handle).filter(|h| !h.is_empty())?;
                Some((handle, k.wears.written(&k.outfit)?))
            }).collect(),
        }
    }).collect();
    let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
    let at = pages.iter().position(|page| page.id() == open.id()).map(|i| comic::step_number(&names, i));
    let cast: Vec<(String, String, String)> = given_cast(&pages, &people, chosen, &id).into_iter()
        .map(|c| (p2p_core::characters::handle(c), c.get("name").trim().to_string(), comic::sheet(c)))
        .collect();
    let style = comic::load_comic(&data).style;
    (assistant::step_instructions(&title, &style, &cast, &states, at, asked), style.trim().is_empty())
}

/// The family of image models that draws comic `id`: from the workflow
/// Style Lab's Use settings for comic saved, else the Generate panel's.
/// None when no model file or workflow name says.
pub fn art_family(library: &std::path::Path, id: &str) -> Option<String> {
    let named = |value: &serde_json::Value| -> Option<String> {
        let mut texts: Vec<String> = value["name"].as_str().map(str::to_owned).into_iter().collect();
        for node in value["nodes"].as_object().into_iter().flat_map(|nodes| nodes.values()) {
            for key in ["unet_name", "ckpt_name", "model_name"] {
                texts.extend(node["inputs"][key].as_str().map(str::to_owned));
            }
        }
        texts.iter().find_map(|text| crate::edit_models::family_of(text).map(|family| family.name.to_string())
            .or_else(|| text.to_lowercase().contains("ideogram").then(|| "Ideogram 4.6".to_string())))
    };
    let comic = comic_projects::data_for(library, id)?;
    let own = std::fs::read(comic.join("style-lab").join("active-workflow.json")).ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    if let Some(own) = own {
        return named(&own);
    }
    let panel = serde_json::json!({
        "name": p2p_core::comfy::Settings::load(library).workflow_name,
        "nodes": p2p_core::comfy::load_workflow(library).map(serde_json::Value::Object),
    });
    named(&panel)
}

/// Who the step-by-step model is given an @ name for: everyone on a page's
/// cast, everyone ticked under Cast in the panel, and everyone saved with
/// the comic (made for it, on a page yet or not). Its steps may name
/// only these: another library character with a fitting @ name is not
/// theirs to draw (a made-up "@bolt" found somebody's robot owl).
fn given_cast<'a>(pages: &[p2p_core::comic::Page], people: &'a [p2p_core::characters::Character], chosen: &[String], comic: &str) -> Vec<&'a p2p_core::characters::Character> {
    let mut given: Vec<&p2p_core::characters::Character> = Vec::new();
    let made = people.iter().filter(|c| !comic.is_empty() && c.project_id() == comic).map(|c| c.id());
    let ids = pages.iter().flat_map(|page| page.cast.iter().map(|k| k.id.as_str())).chain(chosen.iter().map(String::as_str)).chain(made);
    for c in ids.filter_map(|id| people.iter().find(|c| c.id() == id)) {
        let handle = p2p_core::characters::handle(c);
        if !handle.is_empty() && !given.iter().any(|g| p2p_core::characters::handle(g) == handle) {
            given.push(c);
        }
    }
    given
}

/// `given_cast` for the comic open now.
fn given_now(ui: Ui) -> Vec<p2p_core::characters::Character> {
    let library = ui.data.peek().clone();
    let people = p2p_core::characters::load(&library);
    let pages = comic_projects::data_for(&library, &comic_projects::active(&library)).map(|data| p2p_core::comic::pages(&data)).unwrap_or_default();
    let chosen = ui.assistant.peek().cast.clone();
    given_cast(&pages, &people, &chosen, &comic_projects::active(&library)).into_iter().cloned().collect()
}

/// Why a write or revise step cannot run as it is written: an @ name nobody
/// has, or a page script the importer cannot read. Checked when the model
/// proposes it and again on Go, after the user changed it on the card.
fn step_problem(ui: Ui, step: &assistant::Step) -> Result<(), String> {
    let given = given_now(ui);
    let unknown = |words: &str| {
        let unknown = p2p_core::characters::mentioned(words, &given).1;
        if unknown.is_empty() { Ok(()) } else {
            Err(format!("@{} is not one of the @ names given; use only those, or make a new character first (Step: character <Name>)", unknown.join(", @")))
        }
    };
    match step {
        assistant::Step::Revise { shot, .. } if shot.trim().is_empty() => Err("the new shot is empty".into()),
        assistant::Step::Revise { shot, .. } => unknown(shot),
        assistant::Step::Wears { who, .. } if p2p_core::comic::wearer(who, &given).is_none() =>
            Err(format!("@{who} is not one of the @ names given; use only the @ names given")),
        assistant::Step::Write { script, .. } => {
            let parsed = comic_script::parse(&assistant::page_script(script)).map_err(|e| format!("the page's script cannot be read ({e})"))?;
            if parsed.pages.len() != 1 {
                return Err(format!("a write step takes one page; the script has {}. Write one page, then the next in the next step", parsed.pages.len()));
            }
            // A Wears line for somebody it was not given.
            if let Some((who, ..)) = parsed.pages[0].script_wears.iter().find(|(who, ..)| p2p_core::comic::wearer(who, &given).is_none()) {
                return Err(format!("the Wears line names {who}, and no character has that @ name; use only the @ names given"));
            }
            unknown(&parsed.pages[0].texts.join("\n"))
        }
        assistant::Step::Character { name, sheet } => character_problem(ui, &p2p_core::characters::form_from_sheet(name, sheet)),
        assistant::Step::Change { who, sheet } => match p2p_core::comic::wearer(who, &given) {
            None => Err(format!("@{who} is not one of the @ names given; use a character step for somebody new")),
            Some(c) if p2p_core::characters::changed(c, sheet).0.is_empty() => Err(format!("the lines given are what @{who} has already; give only lines that change")),
            Some(_) => Ok(()),
        },
        // Pictures are drawn only of characters made for this comic: a
        // shared library character is the user's to change.
        assistant::Step::Picture { who } => match p2p_core::comic::wearer(who, &given) {
            None => Err(format!("@{who} is not one of the @ names given; make them a character first")),
            Some(c) if c.project_id() != comic_projects::active(&ui.data.peek()) =>
                Err(format!("@{who} is a character of the user's library, not one made for this comic: draw pictures only of characters you made in this comic")),
            // The step draws the same front view each time: a second one
            // was a wasted art run (seen in a run, the same cub twice).
            Some(c) if !c.get(&format!("imagePath{}", p2p_core::characters::REFERENCE_SLOTS[0])).is_empty() =>
                Err(format!("@{who} has a reference picture already; draw one only for a character with none, then go on with the pages")),
            Some(c) if crate::characters::free_reference_slot(c).is_none() => Err(crate::characters::full_references(c)),
            Some(_) => Ok(()),
        },
        _ => Ok(()),
    }
}

/// What a write step would do to the lettering its page has, as (a warning,
/// the words): kept when the script has no lettering lines, else how many
/// pieces go. None when the page has no lettering or nothing is lost.
fn write_lettering(ui: Ui, number: usize, script: &str) -> Option<(bool, String)> {
    let library = ui.data.peek().clone();
    let data = comic_projects::data_for(&library, &comic_projects::active(&library))?;
    let pages = p2p_core::comic::pages(&data);
    let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
    let page = pages.get(p2p_core::comic::step_place(&names, number)?)?;
    let had: usize = (0..page.layout.panels.len()).map(|i| page.lettering(i).len()).sum();
    let written = comic_script::parse(&assistant::page_script(script)).ok()?.pages.into_iter().next()?;
    let new: usize = (0..written.layout.panels.len()).map(|i| written.lettering(i).len()).sum();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    match (had, new) {
        (0, _) => None,
        (_, 0) => Some((false, format!("This script has no lettering lines, so the page keeps the {had} lettering piece{} it has.", s(had)))),
        _ if new < had => Some((true, format!("The page has {had} lettering piece{} and this script has {new}: the script's take their place, so {} go. Undo puts them back.", s(had), had - new))),
        _ => None,
    }
}

/// Whether the page a step names has work on it: a shot or a render. A
/// run deletes only an empty page (a cover the user asked away).
fn page_has_work(ui: Ui, number: usize) -> bool {
    let library = ui.data.peek().clone();
    let Some(data) = comic_projects::data_for(&library, &comic_projects::active(&library)) else { return true };
    let pages = p2p_core::comic::pages(&data);
    let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
    let Some(page) = p2p_core::comic::step_place(&names, number).and_then(|at| pages.get(at)) else { return false };
    (0..page.layout.panels.len()).any(|i| !page.text(i).trim().is_empty()) || !p2p_core::comic::renders(&data, page.id()).is_empty()
}

/// What a Revise or Write card says against the shot guide, found without
/// a model (too long, a sound, time passing, a "no …"), and for a Revise
/// the whole prompt the image model gets with the new shot in its panel.
fn shot_review(ui: Ui, step: &assistant::Step) -> (Vec<String>, Option<String>) {
    use assistant::Step;
    let library = ui.data.peek().clone();
    let most = assistant::shot_words(&p2p_core::state::load_app_settings(&library).assistant_shot_length).1;
    match step {
        Step::Revise { page, panel, shot } => {
            let people = given_now(ui);
            let warnings = assistant::shot_warnings(shot, most).into_iter().chain(assistant::sheet_repeats(shot, &people))
                .map(|w| format!("This shot: {w}.")).collect();
            let prompt = (|| {
                let data = comic_projects::data_for(&library, &comic_projects::active(&library))?;
                let pages = p2p_core::comic::pages(&data);
                let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
                let mut changed = pages.get(p2p_core::comic::step_place(&names, *page)?)?.clone();
                let at = *changed.layout.reading_order().get(panel.checked_sub(1)?)?;
                if changed.texts.len() <= at {
                    changed.texts.resize(at + 1, String::new());
                }
                changed.texts[at] = shot.clone();
                let people = p2p_core::characters::load(&library);
                changed.prompt(p2p_core::comic::Output::Art, &p2p_core::comic::load_comic(&data).style, &people).ok()
            })();
            (warnings, prompt)
        }
        Step::Write { script, .. } => {
            let Some(page) = comic_script::parse(&assistant::page_script(script)).ok().and_then(|s| s.pages.into_iter().next()) else {
                return (Vec::new(), None);
            };
            let people = given_now(ui);
            let warnings = page.layout.reading_order().into_iter().enumerate()
                .flat_map(|(n, i)| assistant::shot_warnings(page.text(i), most).into_iter().chain(assistant::sheet_repeats(page.text(i), &people))
                    .map(move |w| format!("Panel {}: {w}.", n + 1)).collect::<Vec<_>>())
                .collect();
            (warnings, None)
        }
        _ => (Vec::new(), None),
    }
}

/// Go on a step card: the Comic view runs it; a check then looks at the
/// page; what came of it goes to the model, which proposes the next step.
fn go(mut ui: Ui, index: usize) {
    let step = {
        let mut a = ui.assistant.write();
        if a.busy {
            return;
        }
        let Some(Turn::Reply(reply)) = a.turns.get_mut(index) else { return };
        if !reply.step_open {
            return;
        }
        let Some(step) = reply.step.clone() else { return };
        (step, reply.target.clone())
    };
    let (step, target) = step;
    if step.page().is_some() && step_target(ui, &step) != target {
        ui.toast("error", "The pages were moved, added or deleted since this was proposed, so its page number names another page now. Ask again.");
        return;
    }
    // The user may have changed the shot or the script on the card.
    if let Err(problem) = step_problem(ui, &step) {
        ui.toast("error", format!("This step cannot run yet: {problem}."));
        return;
    }
    if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
        reply.step_open = false;
    }
    start(ui, step, index);
}

/// A button on the newest step's row: run that step again (Try again,
/// Again), or take its change back (Undo). A card waiting for Go closes.
fn rerun(mut ui: Ui, step: assistant::Step) {
    {
        let mut a = ui.assistant.write();
        if a.busy {
            return;
        }
        for turn in a.turns.iter_mut() {
            if let Turn::Reply(reply) = turn {
                reply.step_open = false;
            }
        }
    }
    // No card is running: the status line and Stop below the chat show it.
    start(ui, step, usize::MAX);
}

/// Run `step` in the Comic view and tell the model what came of it;
/// `index` is the reply whose card shows it running.
fn start(mut ui: Ui, step: assistant::Step, index: usize) {
    let run = {
        let mut a = ui.assistant.write();
        a.busy = true;
        a.run += 1;
        a.running = Some(index);
        a.status = format!("Running: {}…", step.title());
        a.failed = false;
        a.run
    };
    // The step's page is shown in the tab the step works in: Lettering
    // for a letter step, Page for words, layout and art. A step with no
    // tab of its own (open, check, approve) leaves Edit and Lettering as
    // they are, and goes to Page from the tabs that show no page.
    match step.tab() {
        Some(tab) => {
            let id = match tab {
                assistant::Tab::Page => "comicPageViewBtn",
                assistant::Tab::Edit => "comicEditViewBtn",
                assistant::Tab::Lettering => "comicLetteringPreviewBtn",
            };
            document::eval(&format!("{{ const b = document.getElementById('{id}'); if (b && b.getAttribute('aria-pressed') !== 'true') b.click(); }}"));
        }
        None if step.page().is_some() => {
            document::eval("if (['comicStartBtn','comicStyleLabBtn','comicCharactersBtn','comicFinalProofBtn'].some(id => document.getElementById(id)?.getAttribute('aria-pressed') === 'true')) document.getElementById('comicPageViewBtn')?.click();");
        }
        None => {}
    }
    dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
        let outcome = if let assistant::Step::Character { name, sheet } = &step {
            make_character(ui, name, sheet)
        } else if let assistant::Step::Change { who, sheet } = &step {
            change_character(ui, who, sheet)
        } else if let assistant::Step::Picture { who } = &step {
            match p2p_core::comic::wearer(who, &given_now(ui)).map(|c| c.id().to_string()) {
                Some(id) => crate::characters::make_reference(ui, &id).await,
                None => Err(format!("No character has the @ name @{who}.")),
            }
        } else if *ui.comic_view.peek() {
            ui.agent_done.set(None);
            ui.agent_step.set(Some((run, step.clone())));
            loop {
                tokio::time::sleep(Duration::from_millis(300)).await;
                if ui.assistant.peek().run != run {
                    return;
                }
                let done = ui.agent_done.peek().clone();
                if let Some((r, outcome)) = done.filter(|(r, _)| *r == run) {
                    let _ = r;
                    break outcome;
                }
            }
        } else {
            Err("The Comic view is closed. Open it on the comic, then press Go again.".into())
        };
        let outcome = match (&step, outcome) {
            (assistant::Step::Check { .. }, Ok(_)) => check_open_page(ui, run).await,
            (_, outcome) => outcome,
        };
        if ui.assistant.peek().run != run {
            return;
        }
        // A row button, not a card: the model did not propose this.
        let pressed = match (&step, index == usize::MAX) {
            (assistant::Step::Undo { .. }, true) => "The user pressed Undo on the step before: they did not want that change. Do not make it again unless they ask; go on with the rest, or ask what they want instead.\n",
            (_, true) => "The user pressed the button to run this step again.\n",
            _ => "",
        };
        // A run to the end counts the step; a failed one ends the run.
        let ended = ui.assistant.write().to_end.as_mut().and_then(|run| run.ran(&step, &outcome));
        let told = format!("{pressed}{}{}", assistant::step_result(&step, &outcome),
            if ended.is_some() { "\nThe run to the end has stopped here: steps wait for the user's Go again." } else { "" });
        {
            let mut a = ui.assistant.write();
            a.busy = false;
            a.running = None;
            a.cancel = None;
            a.failed = outcome.is_err();
            a.status = String::new();
            a.turns.push(Turn::Step { title: step.title(), outcome, told, step: Some(step.clone()) });
        }
        // Tried again from the step's row; the Assistant is asked what to do, as after any failed step.
        if let Some(why) = ended {
            run_end(ui, Err(why));
        }
        // The summary row is the newest turn then; the model is asked all the same.
        ask_next(ui);
    });
}

/// Open in Characters on a "Make a character" answer.
fn put_in_editor(ui: Ui, index: usize) {
    let Some((sheet, onto)) = (match ui.assistant.peek().turns.get(index) {
        Some(Turn::Reply(reply)) => Some((reply.script.clone(), reply.for_character.clone())),
        _ => None,
    }) else { return };
    crate::characters::fill_editor(ui, &p2p_core::characters::form_from_sheet("", &sheet), onto.as_deref());
}

/// Save on a "Make a character" answer: kept with the open comic, as the
/// character step does it, and ticked under Cast.
fn save_character(mut ui: Ui, index: usize) {
    let Some(sheet) = (match ui.assistant.peek().turns.get(index) {
        Some(Turn::Reply(reply)) if !reply.imported => Some(reply.script.clone()),
        _ => None,
    }) else { return };
    match make_character(ui, "", &sheet) {
        Ok(_) => {
            if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
                reply.imported = true;
            }
            let form = p2p_core::characters::form_from_sheet("", &sheet);
            ui.toast("success", format!("{} is saved in Characters, with this comic, as @{}.", form[0].trim(), p2p_core::characters::handle_of_form(&form)));
        }
        // What the model is told after the colon is not for the user.
        Err(why) => ui.toast("error", format!("Not saved: {}.", why.split_once(": ").map_or(why.as_str(), |(first, _)| first))),
    }
}

/// The character step: saved with the open comic and ticked under Cast.
fn make_character(mut ui: Ui, name: &str, sheet: &str) -> Result<String, String> {
    let form = p2p_core::characters::form_from_sheet(name, sheet);
    character_problem(ui, &form)?;
    let made = crate::characters::save_made(ui, &form)?;
    let handle = p2p_core::characters::handle_of_form(&form);
    let mut a = ui.assistant.write();
    if !a.cast.iter().any(|id| id == made.id()) {
        a.cast.push(made.id().to_string());
    }
    Ok(format!("{} is saved to Characters with this comic and ticked under Cast as @{handle}. Write them as @{handle} in shots.", form[0].trim()))
}

/// A change step on Go: the lines it changes go into the character in
/// Characters (B4: "give Mira a scar from now on" ended in nothing).
fn change_character(mut ui: Ui, who: &str, sheet: &str) -> Result<String, String> {
    let library = ui.data.peek().clone();
    let given = given_now(ui);
    let mut c = p2p_core::comic::wearer(who, &given).cloned().ok_or_else(|| format!("No character has the @ name @{who}."))?;
    let (lines, form) = p2p_core::characters::changed(&c, sheet);
    if lines.is_empty() {
        return Err(format!("Nothing in it changes @{who}: those lines are what they have already."));
    }
    p2p_core::characters::save(&library, &mut c, &form, &[]).map_err(|e| format!("{} could not be saved: {e}", c.get("name").trim()))?;
    ui.builder.write().characters = p2p_core::characters::load(&library);
    ui.reload();
    let said: Vec<String> = lines.iter().map(|(label, _, new)| format!("{label}: {new}")).collect();
    Ok(format!("@{who} is changed in Characters ({}). Pages drawn before keep the old look until they are drawn again.", said.join("; ")))
}

/// What a change card shows: each line as it was and as it will be, and
/// whether the character is shared with other comics.
fn change_lines(ui: Ui, who: &str, sheet: &str) -> (Vec<(&'static str, String, String)>, Option<String>) {
    let given = given_now(ui);
    let Some(c) = p2p_core::comic::wearer(who, &given) else { return (Vec::new(), None) };
    let shared = (c.project_id() != comic_projects::active(&ui.data.peek()))
        .then(|| format!("{} is in your library, not only this comic: the change shows in every comic they are in.", c.get("name").trim()));
    (p2p_core::characters::changed(c, sheet).0, shared)
}

/// Why a character the model wrote cannot be saved: a name or @ name
/// somebody has, or nothing that can be drawn.
fn character_problem(ui: Ui, form: &p2p_core::characters::Form) -> Result<(), String> {
    let name = form[0].trim();
    if name.is_empty() {
        return Err("the character has no name".into());
    }
    if p2p_core::characters::described(form) == 0 {
        return Err("the character has no fields that say how they look (Body, Hair, Eyes, Clothing…)".into());
    }
    let people = p2p_core::characters::load(&ui.data.peek());
    let given = given_now(ui);
    let handle = p2p_core::characters::handle_of_form(form);
    let ours = |c: &p2p_core::characters::Character| given.iter().any(|g| g.id() == c.id());
    // Somebody of this comic: written by @ name. Somebody else of the
    // user's library with that name: this one needs another.
    if let Some(same) = people.iter().find(|c| c.get("name").trim().eq_ignore_ascii_case(name)) {
        return Err(if ours(same) {
            format!("{name} is in this comic already, as @{}: write them by that @ name, with no character step", p2p_core::characters::handle(same))
        } else {
            format!("{name} is the name of somebody else in the library, who is not in this comic: give this character another name and @ name")
        });
    }
    if let Some(other) = people.iter().find(|c| p2p_core::characters::handle(c) == handle) {
        return Err(if ours(other) {
            format!("@{handle} is {} of this comic already: give this character another @ name line", other.get("name").trim())
        } else {
            format!("@{handle} is the @ name of {}, somebody else in the library, who is not in this comic: give this character another @ name line", other.get("name").trim())
        });
    }
    Ok(())
}

/// The id of the page a step's number names in the open comic now (0 is
/// the cover). None for a step with no page, or a number with no page.
fn step_target(ui: Ui, step: &assistant::Step) -> Option<String> {
    let number = step.page()?;
    let library = ui.data.peek().clone();
    let data = comic_projects::data_for(&library, &comic_projects::active(&library))?;
    let pages = p2p_core::comic::pages(&data);
    let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
    p2p_core::comic::step_place(&names, number).and_then(|at| pages.get(at)).map(|page| page.id().to_string())
}

/// The Cast list as shown: the open comic's own characters first, then
/// those ticked, then the rest, each part by name; only those whose name
/// or @ name holds `find`.
fn cast_rows(people: &[(String, String, String, String)], ticked: &[String], comic: Option<&str>, find: &str) -> Vec<(String, String)> {
    let find = find.trim().trim_start_matches('@').to_lowercase();
    let mut rows: Vec<&(String, String, String, String)> = people.iter()
        .filter(|(_, name, _, handle)| find.is_empty() || name.to_lowercase().contains(&find) || handle.contains(&find))
        .collect();
    rows.sort_by_key(|(id, name, project, _)| (comic != Some(project.as_str()), !ticked.contains(id), name.to_lowercase()));
    rows.into_iter().map(|(id, name, ..)| (id.clone(), name.clone())).collect()
}

/// Ask the model for its next step, after a step's row (and, when a run to
/// the end stopped on it, the run's summary row).
fn ask_next(ui: Ui) {
    if matches!(ui.assistant.peek().turns.last(), Some(Turn::Step { .. })) {
        send(ui, String::new());
    }
}

/// Run to the end on a step card: its check list opens on the card.
fn run_setup(mut ui: Ui, index: usize) {
    // Whether the comic has a look, as it is now (not as of the last message).
    let library = ui.data.peek().clone();
    let no_look = comic_projects::data_for(&library, &comic_projects::active(&library))
        .is_some_and(|data| p2p_core::comic::load_comic(&data).style.trim().is_empty());
    let mut a = ui.assistant.write();
    if a.busy || a.to_end.is_some() {
        return;
    }
    a.no_look = no_look;
    // Checks are offered when the chosen model is known to see pictures.
    let sees = a.looked.get(&p2p_core::comfy::base(&a.settings.address)).and_then(|answer| answer.as_ref().ok())
        .and_then(|models| models.iter().find(|m| m.id == a.settings.model)).and_then(|m| m.vision) == Some(true);
    a.run_setup = Some(RunSetup { index, lettering: assistant::RunLettering::Hand, checks: sees, max_art: 3, max_steps: 80, pictures: false });
}

/// Start on the check list: the run begins with the card it is on.
fn run_begin(mut ui: Ui) {
    let index = {
        let mut a = ui.assistant.write();
        let Some(setup) = a.run_setup.take() else { return };
        if a.busy || !matches!(a.turns.get(setup.index), Some(Turn::Reply(Reply { step_open: true, .. }))) {
            return;
        }
        let mut run = assistant::Run::new(setup.lettering, setup.checks, setup.max_art, setup.max_steps);
        run.pictures = setup.pictures;
        a.to_end = Some(run);
        setup.index
    };
    run_card(ui, index);
}

/// A run to the end, after the model answered: go on with its newest
/// answer, or end the run when the model could not be asked.
fn run_on(ui: Ui) {
    let (index, failed) = {
        let a = ui.assistant.peek();
        if a.to_end.is_none() || a.busy {
            return;
        }
        match a.turns.last() {
            Some(Turn::Reply(_)) => (a.turns.len() - 1, None),
            Some(Turn::Problem(why)) => (0, Some(format!("the Assistant's model could not be asked ({})", why.trim_end_matches('.')))),
            _ => return,
        }
    };
    match failed {
        Some(why) => run_end(ui, Err(why)),
        None => run_card(ui, index),
    }
}

/// A run to the end and the answer at `index`: run the step it proposed,
/// tell the model why not, or end the run.
fn run_card(mut ui: Ui, index: usize) {
    use assistant::RunNext;
    let (step, next) = {
        let a = ui.assistant.peek();
        let (Some(run), Some(Turn::Reply(reply))) = (a.to_end.as_ref(), a.turns.get(index)) else { return };
        // Its card was answered by hand meanwhile.
        if a.busy || (reply.step.as_ref().is_some_and(|step| *step != assistant::Step::Done) && !reply.step_open) {
            return;
        }
        let drops = match &reply.step {
            Some(assistant::Step::Write { page, script }) => write_lettering(ui, *page, script).is_some_and(|(warn, _)| warn),
            Some(assistant::Step::Delete { page }) => page_has_work(ui, *page),
            _ => false,
        };
        (reply.step.clone(), run.next(reply.step.as_ref(), drops))
    };
    match next {
        RunNext::Go(step) => {
            if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
                reply.step = Some(step.clone());
                reply.step_open = false;
            }
            start(ui, step, index);
        }
        RunNext::Tell(told) => {
            {
                let mut a = ui.assistant.write();
                if let Some(run) = a.to_end.as_mut() {
                    run.turned_down += 1;
                }
                if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
                    reply.step_open = false;
                }
                let title = step.map_or_else(String::new, |step| step.title());
                // The user sees why, as the model's first sentence says it.
                let why = told.split_once(". ").map_or_else(|| told.clone(), |(first, _)| format!("{first}."));
                a.turns.push(Turn::Step { title, outcome: Err(why), told, step: None });
            }
            send(ui, String::new());
        }
        RunNext::Stop(why) => run_end(ui, Err(why)),
        RunNext::Finished => run_end(ui, Ok(())),
    }
}

/// End a run to the end: a row in the chat says what it did and why it
/// stopped. The model is not told (the row's `told` is empty).
fn run_end(mut ui: Ui, outcome: Result<(), String>) {
    let mut a = ui.assistant.write();
    let Some(run) = a.to_end.take() else { return };
    let summary = run.summary();
    let outcome = match outcome {
        Ok(()) => Ok(format!("Finished. {summary}")),
        Err(why) => Err(format!("Stopped: {why}. {summary}")),
    };
    a.turns.push(Turn::Step { title: "Run to the end".into(), outcome, told: String::new(), step: None });
}

/// Skip on a step card: the model is told, and proposes another.
fn skip(mut ui: Ui, index: usize) {
    let title = {
        let mut a = ui.assistant.write();
        if a.busy {
            return;
        }
        let Some(Turn::Reply(reply)) = a.turns.get_mut(index) else { return };
        if !reply.step_open {
            return;
        }
        reply.step_open = false;
        let Some(step) = reply.step.clone() else { return };
        let title = step.title();
        a.turns.push(Turn::Step { title: title.clone(), outcome: Err("Skipped.".into()), told: format!("The user skipped the step: {title}. They do not want it: do not propose it again. Propose a different step, or end with Step: done and ask what they want instead."), step: None });
        title
    };
    let _ = title;
    send(ui, String::new());
}

/// Stop on a waiting step card: nothing runs; the user says what next.
fn stop_steps(mut ui: Ui, index: usize) {
    let mut a = ui.assistant.write();
    if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
        reply.step_open = false;
    }
    a.status = "Stopped. Say what to do next.".into();
    a.failed = false;
}

/// Characters' "From a picture…": the Assistant's model looks at `bytes`
/// and describes the character in it. Its fields, or why there are none.
pub(crate) async fn read_character_picture(mut ui: Ui, bytes: Vec<u8>) -> Result<p2p_core::characters::Form, String> {
    use base64::Engine;
    let settings = ui.assistant.peek().settings.clone();
    if !settings.enabled || settings.model.is_empty() {
        return Err("Reading a picture needs the Assistant: turn it on in Settings \u{25b8} Assistant and choose a model that can see pictures.".into());
    }
    if ui.assistant.peek().busy {
        return Err("The Assistant is answering another request. Try again when it has finished.".into());
    }
    let small = assistant::small_picture_of(&bytes, 1024).ok_or("This file could not be read as a picture.")?;
    let picture = format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(small));
    let taken: Vec<String> = p2p_core::characters::load(&ui.data.peek()).iter()
        .map(|c| c.get("name").trim().to_string()).filter(|n| !n.is_empty()).collect();
    let messages = vec![
        Message { role: "system", content: assistant::picture_character_instructions(&taken), image: None, refs: Vec::new() },
        Message { role: "user", content: "Describe the character in this picture.".into(), image: Some(picture), refs: Vec::new() },
    ];
    let (address, model, think, temperature) = (settings.address.clone(), settings.model.clone(), settings.think, settings.temperature);
    let cancel = Arc::new(AtomicBool::new(false));
    ui.assistant.write().cancel = Some(cancel.clone());
    let answer = tokio::task::spawn_blocking(move || chat(&address, &model, think, temperature, &messages, &cancel, |_| {}))
        .await.map_err(|e| e.to_string())?;
    // Unload after every answer, as the Assistant's own answers do.
    if settings.unload {
        let (address, model) = (settings.address.clone(), settings.model.clone());
        let _ = tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(30))).await;
    }
    let text = assistant::without_thinking(&answer?);
    let block = assistant::script_in(&text);
    let form = p2p_core::characters::form_from_sheet("", if block.trim().is_empty() { &text } else { &block });
    if p2p_core::characters::described(&form) == 0 {
        let said: String = text.trim().chars().take(160).collect();
        return Err(format!("The model described no character, so nothing was filled in. A model that cannot see pictures answers like this; choose one that can in Settings \u{25b8} Assistant. It said: \u{201c}{said}\u{201d}"));
    }
    Ok(form)
}

/// The check step: the open page's newest render, looked at first, then
/// compared with its script (see `assistant::blind_look_instructions`).
async fn check_open_page(ui: Ui, run: u64) -> Result<String, String> {
    let library = ui.data.peek().clone();
    let (id, _, script) = open_page(&library).ok_or("No page is open.")?;
    let data = comic_projects::data_for(&library, &comic_projects::active(&library)).ok_or("No comic is open.")?;
    let newest = p2p_core::comic::renders(&data, &id).first().map(|render| (id.clone(), render.id.clone()));
    let (picture, lettered) = open_render(&library, newest).ok_or("This page has no picture to check.")?;
    let settings = ui.assistant.peek().settings.clone();
    let ask = move |messages: Vec<Message>| {
        let (address, model, think, temperature) = (settings.address.clone(), settings.model.clone(), settings.think, settings.temperature);
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ui = ui;
        ui.assistant.write().cancel = Some(cancel.clone());
        tokio::task::spawn_blocking(move || chat(&address, &model, think, temperature, &messages, &cancel, |_| {}))
    };
    say(ui, "Checking: looking at the page before reading the script…", false);
    let seen = ask(vec![
        Message { role: "system", content: assistant::blind_look_instructions().into(), image: None, refs: Vec::new() },
        Message { role: "user", content: "Describe this page.".into(), image: Some(picture), refs: Vec::new() },
    ]).await.map_err(|e| e.to_string())??;
    if ui.assistant.peek().run != run {
        return Err("Stopped.".into());
    }
    say(ui, "Checking: comparing what it saw with the script…", false);
    let found = ask(vec![
        Message { role: "system", content: assistant::render_check_instructions(&script, lettered) + &assistant::described_note(&assistant::without_thinking(&seen)), image: None, refs: Vec::new() },
        Message { role: "user", content: "Check the page.".into(), image: None, refs: Vec::new() },
    ]).await.map_err(|e| e.to_string())??;
    Ok(assistant::without_thinking(&found).trim().to_string())
}

/// Show the script rules folder in the system's file manager.
pub(crate) fn open_tasks_folder(mut ui: Ui) {
    let data = ui.data.peek().clone();
    if let Err(e) = assistant::seed_tasks(&data) {
        return ui.toast("error", format!("The script rules folder could not be made: {e}"));
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(assistant::tasks_dir(&data)).spawn() {
        ui.toast("error", format!("The script rules folder could not be opened: {e}"));
    }
}

/// Hand the revision of turn `index` to the Comic view, which puts it on its
/// open page if that is still the page it was written for.
fn apply(mut ui: Ui, index: usize) {
    let Some(Turn::Reply(reply)) = ui.assistant.peek().turns.get(index).cloned() else { return };
    let Some(page) = reply.page else { return };
    if !*ui.comic_view.peek() {
        return ui.toast("error", "Open the Comic view on the page this revision was written for, then apply it.");
    }
    match comic_script::parse(&reply.script) {
        Ok(mut script) if !script.pages.is_empty() => ui.page_revision.set(Some((page, script.pages.remove(0), index))),
        Ok(_) => {}
        Err(e) => ui.toast("error", e.to_string()),
    }
}

/// The Comic view put the revision of turn `index` on its page.
pub(crate) fn applied(mut ui: Ui, index: usize) {
    if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
        reply.imported = true;
    }
}

/// A comic was made in the import dialog from the script of turn `index`:
/// give its pages their cast, and open it.
fn imported(mut ui: Ui, index: usize, id: String, added: bool) {
    let library = ui.data.peek().clone();
    let cast = chosen_cast(ui);
    let people = p2p_core::characters::load(&library);
    // A chosen character named on a page joins that page's cast, so the
    // page's prompt carries their appearance without more clicks.
    let mut linked = std::collections::BTreeSet::new();
    if let Some(data) = comic_projects::data_for(&library, &id).filter(|_| !cast.is_empty()) {
        for mut page in p2p_core::comic::pages(&data) {
            let mut said = String::new();
            for panel in 0..page.layout.panels.len() {
                said.push_str(page.text(panel));
                for item in page.lettering(panel) {
                    said.push_str(&format!("\n{}\n{}\n", item.speaker, item.text));
                }
                said.push('\n');
            }
            let mut changed = false;
            let at = p2p_core::characters::mentions(&said);
            for (id, name, _) in &cast {
                let handle = people.iter().find(|c| c.id() == id).map(p2p_core::characters::handle).unwrap_or_default();
                if (assistant::named_in(&said, name) || (!handle.is_empty() && at.contains(&handle))) && page.cast_add(id) {
                    linked.insert(name.clone());
                    changed = true;
                }
            }
            if changed {
                if let Err(e) = p2p_core::comic::save_page(&data, &page) {
                    ui.toast("error", format!("The cast of {} could not be saved: {e}", page.name));
                }
            }
        }
    }
    if let Err(e) = comic_projects::set_active(&library, &id) {
        ui.toast("error", e.to_string());
    }
    let title = comic_projects::list(&library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    {
        let mut a = ui.assistant.write();
        a.reviewing = None;
        if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
            reply.imported = true;
        }
    }
    let linked = if linked.is_empty() {
        String::new()
    } else {
        format!(" In its cast: {}.", linked.into_iter().collect::<Vec<_>>().join(", "))
    };
    // The chat that wrote a new comic is that comic's chat: it goes with it,
    // so opening the comic does not show an empty chat.
    if !added && ui.assistant.peek().chat_comic.as_deref() != Some(id.as_str()) {
        let turns = ui.assistant.peek().turns.clone();
        let moved = chat_file(&library, &id).map(|file| {
            serde_json::to_vec_pretty(&turns).map_err(std::io::Error::other)
                .and_then(|bytes| p2p_core::store::Store::write_file(&file, &bytes))
        });
        match moved {
            Some(Ok(())) => {
                save_chat(ui, &[]);
                ui.assistant.write().chat_comic = Some(id.clone());
            }
            Some(Err(e)) => ui.toast("error", format!("The chat stays with the comic it was written in: {e}")),
            None => {}
        }
    }
    ui.open_comic.set(Some(id));
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
    if added {
        ui.toast("success", format!("The pages were put into “{title}”.{linked}"));
    } else {
        ui.toast("success", format!("Comic “{title}” created.{linked} Delete it in Start if you do not want it."));
    }
}

/// The card of a proposed step: what it will do, and Go, Skip, Stop; while
/// it runs, the run's progress and Stop.
/// The seconds since it was put on screen, counting up: a model that thinks
/// before it writes sends nothing for a while, and a still screen looks stuck.
#[component]
fn Seconds() -> Element {
    let mut seconds = use_signal(|| 0u64);
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            seconds += 1;
        }
    });
    rsx! { span { class: "assistant-seconds", " {seconds} s" } }
}

fn step_card(mut ui: Ui, index: usize, step: &assistant::Step, open: bool, busy: bool) -> Element {
    use assistant::Step;
    let (title, what) = (step.title(), step.what());
    let progress = if open { String::new() } else { ui.gen.read().status.clone() };
    // What the user can change before Go: a revise step's shot, a write
    // step's page script.
    let mut change = move |words: String| {
        if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
            match reply.step.as_mut() {
                Some(Step::Revise { shot, .. }) => *shot = words,
                Some(Step::Write { script, .. }) => *script = words,
                Some(Step::Character { sheet, .. }) => *sheet = words,
                Some(Step::Change { sheet, .. }) => *sheet = words,
                _ => {}
            }
        }
    };
    let no_look = open && ui.assistant.read().no_look && matches!(step, Step::Generate { .. } | Step::Redraw { .. });
    // The shot guide's check, and the prompt a revised shot makes.
    let (warnings, prompt_sent) = if open { shot_review(ui, step) } else { (Vec::new(), None) };
    // What a write does to lettering the page has, said before Go.
    let lettering = match step {
        Step::Write { page, script } if open => write_lettering(ui, *page, script),
        _ => None,
    };
    // Run to the end: its check list, open on this card.
    let setup = ui.assistant.read().run_setup.filter(|setup| open && setup.index == index);
    let to_end = ui.assistant.read().to_end.is_some();
    let mut set = move |change: &dyn Fn(&mut RunSetup)| {
        if let Some(setup) = ui.assistant.write().run_setup.as_mut() {
            change(setup);
        }
    };
    rsx! {
        div { class: if open { "assistant-step" } else { "assistant-step running" }, role: "group", aria_label: "{title}",
            // In a run to the end the card is not waiting for anyone: it
            // runs as soon as the model's server lets go of the card.
            p { class: "assistant-step-top", if open && to_end { "Next in the run" } else if open { "Waiting for Go" } else { "Running" } }
            b { class: "assistant-step-title", "{title}" }
            match step {
                Step::Revise { shot, .. } if open => rsx! {
                    label { class: "assistant-step-what",
                        "New shot. Change the words here if you want, then Go:"
                        textarea { class: "assistant-step-edit", rows: "5", spellcheck: "true", value: "{shot}",
                            oninput: move |e: FormEvent| change(e.value()) }
                    }
                    p { class: "assistant-step-what", "The other panels stay as they are. Undo puts it back." }
                },
                Step::Character { sheet, .. } if open => rsx! {
                    p { class: "assistant-step-what", "{what}" }
                    label { class: "assistant-step-what",
                        "Change any line before Go:"
                        textarea { class: "assistant-step-edit", rows: "8", spellcheck: "true", value: "{sheet}",
                            aria_label: "The character, a field a line",
                            oninput: move |e: FormEvent| change(e.value()) }
                    }
                },
                Step::Change { who, sheet } if open => {
                    let (lines, shared) = change_lines(ui, who, sheet);
                    rsx! {
                        p { class: "assistant-step-what", "{what}" }
                        ul { class: "assistant-step-changes",
                            for (label, old, new) in lines {
                                li {
                                    b { "{label}: " }
                                    if !old.is_empty() { s { "{old}" } " \u{2192} " }
                                    "{new}"
                                }
                            }
                        }
                        if let Some(shared) = shared {
                            p { class: "assistant-step-what assistant-step-warn", "{shared}" }
                        }
                        details { class: "assistant-step-change",
                            summary { "Change the lines before Go" }
                            textarea { class: "assistant-step-edit", rows: "5", spellcheck: "true", value: "{sheet}",
                                aria_label: "The lines that change, one a line",
                                oninput: move |e: FormEvent| change(e.value()) }
                        }
                    }
                },
                Step::Write { script, .. } if open => rsx! {
                    p { class: "assistant-step-what", "{what}" }
                    if let Some((warn, said)) = lettering {
                        p { class: if warn { "assistant-step-what assistant-step-warn" } else { "assistant-step-what" }, "{said}" }
                    }
                    details { class: "assistant-step-change",
                        summary { "Change the words before Go" }
                        textarea { class: "assistant-step-edit", rows: "12", spellcheck: "true", value: "{script}",
                            aria_label: "The page as a script",
                            oninput: move |e: FormEvent| change(e.value()) }
                    }
                },
                _ if !what.is_empty() => rsx! { p { class: "assistant-step-what", "{what}" } },
                _ => rsx! {},
            }
            if !warnings.is_empty() {
                div { class: "assistant-step-what assistant-step-warn", role: "status",
                    "Against the shot guide (Settings ▸ Assistant ▸ Writing); change the words or Go as it is:"
                    ul { class: "assistant-step-warnings",
                        for w in warnings.iter() {
                            li { "{w}" }
                        }
                    }
                }
            }
            if let Some(prompt) = prompt_sent {
                details { class: "assistant-step-change",
                    summary { "What the image model gets" }
                    pre { class: "assistant-step-prompt", tabindex: "0", "{prompt}" }
                }
            }
            if no_look {
                p { class: "assistant-step-what assistant-step-warn",
                    "This comic has no look set yet, so it is drawn in the model's plain style. "
                    button { class: "assistant-step-link", r#type: "button", title: "Open Style Lab to pick the comic's look; the step waits here",
                        onclick: move |_| { document::eval("document.getElementById('comicStyleLabBtn')?.click();"); },
                        "Set a look in Style Lab" }
                }
            }
            if !progress.is_empty() {
                p { class: "assistant-step-what", "{progress}" }
            }
            if let Some(setup) = setup {
                {
                    use assistant::RunLettering as L;
                    let gen = ui.gen.read();
                    let a = ui.assistant.read();
                    let comfy = gen.online == Some(true);
                    let art = gen.workflow.is_some();
                    let letterer = setup.lettering != L::Model || gen.lettering.is_some();
                    let cast = a.cast.len();
                    // (state, words): "ok", "warn" (the run goes on) or "bad" (it cannot start).
                    let lines: Vec<(&str, String)> = vec![
                        if comfy { ("ok", "ComfyUI answers.".into()) } else { ("bad", "ComfyUI does not answer. Start it, then open this again.".into()) },
                        if art { ("ok", "An art workflow is chosen.".into()) } else { ("bad", "No art workflow is chosen: pick one on the Page tab, under Art.".into()) },
                        if a.no_look { ("warn", "No look is set: pages are drawn in the image model's plain style.".into()) } else { ("ok", "The comic has a look.".into()) },
                        if cast == 0 { ("ok", format!("Nobody is ticked under Cast: the run makes a character (up to {}) for each one who is on more than one page, and draws them by @ name. Tick some to use yours.", assistant::RUN_CHARACTERS)) }
                            else { ("ok", format!("{cast} character{} ticked under Cast.", if cast == 1 { "" } else { "s" })) },
                        if letterer { ("ok", match setup.lettering { L::Hand => "Lettering is drawn as placed.", L::Model => "A lettering model is chosen.", L::None => "Lettering is left to you." }.into()) }
                            else { ("bad", "No lettering model is chosen: pick one in the Lettering tab, or letter by hand.".into()) },
                    ];
                    let blocked = !(comfy && art && letterer);
                    rsx! {
                        div { id: "assistantRunSetup", class: "assistant-run-setup", role: "group", aria_label: "Run to the end",
                            b { "Run to the end" }
                            p { class: "assistant-step-what", "Runs this step and every step the Assistant proposes after it, with no Go, until it is done or something stops it. No page is approved: that stays yours." }
                            ul { class: "assistant-run-checks",
                                for (state, words) in lines {
                                    li { class: "{state}", span { class: "assistant-run-mark", match state { "ok" => "\u{2713}", "warn" => "!", _ => "\u{2715}" } } "{words}" }
                                }
                            }
                            label { class: "assistant-run-field", "Lettering"
                                select { id: "assistantRunLettering", class: "comic-select",
                                    onchange: move |e: FormEvent| { let v = e.value(); set(&|s| s.lettering = match v.as_str() { "model" => L::Model, "none" => L::None, _ => L::Hand }) },
                                    option { value: "hand", selected: setup.lettering == L::Hand, "By hand" }
                                    option { value: "model", selected: setup.lettering == L::Model, "With a model" }
                                    option { value: "none", selected: setup.lettering == L::None, "None" }
                                }
                            }
                            label { class: "comic-check", title: "After a page is drawn the Assistant looks at it and may redraw a panel, once. Needs an Assistant model that can see pictures; with one that cannot, the check step fails and the run stops there.",
                                input { id: "assistantRunChecks", r#type: "checkbox", checked: setup.checks, onchange: move |e: FormEvent| { let on = e.checked(); set(&|s| s.checks = on) } }
                                "Check each page"
                            }
                            label { class: "comic-check", title: "The Assistant makes a character for anyone the story has on more than one page. Ticked, each one is also drawn once from the front and kept as their reference picture: one ComfyUI run each.",
                                input { id: "assistantRunPictures", r#type: "checkbox", checked: setup.pictures, onchange: move |e: FormEvent| { let on = e.checked(); set(&|s| s.pictures = on) } }
                                "Draw a reference picture of each new character"
                            }
                            label { class: "assistant-run-field", "Art runs a page, at most"
                                input { id: "assistantRunArt", class: "comic-input", r#type: "number", min: "1", max: "10", value: "{setup.max_art}",
                                    oninput: move |e: FormEvent| if let Ok(n) = e.value().trim().parse::<usize>() { set(&|s| s.max_art = n.clamp(1, 10)) } }
                            }
                            label { class: "assistant-run-field", "Steps in all, at most"
                                input { id: "assistantRunSteps", class: "comic-input", r#type: "number", min: "1", max: "500", value: "{setup.max_steps}",
                                    oninput: move |e: FormEvent| if let Ok(n) = e.value().trim().parse::<usize>() { set(&|s| s.max_steps = n.clamp(1, 500)) } }
                            }
                            div { class: "assistant-step-btns",
                                button { id: "assistantRunStart", class: "generate-btn primary", disabled: blocked || busy,
                                    title: if blocked { "Put right the lines marked with a cross first" } else { "Start: this step runs now, and the rest follow" },
                                    onclick: move |_| run_begin(ui), "Start the run" }
                                button { class: "generate-btn", onclick: move |_| ui.assistant.write().run_setup = None, "Cancel" }
                            }
                        }
                    }
                }
            }
            div { class: "assistant-step-btns",
                if open && setup.is_none() && !to_end {
                    button { class: "generate-btn primary assistant-step-go", disabled: busy, title: "Run this step", onclick: move |_| go(ui, index), "Go" }
                    button { class: "generate-btn", disabled: busy, title: "Do not run it; the Assistant proposes another step", onclick: move |_| skip(ui, index), "Skip" }
                    button { class: "generate-btn assistant-step-stop", title: "Do not run it, and stop here", onclick: move |_| stop_steps(ui, index), "Stop" }
                    button { id: "assistantRunToEnd", class: "generate-btn assistant-run-btn", disabled: busy,
                        title: "Run this step and every step after it without pressing Go, until the Assistant is done or something stops it. A check list comes first.",
                        onclick: move |_| run_setup(ui, index), "Run to the end\u{2026}" }
                } else if open {
                } else {
                    button { class: "generate-btn assistant-step-stop", title: "Stop the step that is running", onclick: move |_| stop(ui), "Stop" }
                }
            }
        }
    }
}

/// The toolbar button that shows or hides the panel.
#[component]
pub fn AssistantButton() -> Element {
    let mut ui = use_context::<Ui>();
    let in_comic = *ui.comic_view.read();
    let open = ui.assistant.read().panel_open(in_comic) && (in_comic || !ui.gen.read().open);
    let enabled = ui.assistant.read().settings.enabled;
    let online = ui.assistant.read().online;
    let at = p2p_core::comfy::base(&ui.assistant.read().settings.address);
    let title = match online {
        Some(true) => format!("Write a comic script with a language model. The model server is answering at {at}."),
        Some(false) => format!("Write a comic script with a language model. Nothing is answering at {at}: start the model server, or change the address in this panel."),
        None => "Write a comic script with a local language model".to_string(),
    };
    rsx! {
        button {
            id: "assistantToggleBtn",
            class: if open { "control-btn active" } else { "control-btn" },
            title,
            aria_pressed: "{open}",
            onclick: move |_| {
                ui.assistant.write().set_panel_open(in_comic, !open);
                if !open && !in_comic {
                    ui.gen.write().open = false;
                }
            },
            Icon { name: "message-square" }
            " "
            span { "Assistant" }
            // Off, the Assistant asks no server, so it has no light.
            if enabled {
                {crate::generate::light(online)}
            }
        }
    }
}

#[component]
pub fn AssistantPanel() -> Element {
    let mut ui = use_context::<Ui>();
    let mut draft = use_signal(String::new);
    let a = ui.assistant.read().clone();
    let comic = *ui.comic_view.read();
    let shown = a.panel_open(comic) && (comic || !ui.gen.read().open);
    let count = a.turns.len() + a.partial.len();
    // The library's lists are read when the panel opens, not on every word
    // of an answer.
    let open = use_memo(move || ui.assistant.read().panel_open(*ui.comic_view.read()));
    let people = use_memo(move || {
        if !open() {
            return Vec::new();
        }
        // Read again after any character is saved or deleted: a character
        // made while the panel was open was missing until a restart.
        ui.characters_rev.read();
        p2p_core::characters::load(&ui.data.read())
            .iter()
            .filter(|c| !c.get("name").trim().is_empty())
            .map(|c| (c.id().to_string(), c.get("name").trim().to_string(), c.project_id().to_string(), p2p_core::characters::handle(c)))
            .collect::<Vec<_>>()
    });
    // Words to find someone in a long Cast list (223 characters in one).
    let mut cast_find = use_signal(String::new);
    // Every comic, for the picker that says which one the Assistant works in.
    // Read again when another comic opens (one made, imported or deleted
    // switches to it) and when the list is clicked (a rename keeps the comic).
    let working = use_memo(move || ui.assistant.read().chat_comic.clone());
    let mut relist = use_signal(|| 0u32);
    let projects = use_memo(move || {
        working.read();
        relist.read();
        if open() { comic_projects::list(&ui.data.read()) } else { Vec::new() }
    });
    use_effect(use_reactive!(|(count, shown)| {
        if shown && count > 0 {
            let _ = document::eval("requestAnimationFrame(() => { for (const id of ['assistantPartial', 'assistantTurns']) { const l = document.getElementById(id); if (l) l.scrollTop = l.scrollHeight; } })");
        }
    }));
    if !shown {
        return rsx! {};
    }
    let on = a.settings.enabled;
    let in_comic = *ui.comic_view.read();
    let revising = a.task == REVISE && in_comic;
    let checking = a.task == CHECK && in_comic;
    let stepping = a.task == STEPS && in_comic;
    let making = a.task == CHARACTER;
    let adding = a.task == ADD && in_comic;
    let mut submit = move || {
        let text = draft.peek().clone();
        let wordless = ui.assistant.peek().task == CHECK;
        if (wordless || !text.trim().is_empty()) && !ui.assistant.peek().busy {
            draft.set(String::new());
            if !send(ui, text.clone()) {
                draft.set(text);
            }
        }
    };
    let connection_title = format!(
        "{} at {}. Choose the server and model in Settings.",
        if a.settings.model.is_empty() { "No model chosen" } else { a.settings.model.as_str() },
        p2p_core::comfy::base(&a.settings.address),
    );
    rsx! {
        aside { id: "assistantPanel", class: "generate-panel assistant-panel", aria_label: "Assistant",
            if let Some((index, script, for_open)) = a.reviewing.and_then(|i| match a.turns.get(i) { Some(Turn::Reply(reply)) => Some((i, reply.script.clone(), reply.for_open)), _ => None }) {
                crate::comic_production::ImportScript {
                    library: ui.data.peek().clone(),
                    initial: script,
                    new_comic: !for_open,
                    cancel: move |_| ui.assistant.write().reviewing = None,
                    imported: move |(id, added)| imported(ui, index, id, added),
                }
            }
            div { class: "generate-head",
                h3 { "Assistant" }
                div { class: "assistant-head-actions",
                    if on {
                        button {
                            id: "assistantSettingsBtn",
                            class: "generate-close",
                            title: "Assistant settings: server, model, key, temperature",
                            aria_label: "Assistant settings",
                            onclick: move |_| { ui.modal.set(crate::ui::Modal::Settings); look_at_servers(ui); },
                            Icon { name: "settings" }
                        }
                    }
                    button {
                        class: "generate-close",
                        title: "Hide the Assistant panel",
                        aria_label: "Hide the Assistant panel",
                        onclick: move |_| ui.assistant.write().set_panel_open(comic, false),
                        Icon { name: "x" }
                    }
                }
            }
            label { class: "generate-check",
                input {
                    id: "assistantEnabled",
                    r#type: "checkbox",
                    checked: on,
                    onchange: move |e| set_enabled(ui, e.checked()),
                }
                span { "LLM assist" }
            }
            if !on {
                p { class: "generate-note",
                    "Off: Prompt2Panel contacts no language model. Turn it on to write comic scripts with a model running on this computer or another one on your network (Ollama, LM Studio, llama.cpp)."
                }
            } else {
                button {
                    id: "assistantConnection", class: "assistant-connection",
                    // One line, cut short in style.css; the whole of it here.
                    title: "{connection_title}",
                    onclick: move |_| { ui.modal.set(crate::ui::Modal::Settings); look_at_servers(ui); },
                    {crate::generate::light(a.online)}
                    " "
                    if a.settings.model.is_empty() { "No model chosen" } else { "{a.settings.model}" }
                    " at {p2p_core::comfy::base(&a.settings.address)}"
                    if a.online == Some(false) { ": not answering. Start the model server." }
                }
                label { class: "generate-field",
                    span { "Comic" }
                    select {
                        id: "assistantComic",
                        title: "The comic the Assistant works in: it sees that comic's pages, puts new pages there, and keeps its chat with it",
                        disabled: a.busy,
                        onfocus: move |_| relist.with_mut(|n| *n = n.wrapping_add(1)),
                        onmousedown: move |_| relist.with_mut(|n| *n = n.wrapping_add(1)),
                        onchange: move |e| work_in(ui, e.value()),
                        for (id, title) in projects.read().iter().cloned() {
                            option { value: "{id}", selected: in_comic && a.chat_comic.as_deref() == Some(id.as_str()), "{title}" }
                        }
                    }
                }
                label { class: "generate-field",
                    span { "Task" }
                    select {
                        id: "assistantTask",
                        onchange: move |e| {
                            // Another task is another conversation.
                            let mut a = ui.assistant.write();
                            a.halt();
                            a.task = e.value();
                            drop(a);
                            new_chat(ui);
                        },
                        option { value: "", selected: !revising && !checking && !stepping && !making && !adding, "Write a new comic" }
                        option { value: CHARACTER, selected: making, "Make a character" }
                        if in_comic {
                            option { value: ADD, selected: adding, "Add pages to this comic" }
                            option { value: REVISE, selected: revising, "Revise the open page" }
                            option { value: CHECK, selected: checking, "Check the page's render (vision model)" }
                            option { value: STEPS, selected: stepping, "Work on the comic, step by step" }
                        }
                    }
                }
                if !checking && !making && !people.read().is_empty() {
                    details { id: "assistantCast", class: "assistant-cast",
                        summary {
                            if a.cast.is_empty() { "Cast: none chosen" } else { "Cast: {a.cast.len()} chosen" }
                        }
                        p { class: "generate-note",
                            if stepping { "Tick who is in this comic. They are written by @ name and drawn from their Characters description, so they look the same in every panel. With nobody ticked, people are only described in words and can change from panel to panel." }
                            else { "The script uses the names you tick, and each joins the cast of the pages that name them." } }
                        if people.read().len() > 8 {
                            input { id: "assistantCastFind", class: "assistant-cast-search", r#type: "search",
                                placeholder: "Find by name or @ name", aria_label: "Find a character in the Cast list",
                                value: "{cast_find}", oninput: move |e| cast_find.set(e.value()) }
                        }
                        div { class: "assistant-cast-list",
                            for (id, name) in cast_rows(&people.read(), &a.cast, a.chat_comic.as_deref(), &cast_find.read()) {
                                label { key: "{id}", class: "generate-check",
                                    input {
                                        r#type: "checkbox",
                                        checked: a.cast.contains(&id),
                                        onchange: move |e| {
                                            let mut a = ui.assistant.write();
                                            a.cast.retain(|c| *c != id);
                                            if e.checked() {
                                                a.cast.push(id.clone());
                                            }
                                        },
                                    }
                                    span { "{name}" }
                                }
                            }
                        }
                    }
                }
                if let Some(id) = a.chat_comic.clone().filter(|_| !a.busy) {
                    {
                    let earlier = earlier_chats(&ui.data.peek(), &id);
                    rsx! {
                    if !earlier.is_empty() {
                        details { id: "assistantEarlier", class: "assistant-earlier",
                            summary { "Earlier chats ({earlier.len()})" }
                            for (file, first, count) in earlier {
                                div { key: "{file.display()}", class: "assistant-earlier-row",
                                    button { r#type: "button", class: "assistant-earlier-chat",
                                        title: "Open this chat; the one shown now is kept here",
                                        onclick: { let file = file.clone(); move |_| open_earlier(ui, file.clone()) },
                                        span { if first.is_empty() { "(no question)" } else { "{first}" } }
                                        small { "{count} messages" }
                                    }
                                    button { r#type: "button", class: "icon-btn assistant-earlier-delete",
                                        title: "Delete this chat (it goes to the trash: Start ▸ Trash puts it back)",
                                        aria_label: "Delete chat",
                                        onclick: { let (file, first, id) = (file.clone(), first.clone(), id.clone()); move |_| delete_earlier(ui, &id, &file, &first) },
                                        Icon { name: "trash-2" }
                                    }
                                }
                            }
                        }
                    }
                    }
                    }
                }
                div { id: "assistantTurns", class: "assistant-turns", aria_live: "polite",
                    if a.turns.is_empty() {
                        p { class: "generate-note",
                            if stepping {
                                "Say what you want done in this comic: \u{201c}on page 2 panel 3, make the face scream\u{201d}, or a whole run. The Assistant proposes one step at a time (revise a shot, generate, redraw a panel, letter, check, approve) and nothing runs until you press Go. It cannot delete anything; every step leaves the earlier renders, and Undo works as usual."
                            } else if checking {
                                "Sends the open page's render and its script to the model, which lists what does not match: a missing panel or character, wrong lettering. It needs a model that can see pictures. Nothing is changed."
                            } else if adding {
                                "Ask for pages for this comic: a cover, a new page 3, page 2 written again. The Assistant is told the comic's pages; you review the new ones before they are added where the script says."
                            } else if revising {
                                "Say what should change on the open page. Its layout and the lettering you placed stay; the new words reach the page when you press Apply to page."
                            } else {
                                "Describe a comic: who, where, what happens, how many pages. The script is checked by the importer; nothing is added to your library until you review it and press Create comic."
                            }
                        }
                    }
                    for (index, turn) in a.turns.iter().enumerate() {
                        match turn {
                            Turn::User(text) => rsx! {
                                p { key: "{index}", class: "assistant-user", "{text}" }
                            },
                            Turn::Problem(text) => {
                                // The model was not reached after a step ran:
                                // ask it again from here, the step is not repeated.
                                let after_step = !a.busy && in_comic && index + 1 == a.turns.len()
                                    && index > 0 && matches!(a.turns.get(index - 1), Some(Turn::Step { .. }));
                                rsx! {
                                    p { key: "{index}", class: "generate-status failed", role: "alert", "{text}"
                                        if after_step {
                                            button { class: "generate-btn assistant-step-again", r#type: "button",
                                                title: "Ask the Assistant again for its next step; the step that ran is not repeated",
                                                onclick: move |_| {
                                                    ui.assistant.write().turns.pop();
                                                    send(ui, String::new());
                                                },
                                                "Ask again" }
                                        }
                                    }
                                }
                            },
                            Turn::Step { title, outcome, step, .. } => {
                                let (ok, said) = match outcome { Ok(said) => (true, said.clone()), Err(why) => (false, why.clone()) };
                                // The newest step's row offers what a person
                                // wants next: the same again, or its change back.
                                use assistant::Step as S;
                                let newest = !a.busy && in_comic && a.turns.iter().rposition(|t| matches!(t, Turn::Step { .. })) == Some(index);
                                let offer: Option<(&str, &str, S)> = step.clone().filter(|_| newest).and_then(|step| match (&step, ok) {
                                    (S::Done | S::Undo { .. }, _) => None,
                                    (_, false) => Some(("Try again", "Run this step again", step)),
                                    (S::Generate { .. } | S::Redraw { .. } | S::Letter { .. }, true) => Some(("Again", "Run this step again for another result; the one just made stays under Renders", step)),
                                    (S::Revise { page, .. } | S::Write { page, .. } | S::Wears { page, .. } | S::Layout { page, .. }, true) => Some(("Undo", "Put the page back as it was before this step", S::Undo { page: *page })),
                                    _ => None,
                                });
                                rsx! {
                                    div { key: "{index}", class: if ok { "assistant-step-done" } else { "assistant-step-done failed" },
                                        span { class: "assistant-step-mark", if ok { "\u{2713}" } else { "\u{2715}" } }
                                        div {
                                            b { "{title}" }
                                            if !said.is_empty() {
                                                p { class: "assistant-step-said", "{said}" }
                                            }
                                            if let Some((label, hint, step)) = offer {
                                                button { class: "generate-btn assistant-step-again", r#type: "button", title: "{hint}",
                                                    onclick: move |_| rerun(ui, step.clone()), "{label}" }
                                            }
                                        }
                                    }
                                }
                            },
                            Turn::Reply(reply) => {
                                let script = reply.script.clone();
                                let notes = if reply.note { String::new() } else { assistant::plain_marks(&assistant::notes_beside_script(&reply.text)) };
                                // Words to read, not a script to import: no Markdown marks.
                                let shown = if reply.note { assistant::plain_marks(&reply.script) } else { reply.script.clone() };
                                // An answer that was only its step line has no
                                // words to show: no empty box, no Copy.
                                let wordless = reply.script.trim().is_empty();
                                let card = reply.step.clone().filter(|_| reply.step_open || a.running == Some(index));
                                let nothing = wordless && notes.is_empty() && card.is_none() && reply.check.is_ok() && reply.unusable.is_none();
                                rsx! {
                                    if !nothing {
                                    div { key: "{index}", class: if wordless { "assistant-reply wordless" } else { "assistant-reply" },
                                        if !notes.is_empty() {
                                            p { class: "assistant-notes", "{notes}" }
                                        }
                                        if !wordless {
                                            pre { class: "assistant-script", tabindex: "0", "{shown}" }
                                        }
                                        match &reply.check {
                                            Ok(_) if reply.note => rsx! {},
                                            Ok(who) if reply.character => rsx! {
                                                p { class: "assistant-check", "A character: {who}" }
                                            },
                                            Err(problem) if reply.character => rsx! {
                                                p { class: "assistant-check failed", "{problem}" }
                                            },
                                            Ok(size) => rsx! {
                                                p { class: "assistant-check",
                                                    if reply.page.is_some() { "Reads as a revision: {size}" } else { "Reads as a script: {size}" }
                                                    if reply.retries > 0 { " (after {reply.retries} fix)" }
                                                    if reply.layouts_dropped > 0 { ". A Layout line the importer could not use was left out; the app picks the layout." }
                                                }
                                            },
                                            Err(problem) => rsx! {
                                                p { class: "assistant-check failed", "Not importable: {problem}" }
                                            },
                                        }
                                        if let Some(step) = card {
                                            {step_card(ui, index, &step, reply.step_open, a.busy)}
                                        }
                                        if let Some(why) = &reply.unusable {
                                            p { class: "assistant-check failed", role: "alert", "{why}" }
                                        }
                                        div { class: "assistant-reply-actions",
                                            if reply.unusable.is_some() && index + 1 == a.turns.len() && !a.busy {
                                                button {
                                                    class: "generate-btn primary",
                                                    title: "Ask the model again for this answer",
                                                    onclick: move |_| try_again(ui),
                                                    "Try again"
                                                }
                                            }
                                            if reply.note {
                                            } else if reply.character {
                                                if reply.check.is_ok() {
                                                    button {
                                                        class: if reply.for_character.is_some() { "generate-btn primary" } else { "generate-btn" },
                                                        title: if reply.for_character.is_some() { "Put these fields in the character open in Characters, unsaved: check them, then Save there" } else { "Open Characters with this character filled in, unsaved: check it, add pictures, then Save there" },
                                                        onclick: move |_| put_in_editor(ui, index),
                                                        "Open in Characters"
                                                    }
                                                    if reply.for_character.is_none() {
                                                        button {
                                                            class: "generate-btn primary",
                                                            disabled: reply.imported,
                                                            title: "Save this character with the open comic, as it is written, and tick them under Cast",
                                                            onclick: move |_| save_character(ui, index),
                                                            if reply.imported { "Saved" } else { "Save" }
                                                        }
                                                    }
                                                }
                                            } else if reply.check.is_ok() && reply.page.is_some() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Put these shots and lettering on the open page. Its layout and placed lettering stay, unless the revision has another number of panels: the page is then laid out again. Ctrl+Z on the page puts it back.",
                                                    onclick: move |_| apply(ui, index),
                                                    if reply.imported { "Applied" } else { "Apply to page" }
                                                }
                                                if reply.imported && index + 1 == a.turns.len() && in_comic {
                                                    button {
                                                        class: "generate-btn assistant-apply-undo",
                                                        title: "Take the revision back off the page: the same as Undo over the page (Ctrl+Z). It undoes the page's last change, so use it before changing the page yourself.",
                                                        onclick: move |_| {
                                                            document::eval("document.getElementById('comicUndoBtn')?.click();");
                                                            if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
                                                                reply.imported = false;
                                                            }
                                                        },
                                                        "Undo"
                                                    }
                                                }
                                            } else if reply.check.is_ok() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "See the pages, change the script if you like, then create the comic",
                                                    onclick: move |_| ui.assistant.write().reviewing = Some(index),
                                                    if reply.imported { "Imported" } else { "Review and import" }
                                                }
                                            }
                                            if !wordless {
                                                button {
                                                    class: "generate-btn",
                                                    onclick: move |_| {
                                                        if crate::ui::write_clipboard(&script) {
                                                            ui.toast("success", "Copied to clipboard");
                                                        }
                                                    },
                                                    "Copy"
                                                }
                                            }
                                        }
                                    }
                                    }
                                }
                            }
                        }
                    }
                    if a.left_out > 0 {
                        p { class: "generate-note", role: "status",
                            "The first {a.left_out} messages of this chat are no longer sent: the model's memory is full. New chat starts afresh." }
                    }
                    if a.busy && !a.partial.is_empty() {
                        div { class: "assistant-reply",
                            pre { id: "assistantPartial", class: "assistant-script", "{a.partial}" }
                        }
                    }
                }
                if let Some(run) = &a.to_end {
                    div { id: "assistantRunBar", class: "assistant-run-bar", role: "status",
                        b { "Running to the end" }
                        span { "{run.progress()}" }
                        button { class: "generate-btn assistant-step-stop", title: "End the run here; the step that is running is stopped", onclick: move |_| stop(ui), "Stop the run" }
                    }
                }
                p {
                    id: "assistantStatus",
                    class: if a.failed { "generate-status failed" } else { "generate-status" },
                    role: "status",
                    "{a.status}"
                    if a.busy && !a.status.is_empty() {
                        Seconds { key: "{a.run}" }
                    }
                }
                div { class: "assistant-compose",
                    textarea {
                        id: "assistantDraft",
                        aria_label: "Message to the assistant",
                        placeholder: if making { "A grumpy retired lighthouse keeper, Scottish, in his seventies." } else if stepping { "On page 2 panel 3, make the frozen face scream." } else if checking { "Optional: look only at the lettering." } else if revising { "Make the dialogue in panel 2 shorter." } else { "Two witches lose their cat in a flooded library. 2 pages." },
                        rows: "2",
                        value: "{draft}",
                        oninput: move |e| draft.set(e.value()),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter && !e.modifiers().shift() {
                                e.prevent_default();
                                submit();
                            }
                        },
                    }
                    div { class: "assistant-compose-actions",
                        if revising {
                            label { class: "assistant-show-page",
                                title: "Send the picture shown in the Comic view with your message, so a vision model can look at the page; its answer is the page with the shots fixed, to apply",
                                input { id: "assistantShowPage", r#type: "checkbox", checked: a.show_page,
                                    onchange: move |e| ui.assistant.write().show_page = e.checked() }
                                Icon { name: "eye" }
                                "Show it the page"
                            }
                        }
                        if !a.turns.is_empty() && !a.busy {
                            button {
                                class: "generate-btn",
                                title: if comic { "Start afresh; this chat is kept under Earlier chats" } else { "Forget this conversation" },
                                onclick: move |_| new_chat(ui),
                                "New chat"
                            }
                        }
                        if !a.busy && a.turns.iter().any(|t| matches!(t, Turn::User(_))) {
                            button {
                                id: "assistantResendBtn",
                                class: "generate-btn",
                                title: "Send your last message again, in place of its answer",
                                onclick: move |_| resend(ui),
                                Icon { name: "refresh-cw" }
                                "Resend"
                            }
                        }
                        if a.busy {
                            button { id: "assistantStopBtn", class: "generate-btn", onclick: move |_| stop(ui), "Stop" }
                        } else {
                            button { id: "assistantSendBtn", class: "generate-btn primary", onclick: move |_| submit(),
                                Icon { name: "send" }
                                "Send"
                            }
                        }
                    }
                }
            }
        }
    }
}
