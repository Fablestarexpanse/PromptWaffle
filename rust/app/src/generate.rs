//! The Generate panel: queue the board's prompt in ComfyUI through its HTTP
//! API and show the pictures that come back (pw_core::comfy has the rules).
//! The workflow is the one ComfyUI last ran, taken from its history, so a
//! workflow built in ComfyUI's editor needs no export.

use crate::icons::Icon;
use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use pw_core::comfy::{self, LetteringWorkflow, Run, SeedMode, Settings, Target};
use pw_core::comic::{ArtPass, Output};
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
                    // Steps only: a prompt-writing node (Ideogram 4.6's
                    // MagicPrompt) counts tokens against 8192, shown as "83/8192".
                    if let (Some(value), Some(max @ 1..=1000)) = (note["data"]["value"].as_u64(), note["data"]["max"].as_u64()) {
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
    pub lettering: Option<LetteringWorkflow>,
    /// The queue request is in flight and has not returned a run id yet.
    submitting: bool,
    /// The run is being sent (model unloaded, pictures uploaded, queued):
    /// Cancel drops it.
    sending: bool,
    /// Counts sends; Cancel moves it on so the send that was cancelled
    /// takes its run back off ComfyUI's queue when it returns.
    pub(crate) sends: u64,
    /// The warning that this workflow loads no Moss model has been shown for
    /// it: the next Moss layout run is sent as asked.
    moss_warned: bool,
    /// The id of the run being waited for.
    pub running: Option<String>,
    /// A run of several comic pages one after another: the page it is on
    /// (from 1) and how many there are. Cleared when it ends or is stopped.
    pub batch: Option<(usize, usize)>,
    /// Origin of the current or most recently submitted comic run.
    pub comic_page: Option<String>,
    /// Page and render identifiers for the most recent image saved to a page.
    pub last_comic_render: Option<(String, String)>,
    /// (page id, render id) the Edit tab's Use this one asked to be the
    /// page's preferred take; the Comic view sets it and clears this.
    pub prefer_comic_render: Option<(String, String)>,
    /// (page id, panel, try id, width, height) of the last panel try kept;
    /// already in the page's file, the Comic view puts it in the open page.
    pub panel_try: Option<(String, usize, String, u32, u32)>,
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
            lettering: comfy::load_lettering_workflow(data),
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

    pub(crate) fn workflow_negative_prompt(&self) -> Option<&str> {
        let workflow = self.workflow.as_ref()?;
        let target = comfy::negative_target(workflow, &self.target()?)?;
        workflow[&target.node]["inputs"][&target.input].as_str()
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
/// taken earlier, a Style Lab setup, Comic Edit's saved workflows. A run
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

fn upload_page(address: &str, file: &std::path::Path, mime: &str, filename: &str) -> Result<String, String> {
    let image = std::fs::read(file).map_err(|e| format!("Could not read the selected render: {e}"))?;
    upload_bytes(address, image, mime, filename)
}

/// Put a picture in ComfyUI's input folder; the name a LoadImage node takes.
pub(crate) fn upload_bytes(address: &str, image: Vec<u8>, mime: &str, filename: &str) -> Result<String, String> {
    let boundary = format!("promptwaffle-{:016x}", random_seed());
    let folder = "promptwaffle/comics";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"type\"\r\n\r\ninput\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"subfolder\"\r\n\r\n{folder}\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
    ).into_bytes();
    body.extend(image);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let mut response = agent().post(&format!("{}/upload/image", comfy::base(address)))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .send(body.as_slice()).map_err(|e| unreachable(address, e))?;
    if !response.status().is_success() {
        return Err(format!("ComfyUI could not accept the selected image (HTTP {}).", response.status().as_u16()));
    }
    let reply: Value = serde_json::from_str(&response.body_mut().read_to_string().unwrap_or_default())
        .map_err(|_| "ComfyUI gave no image name for the uploaded page.")?;
    let name = reply["name"].as_str().filter(|name| {
        !name.is_empty() && !name.contains(['/', '\\', ':']) && *name != "." && *name != ".."
    });
    if let Some(name) = name.filter(|_| reply["type"] == "input" && reply["subfolder"] == folder) {
        Ok(format!("{folder}/{name}"))
    } else {
        Err("ComfyUI gave an unexpected path for the uploaded page.".into())
    }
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

/// How the Moss-layout warning starts, so a new workflow can take it away.
const MOSS_WARNING: &str = "Moss layout is for a Moss model, and this workflow does not seem to load one: another model would draw the layout's text as a picture.";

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
/// is taken on (Generate, Lettering, Comic Edit's own workflows). Ok(false)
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
        g.moss_warned = false;
        // The Moss warning was about the workflow being replaced.
        if g.status.starts_with(MOSS_WARNING) {
            g.status.clear();
            g.failed = false;
        }
        g.settings.workflow_name = name;
        // A new workflow has its own nodes: the old choice may not fit.
        g.settings.target = None;
        g.settings.board_size = None;
    }
    save_settings(ui);
    say(ui, format!("Workflow loaded: {nodes} nodes."), false);
}

fn set_lettering_workflow(mut ui: Ui, workflow: LetteringWorkflow) -> bool {
    let result = comfy::save_lettering_workflow(&ui.data.peek(), &workflow);
    match result {
        Ok(()) => {
            ui.gen.write().lettering = Some(workflow);
            true
        }
        Err(error) => {
            say(ui, format!("Could not save the lettering workflow: {error}"), true);
            false
        }
    }
}

/// The art workflows that come with the app: a name, what it is for, and
/// the graph. Both are plain ComfyUI nodes with the prompt in node 5.
pub(crate) const ART_WORKFLOWS: [(&str, &str, &str); 2] = [
    ("Ideogram 4.6", "Comic art from the Prose prompt", include_str!("../assets/ideogram46_art.json")),
    ("Moss", "Comic art from the Moss layout or the Prose prompt", include_str!("../assets/moss_art.json")),
];

fn short_name(file: &str) -> &str {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.strip_suffix(".safetensors").unwrap_or(name)
}

