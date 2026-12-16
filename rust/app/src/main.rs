//! Prompt2Panel. Opens the user's data folder (copied once from
//! PromptWaffle's), seeds the starter characters on first run, and shows
//! the comic. See docs/ARCHITECTURE.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assistant;
mod backup;
mod characters;
mod style_library;
mod style_workflow;
mod comic;
mod comic_edit;
mod edit_models;
mod comic_lettering;
mod comic_production;
mod comic_proof;
mod dialogs;
mod generate;
mod icons;
mod images;
mod menus;
mod settings;
mod tutorial;
mod ui;

use base64::Engine;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use icons::Icon;
use pw_core::paths::{data_dir, seed_data_dir, user_data_dir};
use pw_core::store::Store;
use std::path::{Path, PathBuf};

const STYLE: &str = include_str!("../assets/style.css");
const NOTYF_CSS: &str = include_str!("../assets/notyf.min.css");
/// Inter 4.1 variable (SIL OFL 1.1, assets/Inter.LICENSE.txt), compiled in
/// so the UI font is Inter on every machine, not whatever is installed.
const INTER_WOFF2: &[u8] = include_bytes!("../assets/InterVariable.woff2");

/// The @font-face for the bundled Inter, as a data URL (the page has no
/// file server for assets).
fn inter_css() -> String {
    let b64 = |bytes: &[u8]| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    let mut css = format!(
        "@font-face {{ font-family: 'Inter'; font-style: normal; font-weight: 100 900; font-display: block; src: url(data:font/woff2;base64,{}) format('woff2'); }}",
        b64(INTER_WOFF2)
    );
    for (family, style, weight, bytes) in COMIC_FONTS {
        css.push_str(&format!(
            "@font-face {{ font-family: '{family}'; font-style: {style}; font-weight: {weight}; font-display: block; src: url(data:font/ttf;base64,{}) format('truetype'); }}",
            b64(bytes)
        ));
    }
    css
}

/// Lettering faces for comics (SIL OFL 1.1, assets/ComicNeue.LICENSE.txt and
/// assets/Bangers.LICENSE.txt), compiled in so a page letters the same on
/// every machine. Each is loaded by the page only when a piece uses it.
const COMIC_FONTS: &[(&str, &str, &str, &[u8])] = &[
    ("Comic Neue", "normal", "400", include_bytes!("../assets/ComicNeue-Regular.ttf")),
    ("Comic Neue", "normal", "700", include_bytes!("../assets/ComicNeue-Bold.ttf")),
    ("Comic Neue", "italic", "400", include_bytes!("../assets/ComicNeue-Italic.ttf")),
    ("Comic Neue", "italic", "700", include_bytes!("../assets/ComicNeue-BoldItalic.ttf")),
    ("Bangers", "normal", "400", include_bytes!("../assets/Bangers-Regular.ttf")),
];
const LOGO_SVG: &[u8] = include_bytes!("../assets/logo.svg");

/// The logo build.rs put in the exe (resource 1), for the title bar and the
/// taskbar. None where there is no such resource: the window keeps the
/// system's plain icon.
pub(crate) fn app_icon() -> Option<dioxus::desktop::tao::window::Icon> {
    #[cfg(windows)]
    {
        use dioxus::desktop::tao::platform::windows::IconExtWindows;
        dioxus::desktop::tao::window::Icon::from_resource(1, None).ok()
    }
    #[cfg(not(windows))]
    None
}

/// Read at startup and again after a backup import; `Main` turns it into
/// the `Ui` signals.
#[derive(Clone)]
pub struct AppData {
    pub data: PathBuf,
    /// What went wrong while setting up the library, shown once as notices.
    pub notices: Vec<String>,
}

/// Bumped to rebuild the whole UI from the data folder (Electron reloads
/// the window after a backup import).
#[derive(Clone, Copy)]
pub struct Restart(pub Signal<u32>);

