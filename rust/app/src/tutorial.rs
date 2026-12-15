//! The first-run tour (src/tutorial.js, #tutorialOverlay in index.html) and
//! the page-wide shortcuts set up beside it: Ctrl+Shift+T (restart the tour),
//! Escape (close what is on top), Tab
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
  if (e.key === 'F6' && !document.querySelector('[role=dialog]')) {
    // F6 / Shift+F6: the library, the toolbar, the board, the prompt.
    e.preventDefault();
    const regions = [
      () => document.querySelector('#foldersContainer [tabindex="0"]') || document.getElementById('tagSearchInput'),
      () => document.querySelector('.board-header button:not(:disabled)'),
      () => document.querySelector('#promptBoard .board-card') || document.getElementById('promptBoard'),
      () => document.getElementById('compiledPrompt'),
    ];
    const roots = ['.sidebar', '.board-header', '#promptBoard', '.compiled-prompt'];
    const at = roots.findIndex(r => document.querySelector(r)?.contains(document.activeElement));
    for (let n = 1; n <= regions.length; n++) {
      const k = ((at < 0 ? (e.shiftKey ? 0 : -1) : at) + (e.shiftKey ? -n : n) + regions.length * 2) % regions.length;
      const el = regions[k]();
      if (el) { el.focus(); break; }
    }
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
  } else if (!document.querySelector('.modal, .promptkit-modal, .character-builder-modal, .color-picker-modal, .image-viewer-modal, #tutorialOverlay')) {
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
      if (e.ctrlKey && e.key === 'Enter') hit = document.getElementById(e.shiftKey ? 'comicApproveRender' : 'comicGenerateBtn');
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
    if (e.ctrlKey && e.shiftKey && (e.key === 'C' || e.key === 'c')) k = 'Copy';
    else if (e.ctrlKey && !e.shiftKey && (e.key === 'z' || e.key === 'Z') && !typing) k = 'Undo';
    else if (e.ctrlKey && ((e.shiftKey && (e.key === 'z' || e.key === 'Z')) || (!e.shiftKey && (e.key === 'y' || e.key === 'Y'))) && !typing) k = 'Redo';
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
            document::eval(TOUR_JS);
            let mut keys = document::eval(KEYS);
            while let Ok(key) = keys.recv::<String>().await {
                match key.as_str() {
                    "T" => start(ui),
                    "ArrowLeft" => back(step),
                    "ArrowRight" | "Enter" => next(ui, step),
                    "Escape" => skip(step),
                    "Close" | "ClosePanel" | "CloseTyping" => close_top(ui, key.as_str()),
                    "Copy" => crate::board::click("copyCompiledBtn"),
                    // In the Comic view the keys undo the open page, not the board.
                    // In its Edit tab they undo the selection, painting and masks there.
                    "Undo" if *ui.comic_view.peek() => { document::eval("const e = document.getElementById('comicEditLayer'); e?.editCommand ? e.editCommand('undo') : document.getElementById('comicUndoBtn')?.click()"); }
                    "Redo" if *ui.comic_view.peek() => { document::eval("const e = document.getElementById('comicEditLayer'); e?.editCommand ? e.editCommand('redo') : document.getElementById('comicRedoBtn')?.click()"); }
                    "Undo" => crate::board::undo(ui),
                    "Redo" => crate::board::redo(ui),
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
    // Point at what the step talks about: a ring around it (the dimming
    // is the ring's shadow) and the card beside it. Re-placed on resize.
    use_effect(move || {
        if let Some(i) = step() {
            let comic = (ui.tour_comic)();
            let targets: &[&str] = if comic { &COMIC_TARGETS } else { &TARGETS };
            let target = targets.get(i).copied().unwrap_or("");
            let tab = if comic {
                match i {
                    2 => "comicStyleLabBtn",
                    3..=6 | 8 => "comicPageViewBtn",
                    7 => "comicLetteringPreviewBtn",
                    _ => "",
                }
            } else {
                ""
            };
            document::eval(&format!(
                "const tab = document.getElementById({tab:?}); if (tab?.getAttribute('aria-pressed') === 'false') tab.click(); window.__pwTourAt?.({target:?});"
            ));
        }
    });
    let Some(i) = step() else {
        return rsx! {};
    };
    let count = steps(ui);
    let (title, description, image) = if (ui.tour_comic)() {
        let (title, description) = COMIC_STEPS[i];
        (title.to_string(), description.to_string(), String::new())
    } else {
        STEPS[i].clone()
    };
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
        Some(i) if i + 1 < steps(ui) => step.set(Some(i + 1)),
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
        if *ui.tour_comic.peek() {
            ui.toast("success", "That is the Comic view. Start ▸ Take the tour shows it again.");
        } else {
            ui.toast("success", "Tutorial completed! Welcome to PromptWaffle!");
        }
    }
}

/// Escape outside the tour closes the topmost thing open: a menu, the
/// colour picker, an image viewer, a dialog, Character Builder, then
/// Wildcard Studio (each as its Cancel or close does).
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
    if ui.menu.peek().is_some() || *ui.sort_menu_open.peek() {
        ui.menu.set(None);
        ui.sort_menu_open.set(false);
    } else if ui.picker.peek().is_some() {
        ui.picker.set(None);
    } else if ui.viewer.peek().is_some() {
        ui.viewer.set(None);
    } else if matches!(*ui.modal.peek(), crate::ui::Modal::Confirm { action: crate::ui::Pending::Reload, .. }) {
        // After a restore only Reload closes it (see ConfirmModal).
    } else if !matches!(*ui.modal.peek(), crate::ui::Modal::None) {
        ui.modal.set(crate::ui::Modal::None);
    } else if ui.builder.peek().open {
        crate::characters::close(ui);
    } else if ui.studio.peek().open {
        ui.studio.write().open = false;
    } else if from == "ClosePanel" && close_panel(ui) {
    } else if comic && comic_back.is_some_and(|back| back.call(typing)) {
    } else if !typing && close_panel(ui) {
    } else if !ui.search.peek().is_empty() {
        // Nothing open: Escape empties the library search, as its x does.
        ui.search.set(String::new());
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

/// How many steps the open tour has.
fn steps(ui: Ui) -> usize {
    if *ui.tour_comic.peek() { COMIC_STEPS.len() } else { STEPS.len() }
}

/// Open the Comic view's tour at step 1 and save that it has been shown: the
/// first time the view is shown, from Comic > Take the tour, and on Restart
/// tour while the Comic view is open. Its steps start in the Page tab, so it opens it.
pub fn start_comic(mut ui: Ui) {
    let (mut step, mut comic) = (ui.tour, ui.tour_comic);
    document::eval("document.getElementById('comicPageViewBtn')?.click();");
    comic.set(true);
    step.set(Some(0));
    let data = ui.data.peek().clone();
    if let Err(e) = pw_core::state::save_comic_tutorial_shown(&data) {
        ui.toast("warning", format!("Could not save that the Comic tour was shown, so it may open again: {e}"));
    }
}

/// Open the tour at step 1 and save that it has been shown: at first run,
/// from the app menu's Restart Tour, and on Ctrl+Shift+T (which in 1.x only
/// cleared the flag and asked for a restart). In the Comic view it is that
/// view's tour, since the first-run tour's targets are not on screen there.
pub fn start(mut ui: Ui) {
    if *ui.comic_view.peek() {
        return start_comic(ui);
    }
    let (mut step, mut comic) = (ui.tour, ui.tour_comic);
    comic.set(false);
    step.set(Some(0));
    let data = ui.data.peek().clone();
    if let Err(e) = pw_core::state::save_tutorial_shown(&data, true) {
        ui.toast("warning", format!("Could not save that the tour was shown, so it may open again: {e}"));
    }
}

/// What each tour step points at, in order.
const TARGETS: [&str; 13] = [
    // Step 2 is the first card, not the board: the step card sits beside
    // it, so it never hides the number badge it explains.
    "#foldersContainer",
    "#promptBoard .board-card",
    "#promptBoard .board-card .card-actions",
    ".compiled-prompt",
    "#dockMoreBtn",
    "#newSnippetBtn",
    "#tagSearchInput",
    "#boardSelect",
    "#openCharacterBuilderBtn",
    "#addImageBtn",
    "#generatePanel",
    "#viewMenuBtn",
    "#appMenuBtn",
];

/// The Comic view's tour: (title, description) and what each step points at.
const COMIC_STEPS: [(&str, &str); 10] = [
    ("Start here", "Start lists your comics: make a new one, import a script, open one, or delete the open one with the bin beside Open. This comic renames it and adds finished pictures as pages. It also sets the page size of every page, the book details, export, the trash and this tour. The list over the pages switches comics."),
    ("Pages", "These buttons add, duplicate, move and delete a page; the list under them opens one. Page Up and Page Down turn the page."),
    ("Find the look", "Style Lab keeps test images and their workflow settings together. Choose a test and apply its setup when you are ready to render pages."),
    ("Lay out the panels", "Page is where a page is made. Frames shows its panels, numbered in reading order: click one to select it and drag its edges to resize it; Add panel and the Split buttons are above. Art shows the picture made from it."),
    ("Say what is on the page", "On the right: the page's format and layout, look, cast and chapter, then the chosen panel's shot and its words. Prompt sent, folded at the foot, shows what went to ComfyUI."),
    ("The art", "Generate page sends the page to your ComfyUI and keeps the picture as a render. Under Prompt and run, Prose describes the page in words and Moss layout sends the panel boxes too. Start ▸ Generate all pages does every page that has no render yet."),
    ("Every run is kept", "Each render of the page stays in this strip. Click one to look at it, and Compare puts two side by side."),
    ("The lettering", "The Lettering tab puts the balloons, captions and SFX on the art for you to move and style; Draw as placed makes them part of the picture. Letter with model has an image model redraw them as comic lettering."),
    ("Approve", "Approve page marks the open render as the one that goes in the book. The count over the pages list says how many pages are approved."),
    ("Read it as a book", "Final proof shows every page in order. Drag pages to reorder them, fill in the book details, and export an EPUB, CBZ, PDF or image folder."),
];
const COMIC_TARGETS: [&str; 10] = [
    "#comicStartBtn",
    ".comic-pages-head",
    "#comicStyleLabBtn",
    "#comicCanvas",
    ".comic-inspector",
    "#comicGenerateBtn",
    ".comic-renders",
    "#comicLetteringPreviewBtn",
    "#comicApproveRender",
    "#comicFinalProofBtn",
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
pub const SHORTCUTS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Anywhere",
        &[
            ("Ctrl+Shift+C", "Copy the compiled prompt"),
            ("Ctrl+N", "New snippet"),
            ("Ctrl+F or /", "Search snippets and tags"),
            ("Ctrl+Z", "Undo the last change to the board"),
            ("Ctrl+Y", "Redo what Ctrl+Z undid"),
            ("F6 or Shift+F6", "Move between the library, toolbar, board and prompt"),
            ("Escape", "Close the menu, dialog or panel on top; in Comic, leave Compare, Place lettering or Final proof"),
        ],
    ),
    (
        "Library",
        &[
            ("Up or Down", "Move between folders and snippets"),
            ("Right or Left", "Open or close a folder"),
            ("Enter", "Add the snippet to the board"),
            ("Shift+F10", "Open the snippet's menu or the folder's actions"),
        ],
    ),
    (
        "Cards on the board",
        &[
            ("Arrow keys", "Move the focused card (Shift: further)"),
            ("Alt+Up or Alt+Down", "Swap the focused card with the next or previous one"),
            ("Delete", "Remove the focused card"),
            ("Enter", "Edit the focused card's snippet"),
            ("Shift+F10", "Open the focused card's menu"),
            ("Select text in a card", "Split the card in two"),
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
            ("Ctrl+Z or Ctrl+Y", "Undo or redo a change to the page"),
        ],
    ),
    (
        "Dialogs and app",
        &[
            ("Ctrl+Enter", "Save from a snippet's text box"),
            ("Ctrl+Shift+T", "Restart the tour"),
        ],
    ),
];
