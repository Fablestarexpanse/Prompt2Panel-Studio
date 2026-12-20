//! The built-in assistant: a chat with a model behind an OpenAI-compatible
//! endpoint (Ollama, LM Studio, llama.cpp). Its settings, what is sent, and
//! how an answer is read. No network here; the app does that. The model
//! changes nothing itself: the app shows what it wrote and the user applies it.

use crate::store::Store;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where Ollama listens, the usual local server.
pub const DEFAULT_ADDRESS: &str = "http://127.0.0.1:11434";

/// The comic-script skill as an outside agent reads it; the same text is the
/// in-app task's instructions, so the format is described in one place.
const COMIC_SCRIPT_SKILL: &str = include_str!("../../../skills/prompt2panel-comic-script/SKILL.md");

/// The Assistant panel's saved choices (assistant/settings.json). No API key
/// is kept here: this slice talks to local servers that need none.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// LLM assist is on. Off, the app makes no request to any model.
    pub enabled: bool,
    pub address: String,
    pub model: String,
    /// A reasoning model may think before it writes. Off asks it not to
    /// (`reasoning_effort: none`), which is many times faster.
    pub think: bool,
    /// How freely the model writes, 0 to 2. None leaves it to the server.
    pub temperature: Option<f64>,
    /// Servers added by hand or that answered before, each with the model
    /// last chosen there.
    pub servers: Vec<Server>,
    /// Ask the server to unload the model when Generate is pressed, so
    /// ComfyUI has the graphics card to itself. The next request loads it again.
    pub unload: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: false, address: DEFAULT_ADDRESS.into(), model: String::new(), think: false, temperature: None, servers: Vec::new(), unload: false }
    }
}

/// A model server in the list: where it is, the model last chosen there,
/// and the name it was added under (empty: shown by its address).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Server {
    pub address: String,
    pub model: String,
    pub name: String,
}

/// The servers Settings always looks at, on this computer at their usual ports.
pub const KNOWN_SERVERS: [(&str, &str); 2] = [("LM Studio", "http://127.0.0.1:1234/v1"), ("Ollama", "http://127.0.0.1:11434/v1")];

/// A model a server offers, with what the server says about it. `None` is
/// "not said": an OpenAI-style list gives only names; LM Studio's own list
/// adds the rest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelInfo {
    pub id: String,
    /// Trained to call tools.
    pub tools: Option<bool>,
    /// Takes pictures (needed for checking a render against its script).
    pub vision: Option<bool>,
    /// The longest conversation it can hold, in tokens.
    pub context: Option<u64>,
    /// In memory now, with room for this many tokens.
    pub loaded_context: Option<u64>,
    pub loaded: Option<bool>,
}

/// The models in an OpenAI-style `/v1/models` answer that can answer a chat,
/// with what `details` says about each: LM Studio's `/api/v1/models` (0.4 on)
/// or `/api/v0/models`, or `Value::Null` for any other server.
pub fn model_details(listed: &Value, details: &Value) -> Vec<ModelInfo> {
    let details = details["models"].as_array().or(details["data"].as_array()).cloned().unwrap_or_default();
    let mut models = Vec::new();
    for id in listed["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()) {
        let d = details.iter().find(|d| d["key"] == id || d["id"] == id).cloned().unwrap_or(Value::Null);
        let kind = d["type"].as_str().unwrap_or_default();
        if kind.starts_with("embedding") {
            continue; // cannot chat
        }
        let caps = &d["capabilities"];
        models.push(ModelInfo {
            id: id.to_string(),
            tools: caps["trained_for_tool_use"].as_bool().or(caps.as_array().map(|list| list.iter().any(|c| c == "tool_use"))),
            vision: caps["vision"].as_bool().or((!kind.is_empty()).then_some(kind == "vlm")),
            context: d["max_context_length"].as_u64(),
            loaded_context: d["loaded_instances"][0]["config"]["context_length"].as_u64().or(d["loaded_context_length"].as_u64()),
            loaded: d["loaded_instances"].as_array().map(|l| !l.is_empty()).or(d["state"].as_str().map(|s| s == "loaded")),
        });
    }
    models
}

/// A token count as the badges show it: 32768 is "32k", 1048576 is "1M".
pub fn tokens(n: u64) -> String {
    if n >= 1 << 20 {
        format!("{}M", n >> 20)
    } else {
        format!("{}k", (n >> 10).max(1))
    }
}

/// A temperature as typed: a number from 0 to 2, else None.
pub fn temperature(typed: &str) -> Option<f64> {
    typed.trim().replace(',', ".").parse::<f64>().ok().filter(|t| (0.0..=2.0).contains(t))
}

