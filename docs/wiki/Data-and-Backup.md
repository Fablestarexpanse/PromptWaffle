# Data and Backup

## Where your files are

Everything is on your own computer, in

```
%APPDATA%\promptwaffle\data\prompt-waffle
```

Paste that into File Explorer's address bar to open it. It is outside the PromptWaffle folder, so deleting or re-cloning the app does not remove it.

- `snippets\`: your snippets, folders and board files (JSON)
- `boards\`: which cards are on each board, and settings
- `wildcards\`, `profiles\`: Wildcard Studio's lists and profiles
- `comfyui\`: the Generate panel's settings and its workflows
- `assistant\`: the Assistant panel's settings and tasks

A `comics\` folder left by PromptWaffle 2.1, which had a Comic view, stays where it is. PromptWaffle no longer reads it, and it is not in new backups; copy it somewhere yourself if you want to keep it.

Nothing is sent anywhere; there is no account and no telemetry. The only network use is your own ComfyUI and the model server you point the Assistant at, if you use them. PromptWaffle does not look for updates: **⋯ ▸ What's new** opens the releases page in your browser, and `update.bat` gets the newest code.

## Saving

Changes are saved as you make them. There is no Save button for boards.

Only one copy of PromptWaffle can have a library open. If you start it again (`launch.bat` twice, say), the second copy says so and closes; keep using the window that is open. The `promptwaffle.lock` file in the data folder is how it knows; it is harmless to leave there.

Deleting a snippet, folder or board is permanent. Back up first if you are unsure.

## If a file is damaged

A file can be cut short by a crash or a full disk. PromptWaffle does not write over a file it cannot read:

- `boards\app-state.json` or `boards\boards.json`: at start the file is renamed to a text file in the same folder, such as `app-state (damaged 2026-12-12 10-15-05).txt`, and a notice says so. Your boards are rebuilt from their own files; settings go back to their defaults.
- A board file under `snippets\`: the library leaves it out. When the board is next saved from the app's own copy, the damaged file is first copied to `boards\damaged\`, named like the ones above.

The time in the name means a second damaged copy never replaces the first. The damaged file is plain text. Open it in a text editor to copy out what you need, or restore a backup.

## Backup

In the app menu (⋯ at the top of the library), and also under **Settings…** there, which shows the data folder and opens it:

- **Back up…** writes your library (snippets, boards, profiles, wildcards, ComfyUI and Assistant settings) to one ZIP file.
- **Restore backup…** reads a ZIP back in. Its files are copied into your library: a file with the same name is replaced, and anything the backup does not have stays. First a safety copy of your library is put in the data folder as `backup_before_import_<number>`; the three newest are kept. While the files are copied a Restoring dialog stays in front, and nothing you do is saved until you press **Reload**: the window still holds your library as it was, and saving it would mix with the restored files.
- **Verify backup** checks a ZIP without restoring it.

## Updates

Close PromptWaffle and run `update.bat` in its folder: it pulls the latest source and rebuilds. Your library is not touched.

2.x reads the same data folder as 1.x (Electron), so an existing library carries over.
