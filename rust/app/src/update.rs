//! Check for Updates and self-update (electron/updater.js,
//! src/utils/auto-updater-ui.js): the same GitHub feed electron-updater
//! reads (see pw_core::update), the "Update Available", "Downloading
//! Update" and "Update Ready" boxes, and the installer run on Install &
//! Restart.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::update::{self as up, Latest};
use std::io::Read;
use std::path::PathBuf;

#[derive(Clone, Default, PartialEq)]
pub enum Stage {
    #[default]
    None,
    /// "Update Available": the release's tag and latest.yml.
    Available { tag: String, latest: Latest },
    /// "Downloading Update", percent done.
    Downloading(f64),
    /// "Update Ready": the verified installer.
    Ready { version: String, installer: PathBuf },
}

#[derive(Clone, Default, PartialEq)]
pub struct Updater {
    /// A check is running (the button shows `loading` and is disabled).
    pub checking: bool,
    pub stage: Stage,
    /// The installer to run when the app quits (Install Later).
    pub on_quit: Option<PathBuf>,
}

/// The repository releases come from; `PW_UPDATE_BASE` points it elsewhere
/// (the parity script's local server).
fn repo() -> String {
    std::env::var("PW_UPDATE_BASE").unwrap_or_else(|_| up::REPO.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent("PromptWaffle-App")
        .build()
        .into()
}

/// The newest release and its latest.yml; None when that release has no
/// latest.yml (no installer published, as for 1.5.1).
fn fetch() -> Result<Option<(String, Latest)>, String> {
    let agent = agent();
    let repo = repo();
    let json = agent
        .get(&up::latest_url(&repo))
        .header("Accept", "application/json")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| e.to_string())?;
    let tag = up::tag_name(&json)?;
    let yml = match agent
        .get(&up::download_url(&repo, &tag, "latest.yml"))
        .call()
    {
        Ok(mut r) => r.body_mut().read_to_string().map_err(|e| e.to_string())?,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    Ok(Some((tag, up::parse_latest(&yml)?)))
}

/// The button (`quiet` false) or the startup check (`quiet` true: only an
/// available update is shown; Electron also toasts "You are running the
/// latest version!" at every start).
pub fn check(mut ui: Ui, quiet: bool) {
    if ui.updater.peek().checking {
        return;
    }
    ui.updater.write().checking = true;
    spawn(async move {
        let result = tokio::task::spawn_blocking(fetch)
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        ui.updater.write().checking = false;
        match result {
            Ok(Some((tag, latest))) if up::is_newer(&latest.version, env!("CARGO_PKG_VERSION")) => {
                ui.updater.write().stage = Stage::Available { tag, latest };
            }
            Ok(_) if !quiet => ui.toast("success", "You are running the latest version!"),
            Err(e) if !quiet => ui.toast("error", format!("Update check failed: {e}")),
            Err(e) => eprintln!("[pw] update check failed: {e}"),
            Ok(_) => {}
        }
    });
}

/// The startup check, 3 s after start as in Electron. Debug builds skip it
/// (Electron skips it when not packaged) unless `PW_UPDATE_BASE` is set.
pub fn check_at_start(ui: Ui) {
    if cfg!(debug_assertions) && std::env::var_os("PW_UPDATE_BASE").is_none() {
        return;
    }
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        check(ui, true);
    });
}

/// Where the installer is saved (electron-updater keeps it in
/// %LOCALAPPDATA%\promptwaffle-updater\pending).
fn pending_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("promptwaffle-updater")
        .join("pending")
}

/// Download the installer, reporting percent done, and check its sha512.
fn download(
    tag: &str,
    latest: &Latest,
    progress: tokio::sync::mpsc::UnboundedSender<f64>,
) -> Result<PathBuf, String> {
    let url = up::download_url(&repo(), tag, &latest.file);
    let mut resp = agent().get(&url).call().map_err(|e| e.to_string())?;
    let total = latest
        .size
        .or_else(|| resp.body().content_length())
        .unwrap_or(0);
    let mut reader = resp.body_mut().with_config().limit(u64::MAX).reader();
    let mut bytes = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if total > 0 {
            let _ = progress.send((bytes.len() as f64 / total as f64 * 100.0).min(100.0));
        }
    }
    if up::sha512(&bytes) != latest.sha512 {
        return Err("sha512 checksum mismatch".into());
    }
    let dir = pending_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&latest.file);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

fn start_download(mut ui: Ui) {
    let Stage::Available { tag, latest } = ui.updater.peek().stage.clone() else {
        return;
    };
    ui.updater.write().stage = Stage::Downloading(0.0);
    spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let version = latest.version.clone();
        let job = tokio::task::spawn_blocking(move || download(&tag, &latest, tx));
        while let Some(p) = rx.recv().await {
            ui.updater.write().stage = Stage::Downloading(p);
        }
        match job.await.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(installer) => ui.updater.write().stage = Stage::Ready { version, installer },
            Err(e) => {
                ui.toast("error", format!("Download failed: {e}"));
                ui.updater.write().stage = Stage::None;
            }
        }
    });
}

