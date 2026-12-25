# Status

Where the project stands, for someone picking it up. Written 2026-12-11; the Comic view was taken out on 2026-12-24 (branch `board-only`), and with it every comic item that was listed here. The comic maker is now Prompt2Panel Studio. Keep this file short and current; history goes in `docs/RUST_PORT_LOG.md`.

## Released

- **2.1.0 is published** (2026-12-11, on the owner's word): tag `v2.1.0` on main at `d97539b`, release text from `docs/RELEASE_NOTES_2.1.0.md`, no installer attached. It is the first release of the Rust rewrite; the one before it is 1.5.1 (Electron). Work after that tag is unreleased and goes under `[Unreleased]` in `CHANGELOG.md`.
- `main` and `redesign` hold the same code (through PR #128, before the Comic view was taken out). Work happens on `redesign` and reaches `main` by pull request.
- The version is **2.1.0** (owner, 2026-12-11: "update the release number"). `[2.0.0] - 2026-12-04` in `CHANGELOG.md` is the Rust rewrite as run from source, never published; everything since is `[2.1.0]`.
- **There is no updater** (owner, 2026-12-11: removed for security; people download a new version themselves). The app opens the releases page and does nothing else.

**No exe installer for now** (owner, 2026-12-05 and again 2026-12-11: "a .bat will suffice until we are ready"). 2.x is run from source with `launch.bat` and updated with `update.bat`. Do not build or propose the installer until he asks. The installer script and its electron-builder setup were removed in the 2026-12-13 cleanup (on his word); they are in git history (`scripts/build-rust-installer.js`, `package.json` `build`) for that day. The app's **What's new** link opens the newest release, now 2.1.0.

## Built but not tried in the running app

Each of these passes its unit tests, or was read, but nobody has done it by hand:

- Assistant: a hosted API with a key; "unload before Generate".
- The embedded ComfyUI editor stepping aside for native dialogs (changed 2026-12-11).

## Known problems

`docs/archive/AUDIT_2026-12-12.md` (newest; its findings and a second round are fixed on redesign, not yet on main) and `docs/archive/AUDIT_2026-12-11.md` list them with file, line, fix and size. From the older one:

1. (Updater: removed 2026-12-11, so B2, B3 and B4 no longer apply. The installer itself is still unsigned: Windows SmartScreen will warn on it.)
2. (Damaged files, B5 and B6: fixed 2026-12-11. A damaged state file is set aside at start with a notice. Seen in the running app on a throwaway library. Not covered: a damaged board file under `snippets/`.)
3. Status lights and lost-run detection were built 2026-12-11 (S1, S3, S4). Only the toolbar lights were seen working; the panel wording, the Workflow bar and a lost run were not tried.
4. (The three `serde_json` advisories, B7: fixed 2026-12-11 by updating it. `cargo audit` still lists five warnings, none a vulnerability, all in crates the UI toolkit brings in: fxhash, paste and proc-macro-error unmaintained; glib and rand 0.7 unsound.)

## Planned, not started

In rough order of value (details in the audit, sections 2.3 and 3):

- (A Settings dialog was built 2026-12-11; its controls were driven with `rust/app/tests/drive.mjs` the same day, except Open folder, Back up, Restore, Verify and Check now. Still missing from it: theme, font size, timeouts, moving the data folder.)

## Housekeeping the owner should decide

- (Cleaned up 2026-12-11: `dist/` and `CLEANUP_AUDIT.md` went to the Recycle Bin; the agent tool folders, `*.mp4` and `PRODUCT.md` (a private brief, out of date) are ignored.)
- The GitHub wiki mirrors `docs/wiki/` (first published 2026-12-11). `docs/wiki/` is the source: after changing a page there, copy the folder into a clone of `PromptWaffle.wiki.git` (branch `master`) and push.
- There is no CI.

## Working rules used so far

- Never experiment on the real library in `%APPDATA%`; start the app with `--user-data-dir=<a throwaway folder>`.
- A visual change is shown (screenshot) before it is committed.
- README, CHANGELOG and `docs/wiki/` are updated in the same push as the change.
- Commit messages say why, and what the app now refuses that it did not before.
- Partner/API nodes in ComfyUI cost money per run; the Generate panel refuses them.