/// Whether an API key may be sent to `address`: only over https, or to this
/// computer. Plain http to another machine would show the key to the network.
pub fn key_allowed(address: &str) -> bool {
    let at = url(address, "");
    let https = at.starts_with("https://");
    let rest = at.trim_start_matches("https://").trim_start_matches("http://");
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // "localhost:x@other.host" is other.host, with a user name in front: an
    // address that hides where the key goes gets none, https or not.
    if host.contains(['@', '\\']) {
        return false;
    }
    if https {
        return true;
    }
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    host.eq_ignore_ascii_case("localhost") || host == "::1" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

fn file(data: &Path) -> PathBuf {
    data.join("assistant").join("settings.json")
}

impl Settings {
    pub fn load(data: &Path) -> Settings {
        let Ok(m) = Store::read_object(&file(data)) else {
            return Settings::default();
        };
        let text = |k: &str| m.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        Settings {
            enabled: m.get("enabled") == Some(&json!(true)),
            address: text("address").unwrap_or(DEFAULT_ADDRESS).to_string(),
            model: text("model").unwrap_or_default().to_string(),
            think: m.get("think") == Some(&json!(true)),
            unload: m.get("unload") == Some(&json!(true)),
            temperature: m.get("temperature").and_then(Value::as_f64).filter(|t| (0.0..=2.0).contains(t)),
            servers: m
                .get("servers")
                .and_then(Value::as_array)
                .map(|list| {
                    let text = |s: &Value, k: &str| s[k].as_str().unwrap_or_default().to_string();
                    list.iter().filter(|s| s["address"].is_string()).map(|s| Server { address: text(s, "address"), model: text(s, "model"), name: text(s, "name") }).collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Keep the current server and its model in the list; one entry per address.
    pub fn remember(&mut self) {
        let at = crate::comfy::base(&self.address);
        match self.servers.iter_mut().find(|s| crate::comfy::base(&s.address) == at) {
            Some(server) => (server.address, server.model) = (self.address.clone(), self.model.clone()),
            None => self.servers.push(Server { address: self.address.clone(), model: self.model.clone(), name: String::new() }),
        }
    }

    /// Add a server by hand under `name`. An address already listed keeps
    /// its model and takes the new name.
    pub fn add(&mut self, name: &str, address: &str) {
        let at = crate::comfy::base(address);
        match self.servers.iter_mut().find(|s| crate::comfy::base(&s.address) == at) {
            Some(server) => server.name = name.trim().to_string(),
            None => self.servers.push(Server { address: address.trim().to_string(), model: String::new(), name: name.trim().to_string() }),
        }
    }

    /// Every server Settings shows, as (name, address, added by hand or
    /// remembered): the known ones first, then the list, then the current
    /// address if it is in neither.
    pub fn server_list(&self) -> Vec<(String, String, bool)> {
        // By the address requests go to: with or without /v1 is one server.
        let same = |a: &str, b: &str| url(a, "") == url(b, "");
        let mut list: Vec<(String, String, bool)> = KNOWN_SERVERS.iter().map(|(name, address)| (name.to_string(), address.to_string(), false)).collect();
        for s in &self.servers {
            if !list.iter().any(|(_, address, _)| same(address, &s.address)) {
                let name = if s.name.is_empty() { crate::comfy::base(&s.address) } else { s.name.clone() };
                list.push((name, s.address.clone(), true));
            }
        }
        if !list.iter().any(|(_, address, _)| same(address, &self.address)) {
            list.push((crate::comfy::base(&self.address), self.address.clone(), false));
        }
        list
    }

    /// Drop a server from the list.
    pub fn forget(&mut self, address: &str) {
        let at = crate::comfy::base(address);
        self.servers.retain(|s| crate::comfy::base(&s.address) != at);
    }

    /// The model last used at a remembered server.
    pub fn model_at(&self, address: &str) -> Option<&str> {
        let at = crate::comfy::base(address);
        self.servers.iter().find(|s| crate::comfy::base(&s.address) == at).map(|s| s.model.as_str())
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data.join("assistant"))?;
        Store::write_json(
            &file(data),
            &json!({
                "enabled": self.enabled, "address": self.address, "model": self.model, "think": self.think,
                "temperature": self.temperature, "unload": self.unload,
                "servers": self.servers.iter().map(|s| json!({"address": s.address, "model": s.model, "name": s.name})).collect::<Vec<_>>(),
            }),
        )
    }
}

/// The URL of an OpenAI-style path ("/models", "/chat/completions") at
/// `address`. The address may be given with or without a scheme, a trailing
/// slash or the "/v1" the servers' own docs show.
pub fn url(address: &str, path: &str) -> String {
    let base = crate::comfy::base(address);
    format!("{}/v1{path}", base.strip_suffix("/v1").unwrap_or(&base))
}

/// The file that, when present, replaces the built-in comic script rules.
pub const SCRIPT_RULES: &str = "comic-script";

/// The file in the tasks folder that replaces `SHOT_GUIDE`, edited in
/// Settings ▸ Assistant ▸ Writing.
pub const SHOT_GUIDE_FILE: &str = "shot-guide";

/// How a panel's shot is written, told with every task that writes shots
/// (script writing, revising, step by step). Before, script writing had six
/// lines ("one or two sentences", not kept to: twelve shots read were 45 to
/// 80 words, with sounds, time passing and the character sheet in them)
/// and step by step one sentence.
pub const SHOT_GUIDE: &str = "\
- A shot is one panel: one moment, frozen. Write only what can be seen in that instant.
- In this order: the framing (wide shot, medium shot, close-up, over the shoulder, from above or below), then who is in it, by the name or @ name the cast uses, with their pose, facial expression and what their hands do, then where they are.
- Spell the acting out as it looks: \"mouth wide open in a scream, eyes squeezed shut\", not \"afraid\". A face the shot does not describe is drawn calm.
- Say the light or weather only when it differs from the page's Scene or the panel before.
- Never write what a picture cannot show: sounds, smells, thoughts, time passing (\"her face shifts from fear to recognition\"), someone who is not in the frame, what happened earlier (\"his goggles are cracked further\"), or what is not there (\"no face visible\").
- Never repeat the comic's look, the page's Scene or a character's description (hair, clothes, build): the app sends those to the image model itself.
- Lettering (speech, captions, sound effects) goes on its own lines, never in the shot.";

/// The shot guide: the user's (Settings ▸ Assistant ▸ Writing), else the
/// built-in one.
pub fn shot_guide(data: &Path) -> String {
    std::fs::read_to_string(tasks_dir(data).join(format!("{SHOT_GUIDE_FILE}.md")))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| SHOT_GUIDE.to_string())
}

/// Keep the user's shot guide; empty, or the built-in one, removes the
/// file so a later built-in guide is used.
pub fn save_shot_guide(data: &Path, text: &str) -> std::io::Result<()> {
    let file = tasks_dir(data).join(format!("{SHOT_GUIDE_FILE}.md"));
    if text.trim().is_empty() || text.trim() == SHOT_GUIDE.trim() {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    seed_tasks(data)?;
    crate::store::Store::write_file(&file, text.trim().as_bytes())
}

/// The file the user's own rules are kept in, in `tasks_dir`.
const OWN_RULES_FILE: &str = "own-rules";

/// The user's own rules for the Assistant (Settings ▸ Assistant ▸ Own
/// rules), empty with none.
pub fn own_rules(data: &Path) -> String {
    std::fs::read_to_string(tasks_dir(data).join(format!("{OWN_RULES_FILE}.md"))).map(|text| text.trim().to_string()).unwrap_or_default()
}

/// Keep the user's own rules; empty removes the file.
pub fn save_own_rules(data: &Path, text: &str) -> std::io::Result<()> {
    let file = tasks_dir(data).join(format!("{OWN_RULES_FILE}.md"));
    if text.trim().is_empty() {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    seed_tasks(data)?;
    crate::store::Store::write_file(&file, text.trim().as_bytes())
}

/// Added last to every task's instructions: the limits set in Settings
/// when they are not the usual 6 panels and 25 words, then the user's own
/// rules. Empty when there is neither.
pub fn settings_note(most_panels: u64, balloon_words: u64, own: &str) -> String {
    let mut note = String::new();
    if most_panels != 6 || balloon_words != 25 {
        note.push_str(&format!("\n\nThe user's limits, over any said above: at most {most_panels} panels on a page; a balloon under {balloon_words} words."));
    }
    if !own.trim().is_empty() {
        note.push_str(&format!("\n\nThe user's own rules, which come before any above where they differ:\n{}", own.trim()));
    }
    note
}

/// The step rule that asks for a check after every draw.
pub const CHECK_AFTER_DRAW: &str = "Check after every generate or redraw.";

/// Step instructions with checks only when asked: Settings ▸ Assistant ▸
/// Check after every draw off.
pub fn without_checks(instructions: &str) -> String {
    instructions.replace(CHECK_AFTER_DRAW, "Check only when the user asks for a check.")
}

/// A shot's length in words for a Settings choice: "short", "long", else
/// medium.
pub fn shot_words(length: &str) -> (usize, usize) {
    match length {
        "short" => (8, 25),
        "long" => (30, 70),
        _ => (15, 40),
    }
}

/// What a family of image models reads best, said to the model with the
/// family's name. From ComfyUI's model guidance: Krea 2 takes long plain
/// prose well, Anima short tags or short sentences.
pub fn family_note(family: &str) -> String {
    let how = match family {
        "Krea 2" => "It reads long plain prose well: whole sentences, concrete nouns, the pose and the face spelled out.",
        "Anima" => "It is an anime model that reads short phrases or comma-separated tags best: keep shots to the short end, one phrase each for framing, each person's pose and face, and the place.",
        "MOSS" => "It reads plain prose and draws the whole page at once from the app's layout line, so each shot should be short and about its own frame only.",
        "Ideogram 4.6" => "It reads plain prose and can draw words, so never put any wording in a shot.",
        _ => "It reads plain prose.",
    };
    format!("This comic is drawn by {family} in ComfyUI. {how}")
}

/// What the model is told about writing shots: the guide, the length, and
/// the image model that draws the comic, if known.
pub fn writing_note(guide: &str, length: &str, family: Option<&str>) -> String {
    let (least, most) = shot_words(length);
    let mut note = format!("\n\nHow to write a shot (the panel text the image model draws):\n{}\n- Keep each shot to {least} to {most} words.\n", guide.trim());
    if let Some(family) = family {
        note.push_str(&format!("{}\n", family_note(family)));
    }
    note
}

/// A panel's shape from its size, as the model is told it so the framing
/// fits: "wide", "tall" or "square".
pub fn panel_shape(w: f64, h: f64) -> &'static str {
    if h <= 0.0 || w <= 0.0 {
        return "square";
    }
    match w / h {
        r if r >= 1.3 => "wide",
        r if r <= 0.77 => "tall",
        _ => "square",
    }
}

/// What a shot does against the shot guide, found without a model: too
/// long, a sound, time passing, a "no …". Each a short phrase for the card.
pub fn shot_warnings(shot: &str, most_words: usize) -> Vec<String> {
    let mut out = Vec::new();
    let words = shot.split_whitespace().count();
    if words > most_words {
        out.push(format!("{words} words (the guide asks at most {most_words})"));
    }
    let lower = format!(" {} ", shot.to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
    let found = |list: &[&str]| list.iter().find(|w| lower.contains(&format!(" {w} "))).map(|w| (*w).to_string());
    if let Some(w) = found(&["sound", "sounds", "noise", "hear", "hears", "heard", "echoes", "rumble", "rumbles", "whispers"]) {
        out.push(format!("names a sound (\"{w}\"), which cannot be drawn"));
    }
    if let Some(w) = found(&["shifts", "slowly", "gradually", "begins", "starts to", "then", "turns into", "flickers", "flicker", "flickering"]) {
        out.push(format!("time passes (\"{w}\"): a panel is one moment"));
    }
    if let Some(w) = found(&["no", "not visible", "without", "is gone", "are gone"]) {
        out.push(format!("says what is not there (\"{w}\"); image models often draw it"));
    }
    out
}

/// A shot that repeats a character's description (B5): for each character
/// the shot names (@ name or name), the first phrase of their sheet of two
/// words or more (hair, eyes, body, ears, tail, clothing) found in it.
pub fn sheet_repeats(shot: &str, people: &[crate::characters::Character]) -> Vec<String> {
    let lower = shot.to_lowercase();
    people.iter().filter_map(|c| {
        let handle = crate::characters::handle(c);
        let name = c.get("name").trim();
        let named = (!handle.is_empty() && lower.contains(&format!("@{handle}"))) || (!name.is_empty() && named_in(shot, name));
        if !named {
            return None;
        }
        let phrase = ["hair", "eyes", "body", "bodyType", "ears", "tail", "clothing"].iter()
            .flat_map(|k| c.get(k).split([',', ';', '.']).map(|p| p.trim().to_lowercase()).collect::<Vec<_>>())
            .find(|p| p.split_whitespace().count() >= 2 && p.len() >= 8 && lower.contains(p.as_str()))?;
        Some(format!("repeats {}'s description (\"{phrase}\"); the app sends it", if handle.is_empty() { name.to_string() } else { format!("@{handle}") }))
    }).collect()
}

/// What is written to the folder the script rules file goes in.
const README: &str = "A file named comic-script.md in this folder replaces Prompt2Panel's built-in rules for writing a comic script.\n\nThe built-in rules are the file skills/prompt2panel-comic-script/SKILL.md in Prompt2Panel's source; start from a copy of that, because the importer only reads the format it describes.\n\nOther files here are not read.\n";

/// The folder `comic-script.md` goes in.
pub fn tasks_dir(data: &Path) -> PathBuf {
    data.join("assistant").join("tasks")
}

/// Make the folder with its README, once.
pub fn seed_tasks(data: &Path) -> std::io::Result<()> {
    let dir = tasks_dir(data);
    if dir.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("README.txt"), README)
}

/// What the model wrote round its fenced blocks: what it found and why,
/// shown above the script. Empty when the answer is only the script.
pub fn notes_beside_script(answer: &str) -> String {
    let parts: Vec<&str> = answer.split("```").collect();
    if parts.len() < 3 {
        return String::new();
    }
    // Shown as plain text, so the markdown bold marks go.
    parts.iter().step_by(2).map(|part| part.trim()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n").replace("**", "")
}

/// The comic script rules: the user's `comic-script.md` when there is one,
/// else the built-in.
pub fn script_rules(data: &Path) -> String {
    std::fs::read_to_string(tasks_dir(data).join(format!("{SCRIPT_RULES}.md")))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(comic_script_instructions)
}

/// The system prompt of the "write a comic script" task.
pub fn comic_script_instructions() -> String {
    // Drop the skill's front matter (name, description): it is for the
    // agent runner that picks skills, not for the model.
    let body = COMIC_SCRIPT_SKILL
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(COMIC_SCRIPT_SKILL, |(_, body)| body)
        .trim();
    format!("You are the script writer inside Prompt2Panel. The user gives an idea for a comic or asks for changes to the script you wrote. Answer every time with the whole script in one fenced text block, followed by at most one short sentence.\n\n{body}")
}

/// What the script task is told about the user's library, added after the
/// instructions: the chosen characters as (name, @ name without the @,
/// look) and the look of a comic they already have. Empty when there is
/// neither. People are written by @ name in shots, as step by step writes
/// them (B8: the tasks named them three ways).
pub fn library_note(cast: &[(String, String, String)], look: &str) -> String {
    let mut note = String::new();
    if !cast.is_empty() {
        note.push_str("\n\nThe user's characters, each with an @ name. In a shot, write each one by @ name (@name): @name means that person is drawn in the panel. As the speaker of a lettering line, write their name as given (Name: words). Do not describe how they look or what they usually wear in the shots: the app sends the image model who each one is and their usual outfit. When the story has one of them in something else on a page, say so once, on a line under that page's Page line: `Wears @name: <the outfit on this page: the clothes only, not who they are>`, or `Wears @name: nothing`, or `Wears @name: in the shots` when they change partway through the page (then say what they wear in each shot). Without a Wears line they are drawn in the usual outfit (on a page written before, in what that page already has them wear). Private details are sent by the app only with `nothing`; never write them into a shot. Invent other characters only if the story needs them.\n");
        for (name, handle, look) in cast {
            let at = if handle.is_empty() { String::new() } else { format!(" (@{handle})") };
            note.push_str(&if look.is_empty() { format!("- {name}{at}\n") } else { format!("- {name}{at}: {look}\n") });
        }
    }
    let look = look.trim();
    if !look.is_empty() {
        note.push_str(&format!("\n\nThe look of the comic the user is working in, set in its Style Lab. When they ask for pages of that comic, write shots that suit it and use it as the Style line, word for word. When they ask for a new story of another genre, setting or mood, do not use it: write a Style line that fits their story, and take no places, subjects or colours from this look:\n{look}\n"));
    }
    note
}

/// What the user wrote for characters in a page's Cast (outfit, look for
/// that scene), as (page name, [(character name, note)]): the Assistant
/// takes it as the character's description on that page. Empty with none.
pub fn page_cast_note(pages: &[(String, Vec<(String, String)>)]) -> String {
    let mut lines = String::new();
    for (page, cast) in pages {
        for (name, note) in cast.iter().filter(|(name, note)| !name.trim().is_empty() && !note.trim().is_empty()) {
            lines.push_str(&format!("- {page}, {}: {}\n", name.trim(), note.trim()));
        }
    }
    if lines.is_empty() {
        return lines;
    }
    format!("\n\nWhat the user set for characters on the comic's pages (each page's Cast). On that page this is how they look and what they wear, and the app sends it to the image model with that page: do not write it into shots, but keep the story true to it.\n{lines}")
}

/// What the script task is told about the comic open in the app, so a
/// request to add or replace its pages comes back with Place lines naming
/// them. `pages` are its page names in reading order.
pub fn open_comic_note(title: &str, pages: &[String]) -> String {
    if pages.is_empty() {
        return String::new();
    }
    let list: String = pages.iter().map(|name| format!("- {name}\n")).collect();
    let next = pages.iter().filter(|name| !crate::comic::is_cover(name)).count() + 1;
    format!("\n\nThe comic open in the app is “{title}”. Its pages, in order:\n{list}If the user asks to add, insert or replace pages in this comic (a cover, a new page 3, a redo of a page), write only those pages, never the pages listed here or ones you wrote earlier in this chat, numbered as they will stand in the comic (the page after its last is Page {next}), with Issue: {title}, and give each a Place line as the rules say (Place: replaces Page 3, Place: first, Place: after Page 2, or Place: end), naming the pages as listed here. If they ask for a new comic, leave out Place lines.\n")
}

/// What the model is told when the task is to revise one page: the page as
/// it is now, as a script, and the shape the answer must keep.
pub fn revision_note(page_script: &str, panels: usize) -> String {
    format!("\n\nThis time the user is not asking for a new comic. They are changing one page of a comic they already have. The page as it is now:\n```text\n{}\n```\nAnswer with that page as a one-page script: the Issue line, the Style line if there is one, Page 1, and its {panels} panel{} (or as many as the user asks for, if they want more or fewer; the app then lays the page out again), no Layout line. Change only what the user asks for and copy every other line as it is.", page_script.trim(), if panels == 1 { "" } else { "s" })
}

/// `name` stands in `text` as a word of its own, whatever its case: "Lan"
/// is named in "Lan [left]: Hi" and "LAN!", not in "Landing". A script
/// calls people by one part of their name, so "Rosa Quintero" is named by
/// "Rosa" or "Quintero" too; never by "The" of "The Choir" or a title.
pub fn named_in(text: &str, name: &str) -> bool {
    use crate::characters::NOT_A_NAME;
    if word_in(text, name) {
        return true;
    }
    let parts: Vec<&str> = name.split_whitespace().collect();
    parts.len() > 1
        && parts.iter().any(|part| {
            let part = part.trim_matches(|c: char| !c.is_alphanumeric());
            part.chars().count() >= 3 && !NOT_A_NAME.contains(&part.to_lowercase().as_str()) && word_in(text, part)
        })
}

/// The library characters the user's words name, by id: by @ name, by
/// their whole name, or by a part of it written with its capital ("Rosa",
/// not "rosa") that no one else in the library has. "Add Rosa" then uses
/// Rosa Quintero from Characters instead of inventing a new Rosa. `people`
/// is (id, name, @ name).
pub fn named_people(text: &str, people: &[(String, String, String)]) -> Vec<String> {
    use crate::characters::NOT_A_NAME;
    let lower = text.to_lowercase();
    let handle_in = |handle: &str| {
        let at = format!("@{}", handle.to_lowercase());
        lower.match_indices(&at).any(|(i, _)| !lower[i + at.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_'))
    };
    let cased_in = |part: &str| text.match_indices(part).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !text[i + part.len()..].chars().next().is_some_and(char::is_alphanumeric)
    });
    let holders = |part: &str| people.iter().filter(|(_, name, _)| name.split_whitespace().any(|p| p.eq_ignore_ascii_case(part))).count();
    people.iter().filter(|(_, name, handle)| {
        (!handle.trim().is_empty() && handle_in(handle.trim()))
            || (name.split_whitespace().count() > 1 && word_in(text, name))
            || name.split_whitespace().any(|part| {
                part.chars().count() > 2 && part.chars().next().is_some_and(char::is_uppercase)
                    && !NOT_A_NAME.contains(&part.to_lowercase().as_str()) && cased_in(part) && holders(part) == 1
            })
    }).map(|(id, ..)| id.clone()).collect()
}

fn word_in(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.trim().to_lowercase());
    if name.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(at) = text[from..].find(&name) {
        let (start, end) = (from + at, from + at + name.len());
        let before = text[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let after = text[end..].chars().next().is_some_and(char::is_alphanumeric);
        if !before && !after {
            return true;
        }
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// One message of the conversation as the endpoint takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// "system", "user" or "assistant".
    pub role: &'static str,
    pub content: String,
    /// A picture sent with the words, as a `data:` URL, for a vision model.
    pub image: Option<String>,
    /// Pictures sent before `image` in the same message, each after a line
    /// saying what it is: (label, `data:` URL). Characters' reference
    /// pictures (B14). One message, as some chat templates refuse two user
    /// messages in a row.
    pub refs: Vec<(String, String)>,
}

/// The body of `POST /v1/chat/completions`, asking for the answer piece by
/// piece as it is written. Unless `think`, a reasoning model is asked to
/// answer at once; a server that does not know the field ignores it.
pub fn request(model: &str, messages: &[Message], think: bool, temperature: Option<f64>) -> Value {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages
            .iter()
            .map(|m| match &m.image {
                Some(image) => {
                    let mut parts = vec![json!({"type": "text", "text": m.content})];
                    for (label, url) in &m.refs {
                        parts.push(json!({"type": "text", "text": label}));
                        parts.push(json!({"type": "image_url", "image_url": {"url": url}}));
                    }
                    if !m.refs.is_empty() {
                        parts.push(json!({"type": "text", "text": "The page:"}));
                    }
                    parts.push(json!({"type": "image_url", "image_url": {"url": image}}));
                    json!({"role": m.role, "content": parts})
                }
                None => json!({"role": m.role, "content": m.content}),
            })
            .collect::<Vec<_>>(),
    });
    if !think {
        body["reasoning_effort"] = json!("none");
    }
    if let Some(t) = temperature {
        body["temperature"] = json!(t);
    }
    body
}

/// The model names in the answer to `GET /v1/models`.
pub fn models(answer: &Value) -> Vec<String> {
    answer["data"]
        .as_array()
        .map(|list| list.iter().filter_map(|m| m["id"].as_str()).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// What the model wrote, or the server's own reason for refusing.
pub fn reply(answer: &Value) -> Result<String, String> {
    if answer["choices"][0]["finish_reason"].as_str() == Some("length") {
        return Err(CUT_OFF.into());
    }
    if let Some(text) = answer["choices"][0]["message"]["content"].as_str() {
        let text = without_thinking(text);
        if !text.is_empty() {
            return Ok(text);
        }
        return Err("The model answered with nothing.".into());
    }
    let reason = answer["error"]["message"].as_str().or_else(|| answer["error"].as_str());
    Err(reason.map_or_else(|| "The server did not answer as a chat endpoint does.".into(), said_plainly))
}

/// A server's refusal in words, where it is one we know: a request too
/// long for the model's memory came through as the server's raw JSON.
pub fn said_plainly(reason: &str) -> String {
    let lower = reason.to_lowercase();
    if !(lower.contains("context size") || lower.contains("context length") || lower.contains("n_ctx") || lower.contains("context window")) {
        return reason.to_string();
    }
    let number = |key: &str| {
        let at = reason.find(key)? + key.len();
        let digits: String = reason[at..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
        digits.parse::<u64>().ok()
    };
    let sizes = match (number("n_prompt_tokens"), number("n_ctx")) {
        (Some(asked), Some(holds)) => format!(" (this request is {} tokens, it holds {})", tokens(asked), tokens(holds)),
        _ => String::new(),
    };
    format!("This is more than the model can hold in its memory{sizes}. Load the model with a larger context length in your model server, start a new chat, or ask about fewer pages.")
}

/// One line of a streamed answer.
#[derive(Debug, PartialEq)]
pub enum Piece {
    /// More of the answer's text.
    Text(String),
    /// More of a reasoning model's notes to itself, which are not shown.
    Thinking(String),
    /// The answer is complete.
    Done,
    /// The server's own reason for stopping.
    Problem(String),
}

/// Read one line of the event stream; None for a line that carries nothing
/// (a blank, a comment, a role or reasoning-only chunk) or is not an event.
pub fn piece(line: &str) -> Option<Piece> {
    let data = line.trim().strip_prefix("data:")?.trim();
    if data == "[DONE]" {
        return Some(Piece::Done);
    }
    let event: Value = serde_json::from_str(data).ok()?;
    if let Some(reason) = event["error"]["message"].as_str().or_else(|| event["error"].as_str()) {
        return Some(Piece::Problem(said_plainly(reason)));
    }
    if event["choices"][0]["finish_reason"].as_str() == Some("length") {
        return Some(Piece::Problem(CUT_OFF.into()));
    }
    let delta = &event["choices"][0]["delta"];
    let part = |key: &str| delta[key].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    part("content").map(Piece::Text).or_else(|| part("reasoning_content").or_else(|| part("reasoning")).map(Piece::Thinking))
}

/// The answer with a reasoning model's `<think>…</think>` notes removed;
/// notes still being written (no closing tag yet) are hidden too.
pub fn without_thinking(text: &str) -> String {
    let mut out = String::new();
    // Some servers open the thinking in the chat template and send only
    // its end: all before a lone </think> is thinking.
    let mut rest = match (text.find("<think>"), text.find("</think>")) {
        (open, Some(end)) if open.is_none_or(|open| open > end) => &text[end + "</think>".len()..],
        _ => text,
    };
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        match rest[start..].find("</think>") {
            Some(end) => rest = &rest[start + end + "</think>".len()..],
            None => rest = "",
        }
    }
    out.push_str(rest);
    without_notes(out.trim()).to_string()
}

/// The answer without the notes some models write first in plain prose
/// when asked not to think ("The user wants…", "Wait, …"). A paragraph that
/// speaks of "the user" or opens with "Wait"/"Hmm" starts the notes; the
/// paragraphs after it that open like notes ("Let me", "I need", "So"…)
/// go with them. A fence or a step line is never a note, and notes alone
/// are kept rather than leaving nothing.
fn without_notes(text: &str) -> &str {
    let lower = |p: &str| p.trim_start().to_lowercase();
    let starts = |p: &str| lower(p).contains("the user") || ["wait", "hmm"].iter().any(|w| lower(p).starts_with(w));
    let goes_on = |p: &str| starts(p) || ["let me", "i need", "i should", "i'll", "i will", "so ", "but ", "actually", "okay", "ok,", "first,", "now,"]
        .iter().any(|w| lower(p).starts_with(w));
    let kept = |p: &str| p.contains("```") || p.lines().any(|line| line.trim_start().starts_with("Step:"));
    let mut rest = text;
    let mut first = true;
    loop {
        let (paragraph, after) = rest.split_once("\n\n").unwrap_or((rest, ""));
        let note = if first { starts(paragraph) } else { goes_on(paragraph) };
        if !note || kept(paragraph) || after.trim().is_empty() {
            return if first { text } else { rest.trim_start() };
        }
        rest = after.trim_start_matches('\n');
        first = false;
    }
}

/// The script inside an answer: the fenced block that holds an `Issue:`
/// line, else the first fenced block, else the answer itself.
pub fn script_in(answer: &str) -> String {
    let blocks: Vec<&str> = answer
        .split("```")
        .skip(1)
        .step_by(2)
        // The rest of the opening fence's line is its language tag.
        .map(|block| block.split_once('\n').map_or("", |(_, body)| body))
        .collect();
    let has_issue = |block: &str| block.lines().any(|l| l.trim_start().to_ascii_lowercase().starts_with("issue:"));
    blocks
        .iter()
        .find(|block| has_issue(block))
        .or(blocks.first())
        .map_or(answer, |block| block)
        .trim()
        .to_string()
}

/// The script with every `Layout:` line dropped that the importer refuses
/// (slots that do not match the page's panels, a shape it cannot read, one
/// in the wrong place), and how many were dropped. The line is optional (the
/// app picks a layout for the panel count), and a small model miscounts it
/// more than anything else; refusing the whole script for it helps no one.
pub fn without_bad_layouts(script: &str) -> (String, usize) {
    let mut lines: Vec<&str> = script.lines().collect();
    let mut dropped = 0;
    // Each pass removes one line, so this ends.
    while let Err(problem) = crate::comic_script::parse(&lines.join("\n")) {
        let at = problem.line.wrapping_sub(1);
        let is_layout = lines.get(at).is_some_and(|l| l.trim().trim_start_matches('#').trim_start().to_ascii_lowercase().starts_with("layout"));
        if !is_layout {
            break;
        }
        lines.remove(at);
        dropped += 1;
    }
    (if dropped == 0 { script.to_string() } else { lines.join("\n") }, dropped)
}

/// The server's own address, without the "/v1" of the OpenAI paths: where
/// LM Studio's and Ollama's own endpoints live.
pub fn server_root(address: &str) -> String {
    let at = url(address, "");
    at.strip_suffix("/v1").unwrap_or(&at).to_string()
}

/// Whether Ollama's `GET /api/ps` lists `model` as loaded. A name given
/// without a tag means its "latest".
pub fn ollama_has_loaded(running: &Value, model: &str) -> bool {
    let tagged = format!("{model}:latest");
    running["models"].as_array().into_iter().flatten().any(|m| [&m["name"], &m["model"]].iter().any(|name| name.as_str().is_some_and(|name| name == model || name == tagged)))
}

/// The loaded instances of `model` in LM Studio's `GET /api/v1/models`.
pub fn loaded_instances(listed: &Value, model: &str) -> Vec<String> {
    listed["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["key"] == model)
        .flat_map(|m| m["loaded_instances"].as_array().into_iter().flatten())
        .filter_map(|instance| instance["id"].as_str().map(str::to_owned))
        .collect()
}

/// The system prompt of "check the page's render": the page's script, and
/// what to look for in the picture sent with it. The model must describe
/// each panel before it judges: asked only for problems, a real vision
/// model answered "No problems found" on a page with two (2026-12-10).
/// `lettered` is false for an art render, whose lettering is added later.
/// The answer is a list for the user to read; nothing is changed.
pub fn render_check_instructions(page_script: &str, lettered: bool) -> String {
    let lettering = if lettered {
        "The page is lettered: every caption, balloon and sound effect of the script should be in its panel, spelled as written and given to the right character."
    } else {
        "This is the art before lettering: the script's captions, balloons and sound effects are added later, so their absence is not a problem. Words drawn into the picture are a problem unless a shot asks for them (a sign, a logo, a screen)."
    };
    format!("You check a comic page against its script. The picture is the page; the script is below. {lettering}\n\nWrite one line for each panel of the picture, top to bottom, in this form:\nPanel N: shows <what is in the picture>; words: <every word written in it, or none>; <matches, or problem: what differs from the script>\n\nThen one last line: either the panels that are missing or extra compared with the script, or \"Panel count matches.\" Report only what you can see. Do not rewrite the script.\n\nThe script:\n```\n{}\n```", page_script.trim())
}

/// The page numbers the user's words name: "page 2", "Page two", "p. 3"
/// is not read. Revise changes only the open page, and asked about page 2
/// with page 4 open it rewrote page 4's panel 3 (2026-12-15).
pub fn named_pages(text: &str) -> Vec<usize> {
    const WORDS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.windows(2).filter(|pair| pair[0] == "page")
        .filter_map(|pair| pair[1].parse().ok().or_else(|| WORDS.iter().position(|w| *w == pair[1]).map(|i| i + 1)))
        .collect()
}

/// The first look of "check the page's render": the picture alone, before
/// the script. Shown the script with the picture, a vision model repeated
/// the shot back ("jaw dropped wide open; matches") over a face whose
/// mouth was closed; asked with the picture alone, it saw it was closed.
pub fn blind_look_instructions() -> &'static str {
    "Describe this comic page panel by panel: top to bottom, and left to right within a row. For each panel write one line starting \"Panel N:\" with who is in it (how many people, what they wear), each one's pose and facial expression (mouth open or closed, where the eyes look), what they hold, the setting and light, and every word written in it, exactly as written, or \"no words\". Describe only what you can see; do not guess a story or what anyone is thinking."
}

/// Added to the check's instructions in place of the picture: what the
/// first look saw, which the check judges from.
pub fn described_note(description: &str) -> String {
    format!("\n\nThe picture is not sent with this message. Below is what it shows, panel by panel, written by someone who looked at it before reading the script. Judge only from this description: where it does not show what a shot asks for (who, how many, pose, expression, what is held, the words), that is a problem, even if the script says otherwise.\n\nWhat the picture shows:\n```\n{}\n```", description.trim())
}

/// Told with the picture of the page as drawn, when the user shows the
/// model the page: it compares and rewrites the shots the render missed.
pub fn look_note() -> &'static str {
    "\n\nThe picture sent with the user's message is this page as it is drawn now. Look at it panel by panel against the page's script. Where the picture misses or contradicts what a shot asks for (who is there, how many, pose, expression, clothing, colours, what is held, the setting), say so first in a few short lines, then rewrite those shots so the next render gets them right: plain, concrete words for what must be seen, and leave the shots it got right as they are. Do what the user asks; if they only ask what is wrong, list it and still give the page with the fixes."
}

/// A picture made small for a vision model, as JPEG bytes: its long side at
/// most `long_side`. Three full-size pictures overflowed a model loaded with
/// the usual context (each costs tokens by its size).
pub fn small_picture(file: &Path, long_side: u32) -> Option<Vec<u8>> {
    small_picture_of(&std::fs::read(file).ok()?, long_side)
}

/// `small_picture` from the picture's bytes.
pub fn small_picture_of(bytes: &[u8], long_side: u32) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(bytes).ok()?;
    let picture = if picture.width().max(picture.height()) > long_side { picture.thumbnail(long_side, long_side) } else { picture };
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(picture.to_rgb8()).write_to(&mut out, image::ImageFormat::Jpeg).ok()?;
    Some(out.into_inner())
}

/// Added to `look_note` when the page's people's reference pictures go
/// before the page (B14).
pub fn refs_note() -> &'static str {
    " Before the page come the reference pictures of the page's people, each named: compare each person on the page with theirs (face, hair, colours, build, markings). A shot does not describe them, as the app sends their description; where someone is drawn unlike their picture, say so, and in the shot say only what must change for that panel (for example the pose or what they hold), or that the panel needs a redraw."
}

/// What the model is told when the importer refuses its script.
pub fn refusal(problem: &str) -> String {
    format!("Prompt2Panel refused that script: {problem}. Fix it by the rules and answer with the whole corrected script in one fenced text block.")
}

/// One step of "work on the comic, step by step": what the model asks the
/// app to do next. Pages and panels count from 1, panels in reading order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Step {
    /// Show the page; in the Lettering or Edit tab when one is named.
    Open {
        page: usize,
        /// Absent in chats saved before steps named a tab.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tab: Option<Tab>,
    },
    /// Give the page this many panels, in the layout the app picks.
    Layout { page: usize, panels: usize },
    /// Put a whole page's shots and lettering on it, from a one-page
    /// script; a page one past the last is added first.
    Write { page: usize, script: String },
    /// Take back the last change to the page's words or layout.
    Undo { page: usize },
    /// Say what a character wears on the page (`Wears::read` reads
    /// `outfit`); the shots stay as they are.
    Wears { page: usize, who: String, outfit: String },
    /// Give a panel a new shot (what the art shows).
    Revise { page: usize, panel: usize, shot: String },
    Generate { page: usize },
    /// Draw one panel again, from its shot, and put it on the page.
    Redraw { page: usize, panel: usize },
    Letter { page: usize, model: bool },
    Check { page: usize },
    Approve { page: usize },
    /// Make a character, kept with the comic and ticked under Cast.
    /// `sheet` holds its fields as "Label: value" lines
    /// (`characters::form_from_sheet` reads them).
    Character { name: String, sheet: String },
    /// Draw a character's reference picture, from the front, and keep it.
    /// `who` is the @ name without the @.
    Picture { who: String },
    /// Change lines of a character's description for good (a scar from
    /// now on, new hair). `who` is the @ name without the @; `sheet` holds
    /// only the lines that change, as "Label: value".
    Change { who: String, sheet: String },
    /// Every page read right to left (manga) or left to right.
    Reading { rtl: bool },
    /// Move a page to the comic's trash.
    Delete { page: usize },
    Done,
}

/// The Comic tab a step shows its page in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    Page,
    Edit,
    Lettering,
}

/// "page 3", or "the cover" for 0.
fn pg(page: usize) -> String {
    if page == 0 { "the cover".into() } else { format!("page {page}") }
}

impl Step {
    /// The card's title: "Redraw page 2 · panel 3".
    pub fn title(&self) -> String {
        match self {
            Step::Open { page, tab: None | Some(Tab::Page) } => format!("Open {}", pg(*page)),
            Step::Open { page, tab: Some(Tab::Edit) } => format!("Open {} in Edit", pg(*page)),
            Step::Open { page, tab: Some(Tab::Lettering) } => format!("Open {} in Lettering", pg(*page)),
            Step::Layout { page, panels } => format!("{} · {panels} panel{}", if *page == 0 { "Cover".to_string() } else { format!("Page {page}") }, if *panels == 1 { "" } else { "s" }),
            Step::Write { page, .. } => format!("Write {}", pg(*page)),
            Step::Wears { page, who, .. } => format!("What @{who} wears on {}", pg(*page)),
            Step::Undo { page } => format!("Undo on {}", pg(*page)),
            Step::Revise { page, panel, .. } => format!("Revise {} · panel {panel}", pg(*page)),
            Step::Generate { page } => format!("Generate {}", pg(*page)),
            Step::Redraw { page, panel } => format!("Redraw {} · panel {panel}", pg(*page)),
            Step::Letter { page, model: false } => format!("Letter {} · by hand", pg(*page)),
            Step::Letter { page, model: true } => format!("Letter {} · with the model", pg(*page)),
            Step::Check { page } => format!("Check {}", pg(*page)),
            Step::Approve { page } => format!("Approve {}", pg(*page)),
            Step::Character { name, .. } => format!("Make the character {}", name.trim()),
            Step::Picture { who } => format!("Reference picture of @{who}"),
            Step::Change { who, .. } => format!("Change @{who}"),
            Step::Reading { rtl: true } => "Read right to left".into(),
            Step::Reading { rtl: false } => "Read left to right".into(),
            Step::Delete { page } => format!("Delete {}", pg(*page)),
            Step::Done => "Done".into(),
        }
    }

    /// What the step does, under its title.
    pub fn what(&self) -> String {
        match self {
            Step::Open { tab: None | Some(Tab::Page), .. } => "Opens the page in the Comic view.".into(),
            Step::Open { tab: Some(Tab::Edit), .. } => "Opens the page in the Edit tab, where you select part of the picture and change it.".into(),
            Step::Open { tab: Some(Tab::Lettering), .. } => "Opens the page in the Lettering tab, where you place and move balloons, captions and sound effects.".into(),
            Step::Layout { .. } => "Lays the page out again for this many panels. Shots move along in reading order; with fewer panels, the last one gets the rest. Undo puts it back.".into(),
            Step::Write { .. } => "Puts the shots and lettering written above on the page, with as many panels as written. A page that is not there yet is added at the end. Nothing is drawn. Undo puts it back.".into(),
            Step::Undo { .. } => "Takes back the last change to this page's words or layout. Drawings stay: every render is kept under Renders.".into(),
            Step::Wears { outfit, .. } => format!("On this page: \u{201c}{outfit}\u{201d}, in place of their usual outfit. It is set in the page's Cast and sent when the page is drawn; the shots stay as they are. Nothing is drawn."),
            Step::Revise { shot, .. } => format!("New shot: \u{201c}{shot}\u{201d} The other panels stay as they are. Undo puts it back."),
            Step::Generate { .. } => "Draws the page with the comic's Style Lab settings. The result is a new render; the ones before stay.".into(),
            Step::Redraw { .. } => "Draws only this panel again, from its shot, and puts it over the page's art. The result is a new render; the one before stays.".into(),
            Step::Letter { model: false, .. } => "Draws the page's lettering as placed on its newest art. A new lettered take.".into(),
            Step::Letter { model: true, .. } => "Draws the lettering as placed, then the lettering model redraws it as comic lettering. A new lettered take.".into(),
            Step::Check { .. } => "Looks at the page first, then reads its script, and says what does not match.".into(),
            Step::Approve { .. } => "Marks the page's newest render approved, for Final proof.".into(),
            Step::Character { name, sheet } => {
                let form = crate::characters::form_from_sheet(name, sheet);
                format!("Saves {} to Characters, kept with this comic, and ticks them under Cast as @{}: every page that names them is sent this description, so they are drawn alike. Nothing is drawn.",
                    form[0].trim(), crate::characters::handle_of_form(&form))
            }
            Step::Change { .. } => "Changes these lines of their description in Characters, for every page from now on. Nothing is drawn; pages drawn before keep the old look until they are drawn again.".into(),
            Step::Picture { .. } => "Draws them once from the front, in the comic's Style Lab settings, and keeps it as their reference picture (and their profile picture when they have none). One ComfyUI run.".into(),
            Step::Reading { rtl: true } => "Every page's panels are numbered and read from the right, as in manga; new pages keep it. The boxes and their words stay where they are. Pages drawn before are not drawn again.".into(),
            Step::Reading { rtl: false } => "Every page's panels are numbered and read from the left; new pages keep it. The boxes and their words stay where they are.".into(),
            Step::Delete { .. } => "Moves the page, with its renders, to the comic's trash (Start, Trash), where it can be put back. The pages after it move up one.".into(),
            Step::Done => String::new(),
        }
    }

    pub fn page(&self) -> Option<usize> {
        match self {
            Step::Wears { page, .. } | Step::Open { page, .. } | Step::Layout { page, .. } | Step::Write { page, .. } | Step::Undo { page } | Step::Revise { page, .. } | Step::Generate { page } | Step::Redraw { page, .. }
            | Step::Letter { page, .. } | Step::Check { page } | Step::Approve { page } | Step::Delete { page } => Some(*page),
            Step::Character { .. } | Step::Picture { .. } | Step::Change { .. } | Step::Reading { .. } | Step::Done => None,
        }
    }

    /// The tab Go shows: the one the step works in. None leaves the view
    /// on the tab it is on.
    pub fn tab(&self) -> Option<Tab> {
        match self {
            Step::Open { tab, .. } => *tab,
            Step::Letter { .. } => Some(Tab::Lettering),
            Step::Layout { .. } | Step::Write { .. } | Step::Wears { .. } | Step::Undo { .. } | Step::Revise { .. } | Step::Generate { .. } | Step::Redraw { .. } => Some(Tab::Page),
            Step::Check { .. } | Step::Approve { .. } | Step::Character { .. } | Step::Picture { .. } | Step::Change { .. } | Step::Reading { .. } | Step::Delete { .. } | Step::Done => None,
        }
    }
}

/// A line of an answer as a step line: what follows "Step:" (bold or not).
fn step_line(line: &str) -> Option<&str> {
    let l = line.trim().trim_matches(|c| c == '*' || c == '`' || c == '>').trim();
    (l.len() > 5 && l.get(..5).is_some_and(|w| w.eq_ignore_ascii_case("step:"))).then(|| l[5..].trim())
}

/// An answer up to and with its first step line, without its thinking. A
/// model that writes two steps in one answer ("revise…", then "now I'll
/// redraw…") gets the first run; the second was run in its place, and the
/// revise never happened. The text is unchanged when it has no step line.
pub fn up_to_step(text: &str) -> String {
    let answer = without_thinking(text);
    let mut kept = Vec::new();
    for line in answer.lines() {
        kept.push(line);
        if step_line(line).is_some() {
            return kept.join("\n");
        }
    }
    answer.to_string()
}

/// The step of an answer: its first line starting "Step:" (bold or not).
/// None when it has none; Err when it has one that cannot be read. A write
/// step takes its page's script from the answer's fenced block.
/// A write step's script as the importer reads it: a cover's script has
/// "Cover" where a page's has "Page N".
pub fn page_script(script: &str) -> String {
    script.lines().map(|line| {
        let name = line.trim().trim_end_matches(':').trim();
        if crate::comic::is_cover(name) { "Page 1" } else { line }
    }).collect::<Vec<_>>().join("\n")
}

pub fn step_in(text: &str) -> Option<Result<Step, String>> {
    let answer = without_thinking(text);
    let rest = answer.lines().find_map(step_line)?;
    Some(read_step(rest).and_then(|step| match step {
        Step::Write { page, .. } => {
            let script = script_in(&answer);
            if !script.lines().any(|l| l.trim_start().to_ascii_lowercase().starts_with("panel")) {
                return Err("a write step needs the page as a one-page script in a fenced text block before the step line".into());
            }
            Ok(Step::Write { page, script })
        }
        Step::Character { name, .. } => {
            let sheet = script_in(&answer);
            let form = crate::characters::form_from_sheet(&name, &sheet);
            if crate::characters::described(&form) == 0 {
                return Err("a character step needs the character as Label: value lines (Gender, Age, Body, Hair, Eyes, Clothing…) in a fenced text block before the step line".into());
            }
            if form[0].trim().is_empty() {
                return Err("a character step needs a name: Step: character <Name>".into());
            }
            Ok(Step::Character { name: form[0].trim().to_string(), sheet })
        }
        Step::Change { who, .. } => {
            let sheet = script_in(&answer);
            let form = crate::characters::sheet_lines("", &sheet);
            if crate::characters::described(&form) == 0 {
                return Err("a change step needs the lines that change as Label: value lines (Hair, Eyes, Body, Clothing…) in a fenced text block before the step line".into());
            }
            Ok(Step::Change { who, sheet })
        }
        step => Ok(step),
    }))
}

fn read_step(rest: &str) -> Result<Step, String> {
    let (head, words) = match rest.split_once(':') {
        Some((head, words)) => (head, words.trim().trim_matches(|c| c == '"' || c == '\u{201c}' || c == '\u{201d}').trim()),
        None => (rest, ""),
    };
    let lower = head.to_lowercase();
    let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let number_after = |word: &str| tokens.windows(2).find(|pair| pair[0] == word).and_then(|pair| pair[1].parse::<usize>().ok()).filter(|n| *n > 0);
    let verb = tokens.first().copied().unwrap_or_default();
    if verb == "done" {
        return Ok(Step::Done);
    }
    // "read right to left", "read left to right": every page.
    if verb == "read" {
        let rtl = match tokens.get(1).copied() {
            Some("right") => true,
            Some("left") => false,
            _ => return Err(format!("\u{201c}{rest}\u{201d} says no way to read: write read right to left, or read left to right")),
        };
        return Ok(Step::Reading { rtl });
    }
    // "character Rusty" and "picture @rusty" name no page.
    if verb == "character" {
        let name = head.trim().get(9..).unwrap_or_default().trim().trim_start_matches('@');
        let name = if name.is_empty() { words } else { name };
        return Ok(Step::Character { name: name.trim().trim_matches(['"', '\u{201c}', '\u{201d}']).to_string(), sheet: String::new() });
    }
    if verb == "change" {
        let who = head.split_once('@').map(|(_, rest)| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect::<String>().to_lowercase())
            .filter(|who| !who.is_empty())
            .ok_or_else(|| format!("\u{201c}{rest}\u{201d} names nobody: write the @ name, e.g. change @name"))?;
        return Ok(Step::Change { who, sheet: String::new() });
    }
    if matches!(verb, "picture" | "reference") {
        let named = head.split_once('@').map(|(_, rest)| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect::<String>().to_lowercase());
        let who = named.or_else(|| tokens.iter().skip(1).filter(|t| !matches!(**t, "of" | "for" | "picture")).last().map(|t| t.to_string()))
            .filter(|who| !who.is_empty())
            .ok_or_else(|| format!("\u{201c}{rest}\u{201d} names nobody: write the @ name, e.g. picture @name"))?;
        return Ok(Step::Picture { who });
    }
    // "cover" (or "page 0") is the cover.
    let page = if tokens.contains(&"cover") { Some(0) } else { tokens.windows(2).find(|pair| pair[0] == "page").and_then(|pair| pair[1].parse::<usize>().ok()) };
    let page = page.ok_or_else(|| format!("\u{201c}{rest}\u{201d} names no page: write \u{201c}page\u{201d} and its number"))?;
    let panel = || number_after("panel").ok_or_else(|| format!("\u{201c}{rest}\u{201d} names no panel: write \u{201c}panel\u{201d} and its number"));
    Ok(match verb {
        "open" => Step::Open { page, tab: if tokens.contains(&"lettering") { Some(Tab::Lettering) } else if tokens.contains(&"edit") { Some(Tab::Edit) } else { None } },
        "write" => Step::Write { page, script: String::new() },
        "undo" => Step::Undo { page },
        "delete" | "remove" => Step::Delete { page },
        "wears" => {
            // "wears page 2 @mira: a red coat": the @ name, else the word
            // that is not the page.
            let named = head.split_once('@').map(|(_, rest)| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-').collect::<String>().to_lowercase());
            let who = named.or_else(|| tokens.iter().skip(1).filter(|t| !matches!(**t, "page" | "cover" | "on") && t.parse::<usize>().is_err()).last().map(|t| t.to_string()))
                .filter(|who| !who.is_empty())
                .ok_or_else(|| format!("\u{201c}{rest}\u{201d} names nobody: write the @ name, e.g. wears page 1 @name: a red coat"))?;
            if words.is_empty() {
                return Err(format!("\u{201c}{rest}\u{201d} gives no outfit: put it after a colon, or write nothing, in the shots, or usual"));
            }
            Step::Wears { page, who, outfit: words.to_string() }
        }
        "layout" => {
            let panels = words.split(|c: char| !c.is_ascii_digit()).find_map(|n| n.parse::<usize>().ok()).filter(|n| (1..=12).contains(n))
                .ok_or_else(|| format!("\u{201c}{rest}\u{201d} gives no panel count: put it after a colon, e.g. layout page 1: 3 panels"))?;
            Step::Layout { page, panels }
        }
        "revise" => {
            let panel = panel()?;
            if words.is_empty() {
                return Err(format!("\u{201c}{rest}\u{201d} gives no new shot: put it after a colon"));
            }
            Step::Revise { page, panel, shot: words.to_string() }
        }
        "generate" => Step::Generate { page },
        "redraw" => Step::Redraw { page, panel: panel()? },
        "letter" => Step::Letter { page, model: tokens.contains(&"model") },
        "check" => Step::Check { page },
        "approve" => Step::Approve { page },
        other => return Err(format!("\u{201c}{other}\u{201d} is not a step: use open, write, wears, character, picture, layout, revise, undo, generate, redraw, letter, check, approve or done")),
    })
}

/// One page as the step-by-step model is told about it.
pub struct PageState {
    pub name: String,
    /// Each panel's shot, in reading order.
    pub shots: Vec<String>,
    /// Each panel's lettering as script lines
    /// (`comic_script::lettering_lines`), in the same order.
    pub letters: Vec<Vec<String>>,
    pub renders: usize,
    /// The newest render has lettering on it.
    pub lettered: bool,
    /// Lettering pieces placed on the page (balloons, captions, sound effects).
    pub words: usize,
    pub approved: bool,
    pub panel_by_panel: bool,
    /// Who wears something other than their usual outfit on this page, as
    /// (@ name without the @, what a `Wears` line says).
    pub wears: Vec<(String, String)>,
    /// Each panel's shape ("wide", "tall", "square"), in the order of `shots`.
    pub shapes: Vec<&'static str>,
}

/// What the model is told in "work on the comic, step by step".
/// `cast`: (@ name without the @, full name, sheet) of everyone on the comic's pages.
/// Past this many characters the pages are listed in full only near the
/// work (about 3,000 tokens): a 60-page comic was 25,000 tokens and no
/// question fitted the model's 8,192.
pub const PAGES_IN_FULL: usize = 12_000;

/// `asked`: page numbers the user's message names, listed in full.
pub fn step_instructions(title: &str, style: &str, cast: &[(String, String, String)], pages: &[PageState], open: Option<usize>, asked: &[usize]) -> String {
    let mut out = String::from("You work in Prompt2Panel's Comic view with the user, one step at a time. You cannot press buttons yourself: you propose one step, the user presses Go, and you are told what happened. Then you propose the next step, until the user's request is done.\n\nEnd every answer with exactly one step line, the last line of the answer, in one of these forms. One step an answer: never write a second step line, and do not say what you will do after it.\nStep: open page N\nStep: open page N in lettering\nStep: open page N in edit\nStep: write page N\nStep: wears page N @name: <what they wear on that page, the clothes only>\nStep: change @name\nStep: character <Name>\nStep: picture @name\nStep: layout page N: K panels\nStep: revise page N panel M: <the panel's new shot>\nStep: generate page N\nStep: redraw page N panel M\nStep: undo page N\nStep: letter page N\nStep: letter page N with model\nStep: check page N\nStep: approve page N\nStep: read right to left\nStep: read left to right\nStep: delete page N\nStep: done\n\nWhat the steps do:\n- open: shows the page. \"in lettering\" shows it in the Lettering tab, where the user places and moves balloons, captions and sound effects by hand; \"in edit\" shows it in the Edit tab, where the user selects part of the picture and changes it. Use these when the user asks to go to Lettering or Edit, or wants to do that work by hand; you cannot place lettering or change the picture there yourself. Every other step shows its page in the tab it works in by itself (letter in Lettering, the rest in Page), so no open step goes before it.\n- write: puts a whole page's shots and lettering on the page. Give the page as a one-page script in a fenced text block before the step line, in this form:\n```text\nIssue: <the comic's title>\nPage N\nPanel 1: <the shot: what the art shows>\n<the speaker's name>: <what they say>\n<the speaker's name> [thought]: <what they think>\nCaption: <narration>\nSFX: <a sound>\nPanel 2: <the shot>\n```\nOne Panel line for each panel the page should have, lettering lines under their panel. The script's lettering lines become the page's lettering: on a page that has lettering (shown below under its panels), write again every line that should stay, as it is shown, and leave out or change only what the user wants gone or changed. A script with no lettering line at all leaves the page's lettering as it is. Use write for a page with no shots, for a new page (N one more than the last page adds it at the end), and when most of a page changes. Write lays the page out for as many panels as it has Panel lines, so no layout step follows it. A comic with empty pages is made by writing the cover, then each page in turn, then generating each. For the cover write \"Cover\" in place of the script's \"Page N\" line and \"Step: write cover\": one panel, the cover picture, and under it a \"Title:\" line with the comic's title. The cover has no number: the page after it is Page 1.\n- undo: takes back the last write, revise or layout on that page. Use it when the user wants a change put back. Drawings are not undone: earlier renders stay.\n- character: makes a new character, kept with this comic and ticked under Cast, so every page that names them by @ name is sent the same description and they are drawn alike. Use it for a person, animal or creature who is in more than one panel and has no @ name yet, before the first page that shows them is written. Give the character in a fenced text block before the step line, one field a line, in plain words for what can be seen:\n```text\nName: <full name>\n@ name: <one short lower-case word>\nGender: <or leave the line out>\nAge: <a number or a few words>\nBody: <what they are, build and height: a small copper robot dog with floppy metal ears>\nHair: \nEyes: \nClothing: <one outfit, the one they wear most; an outfit for part of the story (summer, a party) is not written here but on the page that has it>\nPersonality: <a few words>\n```\nLeave out a line that does not apply (a robot has no Hair). Never a name or @ name someone in the cast has. After it, write them by their @ name in every shot.\n- change: changes a character for good, from now on in the story (a scar, new hair, a new usual outfit). Give only the lines that change in a fenced text block before the step line, as for character (Hair: short and grey), then Step: change @name. The user sees the old and new lines before Go. Clothes for one page only are a wears step, not a change.\n- picture: draws a character's reference picture once, from the front, and keeps it with them; someone whose line below says Reference pictures has them already. Only when the user asks for one, or a run to the end says so.\n- layout: lays the page out again for K panels (the app picks the frames). Use it when the user wants another number of panels than the page has, before revising the shots and generating.\n- revise: replaces one panel's shot (what its art shows). Write the whole new shot as the shot guide below says. It changes words only; nothing is drawn.\n- generate: draws the whole page from its shots. Use it for a page with no render, or when most panels are wrong.\n- redraw: draws one panel again from its shot and puts it on the page; the rest of the page stays. When the user asks to change a panel, revise its shot first, then redraw it.\n- check: looks at the newest render and compares it with the shots. Check after every generate or redraw.\n- letter: puts the page's lettering (balloons, captions, sound effects) on its newest art. \"with model\" then has the lettering model redraw it as comic lettering. Letter only when the art is right.\n- approve: marks the newest render approved for the finished book. Only when the user is happy with the page.\n- read right to left: every page's panels are read from the right, as in manga (read left to right puts it back). Use it when the user asks for a manga, or for pages read from the right.\n- delete: moves the page to the comic's trash, from where the user can put it back; the pages after it move up. Use it only when the user asks for a page to go, or asked for no cover and the comic has an empty one (delete cover).\n- done: nothing more to do; say what was done. Words alone change no picture: before done, when you changed shots on a page that has no render, or was drawn before the change, propose generating it (or redrawing the panel you changed), unless the user asked for the words only. Skip tells you they do not want it.\n\nPages and panels count from 1; panels in reading order, as listed below. A cover is not a numbered page: write \"cover\" for it (Step: generate cover). Before the step line, say in one or two short sentences what you will do and why. If a step fails, say so plainly and propose a fix or ask the user. Do only what the user asked; never redraw or approve a page the user did not ask about. Never propose a step that would change nothing.\n\n");
    if !cast.is_empty() {
        out.push_str("Write the people in a shot by @ name: @name means that person is drawn in the panel, and the image model is sent who they are and what they wear, so do not describe either in a shot. A plain name is only words: \"Dex's hand reaches in\" draws a hand, not Dex.\nWhat they wear: their usual outfit, unless the page says otherwise. When the story has someone in something else on a page, a write step's script says so once, on a line under its Page line: `Wears @name: <the outfit on this page>`, or `Wears @name: nothing`, or `Wears @name: in the shots` when they change partway through the page (then say what they wear in each shot). A write step with no Wears line keeps what the page has them wear (shown under it); `Wears @name: usual` puts the usual outfit back. Private details are sent by the app only with `nothing`; never write them into a shot. On a page that is written already, use a wears step instead (Step: wears page N @name: <the outfit>, or nothing, in the shots, usual): it changes only what they wear and leaves the shots and lettering alone. If a shot on that page names the old outfit, revise that shot next. The page must be generated again for the art to show it.\nUse only these @ names:\n");
        for (handle, name, look) in cast {
            out.push_str(&format!("@{handle} = {name}{}\n", if look.trim().is_empty() { String::new() } else { format!(": {}", look.trim()) }));
        }
        out.push_str("Anyone else who is in more than one panel of a page you write: make them a character first (Step: character <Name>), then write them by @ name. Someone seen once: describe them in a few words (hair, build, clothes).\n\n");
    } else {
        out.push_str("No characters are chosen for this comic yet, so nobody has an @ name. When you write a page with a person, animal or creature in more than one panel, make them a character first (Step: character <Name>), then write them by @ name. Describe anyone seen once in a few words (age, hair, build, clothes).\n\n");
    }
    out.push_str(&format!("The comic: \u{201c}{title}\u{201d}."));
    if style.trim().is_empty() {
        out.push_str(" It has no look set yet (the user sets one in Style Lab): pages are drawn in the image model's plain style. Do not write art-style words into shots.");
    } else {
        out.push_str(&format!(" Its look: {}.", style.trim()));
    }
    out.push('\n');
    let names: Vec<&str> = pages.iter().map(|page| page.name.as_str()).collect();
    let listed = |page: &PageState| page.shots.iter().chain(page.letters.iter().flatten()).map(|t| t.len() + 12).sum::<usize>();
    let short = pages.iter().map(listed).sum::<usize>() > PAGES_IN_FULL;
    // Near the work: the open page and its neighbours, pages the user names,
    // and the next page to write with the one before it.
    let next = pages.iter().position(|page| page.shots.iter().all(|s| s.trim().is_empty()));
    let near = |at: usize, n: usize| {
        open.is_some_and(|o| n.abs_diff(o) <= 1) || asked.contains(&n) || next.is_some_and(|w| at + 1 >= w && at <= w)
    };
    if short {
        out.push_str("The comic is long, so pages far from the work are listed in one line. To see one in full, open it (Step: open page N); the open page is always listed in full.\n");
    }
    for (at, page) in pages.iter().enumerate() {
        let n = crate::comic::step_number(&names, at);
        let state = match (page.renders, page.approved) {
            (0, _) => "no render yet".to_string(),
            (count, approved) => format!("{count} render{}, the newest {}{}", if count == 1 { "" } else { "s" },
                if page.lettered { "lettered" } else { "not lettered" }, if approved { ", approved" } else { "" }),
        };
        let heading = if n == 0 { "Cover".to_string() } else { format!("Page {n}") };
        out.push_str(&format!("\n{heading} ({}){}: {state}; {} lettering piece{}{}.\n", page.name,
            if open == Some(n) { ", open now" } else { "" }, page.words, if page.words == 1 { "" } else { "s" },
            if page.panel_by_panel { "; drawn panel by panel" } else { "" }));
        if short && !near(at, n) {
            let first = page.shots.first().map(|s| s.split_whitespace().take(12).collect::<Vec<_>>().join(" ")).unwrap_or_default();
            out.push_str(&format!("  {} panel{}; panel 1: {first}\u{2026}\n", page.shots.len(), if page.shots.len() == 1 { "" } else { "s" }));
            continue;
        }
        for (handle, worn) in &page.wears {
            out.push_str(&format!("  Wears @{handle}: {worn}\n"));
        }
        for (p, shot) in page.shots.iter().enumerate() {
            let shape = page.shapes.get(p).map_or_else(String::new, |shape| format!(" ({shape})"));
            out.push_str(&format!("  Panel {}{shape}: {}\n", p + 1, if shot.trim().is_empty() { "(no shot)" } else { shot.trim() }));
            for line in page.letters.get(p).into_iter().flatten() {
                out.push_str(&format!("    {}\n", line.replace('\n', " ")));
            }
        }
    }
    out
}

/// How a run to the end letters its pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunLettering {
    /// Drawn as placed.
    #[default]
    Hand,
    /// Redrawn by the lettering model.
    Model,
    /// Left to the user.
    None,
}

/// A run to the end of "step by step": every step the model proposes is
/// run without a Go, inside these limits, until it says it is done or
/// something stops the run. Approving stays the user's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub lettering: RunLettering,
    /// Pages are checked: the model can see pictures.
    pub checks: bool,
    /// The most steps the run may take.
    pub max_steps: usize,
    /// The most art runs (generate, redraw) one page may have.
    pub max_art: usize,
    /// Steps run so far.
    pub steps: usize,
    /// Art runs so far, by page number (0 is the cover).
    pub art: std::collections::BTreeMap<usize, usize>,
    /// Steps the run told the model it would not take.
    pub turned_down: usize,
    /// A character step is followed by a picture step for them.
    pub pictures: bool,
    /// Characters made, and pictures drawn, so far.
    pub made: usize,
    pub drawn: usize,
    /// Pages written, lettered and checked, for the summary.
    pub written: usize,
    pub lettered: usize,
    pub checked: usize,
}

/// What a run does with the model's newest answer.
#[derive(Clone, Debug, PartialEq)]
pub enum RunNext {
    /// Run this step (a letter step made to follow the run's choice).
    Go(Step),
    /// Not run: the model is told this and proposes another.
    Tell(String),
    /// The run ends here, and why. The card stays for the user.
    Stop(String),
    /// The model said it is done.
    Finished,
}

/// The most characters one run makes: past that, people are described in words.
pub const RUN_CHARACTERS: usize = 6;

/// How many steps in a row a run turns down before it gives up.
const RUN_TURNED_DOWN: usize = 3;

/// How many step results a run sends back to the model: the comic's state
/// is told afresh every time, so older ones say nothing new.
pub const RUN_MEMORY: usize = 6;

impl Run {
    pub fn new(lettering: RunLettering, checks: bool, max_art: usize, max_steps: usize) -> Run {
        Run { lettering, checks, max_art: max_art.clamp(1, 10), max_steps: max_steps.clamp(1, 500), ..Run::default() }
    }

    /// What to do with the answer the model just gave: its step, if it
    /// ended with one, and whether that step is a write that would take
    /// lettering off a page.
    /// `loses_work`: the step would take away work on the page (a write
    /// that drops its lettering, a delete of a page with shots or art).
    pub fn next(&self, step: Option<&Step>, loses_work: bool) -> RunNext {
        let Some(step) = step else {
            return RunNext::Stop("the Assistant proposed no step: it may be asking you something".into());
        };
        if *step == Step::Done {
            return RunNext::Finished;
        }
        if self.steps >= self.max_steps {
            return RunNext::Stop(format!("it reached its limit of {} steps", self.max_steps));
        }
        let turn_down = |said: String| if self.turned_down >= RUN_TURNED_DOWN {
            RunNext::Stop("the Assistant kept proposing steps this run does not take".into())
        } else {
            RunNext::Tell(said)
        };
        match step {
            Step::Approve { page } => turn_down(format!(
                "Not run: approving is left to the user in a run to the end. Do not propose approving {} or any page; go on with the rest, or end with Step: done.", pg(*page))),
            Step::Letter { page, .. } if self.lettering == RunLettering::None => turn_down(format!(
                "Not run: the user letters the pages themself in this run. Do not propose lettering {} or any page; go on with the rest, or end with Step: done.", pg(*page))),
            Step::Letter { page, .. } => RunNext::Go(Step::Letter { page: *page, model: self.lettering == RunLettering::Model }),
            Step::Check { page } if !self.checks => turn_down(format!(
                "Not run: pages are not checked in this run. Do not propose checking {} or any page; go on with the rest, or end with Step: done.", pg(*page))),
            Step::Write { page, .. } if loses_work => RunNext::Stop(format!(
                "writing {} again would take lettering off it: that is yours to decide", pg(*page))),
            // An empty page (a cover asked away) goes; one with work on it
            // is the user's to delete.
            Step::Delete { page } if loses_work => RunNext::Stop(format!(
                "deleting {} would take away its shots or art: that is yours to decide", pg(*page))),
            Step::Generate { page } | Step::Redraw { page, .. } if self.art.get(page).copied().unwrap_or(0) >= self.max_art => RunNext::Stop(format!(
                "{} has had {} art run{}, the limit for one page", pg(*page), self.max_art, if self.max_art == 1 { "" } else { "s" })),
            Step::Character { name, .. } if self.made >= RUN_CHARACTERS => turn_down(format!(
                "Not run: this run has made {RUN_CHARACTERS} characters, as many as it may. Do not make {} or anyone else a character: describe them in a few words in every shot they are in.", name.trim())),
            // A character is the user's to change: the card shows the old
            // and new lines, and a run shows no card.
            Step::Change { who, .. } => RunNext::Stop(format!("changing @{who} in Characters is yours to decide")),
            Step::Picture { who } if !self.pictures => turn_down(format!(
                "Not run: this run draws no reference pictures. Do not propose one for @{who} or anyone; go on with the pages.")),
            step => RunNext::Go(step.clone()),
        }
    }

    /// Count a step that ran. A failed one ends the run: why.
    pub fn ran(&mut self, step: &Step, outcome: &Result<String, String>) -> Option<String> {
        self.steps += 1;
        self.turned_down = 0;
        match (step, outcome) {
            (_, Err(why)) => return Some(format!("the step \u{201c}{}\u{201d} failed ({})", step.title(), why.trim_end_matches('.'))),
            // A failed art run made no picture: it is not counted.
            (Step::Generate { page } | Step::Redraw { page, .. }, _) => *self.art.entry(*page).or_default() += 1,
            (Step::Write { .. }, _) => self.written += 1,
            (Step::Letter { .. }, _) => self.lettered += 1,
            (Step::Check { .. }, _) => self.checked += 1,
            (Step::Character { .. }, _) => self.made += 1,
            (Step::Picture { .. }, _) => self.drawn += 1,
            _ => {}
        }
        None
    }

    /// The run in a line, for the bar while it runs.
    pub fn progress(&self) -> String {
        let art: usize = self.art.values().sum();
        format!("step {} of at most {} \u{00b7} {art} art run{}", self.steps + 1, self.max_steps, if art == 1 { "" } else { "s" })
    }

    /// What the run did, said when it ends.
    pub fn summary(&self) -> String {
        let n = |count: usize, one: &str, many: &str| format!("{count} {}", if count == 1 { one } else { many });
        let art: usize = self.art.values().sum();
        // Characters only when the run made some: most runs make none.
        let made = match (self.made, self.drawn) {
            (0, _) => String::new(),
            (made, 0) => format!("{}, ", n(made, "character made", "characters made")),
            (made, drawn) => format!("{} ({} drawn), ", n(made, "character made", "characters made"), n(drawn, "reference picture", "reference pictures")),
        };
        format!("{}: {made}{} written, {} on {}, {} lettered, {} checked. No page was approved: that is left to you.",
            n(self.steps, "step", "steps"), n(self.written, "page", "pages"), n(art, "art run", "art runs"),
            n(self.art.len(), "page", "pages"), n(self.lettered, "page", "pages"), n(self.checked, "page", "pages"))
    }
}

/// What the model is told in "Make a character": the sheet's form, the
/// names it may not take, and the character open in Characters (as sheet
/// lines) when there is one to work on.
pub fn character_instructions(open: Option<&str>, taken: &[String]) -> String {
    let mut out = String::from("You help the user make a character for a comic in Prompt2Panel. The character is saved in the app's Characters, and whenever a page names them the image model is sent their description, so they are drawn alike on every page. Describe only what can be seen, in short plain phrases an image model reads: no story, no feelings in the looks.\n\nAnswer with one or two short sentences, then the character in a fenced text block, one field a line, in this form:\n```text\nName: <full name>\n@ name: <one short lower-case word that shots call them by>\nGender: \nAge: <a number or a few words>\nBody: <what they are, build, height, skin; for an animal, robot or creature, what it is: a small copper robot dog>\nHair: \nEyes: \nEars: <only when not ordinary: pointed elf ears>\nTail: <only when they have one>\nClothing: <one outfit, the one they wear most; an outfit for part of the story (summer, a party) is not written here but on the page that has it>\nStyle: <a theme for them, if the user wants one>\nPersonality: <a few words>\nTags: <a few words, comma-separated>\n```\nLeave a line out when it does not apply (a robot has no Hair). Never write private body details: the user fills those in Characters. When the user asks for a change, write the whole character again with the change made.\n");
    if !taken.is_empty() {
        out.push_str(&format!("\nThese names are taken by other characters; do not use them or their first names as the @ name: {}.\n", taken.join(", ")));
    }
    if let Some(sheet) = open.filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("\nThe user has this character open in Characters: work on it. Keep what is written unless the user asks to change it, fill in what is empty, and write the whole character back:\n```text\n{}\n```\n", sheet.trim()));
    }
    out
}

