//! Converted once from the 1.x app's index.html and edited by hand since
//! (the converter script and that file are gone): edit it like any other file.
//! The static part of the main content; the slots are in board.rs.

#![allow(non_snake_case)]

use crate::board;
use crate::icons::Icon;
use dioxus::prelude::*;

/// Counts the cards less than half visible inside #promptBoard, or whose
/// action row is cut off, and shows #offBoardCue while there are any
/// (absolute card positions can run past a narrow window). The arrow points
/// to the first of them. Runs on scroll, resize and board changes, not on a
/// timer; it finds the board by id each time, so a rebuilt UI keeps working.
const OFF_BOARD_JS: &str = r#"
if (!window.__pwOffBoard) {
  const check = () => {
    const b = document.getElementById('promptBoard'), cue = document.getElementById('offBoardCue');
    if (!b || !cue) return;
    const r = b.getBoundingClientRect();
    const off = [...b.querySelectorAll('.board-card')].filter(c => {
      const q = c.getBoundingClientRect();
      const w = Math.max(0, Math.min(q.right, r.right) - Math.max(q.left, r.left));
      const h = Math.max(0, Math.min(q.bottom, r.bottom) - Math.max(q.top, r.top));
      const a = c.querySelector('.card-actions')?.getBoundingClientRect();
      const cut = a && (a.bottom > r.bottom + 1 || a.right > r.right + 1);
      return w * h < 0.5 * q.width * q.height || cut;
    });
    cue.__off = off;
    cue.hidden = off.length === 0;
    if (off.length) {
      const q = off[0].getBoundingClientRect();
      // The axis the card is cut on: past the right or bottom edge first.
      const dir = q.right > r.right + 1 ? 'right' : q.bottom > r.bottom + 1 ? 'down' : q.left < r.left - 1 ? 'left' : 'up';
      if (cue.dataset.dir !== dir) cue.dataset.dir = dir;
    }
    const t = off.length + ' out of view';
    const s = cue.querySelector('span');
    if (s && s.textContent !== t) s.textContent = t;
  };
  let queued = false;
  const later = () => { if (!queued) { queued = true; requestAnimationFrame(() => { queued = false; check(); }); } };
  window.__pwOffBoard = later;
  document.addEventListener('scroll', later, true);
  window.addEventListener('resize', later);
  new MutationObserver(later).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['style', 'class'] });
  later();
}
"#;