/// Take a whole setup (a saved style's) as the workflow to generate with:
/// its graph, prompt input and seed rule.
fn use_setup(mut ui: Ui, setup: comfy::StyleSetup, name: Option<String>) {
    adopt(ui, setup.nodes, name);
    {
        let mut g = ui.gen.write();
        g.settings.target = setup.target;
        g.settings.seed_mode = setup.seed_mode;
    }
    save_settings(ui);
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

/// Take a bundled art workflow as the one to generate with. ComfyUI is
/// asked for its models first: each of the graph's files is found by name
/// in whatever folder ComfyUI keeps it, and a missing one is named now
/// rather than after Generate.
pub(crate) fn use_bundled_art(mut ui: Ui, index: usize) {
    let name = ART_WORKFLOWS[index].0;
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Checking ComfyUI for the models…", false);
    // As use_ideogram_lettering: tied to the app state, not the view.
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let (workflow, missing, reached) = bundled_art(address, index).await;
        adopt(ui, workflow, Some(name.to_string()));
        ui.gen.write().settings.target = Some(("5".into(), "value".into()));
        save_settings(ui);
        if !missing.is_empty() {
            say(ui, format!("{name} is the art workflow, but ComfyUI does not have: {}. Add them to ComfyUI's models folder before generating.", missing.join(", ")), true);
        } else if reached {
            say(ui, format!("{name} is the art workflow. Its models are in ComfyUI."), false);
        } else {
            say(ui, format!("{name} is the art workflow. ComfyUI did not answer, so its models were not checked."), true);
        }
    });
}

/// A bundled art workflow with each model file pointed at where ComfyUI at
/// `address` keeps it: the graph, the files ComfyUI does not have, and
/// whether ComfyUI answered at all.
pub(crate) async fn bundled_art(address: String, index: usize) -> (Map<String, Value>, Vec<String>, bool) {
    let workflow: Map<String, Value> = serde_json::from_str(ART_WORKFLOWS[index].2).expect("bundled art workflow");
    resolve_models(address, workflow).await
}

/// Point each model loader of a bundled graph at where ComfyUI at `address`
/// keeps that file: the graph, the files ComfyUI does not have, and whether
/// ComfyUI answered at all.
pub(crate) async fn resolve_models(address: String, mut workflow: Map<String, Value>) -> (Map<String, Value>, Vec<String>, bool) {
    {
        const LOADERS: [(&str, &str); 5] = [("UNETLoader", "unet_name"), ("CLIPLoader", "clip_name"), ("VAELoader", "vae_name"), ("CheckpointLoaderSimple", "ckpt_name"), ("LoraLoader", "lora_name")];
        let listed = tokio::task::spawn_blocking(move || {
            LOADERS.map(|(class, _)| get_json(&address, &format!("/object_info/{class}")))
        }).await;
        let mut missing = Vec::new();
        let mut reached = false;
        if let Ok(listed) = listed {
            for ((class, input), info) in LOADERS.into_iter().zip(listed) {
                let Ok(info) = info else { continue };
                reached = true;
                let known = comfy::choices(&info, class, input);
                for node in workflow.values_mut().filter(|node| node["class_type"] == class && node["inputs"][input].is_string()) {
                    let wanted = node["inputs"][input].as_str().unwrap_or_default().to_string();
                    let file = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
                    match known.iter().find(|path| file(path) == file(&wanted)) {
                        Some(path) => node["inputs"][input] = json!(path),
                        None => missing.push(wanted),
                    }
                }
            }
        }
        (workflow, missing, reached)
    }
}

pub(crate) const IDEOGRAM_LETTERING: &str = "Ideogram 4.6 edit";

/// The bundled Ideogram 4.6 image-edit graph, with each model file pointed
/// at where ComfyUI at `address` keeps it, as `resolve_models` gives it.
async fn ideogram_edit(address: String) -> (Map<String, Value>, Vec<String>, bool) {
    let nodes: Map<String, Value> = serde_json::from_str(include_str!("../assets/ideogram46_lettering.json"))
        .expect("bundled lettering workflow");
    resolve_models(address, nodes).await
}

/// The bundled Ideogram 4.6 image-edit graph as the lettering workflow, with
/// its page and prompt inputs already chosen. It needs the Ideogram 4.6 Dev
/// models that ComfyUI's own "Ideogram 4.6 Dev: Image Edit" template uses;
/// ComfyUI is asked for them first, as for the bundled art workflows, and a
/// missing one is named now rather than after a run.
pub(crate) fn use_ideogram_lettering(ui: Ui) {
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Checking ComfyUI for the models…", false);
    // Tied to the app state, not the view that asked, so the status line
    // is not left on "Checking…" when that view closes meanwhile.
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let (nodes, missing, reached) = ideogram_edit(address).await;
        let workflow = LetteringWorkflow {
            nodes,
            name: Some(IDEOGRAM_LETTERING.into()),
            target: Some(("5".into(), "value".into())),
            image_node: Some("55".into()),
        };
        if !set_lettering_workflow(ui, workflow) {
            return;
        }
        if !missing.is_empty() {
            say(ui, format!("Ideogram 4.6 edit is the lettering workflow, but ComfyUI does not have: {}. Add them to ComfyUI's models folder before lettering.", missing.join(", ")), true);
        } else if reached {
            say(ui, "Ideogram 4.6 edit is the lettering workflow. Its models are in ComfyUI.", false);
        } else {
            say(ui, "Ideogram 4.6 edit is the lettering workflow. ComfyUI did not answer, so its models were not checked.", true);
        }
    });
}