/// What a vision model is told when the user hands Characters a picture
/// ("From a picture…"): describe the character in it, in the same fields as
/// Make a character, only what can be seen. `taken`: names other characters
/// have, as there.
pub fn picture_character_instructions(taken: &[String]) -> String {
    let mut out = String::from("You help the user make a character for a comic in Prompt2Panel from a picture they show you. The character is saved in the app's Characters and later drawn again from your words, in the comic's own style, so describe what makes them look like themselves: what they are, body shape, colours, face, hair, eyes, markings, clothes. Describe only what you can see in the picture, in short plain phrases an image model reads: no story, no feelings, no pose or expression (they change from panel to panel), no art style, no background. When the picture has more than one person or creature, describe the one most in view, unless the user names another.\n\nAnswer with one short sentence, then the character in a fenced text block, one field a line, in this form:\n```text\nName: <only when the picture writes it; else leave the line out>\nGender: \nAge: <a number or a few words>\nBody: <what they are, skin or fur colours and markings; for an animal, robot or creature, what it is: a small copper robot dog>\nBody type: <build and figure, plainly: slim, athletic, muscular, plump, heavy, stocky; wide hips, thick thighs, a round belly, broad shoulders; tall or short>\nChest: <for a woman, her bust size in plain words: flat, small, medium, large, very large>\nHair: <colour, length and style; a beard or moustache too>\nEyes: <colour and shape only, not where they look or how open>\nEars: <only when not ordinary: pointed elf ears>\nTail: <only when they have one>\nClothing: <what they wear in the picture, colours included>\n```\nLeave a line out when it does not apply or you cannot see it: never write none, unknown or not visible. Beyond the Chest line, write no private body details. If you cannot see a picture in this message, answer only: I cannot see pictures.\n");
    if !taken.is_empty() {
        out.push_str(&format!("\nThese names are taken by other characters; do not use them: {}.\n", taken.join(", ")));
    }
    out
}