#[component]
fn App() -> Element {
    let restart = use_context_provider(|| Restart(Signal::new(0)));
    let generation = *restart.0.read();
    // A one-item keyed list: a new key replaces Main (a key on a lone child
    // only updates it), so every Main hook starts over.
    // The page's own title (was Dioxus's "Dioxus app", which assistive tech
    // reads); the window title is set separately. document::Title leaves
    // the template's <title> in place here.
    use_hook(|| {
        document::eval("document.title = 'Prompt2Panel';");
    });
    rsx! {
        for g in [generation] {
            Main { key: "{g}", generation: g }
        }
    }
}

/// `--user-data-dir=<dir>` or `--user-data-dir <dir>`, as Electron takes it.
fn user_data_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(v) = arg.strip_prefix("--user-data-dir=") {
            return Some(v.into());
        }
        if arg == "--user-data-dir" {
            return args.next().map(Into::into);
        }
    }
    None
}

/// Bundled defaults: `resources/` beside the executable once packaged (M6),
/// else the repository root this was built from.
pub(crate) fn bundled_dir() -> PathBuf {
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("resources")));
    match packaged {
        Some(dir) if dir.join(pw_core::paths::CHARACTERS).is_dir() => dir,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(".."),
    }
}

/// The release build has no console: say why it cannot start, then quit.
fn refuse_to_start(why: &str) -> ! {
    eprintln!("[pw] {why}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Prompt2Panel cannot start")
        .set_description(why)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    std::process::exit(1);
}

fn main() {
    let user_data = user_data_dir(user_data_arg().as_deref()).unwrap_or_else(|e| {
        refuse_to_start(&format!(
            "Prompt2Panel could not find a folder to keep your library in ({e})."
        ))
    });
    let data = data_dir(&user_data);
    // First start: bring the comics over from PromptWaffle (a copy; its
    // folder is left as it is). Not with --user-data-dir (tests, copies).
    let mut copied = None;
    if user_data_arg().is_none() {
        if let Some(old) = pw_core::paths::promptwaffle_data_dir() {
            match pw_core::paths::copy_from_promptwaffle(&old, &data) {
                Ok(pw_core::paths::Copy::Done(parts)) => copied = Some((old, parts)),
                Ok(pw_core::paths::Copy::NotNeeded) => {}
                Ok(pw_core::paths::Copy::OldOpen) => refuse_to_start(
                    "PromptWaffle is open. Prompt2Panel copies your comics, characters and settings from it the first time it starts, and cannot while PromptWaffle may be saving.\n\nClose PromptWaffle, then start Prompt2Panel again.",
                ),
                Err(e) => refuse_to_start(&format!(
                    "Prompt2Panel could not copy your comics from PromptWaffle:\n{}\n\n{e}\n\nNothing in PromptWaffle's folder was changed. Start Prompt2Panel again to try once more.",
                    old.display()
                )),
            }
        }
    }
    if let Err(e) = std::fs::create_dir_all(&data) {
        refuse_to_start(&format!(
            "Prompt2Panel could not make its library folder:\n{}\n\n{e}\n\nCheck that the drive is there and that you may write to it.",
            data.display()
        ));
    }

    // One copy of the app per library: a second one would save over the
    // first one's pages.
    let _lock = match Store::new(data.clone()).lock() {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("Prompt2Panel is already open")
                .set_description("Prompt2Panel is already open on this library. Use the window that is open; this one will close. If you cannot see it, end Prompt2Panel in Task Manager and start it again.")
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            return;
        }
        // The lock could not be made (a read-only folder, say): start
        // anyway, as before.
        Err(e) => {
            eprintln!("[pw] could not lock {}: {e}", data.display());
            None
        }
    };
    let mut notices = Vec::new();
    if let Some((old, parts)) = copied {
        notices.push(format!(
            "Your comics, characters, styles and settings were copied from PromptWaffle ({}): {}. PromptWaffle's folder is left as it was; from now on the two are separate.",
            old.display(),
            parts.join(", ")
        ));
    }
    match seed_data_dir(&data, &bundled_dir()) {
        Ok(seeded) if !seeded.is_empty() => {
            eprintln!("[pw] seeded {seeded:?} into {}", data.display())
        }
        Ok(_) => {}
        Err(e) => notices.push(format!("The starter characters could not be copied into {}: {e}", data.display())),
    }
    eprintln!("[pw] data folder {}", data.display());
    let app = AppData { data, notices };

    let window = WindowBuilder::new()
        .with_title("Prompt2Panel")
        .with_window_icon(app_icon())
        .with_inner_size(LogicalSize::new(1400.0, 900.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_menu(None)
                // Off, or WebView2 never delivers HTML drag-and-drop events.
                .with_disable_drag_drop_handler(true)
                // The charset first: without it WebView2 reads style.css's
                // non-ASCII (the category arrow '▼') as Windows-1252.
                .with_custom_head(format!(
                    "<meta charset=\"UTF-8\" /><style>{inter}</style><style>{STYLE}</style><style>{NOTYF_CSS}</style>",
                    inter = inter_css()
                )),
        )
        .with_context(app)
        .launch(App);
}

