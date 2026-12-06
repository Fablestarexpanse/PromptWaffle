# PromptWaffle

![Version](https://img.shields.io/badge/version-2.0.0-blue.svg)
![License](https://img.shields.io/badge/license-AGPL--3.0-green.svg)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey.svg)

**Break it. Remix it. Generate better.**

PromptWaffle is a desktop application for managing, organizing, and composing AI prompts. Since 2.0 it is a native Rust app (Dioxus); it provides an intuitive visual interface for creating complex prompts from reusable components with drag-and-drop functionality.

## 📸 Screenshots

### Main Interface

![PromptWaffle Main Interface](screenshots/main-interface.png)

_The main interface showing snippet cards, image thumbnails, and compiled prompt output with color-coded organization. Features drag-and-drop composition, live image preview, and real-time prompt compilation._

### Wildcard Studio

![Wildcard Studio Interface](screenshots/wildcard-studio.png)

_The Wildcard Studio interface for dynamic prompt building. Create complex prompts using profiles and wildcard categories with dice-based randomization and real-time prompt assembly._

### Character Builder

![Character Builder Interface](screenshots/character-builder.png)

_The Character Builder interface for creating detailed character descriptions. Build comprehensive character profiles with reference images, customizable attributes, and automatic prompt generation._

📖 **[User guide (wiki)](https://github.com/Fablestarexpanse/PromptWaffle/wiki)**: how each part works, step by step.

## 🚀 Quick Start

### **Windows Installer**

Download `PromptWaffle-Setup-<version>.exe` from [Releases](https://github.com/Fablestarexpanse/PromptWaffle/releases) and run it. It installs for your user only, so no admin rights are needed, and it updates itself when a new release is published. Your snippets, boards and characters live in `%APPDATA%\promptwaffle\data\prompt-waffle`, so uninstalling or reinstalling does not touch them. If you used the older portable `.exe`, install once and your data is already there.

### **Getting Started (Build from Source)**

#### **Step 1: Install Prerequisites**

- **Rust**: install from https://rustup.rs (the stable toolchain).
- **WebView2**: built into Windows 10 and 11.
- **Node.js** (only to build the installer): https://nodejs.org/

#### **Step 2: Download PromptWaffle**

```bash
git clone https://github.com/Fablestarexpanse/PromptWaffle.git
cd PromptWaffle
```

#### **Step 3: Launch the Application**

```bash
cargo run --release --manifest-path rust/Cargo.toml -p promptwaffle
```

To build the Windows installer (`dist-rust\PromptWaffle-Setup-<version>.exe`):

```bash
npm install
npm run build
```

Tests: `npm test` (runs `cargo test`).

Or, on Windows, double-click `launch.bat`: it builds the app the first time and starts it. `update.bat` pulls the latest source and rebuilds.

#### **Step 4: First Launch Experience**

1. **Welcome Tutorial**: Complete the interactive tutorial (takes 2-3 minutes)
2. **Create Your First Snippet**: Click the "+" button in the sidebar
3. **Organize**: Create folders to organize your snippets by category
4. **Build Prompts**: Drag snippets onto boards to compose complex prompts

#### **ComfyUI: the PromptWaffle Prompt node (live prompt)**

A ComfyUI node that outputs the prompt of the board you have open, and shows it in the node as the board's colored sections. It updates as you change the board, in PromptWaffle's Workflow view and in ComfyUI in a browser alike.

**Install**

1. Double-click `install-comfyui-node.bat` in the PromptWaffle folder.
2. When asked, paste your ComfyUI folder: the one that contains `custom_nodes` (for example `C:\ComfyUI`, or `...\StabilityMatrix\Packages\ComfyUI`).
3. Restart ComfyUI.
4. In ComfyUI, add the node **PromptWaffle > PromptWaffle Prompt** and connect its `prompt` output to where your prompt text goes (for example the `text` input of a CLIP Text Encode node).

By hand instead: copy the folder `comfyui-node\promptwaffle` into ComfyUI's `custom_nodes` folder and restart ComfyUI.

`update.bat` brings an installed node up to date; restart ComfyUI after it. If ComfyUI is not at `http://127.0.0.1:8188`, set its address in PromptWaffle's Generate panel.

#### **Step 5: Generate with ComfyUI (Optional)**

With ComfyUI running, PromptWaffle can send the board's prompt to it and show the picture that comes back.

1. Run your workflow once in ComfyUI.
2. In PromptWaffle click **Generate**, check the **ComfyUI address** (default `http://127.0.0.1:8188`) and click **Use ComfyUI's last run**. That loads the workflow you just ran.
3. **Prompt goes to** picks the text input that receives the board's prompt. The PromptWaffle Prompt node is chosen when the workflow has one; otherwise the text the sampler's positive input leads to.
4. Click **Generate**. **New seed each run** changes the seed every time.

The **Workflow** tab (next to **Prompts**) shows ComfyUI's own editor inside the PromptWaffle window, with the board picker and the prompt still on screen.

The old **Send to ComfyUI** button, which wrote the prompt to a text file, is not in 2.0; use the node above or the Generate panel. More in the [wiki](https://github.com/Fablestarexpanse/PromptWaffle/wiki/ComfyUI).

---

## Features

### Snippet Management

- **Create & Edit Snippets**: Build a library of reusable prompt components with customizable text and tags
- **Hierarchical Organization**: Organize snippets in nested folders with drag-and-drop support
- **Tag System**: Categorize snippets with tags for easy discovery and filtering
- **Search Functionality**: Search snippet text and tags (Ctrl+F), or click a tag chip to filter
- **Rename & Move**: Rename folders and boards; move a snippet with **Move to folder…** or by dragging
- **Duplicate & Split**: Clone existing snippets or split selected text into new snippets
- **Import from Clipboard**: Create snippets directly from clipboard content

### Visual Board System

- **Drag-and-Drop Interface**: Visually compose prompts by dragging snippets onto boards
- **Multiple Boards**: Create and manage multiple prompt composition workspaces
- **Color Coding**: Assign colors to cards for visual organization and grouping
- **Resizable Cards**: Adjust card sizes to fit your workspace layout
- **Card Locking**: Lock cards in position to prevent accidental movement
- **Snap Cards Together**: Cards snapped into a chain make one phrase in the prompt and move as one
- **Undo & Redo**: Ctrl+Z and Ctrl+Y for changes to the board

### Advanced Composition Tools

- **Compiled Prompt Generation**: Automatically combine all board elements into a single prompt
- **Color Toggle**: Show/hide color coding in the compiled output
- **Text Selection Tools**: Select and extract portions of text for new snippets
- **Real-time Preview**: See your compiled prompt update as you modify the board
- **Save Compiled Prompts**: Export finished prompts as new reusable snippets

### Wildcard Studio

- **Dynamic Prompt Building**: Create complex prompts using wildcards and profiles
- **Profile System**: Pre-built prompt templates with customizable positive prompts
- **Wildcard Categories**: Organized folders with .txt files containing prompt variations
- **Dice Interface**: Click dice buttons to randomly select wildcard items
- **Section Organization**: Organize prompts into Top, Middle, and Bottom sections
- **Real-time Assembly**: Automatic prompt assembly with deduplication
- **Profile Creation**: Built-in tool to create custom profiles
- **Auto-refresh**: Automatically detects new wildcard files and folders
- **Seamless Integration**: Works alongside the existing snippet and board system

### Character Builder

- **Character Creation**: Build detailed character profiles with customizable attributes
- **Reference Images**: Upload and manage character reference images with automatic resizing
- **Character Library**: Organize characters with visual thumbnails and quick access
- **Automatic Prompt Generation**: Generate AI-ready character descriptions from form data
- **Character Duplication**: Clone existing characters with automatic naming conventions
- **Image Management**: Upload, update, and remove character reference images
- **Export Options**: Copy character prompts to clipboard or export as Markdown
- **Sidebar Integration**: Characters appear as special snippets in the sidebar with unique styling
- **Drag-and-Drop Support**: Drag character snippets directly onto boards for prompt composition

### Image Management

- **Reference Images**: Add reference images to boards for visual context
- **Image Thumbnails**: Automatic thumbnail generation for better performance
- **Image Viewer**: Full-size image viewing with overlay modal
- **Drag-and-Drop Support**: Easily add images to your prompt composition workspace
- **Live Image Preview**: Monitor a folder and automatically display the newest image as a live thumbnail
- **Image Controls**: Expand and remove buttons on each image thumbnail for easy management

### File Management

- **Hierarchical Folder Structure**: Organize content in nested folders
- **Drag-and-Drop Organization**: Move snippets and boards between folders
- **Sorting Options**: Sort A to Z or Z to A, by the text each row shows
- **Bulk Operations**: Collapse all folders, clear boards, and batch management
- **Context Menus**: Right-click access to edit, duplicate, and delete options
- **Board Context Menu**: Right-click on the board area for quick snippet creation, board creation, and image upload

### User Interface

- **Modern Design**: Clean, intuitive interface with dark theme
- **Expandable Sidebar**: Collapsible navigation for more workspace
- **Keyboard Shortcuts**: Quick access to common functions
- **Toast Notifications**: Real-time feedback for user actions
- **Responsive Layout**: Adapts to different screen sizes

### ComfyUI

- **PromptWaffle Prompt node**: A ComfyUI node that always holds the open board's prompt
- **Generate panel**: Send the prompt into your own workflow and see the picture in PromptWaffle
- **Workflow view**: ComfyUI's editor inside the PromptWaffle window

### Data Management

- **Local Storage**: All data stored locally for privacy and offline access
- **JSON Format**: Human-readable file format for easy backup and portability
- **Auto-save**: Changes are automatically saved to prevent data loss
- **Backup**: Back up everything to a ZIP, restore it, or verify a backup, from the app menu
- **Platform**: Windows. macOS and Linux builds of the Rust app have not been tried yet

## Release Notes

### Version 2.0.0 (Current)

- **Rewritten in Rust**: the Electron app is replaced by a native Rust app (Dioxus). Same features, same look, same data folder; the installer is about 4 MB and the window opens at once (the loading screen is gone).
- **Updates from 1.x in place**: 1.x installs get 2.0.0 through their usual update check; snippets, boards, characters, wildcards and settings carry over.
- **Many 1.x bugs fixed along the way**, among them: Wildcard Studio now finds the `wildcards/` and `profiles/` folders; reference images, the image viewer and the floating viewer window work; Export to Markdown writes the file; folder delete, folder drag-and-drop and snippet Duplicate work; the board's Active Character panel shows; settings (card and compiled colours, background, sidebar state) are saved when changed.
- **Windows only for now**: macOS and Linux builds have not been tried.
- **New since the rewrite**: a quieter, prompt-first layout; cards that snap into chains; the PromptWaffle Prompt node, Generate panel and Workflow view for ComfyUI; rename for folders and boards; Move to folder. See `CHANGELOG.md`.

### Version 1.5.2

#### Bug Fixes & Improvements

- **Character Update Fix**: Fixed issue where updating a character in the character builder would create duplicate snippet cards instead of updating the existing one
- **Path Normalization**: Improved path matching logic to handle both forward and backslashes for better cross-platform compatibility
- **Board Name Display**: Board name now displays on the canvas for better visual identification
- **Reference Image Persistence**: Reference images now persist with their boards across program restarts
- **Board Select Dropdown**: Fixed dropdown to properly show and load all available boards
- **Live Preview Expand**: Fixed expand functionality for live preview images
- **Export Markdown**: Added save dialog to choose export location for markdown files
- **Card Resizing Performance**: Optimized card resizing with requestAnimationFrame and GPU acceleration hints
- **Optimal Card Sizing**: New cards now open at optimal size based on content for better readability
- **Character Update Synchronization**: Character updates now immediately reflect on the board without requiring a reload

### Version 1.5.1

#### Major UI Overhaul

- **Premium Dark Theme**: Complete visual refresh with a modern, cohesive dark color palette.
- **Glassmorphism Design**: Added semi-transparent, blurred backgrounds to the sidebar and panels for depth and visual hierarchy.
- **Streamlined Interface**: Removed heavy borders and boxes for a cleaner, more open layout.
- **New Logo**: Replaced the old PNG logo with a crisp, vibrant SVG logo that scales perfectly.
- **Enhanced Interactions**: Added subtle glow effects and smooth transitions to buttons, inputs, and cards.
- **Polished Typography**: Improved readability with better spacing and font weights.

#### Improvements

- **Board Card Styling**: Cards now feature a subtle gradient overlay that respects custom colors while adding depth.
- **Sidebar Readability**: Increased spacing in the folder tree for easier navigation.
- **Input Standardization**: Consistent styling for all text inputs and search bars.

#### Security & Stability

- **Electron Launch Fix**: Resolved compatibility issues with Node.js v22 environments.
- **Security Hardening**: Continued improvements to input validation and path handling.

### Version 1.4.2

#### Security & Optimization

- **Critical Security Fixes**: Implemented comprehensive input validation and path sanitization across all file system operations to prevent directory traversal and other vulnerabilities.
- **Launch Stability**: Resolved startup issues related to environment variables and initialization timing.
- **Performance Improvements**: Refactored application initialization for faster and more reliable startup.
- **Code Cleanup**: Removed debug code and optimized IPC handlers for better security and performance.
- **Dependency Updates**: Updated core dependencies for improved stability and security.

### Version 1.4.0

#### New Features

- **Character Builder**: Comprehensive character creation and management system
  - Character profile creation with customizable attributes (name, gender, age, hair, eyes, clothing, style, personality, genitals, tags)
  - Reference image upload and management with automatic resizing and optimization
  - Character library with visual thumbnails and organized display
  - Automatic AI-ready prompt generation from character data
  - Character duplication with intelligent naming conventions (e.g., Character_01, Character_02)
  - Image management with upload, update, and removal capabilities
  - Export options including clipboard copy and Markdown export
  - Sidebar integration as special character snippets with unique styling
  - Drag-and-drop support for adding characters to boards
  - Styled confirmation modals for all delete operations

#### Improvements

- **Unified Confirmation System**: Replaced all browser confirm() dialogs with styled, centered modals
- **Enhanced User Experience**: No more typing "delete" - simple click-to-confirm interface
- **Consistent Styling**: All confirmation dialogs now match the application's design language
- **Better Image Handling**: Improved character image switching and display
- **Character Management**: Enhanced character library with better organization and visual feedback

#### Bug Fixes

- Fixed character image switching to properly clear and display correct images
- Resolved duplicate character creation issues
- Fixed character deletion to properly remove from all locations (file system, AppState, sidebar)
- Improved character duplication to create independent image copies
- Enhanced character validation to prevent empty character creation

#### Technical

- **Global Confirmation Modal**: Reusable confirmation system for consistent user experience
- **Character Data Format**: Standardized character storage with snippet compatibility
- **Image Management**: Enhanced image handling with proper file system operations
- **State Management**: Improved AppState synchronization for character operations

### Version 1.3.1

#### New Features

- **Wildcard Studio**: Revolutionary dynamic prompt building system
  - Profile-based prompt templates with customizable positive prompts
  - Folder-based wildcard system with .txt files for easy customization
  - Dice button interface for randomizing wildcard selections
  - Section-based prompt organization (Top, Middle, Bottom)
  - Real-time prompt assembly with automatic deduplication
  - Profile creation tool integrated into the interface
  - Auto-refresh system that detects new wildcard files and folders
  - Seamless integration with existing snippet system

#### Improvements

- **Loading Screen**: Updated with new waffle-themed loading image
- **Tutorial System**: Enhanced with Wildcard Studio introduction and improved explanations
- **UI Improvements**: Better alignment and spacing throughout the application
- **Metadata Panel**: Repositioned collapse button for better accessibility

#### Bug Fixes

- Fixed alignment issues in Wildcard Studio modal
- Improved input field overflow handling in save options
- Enhanced wildcard category layout and spacing
- Fixed horizontal line artifacts in profile creation form
- Improved section selector styling and positioning

#### Technical

- **File Structure**: New `wildcards/` and `profiles/` folders for user customization
- **Profile System**: JSON and TXT file support for profile definitions
- **Wildcard System**: Category-based organization with individual .txt files
- **Auto-Detection**: Real-time scanning for new wildcard categories and files

### Version 1.2.2

#### New Features

- **Board Context Menu**: Right-click on the board area to access quick actions
  - Create New Snippet: Opens snippet creation modal and automatically adds the snippet to the current board
  - Create from Clipboard: Creates a snippet from clipboard content and adds it to the board
  - Create New Board: Opens board creation modal
  - Add Reference Image: Opens image upload dialog
- **Automatic Board Integration**: Newly created snippets from context menu are automatically added to the current board
- **Live Image Preview System**: Monitor a folder and automatically display the newest image as a live thumbnail with "LIVE" badge
- **Enhanced Image Management**: Expand and remove buttons on image thumbnails for better control
- **Floating Image Viewer**: Resizable floating window for viewing live preview images (removed in favor of modal)
- **Improved Image Handling**: Better path handling and error management for image loading

#### Improvements

- **Security Enhancements**: Proper Content Security Policy compliance for external API calls
- **Sidebar Active Board Highlighting**: Clear visual indication of the currently active board
- **Folder Sorting and Management**: Improved folder collapse/expand functionality with bulk operations
- **Deletion Safety**: Protected default boards from accidental deletion
- **Confirmation Modals**: Added confirmation dialogs for destructive actions like clearing boards
- **UI Polish**: Removed debug borders and improved overall visual consistency

#### Bug Fixes

- Fixed snippet background color chooser opening board color picker instead
- Fixed board background color picker not setting colors properly
- Fixed right-click "delete snippet" in sidebar not working
- Fixed board context menu not appearing when right-clicking on board area
- Fixed duplicate live preview thumbnails when switching boards
- Resolved image path issues with proper IPC handling
- Fixed flickering issues with live preview updates
- Corrected image expand functionality to show current images instead of previous ones
- Fixed thumbnail persistence across application restarts
- Fixed drag and drop functionality for snippets between folders
- Fixed folder tree closing during drag operations

#### Production Improvements

- **Enhanced Error Recovery**: Graceful error handling with user-friendly messages
- **Performance Optimization**: Efficient handling of large files and batch operations
- **Reduced Logging**: Production-optimized logging with development-only verbose output
- **Security Enhancements**: Path sanitization and input validation
- **Testing Framework**: Comprehensive test suite for critical application paths

### Version 1.1.0-beta.1

#### New Features

- **Image Management System**: Add reference images to boards with thumbnail generation and full-size viewing
- **Advanced Folder Organization**: Better nested folder structure with improved drag-and-drop functionality
- **Card Locking System**: Lock cards in position to prevent accidental movement during board composition
- **Color Toggle in Compiled Output**: Option to show/hide color coding in the final compiled prompt
- **Bulk Operations**: Collapse all folders and clear board functionality for better workspace management

#### Improvements

- **Performance Optimization**: Faster loading times and smoother drag-and-drop interactions
- **UI Enhancements**: Improved visual feedback and toast notifications
- **Search Functionality**: Enhanced tag-based search with better filtering options
- **Keyboard Shortcuts**: Additional shortcuts for improved workflow efficiency

#### Bug Fixes

- Fixed card resizing issues on different screen resolutions
- Resolved folder nesting depth limitations
- Fixed clipboard import functionality
- Corrected auto-save timing issues

### Version 1.1.0-beta

#### New Features

- **Visual Board System**: Drag-and-drop interface for composing prompts
- **Color Coding**: Assign colors to cards for visual organization
- **Resizable Cards**: Adjust card sizes to fit workspace layout
- **Real-time Preview**: See compiled prompt update as you modify the board

#### Improvements

- **Enhanced Snippet Management**: Better organization with hierarchical folders
- **Improved Tag System**: More intuitive tagging and filtering
- **Better File Management**: Enhanced drag-and-drop organization

### Version 1.0.0-beta

#### Initial Release Features

- **Snippet Management**: Create and edit reusable prompt components
- **Tag System**: Categorize snippets with tags for easy discovery
- **Search Functionality**: Search snippet text and tags (Ctrl+F), or click a tag chip to filter
- **Rename & Move**: Rename folders and boards; move a snippet with **Move to folder…** or by dragging
- **Duplicate & Split**: Clone existing snippets or split selected text
- **Import from Clipboard**: Create snippets directly from clipboard content
- **Compiled Prompt Generation**: Automatically combine board elements
- **Local Storage**: All data stored locally for privacy
- **Cross-platform Support**: Works on Windows, macOS, and Linux

---

## 🔗 ComfyUI Integration

See [Step 5](#step-5-generate-with-comfyui-optional) and the PromptWaffle Prompt node above, or the [ComfyUI page of the wiki](https://github.com/Fablestarexpanse/PromptWaffle/wiki/ComfyUI).

## Getting Started

1. **Create Your First Snippet**: Click the "+" button in the sidebar or right-click on the board
2. **Try Character Builder**: Click the "Character Builder" button to create detailed character profiles
3. **Try Wildcard Studio**: Click the "Wildcard Studio" button to create dynamic prompts with wildcards
4. **Organize with Folders**: Create folders to organize snippets by category (characters, styles, etc.)
5. **Build a Prompt**: Drag snippets onto the board to compose your prompt
6. **Add Visual Context**: Use "Add image" for reference images or "Watch folder" for live preview
7. **Customize Layout**: Resize, color-code, and arrange cards as needed
8. **Export Results**: Copy the compiled prompt or save it as a new snippet

### Workflow Example

1. **Create Characters**: Use the Character Builder to create detailed character profiles with reference images
2. **Use Wildcard Studio**: Select a profile and roll wildcards for dynamic prompt generation
3. Create style and technique snippets
4. Create environment and lighting snippets
5. Drag character snippets and other components onto a board
6. Add reference images for visual context
7. Set up live preview to monitor AI generation output
8. Arrange and color-code for clarity
9. Copy the compiled result for use in AI tools

## Use Cases

- **AI Art Generation**: Compose complex prompts for Stable Diffusion, DALL-E, Midjourney with live image preview
- **Creative Writing**: Build character descriptions, world-building elements
- **Content Creation**: Organize and reuse marketing copy, social media content
- **Research**: Collect and organize information snippets with tagging
- **Template Management**: Create reusable templates for various projects

## Privacy & Security

- **Offline First**: All data stored locally, no cloud dependency
- **No Telemetry**: No data collection or tracking
- **Open Source**: Transparent codebase for security review
- **Local Control**: You own and control all your data

## License

This project is licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)**.

### What this means:

- **Open Source**: The source code is freely available and can be modified
- **Copyleft**: Any derivative works must also be licensed under AGPL-3.0
- **Network Use**: If you run a modified version on a server, you must provide the source code to users
- **Commercial Use**: You can use this software commercially, but must comply with the license terms

### Key Requirements:

1. **Source Code**: Any modifications must be made available to users
2. **License Notice**: Include the original license and copyright notices
3. **Network Access**: If providing network access to the software, users must be able to download the source
4. **Attribution**: Credit the original authors

For the full license text, see the [LICENSE](LICENSE) file in this repository.

**Note**: This is a strong copyleft license that ensures the software and its derivatives remain open source.

## Contributing

Thank you for your interest in contributing to PromptWaffle Prompt Manager! As this project is currently in its early stages and undergoing rapid development and refactoring, we are temporarily not accepting pull requests.

However, your feedback and ideas are extremely valuable to us:

- **🐛 Please feel free to open issues for any bugs you encounter**
- **💡 Submit feature requests through GitHub issues**
- **📝 Share your suggestions for improvements**

We appreciate your understanding and look forward to potentially accepting code contributions once the project architecture stabilizes.

## Support

If you find PromptWaffle useful, consider supporting its development through Ko-fi. Your support helps keep the project active and enables new features!

[![ko-fi](https://storage.ko-fi.com/cdn/kofi2.png?v=3)](https://ko-fi.com/promptwaffle)

**Other ways to support:**

- ⭐ **Star the repository** on GitHub
- 🐛 **Report bugs** and suggest features
- 📢 **Share** PromptWaffle with other creators

## Roadmap

Planned features for upcoming releases of PromptWaffle:

### Visual Feedback and Workflow

- [x] Allow users to set a custom image folder (e.g., ComfyUI or other AI output) to auto-display the most recent image inside the prompt writer for real-time visual reference.

### Prompt Intelligence

- [ ] Track which LoRAs are used per prompt and display them inline.
- [ ] Add LoRA selection and insertion tools directly to the prompt builder.
- [ ] Add image metadata extraction for AI-generated images (e.g., LoRA, CFG, seed, model).
- [ ] Implement prompt metadata extraction from image files.

### Snippet and Board System

- [ ] Expand nesting options for snippets and board elements.
- [ ] Enable drag-and-drop reordering of nested components.
- [ ] Improve UI clarity when working with deeply nested structures.

### Export and Integration

- [ ] Add more export options (e.g., Midjourney, ComfyUI, Flux, clipboard JSON).
- [ ] Define export presets for different AI platforms.

### User Experience and UI

- [ ] Clean up the overall UI for better readability and structure.
- [ ] Refine layout and theming for a more focused editing experience.

---

This roadmap will evolve over time. Feedback and feature suggestions are welcome.

---

_PromptWaffle - Making AI prompt creation more organized, visual, and efficient._
