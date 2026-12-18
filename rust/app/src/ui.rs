//! Shared UI state: one `Ui` of signals, provided at the root and read by
//! every component.

use dioxus::prelude::*;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub enum Modal {
    None,
    /// Settings (app menu): see settings.rs.
    Settings,
    /// The keyboard shortcuts list (app menu).
    Shortcuts,
    /// A confirmation.
    Confirm {
        title: String,
        message: String,
        /// The confirm button's text.
        confirm: String,
        action: Pending,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pending {
    DeleteComicPage(EventHandler<()>),
    /// Go ahead with something that deletes nothing: the button is not red.
    Run(EventHandler<()>),
    /// Delete the character with this id.
    DeleteCharacter(String),
    /// Remove one of the Character Builder's pictures.
    RemoveCharacterImage(u8),
    /// Pick a backup ZIP and import it (after "this replaces your data").
    ImportData,
    /// Rebuild the UI from the data folder after an import.
    Reload,
    /// A restore is running: no buttons, cannot be closed.
    Wait,
    /// A notice: one OK button, nothing to do.
    Nothing,
    /// Discard Character Builder's unsaved changes and start a new one.
    ClearCharacter,
}

/// The rail's app menu, open at (x, y).
#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub id: u64,
    pub kind: &'static str,
    pub message: String,
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub data: Signal<PathBuf>,
    /// Goes up whenever characters are saved, so what lists them reads
    /// them again.
    pub characters_rev: Signal<u64>,
    pub modal: Signal<Modal>,
    pub menu: Signal<Option<Menu>>,
    pub toasts: Signal<Vec<Toast>>,
    pub builder: Signal<crate::characters::Builder>,
    /// The open Comic view's answer to Escape: it closes its menu or steps
    /// back out of a view mode and says whether it did. Given `true` while a
    /// text box has the focus, when only the menu closes.
    pub comic_escape: Signal<Option<Callback<bool, bool>>>,
    /// A picture open in the full-size viewer.
    pub viewer: Signal<Option<crate::images::Viewer>>,
    /// The Generate panel: ComfyUI settings, workflow, run and results.
    pub gen: Signal<crate::generate::Gen>,
    /// The Assistant panel: the model connection and the conversation.
    pub assistant: Signal<crate::assistant::Assistant>,
    /// A comic the Comic view is asked to switch to (one just imported).
    pub open_comic: Signal<Option<String>>,
    /// A revision the Assistant wrote, for the Comic view to put on its open
    /// page: that page's id, the revised page, and the chat turn it is from.
    pub page_revision: Signal<Option<(String, p2p_core::comic::Page, usize)>>,
    /// A step the Assistant's user pressed Go on, for the Comic view to run
    /// with its page store: (run number, step).
    pub agent_step: Signal<Option<(u64, p2p_core::assistant::Step)>>,
    /// What came of it: (run number, what was done or why it failed).
    pub agent_done: Signal<Option<(u64, Result<String, String>)>>,
    /// The Workflow view is showing (ComfyUI's editor in place of the comic).
    pub workflow_view: Signal<bool>,
    /// The Comic view is showing. Never set together with `workflow_view`.
    pub comic_view: Signal<bool>,
    pub comic_style_lab: Signal<bool>,
    /// The Comic view's Start tab is open; kept when another comic opens.
    pub comic_start: Signal<bool>,
    /// The Comic view's Characters tab (the Character Builder, in place).
    pub comic_characters: Signal<bool>,
    /// The tour's open step.
    pub tour: Signal<Option<usize>>,
    next_toast: Signal<u64>,
}

impl Ui {
    pub fn new(data: PathBuf) -> Self {
        Ui {
            data: Signal::new(data.clone()),
            characters_rev: Signal::new(0),
            modal: Signal::new(if test_open("settings") { Modal::Settings } else { Modal::None }),
            menu: Signal::new(None),
            toasts: Signal::new(Vec::new()),
            tour: Signal::new(None),
            builder: Signal::new(Default::default()),
            comic_escape: Signal::new(None),
            viewer: Signal::new(None),
            gen: Signal::new(crate::generate::Gen::load(&data)),
            assistant: Signal::new(crate::assistant::Assistant::load(&data)),
            open_comic: Signal::new(None),
            page_revision: Signal::new(None),
            agent_step: Signal::new(None),
            agent_done: Signal::new(None),
            workflow_view: Signal::new(false),
            comic_view: Signal::new(true),
            comic_style_lab: Signal::new(false),
            comic_start: Signal::new(true),
            comic_characters: Signal::new(false),
            next_toast: Signal::new(0),
        }
    }

    /// Characters changed on disk: what lists them reads them again.
    pub fn reload(&mut self) {
        let next = *self.characters_rev.peek() + 1;
        self.characters_rev.set(next);
    }

    /// Notyf-style toast, top right. Errors stay until dismissed (they need
    /// reading), warnings 6 s, the rest 3 s. OS error text ("Access is
    /// denied. (os error 5)") becomes a plain sentence.
    pub fn toast(&mut self, kind: &'static str, message: impl Into<String>) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        self.toasts.write().push(Toast {
            id,
            kind,
            message: plain_error(message.into()),
        });
        let ms = match kind {
            "error" => return,
            "warning" => 6000,
            _ => 3000,
        };
        let mut toasts = self.toasts;
        // spawn_forever: a toast raised from a component that then unmounts
        // must still go away.
        dioxus::core::spawn_forever(async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            toasts.write().retain(|t| t.id != id);
        });
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.write().retain(|t| t.id != id);
    }
}

