# PromptWaffle

![Version](https://img.shields.io/badge/version-2.1.0-blue.svg)
![License](https://img.shields.io/badge/license-MIT-green.svg)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)

**Break it. Remix it. Generate better.**

PromptWaffle is a Windows desktop app for building AI image prompts out of reusable pieces. Keep short pieces of prompt text as **snippets**, put them on a **board** as cards, and the cards make the **prompt** you copy or send to ComfyUI.

![PromptWaffle main window](screenshots/v2-main-window.png)

## Install

There is no installer for 2.x yet; it runs from source. Install [Rust](https://rustup.rs) and [Git](https://git-scm.com), clone this repository, and double-click `launch.bat`. The first run builds the app. `update.bat` pulls the latest source and rebuilds. PromptWaffle has no updater: it never looks for a new version or installs one by itself.

Your data lives in `%APPDATA%\promptwaffle\data\prompt-waffle`, the same folder 1.x used, so an existing library carries over.

## How it works

1. Click **+** in the library to write a snippet. It lands on the board as a card.
2. Arrange the cards. Their numbers are the order of the prompt.
3. Snap two cards together to make them one phrase; **Merge** on the joint makes them one snippet.
4. Click **Copy**, or **Generate** to send the prompt to ComfyUI.

The app opens with a short tour that points at each part of the window.

## What's in it

- **Library**: snippets in folders, with tags, search, rename and move.
- **Boards**: one board per prompt, saved as you go, with **Save a copy** to try a variation; cards can be coloured, locked, resized, snapped into phrases, and undone with Ctrl+Z.
- **Character Builder**: build a character from fields and reference pictures; its card on the board carries the picture.
- **Wildcard Studio**: roll a prompt from a profile and lists of alternatives.
- **Images**: reference images on the board, and a watched folder that shows the newest picture.
- **Comic pages**: a comic is a project of pages, made in six tabs:
  - **Start**: your comics (new, import, rename, delete), page size for every page, book details and export.
  - **Style Lab**: try a ComfyUI workflow, its settings and LoRAs, and keep the look for the whole comic.
  - **Page**: lay out panels, add library characters, describe each shot, and generate the art with the page's prose prompt or Moss layout (the prompt can be rewritten before it is sent).
  - **Edit**: redraw, remove, extend or sharpen part of a render, or several areas at once, with whichever model your ComfyUI has (Krea 2, MOSS, Qwen, Flux, Anima, H3, FIBO 2) or one of your own edit workflows; keep answers as layers.
  - **Lettering**: place balloons, captions and sound effects on the art, style them (font, outline, opacity, blend), then draw them as placed or have an image-edit model letter them.
  - **Final proof**: order, note and approve pages, then export the book as EPUB, CBZ, PDF or a folder of pictures.

  Scripts can be imported, written by the **Assistant** with a local model (Ollama, LM Studio, llama.cpp; off until you turn it on), or by an outside LLM with the skill in [`skills/promptwaffle-comic-script`](skills/promptwaffle-comic-script/SKILL.md). In a comic it can also work step by step: it proposes one step at a time (revise a shot, generate, redraw a panel, letter, check, approve) and runs each only when you press Go. The Assistant also rewrites the prompt or a single card on the Prompts board.
- **ComfyUI**: a node that always holds the open board's prompt, a Generate panel that runs your own workflow, and ComfyUI's editor inside the PromptWaffle window.
- **Settings**: one dialog for the ComfyUI address, the Assistant, the page format of a new comic, the data folder and backups. Lights on the Generate and Assistant buttons show whether ComfyUI and the model server answer.
- **Your data stays local**: plain JSON files, no account, no telemetry, backup to a ZIP.

| Wildcard Studio | Character Builder |
|---|---|
| ![Wildcard Studio](screenshots/v2-wildcard-studio.png) | ![Character Builder](screenshots/v2-character-builder.png) |

The Comic view, with a generated page:

![Comic view](screenshots/v2-comic.png)

## ComfyUI

1. Double-click `install-comfyui-node.bat`, paste your ComfyUI folder when asked, and restart ComfyUI.
2. Add **PromptWaffle > PromptWaffle Prompt** to your workflow and connect its `prompt` output to your prompt text input.
3. Or skip the node: in PromptWaffle click **Generate**, then **Use the open workflow**. It takes the workflow open in the Workflow tab; you do not have to run it first.

The same install brings the nodes the Comic Edit tab's **Guide** uses (PromptWaffle Krea 2 Guide, PromptWaffle Depth); PromptWaffle needs no other node pack.

Details are in the [ComfyUI guide](docs/wiki/ComfyUI.md).

## User guide

- [Getting Started](docs/wiki/Getting-Started.md)
- [Snippets and Folders](docs/wiki/Snippets-and-Folders.md)
- [Boards and the Prompt](docs/wiki/Boards-and-the-Prompt.md)
- [Character Builder](docs/wiki/Character-Builder.md)
- [Wildcard Studio](docs/wiki/Wildcard-Studio.md)
- [Images](docs/wiki/Images.md)
- [Comic Pages](docs/wiki/Comic-Pages.md)
- [Comic Edit](docs/wiki/Comic-Edit.md)
- [Assistant](docs/wiki/Assistant.md)
- [ComfyUI](docs/wiki/ComfyUI.md)
- [Keyboard Shortcuts](docs/wiki/Keyboard-Shortcuts.md)
- [Data and Backup](docs/wiki/Data-and-Backup.md)

## Building

```bash
cargo run --release --manifest-path rust/Cargo.toml -p promptwaffle   # run
npm test                                                              # cargo test + lettering JS tests
```

You need Rust (stable, MSVC toolchain with the Visual Studio C++ build tools) and the WebView2 runtime that Windows 11 already has. `update.bat` also needs Git. Node is needed only for `npm test`.

Windows only for now; macOS and Linux builds have not been tried. What is new in 2.1.0 is in [docs/RELEASE_NOTES_2.1.0.md](docs/RELEASE_NOTES_2.1.0.md); every change is in [CHANGELOG.md](CHANGELOG.md).

For developers: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) says what each crate and file is, and [docs/STATUS.md](docs/STATUS.md) says what is unfinished and what is known to be wrong. Old audits and design notes are in [docs/archive](docs/archive).

## Contributing

Pull requests are not being accepted yet while the app is still changing quickly. Bug reports and feature requests are welcome as [issues](https://github.com/Fablestarexpanse/PromptWaffle/issues).

## Support

If PromptWaffle is useful to you, star the repository or tell other creators about it.

## License

[MIT](LICENSE). Versions up to and including 1.5.2 were published under AGPL-3.0.
