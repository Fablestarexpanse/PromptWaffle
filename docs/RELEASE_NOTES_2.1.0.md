# PromptWaffle 2.1.0

PromptWaffle 2 is a rewrite. The app is now a small native Windows program instead of an Electron app, it opens at once, and the installer is under 6 MB. It reads the same library as 1.x, so your snippets, boards, characters and wildcards carry over.

This is the first 2.x release. If you are on 1.5.1, everything below is new to you.

## Read this first if you are coming from 1.x

- **PromptWaffle no longer updates itself.** It does not look for new versions, download them or run an installer. To get a new version, download it from this page and run it. In the app, **⋯ ▸ Get the latest version** opens this page in your browser.
- **Your 1.x install will not offer this update.** That is on purpose: nothing installs itself any more. You are reading the only announcement.
- **Your library is kept.** The installer replaces 1.x in place and uses the same data folder (`%APPDATA%\promptwaffle\data\prompt-waffle`). Make a backup first anyway: in 1.x, use **Export** in the sidebar, which writes all your data to one ZIP file.
- **The installer is not signed.** Windows SmartScreen will warn that it does not recognise the app. Choose **More info**, then **Run anyway**, if the checksum below matches your download.
- **Windows only.** macOS and Linux builds are not made for 2.x.
- **The license is now MIT.** Versions up to 1.5.2 were AGPL-3.0.

## Install

1. Download `PromptWaffle-Setup-2.1.0.exe` below.
2. Check it if you like: its SHA-256 is
   `3915365e0eba35a2c80cc21c60c045c157ad258b03cf0d88370d533b7621a9ea`
   (in PowerShell: `Get-FileHash PromptWaffle-Setup-2.1.0.exe`).
3. Run it. It installs for your user account and starts the app.

It needs the WebView2 runtime, which Windows 11 has. On Windows 10, install it from Microsoft if the window stays blank.

You can also run it from source: install Rust, clone the repository and double-click `launch.bat`. `update.bat` gets the newest code.

## What is new

### Prompts

- A quieter layout: one toolbar row, and the finished prompt docked under the board.
- Cards snap into chains. A chain is one phrase in the prompt and moves as one. **Merge** on the joint makes two cards one snippet.
- Rename folders and boards, move a snippet to another folder, duplicate a card, save a copy of a board.
- A starter library for new installs: 31 example snippets, four boards, four characters. **Add example library** in the app menu adds it to a library you already have without touching your files.
- A 13-step tour of the window on first run.

### ComfyUI

- A **Generate** panel sends the board's prompt to your own ComfyUI and shows the pictures, each with its seed. Seeds can be random, fixed, or step up or down.
- A **Workflow** view shows ComfyUI's editor inside the app.
- A **PromptWaffle Prompt** node for your own workflows (`install-comfyui-node.bat`).
- Two art workflows come with the app, **Ideogram 4.6** and **Moss**. One click chooses one, and a missing model is named. Both run on your own machine and need their models in ComfyUI.
- Status lights on the Generate and Assistant buttons: green when the program answers, red when it does not.

### Comic view

A place to make comic pages from start to finish.

- **Pages of panels** you can move, resize, split and snap, in five page formats (comic page, strip, tall scroll, square, landscape), read left to right or right to left.
- **A script for each page**: what each panel shows, who is in it, and its speech, captions and sound effects. Import a plain-text script to fill a whole comic at once.
- **Art** from your ComfyUI workflow, one page or every page that has none. Each page keeps its renders so you can compare two side by side.
- **Lettering on the page**: drag balloons, captions and sound effects onto the art, type in place, aim the tails. Draw them as placed, or let a model redraw them as comic lettering. Two comic fonts are included.
- **Final proof**: every page at once to reorder, note and approve, then export as EPUB, CBZ, PDF or a folder of pictures, with chapters and book details.
- Chapters, a trash you can put things back from, undo and redo for the open page, keyboard shortcuts, and a tour on first use.

### Assistant

Optional, and off until you turn it on. Point it at a language model server on your own machine (Ollama, LM Studio, llama.cpp) and it can:

- write a comic script from a description, which you review before any comic is made,
- rewrite the open page,
- improve, shorten or reword the board's prompt,
- check a page's render against its script, with a vision model.

An API key, if your server needs one, is kept in the Windows credential store, not in the data folder.

### Settings

One dialog (**⋯ ▸ Settings…**) for the ComfyUI address, the Assistant, the page format a new comic starts on, the data folder, backup and restore, and the version.

## Privacy and security

- The app contacts nothing but your own ComfyUI and the model server you point the Assistant at. There is no account, no telemetry and, since this version, no update check.
- The JSON library was updated past three advisories under which a deliberately malformed file could crash the app.
- Removing a reference image can only delete a file inside your library, even on a board restored from someone else's backup.

## Removed

- **The updater**, as described above.
- **Send to ComfyUI** (the text-file method). Use the node or the Generate panel.
- The image metadata panel. The Generate panel shows the real seed, and ComfyUI holds the other settings.
- The Active character panel. A character's card now carries its picture.
- The loading screen, and the Support on Ko-fi menu item.

## Known limits

- Backups include pictures you imported into a comic, but not the ones ComfyUI generated.
- **Replace characters with Ideogram** in the Comic view is early; results vary by page.
- Some comic features have been tested by script and unit test but not yet by long use: chaptered EPUBs in e-readers, right-to-left pages with model lettering, Moss layout on strip and tall pages.

## More

- User guide: https://github.com/Fablestarexpanse/PromptWaffle/wiki
- Every change: [CHANGELOG.md](https://github.com/Fablestarexpanse/PromptWaffle/blob/main/CHANGELOG.md)
- Problems: https://github.com/Fablestarexpanse/PromptWaffle/issues
