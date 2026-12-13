# PromptWaffle → Rust: port plan

Progress and findings: [RUST_PORT_LOG.md](RUST_PORT_LOG.md).

Decision (2026-12-03): rewrite the whole app in Rust, UI included. The Electron
app keeps shipping from `main` until the Rust app reaches parity; then 2.0.0
switches over.

## What is being replaced

| Part | Today | Size |
|---|---|---|
| Backend | Electron main process (`main.js`, `preload.js`, `electron/`), 46 IPC handlers | ~2,100 lines |
| UI logic | ES modules in `src/` (148 `electronAPI` call sites) | ~17,200 lines |
| Markup | `src/index.html`, `src/image-viewer.html` | ~1,700 lines |
| Styles | `src/style.css` | ~5,900 lines |

## Framework: Dioxus desktop (recommended)

UI written in Rust (`rsx!` components, signals for state). It draws through the
system web view (WebView2 on Windows), but there is no JavaScript: event
handlers and state are Rust, compiled natively.

- `style.css` carries over almost as-is, so the app keeps its look.
- The markup ports element by element into `rsx!`.
- File drops, pointer events (board drag/resize), and multiple windows (image
  viewer) are built in.

Alternative: **egui** (fully native, no web view). It loses all CSS and the
current look, and the free-form board with text selection inside cards is
much harder there. Only worth it if "no web view at all" is a requirement.

## Layout

```
rust/                     cargo workspace, on branch rust-port
  core/                   data model + storage, no UI; unit-tested
  app/                    Dioxus desktop app
```

Crates: `serde`/`serde_json` (existing JSON formats), `dirs` (data folder),
`arboard` (clipboard), `notify` (live preview, wildcard auto-refresh),
`kamadak-exif` + PNG text chunks (image metadata), `image` (thumbnails,
resizing), `zip` (backup/restore), `rfd` (file dialogs), `reqwest` (update
check).

## Data compatibility (non-negotiable)

- Same folder: `%APPDATA%\promptwaffle\data\prompt-waffle`, same file layout.
- Same JSON shapes: `core` structs are written against the real files
  (seed data in the repo + the AppData backup), with round-trip tests:
  read → write → semantically identical JSON. Unknown fields are preserved
  (`#[serde(flatten)] extra`), so nothing written by either app is lost.
- Both apps can run against the same data during the transition.

## Milestones (each ends with a real run and a commit)

| # | Scope | Done when |
|---|---|---|
| M0 ✅ | Workspace, window, `style.css`, data folder resolved, seeding of bundled defaults, sidebar tree read-only | App opens on real data and shows the same tree; `cargo test` round-trips every seed + backup file |
| M1 ✅ | Snippets: create/edit/delete/duplicate, folders, tags, search, sort, context menus, sidebar drag-and-drop | Every snippet action from the README works on a copy of real data |
| M2 ✅ | Boards: cards, drag, resize, lock, colors, split selected card text into a snippet, compiled prompt, copy, save as snippet, export Markdown, Send to ComfyUI file | Same board renders identically to Electron, side by side |
| M3 ✅ | Images: reference images, thumbnails, image viewer window, live preview folder watch, metadata panel | Drop/expand/remove images; live preview picks up a new file |
| M4 ✅ | Wildcard Studio, profiles, PromptKit (M4a studio: dice, sections, dedup, locks, auto-refresh; M4b Save Snippet, profile creation, snippet menus) | Dice, sections, dedup, profile creation, auto-refresh |
| M5 ✅ | Character Builder (largest single feature). M5a ✅: modal, library, editor, live preview, Add/Update/Clear, Copy, Add to Board; M5b ✅: Delete, Duplicate, reference images, Export Markdown; M5c ✅: the board's character images panel | Create/edit/duplicate/delete characters with images; Daisy loads unchanged |
| M6 | Backup/restore zip, update check + self-update from GitHub Releases, Windows installer, smoke test. M6a ✅: export, import, verify; M6b ✅: update check + self-update (electron-updater's feed); M6c ✅: NSIS installer via electron-builder --prepackaged (smoke test dropped, Ronan 2026-12-04); real install and real-release update not yet run | Installer installs, smoke passes, update from a test release works |
| M7 ✅ | Parity pass against the README feature list, then 2.0.0. M7a ✅: README checklist (RUST_PORT_LOG.md), board right-click menu, sidebar expand button; M7b ✅: tutorial + Ctrl+Shift+T/U, loading screen dropped (Ronan); 2.0.0 ✅ prepared: Electron removed (tag v1-electron-final), PR to main, release left to Ronan; macOS/Linux not built | Checklist all green; Electron code removed from `main` |

## Verification

- `core`: unit tests on real data files (round-trip, unknown-field
  preservation, folder tree building).
- UI: the existing CDP smoke approach still works, because WebView2 accepts
  `--remote-debugging-port` through `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`.
  The smoke script is ported in M0 and grows with each milestone.
- Each milestone: run the Rust and Electron apps side by side on a copy of the
  real data folder.

## Risks / open questions

- **Upgrade path for Electron users.** electron-updater runs whatever nsis
  installer `latest.yml` points at; if the Rust installer uses the same app id
  and install folder, existing installs may update straight into 2.0.
  Investigate in M6; fallback is a one-time manual install (data carries over).
- **Board interactions** (free drag, resize, text selection inside cards) are
  the hardest UI to get identical; prototype in M2 first.
- **Size.** This is ~19k lines of behaviour to rebuild; expect many sessions.
  Electron stays the shipping app throughout, so nothing is blocked.
