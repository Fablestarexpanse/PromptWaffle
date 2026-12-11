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
use std::time::Duration;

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

fn random_seed() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

#[derive(Clone, PartialEq, Default)]
pub struct Gen {
    pub open: bool,
    pub settings: Settings,
    pub workflow: Option<Map<String, Value>>,
    pub lettering: Option<LetteringWorkflow>,
    /// The queue request is in flight and has not returned a run id yet.
    submitting: bool,
    /// The id of the run being waited for.
    pub running: Option<String>,
    /// Origin of the current or most recently submitted comic run.
    pub comic_page: Option<String>,
    /// Page and render identifiers for the most recent image saved to a page.
    pub last_comic_render: Option<(String, String)>,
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
    fn target(&self) -> Option<Target> {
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
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// "Could not reach ComfyUI at <address>" for a connection that failed.
fn unreachable(address: &str, e: impl std::fmt::Display) -> String {
    format!("Could not reach ComfyUI at {}: {e}", comfy::base(address))
}

fn get_json(address: &str, path: &str) -> Result<Value, String> {
    let text = agent()
        .get(&format!("{}{path}", comfy::base(address)))
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| unreachable(address, e))?;
    serde_json::from_str(&text).map_err(|_| format!("{} did not answer as ComfyUI does", comfy::base(address)))
}

/// POST JSON; the status and the answer (Null when it is not JSON).
fn post_json(address: &str, path: &str, body: &Value) -> Result<(u16, Value), String> {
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

fn fetch_shot(address: &str, image: &comfy::Image, prompt: &str, seed: u64) -> Option<Shot> {
    let mut r = agent().get(&comfy::view_url(address, image)).call().ok()?;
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

fn save_settings(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let saved = ui.gen.peek().settings.save(&data);
    if let Err(e) = saved {
        ui.toast("error", format!("Could not save the Generate settings: {e}"));
    }
}

pub(crate) fn set_seed(mut ui: Ui, value: &str) {
    if let Ok(seed) = value.trim().parse::<u64>() {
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

/// Take the workflow ComfyUI last ran as the one to generate with.
fn use_last_run(ui: Ui) {
    let address = ui.gen.peek().settings.address.clone();
    say(ui, "Asking ComfyUI for its last run…", false);
    spawn(async move {
        let got = tokio::task::spawn_blocking(move || get_json(&address, "/history?max_items=1"))
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
        let workflow = match got.map(|h| comfy::workflow_from_history(&h)) {
            Ok(Some(w)) => w,
            Ok(None) => return say(ui, "ComfyUI has no finished run yet. Run your workflow once in ComfyUI, then try again.", true),
            Err(e) => return say(ui, e, true),
        };
        adopt(ui, workflow, None);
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

pub(crate) const IDEOGRAM_LETTERING: &str = "Ideogram 4.6 edit";

/// The bundled Ideogram 4.6 image-edit graph as the lettering workflow, with
/// its page and prompt inputs already chosen. It needs the Ideogram 4.6 Dev
/// models that ComfyUI's own "Ideogram 4.6 Dev: Image Edit" template uses;
/// ComfyUI names any that are missing when a run is sent.
pub(crate) fn use_ideogram_lettering(ui: Ui) {
    let nodes: Map<String, Value> = serde_json::from_str(include_str!("../assets/ideogram46_lettering.json"))
        .expect("bundled lettering workflow");
    let workflow = LetteringWorkflow {
        nodes,
        name: Some(IDEOGRAM_LETTERING.into()),
        target: Some(("5".into(), "value".into())),
        image_node: Some("55".into()),
    };
    if set_lettering_workflow(ui, workflow) {
        say(ui, "Ideogram 4.6 edit is the lettering workflow.", false);
    }
}

/// What to ask an edit model for when the page already carries lettering
/// drawn by the app: redraw it as comic lettering, same words, same places.
/// `placed` is the prompt the app's own lettering take was made from; its
/// rows tell the model the exact words.
pub(crate) fn polish_prompt(placed: &str) -> String {
    let rows = placed.split_once("\n\n").map_or(placed, |(_, rows)| rows).trim();
    format!("This comic page has placeholder lettering: plain white speech balloons, thought bubbles and caption boxes with plain typed text, and plain sound-effect words. Redraw every one of them as professional hand-lettered comic book lettering that matches the artwork: bold upper-case comic lettering inside inked balloons, each tail pointing at its speaker, captions in neat boxes, sound effects as drawn display lettering. Keep each one in the place and panel it is in now, sized to fit that panel without covering faces. Keep every word exactly as written, with the same spelling and punctuation, and add no other text. Change nothing else in the image.\n\nThe lettering on the page, for the exact words:\n{rows}")
}

fn adopt_lettering(ui: Ui, nodes: Map<String, Value>, name: Option<String>) {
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
enum WorkflowUse { Generate, Lettering }

fn use_open_workflow(mut ui: Ui, purpose: WorkflowUse) {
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
                    return match purpose {
                        WorkflowUse::Generate => adopt(ui, nodes.clone(), name),
                        WorkflowUse::Lettering => adopt_lettering(ui, nodes.clone(), name),
                    };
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

/// Send the same output the Comic view shows and copies.
pub fn generate_comic(mut ui: Ui, data: std::path::PathBuf, page: String, output: Output, prompt: String, art_pass: ArtPass) {
    if ui.gen.peek().target().is_none() {
        ui.gen.write().open = true;
    }
    queue_prompt(ui, || prompt, "Choose a comic output with a prompt first.", Some(ComicRun {
        data, page, output, art_pass: Some(art_pass), input_render: None,
    }));
}

pub(crate) fn letter_comic(ui: Ui, data: std::path::PathBuf, page: String, render: String, prompt: String) {
    queue_prompt(ui, || prompt, "There is no lettering to add to this render.", Some(ComicRun {
        data, page, output: Output::LetteringEdit, art_pass: None, input_render: Some(render),
    }));
}

pub(crate) fn clean_comic_art(ui: Ui, data: std::path::PathBuf, page: String, render: String, art_pass: ArtPass) {
    let prompt = "Restore an unlettered comic art plate. Remove every speech balloon, thought bubble, caption box, floating text, and lettered sound effect, including their outlines and tails. Reconstruct the illustration behind each removed item using the neighboring art. Remove readable lettering from signs and screens while retaining their shapes, lighting and pictograms. Keep the panel borders, gutters, exact framing, character faces and poses, palette and all other artwork in place. Do not add any writing, balloons, borders or panels.";
    queue_prompt(ui, || prompt.into(), "Choose a comic art render to clean.", Some(ComicRun {
        data, page, output: Output::CleanArt, art_pass: Some(art_pass), input_render: Some(render),
    }));
}

struct ComicRun {
    data: std::path::PathBuf,
    page: String,
    output: Output,
    art_pass: Option<ArtPass>,
    input_render: Option<String>,
}

fn queue_prompt(mut ui: Ui, prompt: impl FnOnce() -> String, empty: &str, comic: Option<ComicRun>) {
    let g = ui.gen.peek().clone();
    if g.busy() {
        return;
    }
    ui.gen.write().comic_page = comic.as_ref().map(|run| run.page.clone());
    let source = comic.as_ref().and_then(|run| run.input_render.as_deref().map(|id| (run, id)));
    let (workflow, target, upload, workflow_name) = if let Some((run, id)) = source {
        let Some(edit) = &g.lettering else {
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
    } else {
        let (Some(workflow), Some(target)) = (g.workflow.as_ref(), g.target()) else {
            return say(ui, "Load a workflow first. Use the one open in Workflow or the one ComfyUI last ran.", true);
        };
        (workflow, target, None, g.workflow_label())
    };
    let prompt = prompt();
    if prompt.trim().is_empty() {
        return say(ui, empty, true);
    }
    let seed = g.settings.seed;
    let Some(mut prepared) = comfy::prepare(workflow, &target, &prompt, Some(seed)) else {
        return say(ui, "The workflow no longer has the node the prompt goes to. Pick another.", true);
    };
    // This run has its seed; the field moves on to the next run's.
    {
        let mut state = ui.gen.write();
        state.submitting = true;
        state.settings.seed = g.settings.seed_mode.next(seed, random_seed());
    }
    save_settings(ui);
    let address = g.settings.address.clone();
    let unload = crate::assistant::unload_before_generate(ui);
    say(ui, if upload.is_some() { "Uploading page to ComfyUI…" } else { "Sending to ComfyUI…" }, false);
    // Run for the lifetime of the owning app state, even if the view closes.
    dioxus::core::Runtime::current().spawn(ui.gen.origin_scope(), async move {
        let a = address.clone();
        let sent = tokio::task::spawn_blocking(move || {
            // The language model leaves the graphics card first; if that
            // fails the picture is still made.
            if let Some((server, model)) = unload {
                let _ = crate::assistant::unload(&server, &model);
            }
            if let Some((node, file, mime, filename)) = upload {
                let image = upload_page(&a, &file, mime, &filename)?;
                if !comfy::put_input_image(&mut prepared, &node, &image) {
                    return Err("The page image input is missing from the lettering workflow.".into());
                }
            }
            post_json(&a, "/prompt", &json!({"prompt": prepared, "client_id": "promptwaffle"}))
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
        let id = {
            let mut state = ui.gen.write();
            state.submitting = false;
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
        let outcome = loop {
            say(ui, format!("Generating… {} s", started.elapsed().as_secs()), false);
            tokio::time::sleep(Duration::from_secs(1)).await;
            // Cancel clears `running`.
            if ui.gen.peek().running.as_deref() != Some(&id) {
                return;
            }
            let (a, path) = (address.clone(), format!("/history/{id}"));
            match tokio::task::spawn_blocking(move || get_json(&a, &path)).await {
                Ok(Ok(history)) => match comfy::run_state(&history, &id) {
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
        let (shots, saved, save_error) = tokio::task::spawn_blocking(move || {
            let shots: Vec<_> = images.iter().filter_map(|i| fetch_shot(&address, i, &prompt, seed)).collect();
            let mut saved = None;
            let mut save_error = None;
            if let Some(run) = comic {
                for shot in &shots {
                    let stored = shot_bytes(shot).ok_or_else(|| std::io::Error::other("The picture could not be read"))
                        .and_then(|bytes| pw_core::comic::save_render_with_workflow(&run.data, &run.page, run.output, &prompt, seed, run.art_pass.clone(), workflow_name.clone(), &bytes));
                    match stored {
                        Ok(render) => saved = Some((run.page.clone(), render.id)),
                        Err(error) => save_error = Some(error.to_string()),
                    }
                }
            }
            (shots, saved, save_error)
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
            if let Some(saved) = saved {
                g.last_comic_render = Some(saved);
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

/// The toolbar button that shows or hides the panel.
#[component]
pub fn GenerateButton() -> Element {
    let mut ui = use_context::<Ui>();
    let open = ui.gen.read().open;
    rsx! {
        button {
            id: "generateToggleBtn",
            class: if open { "control-btn active" } else { "control-btn" },
            title: "Generate images from this board's prompt with ComfyUI",
            aria_pressed: "{open}",
            onclick: move |_| ui.gen.write().open = !open,
            Icon { name: "zap" }
            " "
            span { "Generate" }
        }
    }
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
    let g = ui.gen.read().clone();
    if !g.open {
        return rsx! {};
    }
    let targets = g.workflow.as_ref().map(comfy::targets).unwrap_or_default();
    let chosen = g.target();
    let busy = g.busy();
    let comic = *ui.comic_view.read();
    let nodes = g.workflow.as_ref().map_or(0, Map::len);
    rsx! {
        aside { id: "generatePanel", class: "generate-panel", aria_label: "Generate with ComfyUI",
            div { class: "generate-head",
                h3 { "Generate" }
                button {
                    class: "generate-close",
                    title: "Hide the Generate panel",
                    aria_label: "Hide the Generate panel",
                    onclick: move |_| ui.gen.write().open = false,
                    Icon { name: "x" }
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
                    onchange: move |e| {
                        let v = e.value();
                        ui.gen.write().settings.address = if v.trim().is_empty() { comfy::DEFAULT_ADDRESS.into() } else { v.trim().to_string() };
                        save_settings(ui);
                    },
                }
            }
            div { class: "generate-field",
                span { "Workflow" }
                p { class: "generate-note",
                    if nodes == 0 {
                        "None yet. Load the one open in the Workflow view, or the one ComfyUI last ran."
                    } else {
                        "{nodes} nodes loaded."
                    }
                }
                button {
                    id: "generateUseLastBtn",
                    class: "generate-btn",
                    disabled: busy,
                    onclick: move |_| use_last_run(ui),
                    Icon { name: "download" }
                    " Use ComfyUI's last run"
                }
                button {
                    id: "generateUseOpenBtn",
                    class: "generate-btn",
                    disabled: busy,
                    title: "Take the workflow open in the Workflow view. It does not have to be run first.",
                    onclick: move |_| use_open_workflow(ui, WorkflowUse::Generate),
                    Icon { name: "share-2" }
                    " Use the open workflow"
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
                            title: "Random draws a new seed, Hold keeps it, Forward adds 1, Back takes 1 away",
                            onchange: move |e| {
                                if let Some(mode) = SeedMode::from_name(&e.value()) {
                                    set_seed_mode(ui, mode);
                                }
                            },
                            for mode in SeedMode::ALL {
                                option { value: mode.name(), selected: g.settings.seed_mode == mode, "{mode.name()}" }
                            }
                        }
                    }
                }
            }
            if comic || *ui.workflow_view.read() {
                LetteringSettings {}
            }
            if g.running.is_some() {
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
                            button {
                                class: "generate-shot-act",
                                title: "Add this picture to the board as a reference image",
                                onclick: { let shot = shot.clone(); move |_| as_reference(ui, &shot) },
                                Icon { name: "image" }
                                "Reference"
                            }
                            button {
                                class: "generate-shot-act",
                                title: "Start a character with this picture as its reference image",
                                onclick: { let shot = shot.clone(); move |_| as_character(ui, &shot) },
                                Icon { name: "user-plus" }
                                "Character"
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
                                    crate::board::write_clipboard(&shot.prompt);
                                    ui.toast("success", "Prompt copied");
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

/// The Prompts / Comic / Workflow switch at the start of the toolbar.
#[component]
pub fn ViewSwitch() -> Element {
    let mut ui = use_context::<Ui>();
    let workflow = *ui.workflow_view.read();
    let comic = *ui.comic_view.read();
    let mut show = move |comic: bool, workflow: bool| {
        ui.comic_view.set(comic);
        ui.workflow_view.set(workflow);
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
fn open_editor(address: &str) -> Result<Editor, String> {
    use dioxus::desktop::wry::{WebContext, WebViewBuilder};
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
                     const over = document.querySelector('.image-viewer-overlay, [role=\"dialog\"], .context-menu');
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
                    span { "ComfyUI at {address}" }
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
