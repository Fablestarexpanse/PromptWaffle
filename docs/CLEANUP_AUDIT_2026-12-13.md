# Repository, README and wiki audit (2026-12-13)

Asked: "the git needs a major clean up, I see stuff from last year, probably
stuff not needed; do a full audit of the git, readme and wiki". **Done 2026-12-13 on his "Yes, all of it"**, except C4 (kept, see there) and B4/B5 (not ours, left). Each item says what it is, what was checked, and the
proposed action.

## A. GitHub (what visitors see)

| # | What | Checked | Proposed |
|---|---|---|---|
| A1 | Release **1.5.1** (2025-12-24), body "lots of changes so stuff and things", no files attached | `gh release view 1.5.1`: 0 assets | Delete the release (keep or delete its tag, see A2). Only 2.1.0 is then listed. |
| A2 | Old tags: `v1.2.3`, `v1.2.4`, `v1.2.5`, `v1.2.6` (2025-07-23), `v1.3.0` (2025-08-31), `1.5.1` (2025-12-23), `v1-electron-final` (2026-12-03) | On GitHub and local | Delete `v1.2.3`–`v1.3.0` and `1.5.1`. Keep `v1-electron-final` as the single marker of the old Electron app, and `v2.1.0`. |
| A3 | Branches on GitHub: `main`, `redesign` | `gh api …/branches` | Fine. `redesign` is the working branch. |
| A4 | Repository topics: none | `gh api` | Optional: add topics (comfyui, comics, prompt-engineering, rust, dioxus) so it can be found. |

## B. Local git (this PC only, not on GitHub)

| # | What | Checked | Proposed |
|---|---|---|---|
| B1 | 9 leftover agent worktrees in `.claude/worktrees/agent-*`, each with its own build folder | All 9 branches are fully in `origin/main` (0 commits ahead, `git cherry` empty); no unsaved files in any | `git worktree remove` each, then delete the branches. **Frees about 55 GB** (5.4–7.7 GB each). |
| B2 | Local branch `layout-fixes` | Fully in `origin/main` | Delete. |
| B3 | Local `main` is far behind `origin/main` (merges are made on GitHub) | `git log main` vs `origin/main` | Fast-forward it, so `git branch --merged main` tells the truth. |
| B4 | Untracked `rust/app/src/comic.rs.ids` | Not ours; left alone all along | Ask before deleting (not ours to remove). |
| B5 | `promptwaffle-demo.mp4`, `PRODUCT.md`, `.agents`, `.codex`, `.impeccable` in the folder | Untracked or ignored, not on GitHub | Leave (other tools' files); listed only so nothing is a surprise. |

## C. Files in the repository

| # | What | Checked | Proposed |
|---|---|---|---|
| C1 | `package.json` still carries `electron-builder` and an NSIS installer `build` block; `scripts/build-rust-installer.js` (2026-12-11) builds an exe installer | His rule: no exe installer until he asks | Remove the `build` block, `electron-builder`, the `build` script and `scripts/build-rust-installer.js`; `package-lock.json` shrinks with it. `npm test` stays. **His call**: kept only if he wants the installer later. |
| C2 | `.prettierrc` (2025-07-19, single quotes) and `.prettierignore`, `format` scripts | Prettier formatted the 1.x JavaScript; the app is Rust now, the JS left is a few asset files | Remove `.prettierrc`, `.prettierignore`, the `format` scripts and the `prettier` dependency. |
| C3 | `.git-blame-ignore-revs` | Lists one 1.x Prettier pass | Remove with C2. |
| C4 | `DESIGN.md` (2026-12-04) | The colour and type system of the redesign | Keep at the root: the impeccable design tooling reads it there (found while doing it). |
| C5 | `docs/` holds 8 dated working notes: `AUDIT_2026-12-11`, `AUDIT_2026-12-12`, `AUDIT_EDIT_UI_2026-12-12`, `AUDIT_LAYOUT_2026-12-12`, `COMIC_PANELS_RETHINK_2026-12-13`, `COMIC_TABS_RETHINK_2026-12-12`, `COMIC_UX_REVIEW`, `EDIT_TAB_DESIGN`, plus `RUST_PORT_PLAN` (port done) | Their items are on main per the log; STATUS.md keeps the open ones | Move them to `docs/archive/`, so `docs/` shows ARCHITECTURE, STATUS, the log, release notes and the wiki. |
| C6 | `scripts/make-icon.py`, `scripts/make-starter-library.py` | Used to make the icon and the starter library | Keep. |
| C7 | `screenshots/v2-comic.png` | Taken for PR #48, before the Comic tabs (Style Lab · Page · Lettering · Edit · Final proof) | Retake (and the main window, which also changed). |

## D. README

| # | What | Proposed |
|---|---|---|
| D1 | User guide list has no **Assistant** page (the wiki has one) | Add it. |
| D2 | The **Comic pages** bullet is one 120-word paragraph | Split into the five tabs, one line each. |
| D3 | Developer line points only at `AUDIT_2026-12-11.md` | Point at STATUS.md for open items (after C5). |
| D4 | `npm test` described as "cargo test" | It also runs the lettering JS tests; say so. |
| D5 | Comic picture is out of date | See C7. |

## E. Wiki (docs/wiki, same as the GitHub wiki: checked file for file)

| # | What | Proposed |
|---|---|---|
| E1 | **Comic Pages** is 285 lines, ordered by when features came (Chapters, Trash, Reading direction before Pages; the Edit tab inside "The Comic menu and the three steps") | Reorder by the tabs: Start a comic (import, Assistant) → Style Lab → Page (Frames, Art) → Lettering → Edit → Final proof and export → Pages, chapters, trash. Possibly split Edit into its own page. |
| E2 | "Panel text" and "Lettering" sections still say words are typed per panel with **Add lettering** in the panel; words are only in the Lettering tab now (PR #89) | Rewrite to match. |
| E3 | "**More…** opens the rest of its Appearance in the Panel tab": there is no Panel tab; it is the right side. The app's own tooltip says the same | Fix both (text and `letterQuickMore` title). |
| E4 | Home says Data and Backup covers "updates"; it covers `update.bat` only | Word it "updating from source". |
| E5 | ComfyUI page explains 1.x's **Send to ComfyUI** | Drop the 1.x paragraph (a year old). |
| E6 | Wildcard Studio page is 8 lines; Images 4 lines | Fine for now; note only. |

## Order proposed

1. B1–B3 (local, frees 55 GB, nothing on GitHub changes).
2. A1–A2 (delete old release and tags on GitHub): needs his yes, cannot be undone for the release text.
3. C1–C5 (repository files) in one commit.
4. D and E (README and wiki) in one commit, with C7's new pictures.
