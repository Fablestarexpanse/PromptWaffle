//! Check for Updates and self-update (electron/updater.js,
//! src/utils/auto-updater-ui.js): the same GitHub feed electron-updater
//! reads (see pw_core::update), the "Update Available", "Downloading
//! Update" and "Update Ready" boxes, and the installer run on Install &
//! Restart.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::update::{self as up, Latest};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// The download now wanted. Cancel and every new download move it on, so a
/// download nobody is waiting for stops at its next read.
static WANTED: AtomicU64 = AtomicU64::new(0);

/// The installer's bytes for as long as download `1` is the one wanted.
struct WhileWanted<R>(R, u64);

impl<R: std::io::Read> std::io::Read for WhileWanted<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if WANTED.load(Ordering::Relaxed) != self.1 {
            return Err(std::io::Error::other("cancelled"));
        }
        self.0.read(buf)
    }
}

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

/// The repository releases come from. In a debug build `PW_UPDATE_BASE`
/// points it elsewhere (a local test server); a release build ignores the
/// variable, so nothing set in the environment can feed it another installer.
fn repo() -> String {
    std::env::var("PW_UPDATE_BASE")
        .ok()
        .filter(|_| cfg!(debug_assertions))
        .unwrap_or_else(|| up::REPO.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent("PromptWaffle-App")
        .build()
        .into()
}

/// For the installer: no limit on the whole download (a slow link may need
/// minutes), but connecting, the response and each read must not stall.
fn download_agent() -> ureq::Agent {
    let stall = Some(std::time::Duration::from_secs(30));
    ureq::Agent::config_builder()
        .timeout_connect(stall)
        .timeout_recv_response(stall)
        .timeout_per_read(stall)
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
    // Turned off in Settings.
    if !pw_core::state::load_app_settings(&ui.data.peek()).check_updates {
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

/// Download the installer, reporting percent done; it is kept only if it
/// matches the release's sha512 and size (see `save_verified`). It stops,
/// leaving nothing behind, once `run` is no longer the download wanted.
fn download(
    tag: &str,
    latest: &Latest,
    run: u64,
    progress: tokio::sync::mpsc::UnboundedSender<f64>,
) -> Result<PathBuf, String> {
    let url = up::download_url(&repo(), tag, &latest.file);
    let mut resp = download_agent().get(&url).call().map_err(|e| e.to_string())?;
    let total = latest
        .size
        .or_else(|| resp.body().content_length())
        .unwrap_or(0);
    let reader = resp.body_mut().with_config().limit(u64::MAX).reader();
    let dir = pending_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&latest.file);
    up::save_verified(WhileWanted(reader, run), &path, latest, |written| {
        if total > 0 {
            let _ = progress.send((written as f64 / total as f64 * 100.0).min(100.0));
        }
    })?;
    Ok(path)
}

fn start_download(mut ui: Ui) {
    let Stage::Available { tag, latest } = ui.updater.peek().stage.clone() else {
        return;
    };
    ui.updater.write().stage = Stage::Downloading(0.0);
    let run = WANTED.fetch_add(1, Ordering::Relaxed) + 1;
    let wanted = move || WANTED.load(Ordering::Relaxed) == run;
    spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let version = latest.version.clone();
        let job = tokio::task::spawn_blocking(move || download(&tag, &latest, run, tx));
        while let Some(p) = rx.recv().await {
            if wanted() {
                ui.updater.write().stage = Stage::Downloading(p);
            }
        }
        let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
        // Cancelled: its box is closed already, and there is nothing to report.
        if !wanted() {
            return;
        }
        match result {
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

/// Cancel on "Downloading update": the download stops at its next read and
/// what it had saved is removed.
fn cancel_download(mut ui: Ui) {
    WANTED.fetch_add(1, Ordering::Relaxed);
    ui.updater.write().stage = Stage::None;
}

/// Escape on an update box does what its Skip, Cancel or Install Later
/// does. False when none is open.
pub fn dismiss(ui: Ui) -> bool {
    let stage = ui.updater.peek().stage.clone();
    match stage {
        Stage::None => return false,
        Stage::Downloading(_) => cancel_download(ui),
        _ => hide(ui),
    }
    true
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
    // Called from the main window's root: the floating picture viewer is a
    // window too, and closing that one is not quitting.
    let main = dioxus::desktop::window().id();
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        // Closing the window ends the app before the loop reports its end,
        // so the close request is the moment to start it.
        let quitting = match event {
            Event::LoopDestroyed => true,
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested | WindowEvent::Destroyed, .. } => {
                *window_id == main
            }
            _ => false,
        };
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
                        h3 { "Update available" }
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
                            " Download and install "
                        }
                        " "
                        button { id: "autoUpdateSkipBtn", class: "secondary-btn", onclick: move |_| hide(ui),
                            Icon { name: "x" }
                            " Skip for now "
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
                        div { class: "update-header", h3 { "Downloading update" } }
                        " "
                        div { class: "update-info",
                            p { "Downloading the latest version…" }
                            " "
                            div { class: "progress-container",
                                div { class: "progress-bar",
                                    div { id: "autoUpdateProgressBar", class: "progress-fill", style: width }
                                }
                                " "
                                p { id: "autoUpdateProgressText", "{text}" }
                            }
                        }
                        " "
                        div { class: "update-actions",
                            button { id: "autoUpdateCancelBtn", class: "secondary-btn", onclick: move |_| cancel_download(ui),
                                Icon { name: "x" }
                                " Cancel "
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
                        h3 { "Update ready" }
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
                            " Install and restart "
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

#[cfg(test)]
mod tests {
    /// The real download against a feed at `PW_UPDATE_BASE` (a local server
    /// that sends the installer slowly), into `LOCALAPPDATA`. Run by hand,
    /// with both set to test values:
    /// `cargo test -p promptwaffle downloads_from_the_feed -- --ignored`.
    #[test]
    #[ignore = "needs a test feed at PW_UPDATE_BASE"]
    fn downloads_from_the_feed() {
        let (tag, latest) = super::fetch().unwrap().expect("the feed has a latest.yml");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let started = std::time::Instant::now();
        let run = super::WANTED.load(std::sync::atomic::Ordering::Relaxed);
        let path = super::download(&tag, &latest, run, tx).unwrap();
        let mut last = 0.0;
        while let Ok(percent) = rx.try_recv() {
            last = percent;
        }
        println!("saved {} in {:?}, progress ended at {last}%", path.display(), started.elapsed());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), latest.size.unwrap());
        assert_eq!(last, 100.0);
    }

    #[test]
    fn a_cancelled_download_stops_and_leaves_no_file() {
        use std::sync::atomic::Ordering;
        let dir = std::env::temp_dir().join(format!("pw-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let to = dir.join("Setup.exe");
        let latest = pw_core::update::Latest { version: "9.9.9".into(), file: "Setup.exe".into(), sha512: String::new(), size: None };
        // Cancel moves WANTED on, so this download's number is no longer it.
        let run = super::WANTED.fetch_add(1, Ordering::Relaxed);
        let result = pw_core::update::save_verified(super::WhileWanted(&b"installer"[..], run), &to, &latest, |_| {});
        assert_eq!(result.unwrap_err(), "cancelled");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
