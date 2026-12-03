# Rust port log

NEXT: M0 done (branch `rust-port`). M1 = snippets: create/edit/delete/
duplicate/split, folders, tags, search, sort, context menus, sidebar
drag-and-drop. Start from `rust/app/src/sidebar.rs` (markup) and
`rust/core/src/tree.rs`. Check every step with
`node scripts/compare-sidebar.js` and `cargo test` (set PW_TEST_DATA to a data
folder copy to include real files).

## How to run

```
cargo run --manifest-path rust/Cargo.toml                      # your real data folder
cargo run --manifest-path rust/Cargo.toml -- --user-data-dir=X # X/data/prompt-waffle
PW_TEST_DATA=<data folder> cargo test --manifest-path rust/Cargo.toml
node scripts/compare-sidebar.js [dataFolder]   # Electron vs Rust, copies only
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
