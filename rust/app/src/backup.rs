//! Export Data, Import Data and Verify Backup (src/utils/export-import.js,
//! src/events/eventListeners.js, electron/ipc/backup.js), and the Ko-fi link.

use crate::ui::Ui;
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

/// `confirm(message)` in the page, as Electron asks.
async fn confirm(message: &str) -> bool {
    let js = format!(
        "return confirm({})",
        serde_json::to_string(message).unwrap_or_default()
    );
    document::eval(&js).join::<bool>().await.unwrap_or(false)
}

async fn alert(message: &str) {
    let js = format!(
        "alert({}); return true",
        serde_json::to_string(message).unwrap_or_default()
    );
    let _ = document::eval(&js).join::<bool>().await;
}

/// exportAllData. Electron also toasts "Export failed: Unknown error" when
/// the save dialog is cancelled; Rust says nothing.
pub fn export(mut ui: Ui) {
    ui.toast("info", "Preparing export...");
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

/// importDataBtn: confirm, pick the ZIP, back up and import, then offer to
/// reload everything from the data folder.
pub fn import(mut ui: Ui) {
    let restart = consume_context::<crate::Restart>();
    spawn(async move {
        if !confirm("Importing data will replace your current data. A backup will be created automatically. Continue?").await {
            return;
        }
        ui.toast("info", "Selecting import file...");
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
                ui.toast(
                    "success",
                    "Data imported successfully. Please restart the application.",
                );
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                if confirm("Data imported successfully. Restart application to load imported data?")
                    .await
                {
                    let mut generation = restart.0;
                    generation += 1;
                }
            }
            Err(e) => ui.toast("error", format!("Import failed: {e}")),
        }
    });
}

/// verifyBackupBtn.
pub fn verify(mut ui: Ui) {
    spawn(async move {
        let Some(zip) = ask(Dialog::Open {
            title: "Select Backup ZIP File to Verify",
        })
        .await
        else {
            return;
        };
        ui.toast("info", "Verifying backup...");
        // Let the toast draw before the alert blocks the page (Electron's
        // IPC round trip gives it the same moment).
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let v = backup::verify(&zip);
        if v.valid() {
            ui.toast("success", "Backup verification passed!");
            let lines = [
                ("Snippets", "snippets"),
                ("Boards", "boards"),
                ("Characters", "characters"),
                ("Character Images", "characterImages"),
                ("Board Images", "boardImages"),
                ("Profiles", "profiles"),
                ("Wildcards", "wildcards"),
            ]
            .map(|(label, key)| format!("- {label}: {}", v.count(key)))
            .join("\n");
            alert(&format!("Backup Verification Passed!\n\nSummary:\n{lines}")).await;
        } else {
            ui.toast(
                "error",
                format!("Backup verification found {} issue(s)", v.issues.len()),
            );
            let warnings = if v.warnings.is_empty() {
                String::new()
            } else {
                format!("\n\nWarnings:\n{}", v.warnings.join("\n"))
            };
            alert(&format!(
                "Backup Verification Failed!\n\nIssues:\n{}{warnings}",
                v.issues.join("\n")
            ))
            .await;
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