/// Reuse the local Ideogram recipe (with its models found in ComfyUI) while
/// editing each identity separately inside each selected panel. The
/// original page is the composite base.
fn character_swap_workflow(swap: &SwapRun) -> LetteringWorkflow {
    let recipe = &swap.recipe;
    let mut nodes = Map::new();
    for id in ["1", "2", "3", "5", "10", "11", "18", "55"] {
        nodes.insert(id.into(), recipe[id].clone());
    }
    nodes["18"]["inputs"]["filename_prefix"] = json!("promptwaffle_character_swap");
    for i in 0..swap.references.len() {
        let input = (201 + 2 * i).to_string();
        nodes.insert(input.clone(), json!({"class_type":"LoadImage","inputs":{"image":""}}));
        nodes.insert((202 + 2 * i).to_string(), align_edit_image(&input));
    }
    let stages = ["9", "12", "13", "14", "15", "59", "60", "61", "89", "90"];
    let mut composite = "55".to_owned();
    for (panel, region) in swap.regions.iter().enumerate() {
        let panel_id = 10_000 + panel * 2;
        let crop = panel_id.to_string();
        nodes.insert(crop.clone(), json!({"class_type":"ImageCrop", "inputs":{
            "image":["55",0],"x":region.x,"y":region.y,"width":region.width,"height":region.height
        }}));
        let mut current = crop;
        for (character, prompt) in swap.prompts.iter().enumerate() {
            let offset = 1000 + (panel * swap.prompts.len() + character) * 100;
            let remap = |id: &str| (offset + id.parse::<usize>().expect("numeric edit node id")).to_string();
            for id in stages {
                let mut node = recipe[id].clone();
                for input in node["inputs"].as_object_mut().expect("edit node inputs").values_mut() {
                    if let Some(upstream) = input.get(0).and_then(Value::as_str).filter(|id| stages.contains(id)) {
                        input[0] = json!(remap(upstream));
                    }
                }
                nodes.insert(remap(id), node);
            }
            nodes.insert(remap("5"), json!({"class_type":"PrimitiveStringMultiline","inputs":{"value":prompt}}));
            nodes.insert(remap("56"), align_edit_image(&current));
            nodes[&remap("9")]["inputs"]["text"] = json!([remap("5"), 0]);
            nodes[&remap("59")]["inputs"]["images.image0"] = json!([remap("56"), 0]);
            nodes[&remap("59")]["inputs"]["images.image1"] = json!([(202 + 2 * character).to_string(), 0]);
            nodes[&remap("60")]["inputs"]["image"] = json!([remap("56"), 0]);
            nodes[&remap("89")]["inputs"]["image"] = json!([&current, 0]);
            // Match the crop size before Snapback, so scaling does not change
            // unaffected pixels after the restoration.
            nodes[&remap("90")]["inputs"]["image"] = json!([remap("14"), 0]);
            nodes[&remap("61")]["inputs"]["reference"] = json!([&current, 0]);
            nodes[&remap("61")]["inputs"]["image"] = json!([remap("90"), 0]);
            current = remap("61");
        }
        let merged = (panel_id + 1).to_string();
        nodes.insert(merged.clone(), json!({"class_type":"ImageCompositeMasked","inputs":{
            "destination":[composite,0],"source":[current,0],"x":region.x,"y":region.y,"resize_source":false
        }}));
        composite = merged;
    }
    nodes["18"]["inputs"]["images"] = json!([composite, 0]);
    let mut workflow = LetteringWorkflow::new(nodes, Some("Ideogram 4.6 panel character swap".into()));
    workflow.image_node = Some("55".into());
    workflow.target = Some(("5".into(), "value".into()));
    workflow
}

fn align_edit_image(input: &str) -> Value {
    json!({
        "class_type": "ResizeImageMaskNode",
        "inputs": {
            "resize_type": "stretch to multiple",
            "resize_type.multiple": 32,
            "scale_method": "lanczos",
            "input": [input, 0]
        }
    })
}

/// What to ask an edit model for when the page already carries lettering
/// drawn by the app: redraw it as comic lettering, same words, same places.
/// `placed` is the prompt the app's own lettering take was made from; its
/// rows tell the model the exact words.
pub(crate) fn polish_prompt(placed: &str, style: &str) -> String {
    let rows = placed.split_once("\n\n").map_or(placed, |(_, rows)| rows).trim();
    let style = match style.trim().trim_end_matches('.') { "" => LETTERING_STYLES[0].1, own => own };
    format!("This comic page has placeholder lettering: plain white speech balloons, thought bubbles and caption boxes with plain typed text, and plain sound-effect words. Redraw every one of them as professional comic book lettering that matches the artwork. Lettering style, the same on every page of this comic: {style}. Each balloon tail points at its speaker, captions sit in neat boxes, sound effects are drawn display lettering. Keep each one in the place and panel it is in now, sized to fit that panel without covering faces. Keep every word exactly as written, with the same spelling and punctuation, and add no other text. Change nothing else in the image.\n\nThe lettering on the page, for the exact words:\n{rows}")
}

/// Starting points for a comic's lettering style. Lettering models cannot
/// take a font by name: they read the weight, shape and mood of the letters
/// and genre cues, so each is written that way. The first is the default.
pub(crate) const LETTERING_STYLES: [(&str, &str); 6] = [
    ("Classic comic", "bold upper-case hand-lettered comic book lettering in black ink, even strokes, inside clean white oval balloons with thin black outlines"),
    ("Manga", "clean upper- and lower-case sans-serif lettering, light and even, inside smooth white round balloons with thin outlines, spiky balloons for shouts"),
    ("Webcomic", "friendly rounded upper-case hand lettering, slightly loose, inside soft white balloons with medium outlines"),
    ("Noir", "condensed upper-case hand lettering with rough dry-brush ink, in square-cornered caption boxes on pale yellow and tight white balloons"),
    ("Children's book", "big bouncy rounded lettering in upper and lower case, playful and easy to read, inside puffy white balloons with thick soft outlines"),
    ("Retro 1960s", "1960s silver-age comic lettering: bold upper-case, slightly uneven hand-inked letters, balloons with heavy black outlines, yellow caption boxes"),
];

