//! The rail's app menu.

use crate::icons::Icon;
use crate::ui::{Menu, Modal, Ui};
use dioxus::prelude::*;

/// Pull an open menu back inside the window. Menus open at the click point,
/// so one opened low or far right ran past the edge and its last items
/// could not be reached.
const CLAMP: &str = r#"
// Focus follows the pointer inside a menu, so arrow keys carry on from
// the item under the mouse, not from where the keyboard left off.
// Installed once.
if (!window.__pwMenuHover) {
  window.__pwMenuHover = true;
  document.addEventListener('pointerover', e => {
    const it = e.target.closest && e.target.closest('[role=menuitem], [role=menuitemradio], [role=menuitemcheckbox]');
    if (it && it !== document.activeElement && !it.matches('[aria-disabled=true]')) it.focus({ preventScroll: true });
  });
}
requestAnimationFrame(() => {
  const W = document.documentElement.clientWidth, H = document.documentElement.clientHeight;
  for (const m of document.querySelectorAll('.context-menu, .quick-action-menu')) {
    let r = m.getBoundingClientRect();
    if (r.right > W - 4) {
      // Near the edge the menu shrinks to the space left; measure it at
      // the left edge to get its real width before placing it.
      const x = m.style.left;
      m.style.left = '0px';
      const w = m.getBoundingClientRect().width;
      m.style.left = (r.left + w > W - 4) ? Math.max(4, W - w - 4) + 'px' : x;
      r = m.getBoundingClientRect();
    }
    if (r.bottom > H - 4) m.style.top = Math.max(4, H - r.height - 4) + 'px';
  }
});
"#;

#[component]
pub fn Menus() -> Element {
    let ui = use_context::<Ui>();
    let menu = ui.menu.read().clone();
    use_effect(move || {
        if ui.menu.read().is_some() {
            document::eval(CLAMP);
        }
    });
    rsx! {
        if let Some(menu) = menu {
            AppMenu { menu }
        }
    }
}

/// The rail's app menu: settings, the releases page, backup and help.
#[component]
fn AppMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "appMenu", aria_label: "App menu",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { id: "settingsBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); ui.modal.set(Modal::Settings); },
                Icon { name: "settings" }
                "Settings…"
            }
            div { class: "context-menu-separator", role: "separator" }
            // Prompt2Panel never looks for or installs a new version itself:
            // this opens the releases page in the browser.
            div { id: "releasesBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                title: "Open the releases page in your browser, to see what is new. To update, run update.bat. This is version {crate::ui::VERSION}.",
                onclick: move |_| {
                    ui.menu.set(None);
                    crate::ui::open_releases(ui);
                },
                Icon { name: "external-link" }
                "What's new"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { id: "exportDataBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Export all data to ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::export(ui); },
                Icon { name: "download" }
                "Back up…"
            }
            div { id: "importDataBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Import data from ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::import(ui); },
                Icon { name: "upload" }
                "Restore backup…"
            }
            div { id: "verifyBackupBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Verify backup ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::verify(ui); },
                Icon { name: "check-circle" }
                "Verify backup"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { id: "shortcutsBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); ui.modal.set(Modal::Shortcuts); },
                Icon { name: "keyboard" }
                "Keyboard shortcuts"
            }
            div { id: "restartTourBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); ui.workflow_view.set(false); ui.comic_view.set(true); crate::tutorial::start_comic(ui); },
                Icon { name: "help-circle" }
                "Restart tour"
            }
        }
    }
}
