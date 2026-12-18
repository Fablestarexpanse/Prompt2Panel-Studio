//! Modals and toasts, with the ids and classes of src/index.html so
//! style.css applies and scripted checks can drive both apps the same way.

use crate::icons::Icon;
use crate::ui::{Modal, Pending, Ui};
use dioxus::prelude::*;

#[component]
pub fn Dialogs() -> Element {
    let ui = use_context::<Ui>();
    let modal = ui.modal.read().clone();
    // A restore's dialog stays whatever else sets `ui.modal` meanwhile: the
    // old library must not be used or saved until Reload.
    let modal = crate::backup::held().unwrap_or(modal);
    match modal {
        Modal::None => rsx! {},
        Modal::Shortcuts => rsx! { ShortcutsModal {} },
        Modal::Settings => rsx! { crate::settings::SettingsModal {} },
        Modal::Confirm {
            title,
            message,
            confirm,
            action,
        } => rsx! { ConfirmModal { title, message, confirm, action } },
    }
}

async fn focus(e: MountedEvent) {
    let _ = e.set_focus(true).await;
}

/// Every dialog's title row: the title and a close X.
#[component]
fn DialogHeader(title: String, title_id: String) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div { class: "dialog-header",
            h3 { id: "{title_id}", "{title}" }
            button {
                r#type: "button",
                class: "dialog-close",
                title: "Close (Esc)",
                aria_label: "Close {title}",
                onclick: move |_| ui.modal.set(Modal::None),
                Icon { name: "x" }
            }
        }
    }
}

/// Call at the top of a component that opens a confirm carrying its own
/// action. If the component goes (the Comic tab changed under the dialog,
/// say when the Assistant's Go opens a step's tab), the confirm closes:
/// pressing it then ran a dropped handler and the app aborted.
pub fn use_confirm_owner() {
    let ui = use_context::<Ui>();
    use_drop(move || {
        let mut modal = ui.modal;
        let owned = matches!(&*modal.peek(), Modal::Confirm { action: Pending::Run(_) | Pending::DeleteComicPage(_), .. });
        if owned {
            modal.set(Modal::None);
        }
    });
}

#[component]
fn ConfirmModal(title: String, message: String, confirm: String, action: Pending) -> Element {
    let mut ui = use_context::<Ui>();
    let label = confirm;
    let notice = action == Pending::Nothing;
    // After a restore what is in memory is the old library: closing this
    // without reloading let the next save write it over the restored
    // files. Reload is the only way out (and while it runs, no way out).
    let must = matches!(action, Pending::Reload | Pending::Wait);
    let wait = action == Pending::Wait;
    let danger = matches!(action, Pending::DeleteComicPage(_) | Pending::DeleteCharacter(_) | Pending::RemoveCharacterImage(_) | Pending::ClearCharacter);
    let confirm = move |_| {
        ui.modal.set(Modal::None);
        match &action {
            Pending::DeleteComicPage(delete) => delete.call(()),
            Pending::Run(run) => run.call(()),
            Pending::DeleteCharacter(id) => crate::characters::delete(ui, id),
            Pending::RemoveCharacterImage(n) => crate::characters::remove_image(ui, *n),
            Pending::ImportData => crate::backup::import_now(ui),
            Pending::Reload => {
                crate::backup::release(ui);
                let mut generation = consume_context::<crate::Restart>().0;
                generation += 1;
            }
            Pending::Nothing | Pending::Wait => {}
            Pending::ClearCharacter => crate::characters::clear(ui),
        }
    };
    rsx! {
        div {
            id: "confirmationModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "confirmationTitle",
            style: "display: flex;",
            tabindex: "-1",
            // Backdrop click and Escape cancel, as in confirmationModal.js.
            onclick: move |_| if !must { ui.modal.set(Modal::None) },
            onkeydown: move |e| if e.key() == Key::Escape && !must { ui.modal.set(Modal::None) },
            div { class: "modal-content", onclick: move |e| e.stop_propagation(),
                if must {
                    div { class: "dialog-header", h3 { id: "confirmationTitle", "{title}" } }
                } else {
                    DialogHeader { title: "{title}", title_id: "confirmationTitle" }
                }
                if danger {
                    // A delete reads as one: red, with a warning sign.
                    div { class: "confirm-danger", role: "alert",
                        Icon { name: "alert-triangle" }
                        p { id: "confirmationMessage", style: "white-space: pre-line;", "{message}" }
                    }
                } else {
                    p { id: "confirmationMessage", style: "white-space: pre-line;", "{message}" }
                }
                div { class: "modal-buttons",
                    if !notice && !must { button {
                        id: "confirmationCancel",
                        class: "character-builder-btn character-builder-btn-secondary",
                        // A destructive confirm starts on Cancel, so Enter
                        // never deletes by accident.
                        autofocus: danger,
                        onmounted: move |e: MountedEvent| async move { if danger { focus(e).await } },
                        onclick: move |_| ui.modal.set(Modal::None),
                        "Cancel"
                    } }
                    if !wait { button { id: "confirmationConfirm",
                        autofocus: !danger || notice,
                        onmounted: move |e: MountedEvent| async move { if !danger || notice { focus(e).await } },
                        class: if danger { "character-builder-btn character-builder-btn-danger" } else { "character-builder-btn character-builder-btn-primary" },
                        onclick: confirm, "{label}" } }
                }
            }
        }
    }
}

