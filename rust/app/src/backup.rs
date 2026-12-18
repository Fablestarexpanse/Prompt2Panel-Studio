//! Back up, Restore backup and Verify backup (the app menu).

use crate::ui::{Modal, Pending, Ui};
use dioxus::prelude::*;
use p2p_core::backup;
use std::path::PathBuf;

/// Which file dialog to show.
enum Dialog {
    Save { title: &'static str, name: String },
    Open { title: &'static str },
}

/// A ZIP file dialog's answer (None: cancelled). With `P2P_TEST_DIALOG_FILE`
/// set, the answer is that file's text instead (empty: cancelled), so the
/// parity scripts can get past a native dialog CDP cannot reach.
async fn ask(dialog: Dialog) -> Option<PathBuf> {
    if let Some(answer) = std::env::var_os("P2P_TEST_DIALOG_FILE") {
        let text = std::fs::read_to_string(answer).unwrap_or_default();
        return (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()));
    }
    let d = rfd::AsyncFileDialog::new().add_filter("ZIP Archive", &["zip"]);
    let file = match dialog {
        Dialog::Save { title, name } => d.set_title(title).set_file_name(name).save_file().await,
        Dialog::Open { title } => d.set_title(title).pick_file().await,
    };
    file.map(|f| f.path().to_path_buf())
}

/// A result shown in the app's own dialog, not the webview's alert().
fn notice(mut ui: Ui, title: &str, message: String) {
    ui.modal.set(Modal::Confirm {
        title: title.into(),
        message,
        confirm: "OK".into(),
        action: Pending::Nothing,
    });
}

/// Start the work in the app's own scope: Back up, Restore and Verify are
/// pressed in a menu or in Settings, which close at once and would drop a
/// task spawned in them before the file window opened.
fn lasting(ui: Ui, work: impl std::future::Future<Output = ()> + 'static) {
    dioxus::core::Runtime::current().spawn(ui.modal.origin_scope(), work);
}

/// Back up…: a cancelled save dialog says nothing.
pub fn export(mut ui: Ui) {
    ui.toast("info", "Preparing export…");
    lasting(ui, async move {
        let now = p2p_core::store::now_ms();
        let dialog = Dialog::Save {
            title: "Export Prompt2Panel Data",
            name: backup::file_name(now),
        };
        let Some(out) = ask(dialog).await else {
            return;
        };
        let data = ui.data.peek().clone();
        match backup::export(&data, &out, now, env!("CARGO_PKG_VERSION")) {
            Ok(()) => {
                let name = out.file_name().unwrap_or_default().to_string_lossy();
                ui.toast("success", format!("Data exported successfully to {name}"));
            }
            Err(e) => ui.toast("error", format!("Export failed: {e}")),
        }
    });
}

/// Restore backup…: confirm in the app's dialog; the import runs from there.
pub fn import(mut ui: Ui) {
    ui.modal.set(Modal::Confirm {
        title: "Import data".into(),
        message: "The backup's files are copied into your library: a file with the same name is replaced by the backup's copy, and anything the backup does not have stays. A safety copy of your library is made first.".into(),
        confirm: "Choose backup file".into(),
        action: Pending::ImportData,
    });
}

/// Pick the ZIP, back up and import, then offer to reload everything from
/// the data folder.
pub fn import_now(mut ui: Ui) {
    if held().is_some() {
        return;
    }
    lasting(ui, async move {
        let Some(zip) = ask(Dialog::Open {
            title: "Import Prompt2Panel Data",
        })
        .await
        else {
            return;
        };
        let data = ui.data.peek().clone();
        // The window stays open while the files are copied, but the library
        // in memory is the old one: from here every save into the data
        // folder is refused (a timer or a setting would write it over the
        // restored files), and a dialog that cannot be closed
        // stands in front until Reload.
        p2p_core::store::hold_writes(&data);
        hold(ui, Modal::Confirm {
            title: "Restoring".into(),
            message: "Restoring your backup. This can take a minute.".into(),
            confirm: String::new(),
            action: Pending::Wait,
        });
        // Off the window's thread: a big library took seconds to copy and
        // the window froze meanwhile.
        let folder = data.clone();
        let done = tokio::task::spawn_blocking(move || {
            let (r, wrote) = p2p_core::store::while_held(|| backup::import(&folder, &zip, p2p_core::store::now_ms()));
            // Each restore made a safety copy and none was ever removed.
            let pruned = match &r {
                Ok(_) => backup::prune_safety_copies(&folder, backup::SAFETY_COPIES).err(),
                Err(_) => None,
            };
            (r, wrote, pruned)
        })
        .await;
        let (r, wrote, pruned) = done.unwrap_or_else(|e| (Err(std::io::Error::other(e.to_string())), 1, None));
        if let Some(e) = pruned {
            ui.toast("warning", format!("Older safety copies of your library could not be removed: {e}"));
        }
        match r {
            Ok(r) => {
                let safety = r.backup.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let left_out = match r.skipped.len() {
                    0 => String::new(),
                    n => format!("\n\n{n} item{} in the backup were not restored, because they belong outside the library folders.", if n == 1 { "" } else { "s" }),
                };
                hold(ui, Modal::Confirm {
                    title: "Data imported".into(),
                    message: format!("Reload now to use the restored files. Your library as it was before is in the data folder, in {safety}.{left_out}"),
                    confirm: "Reload".into(),
                    action: Pending::Reload,
                });
            }
            // Nothing was restored: the library is as it was.
            Err(e) if wrote == 0 => {
                p2p_core::store::release_writes(&data);
                set_held(None);
                ui.modal.set(Modal::None);
                ui.toast("error", format!("Import failed: {e}"));
            }
            // Part of the backup was restored: the old library in memory
            // must not be saved over it.
            Err(e) => hold(ui, Modal::Confirm {
                title: "Import stopped".into(),
                message: format!("The import stopped part way: {e}\n\nSome files were restored. Reload now to see your library as it is. Your library as it was before is in the data folder, in the newest backup_before_import folder."),
                confirm: "Reload".into(),
                action: Pending::Reload,
            }),
        }
    });
}

// The dialog shown while a restore runs and until Reload. Other code
// setting `ui.modal` cannot take its place: `Dialogs` shows this one.
// (The window's thread only: a Modal is not Send.)
thread_local! {
    static HELD: std::cell::RefCell<Option<Modal>> = const { std::cell::RefCell::new(None) };
}

fn set_held(modal: Option<Modal>) {
    HELD.with(|h| *h.borrow_mut() = modal);
}

fn hold(mut ui: Ui, modal: Modal) {
    set_held(Some(modal.clone()));
    ui.modal.set(modal);
}

/// The restore's dialog, if one is held.
pub fn held() -> Option<Modal> {
    HELD.with(|h| h.borrow().clone())
}

/// Reload was pressed: the folder is read again, so saving is safe again.
pub fn release(ui: Ui) {
    set_held(None);
    p2p_core::store::release_writes(&ui.data.peek());
}

/// verifyBackupBtn.
pub fn verify(ui: Ui) {
    lasting(ui, async move {
        let Some(zip) = ask(Dialog::Open {
            title: "Select Backup ZIP File to Verify",
        })
        .await
        else {
            return;
        };
        let v = backup::verify(&zip);
        if v.valid() {
            let lines = [
                ("Comics", "comics"),
                ("Pages", "pages"),
                ("Characters", "characters"),
                ("Character pictures", "characterImages"),
                ("Saved styles", "styles"),
            ]
            .map(|(label, key)| format!("{label}: {}", v.count(key)))
            .join("\n");
            notice(ui, "Backup verified", format!("This backup is complete.\n\n{lines}"));
        } else {
            let warnings = if v.warnings.is_empty() {
                String::new()
            } else {
                format!("\n\nWarnings:\n{}", v.warnings.join("\n"))
            };
            notice(
                ui,
                "Backup has problems",
                format!("Issues:\n{}{warnings}", v.issues.join("\n")),
            );
        }
    });
}

