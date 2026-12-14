# Getting Started

## Install

There is no installer for 2.x yet; it runs from source. Install Rust from https://rustup.rs and Git from https://git-scm.com, then:

```
git clone https://github.com/Fablestarexpanse/PromptWaffle.git
```

Double-click `launch.bat` in the PromptWaffle folder. The first run builds the app, which takes a few minutes; later runs rebuild only if the code in the folder changed. If a build fails and an earlier one is there, `launch.bat` offers to start the earlier one. PromptWaffle needs Rust 1.89 or newer: if the build says a newer Rust is needed, run `rustup update`. To update later, close PromptWaffle and double-click `update.bat`: it pulls the latest source and rebuilds. PromptWaffle never looks for a new version or installs one by itself.

Your data is kept outside that folder: see [Data and Backup](Data-and-Backup).

## The window

- **Library** (left): search box, tag chips, your boards, then your snippets in folders. Snippets outside any folder are listed under "Not in a folder".
- **Toolbar** (top): Prompts / Comic / Workflow switch, New board, the board picker, Clear, Characters, Wildcards, Add image, Watch folder, Assistant, View. On the Prompts board the Generate panel is on the right.
- **Board** (middle): the cards of the board you have open.
- **Prompt** (bottom): the text the board makes, with Copy.

## First prompt

1. Click **+** next to the search box (or press Ctrl+N), type a piece of prompt text, add tags if you like, and save. The snippet is created and added to the board.
2. Make a few more.
3. Arrange the cards. The prompt at the bottom follows the cards' numbers.
4. Click **Copy** (Ctrl+Shift+C).

A new library starts with examples to take apart: about thirty snippets in six folders (Subjects, Places, Lighting, Camera, Style, Finishing), four boards built from them (Night portrait, Forest landscape, Storybook fox, Food photo), four characters in the Character Builder and filled-in wildcard lists. They are ordinary files: edit, rename or delete any of them. A library from before the examples can get them with **Add example library** in the app menu (the ⋯ beside the PromptWaffle name); nothing already in the library is changed.

**Settings…** in the app menu (⋯ at the top of the library) gathers the choices in one place: the ComfyUI address, the Assistant with every model server it can reach and their models, the page format a new comic starts on, where your data is kept, backups, and the version you are running.

The first start offers a short tour. **Restart tour** in the app menu (⋯ at the top of the library) runs it again. The Comic view has its own tour: see [Comic Pages](Comic-Pages).
