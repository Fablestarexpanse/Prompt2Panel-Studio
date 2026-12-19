//! The Settings dialog (app menu): the choices that are otherwise spread
//! over the Generate and Assistant panels and the app menu, in one place,
//! with the one that lives only here (the page format a new comic starts
//! on). The panels keep their own controls;
//! both write the same settings through the same functions.

use crate::generate::light;
use crate::icons::Icon;
use crate::ui::{Modal, Ui};
use dioxus::prelude::*;
use p2p_core::assistant::{tokens, ModelInfo};
use p2p_core::comic::FORMATS;
use p2p_core::state::{load_app_settings, save_app_settings};

/// "Running" / "Not answering" beside a light.
fn state(online: Option<bool>, off: bool) -> Element {
    let text = match online {
        _ if off => "Off",
        Some(true) => "Running",
        Some(false) => "Not answering",
        None => "Checking…",
    };
    rsx! {
        span { class: "settings-state",
            if !off { {light(online)} }
            " {text}"
        }
    }
}

/// A model's badges: what its server says it can do, and whether it is loaded.
fn badges(m: &ModelInfo) -> Element {
    let size = |n: u64| tokens(n);
    rsx! {
        span { class: "llm-badges",
            match m.tools {
                Some(true) => rsx! { span { class: "llm-badge ok", title: "Trained to call tools", "tools" } },
                Some(false) => rsx! { span { class: "llm-badge warn", title: "Not trained to call tools", "no tools" } },
                None => rsx! {},
            }
            if m.vision == Some(true) {
                span { class: "llm-badge", title: "Takes pictures: can check a render against its script", "sees pictures" }
            }
            if let Some(n) = m.loaded_context {
                span { class: "llm-badge ok", title: "In memory now, with room for {n} tokens", "loaded, {size(n)}" }
            } else if m.loaded == Some(true) {
                span { class: "llm-badge ok", title: "In memory now", "loaded" }
            } else if let Some(n) = m.context {
                span { class: "llm-badge", title: "Can hold a conversation of up to {n} tokens", "up to {size(n)}" }
            }
        }
    }
}

