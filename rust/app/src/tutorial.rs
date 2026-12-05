//! The first-run tour (src/tutorial.js, #tutorialOverlay in index.html) and
//! the page-wide shortcuts set up beside it: Ctrl+Shift+T (restart the tour),
//! Ctrl+Shift+U (check for updates), Escape (close what is on top), Tab
//! kept inside an open dialog, and on the main window Ctrl+Shift+C (copy the
//! prompt), Ctrl+Z (undo a card removal), Ctrl+F or / (search) and Ctrl+N
//! (new snippet).

use crate::ui::Ui;
use dioxus::prelude::*;
use std::sync::LazyLock;

/// (title, description, image) for each step, as TUTORIAL_STEPS has them.
static STEPS: LazyLock<Vec<(String, String, String)>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/tutorial-steps.json"))
        .expect("bundled tutorial-steps.json")
});

/// One listener for the page, replaced (not added twice) when the UI is
/// rebuilt after an import: the two shortcuts, and the tour's keys while
/// it is open.
const KEYS: &str = r#"
if (window.__pwKeys) document.removeEventListener('keydown', window.__pwKeys, true);
window.__pwKeys = e => {
  // An open menu owns the arrows, Home/End, Tab, Enter and Space.
  const menu = document.querySelector('.context-menu');
  if (menu && ['ArrowDown', 'ArrowUp', 'Home', 'End', 'Tab', 'Enter', ' '].includes(e.key)) {
    const items = [...menu.querySelectorAll('[role^=menuitem]')];
    const i = items.indexOf(document.activeElement);
    const n = items.length;
    if (!n) return;
    e.preventDefault();
    e.stopPropagation();
    if ((e.key === 'Enter' || e.key === ' ') && i >= 0) { items[i].click(); return; }
    const down = e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey);
    const to = e.key === 'Home' ? 0 : e.key === 'End' ? n - 1 : down ? (i + 1) % n : (i - 1 + n) % n;
    items[to].focus();
    return;
  }
  if (e.ctrlKey && e.shiftKey && (e.key === 'T' || e.key === 'U')) {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (document.getElementById('tutorialOverlay') && ['ArrowLeft', 'ArrowRight', 'Enter', 'Escape'].includes(e.key)) {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (e.key === 'Escape') {
    dioxus.send('Close');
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
  } else if (!document.querySelector('.modal, .promptkit-modal, .character-builder-modal, .color-picker-modal, .image-viewer-modal, #tutorialOverlay')) {
    // Workflow shortcuts, only on the main window (a dialog keeps its keys).
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || '');
    let k = null;
    if (e.ctrlKey && e.shiftKey && (e.key === 'C' || e.key === 'c')) k = 'Copy';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'z' || e.key === 'Z') && !typing) k = 'Undo';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'f' || e.key === 'F')) k = 'Search';
    else if (!e.ctrlKey && !e.altKey && e.key === '/' && !typing) k = 'Search';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'n' || e.key === 'N')) k = 'NewSnippet';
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

