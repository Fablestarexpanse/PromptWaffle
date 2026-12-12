//! The Comic view's Edit tab: select part of a take and change it.
//! This first step holds the selection tools; the canvas work is in
//! `assets/comic_edit.js`, as the lettering layer's is in its own script.

use crate::icons::Icon;
use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use pw_core::comfy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const KREA_INPAINT: &str = include_str!("../assets/krea2_inpaint.json");
const IDEOGRAM_EDIT: &str = include_str!("../assets/ideogram46_lettering.json");

/// The models Fix can use.
#[derive(Clone, Copy, PartialEq)]
pub enum Model {
    /// True inpainting: only the selection is drawn. Quick and free with shapes.
    Krea,
    /// Redraws the whole square; better at changes that keep the shape.
    Ideogram,
}

impl Model {
    fn name(self) -> &'static str {
        match self { Model::Krea => "Krea 2", Model::Ideogram => "Ideogram 4.6" }
    }
}

const START_EDIT: &str = concat!(
    include_str!("../assets/comic_edit.js"),
    r#"
const plan = await dioxus.recv();
const layer = document.getElementById("comicEditLayer");
if (layer) startComicEdit(layer, plan);
"#
);

/// A panel of the layout, in layout units; the script scales it to the picture.
#[derive(Clone, PartialEq, Serialize)]
pub struct EditPanel {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// What the canvas needs to know besides the picture.
#[derive(Clone, PartialEq, Serialize)]
pub struct EditPlan {
    pub width: f64,
    pub height: f64,
    pub panels: Vec<EditPanel>,
}

/// A layer over the take: a full-page picture, clear where it changes nothing.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct EditLayer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
}

/// A model's answer, not yet kept: shown in the results strip.
#[derive(Clone, PartialEq)]
pub struct FixResult {
    pub number: usize,
    pub prompt: String,
    pub seed: u64,
    /// The full-page layer, as a PNG data URL.
    pub src: String,
    /// The changed square, small.
    pub thumb: String,
}

/// The take being edited: where its layers are kept.
#[derive(Clone, PartialEq)]
pub struct Target {
    pub data: PathBuf,
    pub page: String,
    pub render: String,
}

impl Target {
    fn folder(&self) -> PathBuf {
        self.data.join("comics").join("renders").join(&self.page).join(&self.render).join("edit")
    }
}

/// Everything the Edit tab's pieces share.
#[derive(Clone, Copy, PartialEq)]
pub struct EditState {
    pub selection: Signal<Selection>,
    pub results: Signal<Vec<FixResult>>,
    pub layers: Signal<Vec<EditLayer>>,
    /// What the last run said, and whether it failed.
    pub status: Signal<Option<(String, bool)>>,
    pub busy: Signal<bool>,
    pub target: Signal<Option<Target>>,
    runs: Signal<usize>,
}

pub fn use_edit_state() -> EditState {
    EditState {
        selection: use_signal(Selection::default),
        results: use_signal(Vec::new),
        layers: use_signal(Vec::new),
        status: use_signal(|| None),
        busy: use_signal(|| false),
        target: use_signal(|| None),
        runs: use_signal(|| 0),
    }
}

