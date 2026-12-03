# Rust port log

NEXT: M2b done (branch `rust-port`): cards move, resize, lock, unlock,
remove and change colour (button, menu, picker presets/wheel/hex/reset),
card colours toggle; every change saves boards.json, app-state.json and
the board files as Electron does. M2c next: compiled prompt buttons (copy,
toggle colours, save as snippet, export Markdown, Send to ComfyUI), board
create/switch/delete/clear, background colour (reuses the picker), split,
createSnippet's card at 100,100, board trash-drop, sidebar snippet dropped
on the board. Check every step with compare-sidebar, compare-actions,
compare-board, compare-cards and `cargo test`.

## How to run

```
cargo run --manifest-path rust/Cargo.toml                      # your real data folder
cargo run --manifest-path rust/Cargo.toml -- --user-data-dir=X # X/data/prompt-waffle
PW_TEST_DATA=<data folder> cargo test --manifest-path rust/Cargo.toml
node scripts/compare-sidebar.js [dataFolder]   # Electron vs Rust, copies only
node scripts/compare-actions.js [dataFolder]   # same clicks in both, compare disk
node scripts/compare-board.js [dataFolder] [--shots dir]  # fixture board, main content
node scripts/compare-cards.js [dataFolder]     # card actions, real mouse input
node scripts/html-to-rsx.js   # regenerate rust/app/src/board_markup.rs from index.html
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

## M1d (2026-12-03): sidebar drag-and-drop

- `rust/core`: `move_snippet`, `move_board`, `move_folder`. Moving a snippet
  or folder also rewrites board card `snippetPath`s in board files,
  app-state.json `boards` and boards.json, in place (only changed files are
  written), as Electron did through its board autosave. Moves refuse to
  overwrite an existing file or folder (Electron's rename replaced a file
  silently) and refuse a folder into itself. 5 tests, 26 in all.
- `rust/app`: folder headers, `#rootDropZone` and the Trash tool are drop
  targets with Electron's `drag-over` highlight; snippets, boards and
  folder headers drag. Board onto Trash: default board refused as in
  Electron, others wait for M2. Needs `with_disable_drag_drop_handler`:
  wry's file-drop handler swallows HTML drag events on Windows.
- compare-actions.js session 4: snippet to root, folder into itself
  (refused), snippet into a subfolder and onto its own folder (no-op),
  board out and back, snippet to Trash; 6 more snapshots. Proof:
  `ACTIONS IDENTICAL` (54 steps, 13 snapshots, 18 files),
  `SIDEBAR IDENTICAL`. One real mouse drag (snippet onto a folder) in the
  Rust window on a data copy: moved, toast shown.

## M2a (2026-12-03): boards load and render

- `rust/core` `board.rs`: `Boards::load` does Electron's startup in memory:
  app-state.json (or boards.json) boards, then each board file in the tree
  replaces cards/groups/tags/images of the board with the same name (or is
  added), the default board is ensured, card paths migrate as
  migrateBoardCardSnippetPaths does. Reads only; nothing is written at
  load. Compiled prompt: rows within 30 px, then x. 4 tests, 30 in all.
- `rust/app`: `board_markup.rs` is generated from index.html's
  main-content by `scripts/html-to-rsx.js` (slots for the dynamic parts,
  every `button[id]` routed to `board::click`); `board.rs` draws the slots:
  board select, card colours button, board tags, #promptBoard with board
  name, placeholder and cards, the compiled prompt.
- compare-board.js: a fixture board (tags, no tags, string tags, empty
  text, customText, locked, narrow, no colour, backslash path, missing
  snippet) put first in a data copy. Proof: `BOARD IDENTICAL` (372 nodes),
  screenshots at 1400x900 match in the main content; the sidebar header
  differs only by Electron's update/export/Ko-fi buttons (later milestone).
  ACTIONS IDENTICAL and SIDEBAR IDENTICAL still hold.
- Static startup styles Electron's scripts add (metadata panel unlocked)
  are set in the generator; `#currentBoardInfo` stays empty because
  Electron never calls updateCurrentBoardInfo.

## M2b (2026-12-03): card actions

- `rust/core`: `Boards::card_mut`, `remove_card`, `save` (boards.json =
  the board list; app-state.json edited in place: timestamp, boards, card
  colour/compiled colour/background settings, currentBoardId,
  compiledPromptExpanded; each board with a `filePath` written with
  Electron's eight keys, undefined ones left out). `js_num` keeps whole
  numbers as JSON integers. `color.rs`: the picker's maths, checked
  against values node printed from color.js. 34 tests.
- `rust/app`: card header drag and resize handle through a full-window
  layer while the mouse is down (Electron listens on document); same
  clamps, rounding (move: Math.round; resize: parseInt, min 220x140),
  `dragging`/`resizing` classes. Lock/remove/colour buttons, the card
  right-click menu, the colour picker modal, card colours toggle; same
  toasts.
- compare-cards.js: 14 steps with CDP mouse events in both apps at
  1800x1000 (at 1400 the metadata panel covers cards), DOM and toasts
  after each, then the five board files. Every step must change the board
  except the three refused ones, so a step both apps skip cannot pass.
  Proof: `CARDS IDENTICAL` three runs in a row; BOARD, SIDEBAR, ACTIONS
  IDENTICAL still.
- Harness note: Electron applies drag moves in requestAnimationFrame and
  cancels the pending frame on mouseup, so a release right after the last
  move loses it (1 run in 5 before the script waited 300 ms). Rust applies
  every move.
- Known gap: a move/resize starts once the webview returns the card and
  board rects (async); a press-and-release faster than that starts the
  gesture after the release, and the next click ends it.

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
- Folder drag-and-drop always fails ("Error moving folder"): the rename
  IPC only accepts paths with a file extension. Rust moves folders.
- A drop on the Trash button runs the delete twice (button, then its
  parent) and toasts twice; compare-actions drops on the parent.
- Board onto Trash deletes under `boards/` and misses the file.
- Startup deletes every card whose snippet is not found, and saves. A
  `snippets/`-prefixed card path never matches (keys are relative to
  snippets/ and the migration only tries "ends with /<path>"), so Electron's
  own default board loses its three cards on first start. Rust keeps such
  cards in the board and only skips drawing them (`Boards::orphans`).
- `restoreUIState` is never called, so the saved board background colour
  and the expanded compiled prompt are saved but never put back at
  startup. Rust restores both; compare-board sets them to "nothing to
  restore" so the two renders compare like for like.
- The colour picker binds its Apply callback on first open only. Opened
  first from the card menu (no callback), Apply does nothing for the rest
  of the session; opened first for a card, a later board background Apply
  would call the card callback. Rust applies to what the picker was
  opened for.
- The card colours toggle is not saved until some later board save.
  Rust saves it at once.

## Deferred to M2 (boards)

- Electron's createSnippet also adds a card to the active board at 100,100
  ("Card added to board successfully"); compare-actions skips board files
  and that toast until boards are ported.

## Electron behaviour kept for parity (fix later, on purpose)

- A click on a card's resize handle with no move still applies the
  220x140 minimum and saves (stopResize reads the size back).
- The picker's pointer sits on the rim for any colour with saturation of
  1% or more (saturation 0..100 times the radius, clamped).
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
