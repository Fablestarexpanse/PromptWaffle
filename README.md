# PromptWaffle

![Version](https://img.shields.io/badge/version-2.0.0-blue.svg)
![License](https://img.shields.io/badge/license-MIT-green.svg)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)

**Break it. Remix it. Generate better.**

PromptWaffle is a Windows desktop app for building AI image prompts out of reusable pieces. Keep short pieces of prompt text as **snippets**, put them on a **board** as cards, and the cards make the **prompt** you copy or send to ComfyUI.

![PromptWaffle main window](screenshots/v2-main-window.png)

## Install

**Installer.** Download `PromptWaffle-Setup-<version>.exe` from [Releases](https://github.com/Fablestarexpanse/PromptWaffle/releases) and run it. No admin rights needed; it updates itself.

**From source.** Install [Rust](https://rustup.rs), clone this repository, and double-click `launch.bat`. The first run builds the app. `update.bat` pulls the latest source and rebuilds.

Your data lives in `%APPDATA%\promptwaffle\data\prompt-waffle` either way, and 1.x installs update into 2.0 with their data intact.

## How it works

1. Click **+** in the library to write a snippet. It lands on the board as a card.
2. Arrange the cards. Their numbers are the order of the prompt.
3. Snap two cards together to make them one phrase.
4. Click **Copy**, or **Generate** to send the prompt to ComfyUI.

The app opens with a short tour that points at each part of the window.

## What's in it

- **Library**: snippets in folders, with tags, search, rename and move.
- **Boards**: one board per prompt; cards can be coloured, locked, resized, snapped into phrases, and undone with Ctrl+Z.
- **Character Builder**: build a character from fields and reference pictures.
- **Wildcard Studio**: roll a prompt from a profile and lists of alternatives.
- **Images**: reference images on the board, a watched folder that shows the newest picture, and image metadata.
- **ComfyUI**: a node that always holds the open board's prompt, a Generate panel that runs your own workflow, and ComfyUI's editor inside the PromptWaffle window.
- **Your data stays local**: plain JSON files, no account, no telemetry, backup to a ZIP.

| Wildcard Studio | Character Builder |
|---|---|
| ![Wildcard Studio](screenshots/v2-wildcard-studio.png) | ![Character Builder](screenshots/v2-character-builder.png) |

## ComfyUI

1. Double-click `install-comfyui-node.bat`, paste your ComfyUI folder when asked, and restart ComfyUI.
2. Add **PromptWaffle > PromptWaffle Prompt** to your workflow and connect its `prompt` output to your prompt text input.
3. Or skip the node: in PromptWaffle click **Generate**, then **Use the open workflow**. It takes the workflow open in the Workflow tab; you do not have to run it first.

Details are in the [ComfyUI guide](docs/wiki/ComfyUI.md).

## User guide

- [Getting Started](docs/wiki/Getting-Started.md)
- [Snippets and Folders](docs/wiki/Snippets-and-Folders.md)
- [Boards and the Prompt](docs/wiki/Boards-and-the-Prompt.md)
- [Character Builder](docs/wiki/Character-Builder.md)
- [Wildcard Studio](docs/wiki/Wildcard-Studio.md)
- [Images](docs/wiki/Images.md)
- [ComfyUI](docs/wiki/ComfyUI.md)
- [Keyboard Shortcuts](docs/wiki/Keyboard-Shortcuts.md)
- [Data and Backup](docs/wiki/Data-and-Backup.md)

## Building

```bash
cargo run --release --manifest-path rust/Cargo.toml -p promptwaffle   # run
npm test                                                              # cargo test
npm install && npm run build                                          # installer in dist-rust```

Windows only for now; macOS and Linux builds have not been tried. Release notes are in [CHANGELOG.md](CHANGELOG.md).

## Contributing

Pull requests are not being accepted yet while the app is still changing quickly. Bug reports and feature requests are welcome as [issues](https://github.com/Fablestarexpanse/PromptWaffle/issues).

## Support

If PromptWaffle is useful to you, you can support it on Ko-fi, star the repository, or tell other creators about it.

[![ko-fi](https://storage.ko-fi.com/cdn/kofi2.png?v=3)](https://ko-fi.com/promptwaffle)

## License

[MIT](LICENSE). Versions up to and including 1.5.2 were published under AGPL-3.0.