/// Added to the step instructions while a run to the end is on.
pub fn run_note(run: &Run) -> String {
    let lettering = match run.lettering {
        RunLettering::Hand => "letter it (Step: letter page N)",
        RunLettering::Model => "letter it with the model (Step: letter page N with the model)",
        RunLettering::None => "do not letter it: the user does that",
    };
    let check = if run.checks { "check it (Step: check page N), and redraw a panel the check finds wrong, once; " } else { "do not check it (the user turned checks off); " };
    let pictures = if run.pictures { ", each followed by their reference picture (Step: picture @name)" } else { " (this run draws no reference pictures)" };
    format!("\nThe user pressed Run to the end: every step you propose is run at once, with nobody pressing Go, until you end with Step: done. So do not ask questions and do not wait for an answer: decide, and go on. First make a character (Step: character <Name>) for each person, animal or creature the story has on more than one page who has no @ name yet, at most {RUN_CHARACTERS} in all{pictures}; then write them by @ name in every shot. Take the pages in order, the cover first. For each page: write it if it has no shots; draw it if it has no render (Step: generate page N); {check}{lettering}; then the next page. Leave a page that is already drawn and lettered as it is. Never propose approving a page: the user approves. A page may have at most {} art runs in this run. When every page is done, end with Step: done and say in two or three lines what you did.\n",
        run.max_art)
}

