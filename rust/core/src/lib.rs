//! PromptWaffle data layer: where data lives, what the files look like, and
//! the sidebar tree built from them. Reads and writes the same folder and the
//! same JSON as the Electron app, so both can run against one data folder.

pub mod assistant;
pub mod backup;
pub mod board;
pub mod characters;
pub mod color;
pub mod comfy;
pub mod comic;
pub mod comic_book;
pub mod comic_projects;
pub mod comic_script;
pub mod comic_styles;
pub mod images;
pub mod model;
pub mod paths;
pub mod state;
pub mod store;
pub mod style_library;
pub mod tree;
pub mod txt;
pub mod wildcards;