pub(crate) fn adopt_lettering(ui: Ui, nodes: Map<String, Value>, name: Option<String>) {
    if comfy::image_targets(&nodes).is_empty() {
        return say(ui, "The lettering workflow needs a Load Image node for the comic page.", true);
    }
    let workflow = LetteringWorkflow::new(nodes, name);
    if workflow.prompt_target().is_none() {
        return say(ui, "The lettering workflow needs a text input for its edit prompt.", true);
    }
    let choose_image = workflow.image_target().is_none();
    if set_lettering_workflow(ui, workflow) {
        say(ui, if choose_image { "Lettering workflow loaded. Choose the node that takes the comic page." }
            else { "Lettering workflow loaded." }, false);
    }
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
#[derive(Clone, Copy)]
pub(crate) enum WorkflowUse { Generate, Lettering }

pub(crate) fn use_open_workflow(mut ui: Ui, purpose: WorkflowUse) {
    ui.gen.write().open = true;
    let editor = || EDITOR.with(|e| e.borrow().clone()).filter(|e| e.borrow().is_some());
    if editor().is_none() {
        // The editor is made the first time the Workflow view shows.
        ui.comic_view.set(false);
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
                    match purpose {
                        WorkflowUse::Generate => adopt(ui, nodes.clone(), name),
                        WorkflowUse::Lettering => adopt_lettering(ui, nodes.clone(), name),
                    }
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
    queue_prompt(ui, || crate::board::compiled_text(ui), "The board has no prompt yet. Add a snippet to it first.", None);
}

pub(crate) fn generate_style_test(ui: Ui, data: std::path::PathBuf, page: String, prompt: String, setup: comfy::StyleSetup) {
    queue_prompt(ui, || prompt, "Enter a prompt for the style test.", Some(ComicRun {
        data, page, output: Output::Art, art_pass: None, input_render: None, negative_prompt: None, swap: None, style_test: Some(setup), panel: None,
    }));
}

/// Send the same output the Comic view shows and copies.
pub fn generate_comic(mut ui: Ui, data: std::path::PathBuf, page: String, output: Output, prompt: String, art_pass: ArtPass, negative_prompt: Option<String>) {
    if ui.gen.peek().target().is_none() && !data.join("style-lab/active-workflow.json").is_file() {
        ui.gen.write().open = true;
    }
    queue_prompt(ui, || prompt, "Choose a comic output with a prompt first.", Some(ComicRun {
        data, page, output, art_pass: Some(art_pass), input_render: None, negative_prompt, swap: None, style_test: None, panel: None,
    }));
}

/// Draw panels of one page on their own, one run each, in the order given;
/// each is read again from the library when its turn comes. Stops at the
/// first run that fails, and when the user stops it.
pub(crate) fn generate_panels(mut ui: Ui, data: std::path::PathBuf, page_id: String, panels: Vec<usize>) {
    if panels.is_empty() || ui.gen.peek().busy() || ui.gen.peek().batch.is_some() {
        return;
    }
    if ui.gen.peek().target().is_none() && !data.join("style-lab/active-workflow.json").is_file() {
        ui.gen.write().open = true;
    }
    let total = panels.len();
    if total > 1 {
        ui.gen.write().batch = Some((1, total));
    }
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        for (at, panel) in panels.into_iter().enumerate() {
            if total > 1 {
                if ui.gen.peek().batch.is_none() {
                    return;
                }
                ui.gen.write().batch = Some((at + 1, total));
            }
            let Some(page) = pw_core::comic::pages(&data).into_iter().find(|p| p.id() == page_id) else {
                ui.gen.write().batch = None;
                return say(ui, "The page was deleted.", true);
            };
            let Some(size) = page.panel_draw_size(panel) else {
                ui.gen.write().batch = None;
                return say(ui, format!("Panel {} has no size to draw at.", panel + 1), true);
            };
            let style = pw_core::comic::load_comic(&data).style;
            let people = pw_core::characters::load(&ui.data.peek());
            let prompt = page.panel_prompt(panel, &style, &people);
            queue_prompt(ui, || prompt, "This panel has nothing to draw.", Some(ComicRun {
                data: data.clone(), page: page_id.clone(), output: Output::Art, art_pass: None, input_render: None,
                negative_prompt: page.negative_prompt.clone(), swap: None, style_test: None, panel: Some((panel, size)),
            }));
            let sent = ui.gen.peek().busy();
            while ui.gen.peek().busy() {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            if total == 1 {
                return;
            }
            if ui.gen.peek().batch.is_none() {
                return;
            }
            if !sent || ui.gen.peek().failed {
                ui.gen.write().batch = None;
                let why = ui.gen.peek().status.clone();
                return say(ui, format!("Stopped at panel {} ({} of {total}). {why}", panel + 1, at + 1), true);
            }
        }
        ui.gen.write().batch = None;
        say(ui, format!("Art made for {total} panels."), false);
    });
}

/// Generate art for each page in turn, one run at a time. It stops at the
/// first run that fails, and when the user stops it. Each page is read
/// again from the library when its turn comes, so changes made to it while
/// earlier pages were being made are used; a page deleted or given a
/// render meanwhile is passed over.
pub(crate) fn generate_comic_pages(mut ui: Ui, data: std::path::PathBuf, output: Output, pages: Vec<(pw_core::comic::Page, String)>) {
    if pages.is_empty() || ui.gen.peek().busy() || ui.gen.peek().batch.is_some() {
        return;
    }
    let total = pages.len();
    ui.gen.write().batch = Some((1, total));
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let idle = move || async move {
            while ui.gen.peek().busy() {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
        };
        let mut passed = 0;
        for (at, (page, _)) in pages.into_iter().enumerate() {
            if ui.gen.peek().batch.is_none() {
                return;
            }
            ui.gen.write().batch = Some((at + 1, total));
            let Some(page) = pw_core::comic::pages(&data).into_iter().find(|now| now.id() == page.id()) else {
                passed += 1;
                continue;
            };
            // Given a render meanwhile (by hand, or from another run): it
            // is no longer waiting for art.
            if !pw_core::comic::renders(&data, page.id()).is_empty() {
                passed += 1;
                continue;
            }
            let style = pw_core::comic::load_comic(&data).style;
            let people = pw_core::characters::load(&ui.data.peek());
            let prompt = match page.prompt(output, &style, &people) {
                Ok(prompt) => prompt,
                Err(why) => {
                    ui.gen.write().batch = None;
                    return say(ui, format!("Stopped at {} ({} of {total}): {why}", page.name, at + 1), true);
                }
            };
            generate_comic(ui, data.clone(), page.id().to_string(), output, prompt, page.art_pass(), page.negative_prompt.clone());
            // Not sent at all: the reason is already in the status line.
            let sent = ui.gen.peek().busy();
            idle().await;
            if ui.gen.peek().batch.is_none() {
                return;
            }
            if !sent || ui.gen.peek().failed {
                ui.gen.write().batch = None;
                let why = ui.gen.peek().status.clone();
                return say(ui, format!("Stopped at {} ({} of {total}). {why}", page.name, at + 1), true);
            }
        }
        ui.gen.write().batch = None;
        let made = total - passed;
        let pages = |n: usize| if n == 1 { "page" } else { "pages" };
        say(ui, match passed {
            0 => format!("Art made for {made} {}.", pages(made)),
            _ => format!("Art made for {made} {}; {passed} passed over (given a render or deleted meanwhile).", pages(made)),
        }, false);
    });
}

pub(crate) fn letter_comic(ui: Ui, data: std::path::PathBuf, page: String, render: String, prompt: String) {
    queue_prompt(ui, || prompt, "There is no lettering to add to this render.", Some(ComicRun {
        data, page, output: Output::LetteringEdit, art_pass: None, input_render: Some(render), negative_prompt: None, swap: None, style_test: None, panel: None,
    }));
}

/// Remove text and balloons with the edit workflow the Lettering tab uses;
/// with none chosen yet, the bundled Ideogram 4.6 edit becomes it first.
pub(crate) fn remove_text(ui: Ui, data: std::path::PathBuf, page: String, render: String, art_pass: Option<ArtPass>) {
    if ui.gen.peek().lettering.is_some() {
        return clean_comic_art(ui, data, page, render, art_pass);
    }
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Checking ComfyUI for Ideogram 4.6…", false);
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let (nodes, missing, reached) = ideogram_edit(address).await;
        if !reached {
            return say(ui, "ComfyUI did not answer. Is it running?", true);
        }
        if !missing.is_empty() {
            return say(ui, format!("Remove text uses Ideogram 4.6 edit, and ComfyUI does not have: {}. Add them, or pick another edit workflow.", missing.join(", ")), true);
        }
        let workflow = LetteringWorkflow {
            nodes,
            name: Some(IDEOGRAM_LETTERING.into()),
            target: Some(("5".into(), "value".into())),
            image_node: Some("55".into()),
        };
        if set_lettering_workflow(ui, workflow) {
            clean_comic_art(ui, data, page, render, art_pass);
        }
    });
}