/// Which turns of a chat a run sends to the model, by index: the user's
/// newest words and the last `keep` step results with the answers around
/// them. `typed` says of each turn whether the user wrote it.
pub fn run_window(typed: &[bool], keep: usize) -> Vec<usize> {
    let Some(asked) = typed.iter().rposition(|&typed| typed) else { return (0..typed.len()).collect() };
    let after = typed.len() - asked - 1;
    // An answer and its step's result go together.
    let from = asked + 1 + after.saturating_sub(keep * 2) / 2 * 2;
    std::iter::once(asked).chain(from..typed.len()).collect()
}

/// Said when the server ends an answer early because the model ran out of
/// room: the half answer was taken for a whole one before.
pub const CUT_OFF: &str = "The answer was cut off before it ended: the model ran out of room. Start a new chat, ask for fewer pages at a time, or load the model with a larger context length in your model server.";

/// The memory assumed for a model whose server does not say: 8,192 tokens,
/// the size measured on the owner's server.
pub const USUAL_CONTEXT: u64 = 8192;

/// How many characters of chat fit with the instructions in a model that
/// holds `context` tokens: about three characters a token, a quarter of it
/// kept for the answer.
pub fn chat_room(context: u64, instructions: usize) -> usize {
    (usize::try_from(context).unwrap_or(usize::MAX / 4).saturating_mul(3) / 4 * 3).saturating_sub(instructions)
}

