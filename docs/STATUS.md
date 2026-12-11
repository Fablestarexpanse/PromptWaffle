# Status

Where the project stands, for someone picking it up. Written 2026-12-11. Keep this file short and current; history goes in `docs/RUST_PORT_LOG.md`.

## Released

- **Nothing from the Rust rewrite has been published.** The newest release on GitHub is 1.5.1 (Electron).
- `main` and `redesign` hold the same code (through PR #41). Work happens on `redesign` and reaches `main` by pull request.
- The version is **2.1.0** (owner, 2026-12-11: "update the release number"). `[2.0.0] - 2026-12-04` in `CHANGELOG.md` is the Rust rewrite as run from source, never published; everything since is `[2.1.0]`.
- **There is no updater** (owner, 2026-12-11: removed for security; people download a new version themselves). The app opens the releases page and does nothing else.

**Decision needed from the owner:** should the 2.1.0 release carry `latest.yml`? The installer build still writes it. With it, every 1.x (Electron) install offers the update through its own old updater and runs the unsigned installer; without it, 1.x users hear nothing and must find 2.1.0 themselves. To publish: rebuild the installer (`npm install`, `npm run build`, output in `dist-rust/`), create the GitHub release with the `.exe`, tag it `v2.1.0`. The release steps are not written down anywhere else yet.

## Built but not tried in the running app

Each of these passes its unit tests, or was read, but nobody has done it by hand:

- Script import and export with a `Chapter:` line; a chaptered EPUB opened in a real e-reader; `epubcheck` on any EPUB.
- Backup and restore of a comic with imported pictures.
- Trash: deleting and putting back a render, a saved layout, a whole comic; Empty trash; a refused Put back.
- Generate all pages: a run that fails mid-batch; Moss mode; a page that is left out.
- Right-to-left pages: script import with `Reading:`, model lettering, Moss layout.
- Page formats: Moss layout on strip and tall pages; a book mixing page sizes exported.
- Comic shortcuts: Ctrl+Shift+N, Delete, Ctrl+Enter, Ctrl+Shift+Enter.
- Comic tour: on a small window; started from Final proof.
- Assistant: a real vision model; a hosted API with a key; "unload before Generate".
- The embedded ComfyUI editor stepping aside for native dialogs (changed 2026-12-11).
- Character swap (committed unfinished).
- From 2026-12-11: the "Page size not applied" notice; Escape with a lettering row picked; the Comic tour over the folded Page tab. The rest of that day's interface work was driven in the running app with `rust/app/tests/drive.mjs` (see the log), not by a person at the screen.

## Known problems

`docs/AUDIT_2026-12-11.md` lists them with file, line, fix and size. The ones to do before a release:

1. (Updater: removed 2026-12-11, so B2, B3 and B4 no longer apply. The installer itself is still unsigned: Windows SmartScreen will warn on it.)
2. Damaged files are skipped or reset without telling the user (B5, B6).
3. Status lights and lost-run detection were built 2026-12-11 (S1, S3, S4). Only the toolbar lights were seen working; the panel wording, the Workflow bar and a lost run were not tried.
4. Three `serde_json` advisories fixed by `cargo update -p serde_json -p serde` (B7).

## Planned, not started

In rough order of value (details in the audit, sections 2.3 and 3):

- (A Settings dialog was built 2026-12-11; its controls were driven with `rust/app/tests/drive.mjs` the same day, except Open folder, Back up, Restore, Verify and Check now. Still missing from it: theme, font size, timeouts, moving the data folder.)
- Simplify the Comic view's Page tab; an empty-page hint; one export path.
- Redo a single panel.
- Character reference pictures used for page art.
- Covers, spreads, bleed.
- Lettering layers (the hand layout already doubles as the model's template; the original art is kept).
- Split `rust/app/src/comic.rs`; prune `rust/app/assets/style.css`.

## Housekeeping the owner should decide

- Untracked and not ignored: `.agents/`, `.claude/`, `.codex/`, `.impeccable/`, `PRODUCT.md`, `promptwaffle-demo.mp4`.
- `dist/` (a 360 MB Electron 1.5.2 build) and `CLEANUP_AUDIT.md` are leftovers.
- The GitHub wiki is meant to mirror `docs/wiki/` and has not been published yet.
- There is no CI.

## Working rules used so far

- Never experiment on the real library in `%APPDATA%`; start the app with `--user-data-dir=<a throwaway folder>`.
- A visual change is shown (screenshot) before it is committed.
- README, CHANGELOG and `docs/wiki/` are updated in the same push as the change.
- Commit messages say why, and what the app now refuses that it did not before.
- Partner/API nodes in ComfyUI cost money per run; the bundled Ideogram 4.6 and Moss graphs run locally and are free.
