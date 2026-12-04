//! The data folder and first-run seeding.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Folders copied from the bundled defaults on first run.
pub const SEED_FOLDERS: [&str; 4] = ["snippets", "boards", "profiles", "wildcards"];

/// Electron's `app.getPath('userData')` for an app named "promptwaffle":
/// `%APPDATA%\promptwaffle` on Windows, `~/Library/Application Support/promptwaffle`
/// on macOS, `~/.config/promptwaffle` on Linux. `user_data_dir` overrides it,
/// like Electron's `--user-data-dir`.
pub fn user_data_dir(user_data_dir: Option<&Path>) -> io::Result<PathBuf> {
    match user_data_dir {
        Some(dir) => Ok(dir.to_path_buf()),
        None => dirs::config_dir()
            .map(|d| d.join("promptwaffle"))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no config directory")),
    }
}

/// `<userData>/data/prompt-waffle`: snippets, boards, profiles, wildcards,
/// comfyui, exports. The same folder the Electron app uses.
pub fn data_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("data").join("prompt-waffle")
}

/// First run: copy each bundled folder into `data` if it is not there yet.
/// Existing user data is never overwritten. Returns the folders it seeded.
pub fn seed_data_dir(data: &Path, bundled: &Path) -> io::Result<Vec<&'static str>> {
    fs::create_dir_all(data)?;
    let mut seeded = Vec::new();
    for folder in SEED_FOLDERS {
        let dest = data.join(folder);
        if dest.exists() {
            continue;
        }
        let src = bundled.join(folder);
        if src.is_dir() {
            copy_dir(&src, &dest)?;
            seeded.push(folder);
        } else {
            fs::create_dir_all(&dest)?;
        }
    }
    // Read on every start; packaged builds may drop the .gitkeep that holds it.
    fs::create_dir_all(data.join("snippets").join("characters"))?;
    Ok(seeded)
}

pub(crate) fn copy_dir(src: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