/// The tour, shown 1 s after start (as Electron's init does) when
/// `tutorial.tutorialShown` is not set in app-state.json; starting it sets
/// the flag.
#[component]
pub fn Tutorial(shown: bool) -> Element {
    let ui = use_context::<Ui>();
    let step = ui.tour;
    use_hook(move || {
        spawn(async move {
            if shown {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            start(ui);
        });
        spawn(async move {
            let mut keys = document::eval(KEYS);
            while let Ok(key) = keys.recv::<String>().await {
                match key.as_str() {
                    "T" => start(ui),
                    "U" => crate::update::check(ui, false),
                    "ArrowLeft" => back(step),
                    "ArrowRight" | "Enter" => next(ui, step),
                    "Escape" => finish(ui, step),
                    "Close" => close_top(ui),
                    "Copy" => crate::board::click("copyCompiledBtn"),
                    "Undo" => crate::board::undo(ui),
                    "NewSnippet" => {
                        let mut modal = ui.modal;
                        modal.set(crate::ui::Modal::new_snippet(""));
                    }
                    "Search" => {
                        document::eval("const s = document.getElementById('tagSearchInput'); s?.focus(); s?.select();");
                    }
                    _ => {}
                }
            }
        });
    });
    let Some(i) = step() else {
        return rsx! {};
    };
    let (title, description, image) = STEPS[i].clone();
    let last = i + 1 == STEPS.len();
    rsx! {
        div { id: "tutorialOverlay", class: "tutorial-overlay", style: "display: flex;",
            role: "dialog", aria_modal: "true", aria_labelledby: "tutorialTitle",
            div { class: "tutorial-backdrop", onclick: move |_| finish(ui, step) }
            div { class: "tutorial-container",
                div { class: "tutorial-header",
                    h2 { id: "tutorialTitle", "{title}" }
                    button {
                        id: "tutorialSkipBtn",
                        class: "tutorial-skip-btn",
                        onclick: move |_| finish(ui, step),
                        "Skip tour"
                    }
                }
                div { class: "tutorial-content",
                    div { id: "tutorialStep", class: "tutorial-step",
                        if !image.is_empty() {
                            div { class: "tutorial-image",
                                img { id: "tutorialImage", src: "{image}", alt: "" }
                            }
                        }
                        div { class: "tutorial-text",
                            p { id: "tutorialDescription", "{description}" }
                        }
                    }
                }
                div { class: "tutorial-footer",
                    div { class: "tutorial-progress",
                        span { id: "tutorialProgress", "Step {i + 1} of {STEPS.len()}" }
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
        Some(i) if i + 1 < STEPS.len() => step.set(Some(i + 1)),
        Some(_) => finish(ui, step),
        None => {}
    }
}

/// Finish, Skip, Escape, a backdrop click. Electron toasts even when the
/// tour is not open (its Skip button is always in the page); here only an
/// open tour finishes.
fn finish(mut ui: Ui, mut step: Signal<Option<usize>>) {
    if step().is_some() {
        step.set(None);
        ui.toast("success", "Tutorial completed! Welcome to PromptWaffle!");
    }
}

/// Escape outside the tour closes the topmost thing open: a menu, the
/// colour picker, an image viewer, a dialog, Character Builder, then
/// Wildcard Studio (each as its Cancel or close does).
fn close_top(mut ui: Ui) {
    if ui.menu.peek().is_some() || *ui.sort_menu_open.peek() {
        ui.menu.set(None);
        ui.sort_menu_open.set(false);
    } else if ui.picker.peek().is_some() {
        ui.picker.set(None);
    } else if ui.viewer.peek().is_some() {
        ui.viewer.set(None);
    } else if ui.char_panel.peek().view.is_some() {
        ui.char_panel.write().view = None;
    } else if !matches!(*ui.modal.peek(), crate::ui::Modal::None) {
        ui.modal.set(crate::ui::Modal::None);
    } else if ui.builder.peek().open {
        crate::characters::close(ui);
    } else if ui.studio.peek().open {
        ui.studio.write().open = false;
    }
}

/// Open the tour at step 1 and save that it has been shown: at first run,
/// from the app menu's Restart Tour, and on Ctrl+Shift+T (which in 1.x only
/// cleared the flag and asked for a restart).
pub fn start(ui: Ui) {
    let mut step = ui.tour;
    step.set(Some(0));
    let data = ui.data.peek().clone();
    if let Err(e) = pw_core::state::save_tutorial_shown(&data, true) {
        eprintln!("[pw] could not save the tutorial flag: {e}");
    }
}

/// (keys, what they do) for the Keyboard Shortcuts dialog.
pub const SHORTCUTS: [(&str, &str); 14] = [
    ("Ctrl+Shift+C", "Copy the compiled prompt"),
    ("Ctrl+N", "New snippet"),
    ("Ctrl+F or /", "Search snippets and tags"),
    ("Ctrl+Z", "Undo the last change to the board"),
    ("Escape", "Close the menu or dialog on top"),
    ("Arrow keys", "Move the focused card (Shift: further)"),
    ("Alt+Up or Alt+Down", "Swap the focused card with the next or previous one"),
    ("Delete", "Remove the focused card"),
    ("Enter", "Edit the focused card's snippet"),
    ("Shift+F10", "Open the menu of the focused card or snippet"),
    ("Ctrl+Enter", "Save from a snippet's text box"),
    ("Select text in a card", "Split the card in two"),
    ("Ctrl+Shift+U", "Check for updates"),
    ("Ctrl+Shift+T", "Restart the tour"),
];