pub(crate) fn clean_comic_art(ui: Ui, data: std::path::PathBuf, page: String, render: String, art_pass: Option<ArtPass>) {
    let prompt = "Restore an unlettered comic art plate. Remove every speech balloon, thought bubble, caption box, floating text, and lettered sound effect, including their outlines and tails. Reconstruct the illustration behind each removed item using the neighboring art. Remove readable lettering from signs and screens while retaining their shapes, lighting and pictograms. Keep every object and prop exactly where it is, including cups, mugs, tools and anything a character holds: words printed on an object are not a balloon, so the object stays. Steam, smoke and motion lines are art, not text. If the picture has no lettering, change nothing. Keep the panel borders, gutters, exact framing, character faces and poses, palette and all other artwork in place. Do not add any writing, balloons, borders or panels.";
    queue_prompt(ui, || prompt.into(), "Choose a comic art render to clean.", Some(ComicRun {
        data, page, output: Output::CleanArt, art_pass, input_render: Some(render), negative_prompt: None, swap: None, style_test: None, panel: None,
    }));
}

pub(crate) fn swap_comic_characters(
    mut ui: Ui,
    data: std::path::PathBuf,
    page: &pw_core::comic::Page,
    render: &pw_core::comic::Render,
    replacements: &[pw_core::comic::CharacterReplacement],
    panels: &[usize],
) {
    let result = (|| {
        let layout = render.swap_layout(page);
        let art_pass = page.swap_art_pass(render, replacements, panels.len() == layout.panels.len())?;
        let library = ui.data.peek();
        let people = pw_core::characters::load(&library);
        let prompt = pw_core::comic::character_swap_prompt(replacements, &people)?;
        let references = replacements.iter().map(|swap| {
            let person = people.iter().find(|person| person.id() == swap.to).ok_or("The replacement character is missing.")?;
            let file = if swap.picture == 0 { person.reference_sheet_file(&library) } else { person.reference_file(&library, swap.picture) };
            file.ok_or_else(|| format!("{} needs a saved reference picture.", person.get("name")))
        }).collect::<Result<Vec<_>, _>>()?;
        let file = pw_core::comic::render_image(&data, page.id(), &render.id)
            .ok_or("Could not find the source render.")?.0;
        let regions = pw_core::comic::edit_regions(layout, &file, panels)?;
        let prompts = replacements.iter().map(|replacement| {
            let prompt = pw_core::comic::character_swap_prompt(std::slice::from_ref(replacement), &people)?;
            Ok(format!(
                "Image 1 is a single cropped comic panel. Trace the person's existing outline and keep the exact head angle, body angle, limb positions and gaze. Ignore the reference's pose and use it only to transfer the new identity and costume. If the specified person is absent, return image 1 unchanged.\n\n{prompt}"
            ))
        }).collect::<Result<Vec<_>, String>>()?;
        Ok::<_, String>((art_pass, prompt, references, regions, prompts))
    })();
    let (art_pass, prompt, references, regions, prompts) = match result {
        Ok(run) => run,
        Err(error) => return ui.toast("error", error),
    };
    if ui.gen.peek().busy() {
        return;
    }
    // The swap runs on the bundled Ideogram 4.6 edit graph: its models are
    // looked for in ComfyUI first, and a missing one is named before the run.
    // The run counts as being sent from now, so a second press is not
    // taken and Cancel stops it.
    let (page, render) = (page.id().to_string(), render.id.clone());
    let address = ui.gen.peek().settings.address.clone();
    let send = {
        let mut g = ui.gen.write();
        g.submitting = true;
        g.sending = true;
        g.sends += 1;
        g.sends
    };
    say(ui, "Checking ComfyUI for the Ideogram 4.6 edit models…", false);
    // Tied to the app state, not the Comic view, so it ends even if the
    // view closes meanwhile.
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let (recipe, missing, _) = ideogram_edit(address).await;
        // Cancelled meanwhile: Cancel has said so already.
        if ui.gen.peek().sends != send {
            return;
        }
        {
            let mut g = ui.gen.write();
            g.submitting = false;
            g.sending = false;
        }
        if !missing.is_empty() {
            return say(ui, format!("Character swap uses Ideogram 4.6 edit, and ComfyUI does not have: {}. Add them to ComfyUI's models folder, then try again.", missing.join(", ")), true);
        }
        let swap = SwapRun { recipe, references, regions, prompts };
        queue_prompt(ui, || prompt, "Choose which characters to replace.", Some(ComicRun {
            data, page, output: Output::CharacterSwap, art_pass: Some(art_pass),
            input_render: Some(render), negative_prompt: None, swap: Some(swap), style_test: None, panel: None,
        }));
    });
}

struct ComicRun {
    data: std::path::PathBuf,
    page: String,
    output: Output,
    art_pass: Option<ArtPass>,
    input_render: Option<String>,
    negative_prompt: Option<String>,
    swap: Option<SwapRun>,
    style_test: Option<comfy::StyleSetup>,
    /// A panel drawn on its own: its index and the size it is drawn at.
    panel: Option<(usize, (u32, u32))>,
}

struct SwapRun {
    /// The bundled Ideogram edit graph, its models found in ComfyUI.
    recipe: Map<String, Value>,
    references: Vec<std::path::PathBuf>,
    regions: Vec<pw_core::comic::EditRegion>,
    prompts: Vec<String>,
}

