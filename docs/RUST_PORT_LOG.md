# Rust port log

NEXT: M1 in progress (branch `rust-port`). Done: store writes (M1a), snippet
and folder actions (M1b), search, sort, toggle-all, sidebar state saved to
app-state.json (M1c). Left for M1: sidebar drag-and-drop (read
src/bootstrap/sidebar/drop-handlers.js first). Check every step with
`node scripts/compare-sidebar.js`, `node scripts/compare-actions.js` and
`cargo test`.

## How to run

```
cargo run --manifest-path rust/Cargo.toml                      # your real data folder
cargo run --manifest-path rust/Cargo.toml -- --user-data-dir=X # X/data/prompt-waffle
PW_TEST_DATA=<data folder> cargo test --manifest-path rust/Cargo.toml
node scripts/compare-sidebar.js [dataFolder]   # Electron vs Rust, copies only
node scripts/compare-actions.js [dataFolder]   # same clicks in both, compare disk
```

## M0 (2026-12-03): skeleton + read-only sidebar

- `rust/core`: data folder (same path as Electron), first-run seeding (never
  overwrites), snippet/board models keeping unknown fields, `.txt` snippet
  parser, sidebar tree + sort order, startup state from app-state.json.
- `rust/app`: Dioxus 0.7 desktop window, Electron's `style.css` and logo
  compiled in, feather icons from the vendored icons.json, sidebar shell and
  tree; folders open/close.
- Proof:
  - `cargo test`: 7 pass; 17 real files (bundled defaults + the user's data)
    round-trip to identical JSON.
  - `scripts/compare-sidebar.js` on a copy of the user's data: Electron and
    Rust sidebars identical, 224 nodes (tags, classes, ids, data-paths,
    browser-normalised inline styles, text). A deliberate 80→79 truncation
    change was caught, so the check can fail.
  - Screenshot: docs/screenshots/rust-m0-sidebar.png.

## M1b (2026-12-03): snippet and folder actions in the UI

- `rust/app`: `Ui` (all signals, one context), modals with Electron's ids
  (snippetModal, editSnippetModal, folderModal, confirmationModal), sidebar
  "New Folder Name" row, right-click and left-click snippet menus, tooltip,
  Notyf toasts (vendored CSS), folder action buttons. Every write re-reads
  the tree from disk, so the sidebar is what is on disk.
- `scripts/compare-actions.js` (shares `scripts/lib/pw-cdp.js` with
  compare-sidebar): 24 steps by element id in both apps on data copies -
  create folder, root snippet, folder snippet, subfolder; restart; edit,
  delete; restart. Compares every non-board file under snippets/ (new
  files' names and times masked), the toasts, and the final sidebar.
- Proof (copy of the user's data): `ACTIONS IDENTICAL`, 19 files;
  `SIDEBAR IDENTICAL` 224 nodes. Rust-only fixes run by hand on a copy:
  Duplicate 5 -> 6 files, folder delete removes the folder, quick menu opens.
- Found while building it: Rust toggled a folder from its whole header;
  Electron only from `.folder-header-left` (fixed to match).

## M1c (2026-12-03): search, sort, toggle all, sidebar state

- `rust/core`: `filter_tree` (search.js `filterTreeBySearch`),
  `save_sidebar_state` (writes only `uiState.expandedFolders`,
  `uiState.searchTerm`, `settings.sortConfig`; every other field and the
  key order kept; refuses a file whose `uiState`/`settings` is not an
  object). 3 new tests, 21 in all.
- `rust/app`: search box + clear button, board tag click fills the search,
  `#sortMenu` with Electron's six links, toggle-all; the sidebar fields are
  written whenever they change.
- compare-actions.js: session 3 searches (match, no match, clear), sorts
  Z to A and back, toggles twice; 7 mid-session snapshots of sidebar and
  header. Proof: `ACTIONS IDENTICAL` (41 steps), `SIDEBAR IDENTICAL`.
  By hand on a copy: open folder, search "a", sort Z to A, restart: all
  three restored, other app-state.json fields unchanged.
- Kept for parity: the Sort menu's time choices sort by name (only the
  direction applies), as in Electron. Fix later with real dates.

## Electron bugs the Rust app does not copy

Found by compare-actions.js; Electron keeps shipping them until 2.0.0.

- A snippet created this session keeps a `snippets/` prefix on its in-memory
  path. Until a restart: Edit writes a new copy under
  `snippets/snippets/<folder>/` and leaves the original; Delete removes
  nothing but toasts "Snippet deleted successfully". Likely the source of
  the `snippets/snippets/characters/Remi` file below.
- Edit does not redraw the snippet's sidebar text until a restart.
- Its tutorial can finish on a timer mid-session and toast "Tutorial
  completed!"; compare-actions ignores that toast (tutorial not ported yet).
- Duplicate only toasts "coming soon"; Rust duplicates.
- Folder delete calls `deleteFolderRecursive`, which does not exist; Rust
  deletes the folder (never the snippets root).
- "Create new folder" inside the snippet modal opens the sidebar's row, not
  the modal's own; Rust opens the modal's.
- After a folder toggle, feather leaves both chevron classes on the icon.
- Search lowercases tags and text but not the term, so a capital in the
  search never matched; Rust ignores case both sides.
- A search that hides an open folder makes Electron forget it was open
  (it reads open folders from the page, which has none at that moment).
- Sidebar state (open folders, search, sort) is saved only as a side effect
  of a board autosave, so it was often lost; Rust saves it on change. A
  saved search is put back in the box but not applied until the next
  redraw; Rust applies it and shows the clear button.
- Toggle-all changes its title but its icon never flips; Rust flips both.

## Deferred to M2 (boards)

- Electron's createSnippet also adds a card to the active board at 100,100
  ("Card added to board successfully"); compare-actions skips board files
  and that toast until boards are ported.

## Electron behaviour kept for parity (fix later, on purpose)

- Startup board: Electron shows the first board in app-state.json and ignores
  `uiState.currentBoardId`, so the last-open board is never restored. (M2)
- Board items never cut their last tree line: the "last line" query in
  Board.js matches the connector element. (cosmetic)
- Sidebar tags were HTML-escaped and then set as text, so `&` showed as
  `&amp;`. The Rust app shows raw tags; no difference on current data.
- Root sort compares names by code unit (uppercase before lowercase), not
  locale order: "Start Here" sorts before "boards".

## Data seen in the wild

- `snippets/snippets/characters/Remi_*.json`: a character saved one folder too
  deep by an older build. Shown where it is, as Electron does.
