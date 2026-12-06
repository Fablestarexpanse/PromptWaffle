# Data and Backup

## Where your files are

Everything is on your own computer, in

```
%APPDATA%\promptwaffle\data\prompt-waffle
```

Paste that into File Explorer's address bar to open it. It is the same folder whether you use the installer or run from source, and uninstalling does not remove it.

- `snippets\`: your snippets, folders and board files (JSON)
- `boards\`: which cards are on each board, and settings
- `wildcards\`, `profiles\`: Wildcard Studio's lists and profiles

Nothing is sent anywhere; there is no account and no telemetry. The only network use is the update check and, if you use it, your own ComfyUI.

## Saving

Changes are saved as you make them. There is no Save button for boards.

Deleting a snippet, folder or board is permanent. Back up first if you are unsure.

## Backup

In the app menu (⋯ at the top of the library):

- **Back up…** writes everything to one ZIP file.
- **Restore backup…** reads a ZIP back in.
- **Verify backup** checks a ZIP without restoring it.

## Updates

The installed app checks for a new release and offers it. **Check for updates** in the app menu (or Ctrl+Shift+U) checks now. From source, run `update.bat`.

1.x (Electron) installs update into 2.0 in place and keep their data.
