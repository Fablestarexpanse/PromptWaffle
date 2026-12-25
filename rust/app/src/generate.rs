//! The Generate panel: queue the board's prompt in ComfyUI through its HTTP
//! API and show the pictures that come back (pw_core::comfy has the rules).
//! The workflow is the one ComfyUI last ran, taken from its history, so a
//! workflow built in ComfyUI's editor needs no export.

use crate::icons::Icon;
use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use pw_core::comfy::{self, Run, SeedMode, Settings, Target};
use serde_json::{json, Map, Value};
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A run's sampler steps, as ComfyUI's own page shows them (12/30). ComfyUI
/// says them only over its websocket, to the client that queued the run:
/// each run is sent with its own `client`, and a thread listens for it.
/// Nothing is shown when the socket cannot be opened (an https address).
pub(crate) struct StepWatch {
    pub client: String,
    steps: Arc<Mutex<Option<(u64, u64)>>>,
    stop: Arc<AtomicBool>,
}

impl StepWatch {
    pub fn start(address: &str) -> Self {
        let client = format!("promptwaffle-{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish());
        let (steps, stop) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        let base = address.trim().trim_end_matches('/');
        if let Some(rest) = base.strip_prefix("http://") {
            let (host, url) = (rest.split('/').next().unwrap_or(rest).to_string(), format!("ws://{rest}/ws?clientId={client}"));
            let (steps, stop) = (steps.clone(), stop.clone());
            std::thread::spawn(move || watch_steps(&host, &url, &steps, &stop));
        }
        Self { client, steps, stop }
    }

    /// (step, of) of the sampler now running, once ComfyUI has said.
    pub fn steps(&self) -> Option<(u64, u64)> {
        *self.steps.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for StepWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn watch_steps(host: &str, url: &str, steps: &Mutex<Option<(u64, u64)>>, stop: &AtomicBool) {
    use std::net::ToSocketAddrs;
    let Some(at) = host.to_socket_addrs().ok().and_then(|mut a| a.next()) else { return };
    let Ok(stream) = std::net::TcpStream::connect_timeout(&at, Duration::from_secs(3)) else { return };
    // Woken each half second to see whether the run is over.
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let Ok((mut socket, _)) = tungstenite::client(url, stream) else { return };
    while !stop.load(Ordering::Relaxed) {
        match socket.read() {
            Ok(tungstenite::Message::Text(text)) => {
                let Ok(note) = serde_json::from_str::<Value>(text.as_str()) else { continue };
                if note["type"] == "progress" {
                    if let (Some(value), Some(max)) = (note["data"]["value"].as_u64(), note["data"]["max"].as_u64()) {
                        *steps.lock().unwrap_or_else(|e| e.into_inner()) = Some((value, max));
                    }
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
    }
    let _ = socket.close(None);
}

/// "step 12 of 30" once ComfyUI has said, else the seconds so far.
pub(crate) fn progress_words(steps: Option<(u64, u64)>, started: std::time::Instant) -> String {
    match steps {
        Some((step, of)) if of > 0 => format!("step {step} of {of} ({}%)", step * 100 / of),
        _ => format!("{} s", started.elapsed().as_secs()),
    }
}

/// Results kept in the panel, newest first.
const KEEP: usize = 12;

/// A generated picture and the prompt that made it.
#[derive(Clone, PartialEq)]
pub struct Shot {
    pub name: String,
    /// The picture as a data: URL.
    pub src: String,
    pub prompt: String,
    /// The seed it was made with.
    pub seed: Option<u64>,
}

pub(crate) fn random_seed() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

#[derive(Clone, PartialEq, Default)]
pub struct Gen {
    pub open: bool,
    /// Whether ComfyUI answered the last check; None before the first one.
    pub online: Option<bool>,
    pub settings: Settings,
    pub workflow: Option<Map<String, Value>>,
    /// The queue request is in flight and has not returned a run id yet.
    submitting: bool,
    /// The run is being sent (model unloaded, pictures uploaded, queued):
    /// Cancel drops it.
    sending: bool,
    /// Counts sends; Cancel moves it on so the send that was cancelled
    /// takes its run back off ComfyUI's queue when it returns.
    pub(crate) sends: u64,
    /// The id of the run being waited for.
    pub running: Option<String>,
    /// The status line and whether it is an error.
    pub status: String,
    pub failed: bool,
    pub shots: Vec<Shot>,
}

impl Gen {
    pub fn load(data: &std::path::Path) -> Gen {
        let mut settings = Settings::load(data);
        // Nothing saved yet: start on a drawn seed, not 0.
        if settings.seed == 0 && settings.seed_mode == SeedMode::Random {
            settings.seed = SeedMode::Random.next(0, random_seed());
        }
        Gen {
            settings,
            workflow: comfy::load_workflow(data),
            ..Default::default()
        }
    }

    pub fn busy(&self) -> bool {
        self.submitting || self.running.is_some()
    }

    /// Being sent or waited for: Cancel stops it.
    pub(crate) fn cancellable(&self) -> bool {
        self.sending || self.running.is_some()
    }

    pub(crate) fn workflow_label(&self) -> Option<String> {
        let workflow = self.workflow.as_ref()?;
        if let Some(name) = &self.settings.workflow_name {
            return Some(name.clone());
        }
        // Older saved graphs and queue history can lack the editor's title.
        let model = workflow.values().find_map(|node| {
            ["unet_name", "ckpt_name"].into_iter().find_map(|key| node["inputs"][key].as_str())
        });
        Some(match model.and_then(|path| path.rsplit(['/', '\\']).next()) {
            Some(file) => format!("Unnamed · {}", file.trim_end_matches(".safetensors")),
            None => "Unnamed workflow".into(),
        })
    }

    /// Where the prompt goes: the saved choice if the workflow still has
    /// it, else the workflow's positive prompt.
    pub(crate) fn target(&self) -> Option<Target> {
        let w = self.workflow.as_ref()?;
        self.settings
            .target
            .as_ref()
            .and_then(|(n, i)| comfy::targets(w).into_iter().find(|t| t.node == *n && t.input == *i))
            .or_else(|| comfy::default_target(w))
    }

}

/// ComfyUI answers refusals with a JSON body and a 4xx status, so statuses
/// are read, not turned into errors.
pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Whether ComfyUI answers at `address` right now (a few seconds at most).
fn answers(address: &str) -> bool {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .http_status_as_error(false)
        .build()
        .into();
    agent
        .get(&format!("{}/system_stats", comfy::base(address)))
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .is_ok_and(|text| serde_json::from_str::<Value>(&text).is_ok_and(|v| v["system"].is_object()))
}

/// The status lights: every ten seconds ask ComfyUI, and the Assistant's
/// model server when the Assistant is on, whether they answer, so the
/// toolbar shows it before something fails. A server on another machine is
/// only asked while the Assistant panel is open.
pub fn use_status_lights(mut ui: Ui) {
    use_future(move || async move {
        loop {
            let address = ui.gen.peek().settings.address.clone();
            let asked = address.clone();
            let online = tokio::task::spawn_blocking(move || answers(&asked)).await.unwrap_or(false);
            // Written only on a change, so the views are not drawn again every time.
            if ui.gen.peek().settings.address == address && ui.gen.peek().online != Some(online) {
                ui.gen.write().online = Some(online);
            }
            crate::assistant::check_online(ui).await;
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
    });
}

/// A status light and what it says: green answers, red does not, grey not
/// asked yet.
pub fn light(online: Option<bool>) -> Element {
    let (class, label) = match online {
        Some(true) => ("status-light on", "online"),
        Some(false) => ("status-light off", "not answering"),
        None => ("status-light", "not checked yet"),
    };
    rsx! { span { class, role: "img", aria_label: label } }
}

/// "Could not reach ComfyUI at <address>" for a connection that failed.
fn unreachable(address: &str, e: impl std::fmt::Display) -> String {
    format!("Could not reach ComfyUI at {}: {e}", comfy::base(address))
}

pub(crate) fn get_json(address: &str, path: &str) -> Result<Value, String> {
    let text = agent()
        .get(&format!("{}{path}", comfy::base(address)))
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| unreachable(address, e))?;
    serde_json::from_str(&text).map_err(|_| format!("{} did not answer as ComfyUI does", comfy::base(address)))
}

/// POST JSON; the status and the answer (Null when it is not JSON).
///
/// Every run goes to ComfyUI through here (`/prompt`), so this is where a
/// run is checked for paid partner nodes, whichever workflow it is: one
/// taken from the Workflow view, ComfyUI's last run, or a model. A run
/// with one is not sent, and neither is a run ComfyUI could not be asked
/// about.
pub(crate) fn post_json(address: &str, path: &str, body: &Value) -> Result<(u16, Value), String> {
    if path == "/prompt" {
        if let Some(workflow) = body["prompt"].as_object() {
            let paid = paid_nodes_in(address, workflow)?;
            if !paid.is_empty() {
                return Err(paid_refusal(&paid, false));
            }
        }
    }
    let mut r = agent()
        .post(&format!("{}{path}", comfy::base(address)))
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| unreachable(address, e))?;
    let status = r.status().as_u16();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// For a finished picture: up to 64 MB, from a ComfyUI that may be on
/// another computer over a slow link, so it has minutes, not seconds.
pub(crate) fn picture_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn fetch_shot(address: &str, image: &comfy::Image, prompt: &str, seed: u64) -> Option<Shot> {
    let mut r = picture_agent().get(&comfy::view_url(address, image)).call().ok()?;
    if r.status() != 200 {
        return None;
    }
    let bytes = r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().ok()?;
    Some(Shot {
        name: image.filename.clone(),
        src: format!(
            "data:{};base64,{}",
            pw_core::images::mime_for(&image.filename),
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ),
        prompt: prompt.to_string(),
        seed: Some(seed),
    })
}

fn say(mut ui: Ui, status: impl Into<String>, failed: bool) {
    let mut g = ui.gen.write();
    g.status = crate::ui::plain_error(status.into());
    g.failed = failed;
}

/// Set and save ComfyUI's address (the Generate panel and Settings); empty
/// is the default one. The status light starts over.
pub fn set_address(mut ui: Ui, typed: &str) {
    {
        let mut g = ui.gen.write();
        g.settings.address = if typed.trim().is_empty() { comfy::DEFAULT_ADDRESS.into() } else { typed.trim().to_string() };
        g.online = None;
    }
    save_settings(ui);
}

fn save_settings(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let saved = ui.gen.peek().settings.save(&data);
    if let Err(e) = saved {
        ui.toast("error", format!("Could not save the Generate settings: {e}"));
    }
}

fn set_board_dimension(ui: Ui, width: bool, value: &str) {
    let Some(value) = value.trim().parse::<u32>().ok().filter(|size| {
        (comfy::CanvasSize::MIN..=comfy::CanvasSize::MAX).contains(size)
    }) else {
        return say(ui, "Enter a whole image dimension between 16 and 16384 pixels.", true);
    };
    let current = {
        let g = ui.gen.peek();
        g.settings.board_size.or_else(|| g.workflow.as_ref().and_then(comfy::canvas_size))
    };
    let Some(mut size) = current else { return };
    if width {
        size.width = value;
    } else {
        size.height = value;
    }
    set_board_size(ui, Some(size));
}

fn set_board_size(mut ui: Ui, size: Option<comfy::CanvasSize>) {
    let Some(size) = size else {
        return say(ui, "This preset is outside the supported image size range for the current aspect ratio.", true);
    };
    let mut g = ui.gen.write();
    let Some(default_size) = g.workflow.as_ref().and_then(comfy::canvas_size) else { return };
    g.settings.board_size = (size != default_size).then_some(size);
    drop(g);
    save_settings(ui);
    say(ui, format!("Next board render size: {} × {} px.", size.width, size.height), false);
}

pub(crate) fn set_seed(mut ui: Ui, value: &str) {
    if let Ok(seed) = value.trim().parse::<u64>() {
        // Seeds are sent below 2^32 (some nodes take no more); a bigger one
        // is refused rather than quietly changed into another seed.
        if seed > u64::from(u32::MAX) {
            return say(ui, format!("A seed can be at most {}.", u32::MAX), true);
        }
        ui.gen.write().settings.seed = SeedMode::Hold.next(seed, 0);
        save_settings(ui);
    } else {
        ui.gen.write();
    }
}

pub(crate) fn set_seed_mode(mut ui: Ui, mode: SeedMode) {
    ui.gen.write().settings.seed_mode = mode;
    save_settings(ui);
}

pub(crate) fn reuse_seed(mut ui: Ui, seed: u64) {
    {
        let mut g = ui.gen.write();
        g.settings.seed = seed;
        g.settings.seed_mode = SeedMode::Hold;
    }
    save_settings(ui);
}

/// What ComfyUI said about each node class this session, by its address
/// and the class: true for a paid partner node.
static PAID_CLASSES: std::sync::Mutex<std::collections::BTreeMap<(String, String), bool>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// A node class as one piece of a URL path.
fn path_piece(text: &str) -> String {
    text.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

/// The paid partner nodes of `workflow` (they send the work to a company's
/// server and charge for it), as ComfyUI at `address` marks them. Each
/// node class is asked about once (`/object_info/{class}`, a small answer
/// even on a slow ComfyUI) and remembered for the session. An error when
/// ComfyUI did not answer. Blocking.
pub(crate) fn paid_nodes_in(address: &str, workflow: &Map<String, Value>) -> Result<Vec<String>, String> {
    let site = comfy::base(address);
    let classes: std::collections::BTreeSet<&str> = workflow.values().filter_map(|node| node["class_type"].as_str()).collect();
    let mut info = Map::new();
    for class in classes {
        let key = (site.clone(), class.to_string());
        let known = PAID_CLASSES.lock().ok().and_then(|seen| seen.get(&key).copied());
        let paid = match known {
            Some(paid) => paid,
            None => {
                let answer = get_json(address, &format!("/object_info/{}", path_piece(class)))?;
                let alone = json!({"1": {"class_type": class, "inputs": {}}});
                let paid = alone.as_object().is_some_and(|alone| !comfy::paid_nodes(&answer, alone).is_empty());
                if let Ok(mut seen) = PAID_CLASSES.lock() {
                    seen.insert(key, paid);
                }
                paid
            }
        };
        info.insert(class.to_string(), json!({"api_node": paid}));
    }
    Ok(comfy::paid_nodes(&Value::Object(info), workflow))
}

/// Why a workflow with paid nodes was not taken (`taken`) or not sent.
fn paid_refusal(paid: &[String], taken: bool) -> String {
    format!(
        "{}: it uses {}, which {} run on a paid online service and can cost money. PromptWaffle only runs workflows that work on your own computer. Replace {} in ComfyUI, then try again.",
        if taken { "This workflow was not taken" } else { "Nothing was sent" },
        paid.join(", "),
        if paid.len() == 1 { "is a partner node that would" } else { "are partner nodes that would" },
        if paid.len() == 1 { "it" } else { "them" }
    )
}

/// Refuse a workflow with paid partner nodes, for every place a workflow
/// is taken on. Ok(false)
/// when ComfyUI did not answer, so it could not be checked: it is checked
/// again before every run (see `post_json`).
pub(crate) async fn refuse_paid_nodes(address: String, workflow: Map<String, Value>) -> Result<bool, String> {
    let paid = tokio::task::spawn_blocking(move || paid_nodes_in(&address, &workflow))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match paid {
        Ok(paid) if paid.is_empty() => Ok(true),
        Ok(paid) => Err(paid_refusal(&paid, true)),
        Err(_) => Ok(false),
    }
}

/// Add to the status line that the workflow just taken could not be
/// checked for paid nodes, unless taking it failed.
fn say_unchecked(ui: Ui, checked: bool) {
    let (status, failed) = { let g = ui.gen.peek(); (g.status.clone(), g.failed) };
    if !checked && !failed {
        say(ui, format!("{status} ComfyUI did not answer, so it could not be checked for paid online nodes; that is checked again before each run."), false);
    }
}

/// Take the workflow ComfyUI last ran as the one to generate with.
fn use_last_run(ui: Ui) {
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Asking ComfyUI for its last run…", false);
    spawn(async move {
        let asked = address.clone();
        let got = tokio::task::spawn_blocking(move || get_json(&asked, "/history?max_items=1"))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        let workflow = match got.map(|h| comfy::workflow_from_history(&h)) {
            Ok(Some(w)) => w,
            Ok(None) => return say(ui, "ComfyUI has no finished run yet. Run your workflow once in ComfyUI, then try again.", true),
            Err(e) => return say(ui, e, true),
        };
        let checked = match refuse_paid_nodes(address, workflow.clone()).await {
            Ok(checked) => checked,
            Err(why) => return say(ui, why, true),
        };
        adopt(ui, workflow, None);
        say_unchecked(ui, checked);
    });
}

/// Keep `workflow` as the one to generate with.
fn adopt(mut ui: Ui, workflow: serde_json::Map<String, Value>, name: Option<String>) {
    let data = ui.data.peek().clone();
    if let Err(e) = comfy::save_workflow(&data, &workflow) {
        return say(ui, format!("Could not save the workflow: {e}"), true);
    }
    let nodes = workflow.len();
    {
        let mut g = ui.gen.write();
        g.workflow = Some(workflow);
        g.settings.workflow_name = name;
        // A new workflow has its own nodes: the old choice may not fit.
        g.settings.target = None;
        g.settings.board_size = None;
    }
    save_settings(ui);
    say(ui, format!("Workflow loaded: {nodes} nodes."), false);
}


fn short_name(file: &str) -> &str {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.strip_suffix(".safetensors").unwrap_or(name)
}

/// Make a plain text-to-image workflow for `file` and generate with it.
fn use_model(ui: Ui, family: &'static str, file: String) {
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Checking ComfyUI for the models…", false);
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let name = format!("{family} · {}", short_name(&file));
        match tokio::task::spawn_blocking(move || crate::edit_models::art_graph(&address, &file)).await {
            Ok(Ok(nodes)) => {
                adopt(ui, nodes, Some(name.clone()));
                let mut ui = ui;
                ui.gen.write().settings.target = Some(("5".into(), "value".into()));
                save_settings(ui);
                say(ui, format!("{name} is the workflow."), false);
            }
            Ok(Err(error)) => say(ui, error, true),
            Err(_) => say(ui, "Could not build the workflow.", true),
        }
    });
}


thread_local! {
    /// The Workflow view's editor, for the Generate panel to ask it things.
    static EDITOR: std::cell::RefCell<Option<std::rc::Rc<std::cell::RefCell<Option<Editor>>>>> =
        const { std::cell::RefCell::new(None) };
}

/// Asks ComfyUI's editor for the open workflow in the form /prompt takes
/// (graphToPrompt is what its own Run button uses), leaving the answer in
/// a global: the webview's script call returns a value, not a promise.
const ASK_EDITOR: &str = r#"
window.__pwApi = null;
(async () => {
  try {
    const app = window.app || (window.comfyAPI && window.comfyAPI.app && window.comfyAPI.app.app);
    if (!app || !app.graphToPrompt) { window.__pwApi = 'error: ComfyUI has not finished loading'; return; }
    const p = await app.graphToPrompt();
    const active = app.extensionManager?.workflow?.activeWorkflow;
    const name = active?.filename;
    window.__pwApi = JSON.stringify({nodes: p.output || {}, name: typeof name === 'string' ? name.trim() || null : null});
  } catch (e) { window.__pwApi = 'error: ' + (e && e.message || e); }
})();
"#;

/// Take the workflow open in the Workflow view's editor, without running
/// it: nothing has to be in ComfyUI's history.
pub(crate) fn use_open_workflow(mut ui: Ui) {
    ui.gen.write().open = true;
    let editor = || EDITOR.with(|e| e.borrow().clone()).filter(|e| e.borrow().is_some());
    if editor().is_none() {
        // The editor is made the first time the Workflow view shows.
        ui.workflow_view.set(true);
        say(ui, "Opening the Workflow view to read its workflow…", false);
    } else {
        say(ui, "Reading the workflow from the editor…", false);
    }
    spawn(async move {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        // Up to a minute: a ComfyUI page that is still loading says so, or
        // has an empty graph, and is asked again.
        for attempt in 0..60 {
            tokio::time::sleep(Duration::from_millis(if attempt == 0 { 100 } else { 1000 })).await;
            let Some(editor) = editor() else { continue };
            if let Some((view, _)) = editor.borrow().as_ref() {
                let _ = view.evaluate_script(ASK_EDITOR);
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            if let Some((view, _)) = editor.borrow().as_ref() {
                let tx = tx.clone();
                let _ = view.evaluate_script_with_callback("window.__pwApi", move |v| {
                    let _ = tx.send(v);
                });
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            // The answer comes back as JSON: null until the editor is done,
            // then a string holding the workflow (or "error: …").
            let Some(text) = rx.try_iter().filter_map(|v| serde_json::from_str::<String>(&v).ok()).last() else {
                continue;
            };
            if let Some(why) = text.strip_prefix("error: ") {
                // A page still loading has no graph yet and throws; only an
                // error that lasts is worth showing.
                if why.contains("not finished loading") || attempt < 20 {
                    continue;
                }
                return say(ui, format!("The workflow editor could not give its workflow: {why}"), true);
            }
            if let Ok(graph) = serde_json::from_str::<Value>(&text) {
                if let Some(nodes) = graph["nodes"].as_object().filter(|nodes| comfy::is_workflow(nodes)) {
                    let name = graph["name"].as_str().map(str::to_owned);
                    let address = ui.gen.peek().settings.address.clone();
                    let checked = match refuse_paid_nodes(address, nodes.clone()).await {
                        Ok(checked) => checked,
                        Err(why) => return say(ui, why, true),
                    };
                    adopt(ui, nodes.clone(), name);
                    return say_unchecked(ui, checked);
                }
            }
            // Empty while the page is still putting its graph back.
            if attempt >= 20 {
                return say(ui, "The editor has no workflow open. Load one in the Workflow view, then try again.", true);
            }
        }
        say(ui, "The workflow editor did not answer. Is ComfyUI running at this address?", true);
    });
}

/// Queue the active board's prompt through the shared Generate workflow.
fn generate_board(ui: Ui) {
    queue_prompt(ui, || crate::board::compiled_text(ui), "The board has no prompt yet. Add a snippet to it first.");
}

fn queue_prompt(mut ui: Ui, prompt: impl FnOnce() -> String, empty: &str) {
    let g = ui.gen.peek().clone();
    if g.busy() {
        return;
    }
    let (workflow, target) = {
        let (Some(workflow), Some(target)) = (g.workflow.as_ref(), g.target()) else {
            if g.workflow.is_some() {
                ui.gen.write().open = true;
                return say(ui, "PromptWaffle could not tell which text box of this workflow is the prompt. Choose it under Prompt goes to in the Generate panel.", true);
            }
            return say(ui, "Choose a workflow first. Pick a model at the top of the Generate panel, or use the one open in Workflow, or the one ComfyUI last ran.", true);
        };
        (workflow, target)
    };
    let prompt = prompt();
    if prompt.trim().is_empty() {
        return say(ui, empty, true);
    }
    let seed = g.settings.seed;
    let Some(mut prepared) = comfy::prepare(workflow, &target, &prompt, Some(seed)) else {
        return say(ui, "The workflow no longer has the node the prompt goes to. Pick another.", true);
    };
    if let Some(size) = g.settings.board_size {
        if comfy::put_canvas_size(&mut prepared, size).is_none() {
            return say(ui, "This workflow no longer has an editable image size. Reload it from ComfyUI.", true);
        }
    }
    // This run has its seed; the field moves on to the next run's.
    let send = {
        let mut state = ui.gen.write();
        state.submitting = true;
        state.sending = true;
        state.sends += 1;
        state.settings.seed = g.settings.seed_mode.next(seed, random_seed());
        state.sends
    };
    save_settings(ui);
    let address = g.settings.address.clone();
    let unload = crate::assistant::unload_before_generate(ui);
    say(ui, "Sending to ComfyUI…", false);
    // Run for the lifetime of the owning app state, even if the view closes.
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let a = address.clone();
        // Listening before the run is queued, so its first steps are heard.
        let watch = StepWatch::start(&address);
        let client = watch.client.clone();
        let sent = tokio::task::spawn_blocking(move || {
            // The language model leaves the graphics card first; if that
            // fails the picture is still made.
            if let Some((server, model)) = unload {
                let _ = crate::assistant::unload(&server, &model, Duration::from_secs(5));
            }
            post_json(&a, "/prompt", &json!({"prompt": prepared, "client_id": client}))
        })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        let queued = match sent {
            Ok((200, answer)) => match answer["prompt_id"].as_str() {
                // Queued, but with nodes ComfyUI found wrong: it would run
                // without the outputs that depend on them. Taken back.
                Some(id) if answer["node_errors"].as_object().is_some_and(|n| !n.is_empty()) => {
                    let (a, body) = (address.clone(), json!({"delete": [id]}));
                    let _ = tokio::task::spawn_blocking(move || post_json(&a, "/queue", &body)).await;
                    Err(comfy::refusal(&answer))
                }
                Some(id) => Ok(id.to_string()),
                None => Err("ComfyUI took the workflow but gave no run id.".into()),
            },
            Ok((_, answer)) => Err(comfy::refusal(&answer)),
            Err(e) => Err(e),
        };
        // Cancelled while it was being sent: a run that got queued is taken
        // back, and nothing more is said or waited for.
        if ui.gen.peek().sends != send {
            if let Ok(id) = queued {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = post_json(&address, "/queue", &json!({"delete": [&id]}));
                    let _ = post_json(&address, "/interrupt", &json!({"prompt_id": id}));
                })
                .await;
            }
            return;
        }
        let id = {
            let mut state = ui.gen.write();
            state.submitting = false;
            state.sending = false;
            match queued {
                Ok(id) => {
                    state.running = Some(id.clone());
                    id
                }
                Err(error) => {
                    drop(state);
                    return say(ui, error, true);
                }
            }
        };
        let started = std::time::Instant::now();
        // History answers that failed in a row. One slow or failed answer
        // does not end the wait: ComfyUI goes on with the run regardless.
        let mut misses = 0;
        // When it was last seen that ComfyUI still has the run.
        let mut checked = std::time::Instant::now();
        let outcome = loop {
            say(ui, format!("Generating… {}", progress_words(watch.steps(), started)), false);
            tokio::time::sleep(Duration::from_secs(1)).await;
            // Cancel clears `running`.
            if ui.gen.peek().running.as_deref() != Some(&id) {
                return;
            }
            let (a, path) = (address.clone(), format!("/history/{id}"));
            let asked = tokio::task::spawn_blocking(move || get_json(&a, &path)).await;
            if matches!(asked, Ok(Err(_))) && misses < 3 {
                misses += 1;
                continue;
            }
            misses = 0;
            match asked {
                Ok(Ok(history)) => match comfy::run_state(&history, &id) {
                    // Every five seconds, see that ComfyUI still has the run.
                    Run::Pending if checked.elapsed() >= Duration::from_secs(5) => {
                        checked = std::time::Instant::now();
                        let (a, i) = (address.clone(), id.clone());
                        let lost = tokio::task::spawn_blocking(move || {
                            let gone = |v: Result<Value, String>| v.is_ok_and(|queue| !comfy::in_queue(&queue, &i));
                            // Asked twice with the history between: a run that
                            // finished meanwhile is in neither queue answer.
                            gone(get_json(&a, "/queue"))
                                && get_json(&a, &format!("/history/{i}")).is_ok_and(|h| comfy::run_state(&h, &i) == Run::Pending)
                                && gone(get_json(&a, "/queue"))
                        })
                        .await
                        .unwrap_or(false);
                        if lost {
                            break Err("ComfyUI no longer has this run: it was restarted or its queue was cleared. Press Generate again.".to_string());
                        }
                    }
                    Run::Pending => {}
                    done => break Ok(done),
                },
                Ok(Err(e)) => break Err(e),
                Err(e) => break Err(e.to_string()),
            }
        };
        // A cancellation may have arrived while the history request was out.
        if ui.gen.peek().running.as_deref() != Some(&id) {
            return;
        }
        ui.gen.write().running = None;
        let images = match outcome {
            Ok(Run::Done(images)) => images,
            Ok(Run::Failed(why)) => return say(ui, format!("ComfyUI stopped: {why}"), true),
            Ok(Run::Pending) => return,
            Err(e) => return say(ui, e, true),
        };
        if images.is_empty() {
            return say(ui, "The run finished but made no picture. The workflow needs a Save Image or Preview Image node.", true);
        }
        ui.gen.write().submitting = true;
        say(ui, "Receiving images…", false);
        let shots: Vec<_> = tokio::task::spawn_blocking(move || {
            images.iter().filter_map(|i| fetch_shot(&address, i, &prompt, seed)).collect()
        })
        .await
        .unwrap_or_default();
        ui.gen.write().submitting = false;
        if shots.is_empty() {
            return say(ui, "The run finished but its picture could not be read from ComfyUI.", true);
        }
        let n = shots.len();
        {
            let mut g = ui.gen.write();
            g.shots.splice(0..0, shots);
            g.shots.truncate(KEEP);
        }
        say(ui, format!("Done in {} s: {n} {}.", started.elapsed().as_secs(), if n == 1 { "picture" } else { "pictures" }), false);
    });
}

/// Stop waiting, and tell ComfyUI to drop the run (queued or running).
pub(crate) fn cancel(mut ui: Ui) {
    // Still being sent (a model server or an upload is slow): let go of it
    // now; the send takes its run back off the queue when it returns.
    if ui.gen.peek().sending {
        {
            let mut g = ui.gen.write();
            g.sending = false;
            g.submitting = false;
            g.sends += 1;
        }
        return say(ui, "Cancelled.", false);
    }
    let Some(id) = ui.gen.write().running.take() else {
        return;
    };
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Cancelled.", false);
    spawn(async move {
        let _ = tokio::task::spawn_blocking(move || {
            // Still queued: taken off the queue. Running: interrupted (the
            // id keeps another client's run from being stopped).
            let _ = post_json(&address, "/queue", &json!({"delete": [id]}));
            let _ = post_json(&address, "/interrupt", &json!({"prompt_id": id}));
        })
        .await;
    });
}

#[component]
pub fn GeneratePanel() -> Element {
    let mut ui = use_context::<Ui>();
    // With `PW_TEST_SHOTS` set (image paths, `;` between them) the panel
    // starts with those as generated pictures, so what is done with a
    // picture can be tried without a ComfyUI run. As PW_TEST_DIALOG_FILE.
    use_hook(move || {
        let Some(list) = std::env::var_os("PW_TEST_SHOTS") else { return };
        for path in list.to_string_lossy().split(';').filter(|p| !p.is_empty()) {
            let file = std::path::Path::new(path);
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(src) = crate::images::file_data_url(file, &name) {
                ui.gen.write().shots.push(Shot { name, src, prompt: "a test prompt, for a test picture".into(), seed: Some(12345) });
            }
        }
    });
    // Every model ComfyUI has, by family, for the Workflow list (a hook, so
    // before any early return).
    let models = use_resource(move || {
        let address = ui.gen.read().settings.address.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                let mut list = crate::edit_models::installed(&address).unwrap_or_default();
                list.retain(|(family, _)| *family != crate::edit_models::INSTRUCT_FIBO);
                list
            }).await.unwrap_or_default()
        }
    });
    let g = ui.gen.read().clone();
    let on_board = !*ui.workflow_view.read();
    // On the Prompts board the panel stays, unless the Assistant has the
    // right side (opening Generate closes it, as before).
    if !g.open && !(on_board && !ui.assistant.read().open) {
        return rsx! {};
    }
    let model_list = models.read().clone().unwrap_or_default();
    // Runs of one family, each with the index of its first model.
    let mut model_groups: Vec<(&str, usize, Vec<&str>)> = Vec::new();
    for (index, (family, file)) in model_list.iter().enumerate() {
        match model_groups.last_mut() {
            Some((last, _, run)) if last == family => run.push(short_name(file)),
            _ => model_groups.push((family, index, vec![short_name(file)])),
        }
    }
    let targets = g.workflow.as_ref().map(comfy::targets).unwrap_or_default();
    let chosen = g.target();
    let busy = g.busy();
    let nodes = g.workflow.as_ref().map_or(0, Map::len);
    let size = g.workflow.as_ref().and_then(comfy::canvas_size).map(|default| g.settings.board_size.unwrap_or(default));
    rsx! {
        aside { id: "generatePanel", class: "generate-panel", aria_label: "Generate with ComfyUI",
            div { class: "generate-head",
                h3 { "Generate" }
                if !on_board {
                    button {
                        class: "generate-close",
                        title: "Hide the Generate panel",
                        aria_label: "Hide the Generate panel",
                        onclick: move |_| ui.gen.write().open = false,
                        Icon { name: "x" }
                    }
                }
            }
            label { class: "generate-field",
                span { "ComfyUI address" }
                input {
                    id: "generateAddress",
                    r#type: "text",
                    value: "{g.settings.address}",
                    placeholder: comfy::DEFAULT_ADDRESS,
                    spellcheck: "false",
                    onchange: move |e| set_address(ui, &e.value()),
                }
                span { id: "generateOnline", class: "generate-note",
                    {light(g.online)}
                    match g.online {
                        Some(true) => " ComfyUI is running",
                        Some(false) => " ComfyUI is not answering here. Start it, or correct the address.",
                        None => " Checking…",
                    }
                }
            }
            // One list, its first line the workflow in use.
            // It returns to that line after each pick, so picking the same
            // entry again loads it again.
            label { class: "generate-field", span { "Workflow" }
            select {
                id: "generateWorkflowPick", disabled: busy,
                onchange: {
                    let list = model_list.clone();
                    move |e: FormEvent| {
                        let value = e.value();
                        if value == "last" {
                            use_last_run(ui);
                        } else if value == "open" {
                            use_open_workflow(ui);
                        } else if let Some((family, file)) = value.strip_prefix("model-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| list.get(i).cloned()) {
                            use_model(ui, family, file);
                        }
                    }
                },
                option { value: "", selected: true, disabled: true,
                    if let Some(name) = g.workflow_label() { "{name} · {nodes} nodes" } else { "Choose a workflow…" }
                }
                for (family, start, run) in model_groups.iter() {
                    optgroup { label: "{family}",
                        for (offset, name) in run.iter().enumerate() {
                            option { value: "model-{start + offset}", "{family} · {name}" }
                        }
                    }
                }
                optgroup { label: "From ComfyUI",
                    option { value: "open", "The workflow open in the Workflow view" }
                    option { value: "last", "The workflow ComfyUI last ran" }
                }
            }
            }
            if nodes == 0 {
                p { class: "generate-note",
                    "Pick a model ComfyUI has, the one open in the Workflow view, or the one ComfyUI last ran."
                }
            }
            if !targets.is_empty() {
                label { class: "generate-field",
                    span { "Prompt goes to" }
                    select {
                        id: "generateTarget",
                        disabled: busy,
                        onchange: move |e| {
                            let v = e.value();
                            if let Some((node, input)) = v.split_once('|') {
                                ui.gen.write().settings.target = Some((node.to_string(), input.to_string()));
                                save_settings(ui);
                            }
                        },
                        if chosen.is_none() {
                            option { value: "", disabled: true, selected: true, "Choose the prompt's text box" }
                        }
                        for t in targets {
                            option {
                                value: "{t.node}|{t.input}",
                                selected: chosen.as_ref() == Some(&t),
                                "{t.label}"
                            }
                        }
                    }
                }
                div { class: "generate-seed",
                    label { class: "generate-field",
                        span { "Seed for the next run" }
                        input {
                            id: "generateSeed",
                            r#type: "number",
                            min: "0",
                            max: "4294967295",
                            value: "{g.settings.seed}",
                            onchange: move |e| set_seed(ui, &e.value()),
                        }
                    }
                    label { class: "generate-field",
                        span { "After each run" }
                        select {
                            id: "generateSeedMode",
                            title: "Random draws a new seed, Fixed keeps it, Incremental adds 1, Decremental takes 1 away",
                            onchange: move |e| {
                                if let Some(mode) = SeedMode::from_name(&e.value()) {
                                    set_seed_mode(ui, mode);
                                }
                            },
                            for mode in SeedMode::ALL {
                                option { value: mode.name(), selected: g.settings.seed_mode == mode, "{mode.label()}" }
                            }
                        }
                    }
                }
            }
            if let Some(size) = size {
                div { class: "generate-seed", role: "group", aria_label: "Next render dimensions",
                    label { class: "generate-field",
                        span { "Width (px)" }
                        input {
                            id: "generateWidth", r#type: "number", min: "16", max: "16384", step: "1",
                            value: "{size.width}", disabled: busy,
                            onchange: move |e| set_board_dimension(ui, true, &e.value()),
                        }
                    }
                    label { class: "generate-field",
                        span { "Height (px)" }
                        input {
                            id: "generateHeight", r#type: "number", min: "16", max: "16384", step: "1",
                            value: "{size.height}", disabled: busy,
                            onchange: move |e| set_board_dimension(ui, false, &e.value()),
                        }
                    }
                }
                BoardSizePresets { size, busy }
                if g.settings.board_size.is_some() {
                    button {
                        id: "generateResetDimensions", class: "generate-btn", disabled: busy,
                        onclick: move |_| {
                            ui.gen.write().settings.board_size = None;
                            save_settings(ui);
                            say(ui, "Using the workflow's image size.", false);
                        },
                        "Reset to workflow size"
                    }
                }
            }
            // Every setting the workflow has, and its LoRAs.
            if on_board {
                if let Some(nodes) = g.workflow.clone() {
                    crate::style_workflow::WorkflowEditor {
                        value: comfy::StyleSetup { nodes, target: g.settings.target.clone(), name: g.workflow_label(), seed: g.settings.seed, seed_mode: g.settings.seed_mode },
                        busy,
                        on_change: move |setup: comfy::StyleSetup| {
                            let data = ui.data.peek().clone();
                            if let Err(e) = comfy::save_workflow(&data, &setup.nodes) {
                                return say(ui, format!("Could not save the workflow: {e}"), true);
                            }
                            ui.gen.write().workflow = Some(setup.nodes);
                        },
                    }
                }
            }
            // The run button and what it says stay at the panel's foot while
            // the settings above scroll (sticky, in style.css).
            div { class: "generate-run",
                if g.cancellable() {
                    button { id: "generateCancelBtn", class: "generate-btn", onclick: move |_| cancel(ui),
                        Icon { name: "square" }
                        " Cancel"
                    }
                } else {
                    button {
                        id: "generateBtn",
                        class: "generate-btn primary",
                        disabled: nodes == 0 || busy,
                        onclick: move |_| generate_board(ui),
                        Icon { name: "play" }
                        " Generate"
                    }
                }
                p {
                    id: "generateStatus",
                    class: if g.failed { "generate-status failed" } else { "generate-status" },
                    role: "status",
                    "{g.status}"
                }
            }
            div { class: "generate-shots",
                for (i, shot) in g.shots.into_iter().enumerate() {
                    div { key: "{i}-{shot.name}", class: "generate-shot",
                        button {
                            class: "generate-shot-view",
                            title: "{shot.prompt}",
                            aria_label: "View {shot.name} full size",
                            onclick: {
                                let shot = shot.clone();
                                move |_| ui.viewer.set(Some(crate::images::Viewer {
                                    title: shot.name.clone(),
                                    alt: shot.prompt.clone(),
                                    path: String::new(),
                                    src: Some(shot.src.clone()),
                                }))
                            },
                            img { src: "{shot.src}", alt: "{shot.prompt}" }
                        }
                        div { class: "generate-shot-actions",
                            // First, full width: last in the row, under the
                            // other buttons, it was not found.
                            AssignShotImage { shot: shot.clone() }
                            button {
                                class: "generate-shot-act",
                                title: "Add this picture to the board as a reference image",
                                onclick: { let shot = shot.clone(); move |_| as_reference(ui, &shot) },
                                Icon { name: "image" }
                                "Reference"
                            }
                            button {
                                class: "generate-shot-act",
                                title: "Start a new character with this picture",
                                onclick: { let shot = shot.clone(); move |_| as_character(ui, &shot) },
                                Icon { name: "user-plus" }
                                "New character"
                            }
                            button {
                                class: "generate-shot-act",
                                title: "Save the prompt that made this picture as one snippet",
                                onclick: { let shot = shot.clone(); move |_| {
                                    ui.modal.set(crate::ui::Modal::NewSnippet {
                                        folder: String::new(),
                                        text: shot.prompt.clone(),
                                        tags: String::new(),
                                        compiled: true,
                                    });
                                } },
                                Icon { name: "file-plus" }
                                "Snippet"
                            }
                            button {
                                class: "generate-shot-act",
                                title: "Copy the prompt that made this picture",
                                aria_label: "Copy the prompt that made this picture",
                                onclick: move |_| {
                                    if crate::board::write_clipboard(&shot.prompt) {
                                        ui.toast("success", "Prompt copied");
                                    }
                                },
                                Icon { name: "copy" }
                                "Copy"
                            }
                            if let Some(seed) = shot.seed {
                                button {
                                    class: "generate-shot-act",
                                    title: "Seed {seed}: use it for the next run and hold it",
                                    onclick: move |_| reuse_seed(ui, seed),
                                    Icon { name: "hash" }
                                    "{seed}"
                                }
                            }
                            button {
                                class: "generate-shot-act",
                                title: "Remove this picture from the panel (the file ComfyUI saved stays)",
                                onclick: move |_| {
                                    let mut g = ui.gen.write();
                                    if i < g.shots.len() {
                                        g.shots.remove(i);
                                    }
                                },
                                Icon { name: "trash-2" }
                                "Remove"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn BoardSizePresets(size: comfy::CanvasSize, busy: bool) -> Element {
    use comfy::CanvasSize;

    let ui = use_context::<Ui>();
    let selected_aspect = size.preset_aspect();
    let selected_mp = size.preset_megapixels();
    let ratio = selected_aspect.unwrap_or((size.width, size.height));
    rsx! {
        div { class: "generate-size-presets",
            div { class: "generate-aspect-presets", role: "group", aria_label: "Aspect ratio presets",
                for (x, y) in CanvasSize::ASPECT_PRESETS {
                    {
                        let label = format!("{x}:{y}");
                        let longest = f64::from(x.max(y));
                        let width = 16.0 * f64::from(x) / longest;
                        let height = 16.0 * f64::from(y) / longest;
                        rsx! {
                            button {
                                key: "{label}", class: "generate-ratio-btn", r#type: "button",
                                aria_pressed: "{selected_aspect == Some((x, y))}",
                                disabled: busy,
                                onclick: move |_| set_board_size(ui, CanvasSize::for_preset((x, y), selected_mp.unwrap_or(1))),
                                span { class: "generate-ratio-icon", aria_hidden: "true",
                                    span { style: "width: {width}px; height: {height}px;" }
                                }
                                "{label}"
                            }
                        }
                    }
                }
            }
            label { class: "generate-field generate-megapixels",
                span { "Megapixels" }
                select {
                    id: "generateMegapixels", disabled: busy,
                    onchange: move |e| {
                        if let Ok(mp) = e.value().parse() {
                            set_board_size(ui, CanvasSize::for_preset(ratio, mp));
                        }
                    },
                    if selected_mp.is_none() {
                        option { value: "", selected: true, disabled: true, "Custom" }
                    }
                    for mp in CanvasSize::MEGAPIXEL_PRESETS {
                        option { value: "{mp}", selected: selected_mp == Some(mp), "{mp} MP" }
                    }
                }
            }
        }
    }
}

/// The picture's bytes, out of its data: URL.
fn shot_bytes(shot: &Shot) -> Option<Vec<u8>> {
    let b64 = shot.src.split_once(";base64,")?.1;
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).ok()
}

/// Put a generated picture on the open board as a reference image.
fn as_reference(mut ui: Ui, shot: &Shot) {
    // add_image copies from a file: the picture goes through a temp one.
    let dir = std::env::temp_dir().join("promptwaffle-shots");
    let file = dir.join(std::path::Path::new(&shot.name).file_name().unwrap_or("picture.png".as_ref()));
    let wrote = shot_bytes(shot)
        .ok_or_else(|| "the picture could not be read".to_string())
        .and_then(|b| {
            std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, b)).map_err(|e| e.to_string())
        });
    match wrote {
        Ok(()) => {
            crate::images::add_files(ui, vec![file.clone()]);
            let _ = std::fs::remove_file(&file);
        }
        Err(e) => ui.toast("error", format!("Could not add the picture: {e}")),
    }
}

/// Open Character Builder with a generated picture as a reference image.
fn as_character(mut ui: Ui, shot: &Shot) {
    match shot_bytes(shot) {
        Some(bytes) => {
            crate::characters::open_with_image(ui, shot.name.clone(), bytes);
        }
        None => ui.toast("error", "The picture could not be read."),
    }
}

#[component]
fn AssignShotImage(shot: Shot) -> Element {
    use pw_core::characters::{self as characters, ImageRole, Picked};

    let mut ui = use_context::<Ui>();
    let mut open = use_signal(|| false);
    let mut selected = use_signal(String::new);
    let mut role = use_signal(|| ImageRole::Display);
    let visible = open();
    let active_role = role();
    let selected_id = selected();
    let mut records = Vec::new();
    if visible {
        ui.tree.read();
        let data = ui.data.read();
        for character in characters::load(&data) {
            let label = character.get("name").to_string();
            records.push((character.id().to_owned(), label, character));
        }
        records.sort_by_key(|(_, label, _)| label.to_lowercase());
    }
    let target = records.iter().find(|(id, _, _)| id == &selected_id).map(|(_, _, c)| c.clone());
    // The picture can be the profile picture, replace one of the character's
    // reference pictures (by its name), or be a new one while fewer than four.
    let references = target.as_ref().map(|c| c.references()).unwrap_or_default();
    let free = target.as_ref().and_then(|c| characters::REFERENCE_SLOTS.into_iter().find(|&n| c.get(&format!("imagePath{n}")).is_empty()));
    let save_words = match (active_role, &target) {
        (ImageRole::Display, Some(c)) if !c.display_image_path().is_empty() => "Replace profile picture".to_string(),
        (ImageRole::Display, _) => "Save profile picture".to_string(),
        (ImageRole::Reference(n), Some(c)) if !c.get(&format!("imagePath{n}")).is_empty() => format!("Replace {}", c.reference_name(n)),
        (ImageRole::Reference(n), _) => format!("Save as reference picture {}", n - 1),
    };
    let role_value = match active_role { ImageRole::Display => "display".to_string(), ImageRole::Reference(n) => format!("ref-{n}") };
    rsx! {
        button {
            class: "generate-shot-act generate-shot-assign",
            aria_expanded: "{visible}",
            title: "Make this picture a character's profile picture or one of its reference pictures",
            onclick: move |_| open.toggle(),
            Icon { name: "user" }
            " Give to a character"
        }
        if visible {
            div { class: "generate-assignment", role: "group", aria_label: "Assign image to a character",
                if records.is_empty() {
                    p { class: "generate-note", "Create a character first, or use New character on this image." }
                } else {
                    label { class: "generate-field",
                        span { "Character" }
                        select {
                            class: "generate-assign-character",
                            onchange: move |e| { selected.set(e.value()); role.set(ImageRole::Display); },
                            option { value: "", selected: selected_id.is_empty(), "Choose a character…" }
                            for (id, label, _) in &records {
                                option { key: "{id}", value: "{id}", selected: *id == selected_id, "{label}" }
                            }
                        }
                    }
                    label { class: "generate-field",
                        span { "Use as" }
                        select {
                            class: "generate-assign-role",
                            value: "{role_value}",
                            onchange: move |e| role.set(match e.value().strip_prefix("ref-").and_then(|n| n.parse().ok()) {
                                Some(n) => ImageRole::Reference(n),
                                None => ImageRole::Display,
                            }),
                            option { value: "display", selected: active_role == ImageRole::Display, "Profile picture" }
                            for r in references.iter() {
                                option { key: "{r.slot}", value: "ref-{r.slot}", selected: active_role == ImageRole::Reference(r.slot), "In place of {r.name}" }
                            }
                            if let Some(n) = free {
                                option { value: "ref-{n}", selected: active_role == ImageRole::Reference(n), "New reference picture" }
                            }
                        }
                    }
                    button {
                        class: "generate-btn generate-assign-save", disabled: target.is_none(),
                        onclick: move |_| {
                            let Some(bytes) = shot_bytes(&shot) else {
                                return ui.toast("error", "The picture could not be read.");
                            };
                            let image = Picked { name: shot.name.clone(), bytes };
                            if crate::characters::assign_generated_image(ui, &selected.peek(), *role.peek(), image) {
                                open.set(false);
                            }
                        },
                        "{save_words}"
                    }
                }
            }
        }
    }
}

/// The Prompts / Workflow switch at the start of the toolbar.
#[component]
pub fn ViewSwitch() -> Element {
    let mut ui = use_context::<Ui>();
    let workflow = *ui.workflow_view.read();
    let mut show = move |workflow: bool| {
        ui.workflow_view.set(workflow);
        // ComfyUI's editor needs the room; the Assistant has no part in it.
        // Generate stays: its Workflow choice is used from here.
        if workflow {
            ui.assistant.write().open = false;
        }
    };
    rsx! {
        div { class: "view-switch", role: "group", aria_label: "View",
            button {
                id: "viewPromptsBtn",
                class: if workflow { "view-switch-btn" } else { "view-switch-btn active" },
                title: "The prompt board",
                aria_pressed: "{!workflow}",
                onclick: move |_| show(false),
                Icon { name: "layout" }
                " "
                span { "Prompts" }
            }
            button {
                id: "viewWorkflowBtn",
                class: if workflow { "view-switch-btn active" } else { "view-switch-btn" },
                title: "ComfyUI's workflow editor, inside this window",
                aria_pressed: "{workflow}",
                onclick: move |_| show(true),
                Icon { name: "share-2" }
                " "
                span { "Workflow" }
            }
        }
    }
}

/// Keep the PromptWaffle Prompt node in ComfyUI current: whenever the
/// board's prompt changes (and each time the Workflow view opens), its
/// sections are posted to the node pack, which redraws the node. Nothing
/// is said when that fails: ComfyUI may be off or the pack not installed.
fn use_prompt_feed(ui: Ui) {
    // One sender thread, so posts arrive in order; it sends only the newest.
    let tx = use_hook(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(String, Value)>();
        std::thread::spawn(move || {
            // Sent again every few seconds: a ComfyUI started (or
            // restarted) after the last change has nothing until then.
            let mut last = None::<(String, Value)>;
            loop {
                match rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(next) => last = Some(next),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => break,
                }
                while let Ok(newer) = rx.try_recv() {
                    last = Some(newer);
                }
                if let Some((address, feed)) = &last {
                    let _ = post_json(address, "/promptwaffle/prompt", feed);
                }
            }
        });
        tx
    });
    let mut sent = use_signal(|| None::<(String, Value, bool)>);
    use_effect(move || {
        let boards = ui.boards.read();
        let parts = boards
            .get(&ui.active_board_id.read())
            .map(|b| boards.compiled(b))
            .unwrap_or_default();
        let now = (
            ui.gen.read().settings.address.clone(),
            comfy::feed(&parts),
            *ui.workflow_view.read(),
        );
        if sent.peek().as_ref() != Some(&now) {
            let _ = tx.send((now.0.clone(), now.1.clone()));
            sent.set(Some(now));
        }
    });
}

/// The native webview that shows ComfyUI, with the context it was built
/// from (which has to live as long as it does).
type Editor = (dioxus::desktop::wry::WebView, dioxus::desktop::wry::WebContext);

/// A second webview on ComfyUI's address, laid over the host element.
/// Not a frame: ComfyUI answers 403 to any page load that comes from
/// another site, and a frame inside this page is one. A webview of its
/// own loads it as a top-level page.
/// The ComfyUI address the editor may show. A node's script or a link that
/// leads anywhere else is not followed, and no other window is opened.
static EDITOR_SITE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn on_comfyui(url: &str) -> bool {
    let site = EDITOR_SITE.lock().map(|s| s.clone()).unwrap_or_default();
    on_site(&site, url)
}

/// Whether the editor may go to `url` when ComfyUI is at `site`: a page of
/// the same server (scheme, host and port, a port left out being the
/// scheme's own: WebView2 drops :80 and :443), a blob: of that server, or a
/// data: URL (ComfyUI's Export downloads come as these).
fn on_site(site: &str, url: &str) -> bool {
    fn origin(url: &str) -> Option<(String, String, u16)> {
        let uri: ureq::http::Uri = url.split('#').next()?.parse().ok()?;
        let scheme = uri.scheme_str()?.to_lowercase();
        let port = uri.port_u16().or(match scheme.as_str() { "http" => Some(80), "https" => Some(443), _ => None })?;
        Some((scheme, uri.host()?.to_lowercase(), port))
    }
    let lower = url.trim().to_lowercase();
    if lower == "about:blank" || lower.starts_with("data:") {
        return true;
    }
    let url = if lower.starts_with("blob:") { &url.trim()[5..] } else { url };
    origin(site).is_some_and(|site| origin(url) == Some(site))
}

fn open_editor(address: &str) -> Result<Editor, String> {
    use dioxus::desktop::wry::{NewWindowResponse, WebContext, WebViewBuilder};
    // The same profile folder Dioxus gives its own webview, so both run in
    // one browser process.
    let profile = std::env::current_exe().ok().and_then(|exe| {
        let name = exe.file_stem()?.to_str()?.to_string();
        Some(std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join(name))
    });
    let mut context = WebContext::new(profile);
    let window = dioxus::desktop::window();
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(address)
        .with_navigation_handler(|url| on_comfyui(&url))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_visible(false)
        .build_as_child(&*window.window)
        .map_err(|e| format!("Could not open the workflow editor: {e}"))?;
    Ok((view, context))
}

/// ComfyUI's own editor, in the board's place. It is opened the first time
/// the Workflow view shows and then kept, hidden, while the board shows,
/// so the editor keeps its state across switches.
#[component]
pub fn WorkflowFrame() -> Element {
    use dioxus::desktop::wry::{dpi, Rect};
    let ui = use_context::<Ui>();
    let showing = *ui.workflow_view.read();
    let busy = ui.gen.read().busy();
    let editor = use_hook(|| {
        let made = std::rc::Rc::new(std::cell::RefCell::new(None::<Editor>));
        EDITOR.with(|e| *e.borrow_mut() = Some(made.clone()));
        made
    });
    // The address the editor has loaded, and why it could not open.
    let mut loaded = use_signal(String::new);
    let mut problem = use_signal(String::new);
    let address = comfy::base(&ui.gen.read().settings.address);

    // Open on first showing; load again when the address changes.
    let (e, a) = (editor.clone(), address.clone());
    use_effect(use_reactive!(|showing, a| {
        if !showing || *loaded.peek() == a {
            return;
        }
        let mut slot = e.borrow_mut();
        if let Ok(mut site) = EDITOR_SITE.lock() {
            *site = a.clone();
        }
        let result = match slot.as_ref() {
            Some((view, _)) => view.load_url(&a).map_err(|e| e.to_string()),
            None => open_editor(&a).map(|made| *slot = Some(made)),
        };
        problem.set(result.err().unwrap_or_default());
        loaded.set(a);
    }));

    // The page reports where the host element is whenever that changes
    // (zero size while the board shows); the editor follows it.
    let e = editor.clone();
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(
                "let last = '';
                 const tell = () => {
                     const h = document.getElementById('workflowHost');
                     // The editor is a native view: it sits above everything in
                     // this page, so a picture viewer, dialog or menu opened
                     // over it would be hidden. It steps aside while one is up.
                     const over = document.querySelector('.image-viewer-overlay, [role=\"dialog\"], dialog[open], .context-menu');
                     const r = h && !over ? h.getBoundingClientRect() : { left: 0, top: 0, width: 0, height: 0 };
                     const now = [r.left, r.top, r.width, r.height];
                     if (String(now) !== last) { last = String(now); dioxus.send(now); }
                     requestAnimationFrame(tell);
                 };
                 tell();",
            );
            while let Ok(v) = ev.recv::<Vec<f64>>().await {
                let [x, y, w, h] = v[..] else { continue };
                if let Some((view, _)) = e.borrow().as_ref() {
                    let _ = view.set_bounds(Rect {
                        position: dpi::LogicalPosition::new(x, y).into(),
                        size: dpi::LogicalSize::new(w, h).into(),
                    });
                    let _ = view.set_visible(w > 0.0 && h > 0.0);
                }
            }
        });
    });

    use_prompt_feed(ui);
    let e = editor.clone();
    rsx! {
        div { id: "workflowFrame", class: "workflow-frame", hidden: !showing,
            div { class: "workflow-bar",
                if problem().is_empty() {
                    span {
                        {light(ui.gen.read().online)}
                        if ui.gen.read().online == Some(false) {
                            " ComfyUI is not answering at {address}. Start it, then press Reload."
                        } else {
                            " ComfyUI at {address}"
                        }
                    }
                } else {
                    span { role: "alert", "{problem}" }
                }
                button {
                    id: "workflowUseForGenerateBtn",
                    class: "workflow-reload",
                    title: "Use the workflow open here when sending a prompt to ComfyUI",
                    disabled: busy,
                    onclick: move |_| use_open_workflow(ui),
                    Icon { name: "play" }
                    " Use for Generate"
                }
                button {
                    id: "workflowReloadBtn",
                    class: "workflow-reload",
                    title: "Load ComfyUI's editor again (after starting ComfyUI or changing its address)",
                    onclick: move |_| {
                        if let Some((view, _)) = e.borrow().as_ref() {
                            let _ = view.load_url(&loaded.peek());
                        } else {
                            loaded.set(String::new());
                        }
                    },
                    Icon { name: "refresh-cw" }
                    " Reload"
                }
            }
            div { id: "workflowHost", class: "workflow-host" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{on_site, path_piece};

    #[test]
    fn a_node_class_is_one_piece_of_the_url() {
        assert_eq!(path_piece("KSampler"), "KSampler");
        assert_eq!(path_piece("Image Save/x?#"), "Image%20Save%2Fx%3F%23");
        assert_eq!(path_piece("Ü"), "%C3%9C");
    }

    #[test]
    fn the_editor_stays_on_comfyuis_own_server() {
        // A port that is the scheme's own: WebView2 reports the URL without it.
        assert!(on_site("http://pc:80", "http://pc/"));
        assert!(on_site("https://host:443", "https://HOST/api/view?x=1"));
        assert!(on_site("http://pc", "http://pc:80/#graph"));
        assert!(on_site("http://127.0.0.1:8188", "http://127.0.0.1:8188"));
        assert!(on_site("http://127.0.0.1:8188", "http://127.0.0.1:8188/?workflow=a"));
        // Export downloads.
        assert!(on_site("http://127.0.0.1:8188", "blob:http://127.0.0.1:8188/0b6e-41"));
        assert!(on_site("http://127.0.0.1:8188", "data:application/json;base64,e30="));
        assert!(on_site("http://127.0.0.1:8188", "about:blank"));

        assert!(!on_site("http://127.0.0.1:8188", "http://127.0.0.1:8189/"));
        assert!(!on_site("http://pc:80", "https://pc/"));
        assert!(!on_site("http://127.0.0.1:8188", "http://127.0.0.1:8188@evil.example/"));
        assert!(!on_site("http://127.0.0.1:8188", "http://127.0.0.1.evil.example:8188/"));
        assert!(!on_site("http://127.0.0.1:8188", "blob:https://evil.example/0b6e"));
        assert!(!on_site("http://127.0.0.1:8188", "file:///C:/Windows"));
        assert!(!on_site("", "http://127.0.0.1:8188/"));
    }
}
