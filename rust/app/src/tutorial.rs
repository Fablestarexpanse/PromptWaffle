//! The first-run tour (src/tutorial.js, #tutorialOverlay in index.html) and
//! the page-wide shortcuts set up beside it: Ctrl+Shift+T (reset the tour),
//! Ctrl+Shift+U (check for updates), Escape (close a menu or the studio),
//! and on the main window Ctrl+Shift+C (copy the prompt), Ctrl+F or /
//! (search) and Ctrl+N (new snippet).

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
if (window.__pwKeys) document.removeEventListener('keydown', window.__pwKeys);
window.__pwKeys = e => {
  if (e.ctrlKey && e.shiftKey && (e.key === 'T' || e.key === 'U')) {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (document.getElementById('tutorialOverlay') && ['ArrowLeft', 'ArrowRight', 'Enter', 'Escape'].includes(e.key)) {
    e.preventDefault();
    dioxus.send(e.key);
  } else if (e.key === 'Escape') {
    dioxus.send('Close');
  } else if (!document.querySelector('.modal, .promptkit-modal, .character-builder-modal, .color-picker-modal, .image-viewer-modal, #tutorialOverlay')) {
    // Workflow shortcuts, only on the main window (a dialog keeps its keys).
    const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || '');
    let k = null;
    if (e.ctrlKey && e.shiftKey && (e.key === 'C' || e.key === 'c')) k = 'Copy';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'f' || e.key === 'F')) k = 'Search';
    else if (!e.ctrlKey && !e.altKey && e.key === '/' && !typing) k = 'Search';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'n' || e.key === 'N')) k = 'NewSnippet';
    if (k) { e.preventDefault(); dioxus.send(k); }
  }
};
document.addEventListener('keydown', window.__pwKeys);
"#;

/// The tour, shown 1 s after start (as Electron's init does) when
/// `tutorial.tutorialShown` is not set in app-state.json; starting it sets
/// the flag.
#[component]
pub fn Tutorial(shown: bool) -> Element {
    let ui = use_context::<Ui>();
    let mut step = use_signal(|| None::<usize>);
    use_hook(move || {
        spawn(async move {
            if shown {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            step.set(Some(0));
            let data = ui.data.peek().clone();
            if let Err(e) = pw_core::state::save_tutorial_shown(&data, true) {
                eprintln!("[pw] could not save the tutorial flag: {e}");
            }
        });
        spawn(async move {
            let mut keys = document::eval(KEYS);
            while let Ok(key) = keys.recv::<String>().await {
                match key.as_str() {
                    "T" => reset(ui),
                    "U" => crate::update::check(ui, false),
                    "ArrowLeft" => back(step),
                    "ArrowRight" | "Enter" => next(ui, step),
                    "Escape" => finish(ui, step),
                    "Close" => close_top(ui),
                    "Copy" => crate::board::click("copyCompiledBtn"),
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
            div { class: "tutorial-backdrop", onclick: move |_| finish(ui, step) }
            div { class: "tutorial-container",
                div { class: "tutorial-header",
                    h2 { id: "tutorialTitle", "{title}" }
                    button {
                        id: "tutorialSkipBtn",
                        class: "tutorial-skip-btn",
                        onclick: move |_| finish(ui, step),
                        "Skip Tutorial"
                    }
                }
                div { class: "tutorial-content",
                    div { id: "tutorialStep", class: "tutorial-step",
                        div { class: "tutorial-image",
                            img { id: "tutorialImage", src: "{image}", alt: "{title}" }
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

/// Escape outside the tour closes the topmost menu, else Wildcard Studio
/// (as its Cancel does). Electron had no Escape for either.
fn close_top(mut ui: Ui) {
    if ui.menu.peek().is_some() || *ui.sort_menu_open.peek() {
        ui.menu.set(None);
        ui.sort_menu_open.set(false);
    } else if ui.studio.peek().open {
        ui.studio.write().open = false;
    }
}

/// Ctrl+Shift+T. Electron says to refresh the page, which its window has
/// no way to do; the cleared flag is saved, so the next start shows it.
fn reset(mut ui: Ui) {
    let data = ui.data.peek().clone();
    match pw_core::state::save_tutorial_shown(&data, false) {
        Ok(()) => ui.toast("info", "Tutorial reset! Restart the app to see it again."),
        Err(e) => ui.toast("error", format!("Could not reset the tutorial: {e}")),
    }
}
