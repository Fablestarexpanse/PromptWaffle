# Status

Where the project stands, for someone picking it up. Written 2026-12-11. Keep this file short and current; history goes in `docs/RUST_PORT_LOG.md`.

## Released

- **2.1.0 is published** (2026-12-11, on the owner's word): tag `v2.1.0` on main at `d97539b`, release text from `docs/RELEASE_NOTES_2.1.0.md`, no installer attached. It is the first release of the Rust rewrite; the one before it is 1.5.1 (Electron). Work after that tag is unreleased and goes under `[Unreleased]` in `CHANGELOG.md`.
- `main` and `redesign` hold the same code (through PR #128). Work happens on `redesign` and reaches `main` by pull request.
- The version is **2.1.0** (owner, 2026-12-11: "update the release number"). `[2.0.0] - 2026-12-04` in `CHANGELOG.md` is the Rust rewrite as run from source, never published; everything since is `[2.1.0]`.
- **There is no updater** (owner, 2026-12-11: removed for security; people download a new version themselves). The app opens the releases page and does nothing else.

**No exe installer for now** (owner, 2026-12-05 and again 2026-12-11: "a .bat will suffice until we are ready"). 2.x is run from source with `launch.bat` and updated with `update.bat`. Do not build or propose the installer until he asks. The installer script and its electron-builder setup were removed in the 2026-12-13 cleanup (on his word); they are in git history (`scripts/build-rust-installer.js`, `package.json` `build`) for that day. The app's **What's new** link opens the newest release, now 2.1.0.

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
- Comic Edit tab (PR #57, #58): every tool driven by script only. Guide runs on our own ComfyUI nodes (PR #59); Depth was run for real on 2026-12-12, Lines never (no Krea 2 lines control file exists). Detail button (PR #63): run in the app on a face, Keep and Redo; speckles in hair came from the NMKD upscaler; OmniSR X4 preferred since PR #64, clean. Reference on Ideogram Fix (PR #62): From selection and Redo run in the app; Character… and File… never.
- From 2026-12-11: the "Page size not applied" notice; Escape with a lettering row picked; the Comic tour over the folded Page tab. The rest of that day's interface work was driven in the running app with `rust/app/tests/drive.mjs` (see the log), not by a person at the screen.

## Known problems

`docs/archive/AUDIT_2026-12-12.md` (newest; its findings and a second round are fixed on redesign, not yet on main) and `docs/archive/AUDIT_2026-12-11.md` list them with file, line, fix and size. From the older one:

1. (Updater: removed 2026-12-11, so B2, B3 and B4 no longer apply. The installer itself is still unsigned: Windows SmartScreen will warn on it.)
2. (Damaged files, B5 and B6: fixed 2026-12-11. A damaged state file is set aside at start with a notice; unreadable comic files are named in the Comic view and cannot be written over. Seen in the running app on a throwaway library. Not covered: a damaged board file under `snippets/`, a damaged render record.)
3. Status lights and lost-run detection were built 2026-12-11 (S1, S3, S4). Only the toolbar lights were seen working; the panel wording, the Workflow bar and a lost run were not tried.
4. (The three `serde_json` advisories, B7: fixed 2026-12-11 by updating it. `cargo audit` still lists five warnings, none a vulnerability, all in crates the UI toolkit brings in: fxhash, paste and proc-macro-error unmaintained; glib and rand 0.7 unsound.)

## Planned, not started

In rough order of value (details in the audit, sections 2.3 and 3):

- (A Settings dialog was built 2026-12-11; its controls were driven with `rust/app/tests/drive.mjs` the same day, except Open folder, Back up, Restore, Verify and Check now. Still missing from it: theme, font size, timeouts, moving the data folder.)
- Simplify the Comic view's Page tab; an empty-page hint; one export path.
- (Redo a single panel: built 2026-12-12 in Edit, the Panel tool plus "Use panel N's words" and Fix; driven by script only.)
- Character reference pictures used for page art.
- Covers, spreads, bleed.
- Lettering layers (the hand layout already doubles as the model's template; the original art is kept).
- Split `rust/app/src/comic.rs`; prune `rust/app/assets/style.css`.

## Housekeeping the owner should decide

- (Cleaned up 2026-12-11: `dist/` and `CLEANUP_AUDIT.md` went to the Recycle Bin; the agent tool folders, `*.mp4` and `PRODUCT.md` (a private brief, out of date) are ignored.)
- The GitHub wiki mirrors `docs/wiki/` (first published 2026-12-11). `docs/wiki/` is the source: after changing a page there, copy the folder into a clone of `PromptWaffle.wiki.git` (branch `master`) and push.
- There is no CI.

## Working rules used so far

- Never experiment on the real library in `%APPDATA%`; start the app with `--user-data-dir=<a throwaway folder>`.
- A visual change is shown (screenshot) before it is committed.
- README, CHANGELOG and `docs/wiki/` are updated in the same push as the change.
- Commit messages say why, and what the app now refuses that it did not before.
- Partner/API nodes in ComfyUI cost money per run; the bundled Ideogram 4.6 and Moss graphs run locally and are free.