/// Which turns of a chat go to the model, by index: the newest user
/// message and all after it, then as many turns before it, newest first,
/// as fit in `room` characters, starting on a user message (some chat
/// templates refuse a chat that starts with an answer). `sizes` holds each
/// turn's length, `asks` whether it goes as a user message. Before, every
/// turn went, and a long chat came back as the server's refusal.
pub fn chat_window(sizes: &[usize], asks: &[bool], room: usize) -> Vec<usize> {
    let Some(asked) = asks.iter().rposition(|&asks| asks) else { return (0..sizes.len()).collect() };
    let mut used: usize = sizes[asked..].iter().sum();
    let mut from = asked;
    while from > 0 && used + sizes[from - 1] <= room {
        from -= 1;
        used += sizes[from];
    }
    while !asks[from] {
        from += 1;
    }
    (from..sizes.len()).collect()
}

/// What the model is told when the start of the chat was left out.
pub fn left_out_note(turns: usize) -> String {
    format!("\n\nThe first {turns} messages of this chat are left out to fit your memory. Work from the newest messages and the comic as described here.")
}

/// What the model is told after a step: what happened.
pub fn step_result(step: &Step, outcome: &Result<String, String>) -> String {
    match outcome {
        Ok(done) => format!("Step done: {}. {done}\nPropose the next step.", step.title()),
        Err(why) => format!("Step failed: {}. {why}\nSay so to the user and propose what to do.", step.title()),
    }
}

/// What the model is told when its step line could not be read.
/// A model's answer as it is shown: Markdown marks (`**`, `__`, a lone
/// backtick, `#` headings) were shown as typed. Fenced blocks stay as
/// they are; the text sent back to the model is not changed.
pub fn plain_marks(text: &str) -> String {
    let mut fenced = false;
    text.lines().map(|line| {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            return line.to_string();
        }
        if fenced {
            return line.to_string();
        }
        // "## Plan" is a heading; "#3" is not.
        let line = match line.trim_start_matches('#').strip_prefix(' ') {
            Some(rest) if line.starts_with('#') => rest,
            _ => line,
        };
        line.replace("**", "").replace("__", "").replace('`', "")
    }).collect::<Vec<_>>().join("\n")
}

/// What the model is asked when a step's shots run well past the chosen
/// length: a guide alone did not hold it (61 and 69 words where 40 was
/// asked, live). None when every shot is within a quarter over.
pub fn too_long(step: &Step, most: usize) -> Option<String> {
    let shots: Vec<&str> = match step {
        Step::Revise { shot, .. } => vec![shot.as_str()],
        Step::Write { script, .. } => script.lines()
            .filter(|l| l.trim_start().to_ascii_lowercase().starts_with("panel"))
            .filter_map(|l| l.split_once(':').map(|(_, shot)| shot))
            .collect(),
        _ => Vec::new(),
    };
    let longest = shots.iter().map(|s| s.split_whitespace().count()).max()?;
    (longest > most + most / 4).then(|| format!(
        "Your {} {longest} words; the shot guide asks at most {most} a shot. Answer again with the same step, every shot at most {most} words: framing, who with pose and face, where. Leave out what the app sends itself (the look, the Scene, how people look and what they wear) and anything not seen in this one moment.",
        if shots.len() == 1 { "shot is" } else { "longest shot is" }))
}