fn valid_layer_id(id: &str) -> bool {
    id.len() <= 32 && id.starts_with("layer-") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The take's layers, bottom first. A layer whose picture is missing is left out.
fn read_layers(target: &Target) -> Vec<EditLayer> {
    let folder = target.folder();
    let listed: Vec<EditLayer> = std::fs::read_to_string(folder.join("layers.json")).ok()
        .and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    listed.into_iter()
        .filter(|layer| valid_layer_id(&layer.id) && folder.join(format!("{}.png", layer.id)).is_file())
        .map(|layer| EditLayer { opacity: layer.opacity.clamp(0.0, 1.0), ..layer })
        .collect()
}

fn write_layers(target: &Target, layers: &[EditLayer]) -> Result<(), String> {
    let folder = target.folder();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(layers).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("layers.json"), text).map_err(|e| format!("Could not save the layers: {e}"))
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn from_data_url(url: &str) -> Option<Vec<u8>> {
    let encoded = url.strip_prefix("data:image/png;base64,")?;
    base64::engine::general_purpose::STANDARD.decode(encoded).ok()
}

/// The layers as the canvas takes them; `with_pictures` names those whose
/// picture it does not have yet.
fn layer_list(target: &Target, layers: &[EditLayer], with_pictures: &[String]) -> Value {
    Value::Array(layers.iter().map(|layer| {
        let mut item = json!({"id": layer.id, "visible": layer.visible, "opacity": layer.opacity});
        if with_pictures.contains(&layer.id) {
            if let Ok(bytes) = std::fs::read(target.folder().join(format!("{}.png", layer.id))) {
                item["src"] = Value::String(data_url(&bytes));
            }
        }
        item
    }).collect())
}

fn show_layers(list: Value) {
    let eval = document::eval(r#"const list = await dioxus.recv(); await document.getElementById("comicEditLayer")?.editLayers(list);"#);
    let _ = eval.send(list);
}

fn preview(src: Option<String>) {
    let eval = document::eval(r#"const src = await dioxus.recv(); await document.getElementById("comicEditLayer")?.editPreview(src);"#);
    let _ = eval.send(src);
}

/// Save a changed layer list and show it.
fn change_layers(mut edit: EditState, change: impl FnOnce(&mut Vec<EditLayer>)) {
    let Some(target) = edit.target.peek().clone() else { return };
    let mut layers = edit.layers.peek().clone();
    change(&mut layers);
    if let Err(e) = write_layers(&target, &layers) {
        edit.status.set(Some((e, true)));
        return;
    }
    show_layers(layer_list(&target, &layers, &[]));
    edit.layers.set(layers);
}

/// Keep a result as the top layer.
fn keep(mut edit: EditState, result: FixResult) {
    let Some(target) = edit.target.peek().clone() else { return };
    let Some(bytes) = from_data_url(&result.src) else { return };
    let layers = edit.layers.peek().clone();
    let next = layers.iter().filter_map(|l| l.id.strip_prefix("layer-")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
    let id = format!("layer-{next:04}");
    let folder = target.folder();
    if let Err(e) = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(folder.join(format!("{id}.png")), bytes)) {
        edit.status.set(Some((format!("Could not save the layer: {e}"), true)));
        return;
    }
    let words: String = result.prompt.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
    let mut layers = layers;
    layers.push(EditLayer { id: id.clone(), name: format!("Fix {}: {words}", result.number), visible: true, opacity: 1.0 });
    if let Err(e) = write_layers(&target, &layers) {
        edit.status.set(Some((e, true)));
        return;
    }
    preview(None);
    show_layers(layer_list(&target, &layers, &[id]));
    edit.layers.set(layers);
    edit.results.write().retain(|r| r.number != result.number);
}

/// Change the selected part with Krea 2: the canvas cuts a square round the
/// selection from what is visible, ComfyUI fills the selection in, and the
/// canvas pastes the answer back inside the selection as it was.
pub fn run_fix(ui: Ui, mut edit: EditState, prompt: String, strength: f64, model: Model) {
    if *edit.busy.peek() || edit.target.peek().is_none() {
        return;
    }
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        edit.status.set(Some(("Say what the selected part should become.".into(), true)));
        return;
    }
    edit.busy.set(true);
    edit.status.set(Some(("Preparing the selection…".into(), false)));
    let address = ui.gen.peek().settings.address.clone();
    spawn(async move {
        let started = std::time::Instant::now();
        let seed = crate::generate::random_seed() % (1 << 48);
        let outcome = fix(address, &prompt, seed, strength, model, edit).await;
        match outcome {
            Ok((src, thumb)) => {
                let number = { let mut runs = edit.runs.write(); *runs += 1; *runs };
                edit.results.write().push(FixResult { number, prompt, seed, src: src.clone(), thumb });
                preview(Some(src));
                edit.status.set(Some((format!("Fix {number} done in {} s. Keep it as a layer, or try again.", started.elapsed().as_secs()), false)));
            }
            Err(why) => edit.status.set(Some((why, true))),
        }
        edit.busy.set(false);
    });
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|e| Err(e.to_string()))
}

async fn fix(address: String, prompt: &str, seed: u64, strength: f64, model: Model, mut edit: EditState) -> Result<(String, String), String> {
    let mut prepare = document::eval(r#"
        const layer = document.getElementById("comicEditLayer");
        try { dioxus.send(layer.editPrepare()); } catch (e) { dioxus.send({error: e.message || String(e)}); }
    "#);
    let prepared: Value = prepare.recv().await.map_err(|e| e.to_string())?;
    if let Some(why) = prepared["error"].as_str() {
        return Err(why.to_string());
    }
    let job = prepared["job"].as_str().unwrap_or_default().to_string();
    let image = prepared["image"].as_str().and_then(from_data_url).ok_or("The canvas gave no picture.")?;
    let mask = prepared["mask"].as_str().and_then(from_data_url).ok_or("The canvas gave no mask.")?;
    edit.status.set(Some(("Checking ComfyUI for the models…".into(), false)));
    let graph = serde_json::from_str(if model == Model::Krea { KREA_INPAINT } else { IDEOGRAM_EDIT }).map_err(|e| e.to_string())?;
    let (graph, missing, reached) = crate::generate::resolve_models(address.clone(), graph).await;
    if !reached {
        return Err("ComfyUI did not answer. Is it running?".into());
    }
    if !missing.is_empty() {
        return Err(format!("ComfyUI does not have what {} needs: {}.", model.name(), missing.join(", ")));
    }
    let mut workflow = Value::Object(graph);
    if model == Model::Krea {
        workflow["5"]["inputs"]["text"] = json!(prompt);
        workflow["11"]["inputs"]["seed"] = json!(seed);
        workflow["11"]["inputs"]["denoise"] = json!(strength.clamp(0.05, 1.0));
    } else {
        workflow["5"]["inputs"]["value"] = json!(prompt);
        workflow["11"]["inputs"]["noise_seed"] = json!(seed);
        workflow["7"]["inputs"]["seed"] = json!(seed);
        workflow["18"]["inputs"]["filename_prefix"] = json!("promptwaffle/edit");
    }
    edit.status.set(Some(("Sent to ComfyUI…".into(), false)));
    let a = address.clone();
    let workflow = blocking(move || {
        let crop = crate::generate::upload_bytes(&a, image, "image/png", "edit-crop.png")?;
        if model == Model::Krea {
            workflow["7"]["inputs"]["image"] = json!(crop);
            workflow["8"]["inputs"]["image"] = json!(crate::generate::upload_bytes(&a, mask, "image/png", "edit-mask.png")?);
        } else {
            workflow["55"]["inputs"]["image"] = json!(crop);
        }
        Ok(workflow)
    }).await?;
    edit.status.set(Some((format!("{} is working on it…", model.name()), false)));
    let bytes = run_graph(&address, workflow).await?;
    let mut paste = document::eval(r#"
        const [job, src, mode] = await dioxus.recv();
        try { dioxus.send(await document.getElementById("comicEditLayer").editPaste(job, src, mode)); }
        catch (e) { dioxus.send({error: e.message || String(e)}); }
    "#);
    let _ = paste.send((job, data_url(&bytes), if model == Model::Krea { "selection" } else { "changed" }));
    let pasted: Value = paste.recv().await.map_err(|e| e.to_string())?;
    match (pasted["layer"].as_str(), pasted["thumb"].as_str()) {
        (Some(layer), Some(thumb)) => Ok((layer.to_string(), thumb.to_string())),
        _ => Err(pasted["error"].as_str().unwrap_or("The answer could not be pasted back.").to_string()),
    }
}

/// Queue a graph in ComfyUI, wait for it, and fetch the first picture it
/// saved. A run ComfyUI loses (restart, cleared queue) is an error.
async fn run_graph(address: &str, workflow: Value) -> Result<Vec<u8>, String> {
    let a = address.to_string();
    let id = blocking(move || {
        let (status, answer) = crate::generate::post_json(&a, "/prompt", &json!({"prompt": workflow, "client_id": "promptwaffle"}))?;
        match answer["prompt_id"].as_str() {
            Some(id) if status == 200 && answer["node_errors"].as_object().is_none_or(|n| n.is_empty()) => Ok(id.to_string()),
            _ => Err(comfy::refusal(&answer)),
        }
    }).await?;
    let images = loop {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let (a, i) = (address.to_string(), id.clone());
        let (history, queue) = blocking(move || Ok((
            crate::generate::get_json(&a, &format!("/history/{i}"))?,
            crate::generate::get_json(&a, "/queue")?,
        ))).await?;
        match comfy::run_state(&history, &id) {
            comfy::Run::Done(images) => break images,
            comfy::Run::Failed(why) => return Err(format!("ComfyUI stopped: {why}")),
            comfy::Run::Pending if !comfy::in_queue(&queue, &id) && history.get(&id).is_none() => {
                return Err("ComfyUI lost the run: it was restarted or its queue was cleared.".into());
            }
            comfy::Run::Pending => {}
        }
    };
    let picture = images.into_iter().next().ok_or("ComfyUI finished but saved no picture.")?;
    let a = address.to_string();
    blocking(move || {
        let mut r = crate::generate::agent().get(&comfy::view_url(&a, &picture)).call().map_err(|e| e.to_string())?;
        r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())
    }).await
}

const SAM: &str = include_str!("../assets/sam3_select.json");

/// Find what the canvas asked for in one panel with SAM 3: a clicked point
/// (Object) or words (By words). The canvas gets the mask back and adds it
/// to the selection in the mode that was on when the panel was clicked.
fn run_sam(ui: Ui, mut edit: EditState, note: Value) {
    let job = note["job"].as_str().unwrap_or_default().to_string();
    let address = ui.gen.peek().settings.address.clone();
    spawn(async move {
        let mut ask = document::eval(r#"const job = await dioxus.recv(); dioxus.send(document.getElementById("comicEditLayer")?.editSamRequest(job) ?? null);"#);
        let _ = ask.send(&job);
        let request: Value = ask.recv().await.unwrap_or(Value::Null);
        let Some(image) = request["image"].as_str().and_then(from_data_url) else { return };
        let words = request["words"].as_str().unwrap_or_default().trim().to_string();
        let points: Vec<Value> = request["points"].as_array().cloned().unwrap_or_default();
        if words.is_empty() && points.is_empty() {
            return;
        }
        edit.status.set(Some((if words.is_empty() { "Finding the object…".into() } else { format!("Finding “{words}”…") }, false)));
        let found = async {
            let graph = serde_json::from_str(SAM).map_err(|e| e.to_string())?;
            let (graph, missing, reached) = crate::generate::resolve_models(address.clone(), graph).await;
            if !reached {
                return Err("ComfyUI did not answer. Is it running?".to_string());
            }
            if !missing.is_empty() {
                return Err(format!("ComfyUI does not have what SAM 3 needs: {}.", missing.join(", ")));
            }
            let mut workflow = Value::Object(graph);
            if words.is_empty() {
                workflow.as_object_mut().map(|g| g.remove("3"));
                if let Some(inputs) = workflow["4"]["inputs"].as_object_mut() { inputs.remove("conditioning"); }
                let coords: Vec<Value> = points.iter().filter_map(|p| Some(json!({"x": p[0].as_f64()?.round(), "y": p[1].as_f64()?.round()}))).collect();
                workflow["4"]["inputs"]["positive_coords"] = json!(Value::Array(coords).to_string());
            } else {
                workflow["3"]["inputs"]["text"] = json!(words);
            }
            let a = address.clone();
            let workflow = blocking(move || {
                workflow["2"]["inputs"]["image"] = json!(crate::generate::upload_bytes(&a, image, "image/png", "edit-find.png")?);
                Ok(workflow)
            }).await?;
            run_graph(&address, workflow).await
        }.await;
        match found {
            Ok(mask) => {
                let mut give = document::eval(r#"
                    const [job, src] = await dioxus.recv();
                    try { dioxus.send(await document.getElementById("comicEditLayer").editSamResult(job, src)); }
                    catch (e) { dioxus.send(-1); }
                "#);
                let _ = give.send((job, data_url(&mask)));
                let pixels: i64 = give.recv().await.unwrap_or(-1);
                edit.status.set(Some(match pixels {
                    0 => ("SAM 3 found nothing there. Try other words, or click nearer the middle of it.".into(), true),
                    n if n < 0 => ("The found area could not be added to the selection.".into(), true),
                    _ => ("Found. Shift adds more, Alt takes away.".into(), false),
                }));
            }
            Err(why) => edit.status.set(Some((why, true))),
        }
    });
}

/// What the canvas tells the app after each change to the selection.
#[derive(Clone, Default, PartialEq, Deserialize)]
pub struct Selection {
    pub pixels: u64,
    pub box_: Option<[u32; 4]>,
    pub undo: usize,
    pub redo: usize,
}

#[derive(Deserialize)]
struct Report {
    pixels: u64,
    #[serde(rename = "box")]
    bounds: Option<[u32; 4]>,
    #[serde(default)]
    undo: usize,
    #[serde(default)]
    redo: usize,
}

/// Every selection tool, grouped as in the tool box: (group, tool, icon, name, how).
const TOOLS: &[(&str, &[(&str, &str, &str, &str)])] = &[
    ("Shape", &[
        ("rect", "square", "Rectangle", "Drag. Hold Shift while dragging for a square."),
        ("ellipse", "circle", "Ellipse", "Drag. Hold Shift while dragging for a circle."),
        ("polygon", "triangle", "Polygon", "Click each corner. Click the first point, double-click or press Enter to close; Esc cancels."),
        ("lasso", "edit-3", "Lasso", "Draw round the area; letting go closes it."),
    ]),
    ("By colour", &[
        ("wand", "zap", "Magic wand", "Click a colour: selects the touching area within the threshold."),
        ("similar", "droplet", "Similar colour", "Click a colour: selects it everywhere on the page."),
    ]),
    ("Paint", &[
        ("brush", "edit-2", "Selection brush", "Paint the selection on."),
        ("erase", "delete", "Selection eraser", "Paint the selection off."),
    ]),
    ("Comic", &[
        ("panel", "columns", "Panel", "Click a panel: selects it inside its drawn frame."),
    ]),
    ("Find", &[
        ("object", "crosshair", "Object", "Click a thing: SAM 3 finds all of it, inside that panel."),
        ("words", "search", "By words", "Type what to find in the Find box, then click the panel to search."),
    ]),
];

/// The tool box beside the picture.
#[component]
pub fn EditTools() -> Element {
    rsx! {
        div { class: "comic-edit-tools", role: "toolbar", aria_label: "Selection tools",
            for (group, tools) in TOOLS.iter() {
                span { key: "{group}", class: "comic-edit-group", "{group}" }
                div { class: "comic-edit-grid",
                    for (tool, icon, name, how) in tools.iter() {
                        button {
                            key: "{tool}", r#type: "button", class: "comic-edit-tool",
                            "data-edit-tool": *tool, aria_pressed: "false",
                            title: "{name}: {how}", aria_label: "{name}",
                            Icon { name: icon }
                        }
                    }
                }
            }
        }
    }
}

/// The canvas over the picture: it draws the selection and takes the clicks.
#[component]
pub fn EditCanvas(plan: ReadSignal<EditPlan>, edit: EditState, target: Target) -> Element {
    let ui = use_context::<Ui>();
    let mut selection = edit.selection;
    // A new take: its own layers, no results from the last one.
    use_hook(move || {
        let mut edit = edit;
        let layers = read_layers(&target);
        // Numbered on from the take's kept fixes, so names do not repeat.
        let last = layers.iter().filter_map(|l| l.name.strip_prefix("Fix ")?.split(':').next()?.parse::<usize>().ok()).max().unwrap_or(0);
        edit.runs.set(last);
        edit.results.set(Vec::new());
        edit.layers.set(layers);
        edit.target.set(Some(target));
    });
    use_effect(move || {
        let mut sent = serde_json::to_value(&*plan.read()).unwrap_or_default();
        if let Some(target) = edit.target.peek().as_ref() {
            let layers = edit.layers.peek();
            let ids: Vec<String> = layers.iter().map(|l| l.id.clone()).collect();
            sent["layers"] = layer_list(target, &layers, &ids);
        }
        let start = document::eval(START_EDIT);
        let _ = start.send(sent);
    });
    rsx! {
        div { id: "comicEditLayer",
            textarea {
                hidden: true,
                oninput: move |event: FormEvent| {
                    let value = event.value();
                    if value.starts_with(r#"{"kind":"sam""#) {
                        if let Ok(request) = serde_json::from_str::<Value>(&value) { run_sam(ui, edit, request); }
                        return;
                    }
                    if let Ok(report) = serde_json::from_str::<Report>(&value) {
                        selection.set(Selection { pixels: report.pixels, box_: report.bounds, undo: report.undo, redo: report.redo });
                    }
                },
            }
        }
    }
}

/// The row above the picture: the selection mode, the active tool's settings,
/// selection undo and the Select menu.
#[component]
pub fn EditOptions(edit: EditState) -> Element {
    let selection = edit.selection;
    let modes = [
        ("replace", "Replace", "A new selection replaces the old one"),
        ("add", "Add", "Add to the selection (or hold Shift)"),
        ("subtract", "Subtract", "Take away from the selection (or hold Alt)"),
        ("intersect", "Intersect", "Keep only where both overlap (or hold Shift+Alt)"),
        ("either", "Either", "Keep where one or the other is, not both"),
    ];
    let menu: &[(&str, &str, &str)] = &[
        ("all", "Select all", "Ctrl+A"),
        ("none", "Deselect", "Ctrl+Shift+A"),
        ("reselect", "Reselect", "Ctrl+Shift+D"),
        ("invert", "Invert", "Ctrl+I"),
        ("grow", "Grow", "by Amount"),
        ("shrink", "Shrink", "by Amount"),
        ("border", "Border", "Amount wide"),
        ("feather", "Feather", "by Amount"),
        ("smooth", "Smooth", ""),
        ("overlay", "Show as mask", "Ctrl+H"),
    ];
    let s = selection();
    let readout = match s.box_ {
        Some([x0, y0, x1, y1]) => format!("{} × {} px selected", x1 - x0, y1 - y0),
        None => "Nothing selected".to_string(),
    };
    rsx! {
        div { class: "comic-edit-options",
            div { class: "comic-edit-modes", role: "group", aria_label: "Selection mode",
                for (mode, name, how) in modes {
                    button { key: "{mode}", r#type: "button", class: "control-btn", "data-edit-mode": mode,
                        aria_pressed: if mode == "replace" { "true" } else { "false" }, title: how, "{name}" }
                }
            }
            label { title: "Soft edge given to each new shape, in pixels", "Feather"
                input { id: "editFeather", class: "comic-input", r#type: "number", min: "0", max: "200", value: "0" }
            }
            label { title: "How far a colour may be from the clicked one (0-255), for the colour tools", "Threshold"
                input { id: "editThreshold", class: "comic-input", r#type: "number", min: "0", max: "255", value: "40" }
            }
            label { title: "Selection brush size, in pixels", "Brush"
                input { id: "editBrush", class: "comic-input", r#type: "number", min: "2", max: "600", value: "40" }
            }
            label { title: "What By words looks for, e.g. cat, red mug, the woman's sweater", "Find"
                input { id: "editWords", class: "comic-input comic-edit-words", r#type: "text", placeholder: "e.g. cat" }
            }
            label { class: "comic-edit-check", title: "Smooth (anti-aliased) edges on shapes",
                input { id: "editSmooth", r#type: "checkbox", checked: true }
                "Smooth edges"
            }
            span { class: "comic-edit-spacer" }
            button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "undo",
                title: "Undo the last selection change", aria_label: "Undo selection", disabled: s.undo == 0,
                Icon { name: "rotate-ccw" } }
            button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "redo",
                title: "Redo the selection change", aria_label: "Redo selection", disabled: s.redo == 0,
                Icon { name: "rotate-cw" } }
            details { class: "comic-edit-menu",
                summary { class: "control-btn", "Select" }
                div { class: "comic-edit-menu-list", role: "menu",
                    label { class: "comic-edit-amount", "Amount (px)"
                        input { id: "editAmount", class: "comic-input", r#type: "number", min: "1", max: "400", value: "10" }
                    }
                    for (cmd, name, key) in menu.iter() {
                        button { key: "{cmd}", r#type: "button", role: "menuitem", "data-edit-cmd": *cmd,
                            span { "{name}" } span { class: "comic-edit-key", "{key}" } }
                    }
                }
            }
            p { class: "comic-readout", role: "status", "{readout}" }
        }
        EditFix { edit, selected: s.pixels > 0 }
    }
}

/// Say what the selection should become, run it, and keep what works.
#[component]
fn EditFix(edit: EditState, selected: bool) -> Element {
    let ui = use_context::<Ui>();
    let mut prompt = use_signal(String::new);
    let mut strength = use_signal(|| 100.0_f64);
    let mut model = use_signal(|| Model::Krea);
    let busy = (edit.busy)();
    let results = (edit.results)();
    let status = (edit.status)();
    rsx! {
        div { class: "comic-edit-fix",
            input {
                id: "editPrompt", class: "comic-input", r#type: "text",
                placeholder: "What the selected part should become, e.g. a rubber duck",
                value: "{prompt}",
                oninput: move |e| prompt.set(e.value()),
                onkeydown: move |e| if e.key() == Key::Enter && selected && !busy { run_fix(ui, edit, prompt(), strength() / 100.0, model()) },
            }
            label { title: "Krea 2 draws only inside the selection and is quick. Ideogram 4.6 redraws the square round it and keeps what it changed; slower, better at keeping shapes.", "Model"
                select { id: "editModel", class: "comic-input",
                    onchange: move |e| model.set(if e.value() == "ideogram" { Model::Ideogram } else { Model::Krea }),
                    option { value: "krea", selected: model() == Model::Krea, "Krea 2" }
                    option { value: "ideogram", selected: model() == Model::Ideogram, "Ideogram 4.6" }
                }
            }
            label { hidden: model() == Model::Ideogram, title: "100% draws the selection anew. Lower keeps more of what is there (Refine).", "Strength"
                input { id: "editStrength", class: "comic-input", r#type: "number", min: "5", max: "100", step: "5", value: "{strength}",
                    oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { strength.set(v.clamp(5.0, 100.0)) } }
                "%"
            }
            button {
                id: "editFixBtn", r#type: "button", class: "control-btn primary",
                disabled: busy || !selected || prompt.read().trim().is_empty(),
                title: if !selected { "Select a part of the page first" } else { "Change the selected part" },
                onclick: move |_| run_fix(ui, edit, prompt(), strength() / 100.0, model()),
                if busy { "Working…" } else if strength() < 100.0 && model() == Model::Krea { "Refine" } else { "Fix" }
            }
            if let Some((text, failed)) = status {
                p { class: if failed { "comic-edit-status failed" } else { "comic-edit-status" }, role: "status", "{text}" }
            }
        }
        if !results.is_empty() {
            div { class: "comic-edit-results", role: "list", aria_label: "Results",
                for result in results {
                    div { key: "{result.number}", class: "comic-edit-result", role: "listitem",
                        title: "{result.prompt} (seed {result.seed}). Hover to see it on the page.",
                        onmouseenter: { let src = result.src.clone(); move |_| preview(Some(src.clone())) },
                        onmouseleave: move |_| preview(None),
                        img { src: "{result.thumb}", alt: "Fix {result.number}" }
                        span { "Fix {result.number}" }
                        button { r#type: "button", class: "control-btn", title: "Keep as a layer",
                            onclick: { let result = result.clone(); move |_| keep(edit, result.clone()) }, "Keep" }
                        button { r#type: "button", class: "control-btn comic-icon-btn", title: "Throw this one away", aria_label: "Discard",
                            onclick: { let n = result.number; let mut edit = edit; move |_| { preview(None); edit.results.write().retain(|r| r.number != n); } },
                            Icon { name: "x" } }
                    }
                }
            }
        }
    }
}

fn eye(visible: bool) -> &'static str {
    if visible { "eye" } else { "eye-off" }
}

/// Save the page as it is seen, the take with its visible layers, as a
/// new take of the page. Its layers stay with the old take.
fn make_take(ui: Ui, mut edit: EditState) {
    let Some(target) = edit.target.peek().clone() else { return };
    if *edit.busy.peek() {
        return;
    }
    let names: Vec<String> = edit.layers.peek().iter().filter(|l| l.visible && l.opacity > 0.0).map(|l| l.name.clone()).collect();
    if names.is_empty() {
        return;
    }
    edit.busy.set(true);
    spawn(async move {
        let mut flatten = document::eval(r#"dioxus.send(document.getElementById("comicEditLayer").editFlatten());"#);
        let saved = async {
            let picture: String = flatten.recv().await.map_err(|e| e.to_string())?;
            let bytes = from_data_url(&picture).ok_or("The canvas gave no picture.")?;
            let source = pw_core::comic::renders(&target.data, &target.page).into_iter().find(|r| r.id == target.render)
                .ok_or("The take being edited is gone.")?;
            pw_core::comic::save_render_with_workflow(
                &target.data, &target.page, pw_core::comic::Output::ImageEdit, &names.join("; "), source.seed,
                source.art_pass().cloned(), Some("Edit tab".into()), &bytes,
            ).map_err(|e| format!("Could not save the new take: {e}"))
        }.await;
        edit.busy.set(false);
        match saved {
            Ok(render) => {
                edit.status.set(Some(("Saved as a new take, now open. Its layers stay with the take they were made on.".into(), false)));
                let mut ui = ui;
                ui.gen.write().last_comic_render = Some((target.page.clone(), render.id));
            }
            Err(why) => edit.status.set(Some((why, true))),
        }
    });
}

/// The layers over the take, top first, as in a paint program.
#[component]
pub fn EditLayers(edit: EditState) -> Element {
    let ui = use_context::<Ui>();
    let layers = (edit.layers)();
    let count = layers.len();
    let can_take = !(edit.busy)() && layers.iter().any(|l| l.visible && l.opacity > 0.0);
    rsx! {
        div { class: "comic-edit-layers", aria_label: "Layers",
            span { class: "comic-edit-group", "Layers" }
            if count == 0 {
                p { class: "comic-hint", "Results you keep come here." }
            }
            for (index, layer) in layers.into_iter().enumerate().rev() {
                div { key: "{layer.id}", class: "comic-edit-layer",
                    button { r#type: "button", class: "comic-edit-eye", aria_pressed: "{layer.visible}",
                        title: "Show or hide this layer",
                        onclick: move |_| change_layers(edit, |l| l[index].visible = !l[index].visible),
                        Icon { name: eye(layer.visible) } }
                    span { class: "comic-edit-layer-name", title: "{layer.name}", "{layer.name}" }
                    input { r#type: "range", min: "0", max: "100", value: "{(layer.opacity * 100.0).round()}",
                        title: "Opacity", aria_label: "Opacity of {layer.name}",
                        onchange: move |e| if let Ok(v) = e.value().parse::<f32>() { change_layers(edit, |l| l[index].opacity = (v / 100.0).clamp(0.0, 1.0)) } }
                    div { class: "comic-edit-layer-tools",
                        button { r#type: "button", title: "Move up", aria_label: "Move up", disabled: index + 1 == count,
                            onclick: move |_| change_layers(edit, |l| l.swap(index, index + 1)), Icon { name: "chevron-up" } }
                        button { r#type: "button", title: "Move down", aria_label: "Move down", disabled: index == 0,
                            onclick: move |_| change_layers(edit, |l| l.swap(index, index - 1)), Icon { name: "chevron-down" } }
                        button { r#type: "button", title: "Delete this layer", aria_label: "Delete layer",
                            onclick: {
                                let id = layer.id.clone();
                                move |_| {
                                    if let Some(target) = edit.target.peek().as_ref() {
                                        let _ = std::fs::remove_file(target.folder().join(format!("{id}.png")));
                                    }
                                    change_layers(edit, |l| { l.remove(index); });
                                }
                            },
                            Icon { name: "trash-2" } }
                    }
                }
            }
            div { class: "comic-edit-layer base", Icon { name: "image" } span { class: "comic-edit-layer-name", "Take" } }
            button { id: "editMakeTakeBtn", r#type: "button", class: "control-btn", disabled: !can_take,
                title: "Save the page as you see it as a new take",
                onclick: move |_| make_take(ui, edit), "Make take" }
        }
    }
}