/// Keyboard Shortcuts (app menu): the keys tutorial.rs listens for.
#[component]
fn ShortcutsModal() -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "shortcutsModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "shortcutsTitle",
            style: "display: flex;",
            tabindex: "-1",
            onclick: move |_| ui.modal.set(Modal::None),
            div { class: "modal-content", onclick: move |e| e.stop_propagation(),
                div { class: "dialog-header",
                    h3 { id: "shortcutsTitle", "Keyboard shortcuts" }
                    button {
                        class: "dialog-close",
                        title: "Close (Esc)",
                        aria_label: "Close Keyboard Shortcuts",
                        onclick: move |_| ui.modal.set(Modal::None),
                        Icon { name: "x" }
                    }
                }
                div { class: "shortcuts-scroll",
                for (group, keys_list) in crate::tutorial::SHORTCUTS {
                    h4 { class: "shortcuts-group", "{group}" }
                    dl { class: "shortcuts-list",
                        for (keys, what) in keys_list.iter().copied() {
                            dt {
                                for (n, k) in keys.split(" or ").enumerate() {
                                    if n > 0 { " or " }
                                    // A gesture, not keys: plain text.
                                    if k.starts_with("Select") { span { "{k}" } } else { kbd { "{k}" } }
                                }
                            }
                            dd { "{what}" }
                        }
                    }
                }
                }
                div { class: "modal-buttons",
                    button {
                        class: "character-builder-btn character-builder-btn-secondary",
                        onmounted: focus,
                        onclick: move |_| ui.modal.set(Modal::None),
                        "Close"
                    }
                }
            }
        }
    }
}

/// `showDeleteConfirmation(itemName, itemType)`.
pub fn delete_confirmation(item_name: &str, item_type: &str, action: Pending) -> Modal {
    // Sentence case, as every other title: "Delete folder".
    let title = format!("Delete {item_type}").trim_end().to_string();
    Modal::Confirm {
        title,
        message: format!(
            "Are you sure you want to delete \"{item_name}\"? This action cannot be undone."
        ),
        confirm: "Delete".into(),
        action,
    }
}

/// Toasts at the bottom centre, above the dock, so they never cover a
/// dialog's Close: Graphite with a border and icon in the kind's colour.
/// The container is always in the page as a polite live region, so a toast
/// added to it is read out; errors are alerts. #srAnnounce carries words
/// for screen readers only.
#[component]
pub fn Toasts() -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div { id: "srAnnounce", class: "sr-only", role: "status", aria_live: "polite" }
        div { class: "notyf",
            aria_live: "polite",
            for t in ui.toasts.read().iter().cloned() {
                div { key: "{t.id}", class: "notyf__toast notyf__toast--upper notyf__toast--{t.kind}",
                    role: if t.kind == "error" { "alert" },
                    style: "border-color: {toast_color(t.kind)};",
                    div { class: "notyf__wrapper",
                        if t.kind == "success" || t.kind == "error" {
                            div { class: "notyf__icon",
                                i { class: "notyf__icon--{t.kind}", style: "color: {toast_color(t.kind)};" }
                            }
                        }
                        div { class: "notyf__message", "{t.message}" }
                        button {
                            class: "toast-dismiss",
                            title: "Dismiss",
                            aria_label: "Dismiss notification",
                            onclick: move |_| ui.dismiss_toast(t.id),
                            crate::icons::Icon { name: "x" }
                        }
                    }
                }
            }
        }
    }
}

fn toast_color(kind: &str) -> &'static str {
    match kind {
        // DESIGN.md semantic tokens.
        "success" => "#10b981",
        "error" => "#ef4444",
        "warning" => "#f59e0b",
        _ => "#3b82f6",
    }
}
