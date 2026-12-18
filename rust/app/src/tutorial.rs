//! The Comic tour and the page-wide keys set up beside it: Ctrl+Shift+T
//! (restart the tour), Escape (close what is on top), Tab kept inside an
//! open dialog, and the Comic view's own keys.

use crate::ui::Ui;
use dioxus::prelude::*;

/// One listener for the page, replaced (not added twice) when the UI is
/// rebuilt after an import: the two shortcuts, and the tour's keys while
/// it is open.
const KEYS: &str = r#"
// No text box shows WebView2's list of past entries: it covers the field
// under it (and its error text) and takes the first Escape.
if (!window.__pwNoAutofill) {
  window.__pwNoAutofill = true;
  document.addEventListener('focusin', e => {
    if (e.target.matches && e.target.matches('input, textarea')) e.target.setAttribute('autocomplete', 'off');
  }, true);
}
if (window.__pwKeys) document.removeEventListener('keydown', window.__pwKeys, true);
window.__pwKeys = e => {
  // An open menu owns the arrows, Home/End, Tab, Enter and Space.
  const menu = document.querySelector('.context-menu');
  if (menu && ['ArrowDown', 'ArrowUp', 'Home', 'End', 'Tab', 'Enter', ' '].includes(e.key)) {
    const items = [...menu.querySelectorAll('[role^=menuitem]:not(:disabled)')];
    const i = items.indexOf(document.activeElement);
    const n = items.length;
    if (!n) return;
    // Enter or Space outside the list belongs to what has the focus (the
    // button that opened it).
    if ((e.key === 'Enter' || e.key === ' ') && i < 0) return;
    e.preventDefault();
    e.stopPropagation();
    if ((e.key === 'Enter' || e.key === ' ') && i >= 0) { items[i].click(); return; }
    const down = e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey);
    const to = e.key === 'Home' ? 0 : e.key === 'End' ? n - 1 : down ? (i + 1) % n : (i - 1 + n) % n;
    items[to].focus();
    return;
  }
  if (e.ctrlKey && e.shiftKey && e.key === 'T') {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (document.getElementById('tutorialOverlay') && ['ArrowLeft', 'ArrowRight', 'Enter', 'Escape'].includes(e.key)) {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (e.key === 'Escape') {
    // Aiming a tail, words being typed on the page and the Comic view's two
    // <dialog>s take their own Escape.
    if (e.target.closest?.('.aiming-tail, .comic-letter-editor') || document.querySelector('dialog[open]')) return;
    // Where it was pressed decides what it may close: see close_top.
    const at = document.activeElement;
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(at?.tagName || '') || at?.isContentEditable;
    dioxus.send(at?.closest?.('.generate-panel') ? 'ClosePanel' : typing ? 'CloseTyping' : 'Close');
  } else if (e.key === 'Tab') {
    // Keep Tab inside the topmost open dialog.
    const ds = [...document.querySelectorAll('[role=dialog]')].filter(d => d.offsetParent || getComputedStyle(d).position === 'fixed');
    const d = ds[ds.length - 1];
    if (!d) return;
    const f = [...d.querySelectorAll('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])')]
      .filter(el => !el.disabled && el.offsetParent !== null);
    if (!f.length) return;
    const first = f[0], last = f[f.length - 1];
    if (!d.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
    else if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  } else if (!document.querySelector('.modal, .image-viewer-modal, #tutorialOverlay')) {
    // Workflow shortcuts, only on the main window (a dialog keeps its keys).
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || '');
    // The Comic view's own keys: each presses the button that does it, so a
    // disabled button means the key does nothing. The Generate and Assistant
    // panels keep their own Enter.
    if (document.querySelector('.comic-workspace') && !document.querySelector('dialog[open]') && !document.activeElement?.closest?.('.generate-panel')) {
      const writing = typing || document.activeElement?.isContentEditable;
      const plain = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && !writing;
      const turn = (by) => {
        const pages = [...document.querySelectorAll('button.comic-page-entry')];
        return pages[pages.findIndex(p => p.classList.contains('selected')) + by];
      };
      let hit;
      if (e.ctrlKey && e.shiftKey && e.key === 'Enter') {
        // Approve: Lettering's button, or the Page tab's Approve tile (not
        // when it is pressed already: a second press reopens the page).
        // When there is nothing to approve, say why.
        const seen = (el) => el && el.getClientRects().length;
        const tile = document.getElementById('comicTile-approve');
        const button = document.getElementById('comicApproveRender');
        if (seen(button) && !button.disabled) hit = button;
        else if (seen(tile) && !tile.disabled && tile.getAttribute('aria-pressed') !== 'true') hit = tile;
        else {
          e.preventDefault();
          dioxus.send(seen(tile) && tile.getAttribute('aria-pressed') === 'true' ? 'ApproveDone'
            : (seen(tile) || seen(button) || seen(document.querySelector('.comic-art-tile'))) ? 'ApproveNoRender' : 'ApproveElsewhere');
          return;
        }
      }
      else if (e.ctrlKey && e.key === 'Enter') hit = document.getElementById('comicGenerateBtn');
      else if (e.ctrlKey && e.shiftKey && (e.key === 'N' || e.key === 'n')) hit = document.getElementById('comicNewPageBtn');
      else if (e.ctrlKey && !e.shiftKey && (e.key === 'd' || e.key === 'D') && !writing) hit = document.getElementById('comicDuplicatePageBtn');
      else if (e.altKey && !writing && (e.key === 'PageUp' || e.key === 'PageDown')) hit = document.getElementById(e.key === 'PageUp' ? 'comicPageEarlier' : 'comicPageLater');
      else if (plain && (e.key === 'PageUp' || e.key === 'PageDown')) hit = turn(e.key === 'PageUp' ? -1 : 1);
      else if (plain && /^[lLrR]$/.test(e.key)) {
        // L and R: the Page tab, as its frames or as its art.
        e.preventDefault();
        const page = document.getElementById('comicPageViewBtn');
        if (page?.getAttribute('aria-pressed') === 'false') page.click();
        const which = /[lL]/.test(e.key) ? 'comicFramesBtn' : 'comicArtBtn';
        setTimeout(() => { const b = document.getElementById(which); if (b && !b.disabled) b.click(); }, 60);
        return;
      }
      else if (plain && (e.key === 'p' || e.key === 'P')) hit = document.getElementById('comicFinalProofBtn');
      else if (plain && e.key === 'Delete') {
        // On the art, the chosen panel's own art; on the frames, the panel.
        const art = document.getElementById('comicArtBtn')?.getAttribute('aria-pressed') === 'true';
        hit = (art && document.getElementById('comicPanelDeleteTry')) || document.getElementById('comicRemovePanelBtn');
      }
      if (hit && hit.getClientRects().length) {
        e.preventDefault();
        if (!hit.disabled) hit.click();
        return;
      }
    }
    let k = null;
    if (e.ctrlKey && !e.shiftKey && (e.key === 'z' || e.key === 'Z') && !typing) k = 'Undo';
    else if (e.ctrlKey && ((e.shiftKey && (e.key === 'z' || e.key === 'Z')) || (!e.shiftKey && (e.key === 'y' || e.key === 'Y'))) && !typing) k = 'Redo';
    if (k) { e.preventDefault(); dioxus.send(k); }
  }
};
document.addEventListener('keydown', window.__pwKeys, true);
// A dialog that opens takes focus, unless something inside it already has it.
if (window.__pwDialogs) window.__pwDialogs.disconnect();
window.__pwDialogs = new MutationObserver(() => {
  // A menu takes focus on its first item and gives it back when it closes.
  const m = document.querySelector('.context-menu');
  if (m && !m.__pwFocused) {
    m.__pwFocused = true;
    window.__pwMenuOpener = document.activeElement;
    m.querySelector('[role^=menuitem]')?.focus();
  } else if (!m && window.__pwMenuOpener) {
    const o = window.__pwMenuOpener;
    window.__pwMenuOpener = null;
    if (o.isConnected && (document.activeElement === document.body || !document.activeElement)) o.focus();
  }
  // A dialog (or the tour, or the color picker) that closes gives focus
  // back to what opened it, if that is still on the page.
  const stack = window.__pwDialogStack || (window.__pwDialogStack = []);
  while (stack.length && !stack[stack.length - 1].d.isConnected) {
    const { opener } = stack.pop();
    const lost = !document.activeElement || document.activeElement === document.body;
    if (opener && opener.isConnected && lost) opener.focus();
  }
  const ds = document.querySelectorAll('[role=dialog]');
  const d = ds[ds.length - 1];
  if (!d || d.__pwFocused) return;
  d.__pwFocused = true;
  const from = document.activeElement;
  stack.push({ d, opener: from && from !== document.body && !d.contains(from) ? from : null });
  if (d.contains(from)) return;
  // The first field, not the header's close X.
  const el = d.querySelector('[autofocus]')
    || [...d.querySelectorAll('input:not([type=hidden]), textarea, select')].find(x => !x.disabled && x.offsetParent !== null)
    || d.querySelector('button:not(.dialog-close):not([aria-label^=Close])')
    || d.querySelector('button');
  if (el) el.focus();
});
window.__pwDialogs.observe(document.body, { childList: true, subtree: true });
"#;

/// The Comic tour (the Comic view opens it the first time it is shown),
/// and the page's keys.
#[component]
pub fn Tutorial() -> Element {
    let mut ui = use_context::<Ui>();
    let step = ui.tour;
    use_hook(move || {
        spawn(async move {
            document::eval(TOUR_JS);
            let mut keys = document::eval(KEYS);
            while let Ok(key) = keys.recv::<String>().await {
                match key.as_str() {
                    "T" => start_comic(ui),
                    "ArrowLeft" => back(step),
                    "ArrowRight" | "Enter" => next(ui, step),
                    "Escape" => skip(step),
                    "Close" | "ClosePanel" | "CloseTyping" => close_top(ui, key.as_str()),
                    // The open page's undo; in the Edit tab, the selection,
                    // painting and masks there.
                    "Undo" if *ui.comic_view.peek() => { document::eval("const e = document.getElementById('comicEditLayer'); e?.editCommand ? e.editCommand('undo') : document.getElementById('comicUndoBtn')?.click()"); }
                    "ApproveDone" => ui.toast("info", "This page is approved. Approved on the Page tab reopens it."),
                    "ApproveNoRender" => ui.toast("info", "Nothing to approve yet: this page has no render. Generate page first."),
                    "ApproveElsewhere" => ui.toast("info", "Ctrl+Shift+Enter approves the open page on the Page and Lettering tabs."),
                    "Redo" if *ui.comic_view.peek() => { document::eval("const e = document.getElementById('comicEditLayer'); e?.editCommand ? e.editCommand('redo') : document.getElementById('comicRedoBtn')?.click()"); }
                    _ => {}
                }
            }
        });
    });
    // Point at what the step talks about: a ring around it (the dimming
    // is the ring's shadow) and the card beside it. Re-placed on resize.
    use_effect(move || {
        if let Some(i) = step() {
            let target = COMIC_TARGETS.get(i).copied().unwrap_or("");
            let tab = match i {
                // Each step shows the tab it talks about, Next or Previous.
                0 => "comicStartBtn",
                2 => "comicStyleLabBtn",
                3 => "comicCharactersBtn",
                4..=7 | 10 | 12 => "comicPageViewBtn",
                8 => "comicEditViewBtn",
                9 => "comicLetteringPreviewBtn",
                11 => "comicFinalProofBtn",
                _ => "",
            };
            document::eval(&format!(
                "const tab = document.getElementById({tab:?}); if (tab?.getAttribute('aria-pressed') === 'false') {{ tab.click(); setTimeout(() => window.__pwTourAt?.({target:?}), 150); }} window.__pwTourAt?.({target:?});"
            ));
        }
    });
    let Some(i) = step() else {
        return rsx! {};
    };
    let count = COMIC_STEPS.len();
    let (title, description) = COMIC_STEPS[i];
    let last = i + 1 == count;
    rsx! {
        div { id: "tutorialOverlay", class: "tutorial-overlay", style: "display: flex;",
            role: "dialog", aria_modal: "true", aria_labelledby: "tutorialTitle",
            // A stray click outside the card does not end the tour.
            div { class: "tutorial-backdrop" }
            div { id: "tutorialSpot", class: "tutorial-spot", aria_hidden: "true" }
            div { class: "tutorial-container",
                div { class: "tutorial-header",
                    h2 { id: "tutorialTitle", "{title}" }
                    button {
                        id: "tutorialSkipBtn",
                        class: "tutorial-skip-btn",
                        onclick: move |_| skip(step),
                        "Skip tour"
                    }
                }
                div { class: "tutorial-content",
                    div { id: "tutorialStep", class: "tutorial-step",
                        div { class: "tutorial-text",
                            p { id: "tutorialDescription", "{description}" }
                        }
                    }
                }
                div { class: "tutorial-footer",
                    div { class: "tutorial-progress",
                        span { id: "tutorialProgress", "Step {i + 1} of {count}" }
                    }
                    div { class: "tutorial-buttons",
                        button {
                            id: "tutorialPrevBtn",
                            class: "tutorial-btn secondary",
                            disabled: i == 0,
                            onclick: move |_| back(step),
                            "Previous"
                        }
                        button {
                            id: "tutorialNextBtn",
                            autofocus: true,
                            class: "tutorial-btn primary",
                            onclick: move |_| next(ui, step),
                            if last { "Finish" } else { "Next" }
                        }
                    }
                }
            }
        }
    }
}

fn back(mut step: Signal<Option<usize>>) {
    if let Some(i) = step() {
        step.set(Some(i.saturating_sub(1)));
    }
}

fn next(ui: Ui, mut step: Signal<Option<usize>>) {
    match step() {
        Some(i) if i + 1 < COMIC_STEPS.len() => step.set(Some(i + 1)),
        Some(_) => finish(ui, step),
        None => {}
    }
}

/// Skip or Escape: close without a "completed" toast.
fn skip(mut step: Signal<Option<usize>>) {
    step.set(None);
}

/// Finish on the last step: the tour ran to the end, so say so.
fn finish(mut ui: Ui, mut step: Signal<Option<usize>>) {
    if step().is_some() {
        step.set(None);
        ui.toast("success", "That is the tour. Start ▸ Take the tour shows it again.");
    }
}

/// Escape outside the tour closes the topmost thing open: a menu, an image
/// viewer, a dialog, then Character Builder (as its Cancel does).
///
/// Below those, where Escape was pressed decides (`from`): inside the
/// Generate or Assistant panel ("ClosePanel") it hides that panel first;
/// in a text box elsewhere ("CloseTyping") it hides no panel and leaves no
/// Comic view mode, since there it usually means "stop typing"; anywhere
/// else ("Close") it steps back out of the Comic view's mode, then hides
/// the panel.
fn close_top(mut ui: Ui, from: &str) {
    let typing = from == "CloseTyping";
    let comic = *ui.comic_view.peek();
    let comic_back = *ui.comic_escape.peek();
    if ui.menu.peek().is_some() {
        ui.menu.set(None);
    } else if ui.viewer.peek().is_some() {
        ui.viewer.set(None);
    } else if matches!(*ui.modal.peek(), crate::ui::Modal::Confirm { action: crate::ui::Pending::Reload, .. }) {
        // After a restore only Reload closes it (see ConfirmModal).
    } else if !matches!(*ui.modal.peek(), crate::ui::Modal::None) {
        ui.modal.set(crate::ui::Modal::None);
    } else if crate::characters::esc_closes(ui) {
        crate::characters::close(ui);
    } else if from == "ClosePanel" && close_panel(ui) {
    } else if comic && comic_back.is_some_and(|back| back.call(typing)) {
    } else if !typing {
        close_panel(ui);
    }
}

/// Hide the Generate panel, or else the Assistant panel. False when
/// neither is open.
fn close_panel(mut ui: Ui) -> bool {
    if ui.gen.peek().open {
        ui.gen.write().open = false;
    } else if ui.assistant.peek().open {
        ui.assistant.write().open = false;
    } else {
        return false;
    }
    true
}

/// Open the tour at step 1 and save that it has been shown: the first time
/// the Comic view is shown, from Start ▸ Take the tour, and on Restart tour.
/// Its steps start in the Page tab, so it opens it.
pub fn start_comic(mut ui: Ui) {
    let mut step = ui.tour;
    document::eval("document.getElementById('comicPageViewBtn')?.click();");
    step.set(Some(0));
    let data = ui.data.peek().clone();
    if let Err(e) = p2p_core::state::save_comic_tutorial_shown(&data) {
        ui.toast("warning", format!("Could not save that the Comic tour was shown, so it may open again: {e}"));
    }
}

/// The Comic view's tour: (title, description) and what each step points at.
const COMIC_STEPS: [(&str, &str); 13] = [
    ("Start here", "Start lists your comics. Make a new one, import a script, or open one. It also sets the page size and the book details, and holds the trash and this tour."),
    ("Pages", "The open comic's pages. These buttons add, copy, move and delete a page. A tick means approved."),
    ("1. Find the look", "Style Lab tries a ComfyUI workflow and a look on one test picture. When you like one, Use settings for comic makes every page draw that way."),
    ("2. Make the cast", "Characters describes each character once and gives them an @ name. Write @june in a panel's shot and that panel is sent June's description."),
    ("3. Lay out the panels", "Page shows the page. Click a panel to choose it; in Frames, drag its edges to resize it or add and split panels."),
    ("4. Say what is in each panel", "On the right: the page's layout, look, scene and cast, then the chosen panel's shot and its words. Prompt sent shows what went to ComfyUI."),
    ("5. Draw the art", "Generate page sends the page to ComfyUI. Panel by panel, in the same card, draws each panel on its own instead."),
    ("Every picture is kept", "Each render of the page stays in this strip. Click one to look at it; Compare puts two side by side."),
    ("6. Fix a part (optional)", "Edit changes part of a picture: select it, say what it should become, and keep the answer you like."),
    ("7. Letter it", "Lettering puts the balloons, captions and sound effects on the art. Move them, then Draw as placed, or Letter with model."),
    ("8. Approve", "Approve page marks the picture that goes in the book."),
    ("9. Export the book", "Final proof shows every page in order. Fill in the book details and export a CBZ, EPUB, PDF or a folder of pictures."),
    ("The Assistant", "Off until you turn it on. With a model running on your computer (LM Studio, Ollama), it writes scripts and works on the comic one step at a time, each on Go. The wiki's Your First Comic page makes a whole comic step by step."),
];
const COMIC_TARGETS: [&str; 13] = [
    "#comicStartBtn",
    ".comic-pages-head",
    "#comicStyleLabBtn",
    "#comicCharactersBtn",
    "#comicCanvas",
    ".comic-inspector",
    // Panel by panel has no Generate page button: its Generate panel instead.
    "#comicGenerateBtn, #comicGeneratePanelBtn",
    ".comic-renders",
    "#comicEditViewBtn",
    "#comicLetteringPreviewBtn",
    "#comicApproveRender",
    "#comicFinalProofBtn",
    "#assistantToggleBtn",
];

/// Places the tour beside its target: the ring over the target, the card
/// to its right if there is room, else left, below or above, kept inside
/// the window. No target (or not on screen): the card stays centred.
const TOUR_JS: &str = r#"
window.__pwTourAt = (sel) => {
  const place = () => {
    const spot = document.getElementById('tutorialSpot');
    const card = document.querySelector('#tutorialOverlay .tutorial-container');
    if (!spot || !card) return;
    const t = sel && document.querySelector(sel);
    // A target further down a scrolling column (the Comic inspector) is brought into view first.
    if (t) t.scrollIntoView({ block: 'nearest' });
    const r = t && t.getBoundingClientRect();
    if (!r || !r.width) { spot.hidden = true; card.style.cssText = ''; return; }
    const pad = 6, gap = 16, W = innerWidth, H = innerHeight;
    spot.hidden = false;
    Object.assign(spot.style, { left: r.left - pad + 'px', top: r.top - pad + 'px', width: r.width + pad * 2 + 'px', height: r.height + pad * 2 + 'px' });
    card.style.position = 'fixed';
    card.style.margin = '0';
    const c = card.getBoundingClientRect();
    let x, y;
    if (r.right + gap + c.width <= W) { x = r.right + gap; y = r.top; }
    else if (r.left - gap - c.width >= 0) { x = r.left - gap - c.width; y = r.top; }
    else if (r.bottom + gap + c.height <= H) { x = r.left; y = r.bottom + gap; }
    else { x = r.left; y = r.top - gap - c.height; }
    x = Math.max(12, Math.min(x, W - c.width - 12));
    y = Math.max(12, Math.min(y, H - c.height - 12));
    card.style.left = x + 'px';
    card.style.top = y + 'px';
  };
  window.__pwTourPlace = place;
  requestAnimationFrame(place);
};
if (!window.__pwTourResize) {
  window.__pwTourResize = true;
  addEventListener('resize', () => window.__pwTourPlace && window.__pwTourPlace());
}
"#;

/// (keys, what they do) for the Keyboard Shortcuts dialog.
pub const SHORTCUTS: [(&str, &[(&str, &str)]); 3] = [
    (
        "Anywhere",
        &[
            ("Escape", "Close the menu, dialog or panel on top; in Comic, leave Compare, Lettering, Start, Style Lab or Final proof"),
        ],
    ),
    (
        "Comic",
        &[
            ("Page Up or Page Down", "Go to the page before or after"),
            ("Alt+Page Up or Alt+Page Down", "Move the page earlier or later"),
            ("Ctrl+Shift+N", "New page"),
            ("Ctrl+D", "Duplicate the page"),
            ("M, O, G, A, W, B, D, E …", "In Edit, pick a tool; each tool's tip names its key"),
            ("L, R or P", "Show the layout, the render or the final proof"),
            ("Delete", "Remove the selected panel (Frames), or its own art (Art, panel by panel)"),
            ("Ctrl+Enter", "Generate the page"),
            ("Ctrl+Shift+Enter", "Approve the page"),
            ("Ctrl+Z, or Ctrl+Y / Ctrl+Shift+Z", "Undo or redo a change to the page"),
        ],
    ),
    (
        "Dialogs and app",
        &[
            ("Ctrl+Shift+T", "Restart the tour"),
        ],
    ),
];