#[component]
fn Main(generation: u32) -> Element {
    let first = use_context::<AppData>();
    // The first mount uses what main() read; later ones read the folder again.
    let notices = if generation == 0 { first.notices.clone() } else { Vec::new() };
    let mut ui = use_context_provider(|| ui::Ui::new(first.data.clone()));
    use_hook(move || {
        for notice in notices {
            ui.toast("error", notice);
        }
    });
    generate::use_status_lights(ui);
    let mut rail_menu: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);
    let logo = format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(LOGO_SVG)
    );
    let comic = *ui.comic_view.read();
    let workflow = *ui.workflow_view.read();
    rsx! {
        div { class: "app-layout", id: "mainApp", onclick: move |_| ui.menu.set(None),
            // The rail: the mark, Comic and Workflow, then the app menu and Settings.
            aside { class: "sidebar rail",
                img { class: "sidebar-rail-logo", src: "{logo}", alt: "Prompt2Panel", title: "Prompt2Panel {env!(\"CARGO_PKG_VERSION\")}" }
                crate::generate::ViewSwitch {}
                div { class: "sidebar-rail-gap" }
                button {
                    id: "appRailMenuBtn",
                    class: "sidebar-rail-btn",
                    title: "Settings, backup and help",
                    aria_label: "App menu: settings, backup and help",
                    onmounted: move |e| rail_menu.set(Some(e.data())),
                    onclick: move |e| {
                        e.stop_propagation();
                        spawn(async move {
                            let Some(b) = rail_menu.peek().clone() else { return };
                            let Ok(r) = b.get_client_rect().await else { return };
                            ui.menu.set(Some(ui::Menu { x: r.max_x() + 4.0, y: r.min_y() }));
                        });
                    },
                    Icon { name: "menu" }
                }
                button {
                    id: "settingsRailBtn",
                    class: "sidebar-rail-btn",
                    title: "Settings",
                    aria_label: "Settings",
                    onclick: move |_| ui.modal.set(ui::Modal::Settings),
                    Icon { name: "settings" }
                }
            }
            main {
                class: if workflow { "main-content in-workflow" } else if comic { "main-content in-comic" } else { "main-content" },
                div { class: "board-container",
                    div {
                        class: if workflow { "board-layout workflow-view" } else { "board-layout comic-view" },
                        crate::generate::WorkflowFrame {}
                        crate::comic::ComicView {}
                        crate::generate::GeneratePanel {}
                        crate::assistant::AssistantPanel {}
                    }
                }
            }
        }
        dialogs::Dialogs {}
        menus::Menus {}
        images::ImageViewer {}
        tutorial::Tutorial {}
        dialogs::Toasts {}
    }
}