pub fn step_refusal(problem: &str) -> String {
    format!("Prompt2Panel could not read your step line: {problem}. Answer again and end with one step line in one of the forms given.")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_chat_sends_its_newest_turns() {
        // 0 user, 1 reply, 2 user, 3 reply, 4 user (newest)
        let sizes = [400, 900, 300, 900, 100];
        let typed = [true, false, true, false, true];
        assert_eq!(super::chat_window(&sizes, &typed, 10_000), [0, 1, 2, 3, 4]);
        assert_eq!(super::chat_window(&sizes, &typed, 1_400), [2, 3, 4]);
        assert_eq!(super::chat_window(&sizes, &typed, 50), [4], "the newest words always go");
        assert_eq!(super::chat_window(&sizes, &typed, 1_100), [4], "never starts on an answer: 3 fits, 2 does not, so 3 is left out too");
        assert_eq!(super::chat_room(8192, 6_000), 8192 * 3 / 4 * 3 - 6_000);
        assert_eq!(super::chat_room(1000, 9_000), 0);
    }

    #[test]
    fn a_cut_off_answer_is_said_so() {
        assert_eq!(super::piece(r#"data: {"choices":[{"delta":{"content":"Pa"},"finish_reason":"length"}]}"#), Some(super::Piece::Problem(super::CUT_OFF.into())));
        assert_eq!(super::reply(&serde_json::json!({"choices":[{"message":{"content":"Page 1\nPanel 1: half"},"finish_reason":"length"}]})), Err(super::CUT_OFF.into()));
        assert_eq!(super::piece(r#"data: {"choices":[{"delta":{"content":"Done."},"finish_reason":"stop"}]}"#), Some(super::Piece::Text("Done.".into())));
    }

    fn person(fields: serde_json::Value) -> crate::characters::Character {
        crate::characters::Character { data: fields.as_object().unwrap().clone() }
    }

    #[test]
    fn the_model_is_told_little_of_a_character() {
        let mira = person(serde_json::json!({"name": "Mira", "gender": "female", "age": "30s", "body": "lean pilot",
            "hair": "black braid", "eyes": "green", "clothing": "grey flight suit, red harness; at home a robe", "genitals": "private words"}));
        let sheet = crate::comic::sheet(&mira);
        assert_eq!(sheet, "female, 30s, lean pilot. Usual outfit: grey flight suit, red harness");
        assert!(!sheet.contains("braid") && !sheet.contains("private"), "no hair, eyes or private details: {sheet}");
        assert_eq!(crate::comic::sheet(&person(serde_json::json!({"name": "Pip"}))), "No description written");
        assert_eq!(crate::comic::sheet(&person(serde_json::json!({"name": "Pip", "body": "a small fox", "imagePath2": "a.png", "imageName2": "Front", "imagePath4": "b.png"}))), "a small fox. Reference pictures: Front, Reference picture 3");
        assert_eq!(crate::comic::sheet(&person(serde_json::json!({"name": "Pip", "imagePath3": "a.png"}))), "No description written; drawn from their reference pictures");
        let choir = person(serde_json::json!({"name": "The Choir", "body": "none, a ridged translucent skull"}));
        assert_eq!(crate::comic::identity(&choir), "a ridged translucent skull", "a leading none says nothing");
    }

    #[test]
    fn a_character_is_changed_line_by_line() {
        let mira = person(serde_json::json!({"name": "Mira", "handle": "mira", "hair": "black braid", "eyes": "green"}));
        let (lines, form) = crate::characters::changed(&mira, "Hair: short and grey\nEyes: green\nName: Someone Else\nBody: a scar over the left eye");
        assert_eq!(lines, [("Body", String::new(), "a scar over the left eye".to_string()), ("Hair", "black braid".to_string(), "short and grey".to_string())]);
        assert_eq!(form[0], "Mira", "the name stays");
        let step = super::read_step("change @mira").unwrap();
        assert_eq!(step, super::Step::Change { who: "mira".into(), sheet: String::new() });
        assert!(super::read_step("change her").is_err());
        let answer = "Here.\n```text\nHair: short and grey\n```\nStep: change @mira";
        assert!(matches!(super::step_in(answer), Some(Ok(super::Step::Change { ref who, ref sheet })) if who == "mira" && sheet.contains("short and grey")), "{:?}", super::step_in(answer));
        assert!(matches!(super::step_in("Step: change @mira"), Some(Err(_))), "no lines, no change");
    }

    #[test]
    fn a_shot_that_repeats_a_sheet_is_flagged() {
        let mira = person(serde_json::json!({"name": "Mira", "handle": "mira", "clothing": "grey flight suit, red harness"}));
        let people = [mira];
        assert_eq!(super::sheet_repeats("Close-up of @mira in her grey flight suit, scared.", &people).len(), 1);
        assert!(super::sheet_repeats("Close-up of @mira, scared.", &people).is_empty());
        assert!(super::sheet_repeats("A grey flight suit hangs on a hook.", &people).is_empty(), "she is not in the shot");
    }

    #[test]
    fn marks_are_not_shown_as_typed() {
        assert_eq!(super::plain_marks("## Plan\nI will **revise** `panel 2`.\n```text\nPanel 1: **x**\n```"),
            "Plan\nI will revise panel 2.\n```text\nPanel 1: **x**\n```");
        assert_eq!(super::plain_marks("a_b and 3 * 4\n#3 is next"), "a_b and 3 * 4\n#3 is next");
    }

    #[test]
    fn a_long_shot_is_asked_for_again() {
        let revise = |words: usize| super::Step::Revise { page: 1, panel: 1, shot: "word ".repeat(words) };
        assert!(super::too_long(&revise(50), 40).is_none(), "a quarter over is let through");
        assert!(super::too_long(&revise(51), 40).unwrap().contains("51 words"));
        let write = super::Step::Write { page: 1, script: format!("Page 1\nPanel 1: {}\nDex: {}\nPanel 2: short", "w ".repeat(60), "talk ".repeat(90)) };
        assert!(super::too_long(&write, 40).unwrap().contains("longest shot is 60 words"), "lettering lines are not shots");
        assert!(super::too_long(&super::Step::Done, 40).is_none());
    }

    #[test]
    fn shots_are_written_to_one_guide() {
        let note = super::writing_note(super::SHOT_GUIDE, "", Some("Krea 2"));
        assert!(note.contains("one moment, frozen") && note.contains("Keep each shot to 15 to 40 words.") && note.contains("drawn by Krea 2"), "{note}");
        assert!(super::writing_note("Be brief.", "short", None).contains("Be brief.\n- Keep each shot to 8 to 25 words."));
        assert_eq!((super::panel_shape(900.0, 300.0), super::panel_shape(300.0, 900.0), super::panel_shape(500.0, 480.0)), ("wide", "tall", "square"));
        let long = "word ".repeat(45);
        assert_eq!(super::shot_warnings(&long, 40), ["45 words (the guide asks at most 40)"]);
        let bad = super::shot_warnings("Close-up of Mira. A sound comes up from below; her face slowly shifts, no eyes visible.", 40);
        assert_eq!(super::shot_warnings("Light flickering on the snow.", 40).len(), 1);
        assert_eq!(bad.len(), 3, "{bad:?}");
        assert!(super::shot_warnings("Wide shot: @mira climbs the ladder at night, lantern in her left hand.", 40).is_empty());
        let dir = std::env::temp_dir().join(format!("p2p-guide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(super::shot_guide(&dir), super::SHOT_GUIDE);
        super::save_shot_guide(&dir, "Short and plain.").unwrap();
        assert_eq!(super::shot_guide(&dir), "Short and plain.");
        super::save_shot_guide(&dir, super::SHOT_GUIDE).unwrap();
        assert_eq!(super::shot_guide(&dir), super::SHOT_GUIDE, "saving the built-in guide goes back to it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn named_people_are_found_by_name_or_at_name() {
        let people = [
            ("1".to_string(), "Rosa Quintero".to_string(), "rosa".to_string()),
            ("2".to_string(), "Ada Birch".to_string(), "ada".to_string()),
            ("3".to_string(), "Ada Ash".to_string(), "ada2".to_string()),
            ("4".to_string(), "Will".to_string(), "will".to_string()),
            ("5".to_string(), "The Choir".to_string(), "choir".to_string()),
        ];
        let named = |text: &str| super::named_people(text, &people);
        assert_eq!(named("Add Rosa to page 2"), ["1"]);
        assert_eq!(named("add rosa to page 2"), Vec::<String>::new(), "a lower-case part is a word, not a name");
        assert_eq!(named("Ada walks in"), Vec::<String>::new(), "two Adas: neither is meant for sure");
        assert_eq!(named("Ada Ash walks in, then @ada"), ["2", "3"]);
        assert_eq!(named("we will see"), Vec::<String>::new());
        assert_eq!(named("Will waves"), ["4"]);
        assert_eq!(named("The crowd sings"), Vec::<String>::new());
        assert_eq!(named("@ada2 sings, not @adam"), ["3"]);
    }

    #[test]
    fn a_run_to_the_end_stops_where_it_should() {
        use super::{Run, RunLettering, RunNext, Step};
        let mut run = Run::new(RunLettering::Hand, true, 2, 5);
        let draw = Step::Generate { page: 1 };
        // No step: it asked something. Done: finished.
        assert!(matches!(run.next(None, false), RunNext::Stop(why) if why.contains("no step")));
        assert_eq!(run.next(Some(&Step::Done), false), RunNext::Finished);
        // A step is run; a letter step follows the run's choice, not the model's.
        assert_eq!(run.next(Some(&draw), false), RunNext::Go(draw.clone()));
        assert_eq!(run.next(Some(&Step::Letter { page: 1, model: true }), false), RunNext::Go(Step::Letter { page: 1, model: false }));
        // Approving is the user's: the model is told, three times at most.
        let approve = Step::Approve { page: 1 };
        assert!(matches!(run.next(Some(&approve), false), RunNext::Tell(said) if said.contains("left to the user")));
        run.turned_down = 3;
        assert!(matches!(run.next(Some(&approve), false), RunNext::Stop(_)));
        run.turned_down = 0;
        // A write that would take lettering off a page is the user's call.
        let write = Step::Write { page: 2, script: "Page 2\nPanel 1: A door.".into() };
        assert_eq!(run.next(Some(&write), false), RunNext::Go(write.clone()));
        // An empty page goes in a run; one with work on it is the user's.
        let gone = Step::Delete { page: 0 };
        assert_eq!(run.next(Some(&gone), false), RunNext::Go(gone.clone()));
        assert!(matches!(run.next(Some(&gone), true), RunNext::Stop(why) if why.contains("yours to decide")));
        assert!(matches!(run.next(Some(&write), true), RunNext::Stop(why) if why.contains("lettering")));
        // Two art runs a page here; another page still has its own.
        assert_eq!(run.ran(&draw, &Ok("Drawn.".into())), None);
        assert_eq!(run.ran(&Step::Redraw { page: 1, panel: 2 }, &Ok("Drawn.".into())), None);
        assert!(matches!(run.next(Some(&draw), false), RunNext::Stop(why) if why.contains("page 1 has had 2 art runs")));
        assert_eq!(run.next(Some(&Step::Generate { page: 2 }), false), RunNext::Go(Step::Generate { page: 2 }));
        // A failed step ends the run, and says which. A failed art run made
        // no picture: the summary below counts no art on page 2.
        let failed = run.ran(&Step::Generate { page: 2 }, &Err("ComfyUI did not answer.".into())).unwrap();
        assert!(failed.contains("Generate page 2") && failed.contains("ComfyUI did not answer"), "{failed}");
        // Five steps in all.
        run.ran(&write, &Ok(String::new()));
        run.ran(&Step::Letter { page: 1, model: false }, &Ok(String::new()));
        assert!(matches!(run.next(Some(&Step::Generate { page: 2 }), false), RunNext::Stop(why) if why.contains("limit of 5 steps")));
        assert_eq!(run.summary(), "5 steps: 1 page written, 2 art runs on 1 page, 1 page lettered, 0 pages checked. No page was approved: that is left to you.");
        // No lettering chosen: a letter step is turned down.
        let none = Run::new(RunLettering::None, false, 3, 80);
        assert!(matches!(none.next(Some(&Step::Letter { page: 1, model: false }), false), RunNext::Tell(_)));
        assert!(matches!(none.next(Some(&Step::Check { page: 1 }), false), RunNext::Tell(_)));
        assert!(super::run_note(&none).contains("do not letter it") && super::run_note(&none).contains("do not check it"));
        assert!(super::run_note(&run).contains("Step: check page N"));
        // Characters: at most RUN_CHARACTERS a run; pictures only when chosen.
        let mut run = Run::new(RunLettering::Hand, false, 3, 80);
        let rusty = Step::Character { name: "Rusty".into(), sheet: "Body: a robot dog".into() };
        assert_eq!(run.next(Some(&rusty), false), RunNext::Go(rusty.clone()));
        assert!(matches!(run.next(Some(&Step::Picture { who: "rusty".into() }), false), RunNext::Tell(_)));
        for _ in 0..super::RUN_CHARACTERS {
            assert_eq!(run.ran(&rusty, &Ok(String::new())), None);
        }
        assert!(matches!(run.next(Some(&rusty), false), RunNext::Tell(why) if why.contains("describe them")));
        run.pictures = true;
        assert!(matches!(run.next(Some(&Step::Picture { who: "rusty".into() }), false), RunNext::Go(_)));
        run.ran(&Step::Picture { who: "rusty".into() }, &Ok(String::new()));
        assert!(run.summary().starts_with("7 steps: 6 characters made (1 reference picture drawn), 0 pages written"), "{}", run.summary());
        assert!(super::run_note(&run).contains("Step: picture @name"));
    }

    #[test]
    fn a_run_sends_the_request_and_the_newest_results() {
        // typed, then answer and result pairs, then the newest answer.
        let chat = [true, false, false, true, false, false, false, false, false, false, false];
        // The newest request (3) and the last two results with their answers, and the open answer.
        assert_eq!(super::run_window(&chat, 2), vec![3, 6, 7, 8, 9, 10]);
        assert_eq!(super::run_window(&chat, 6), vec![3, 4, 5, 6, 7, 8, 9, 10]);
        // Nothing typed (an old chat): everything goes.
        assert_eq!(super::run_window(&[false, false], 1), vec![0, 1]);
    }

    #[test]
    fn step_lines_are_read() {
        let step = |t: &str| super::step_in(t).unwrap();
        assert_eq!(step("I'll redraw it.\nStep: redraw page 2 panel 3"), Ok(super::Step::Redraw { page: 2, panel: 3 }));
        assert_eq!(step("**Step:** generate page 1"), Ok(super::Step::Generate { page: 1 }));
        assert_eq!(step("Step: revise page 2, panel 3: \"Close-up, mouth wide open: a scream\""),
            Ok(super::Step::Revise { page: 2, panel: 3, shot: "Close-up, mouth wide open: a scream".into() }));
        assert_eq!(step("Step: letter page 4 with model"), Ok(super::Step::Letter { page: 4, model: true }));
        assert_eq!(step("Step: letter page 4"), Ok(super::Step::Letter { page: 4, model: false }));
        assert_eq!(step("All done.\nStep: done"), Ok(super::Step::Done));
        // The last step line counts; thinking is not read.
        assert_eq!(step("<think>Step: approve page 9</think>Step: check page 1\nmore\nStep: check page 2"), Ok(super::Step::Check { page: 1 }));
        assert!(super::step_in("Nothing to do.").is_none());
        // A line whose fifth byte is inside a letter is not a step line.
        assert!(super::step_in("She whispered.\nこれはテストです").is_none());
        assert_eq!(step("これはテストです\nStep: check page 1"), Ok(super::Step::Check { page: 1 }));
        assert!(step("Step: redraw page 2").is_err());
        assert!(step("Step: revise page 2 panel 1").is_err());
        assert!(step("Step: paint page 2").is_err());
        assert!(step("Step: generate the page").is_err());
    }

    #[test]
    fn the_pages_a_request_names_are_read() {
        assert_eq!(super::named_pages("On page 2 panel 3, redo the face"), vec![2]);
        assert_eq!(super::named_pages("Page two: shorter words"), vec![2]);
        assert_eq!(super::named_pages("make panel 3 darker"), Vec::<usize>::new());
        assert_eq!(super::named_pages("the front page is fine"), Vec::<usize>::new());
    }

    use super::*;

    #[test]
    fn settings_round_trip_and_default_off() {
        let dir = std::env::temp_dir().join(format!("p2p-assistant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&dir), Settings::default());
        assert!(!Settings::default().enabled);
        let s = Settings { enabled: true, address: "http://192.168.1.20:1234".into(), model: "qwen2.5:14b".into(), think: true, temperature: Some(0.7), servers: vec![Server { address: "http://127.0.0.1:1234".into(), model: "small".into(), name: "Desk".into() }], unload: true };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_takes_the_address_however_it_is_written() {
        for address in ["127.0.0.1:11434", "http://127.0.0.1:11434/", "http://127.0.0.1:11434/v1", "http://127.0.0.1:11434/v1/"] {
            assert_eq!(url(address, "/models"), "http://127.0.0.1:11434/v1/models", "{address}");
        }
    }

    #[test]
    fn instructions_carry_the_format_without_front_matter() {
        let text = comic_script_instructions();
        assert!(text.contains("Issue: <title>"));
        assert!(!text.contains("name: prompt2panel-comic-script"));
    }

    #[test]
    fn the_skills_own_example_is_what_the_importer_reads() {
        // The instructions and the parser must not drift apart.
        let script = script_in(&comic_script_instructions());
        assert!(crate::comic_script::parse(&script).is_ok(), "{script}");
    }

    #[test]
    fn reply_reads_the_text_and_drops_thinking() {
        let answer = json!({"choices": [{"message": {"content": "<think>pages…</think>\nHere:\n```text\nIssue: A\n```"}}]});
        assert_eq!(reply(&answer).unwrap(), "Here:\n```text\nIssue: A\n```");
        assert_eq!(reply(&json!({"error": {"message": "model 'x' not found"}})).unwrap_err(), "model 'x' not found");
        assert!(reply(&json!({"choices": [{"message": {"content": "<think>never closed"}}]})).is_err());
    }

    #[test]
    fn the_words_round_a_script_are_its_notes() {
        assert_eq!(notes_beside_script("Off: the hair.\n```text\nIssue: A\n```\nFixed the hair."), "Off: the hair.\n\nFixed the hair.");
        assert_eq!(notes_beside_script("```text\nIssue: A\n```"), "");
        assert_eq!(notes_beside_script("No script here."), "");
    }

    #[test]
    fn thinking_sent_without_its_opening_tag_is_dropped() {
        // The chat template opened it; only the end came in the answer.
        assert_eq!(without_thinking("Let me look at panel 1...\n</think>\nPanel 1 is fine."), "Panel 1 is fine.");
        assert_eq!(without_thinking("A <think>x</think> B"), "A  B");
    }

    #[test]
    fn notes_written_as_plain_prose_are_dropped() {
        // With thinking off, a model may still write its notes first, with
        // no tags: "The user wants…", "Wait, …", then the answer (2026-12-15).
        let answer = "The user wants to redraw page 2 panel 3 and then check it. But first I need to know the shot.\n\n\
            Wait, they said \"from its new shot\". I should take them at their word.\n\n\
            Let me check what is on the page.\n\n\
            Redrawing page 2 panel 3 from its current shot.\n\nStep: redraw page 2 panel 3";
        assert_eq!(without_thinking(answer), "Redrawing page 2 panel 3 from its current shot.\n\nStep: redraw page 2 panel 3");
        let script = "The user wants a one-page script.\n\n```text\nIssue: A\nPage 1\n```\n\nPanel 3 now screams.";
        assert_eq!(without_thinking(script), "```text\nIssue: A\nPage 1\n```\n\nPanel 3 now screams.");
        // A real answer is kept, even one that opens like a note.
        assert_eq!(without_thinking("Let me redraw panel 3 first.\n\nStep: redraw page 2 panel 3"), "Let me redraw panel 3 first.\n\nStep: redraw page 2 panel 3");
        assert_eq!(without_thinking("You asked for a scream.\n\nThe user wants it louder."), "You asked for a scream.\n\nThe user wants it louder.");
        // Notes alone are kept rather than showing nothing.
        assert_eq!(without_thinking("The user wants a scream."), "The user wants a scream.");
    }

    #[test]
    fn script_is_taken_from_its_fence() {
        assert_eq!(script_in("Sure.\n```text\nIssue: A\nPage 1\n```\nEnjoy."), "Issue: A\nPage 1");
        assert_eq!(script_in("```json\n{}\n```\n```\nIssue: B\n```"), "Issue: B");
        assert_eq!(script_in("Issue: C\nPage 1"), "Issue: C\nPage 1");
    }

    #[test]
    fn page_cast_note_keeps_only_notes() {
        assert_eq!(page_cast_note(&[("Page 1".into(), vec![("Daisy".into(), " ".into())])]), "");
        let note = page_cast_note(&[
            ("Page 1".into(), vec![("Daisy".into(), "".into())]),
            ("Page 3".into(), vec![("Daisy".into(), "winter coat, red scarf".into()), ("Cat".into(), "".into())]),
        ]);
        assert!(note.contains("- Page 3, Daisy: winter coat, red scarf\n"), "{note}");
        assert!(!note.contains("Page 1") && !note.contains("Cat"), "{note}");
    }

    #[test]
    fn step_instructions_show_a_pages_lettering_under_its_panels() {
        let page = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Lan at the console.\nLan [left]: Hello?\nSFX: KZZT\nPanel 2: The light.").unwrap().pages.remove(0);
        let state = super::PageState {
            name: page.name.clone(),
            shots: page.layout.reading_order().into_iter().map(|i| page.text(i).to_string()).collect(),
            letters: page.layout.reading_order().into_iter().map(|i| crate::comic_script::lettering_lines(&page, i)).collect(),
            renders: 0, lettered: false, words: 2, approved: false, panel_by_panel: false, wears: Vec::new(), shapes: Vec::new(),
        };
        let told = super::step_instructions("A", "", &[], &[state], Some(1), &[]);
        assert!(told.contains("  Panel 1: Lan at the console.\n    Lan [left]: Hello?\n    SFX: KZZT\n  Panel 2: The light.\n"), "{told}");
    }

    #[test]
    fn a_picture_is_described_in_the_builder_fields() {
        let told = super::picture_character_instructions(&["Ember".into()]);
        assert!(told.contains("Body:") && told.contains("Clothing:") && told.contains("do not use them: Ember"));
        assert!(!told.contains("Personality:"), "a picture does not show personality");
        // Made small: a 1600 × 800 picture comes back 448 wide.
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1600, 800).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let small = super::small_picture_of(&png.into_inner(), 448).unwrap();
        assert_eq!(image::load_from_memory(&small).unwrap().width(), 448);
        assert!(super::small_picture_of(b"not a picture", 448).is_none());
    }

    #[test]
    fn settings_reach_the_instructions() {
        let told = super::step_instructions("A", "", &[], &[], None, &[]);
        assert!(told.contains(super::CHECK_AFTER_DRAW), "the step rules lost the check sentence the setting turns off");
        assert!(!super::without_checks(&told).contains(super::CHECK_AFTER_DRAW));
        assert_eq!(super::settings_note(6, 25, " "), "");
        let note = super::settings_note(4, 15, "Never kill a character.");
        assert!(note.contains("at most 4 panels on a page; a balloon under 15 words") && note.ends_with("Never kill a character."), "{note}");
    }

    #[test]
    fn library_note_names_the_cast_and_the_look() {
        assert_eq!(library_note(&[], "  "), "");
        let note = library_note(&[("Lan".into(), "lan".into(), "male, 30s, short black hair".into()), ("Vexa".into(), "vexa".into(), String::new())], "Black ink, muted colours");
        assert!(note.contains("- Lan (@lan): male, 30s, short black hair\n- Vexa (@vexa)\n"), "{note}");
        assert!(note.contains("write each one by @ name") && note.contains("Wears @name:"));
        assert!(note.contains("take no places, subjects or colours from this look:\nBlack ink, muted colours"));
    }

    #[test]
    fn a_name_is_found_only_as_a_word() {
        assert!(named_in("Lan [left]: Are you hearing this?", "Lan"));
        assert!(named_in("Close on LAN!", "lan"));
        assert!(named_in("Wide shot of Mara Vey's desk", "Mara Vey"));
        assert!(!named_in("Landing on the plan", "Lan"));
        assert!(!named_in("anything", " "));
        // A script calls people by one part of their name.
        assert!(named_in("Rosa [left]: Don't touch it.", "Rosa Quintero"));
        assert!(named_in("Quintero steps through", "Rosa Quintero"));
        assert!(named_in("The Choir rises", "The Choir"));
        assert!(!named_in("The door opens", "The Choir"));
        assert!(!named_in("Captain's log", "Captain Rosa"));
    }

    #[test]
    fn a_page_written_as_a_script_reads_back_the_same() {
        let script = crate::comic_script::parse(crate::comic_script::EXAMPLE).unwrap();
        for page in &script.pages {
            let written = crate::comic_script::write_page(&script.title, &script.style, page, &[]);
            let back = crate::comic_script::parse(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
            let mut copy = page.clone();
            crate::comic_script::revise(&mut copy, &back.pages[0]).unwrap();
            assert_eq!(&copy, page, "{written}");
        }
    }

    #[test]
    fn a_revision_changes_words_and_keeps_the_placement() {
        use crate::comic::LetteringPoint;
        let mut page = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Lan at the console.\nLan [left]: Hello?\nSFX: KZZT").unwrap().pages.remove(0);
        let place = LetteringPoint { x: 0.25, y: 0.5 };
        page.edit_lettering(0, |rows| rows[0].position = Some(place));
        let revised = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Lan leans over the console, lit from below.\nLan: Is anyone there?\nCaption: No one was.").unwrap().pages.remove(0);
        let layout = page.layout.clone();
        crate::comic_script::revise(&mut page, &revised).unwrap();
        assert_eq!(page.layout, layout);
        assert_eq!(page.text(0), "Lan leans over the console, lit from below.");
        let rows = page.lettering(0);
        assert_eq!((rows[0].text.as_str(), rows[0].position, rows[0].tail), ("Is anyone there?", Some(place), crate::comic::TailSide::Left));
        // The second row changed kind: it comes in as written, unplaced.
        assert_eq!((rows[1].kind, rows[1].text.as_str(), rows[1].position), (crate::comic::LetteringKind::Caption, "No one was.", None));
    }

    #[test]
    fn a_revision_with_another_panel_count_lays_the_page_out_again() {
        let mut page = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: One.\nPanel 2: Two.\nPanel 3: Three.\nPanel 4: Four.").unwrap().pages.remove(0);
        let revised = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Uno.\nPanel 2: Dos.\nPanel 3: Tres.").unwrap().pages.remove(0);
        crate::comic_script::revise(&mut page, &revised).unwrap();
        assert_eq!(page.layout.panels.len(), 3);
        let order = page.layout.reading_order();
        let shots: Vec<&str> = order.iter().map(|&i| page.text(i)).collect();
        assert_eq!(shots, ["Uno.", "Dos.", "Tres."]);
    }

    #[test]
    fn a_layout_step_reads_its_panel_count() {
        assert_eq!(step_in("Step: layout page 1: 3 panels"), Some(Ok(super::Step::Layout { page: 1, panels: 3 })));
        assert!(step_in("Step: layout page 1").unwrap().is_err());
        // Two steps in one answer: the first is the step, and the rest is cut.
        let two = "I'll revise it.\n\nStep: revise page 2 panel 2: June laughs.\n\nNow I'll redraw.\n\nStep: redraw page 2 panel 2";
        assert_eq!(step_in(two), Some(Ok(super::Step::Revise { page: 2, panel: 2, shot: "June laughs.".into() })));
        assert_eq!(up_to_step(two), "I'll revise it.\n\nStep: revise page 2 panel 2: June laughs.");
        assert_eq!(up_to_step("No step here."), "No step here.");
        // A write step takes the page from the fenced block.
        let write = "Here is page 2.\n```text\nIssue: A\nPage 2\nPanel 1: The lamp.\nJune: Lit!\n```\nStep: write page 2";
        assert_eq!(step_in(write), Some(Ok(super::Step::Write { page: 2, script: "Issue: A\nPage 2\nPanel 1: The lamp.\nJune: Lit!".into() })));
        // Open may name the tab; every step says which tab it works in.
        use super::{Step, Tab};
        assert_eq!(step_in("Step: open page 2"), Some(Ok(Step::Open { page: 2, tab: None })));
        // A character: its name on the step line, its fields in the block.
        let made = "A robot dog runs through the story.\n```text\nName: Rusty\n@ name: rusty\nBody: a small copper robot dog\nEyes: glowing blue\n```\nStep: character Rusty";
        assert!(matches!(step_in(made), Some(Ok(Step::Character { ref name, ref sheet })) if name == "Rusty" && sheet.contains("copper")));
        assert!(step_in("Step: character Rusty").unwrap().is_err());
        assert!(step_in("```text\nBody: a dog\n```\nStep: character").unwrap().is_err());
        assert_eq!(step_in("Step: picture @rusty"), Some(Ok(Step::Picture { who: "rusty".into() })));
        assert_eq!(step_in("Step: picture of Rusty"), Some(Ok(Step::Picture { who: "rusty".into() })));
        assert_eq!(step_in("Step: open page 2 in lettering"), Some(Ok(Step::Open { page: 2, tab: Some(Tab::Lettering) })));
        assert_eq!(step_in("Step: open cover in Edit"), Some(Ok(Step::Open { page: 0, tab: Some(Tab::Edit) })));
        assert_eq!(Step::Letter { page: 1, model: true }.tab(), Some(Tab::Lettering));
        assert_eq!(Step::Generate { page: 1 }.tab(), Some(Tab::Page));
        assert_eq!(Step::Check { page: 1 }.tab(), None);
        assert_eq!(step_in("Step: wears page 2 @Mira: a yellow raincoat, rubber boots"), Some(Ok(Step::Wears { page: 2, who: "mira".into(), outfit: "a yellow raincoat, rubber boots".into() })));
        assert_eq!(step_in("Step: wears cover pip: nothing"), Some(Ok(Step::Wears { page: 0, who: "pip".into(), outfit: "nothing".into() })));
        assert!(matches!(step_in("Step: wears page 2: a coat"), Some(Err(_))));
        assert!(matches!(step_in("Step: wears page 2 @mira"), Some(Err(_))));
        // A cover's script says "Cover" where a page's says "Page N".
        assert_eq!(super::page_script("Issue: A\nCover\nPanel 1: The lamp.\nTitle: A"), "Issue: A\nPage 1\nPanel 1: The lamp.\nTitle: A");
        assert!(crate::comic_script::parse(&super::page_script("Issue: A\nCover:\nPanel 1: The lamp.\nTitle: A")).is_ok());
        assert!(step_in("Step: write page 2").unwrap().is_err());
        assert_eq!(step_in("Step: undo page 2"), Some(Ok(super::Step::Undo { page: 2 })));
        assert_eq!(step_in("Step: read right to left"), Some(Ok(super::Step::Reading { rtl: true })));
        assert_eq!(step_in("Step: read left to right"), Some(Ok(super::Step::Reading { rtl: false })));
        assert!(step_in("Step: read the page").unwrap().is_err());
        assert_eq!(step_in("Step: delete cover"), Some(Ok(super::Step::Delete { page: 0 })));
        assert_eq!(step_in("Step: delete page 3"), Some(Ok(super::Step::Delete { page: 3 })));
        assert_eq!(super::Step::Delete { page: 0 }.title(), "Delete the cover");
        // The cover has no page number: it is named.
        assert_eq!(step_in("Step: generate cover"), Some(Ok(super::Step::Generate { page: 0 })));
        assert_eq!(super::Step::Generate { page: 0 }.title(), "Generate the cover");
        let names = ["Cover", "Page 1", "Page 2"];
        assert_eq!((crate::comic::step_place(&names, 0), crate::comic::step_place(&names, 2), crate::comic::step_place(&["Page 1"], 0)), (Some(0), Some(2), None));
    }

    #[test]
    fn a_stream_is_read_line_by_line() {
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"content":"Issue: A"}}]}"#), Some(Piece::Text("Issue: A".into())));
        assert_eq!(piece("data: [DONE]"), Some(Piece::Done));
        assert_eq!(piece(r#"data: {"error":{"message":"context too long"}}"#), Some(Piece::Problem("context too long".into())));
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"role":"assistant","reasoning_content":"hm"}}]}"#), Some(Piece::Thinking("hm".into())));
        // Nothing to show: the role chunk, a comment, a blank, plain JSON.
        for line in [r#"data: {"choices":[{"delta":{"role":"assistant"}}]}"#, ": keep-alive", "", r#"{"choices":[]}"#] {
            assert_eq!(piece(line), None, "{line}");
        }
        assert_eq!(request("m", &[], true, None)["stream"], true);
        assert_eq!(request("m", &[], true, None).get("reasoning_effort"), None);
        assert_eq!(request("m", &[], false, None)["reasoning_effort"], "none");
        assert_eq!(request("m", &[], false, None).get("temperature"), None);
        assert_eq!(request("m", &[], false, Some(0.4))["temperature"], 0.4);
        // Words alone go as a string; with a picture, as parts.
        let seen = request("m", &[Message { role: "user", content: "Check it.".into(), image: Some("data:image/png;base64,AAAA".into()), refs: Vec::new() }, Message { role: "user", content: "x".into(), image: None, refs: Vec::new() }], false, None);
        assert_eq!(seen["messages"][0]["content"][0]["text"], "Check it.");
        assert_eq!(seen["messages"][0]["content"][1]["image_url"]["url"], "data:image/png;base64,AAAA");
        assert_eq!(seen["messages"][1]["content"], "x");
        // Reference pictures go first, each after its label, then the page.
        let refs = vec![("@mira's reference picture (Front):".to_string(), "data:image/png;base64,BBBB".to_string())];
        let seen = request("m", &[Message { role: "user", content: "Fix it.".into(), image: Some("data:image/png;base64,AAAA".into()), refs }], false, None);
        let parts = &seen["messages"][0]["content"];
        assert_eq!(parts[1]["text"], "@mira's reference picture (Front):");
        assert_eq!(parts[2]["image_url"]["url"], "data:image/png;base64,BBBB");
        assert_eq!(parts[3]["text"], "The page:");
        assert_eq!(parts[4]["image_url"]["url"], "data:image/png;base64,AAAA");
        assert_eq!(without_thinking("<think>still thinking"), "");
    }

    #[test]
    fn a_miscounted_layout_line_is_dropped_not_refused() {
        let script = "Issue: A\nPage 1\nLayout: 1 / 2\nPanel 1: One.\nPanel 2: Two.\nPage 2\nLayout: 2\nPanel 1: One.\nPanel 2: Two.";
        assert!(crate::comic_script::parse(script).is_err());
        let (fixed, dropped) = without_bad_layouts(script);
        assert_eq!(dropped, 1);
        assert_eq!(fixed, "Issue: A\nPage 1\nPanel 1: One.\nPanel 2: Two.\nPage 2\nLayout: 2\nPanel 1: One.\nPanel 2: Two.");
        assert!(crate::comic_script::parse(&fixed).is_ok());
        // A good script, and one refused for another reason, are left as they are.
        assert_eq!(without_bad_layouts("Issue: A\nPage 1\nPanel 1: One."), ("Issue: A\nPage 1\nPanel 1: One.".to_string(), 0));
        assert_eq!(without_bad_layouts("Page 1\nPanel 1: One.").1, 0);
        // A layout the importer cannot read at all goes the same way.
        let (fixed, dropped) = without_bad_layouts("Issue: A\nPage 1\nLayout: one wide, then two\nPanel 1: One.");
        assert_eq!((dropped, crate::comic_script::parse(&fixed).is_ok()), (1, true));
    }

    #[test]
    fn the_script_rules_are_the_users_file_when_there_is_one() {
        let dir = std::env::temp_dir().join(format!("p2p-assistant-tasks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        seed_tasks(&dir).unwrap();
        assert!(tasks_dir(&dir).join("README.txt").exists());
        assert_eq!(script_rules(&dir), comic_script_instructions());
        std::fs::write(tasks_dir(&dir).join("comic-script.md"), "My rules.\n").unwrap();
        assert_eq!(script_rules(&dir), "My rules.");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn servers_are_remembered_once_and_a_key_stays_off_plain_http() {
        let mut s = Settings { address: "127.0.0.1:1234/".into(), model: "a".into(), ..Default::default() };
        s.remember();
        s.model = "b".into();
        s.address = "http://127.0.0.1:1234".into();
        s.remember();
        assert_eq!(s.servers, [Server { address: "http://127.0.0.1:1234".into(), model: "b".into(), name: String::new() }]);
        assert_eq!(s.model_at("127.0.0.1:1234"), Some("b"));
        s.forget("127.0.0.1:1234");
        assert!(s.servers.is_empty());

        assert_eq!(temperature(" 0,7 "), Some(0.7));
        for bad in ["", "hot", "-1", "2.5"] {
            assert_eq!(temperature(bad), None, "{bad}");
        }

        // An @ after the host (a path or query) is no user name.
        assert!(key_allowed("https://api.example.com/v1?from=me@home"));
        assert!(!key_allowed("https://localhost@other.host"), "https does not excuse a hidden host");
        assert!(!key_allowed("https://user:pass@api.example.com/v1"));
        for ok in ["https://api.example.com/v1", "127.0.0.1:11434", "http://localhost:1234/v1", "http://[::1]:8080"] {
            assert!(key_allowed(ok), "{ok}");
        }
        for no in ["http://192.168.1.20:1234", "http://api.example.com", "example.com", "http://localhost.evil.com", "http://localhost:x@other.host", "http://127.0.0.1@other.host/v1", "http://localhost\\@other.host"] {
            assert!(!key_allowed(no), "{no}");
        }
    }

    #[test]
    fn a_loaded_model_is_found_for_unloading() {
        assert_eq!(server_root("127.0.0.1:1234/v1/"), "http://127.0.0.1:1234");
        assert_eq!(server_root("http://localhost:11434"), "http://localhost:11434");
        let listed = json!({"models": [
            {"key": "a", "loaded_instances": [{"id": "a"}, {"id": "a:2"}]},
            {"key": "b", "loaded_instances": []},
        ]});
        assert_eq!(loaded_instances(&listed, "a"), ["a", "a:2"]);
        assert!(loaded_instances(&listed, "b").is_empty());
        assert!(loaded_instances(&json!({"data": []}), "a").is_empty());
        let running = json!({"models": [{"name": "smollm2:135m", "model": "smollm2:135m"}, {"name": "qwen:latest"}]});
        assert!(ollama_has_loaded(&running, "smollm2:135m"));
        assert!(ollama_has_loaded(&running, "qwen"));
        assert!(!ollama_has_loaded(&running, "smollm2"));
        assert!(!ollama_has_loaded(&json!({"models": []}), "qwen"));
        assert!(render_check_instructions(" Page 1 ", true).contains("```\nPage 1\n```"));
        assert!(render_check_instructions("", true).contains("The page is lettered"));
        assert!(render_check_instructions("", false).contains("absence is not a problem"));
    }

    #[test]
    fn servers_list_the_known_ones_first_and_keep_their_names() {
        let mut s = Settings { address: "http://127.0.0.1:1234/v1".into(), ..Default::default() };
        s.add("Desk PC", "http://192.168.1.20:1234/v1");
        s.model = "qwen".into();
        s.remember();
        let names: Vec<(String, bool)> = s.server_list().into_iter().map(|(name, _, added)| (name, added)).collect();
        assert_eq!(names, [("LM Studio".to_string(), false), ("Ollama".to_string(), false), ("Desk PC".to_string(), true)], "LM Studio is remembered but shown once, as itself");
        s.add("Study", "192.168.1.20:1234");
        assert_eq!(s.servers.iter().filter(|x| x.name == "Study").count(), 1, "the same address is renamed, not added twice");
        let path = std::env::temp_dir().join(format!("p2p-servers-{}", std::process::id()));
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).servers, s.servers);
        let _ = std::fs::remove_dir_all(&path);

        s.address = "http://10.0.0.5:8080".into();
        assert_eq!(s.server_list().last().map(|x| x.1.clone()), Some("http://10.0.0.5:8080".into()), "the current address is shown even if not listed");
    }

    #[test]
    fn a_known_server_written_without_v1_is_listed_once() {
        // LM Studio is known as ...:1234/v1; the same server typed or
        // remembered without /v1 is that server, not a second one.
        let mut s = Settings { address: "http://127.0.0.1:1234".into(), model: "qwen".into(), ..Default::default() };
        s.remember();
        let names: Vec<String> = s.server_list().into_iter().map(|(name, _, _)| name).collect();
        assert_eq!(names, ["LM Studio", "Ollama"]);
    }

    #[test]
    fn models_carry_what_lm_studio_says_about_them() {
        let listed = json!({"data": [{"id": "qwen/qwen3-4b"}, {"id": "google/gemma-3-12b"}, {"id": "text-embedding-nomic"}, {"id": "mystery"}]});
        let native = json!({"models": [
            {"type": "llm", "key": "qwen/qwen3-4b", "max_context_length": 32768, "loaded_instances": [{"config": {"context_length": 8192}}], "capabilities": {"vision": false, "trained_for_tool_use": true}},
            {"type": "llm", "key": "google/gemma-3-12b", "max_context_length": 131072, "loaded_instances": [], "capabilities": {"vision": true, "trained_for_tool_use": false}},
            {"type": "embedding", "key": "text-embedding-nomic", "loaded_instances": []},
        ]});
        let got = model_details(&listed, &native);
        assert_eq!(got.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["qwen/qwen3-4b", "google/gemma-3-12b", "mystery"], "an embedding model cannot chat");
        assert_eq!(got[0], ModelInfo { id: "qwen/qwen3-4b".into(), tools: Some(true), vision: Some(false), context: Some(32768), loaded_context: Some(8192), loaded: Some(true) });
        assert_eq!((got[1].vision, got[1].loaded), (Some(true), Some(false)));
        assert_eq!(got[2], ModelInfo { id: "mystery".into(), ..Default::default() });

        let older = json!({"data": [
            {"id": "qwen/qwen3-4b", "type": "llm", "state": "not-loaded", "max_context_length": 32768, "capabilities": ["tool_use"]},
            {"id": "google/gemma-3-12b", "type": "vlm", "state": "loaded", "loaded_context_length": 4096},
        ]});
        let got = model_details(&listed, &older);
        assert_eq!((got[0].tools, got[0].loaded), (Some(true), Some(false)));
        assert_eq!((got[1].vision, got[1].loaded_context), (Some(true), Some(4096)));
        assert_eq!(model_details(&listed, &Value::Null).len(), 4, "another server gives names only");
        assert_eq!([tokens(32768), tokens(262144), tokens(1 << 20)], ["32k", "256k", "1M"]);
    }

    #[test]
    fn models_are_listed_by_id() {
        let answer = json!({"object": "list", "data": [{"id": "llama3.2"}, {"id": "qwen2.5:14b"}]});
        assert_eq!(models(&answer), ["llama3.2", "qwen2.5:14b"]);
        assert!(models(&json!({})).is_empty());
    }
}

#[cfg(test)]
mod long_comic_tests {
    use super::*;

    fn page(name: &str, words: usize) -> PageState {
        PageState { name: name.into(), shots: vec![format!("{name} shot {}", "word ".repeat(words)); 4], letters: vec![vec!["Caption: hello".into()]; 4],
            renders: 1, lettered: false, words: 4, approved: false, panel_by_panel: false, wears: Vec::new(), shapes: Vec::new() }
    }

    #[test]
    fn a_long_comic_is_listed_in_full_only_near_the_work() {
        let pages: Vec<PageState> = std::iter::once(page("Cover", 60)).chain((1..=60).map(|n| page(&format!("Page {n}"), 60))).collect();
        let told = step_instructions("Big", "", &[], &pages, Some(30), &[45]);
        assert!(told.len() < 3 * PAGES_IN_FULL, "{}", told.len());
        for n in [29, 30, 31, 45] {
            assert!(told.contains(&format!("Page {n} shot")), "page {n} in full");
        }
        assert!(!told.contains("Page 10 shot word word word word word word word word word word word"), "page 10 shortened");
        assert!(told.contains("listed in one line"));
        // A short comic is listed whole, as before.
        let told = step_instructions("Small", "", &[], &pages[..3], Some(1), &[]);
        assert!(told.contains("Page 2 shot") && !told.contains("listed in one line"));
    }

    #[test]
    fn a_full_memory_is_said_in_words() {
        let raw = r#"0: {"error":{"code":400,"message":"request (25627 tokens) exceeds the available context size (8192 tokens), try increasing it","type":"exceed_context_size_error","n_prompt_tokens":25627,"n_ctx":8192}}"#;
        let said = said_plainly(raw);
        assert!(said.starts_with("This is more than the model can hold"), "{said}");
        assert!(!said.contains('{'), "{said}");
        assert_eq!(said_plainly("Model is loading"), "Model is loading");
    }
}