pub fn MainContent() -> Element {
    use_hook(|| {
        document::eval(OFF_BOARD_JS);
    });
    let ui = use_context::<crate::ui::Ui>();
    rsx! {
        main {
            // In the Workflow view the tools that act on the board's cards
            // (.board-only) are hidden; the board picker stays.
            class: if *ui.workflow_view.read() { "main-content in-workflow" } else if *ui.comic_view.read() { "main-content in-comic" } else { "main-content" },
            " "
            div {
                class: "board-header",
                div {
                    class: "header-container",
                    crate::generate::ViewSwitch {}
                    " "
                    div {
                        class: "board-section",
                        div {
                            class: "section-label",
                            "Board"
                        }
                        " "
                        div {
                            class: "section-controls",
                            div {
                                class: "control-group board-only",
                                button {
                                    id: "newBoardBtn",
                                    class: "control-btn",
                                    title: "Create a new board",
                                    onclick: move |_| board::click("newBoardBtn"),
                                    Icon { name: "plus" }
                                    " "
                                    span {
                                        "New board"
                                    }
                                }
                            }
                            " "
                            div {
                                class: "control-group",
                                board::BoardSelect {}
                            }
                            " "
                            div {
                                class: "control-group board-only",
                                button {
                                    id: "clearBoardBtn",
                                    class: "control-btn",
                                    title: "Remove all cards from the current board",
                                    disabled: ui.boards.read().get(&ui.active_board_id.read()).is_none_or(|b| b.get("cards").and_then(|c| c.as_array()).is_none_or(|c| c.is_empty())),
                                    onclick: move |_| board::click("clearBoardBtn"),
                                    Icon { name: "trash-2" }
                                    " "
                                    span {
                                        "Clear"
                                    }
                                }
                            }
                            " "
                            div {
                                class: "control-group",
                                button {
                                    id: "openCharacterBuilderBtn",
                                    class: "control-btn",
                                    title: "Open Character Builder",
                                    onclick: move |_| board::click("openCharacterBuilderBtn"),
                                    Icon { name: "user-plus" }
                                    " "
                                    span {
                                        span { class: "label-long", "Character Builder" }
                                        span { class: "label-short", "Characters" }
                                    }
                                }
                            }
                            // Wildcards are for prompts; the Comic view has no use for them.
                            if !*ui.comic_view.read() {
                            " "
                            div {
                                class: "control-group",
                                button {
                                    id: "openWildcardStudioBtn",
                                    class: "control-btn",
                                    title: "Open Wildcard Studio",
                                    onclick: move |_| board::click("openWildcardStudioBtn"),
                                    Icon { name: "shuffle" }
                                    " "
                                    span {
                                        span { class: "label-long", "Wildcard Studio" }
                                        span { class: "label-short", "Wildcards" }
                                    }
                                }
                            }
                            }
                        }
                    }
                    " "
                    " "
                    div {
                        class: "board-section",
                        div {
                            class: "section-label",
                            "Content"
                        }
                        " "
                        div {
                            class: "section-controls",
                            div {
                                class: "control-group board-only",
                                button {
                                    id: "addImageBtn",
                                    class: "control-btn",
                                    title: "Add a reference image to the board",
                                    onclick: move |_| board::click("addImageBtn"),
                                    Icon { name: "image" }
                                    " "
                                    span { class: "label-long", "Add image" }
                                    span { class: "label-short", "Image" }
                                }
                            }
                            " "
                            div {
                                class: "control-group board-only",
                                crate::live::FolderButton {}
                            }
                            " "
                            div {
                                class: "control-group",
                                // No Generate button: on the board its panel
                                // is always there, elsewhere it opens from
                                // what needs it.
                                crate::assistant::AssistantButton {}
                            }
                        }
                        " "
                        " "
                        crate::live::LivePreview {}
                    }
                    " "
                    " "
                    div {
                        class: "board-section reference-images-section board-only",
                        div {
                            class: "section-label",
                            "Reference images"
                        }
                        " "
                        crate::images::ReferenceImages {}
                    }
                    " "
                    " "
                    div {
                        class: "board-section board-only",
                        div {
                            class: "section-label",
                            "Appearance"
                        }
                        " "
                        div {
                            class: "section-controls",
                            div {
                                class: "control-group",
                                // Card colors and Background, in one menu so
                                // the toolbar stays one row.
                                button {
                                    id: "viewMenuBtn",
                                    class: "control-btn",
                                    title: "Card colors and board background",
                                    aria_haspopup: "menu",
                                    aria_expanded: if ui.menu.read().as_ref().is_some_and(|m| m.kind == crate::ui::MenuKind::View) { "true" } else { "false" },
                                    onclick: move |e: MouseEvent| {
                                        e.stop_propagation();
                                        crate::menus::open_under(ui, "viewMenuBtn".into(), crate::ui::MenuKind::View, String::new(), false);
                                    },
                                    Icon { name: "eye" }
                                    " "
                                    span {
                                        "View"
                                    }
                                    Icon { name: "chevron-down" }
                                }
                            }
                        }
                    }
                    " "
                    " "
                    board::BoardTags {}
                }
            }
            " "
            div {
                class: "board-container",
                div {
                    class: if *ui.workflow_view.read() { "board-layout workflow-view" } else if *ui.comic_view.read() { "board-layout comic-view" } else { "board-layout" },
                    board::PromptBoard {}
                    " "
                    crate::generate::WorkflowFrame {}
                    " "
                    crate::comic::ComicView {}
                    " "
                    crate::generate::GeneratePanel {}
                    " "
                    crate::assistant::AssistantPanel {}
                }
            }
            " "
            board::CompiledPrompt {}
        }
    }
}