/// "Could not save the page: Access is denied. (os error 5)" becomes
/// "Could not save the page: Windows denied access. …": the part before the
/// first ": " says what failed, the OS text after it is replaced.
/// Whether `P2P_TEST_OPEN` names `what`. The variable starts the app on a
/// view that otherwise takes clicks to reach, so it can be looked at without
/// any: "settings" (the Settings dialog), "comic" (the Comic view),
/// "comic-open" (the Comic view with its Page tab's sections open). As
/// P2P_TEST_SHOTS.
pub fn test_open(what: &str) -> bool {
    std::env::var("P2P_TEST_OPEN").is_ok_and(|named| named == what)
}

/// This build's version, as Settings and the app menu show it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where new versions are published. Prompt2Panel has no updater: it never
/// asks this address anything and never downloads or runs an installer. The
/// page is opened in the user's browser, and the rest is theirs to do.
const RELEASES: &str = "https://github.com/Fablestarexpanse/Prompt2Panel-Studio/releases/latest";

pub fn open_releases(mut ui: Ui) {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(RELEASES).spawn() {
        ui.toast("error", format!("The releases page could not be opened: {e}. It is at {RELEASES}"));
    }
}

pub fn plain_error(message: String) -> String {
    // The web client's own words for a request that ran out of time
    // ("timeout: global", "timeout: connect", …).
    if let Some(at) = message.find(": timeout: ") {
        return format!("{}: it did not answer in time. Check that it is running and the address is right.", &message[..at]);
    }
    let Some(at) = message.find("(os error ") else {
        return message;
    };
    let code: u32 = message[at + 10..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let plain = match code {
        2 | 3 => "the file or folder could not be found.",
        5 => "Windows denied access. The file may be open in another program or read-only.",
        32 | 33 => "the file is in use by another program. Close it and try again.",
        39 | 112 => "the disk is full. Free some space and try again.",
        // Refused: almost always a program on this computer (ComfyUI, a
        // model server) that is not running, not the internet.
        10061 => "nothing is answering at that address. Check that the program is running and the address is right.",
        // No answer: most often ComfyUI or a model server on another
        // computer that is off or asleep.
        10060 | 10065 => "nothing answered at that address. Check that the computer and the program are on and the address is right.",
        10051 => "this computer has no way to that address. Check the network connection and the address.",
        11001 => "that address could not be found. Check that it is spelled right.",
        // Closed from the other side mid-answer: the model server or
        // ComfyUI stopped, crashed or was closed.
        10053 | 10054 => "the program at the other end closed the connection: it stopped, crashed or was closed. Start it again and try once more.",
        _ => return message,
    };
    match message.find(": ") {
        Some(i) if i < at => format!("{}: {plain}", &message[..i]),
        _ => {
            let mut p = plain.to_string();
            p[..1].make_ascii_uppercase();
            p
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain_error;

    #[test]
    fn os_errors_read_as_sentences() {
        assert_eq!(
            plain_error("Could not save the page: Access is denied. (os error 5)".into()),
            "Could not save the page: Windows denied access. The file may be open in another program or read-only."
        );
        assert_eq!(
            plain_error("Could not reach ComfyUI at http://127.0.0.1:8188: io: No connection could be made because the target machine actively refused it. (os error 10061)".into()),
            "Could not reach ComfyUI at http://127.0.0.1:8188: nothing is answering at that address. Check that the program is running and the address is right."
        );
        assert_eq!(
            plain_error("Could not reach a model server at http://192.168.1.20:1234: io: A connection attempt failed because the connected party did not properly respond (os error 10060)".into()),
            "Could not reach a model server at http://192.168.1.20:1234: nothing answered at that address. Check that the computer and the program are on and the address is right."
        );
        assert_eq!(
            plain_error("The answer from http://127.0.0.1:1234 broke off: An existing connection was forcibly closed by the remote host. (os error 10054)".into()),
            "The answer from http://127.0.0.1:1234 broke off: the program at the other end closed the connection: it stopped, crashed or was closed. Start it again and try once more."
        );
        assert_eq!(
            plain_error("Could not reach ComfyUI at http://192.168.1.20:8188: timeout: global".into()),
            "Could not reach ComfyUI at http://192.168.1.20:8188: it did not answer in time. Check that it is running and the address is right."
        );
        assert_eq!(plain_error("Page saved".into()), "Page saved");
        assert_eq!(plain_error("odd (os error 999)".into()), "odd (os error 999)");
    }
}

/// The system clipboard directly: the webview's clipboard API fails unless
/// its page has focus. A failure is shown; false then, so the caller does
/// not also say "copied".
pub(crate) fn write_clipboard(text: &str) -> bool {
    match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
        Ok(()) => true,
        Err(e) => {
            if let Some(mut ui) = try_consume_context::<Ui>() {
                ui.toast("error", format!("Could not copy to the clipboard: {e}"));
            }
            false
        }
    }
}