/// One server in the Assistant section: its state and, while it answers,
/// its models. Once a model is chosen the list is folded to that one, with
/// Change model… to see the rest; `open` holds the servers unfolded.
fn server_block(ui: Ui, a: &crate::assistant::Assistant, name: String, address: String, added: bool, mut open: Signal<Vec<String>>) -> Element {
    let at = p2p_core::comfy::base(&address);
    // With or without /v1 is the same server.
    let here = p2p_core::assistant::url(&a.settings.address, "") == p2p_core::assistant::url(&address, "");
    let folded = !a.settings.model.is_empty() && !open.read().contains(&at);
    let looked = a.looked.get(&at).cloned();
    let chosen_model = a.settings.model.clone();
    let shown = p2p_core::assistant::url(&address, "");
    let forget = address.clone();
    rsx! {
        div { class: "llm-server",
            div { class: "llm-server-head",
                strong { "{name}" }
                code { "{shown}" }
                match &looked {
                    None => rsx! { span { class: "llm-badge", "looking…" } },
                    Some(Ok(_)) => rsx! { span { class: "llm-badge ok", "running" } },
                    Some(Err(_)) => rsx! { span { class: "llm-badge", "not running" } },
                }
                if added {
                    button { class: "generate-btn llm-forget", title: "Take this server off the list", onclick: move |_| crate::assistant::forget_server(ui, &forget), "Remove" }
                }
            }
            match looked {
                None => rsx! {},
                Some(Err(e)) => rsx! {
                    p { class: "settings-note", title: "{e}", "Nothing is answering at this address. Start {name}'s server, then look again." }
                },
                Some(Ok(models)) if models.is_empty() => rsx! {
                    p { class: "settings-note", "Running, but it offers no model. Download or load one there, then look again." }
                },
                Some(Ok(models)) => {
                    let count = models.len();
                    let has_chosen = here && models.iter().any(|m| m.id == chosen_model);
                    let others = count - usize::from(has_chosen);
                    let more = if has_chosen { format!("{others} more on this server") }
                        else if others == 1 { "1 model on this server".to_string() }
                        else { format!("{others} models on this server") };
                    let shown_models: Vec<ModelInfo> = models.into_iter().filter(|m| !folded || (here && m.id == chosen_model)).collect();
                    rsx! {
                        div { class: "llm-models",
                            for m in shown_models {
                                div { class: if here && m.id == chosen_model { "llm-model chosen" } else { "llm-model" },
                                    if here && m.id == chosen_model {
                                        span { class: "llm-badge ok llm-use", "chosen" }
                                    } else {
                                        button {
                                            class: "generate-btn llm-use",
                                            onclick: {
                                                let (address, id, at) = (address.clone(), m.id.clone(), at.clone());
                                                move |_| {
                                                    crate::assistant::choose(ui, &address, &id);
                                                    open.write().retain(|o| *o != at);
                                                }
                                            },
                                            "Use"
                                        }
                                    }
                                    span { class: "llm-name", title: "{m.id}", "{m.id}" }
                                    {badges(&m)}
                                }
                            }
                        }
                        if folded && others > 0 {
                            div { class: "llm-more",
                                button { class: "generate-btn", aria_expanded: "false",
                                    onclick: { let at = at.clone(); move |_| open.write().push(at.clone()) },
                                    if has_chosen { "Change model…" } else { "Choose a model here…" }
                                }
                                span { class: "settings-hint", "{more}" }
                            }
                        } else if !folded && !a.settings.model.is_empty() && count > 1 {
                            div { class: "llm-more",
                                button { class: "generate-btn", aria_expanded: "true",
                                    onclick: { let at = at.clone(); move |_| open.write().retain(|o| *o != at) },
                                    "Show less"
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

/// The folder the app was started with (`<userData>`): where a moved
/// library is named.
pub static USER_DATA: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// Seconds a ComfyUI run may take before it is stopped; 0 is no limit.
pub static COMFY_LIMIT_SECS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Seconds the Assistant's server may send nothing before the answer is given up.
pub static ASSISTANT_SILENCE_SECS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(600);

/// Put Settings' text size, theme and time limits into effect.
pub fn apply(s: &p2p_core::state::AppSettings) {
    use std::sync::atomic::Ordering::Relaxed;
    COMFY_LIMIT_SECS.store(s.comfy_limit_minutes * 60, Relaxed);
    ASSISTANT_SILENCE_SECS.store(s.assistant_silence_minutes.max(1) * 60, Relaxed);
    let theme = if s.theme == "light" { "light" } else { "dark" };
    // The webview's own zoom, as Ctrl+plus in a browser: the window's
    // height stays the window's height (CSS zoom would scale it too).
    let _ = dioxus::desktop::window().webview.zoom(s.zoom());
    document::eval(&format!("document.documentElement.dataset.theme = '{theme}';"));
}

/// Copy the library to a folder picked by the user, then start again on it.
fn move_library(mut ui: Ui) {
    let Some(user_data) = USER_DATA.get().cloned() else { return };
    let Some(to) = rfd::FileDialog::new().set_title("Move the library to (an empty folder)").pick_folder() else { return };
    let from = ui.data.peek().clone();
    ui.toast("info", "Copying the library. This can take a while for a big one; the app restarts when it is done.");
    spawn(async move {
        let moved = tokio::task::spawn_blocking(move || p2p_core::paths::move_library(&user_data, &from, &to).map(|n| (n, to)))
            .await.unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
        match moved {
            Ok((n, to)) => {
                ui.toast("success", format!("{n} files copied to {}. Restarting on it; the old copy is left where it was.", to.display()));
                restart();
            }
            Err(e) => ui.toast("error", format!("The library was not moved: {e}")),
        }
    });
}

/// Set for the copy `restart` starts: it waits for the copy that started
/// it to end before it opens its window (`wait_for_restart`).
const RESTARTED: &str = "P2P_RESTARTED";

/// Start the app again with the same arguments, then quit this one.
/// The new copy's input is a pipe only this copy holds, so the new one
/// sees the pipe end the moment this one is gone.
fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let new = std::process::Command::new(exe).args(std::env::args().skip(1))
            .env(RESTARTED, "1").stdin(std::process::Stdio::piped()).spawn();
        // `_new` is held until the exit: dropping it would close the pipe early.
        if let Ok(_new) = new {
            std::process::exit(0);
        }
    }
}

/// In a copy `restart` started: wait until the copy that started it has
/// ended, and a moment more for its WebView2 to let go. Opening the window
/// while the old copy was still closing failed about one time in four
/// ("The parameter is incorrect"), and the app did not come back. Gives up
/// waiting after ten seconds.
pub fn wait_for_restart() {
    if std::env::var_os(RESTARTED).is_none() { return }
    let (gone, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
        let _ = gone.send(());
    });
    let _ = wait.recv_timeout(std::time::Duration::from_secs(10));
    std::thread::sleep(std::time::Duration::from_millis(500));
}

/// The dialog's sections, in order: the list down its left side.
const SECTIONS: [&str; 7] = ["ComfyUI", "Appearance", "Comic", "Assistant", "Library", "Version", "Help"];

/// Marks the section in view in the list (`aria-current`) as the dialog
/// scrolls: the last section whose top has reached the top of the scroller,
/// or the last one of all at the very end. A section picked from the list
/// (`data-want`) keeps the mark while it is in view, since the last few
/// cannot reach the top; scrolling by hand lets go of it.
const SPY: &str = r#"(() => {
  const box = document.querySelector('.settings-scroll');
  if (!box || box.dataset.spy) return;
  box.dataset.spy = '1';
  const mark = () => {
    const secs = [...box.querySelectorAll(':scope > section')];
    const top = box.getBoundingClientRect().top;
    let now = secs[0];
    for (const s of secs) if (s.getBoundingClientRect().top - top <= 24) now = s;
    if (box.scrollTop + box.clientHeight >= box.scrollHeight - 2) now = secs[secs.length - 1];
    const want = document.getElementById(box.dataset.want || '');
    if (want) {
      const r = want.getBoundingClientRect(), b = box.getBoundingClientRect();
      if (r.top < b.bottom && r.bottom > b.top) now = want;
    }
    for (const b of document.querySelectorAll('.settings-nav-btn')) {
      if (b.dataset.section === now?.id) b.setAttribute('aria-current', 'true'); else b.removeAttribute('aria-current');
    }
  };
  box.addEventListener('scroll', mark, { passive: true });
  for (const by of ['wheel', 'pointerdown', 'keydown', 'touchmove']) box.addEventListener(by, () => { delete box.dataset.want; }, { passive: true });
  mark();
})()"#;

#[component]
pub fn SettingsModal() -> Element {
    let mut ui = use_context::<Ui>();
    let data = ui.data.read().clone();
    let mut app = use_signal(|| load_app_settings(&ui.data.peek()));
    let mut keep = move |change: &dyn Fn(&mut p2p_core::state::AppSettings)| {
        change(&mut app.write());
        apply(&app.peek());
        let saved = save_app_settings(&ui.data.peek(), &app.peek());
        if let Err(e) = saved {
            ui.toast("error", format!("The setting could not be saved: {e}"));
        }
    };
    // The shot guide being edited; saved with Save guide.
    let mut guide = use_signal(|| p2p_core::assistant::shot_guide(&ui.data.peek()));
    let mut own = use_signal(|| p2p_core::assistant::own_rules(&ui.data.peek()));
    let g = ui.gen.read().clone();
    let a = ui.assistant.read().clone();
    let on = a.settings.enabled;
    let (said, failed) = a.status();
    let folder = data.display().to_string();
    let moved = USER_DATA.get().is_some_and(|u| p2p_core::paths::moved_library(u).is_some());
    let format = app.read().page_format.clone();
    let mut close = move || ui.modal.set(Modal::None);
    // Each server is asked for its models when the dialog opens.
    use_hook(move || crate::assistant::look_at_servers(ui));
    let mut new_name = use_signal(String::new);
    let mut new_address = use_signal(String::new);
    // A key being typed; it leaves this field only for the credential store.
    let mut key_draft = use_signal(String::new);
    // Servers whose whole model list is shown (Change model…).
    let open_servers = use_signal(Vec::<String>::new);
    use_effect(move || { document::eval(SPY); });
    rsx! {
        div {
            id: "settingsModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "settingsTitle",
            style: "display: flex;",
            tabindex: "-1",
            onclick: move |_| close(),
            div { class: "modal-content settings-dialog", onclick: move |e| e.stop_propagation(),
                div { class: "dialog-header",
                    h3 { id: "settingsTitle", "Settings" }
                    button { class: "dialog-close", title: "Close (Esc)", aria_label: "Close Settings", onclick: move |_| close(),
                        Icon { name: "x" }
                    }
                }
                div { class: "settings-body",
                    // The sections by name: a click brings one to the top; SPY
                    // marks the one in view.
                    nav { class: "settings-nav", aria_label: "Settings sections",
                        for name in SECTIONS {
                            button { r#type: "button", class: "settings-nav-btn", "data-section": "settings{name}",
                                onclick: move |_| { document::eval(&format!("(() => {{ const box = document.querySelector('.settings-scroll'); box.dataset.want = 'settings{name}'; document.getElementById('settings{name}')?.scrollIntoView({{block: 'start'}}); box.dispatchEvent(new Event('scroll')); }})()")); },
                                "{name}"
                            }
                        }
                    }
                    div { class: "settings-scroll",
                        section { id: "settingsComfyUI", aria_labelledby: "settingsComfyUITitle",
                            h4 { id: "settingsComfyUITitle", "ComfyUI" }
                            label { class: "settings-row",
                                span { "Address" }
                                input {
                                    id: "settingsComfyAddress", r#type: "text", spellcheck: "false",
                                    value: "{g.settings.address}",
                                    placeholder: p2p_core::comfy::DEFAULT_ADDRESS,
                                    onchange: move |e| crate::generate::set_address(ui, &e.value()),
                                }
                                {state(g.online, false)}
                            }
                            label { class: "settings-row",
                                span { "Stop a run after" }
                                select { id: "settingsComfyLimit",
                                    onchange: move |e| if let Ok(m) = e.value().parse::<u64>() { keep(&|s| s.comfy_limit_minutes = m) },
                                    for (m, label) in [(0, "No limit"), (5, "5 minutes"), (10, "10 minutes"), (20, "20 minutes"), (30, "30 minutes"), (60, "1 hour")] {
                                        option { value: "{m}", selected: app.read().comfy_limit_minutes == m, "{label}" }
                                    }
                                }
                            }
                            p { class: "settings-note", "Each comic draws with its own Style Lab settings (Use settings for comic)." }
                        }
                        section { id: "settingsAppearance", aria_labelledby: "settingsAppearanceTitle",
                            h4 { id: "settingsAppearanceTitle", "Appearance" }
                            // A handful of choices each: buttons, one click.
                            div { class: "settings-row",
                                span { id: "settingsTextSizeLabel", "Text size" }
                                div { id: "settingsTextSize", class: "settings-seg", role: "group", aria_labelledby: "settingsTextSizeLabel",
                                    for (v, label) in [("small", "Small"), ("", "Normal"), ("large", "Large"), ("larger", "Larger")] {
                                        button { r#type: "button", aria_pressed: app.read().text_size == v,
                                            onclick: move |_| keep(&|s| s.text_size = v.to_string()), "{label}" }
                                    }
                                }
                            }
                            div { class: "settings-row",
                                span { id: "settingsThemeLabel", "Theme" }
                                div { id: "settingsTheme", class: "settings-seg", role: "group", aria_labelledby: "settingsThemeLabel",
                                    for (v, label) in [("", "Dark"), ("light", "Light")] {
                                        button { r#type: "button", aria_pressed: (app.read().theme == "light") == (v == "light"),
                                            onclick: move |_| keep(&|s| s.theme = v.to_string()), "{label}" }
                                    }
                                }
                            }
                        }
                        section { id: "settingsComic", aria_labelledby: "settingsComicTitle",
                            h4 { id: "settingsComicTitle", "Comic" }
                            label { class: "settings-row",
                                span { "A new comic starts on" }
                                select {
                                    id: "settingsPageFormat",
                                    onchange: move |e| keep(&|s| s.page_format = e.value()),
                                    for (i, (name, width, height)) in FORMATS.into_iter().enumerate() {
                                        option { value: "{name}", selected: name == format || (i == 0 && FORMATS.iter().all(|f| f.0 != format)),
                                            "{name} · {width} × {height}"
                                        }
                                    }
                                }
                            }
                            p { class: "settings-note", "A page added to a comic takes the format of the page before it. Any page can be changed in its Page tab." }
                        }
                        section { id: "settingsAssistant", aria_labelledby: "settingsAssistantTitle",
                            h4 { id: "settingsAssistantTitle", "Assistant" }
                            label { class: "settings-row",
                                span { "Use a language model" }
                                input {
                                    id: "settingsAssistantEnabled", r#type: "checkbox", checked: on,
                                    onchange: move |e| {
                                        crate::assistant::set_enabled(ui, e.checked());
                                        crate::assistant::look_at_servers(ui);
                                    },
                                }
                                if !on {
                                    span { class: "settings-hint", "Off: no language model is contacted." }
                                }
                            }
                            if on {
                                p { class: "settings-note", "The Assistant talks to a model server that is already running, such as LM Studio or Ollama. Prompt2Panel does not start one. Your words and the page or prompt you work on go only to the server you choose." }
                                for (name, address, added) in a.settings.server_list() {
                                    {server_block(ui, &a, name, address, added, open_servers)}
                                }
                                div { class: "settings-buttons",
                                    button { id: "settingsAssistantLook", class: "generate-btn", onclick: move |_| crate::assistant::look_at_servers(ui), "Look again" }
                                }
                                h5 { class: "settings-sub", "Add a server" }
                                div { class: "settings-row llm-add",
                                    input { id: "settingsServerName", r#type: "text", placeholder: "Name", value: "{new_name}", oninput: move |e| new_name.set(e.value()) }
                                    input {
                                        id: "settingsServerAddress", r#type: "text", spellcheck: "false", placeholder: "http://192.168.1.20:1234/v1",
                                        value: "{new_address}", oninput: move |e| new_address.set(e.value()),
                                    }
                                    button {
                                        id: "settingsServerAdd", class: "generate-btn",
                                        disabled: new_address.read().trim().is_empty(),
                                        onclick: move |_| {
                                            crate::assistant::add_server(ui, &new_name.peek(), &new_address.peek());
                                            new_name.set(String::new());
                                            new_address.set(String::new());
                                        },
                                        "Add"
                                    }
                                }
                                p { class: "settings-note", "Any server with an OpenAI-style API, on this computer or another one on your network." }
                                h5 { class: "settings-sub", "How the model answers" }
                                label { class: "settings-row",
                                    span { "Let the model think first" }
                                    input { id: "settingsAssistantThink", r#type: "checkbox", checked: a.settings.think, onchange: move |e| crate::assistant::set_think(ui, e.checked()) }
                                    span { class: "settings-hint", "For a reasoning model. Off asks it to answer at once, which is much faster." }
                                }
                                label { class: "settings-row",
                                    span { "Temperature" }
                                    input {
                                        id: "settingsAssistantTemperature", r#type: "text", inputmode: "decimal", placeholder: "Server's own (0 to 2)",
                                        value: a.settings.temperature.map(|t| t.to_string()).unwrap_or_default(),
                                        onchange: move |e| crate::assistant::set_temperature(ui, &e.value()),
                                    }
                                }
                                if !p2p_core::assistant::key_allowed(&a.settings.address) {
                                    p { class: "settings-note", "No API key is sent to the chosen server: a key goes only over https, or to this computer." }
                                } else if a.has_key {
                                    div { class: "settings-row",
                                        span { "API key" }
                                        span { class: "settings-value", "Saved for this server" }
                                        button { id: "settingsAssistantKeyRemove", class: "generate-btn", onclick: move |_| crate::assistant::remove_key(ui), "Remove key" }
                                    }
                                } else {
                                    label { class: "settings-row",
                                        span { "API key" }
                                        input { id: "settingsAssistantKey", r#type: "password", autocomplete: "off", placeholder: "Only if the server asks for one", value: "{key_draft}", oninput: move |e| key_draft.set(e.value()) }
                                        button {
                                            id: "settingsAssistantKeySave", class: "generate-btn",
                                            disabled: key_draft.read().trim().is_empty(),
                                            title: "Kept in this computer's credential store, not in Prompt2Panel's data folder, and sent to this server only",
                                            onclick: move |_| {
                                                let key = key_draft.peek().clone();
                                                if crate::assistant::save_key(ui, &key) {
                                                    key_draft.set(String::new());
                                                }
                                            },
                                            "Save key"
                                        }
                                    }
                                }
                                label { class: "settings-row",
                                    span { "Free the graphics card" }
                                    input {
                                        id: "settingsAssistantUnload", r#type: "checkbox", checked: a.settings.unload,
                                        onchange: move |e| crate::assistant::set_unload(ui, e.checked()),
                                    }
                                    span { class: "settings-hint", "Unload the model when it has finished writing and when Generate is pressed, so ComfyUI has the card (LM Studio and Ollama); the next message loads it again" }
                                    button { id: "settingsAssistantUnloadNow", class: "generate-btn", onclick: move |_| crate::assistant::unload_now(ui), "Unload now" }
                                }
                                h5 { class: "settings-sub", "Writing" }
                                label { class: "settings-row",
                                    span { "Shot length" }
                                    select { id: "settingsAssistantShotLength",
                                        title: "How many words the Assistant writes for a panel's shot; longer than this is flagged on its cards",
                                        onchange: move |e| { let v = e.value(); keep(&|s| s.assistant_shot_length = if v == "medium" { String::new() } else { v.clone() }) },
                                        for (value, label) in [("short", "Short: 8 to 25 words"), ("medium", "Medium: 15 to 40 words"), ("long", "Long: 30 to 70 words")] {
                                            option { value: "{value}", selected: if value == "medium" { !matches!(app.read().assistant_shot_length.as_str(), "short" | "long") } else { app.read().assistant_shot_length == value }, "{label}" }
                                        }
                                    }
                                }
                                details { id: "settingsShotGuide", class: "settings-row settings-guide",
                                    summary { "Shot guide" }
                                    span { class: "settings-hint", "How the Assistant writes a panel's shot, sent with every task that writes shots. The image model family that draws the comic is added after it." }
                                    textarea { id: "settingsShotGuideText", class: "settings-guide-text", rows: "10", spellcheck: "true", value: "{guide}",
                                        aria_label: "Shot guide", oninput: move |e| guide.set(e.value()) }
                                    div { class: "settings-guide-actions",
                                        button { id: "settingsShotGuideSave", class: "generate-btn primary",
                                            onclick: move |_| match { let saved = p2p_core::assistant::save_shot_guide(&ui.data.peek(), &guide.peek()); saved } {
                                                Ok(()) => ui.toast("success", "Shot guide saved"),
                                                Err(e) => ui.toast("error", format!("The shot guide could not be saved: {e}")),
                                            },
                                            "Save guide" }
                                        button { id: "settingsShotGuideReset", class: "generate-btn",
                                            title: "Go back to the built-in shot guide",
                                            onclick: move |_| match { let saved = p2p_core::assistant::save_shot_guide(&ui.data.peek(), ""); saved } {
                                                Ok(()) => { guide.set(p2p_core::assistant::SHOT_GUIDE.to_string()); ui.toast("success", "Shot guide reset") }
                                                Err(e) => ui.toast("error", format!("The shot guide could not be reset: {e}")),
                                            },
                                            "Reset" }
                                    }
                                }
                                label { class: "settings-row",
                                    span { "Panels a page" }
                                    select { id: "settingsAssistantMostPanels",
                                        title: "The most panels the Assistant writes on one page",
                                        onchange: move |e| if let Ok(n) = e.value().parse::<u64>() { keep(&|s| s.assistant_most_panels = n) },
                                        for n in [3u64, 4, 5, 6, 8, 9] {
                                            option { value: "{n}", selected: app.read().assistant_most_panels == n, if n == 6 { "At most 6 (usual)" } else { "At most {n}" } }
                                        }
                                    }
                                }
                                label { class: "settings-row",
                                    span { "Words a balloon" }
                                    select { id: "settingsAssistantBalloonWords",
                                        title: "The most words the Assistant writes in one balloon",
                                        onchange: move |e| if let Ok(n) = e.value().parse::<u64>() { keep(&|s| s.assistant_balloon_words = n) },
                                        for n in [10u64, 15, 25, 35] {
                                            option { value: "{n}", selected: app.read().assistant_balloon_words == n, if n == 25 { "Under 25 (usual)" } else { "Under {n}" } }
                                        }
                                    }
                                }
                                label { class: "settings-row",
                                    span { "Fix tries" }
                                    select { id: "settingsAssistantFixTries",
                                        title: "How often a script or step the app cannot use goes back to the model to be fixed before you are asked",
                                        onchange: move |e| if let Ok(n) = e.value().parse::<u64>() { keep(&|s| s.assistant_fix_tries = n) },
                                        for (n, label) in [(0u64, "None: show the problem at once"), (1, "1 try"), (2, "2 tries (usual)"), (3, "3 tries")] {
                                            option { value: "{n}", selected: app.read().assistant_fix_tries == n, "{label}" }
                                        }
                                    }
                                }
                                label { class: "settings-row",
                                    span { "Check after every draw" }
                                    input { id: "settingsAssistantCheckAfterDraw", r#type: "checkbox",
                                        checked: app.read().assistant_check_after_draw,
                                        onchange: move |e| { let on = e.checked(); keep(&|s| s.assistant_check_after_draw = on) } }
                                    span { class: "settings-hint", "Step by step proposes a check of the page after every Generate or Redraw (needs a model that can see pictures). Off, it checks only when you ask." }
                                }
                                details { id: "settingsOwnRules", class: "settings-row settings-guide",
                                    summary { "Own rules" }
                                    span { class: "settings-hint", "Anything the Assistant should always keep to, sent last with every task: \u{201c}No one dies\u{201d}, \u{201c}Write British English\u{201d}. Where they differ from the built-in rules, yours win." }
                                    textarea { id: "settingsOwnRulesText", class: "settings-guide-text", rows: "5", spellcheck: "true", value: "{own}",
                                        aria_label: "Own rules", placeholder: "One rule a line", oninput: move |e| own.set(e.value()) }
                                    div { class: "settings-guide-actions",
                                        button { id: "settingsOwnRulesSave", class: "generate-btn primary",
                                            onclick: move |_| match { let saved = p2p_core::assistant::save_own_rules(&ui.data.peek(), &own.peek()); saved } {
                                                Ok(()) => ui.toast("success", "Own rules saved"),
                                                Err(e) => ui.toast("error", format!("Your rules could not be saved: {e}")),
                                            },
                                            "Save rules" }
                                        button { id: "settingsOwnRulesClear", class: "generate-btn",
                                            title: "Remove your own rules",
                                            onclick: move |_| match { let saved = p2p_core::assistant::save_own_rules(&ui.data.peek(), ""); saved } {
                                                Ok(()) => { own.set(String::new()); ui.toast("success", "Own rules removed") }
                                                Err(e) => ui.toast("error", format!("Your rules could not be removed: {e}")),
                                            },
                                            "Clear" }
                                    }
                                }
                                div { class: "settings-row",
                                    span { "Script rules" }
                                    button { id: "settingsAssistantTasks", class: "generate-btn", title: "A comic-script.md put in this folder replaces the built-in script rules", onclick: move |_| crate::assistant::open_tasks_folder(ui), "Open script rules folder" }
                                }
                                label { class: "settings-row",
                                    span { "Give up an answer after" }
                                    select { id: "settingsAssistantSilence",
                                        title: "How long the model server may send nothing before the answer is given up",
                                        onchange: move |e| if let Ok(m) = e.value().parse::<u64>() { keep(&|s| s.assistant_silence_minutes = m) },
                                        for (m, label) in [(2, "2 minutes of silence"), (5, "5 minutes of silence"), (10, "10 minutes of silence"), (20, "20 minutes of silence"), (30, "30 minutes of silence")] {
                                            option { value: "{m}", selected: app.read().assistant_silence_minutes == m, "{label}" }
                                        }
                                    }
                                }
                                if !said.is_empty() {
                                    p { class: if failed { "settings-note failed" } else { "settings-note" }, role: "status", "{said}" }
                                }
                            }
                        }
                        section { id: "settingsLibrary", aria_labelledby: "settingsLibraryTitle",
                            h4 { id: "settingsLibraryTitle", "Library" }
                            div { class: "settings-row",
                                span { "Data folder" }
                                input { id: "settingsDataFolder", r#type: "text", readonly: true, value: "{folder}", title: "{folder}" }
                                button {
                                    id: "settingsOpenFolder", class: "generate-btn",
                                    onclick: move |_| {
                                        let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                                        let opened = std::process::Command::new(program).arg(&*ui.data.peek()).spawn();
                                        if let Err(e) = opened {
                                            ui.toast("error", format!("The folder could not be opened: {e}"));
                                        }
                                    },
                                    "Open folder"
                                }
                            }
                            div { class: "settings-row",
                                span { "Move" }
                                div { class: "settings-buttons",
                                    button { id: "settingsMoveLibrary", class: "generate-btn",
                                        title: "Copy the whole library to an empty folder you pick, check the copy, and use it from then on. The old copy is left where it is.",
                                        onclick: move |_| move_library(ui), "Move data folder…" }
                                    if moved {
                                        button { id: "settingsDefaultLibrary", class: "generate-btn",
                                            title: "Use the library in the app's own folder again (as it was before the move); the moved copy stays",
                                            onclick: move |_| {
                                                let Some(user_data) = USER_DATA.get() else { return };
                                                match p2p_core::paths::use_default_library(user_data) {
                                                    Ok(()) => restart(),
                                                    Err(e) => ui.toast("error", format!("Could not go back to the default folder: {e}")),
                                                }
                                            },
                                            "Use the default folder" }
                                    }
                                }
                            }
                            div { class: "settings-row",
                                span { "Backup" }
                                div { class: "settings-buttons",
                                    button { id: "settingsBackUp", class: "generate-btn", onclick: move |_| { close(); crate::backup::export(ui); }, "Back up…" }
                                    button { id: "settingsRestore", class: "generate-btn", onclick: move |_| { close(); crate::backup::import(ui); }, "Restore…" }
                                    button { id: "settingsVerify", class: "generate-btn", onclick: move |_| { close(); crate::backup::verify(ui); }, "Verify…" }
                                }
                            }
                        }
                        section { id: "settingsVersion", aria_labelledby: "settingsVersionTitle",
                            h4 { id: "settingsVersionTitle", "Version" }
                            div { class: "settings-row",
                                span { "This version" }
                                span { class: "settings-value", {crate::ui::VERSION} }
                                button {
                                    id: "settingsReleases", class: "generate-btn",
                                    title: "Open the releases page in your browser",
                                    onclick: move |_| crate::ui::open_releases(ui),
                                    "Releases page"
                                }
                            }
                            p { class: "settings-note", "Prompt2Panel does not look for updates or install them. To update, close it and run update.bat in its folder. The releases page says what is new. Your library is kept." }
                        }
                        section { id: "settingsHelp", aria_labelledby: "settingsHelpTitle",
                            h4 { id: "settingsHelpTitle", "Help" }
                            div { class: "settings-buttons",
                                button { id: "settingsComicTour", class: "generate-btn", onclick: move |_| { close(); ui.workflow_view.set(false); ui.comic_view.set(true); crate::tutorial::start_comic(ui); }, "Comic tour" }
                                button { id: "settingsShortcuts", class: "generate-btn", onclick: move |_| ui.modal.set(Modal::Shortcuts), "Keyboard shortcuts" }
                            }
                        }
                    }
                }
                div { class: "modal-buttons",
                    button { id: "settingsDone", class: "character-builder-btn character-builder-btn-primary", onclick: move |_| close(), "Done" }
                }
            }
        }
    }
}
