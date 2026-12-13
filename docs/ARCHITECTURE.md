# Architecture

PromptWaffle is a Windows desktop app written in Rust. The window is a WebView2 page drawn by [Dioxus](https://dioxuslabs.com) 0.7; there is no web server and no separate front-end build.

Version 1.x was an Electron app. Its source is gone from the tree (tag `v1-electron-final` has it). Two things remain from it on purpose:

- **The file formats.** A 1.x library opens unchanged. The app has no updater (removed in 2.1.0, the owner's decision): it never checks for, downloads or runs a new version; it only opens the releases page in the browser.
- **Element ids and class names**, so the old stylesheet kept working during the port.

Many code comments still name Electron files (`src/utils/…`, `electron/…`). Read them as "this matches what 1.x did"; the files are only at that tag.

## Layout

```
rust/
  core/   crate promptwaffle-core, library name pw_core. Data only: no UI, no window.
  app/    crate promptwaffle. The window, every view, all HTTP to ComfyUI and the model server.
boards/ snippets/ profiles/ wildcards/   the starter library copied into a new data folder
comfyui-node/    the "PromptWaffle Prompt" custom node for ComfyUI, with its installer .bat
workflows/       ComfyUI graphs for comics, with a README
skills/          the comic-script format description, compiled into core
scripts/         make the icon and the starter library
docs/wiki/       the user manual; the GitHub wiki is a copy of this folder
```

Run from source with `launch.bat` (or `cargo run -p promptwaffle` in `rust/`). Tests: `cargo test` in `rust/`. Installer: `npm install`, then `npm run build`.

User data is always in `%APPDATA%\promptwaffle\data\prompt-waffle`, also when run from source. `--user-data-dir=<folder>` points the app at another folder; use that for any experiment.

## `rust/core` (pw_core)

Rule: nothing here knows about the UI. Everything takes the data folder as a `&Path` and is tested in `rust/core/tests/`.

| File | What it holds |
|---|---|
| `paths.rs` | Where the data folder is; copying the starter library into a new one |
| `store.rs` | Snippet and folder changes; the safe file write most writers use (temp file, flushed to disk, renamed); setting a damaged file aside; the one-copy-per-library lock |
| `model.rs` | The shapes of the JSON files |
| `tree.rs`, `txt.rs` | The library tree read from `snippets/`; legacy `.txt` snippets |
| `board.rs` | Boards and their cards, snapping, the compiled prompt, saving boards (undo is in the app's `board.rs`) |
| `state.rs` | `boards/app-state.json`: what the UI restores at start, the tour flags |
| `images.rs` | Reference images on a board |
| `characters.rs`, `wildcards.rs`, `color.rs` | Character Builder files, Wildcard Studio lists, colour maths |
| `backup.rs` | Backup ZIP: write, restore, verify |
| `comfy.rs` | ComfyUI workflows in API format: find the prompt, seed, size and output nodes and set them |
| `assistant.rs` | Talking to an OpenAI-format model server; settings; the script-writing task |
| `comic.rs` | **The comic model**: page, layout, panels, lettering, renders, approval, page formats, the trash, the page prompt |
| `comic_projects.rs` | More than one comic in a library (`comics/projects/<id>/`) |
| `comic_script.rs` | Plain-text comic script to pages, and back |
| `comic_styles.rs` | Saved lettering styles |
| `comic_book.rs` | Final proof and export: EPUB, CBZ, PDF, image folder |

Comic words, as the code uses them:

- **comic** (also "project"): one book's pages. The first lives in `comics/`, the others in `comics/projects/<id>/comics/`.
- **page**: one sheet, a JSON file in `comics/pages/`. Holds its **layout** (panels and their boxes), each panel's shot text and lettering, its cast and its chapter title.
- **render**: one picture of a page, in `comics/renders/<page id>/<number>/`. Its `output` says what made it: art, lettered, image edit, imported…
- **preferred render**: the one the book uses. **Approved** means the owner signed that render off and the page has not changed since.
- **book**: the details written into an export (title, author, language…), stored in `comics/comic.json`.

## `rust/app`

One file per view. State shared between views is one struct of signals, `Ui`, in `ui.rs`.

| File | What it draws |
|---|---|
| `main.rs` | Start-up, the window, serving pictures to the page |
| `ui.rs`, `dialogs.rs` | Shared state; modals and toasts |
| `sidebar.rs`, `menus.rs` | The library tree; right-click menus and the app menu |
| `board.rs`, `board_markup.rs` | The prompt board, its undo and redo. `board_markup.rs` was converted once from the 1.x HTML and is edited by hand like any other file |
| `images.rs`, `live.rs` | Reference images; the watch-folder preview |
| `icons.rs` | The Feather icons, drawn as inline SVG |
| `settings.rs` | The Settings dialog |
| `characters.rs`, `wildcards.rs` | Character Builder; Wildcard Studio |
| `generate.rs` | The Generate panel, every ComfyUI request, the embedded ComfyUI editor (Workflow view) |
| `assistant.rs` | The Assistant panel |
| `comic.rs` | The Comic view. `ComicWorkspace` (about 520 lines) holds the state and lays out its parts, each its own component: `ComicMenu`, `ComicPageRail` (pages rail), `ComicHeader` (above the canvas), `ComicStage` (the page and its panels), `ComicRenderStrip` (renders strip), the inspector's `ComicPanelTab`, `ComicPageTab` and `ComicOutputTab`, and `ComicGenerateFooter`. `PageStore` keeps the open page and saves it. Also Style Lab, the lettering list and the comic trash |
| `style_workflow.rs` | Style Lab: a ComfyUI workflow's settings and LoRAs for the comic |
| `comic_edit.rs`, `edit_models.rs` | The Edit tab (select part of a take and change it; canvas work in `assets/comic_edit.js`); the model families Edit can redraw with |
| `comic_lettering.rs` | The Place lettering tools |
| `comic_production.rs` | Import script and Import images dialogs |
| `comic_proof.rs` | Final proof and Export book |
| `tutorial.rs` | Both tours, and the page-wide keyboard handler (the `KEYS` JavaScript string) |
| `backup.rs` | Back up / Restore / Verify |

JavaScript is kept small and lives in two places: strings passed to `document::eval` inside the Rust files (keyboard handling, tour placement, dialog open/close), and `assets/comic_lettering.js` (dragging and drawing lettering on a page; tests in `rust/app/tests/comic-lettering.cjs`, run with `node`, not by `cargo test`).

All styling is one file, `assets/style.css`. It still carries rules from 1.x that nothing uses.

## Where to look first

- Why something is the way it is: `git log` (commit messages say why), then `docs/RUST_PORT_LOG.md` (the working log, newest first; long and written in shorthand).
- What is unfinished: `docs/STATUS.md`.
- Known problems and open items: `docs/STATUS.md`. Old audits, design notes and the port plan are in `docs/archive/`.
