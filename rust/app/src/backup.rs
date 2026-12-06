//! Export Data, Import Data and Verify Backup (src/utils/export-import.js,
//! src/events/eventListeners.js, electron/ipc/backup.js), and the Ko-fi link.

use crate::ui::{Modal, Pending, Ui};
use dioxus::prelude::*;
use pw_core::backup;
use std::path::PathBuf;

/// Which file dialog to show.
enum Dialog {
    Save { title: &'static str, name: String },
    Open { title: &'static str },
}

/// A ZIP file dialog's answer (None: cancelled). With `PW_TEST_DIALOG_FILE`
/// set, the answer is that file's text instead (empty: cancelled), so the
/// parity scripts can get past a native dialog CDP cannot reach.
async fn ask(dialog: Dialog) -> Option<PathBuf> {
    if let Some(answer) = std::env::var_os("PW_TEST_DIALOG_FILE") {
        let text = std::fs::read_to_string(answer).unwrap_or_default();
        return (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()));
    }
    let d = rfd::AsyncFileDialog::new().add_filter("ZIP Archive", &["zip"]);
    let file = match dialog {
        Dialog::Save { title, name } => d.set_title(title).set_file_name(name).save_file().await,
        Dialog::Open { title } => d.set_title(title).pick_file().await,
    };
    file.map(|f| f.path().to_path_buf())
}

/// A result shown in the app's own dialog, not the webview's alert().
fn notice(mut ui: Ui, title: &str, message: String) {
    ui.modal.set(Modal::Confirm {
        title: title.into(),
        message,
        confirm: "OK".into(),
        action: Pending::Nothing,
    });
}

/// exportAllData. Electron also toasts "Export failed: Unknown error" when
/// the save dialog is cancelled; Rust says nothing.
pub fn export(mut ui: Ui) {
    ui.toast("info", "Preparing export…");
    spawn(async move {
        let now = pw_core::store::now_ms();
        let dialog = Dialog::Save {
            title: "Export PromptWaffle Data",
            name: backup::file_name(now),
        };
        let Some(out) = ask(dialog).await else {
            return;
        };
        let data = ui.data.peek().clone();
        match backup::export(&data, &out, now, env!("CARGO_PKG_VERSION")) {
            Ok(()) => {
                let name = out.file_name().unwrap_or_default().to_string_lossy();
                ui.toast("success", format!("Data exported successfully to {name}"));
            }
            Err(e) => ui.toast("error", format!("Export failed: {e}")),
        }
    });
}

/// importDataBtn: confirm in the app's dialog; the import runs from there.
pub fn import(mut ui: Ui) {
    ui.modal.set(Modal::Confirm {
        title: "Import data".into(),
        message: "Importing replaces your current snippets and boards. A backup of them is made first.".into(),
        confirm: "Choose backup file".into(),
        action: Pending::ImportData,
    });
}

/// Pick the ZIP, back up and import, then offer to reload everything from
/// the data folder.
pub fn import_now(mut ui: Ui) {
    spawn(async move {
        let Some(zip) = ask(Dialog::Open {
            title: "Import PromptWaffle Data",
        })
        .await
        else {
            return;
        };
        let data = ui.data.peek().clone();
        match backup::import(&data, &zip, pw_core::store::now_ms()) {
            Ok(r) => {
                eprintln!(
                    "[pw] import: {} files; backup at {}",
                    r.files,
                    r.backup.display()
                );
                if !r.skipped.is_empty() {
                    eprintln!("[pw] import: left out {:?}", r.skipped);
                }
                ui.modal.set(Modal::Confirm {
                    title: "Data imported".into(),
                    message: "Reload now to use the imported snippets and boards.".into(),
                    confirm: "Reload".into(),
                    action: Pending::Reload,
                });
            }
            Err(e) => ui.toast("error", format!("Import failed: {e}")),
        }
    });
}

/// verifyBackupBtn.
pub fn verify(ui: Ui) {
    spawn(async move {
        let Some(zip) = ask(Dialog::Open {
            title: "Select Backup ZIP File to Verify",
        })
        .await
        else {
            return;
        };
        let v = backup::verify(&zip);
        if v.valid() {
            let lines = [
                ("Snippets", "snippets"),
                ("Boards", "boards"),
                ("Characters", "characters"),
                ("Character images", "characterImages"),
                ("Board images", "boardImages"),
                ("Profiles", "profiles"),
                ("Wildcards", "wildcards"),
            ]
            .map(|(label, key)| format!("{label}: {}", v.count(key)))
            .join("\n");
            notice(ui, "Backup verified", format!("This backup is complete.\n\n{lines}"));
        } else {
            let warnings = if v.warnings.is_empty() {
                String::new()
            } else {
                format!("\n\nWarnings:\n{}", v.warnings.join("\n"))
            };
            notice(
                ui,
                "Backup has problems",
                format!("Issues:\n{}{warnings}", v.issues.join("\n")),
            );
        }
    });
}

/// The Ko-fi link: the page in the default browser.
pub fn open_kofi() {
    open_url("https://ko-fi.com/promptwaffle");
}

fn open_url(url: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        eprintln!("[pw] could not open {url}: {e}");
    }
}

/// "Add example library": the bundled examples into this library. Files
/// already there stay as they are.
pub fn add_examples(mut ui: Ui) {
    let data = ui.data.peek().clone();
    // What is on screen goes to disk first: the boards are read back below.
    if !crate::board::save(ui) {
        return;
    }
    let (ids, names): (Vec<String>, Vec<String>) = ui
        .boards
        .peek()
        .boards
        .iter()
        .map(|b| {
            let text = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            (text("id"), text("name"))
        })
        .unzip();
    let added = pw_core::paths::add_examples(&data, &crate::bundled_dir(), &ids, &names, pw_core::store::now_ms());
    match added {
        Ok((0, _)) => ui.toast("info", "The examples are already in your library"),
        Ok((files, boards)) => {
            ui.reload();
            let loaded = pw_core::board::Boards::load(&data, &ui.tree.peek());
            ui.boards.set(loaded);
            crate::board::save(ui);
            let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
            ui.toast("success", format!("Added {} and {}", plural(files - boards, "example file"), plural(boards, "example board")));
        }
        Err(e) => ui.toast("error", format!("Could not add the examples: {e}")),
    }
}