/// Install & Restart: start the installer as electron-updater does
/// (`--updated`, not silent, `--force-run` to start the app again) and quit.
fn install(mut ui: Ui) {
    let Stage::Ready { installer, .. } = ui.updater.peek().stage.clone() else {
        return;
    };
    match std::process::Command::new(&installer)
        .args(["--updated", "--force-run"])
        .spawn()
    {
        Ok(_) => std::process::exit(0),
        Err(e) => ui.toast("error", format!("Install failed: {e}")),
    }
}

fn hide(mut ui: Ui) {
    let mut u = ui.updater.write();
    // Install Later: electron-updater's autoInstallOnAppQuit installs it,
    // silently, when the app quits.
    if let Stage::Ready { installer, .. } = &u.stage {
        u.on_quit = Some(installer.clone());
    }
    u.stage = Stage::None;
}

/// Runs a downloaded update left for later when the app quits.
pub fn use_install_on_quit(mut ui: Ui) {
    use dioxus::desktop::tao::event::{Event, WindowEvent};
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        // Closing the window ends the app before the loop reports its end,
        // so the close request is the moment to start it.
        let quitting = matches!(
            event,
            Event::LoopDestroyed
                | Event::WindowEvent {
                    event: WindowEvent::CloseRequested | WindowEvent::Destroyed,
                    ..
                }
        );
        if !quitting {
            return;
        }
        let Some(installer) = ui.updater.write().on_quit.take() else {
            return;
        };
        if let Err(e) = std::process::Command::new(&installer)
            .args(["--updated", "/S"])
            .spawn()
        {
            eprintln!("[pw] could not start {}: {e}", installer.display());
        }
    });
}

/// The three boxes, as auto-updater-ui.js builds them.
#[component]
pub fn UpdateModals() -> Element {
    let ui = use_context::<Ui>();
    let stage = ui.updater.read().stage.clone();
    match stage {
        Stage::None => rsx! {},
        Stage::Available { latest, .. } => rsx! {
            div { id: "autoUpdateModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
                div { class: "modal-content update-modal-content",
                    div { class: "update-header",
                        h3 { "🔄 Update Available" }
                        " "
                        button { class: "close-btn", title: "Close", onclick: move |_| hide(ui), Icon { name: "x" } }
                    }
                    " "
                    div { class: "update-info",
                        p { id: "autoUpdateVersionInfo", "Version {latest.version} is available" }
                        " "
                        p { "Would you like to download and install it now?" }
                    }
                    " "
                    div { class: "update-actions",
                        button { id: "autoUpdateDownloadBtn", class: "primary-btn", onclick: move |_| start_download(ui),
                            Icon { name: "download" }
                            " Download & Install "
                        }
                        " "
                        button { id: "autoUpdateSkipBtn", class: "secondary-btn", onclick: move |_| hide(ui),
                            Icon { name: "x" }
                            " Skip for Now "
                        }
                    }
                }
            }
        },
        Stage::Downloading(percent) => {
            let width = format!("width: {percent}%;");
            let text = format!("Downloading... {}%", percent.round());
            rsx! {
                div { id: "autoUpdateDownloadModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
                    div { class: "modal-content update-modal-content",
                        div { class: "update-header", h3 { "📥 Downloading Update" } }
                        " "
                        div { class: "update-info",
                            p { "Downloading the latest version..." }
                            " "
                            div { class: "progress-container",
                                div { class: "progress-bar",
                                    div { id: "autoUpdateProgressBar", class: "progress-fill", style: width }
                                }
                                " "
                                p { id: "autoUpdateProgressText", "{text}" }
                            }
                        }
                    }
                }
            }
        }
        Stage::Ready { version, .. } => rsx! {
            div { id: "autoUpdateInstallModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
                div { class: "modal-content update-modal-content",
                    div { class: "update-header",
                        h3 { "✅ Update Ready" }
                        " "
                        button { class: "close-btn", title: "Close", onclick: move |_| hide(ui), Icon { name: "x" } }
                    }
                    " "
                    div { class: "update-info",
                        p { id: "autoUpdateInstallVersionInfo", "Version {version} is ready to install" }
                        " "
                        p { "The application will restart to complete the installation." }
                    }
                    " "
                    div { class: "update-actions",
                        button { id: "autoUpdateInstallBtn", class: "primary-btn", onclick: move |_| install(ui),
                            Icon { name: "refresh-cw" }
                            " Install & Restart "
                        }
                        " "
                        button { id: "autoUpdateLaterBtn", class: "secondary-btn", onclick: move |_| hide(ui),
                            Icon { name: "clock" }
                            " Install Later "
                        }
                    }
                }
            }
        },
    }
}