fn queue_prompt(mut ui: Ui, prompt: impl FnOnce() -> String, empty: &str, comic: Option<ComicRun>) {
    let g = ui.gen.peek().clone();
    if g.busy() {
        return;
    }
    ui.gen.write().comic_page = comic.as_ref().map(|run| run.page.clone());
    let source = comic.as_ref().and_then(|run| run.input_render.as_deref().map(|id| (run, id)));
    let style_test = comic.as_ref().and_then(|run| run.style_test.clone());
    let adopted = comic.as_ref().filter(|run| run.input_render.is_none() && run.style_test.is_none())
        .and_then(|run| comfy::StyleSetup::load(&run.data.join("style-lab/active-workflow.json")));
    let custom = style_test.as_ref().or(adopted.as_ref());
    let swap_workflow = comic.as_ref().and_then(|run| run.swap.as_ref()).map(character_swap_workflow);
    let (workflow, target, upload, workflow_name) = if let Some((run, id)) = source {
        let Some(edit) = swap_workflow.as_ref().or(g.lettering.as_ref()) else {
            ui.gen.write().open = true;
            return say(ui, "Open an image-edit graph in Workflow and choose Use for Lettering.", true);
        };
        let (Some(prompt), Some(input)) = (edit.prompt_target(), edit.image_target()) else {
            ui.gen.write().open = true;
            return say(ui, "Choose the page image and prompt inputs for the lettering workflow.", true);
        };
        let Some((file, mime)) = pw_core::comic::render_image(&run.data, &run.page, id) else {
            return say(ui, "The selected render is missing from the library.", true);
        };
        let extension = file.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let filename = format!("{}-{id}.{extension}", run.page);
        (&edit.nodes, prompt, Some((input.node, file, mime, filename)), edit.name.clone())
    } else if let Some(setup) = custom {
        let Some(target) = setup.prompt_target() else {
            return say(ui, "Choose a prompt input in Style Lab first.", true);
        };
        (&setup.nodes, target, None, setup.name.clone().or_else(|| Some("Style Lab workflow".into())))
    } else {
        let (Some(workflow), Some(target)) = (g.workflow.as_ref(), g.target()) else {
            if g.workflow.is_some() {
                ui.gen.write().open = true;
                return say(ui, "PromptWaffle could not tell which text box of this workflow is the prompt. Choose it under Prompt goes to in the Generate panel.", true);
            }
            return say(ui, "Choose a workflow first. The ones that come with PromptWaffle, at the top of the Generate panel, are the quickest start; or use the one open in Workflow, or the one ComfyUI last ran.", true);
        };
        (workflow, target, None, g.workflow_label())
    };
    let prompt = prompt();
    if prompt.trim().is_empty() {
        return say(ui, empty, true);
    }
    // A Moss layout is JSON that only a Moss model reads: any other model
    // draws its words. Said once for a workflow; the next press sends it.
    if comic.as_ref().is_some_and(|run| run.output == Output::Moss && run.input_render.is_none()) && !comfy::loads_moss(workflow) && !g.moss_warned {
        ui.gen.write().moss_warned = true;
        ui.gen.write().batch = None;
        let way_out = if custom.is_some() {
            "This comic renders with its Style Lab setup, whatever the Generate panel shows: switch the page to Prose, or press Stop Style Lab setup beside Workflow to use the Generate panel's choice."
        } else {
            "Switch the page to Prose, or load the Moss workflow in the Generate panel."
        };
        return say(ui, format!("{MOSS_WARNING} {way_out} Press Generate again to send it anyway."), true);
    }
    let seed = style_test.as_ref().map_or(g.settings.seed, |setup| setup.seed);
    let Some(mut prepared) = comfy::prepare(workflow, &target, &prompt, Some(seed)) else {
        return say(ui, "The workflow no longer has the node the prompt goes to. Pick another.", true);
    };
    if let Some(negative) = comic.as_ref().and_then(|run| run.negative_prompt.as_deref()) {
        if let Some(negative_target) = comfy::negative_target(workflow, &target) {
            comfy::put_prompt(&mut prepared, &negative_target, negative);
        }
    }
    // New page art is made at the page's own size when the workflow has a
    // size to set; an edit of a render keeps that render's size.
    if let Some((width, height)) = comic.as_ref().filter(|run| run.input_render.is_none()).and_then(|run| run.art_pass.as_ref()).map(|pass| pass.size()) {
        if comfy::put_canvas_size(&mut prepared, comfy::CanvasSize { width: width as u32, height: height as u32 }).is_none() {
            if adopted.is_some() {
                return say(ui, "The Style Lab workflow cannot use this page's dimensions. Apply a workflow with editable dimensions.", true);
            }
            // The run goes on: the picture is still usable, at the workflow's size.
            ui.toast("info", format!("Page size not applied: this workflow has no image size PromptWaffle can set, so the picture comes out at the workflow's own size, not the page's {width:.0} × {height:.0}. Lettering placed by hand may not line up."));
        }
    }
    // A Style Lab test is drawn at the comic's page size, so it shows how a
    // page will look (it ran at the Generate panel's size before).
    if let Some(run) = comic.as_ref().filter(|run| run.style_test.is_some()) {
        if let Some(page) = pw_core::comic::pages(&run.data).into_iter().find(|p| p.id() == run.page) {
            let _ = comfy::put_canvas_size(&mut prepared, comfy::CanvasSize { width: page.layout.width as u32, height: page.layout.height as u32 });
        }
    }
    if let Some((_, (width, height))) = comic.as_ref().and_then(|run| run.panel) {
        if comfy::put_canvas_size(&mut prepared, comfy::CanvasSize { width, height }).is_none() {
            ui.gen.write().batch = None;
            return say(ui, "This workflow has no image size PromptWaffle can set, so it cannot draw a panel at the panel's size. Use a workflow with an Empty Latent Image (or set one in Style Lab).", true);
        }
    }
    if comic.is_none() {
        if let Some(size) = g.settings.board_size {
            if comfy::put_canvas_size(&mut prepared, size).is_none() {
                return say(ui, "This workflow no longer has an editable image size. Reload it from ComfyUI.", true);
            }
        }
    }
    // This run has its seed; the field moves on to the next run's.
    let send = {
        let mut state = ui.gen.write();
        state.submitting = true;
        state.sending = true;
        state.sends += 1;
        if style_test.is_none() {
            state.settings.seed = g.settings.seed_mode.next(seed, random_seed());
        }
        state.sends
    };
    save_settings(ui);
    let address = g.settings.address.clone();
    let unload = crate::assistant::unload_before_generate(ui);
    let references = comic.as_ref().and_then(|run| run.swap.as_ref()).map(|run| run.references.clone()).unwrap_or_default();
    say(ui, if !references.is_empty() { "Uploading page and character sheets…" }
        else if upload.is_some() { "Uploading page to ComfyUI…" } else { "Sending to ComfyUI…" }, false);
    let style_run = style_test.is_some();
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
            if let Some((node, file, mime, filename)) = upload {
                let image = upload_page(&a, &file, mime, &filename)?;
                if !comfy::put_input_image(&mut prepared, &node, &image) {
                    return Err("The page image input is missing from the lettering workflow.".into());
                }
            }
            for (i, file) in references.iter().enumerate() {
                let extension = file.extension().and_then(|part| part.to_str())
                    .filter(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
                    .ok_or("The character reference needs a valid image extension.")?;
                let filename = format!("swap-character-{}.{extension}", i + 1);
                let image = upload_page(&a, file, pw_core::images::mime_for(&filename), &filename)?;
                if !comfy::put_input_image(&mut prepared, &(201 + i * 2).to_string(), &image) {
                    return Err("The character reference input is missing from the edit workflow.".into());
                }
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
        let (shots, saved, saved_panel, save_error) = tokio::task::spawn_blocking(move || {
            let shots: Vec<_> = images.iter().filter_map(|i| fetch_shot(&address, i, &prompt, seed)).collect();
            let mut saved = None;
            let mut saved_panel = None;
            let mut save_error = None;
            if let Some(run) = comic.as_ref().filter(|run| run.panel.is_some()) {
                let panel = run.panel.map(|(i, _)| i).unwrap_or_default();
                for shot in &shots {
                    let kept = shot_bytes(shot).ok_or_else(|| std::io::Error::other("The picture could not be read"))
                        .and_then(|bytes| pw_core::comic::save_panel_try(&run.data, &run.page, &bytes))
                        .and_then(|(id, w, h)| {
                            let mut page = pw_core::comic::pages(&run.data).into_iter().find(|p| p.id() == run.page)
                                .ok_or_else(|| std::io::Error::other("The page for this panel no longer exists"))?;
                            let art = page.panel_art_mut(panel);
                            art.tries.push(id.clone());
                            art.chosen = Some((id.clone(), w, h));
                            pw_core::comic::save_page(&run.data, &page)?;
                            Ok((id, w, h))
                        });
                    match kept {
                        Ok((id, w, h)) => saved_panel = Some((run.page.clone(), panel, id, w, h)),
                        Err(error) => save_error = Some(error.to_string()),
                    }
                }
            } else if let Some(run) = comic {
                for shot in &shots {
                    let stored = shot_bytes(shot).ok_or_else(|| std::io::Error::other("The picture could not be read"))
                        .and_then(|bytes| pw_core::comic::save_render_with_workflow(&run.data, &run.page, run.output, &prompt, seed, run.art_pass.clone(), workflow_name.clone(), &bytes));
                    match stored {
                        Ok(render) => {
                            if let Some(setup) = &style_test {
                                let result = pw_core::comic::render_image(&run.data, &run.page, &render.id)
                                    .and_then(|(file, _)| file.parent().map(|folder| folder.join("setup.json")))
                                    .ok_or_else(|| std::io::Error::other("The style test image is missing"))
                                    .and_then(|path| setup.save(&path));
                                if let Err(error) = result {
                                    save_error = Some(error.to_string());
                                }
                            } else {
                                saved = Some((run.page.clone(), render.id));
                            }
                        }
                        Err(error) => save_error = Some(error.to_string()),
                    }
                }
            }
            (shots, saved, saved_panel, save_error)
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
            if !style_run || save_error.is_some() {
                g.shots.splice(0..0, shots);
                g.shots.truncate(KEEP);
            }
            if let Some(saved) = saved {
                g.last_comic_render = Some(saved);
            }
            if let Some(kept) = saved_panel {
                g.panel_try = Some(kept);
            }
            if save_error.is_some() {
                g.open = true;
            }
        }
        if let Some(error) = save_error {
            return say(ui, format!("Could not keep every image on the comic page. The images are in Generate. {error}"), true);
        }
        say(ui, format!("Done in {} s: {n} {}.", started.elapsed().as_secs(), if n == 1 { "picture" } else { "pictures" }), false);
    });
}

/// Stop waiting, and tell ComfyUI to drop the run (queued or running).
pub(crate) fn cancel(mut ui: Ui) {
    if ui.gen.peek().batch.is_some() {
        ui.gen.write().batch = None;
    }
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
    let mut was_in_style_lab = use_signal(|| false);
    use_effect(move || {
        let in_style_lab = *ui.comic_view.read() && *ui.comic_style_lab.read();
        if *was_in_style_lab.peek() && !in_style_lab {
            ui.gen.write().open = false;
        }
        was_in_style_lab.set(in_style_lab);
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
    let on_board = !*ui.comic_view.read() && !*ui.workflow_view.read();
    // On the Prompts board the panel stays, unless the Assistant has the
    // right side (opening Generate closes it, as before).
    if !g.open && !(on_board && !ui.assistant.read().open) {
        return rsx! {};
    }
    let model_list = models.read().clone().unwrap_or_default();
    let saved_styles = pw_core::style_library::styles(&ui.data.read());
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
    let comic = *ui.comic_view.read();
    let nodes = g.workflow.as_ref().map_or(0, Map::len);
    let size = (!comic || *ui.comic_style_lab.read()).then(|| {
        let default = comfy::canvas_size(g.workflow.as_ref()?)?;
        Some(g.settings.board_size.unwrap_or(default))
    }).flatten();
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
            // As Style Lab's: one list, its first line the workflow in use.
            // It returns to that line after each pick, so picking the same
            // entry again loads it again.
            label { class: "generate-field", span { "Workflow" }
            select {
                id: "generateWorkflowPick", disabled: busy,
                onchange: {
                    let list = model_list.clone();
                    let styles = saved_styles.clone();
                    move |e: FormEvent| {
                        let value = e.value();
                        if value == "last" {
                            use_last_run(ui);
                        } else if value == "open" {
                            use_open_workflow(ui, WorkflowUse::Generate);
                        } else if let Some(index) = value.strip_prefix("bundled-").and_then(|i| i.parse::<usize>().ok()) {
                            use_bundled_art(ui, index);
                        } else if let Some((family, file)) = value.strip_prefix("model-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| list.get(i).cloned()) {
                            use_model(ui, family, file);
                        } else if let Some(style) = value.strip_prefix("style-").and_then(|id| styles.iter().find(|s| s.id == id)) {
                            use_setup(ui, style.setup.clone(), Some(style.name.clone()));
                            say(ui, format!("Workflow and settings of the style “{}” loaded.", style.name), false);
                        }
                    }
                },
                option { value: "", selected: true, disabled: true,
                    if let Some(name) = g.workflow_label() { "{name} · {nodes} nodes" } else { "Choose a workflow…" }
                }
                for (index, (name, what, _)) in ART_WORKFLOWS.into_iter().enumerate() {
                    option { value: "bundled-{index}", "{name} · {what}" }
                }
                for (family, start, run) in model_groups.iter() {
                    optgroup { label: "{family}",
                        for (offset, name) in run.iter().enumerate() {
                            option { value: "model-{start + offset}", "{family} · {name}" }
                        }
                    }
                }
                if !saved_styles.is_empty() {
                    optgroup { label: "Saved styles",
                        for style in saved_styles.iter() {
                            option { value: "style-{style.id}", "{style.name}" }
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
                    "Pick one that comes with PromptWaffle, a model ComfyUI has, a saved style, the one open in the Workflow view, or the one ComfyUI last ran."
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
            if comic || *ui.workflow_view.read() {
                LetteringSettings {}
            }
            // As Style Lab: every setting the workflow has, and its LoRAs.
            if on_board {
                if let Some(nodes) = g.workflow.clone() {
                    crate::style_workflow::WorkflowEditor {
                        value: comfy::StyleSetup { nodes, target: g.settings.target.clone(), name: g.workflow_label(), seed: g.settings.seed, seed_mode: g.settings.seed_mode },
                        busy,
                        basics_elsewhere: true,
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
                } else if !comic {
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

#[component]
fn LetteringSettings() -> Element {
    let ui = use_context::<Ui>();
    let state = ui.gen.read();
    let busy = state.busy();
    let edit = state.lettering.as_ref();
    let edit_name = edit.and_then(|edit| edit.name.as_deref()).unwrap_or("Unnamed edit workflow");
    let selected_image = edit.and_then(LetteringWorkflow::image_target);
    let selected_prompt = edit.and_then(LetteringWorkflow::prompt_target);
    rsx! {
        section { class: "generate-field", aria_label: "Lettering workflow settings",
            span { "Lettering workflow" }
            if let Some(edit) = edit {
                p { class: "generate-note", "{edit_name}" }
                label { class: "generate-field",
                    span { "Page image input" }
                    select {
                        id: "letteringImageInput",
                        disabled: busy,
                        onchange: move |e: FormEvent| {
                            let mut edit = ui.gen.peek().lettering.clone();
                            if let Some(edit) = &mut edit {
                                edit.image_node = Some(e.value());
                            }
                            if let Some(edit) = edit { set_lettering_workflow(ui, edit); }
                        },
                        option { value: "", disabled: true, selected: selected_image.is_none(), "Choose Load Image node" }
                        for image in comfy::image_targets(&edit.nodes) {
                            option {
                                key: "{image.node}", value: "{image.node}",
                                selected: selected_image.as_ref().is_some_and(|selected| selected.node == image.node),
                                "{image.label}"
                            }
                        }
                    }
                }
                label { class: "generate-field",
                    span { "Lettering prompt input" }
                    select {
                        id: "letteringPromptInput",
                        disabled: busy,
                        onchange: move |e: FormEvent| {
                            let value = e.value();
                            if let Some((node, input)) = value.rsplit_once(':') {
                                let edit = ui.gen.peek().lettering.clone();
                                if let Some(mut edit) = edit {
                                    edit.target = Some((node.to_string(), input.to_string()));
                                    set_lettering_workflow(ui, edit);
                                }
                            }
                        },
                        for target in comfy::targets(&edit.nodes) {
                            option {
                                key: "{target.node}:{target.input}", value: "{target.node}:{target.input}",
                                selected: selected_prompt.as_ref() == Some(&target),
                                "{target.label} · {target.input}"
                            }
                        }
                    }
                }
            } else {
                p { class: "generate-note", "Open an image-edit graph in Workflow, then choose Use for Lettering." }
            }
            button {
                id: "generateUseLetteringBtn",
                class: "generate-btn",
                disabled: busy,
                onclick: move |_| use_open_workflow(ui, WorkflowUse::Lettering),
                Icon { name: "edit-3" }
                " Use the open workflow for lettering"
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
        let projects = pw_core::comic_projects::list(&data);
        for character in characters::load(&data) {
            let folder = if character.project_id().is_empty() {
                "Shared"
            } else {
                projects.iter().find(|(id, _)| id == character.project_id())
                    .map(|(_, name)| name.as_str()).unwrap_or("Unavailable project")
            };
            let label = format!("{} · {folder}", character.get("name"));
            records.push((character.id().to_owned(), label, character));
        }
        records.sort_by_key(|(_, label, _)| label.to_lowercase());
    }
    let target = records.iter().find(|(id, _, _)| id == &selected_id).map(|(_, _, c)| c.clone());
    // The picture can be the profile picture, replace one of the character's
    // reference pictures (by its name), or be a new one while fewer than four.
    let references = target.as_ref().map(|c| c.references()).unwrap_or_default();
    let free = target.as_ref().and_then(|c| characters::REFERENCE_SLOTS.into_iter().find(|&n| c.get(&format!("imagePath{n}")).is_empty()));
    let free_name = free.map(|n| format!("New: Reference picture {}", n - 1)).unwrap_or_default();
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
                                option { value: "ref-{n}", selected: active_role == ImageRole::Reference(n), "{free_name}" }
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

/// The Prompts / Comic / Workflow switch at the start of the toolbar.
#[component]
pub fn ViewSwitch() -> Element {
    let mut ui = use_context::<Ui>();
    let workflow = *ui.workflow_view.read();
    let comic = *ui.comic_view.read();
    let mut show = move |comic: bool, workflow: bool| {
        // Coming to the Comic view from elsewhere lands on its Start tab,
        // without the Generate panel: on the board it shows whatever its
        // open flag says, so a flag set there followed him into Comic.
        if comic && !*ui.comic_view.peek() {
            ui.comic_start.set(true);
            ui.gen.write().open = false;
        }
        ui.comic_view.set(comic);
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
                class: if workflow || comic { "view-switch-btn" } else { "view-switch-btn active" },
                title: "The prompt board",
                aria_pressed: "{!workflow && !comic}",
                onclick: move |_| show(false, false),
                Icon { name: "layout" }
                " "
                span { "Prompts" }
            }
            button {
                id: "viewComicBtn",
                class: if comic { "view-switch-btn active" } else { "view-switch-btn" },
                title: "Comic pages: panels and a prompt for each",
                aria_pressed: "{comic}",
                onclick: move |_| show(true, false),
                Icon { name: "grid" }
                " "
                span { "Comic" }
            }
            button {
                id: "viewWorkflowBtn",
                class: if workflow { "view-switch-btn active" } else { "view-switch-btn" },
                title: "ComfyUI's workflow editor, inside this window",
                aria_pressed: "{workflow}",
                onclick: move |_| show(false, true),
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
                    onclick: move |_| use_open_workflow(ui, WorkflowUse::Generate),
                    Icon { name: "play" }
                    " Use for Generate"
                }
                button {
                    id: "workflowUseForLetteringBtn",
                    class: "workflow-reload",
                    title: "Use this image-edit graph for the comic's lettering pass",
                    disabled: busy,
                    onclick: move |_| use_open_workflow(ui, WorkflowUse::Lettering),
                    Icon { name: "edit-3" }
                    " Use for Lettering"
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
