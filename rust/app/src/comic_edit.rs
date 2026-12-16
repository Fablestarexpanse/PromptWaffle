//! The Comic view's Edit tab: select part of a take and change it.
//! This first step holds the selection tools; the canvas work is in
//! `assets/comic_edit.js`, as the lettering layer's is in its own script.

use crate::icons::Icon;
use crate::ui::{Modal, Pending, Ui};
use base64::Engine;
use dioxus::prelude::*;
use pw_core::comfy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const IDEOGRAM_EDIT: &str = include_str!("../assets/ideogram46_lettering.json");
const FIBO_EDIT: &str = include_str!("../assets/fibo2_edit.json");

/// The models Fix can use.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// True inpainting: only the selection is drawn. Quick and free with shapes.
    Krea,
    /// Redraws the whole square; better at changes that keep the shape.
    Ideogram,
    /// FIBO 2 Edit Turbo: follows an instruction like Ideogram, in 8 steps.
    Fibo,
    /// One of the user's own ComfyUI workflows (`EditState::mine`).
    Mine,
}

impl Model {
    fn name(self) -> &'static str {
        match self { Model::Krea => "Krea 2", Model::Ideogram => "Ideogram 4.6", Model::Fibo => "FIBO 2 Edit", Model::Mine => "Your workflow" }
    }
}

/// What a Krea 2 Fix keeps from the picture under the selection, through a
/// Krea 2 control file and PromptWaffle's own ComfyUI node (comfyui-node/).
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guide {
    #[default]
    Off,
    /// The depth of what is there: shapes and distances stay.
    Depth,
    /// The edges of what is there (Canny): outlines stay.
    Lines,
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
    /// The panel's shot text from the page, for Fix's prompt.
    pub shot: String,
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
    /// Whether the layer has a mask (`<id>-mask.png`, white = shown).
    #[serde(default)]
    pub mask: bool,
    /// A locked layer is not painted on, masked or merged into.
    #[serde(default)]
    pub locked: bool,
    /// How it mixes with what is under it: a canvas blend name, "" = normal.
    #[serde(default)]
    pub blend: String,
    /// How a kept result was made, so it can be made again on the page as
    /// it is now; its selection is `<id>-sel.png`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<Recipe>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub prompt: String,
    pub model: Model,
    pub strength: f64,
    #[serde(default)]
    pub guide: Guide,
    /// How hard the guide holds, in percent.
    #[serde(default = "full")]
    pub guide_strength: f64,
    /// Whether it was made with a reference picture, kept as `<id>-ref.png`.
    #[serde(default)]
    pub reference: bool,
    /// A Detail pass rather than a Fix.
    #[serde(default)]
    pub detail: bool,
    /// A Remove rather than a Fix.
    #[serde(default)]
    pub remove: bool,
    /// A Replace with character rather than a Fix; its prompt is the whole
    /// instruction and its reference the character's picture.
    #[serde(default)]
    pub character: bool,
    /// An Extend rather than a Fix.
    #[serde(default)]
    pub extend: Option<Extend>,
    /// A Live answer: the area it drew again, as shares of the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<[f64; 4]>,
    /// The model file that redrew it; None is the default Krea 2.
    #[serde(default)]
    pub file: Option<String>,
    /// The id of the user's own workflow that made it, when one did.
    #[serde(default)]
    pub workflow: Option<String>,
}

/// Before the workflow had its own field, a user's workflow's id was kept
/// as the model file; move it where it belongs.
fn workflow_apart(model: Model, file: &mut Option<String>, workflow: &mut Option<String>) {
    if model == Model::Mine && workflow.is_none() {
        *workflow = file.take();
    }
}

/// How hard a Detail pass redraws. At 25% the test face and cat stayed
/// themselves with finer ink; at 40% the face's expression changed.
const DETAIL_STRENGTH: f64 = 0.25;
/// Said to the redraw model on a Detail pass; the user's words go in front.
const DETAIL_WORDS: &str = "comic book art, clean black ink lines, sharp detail";

/// What Ideogram is told on a Remove. Krea 2 was tried first (2026-12-12,
/// rubber duck on a table): at 50-80% over a fill of the colours round it,
/// it drew a new object in the hole every time (a ball, a head, a shoe).
/// Ideogram's instruction edit took the duck out in both of two answers.
/// The square is centred on the selection, so "the centre" finds it.
fn remove_instruction(words: &str) -> String {
    let what = if words.is_empty() { "the object in the centre of the picture" } else { words };
    format!("Remove {what} and show the background behind it. Keep everything else unchanged, same comic art style.")
}

/// Which person the instruction is about, when nothing more is known.
const SWAP_WHO: &str = "The person to replace is the one image 1 is centred on;";

/// How every Replace with character instruction starts; a prompt that
/// starts so is a kept one (a Redo), used as it is.
const SWAP_LEAD: &str = "Replace the person in image 1 with ";

/// The character a Replace with character instruction names.
fn swap_name(prompt: &str) -> Option<&str> {
    prompt.strip_prefix(SWAP_LEAD)?.split_once(", the character shown in image 2")
        .map(|(name, _)| name)
}

/// Replace with character: the selected person in image 1 becomes the
/// character in image 2, in the same pose. Ideogram, FIBO and the user's
/// workflows are told the same words.
///
/// Image 1 is named first and said to decide how they are drawn, and image
/// 2's calm sheet views are named as not the expression: tried on Ideogram
/// 4.6 (a smiling, waving woman on a bench, three seeds), the older words
/// gave the sheet's blank face every time and these kept the smile every
/// time. Naming the character's looks first lost the smile again.
fn swap_instruction(name: &str, keep_clothes: bool, extra: &str) -> String {
    let (takes, clothes) = if keep_clothes {
        ("who they are: the face, hair, skin and body type", " Keep the clothes they wear in image 1.")
    } else {
        ("who they are and what they wear: the face, hair, skin, body type, clothes and accessories", "")
    };
    let extra = if extra.is_empty() { String::new() } else { format!(" Also: {extra}.") };
    format!("{SWAP_LEAD}{name}, the character shown in image 2. {SWAP_WHO} anyone else in image 1 stays exactly as they are. Image 1 decides how they are drawn: keep its pose exactly (body position, gestures, hands, legs), its head angle, where the eyes look, and its facial expression (the same mouth, smile or frown, eyebrows and how open the eyes are), at the same size, place and camera angle. From image 2 take {takes}, and their colours.{clothes} Do not copy image 2's pose, expression, head angle or where it looks; its calm reference views are not the expression to draw. Image 2 may show the character several times (a character sheet): draw them once. Draw them in image 1's comic art style, with its line work, colouring and lighting. Keep everything else in image 1 unchanged.{extra}")
}

/// Live's strength to start with, in percent: enough to turn a rough
/// stroke into drawing, little enough to keep where it was put.
const LIVE_STRENGTH: f64 = 60.0;
/// Said to the redraw model on a Live run with no prompt.
const LIVE_WORDS: &str = "comic book art, clean black ink lines, flat colours";

/// Extend: which sides get the room, and how much smaller what is there
/// becomes (a share, 0.05 to 0.5).
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Extend {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
    pub amount: f64,
}

impl Default for Extend {
    fn default() -> Self { Extend { left: false, right: false, top: false, bottom: false, amount: 0.2 } }
}

/// Said to the redraw model on an Extend with no prompt.
/// Said after the prompt too: without "no frame" Krea 2 drew a border
/// round the smaller picture.
const EXTEND_WORDS: &str = "one single continuous illustration, the same scene seen wider, the background continues to the edges, same art style and colours, no panels, no frame, no border, no text, no new people";

fn full() -> f64 { 100.0 }

/// Replace with character: the character picked, the picture of it the
/// model is shown, and whether the person keeps the clothes drawn.
#[derive(Clone, PartialEq, Default)]
pub struct Swap {
    pub id: String,
    pub name: String,
    /// Which of the character's pictures: 1 the display picture, 2-5 its
    /// reference pictures.
    pub slot: u8,
    pub keep_clothes: bool,
    pub reference: Option<Reference>,
    /// The instruction as the user rewrote it under Prompt sent; None: the
    /// one built from the choices. Picking another character forgets it.
    pub custom: Option<String>,
}

/// A picture Ideogram is shown beside the page, so what it draws looks
/// like it: a character's sheet, a file, or a part of the page.
#[derive(Clone, PartialEq)]
pub struct Reference {
    pub name: String,
    /// PNG, at most 1024 px on its longer side.
    pub png: Vec<u8>,
}

/// A selection kept with the take (`sel-NNNN.png`).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedSelection {
    pub id: String,
    pub name: String,
    /// What Fix each asks for in this area (Regions); empty skips it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prompt: String,
}

const BLENDS: [(&str, &str); 6] = [("", "Normal"), ("multiply", "Multiply"), ("screen", "Screen"), ("overlay", "Overlay"), ("darken", "Darken"), ("lighten", "Lighten")];

/// A model's answer, not yet kept: shown in the results strip.
#[derive(Clone, PartialEq)]
pub struct FixResult {
    pub number: usize,
    /// Which press of Fix or Detail made it; its answers are one Try.
    pub run: usize,
    /// The selection's box it was made for, as shares of the page: x, y, width, height.
    pub place: [f64; 4],
    pub prompt: String,
    pub seed: u64,
    /// The full-page layer, as a PNG data URL.
    pub src: String,
    /// The selection it was made for, as a PNG data URL.
    pub sel: String,
    pub model: Model,
    pub strength: f64,
    pub guide: Guide,
    pub guide_strength: f64,
    pub reference: Option<Reference>,
    pub detail: bool,
    pub remove: bool,
    pub character: bool,
    /// Made by Live from a paint stroke; `place` is the area it redrew.
    pub live: bool,
    pub extend: Option<Extend>,
    /// The model file that redrew it, for the redraw path.
    pub file: Option<String>,
    /// The id of the user's own workflow that made it, when one did.
    pub workflow: Option<String>,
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
    /// The sampler step of the answer being made now (12 of 30), from ComfyUI.
    pub steps: Signal<Option<(u64, u64)>>,
    pub target: Signal<Option<Target>>,
    /// The layer painting goes on, and whether on its mask.
    pub active: Signal<Option<(String, bool)>>,
    /// What Fix will ask for.
    pub prompt: Signal<String>,
    pub strength: Signal<f64>,
    pub model: Signal<Model>,
    pub answers: Signal<usize>,
    pub guide: Signal<Guide>,
    pub guide_strength: Signal<f64>,
    pub reference: Signal<Option<Reference>>,
    /// Set by Cancel; the running Fix stops at its next look at ComfyUI.
    pub cancel: Signal<bool>,
    /// Make take is saving: busy, but there is nothing to cancel.
    taking: Signal<bool>,
    pub selections: Signal<Vec<SavedSelection>>,
    /// The layer row being dragged, and the one being renamed.
    drag: Signal<Option<usize>>,
    renaming: Signal<Option<String>>,
    runs: Signal<usize>,
    run_seq: Signal<usize>,
    /// The Try being made: its run, how many answers were asked for, and
    /// the selection's box, so the page can show the ones still coming.
    pending: Signal<Option<(usize, usize, [f64; 4])>>,
    /// The answer shown on the page, by number; None shows the page as it is.
    pub chosen: Signal<Option<usize>>,
    /// How hard Live redraws a stroke's area, in percent.
    pub live_strength: Signal<f64>,
    /// A stroke's area waiting for the Live run in progress to end.
    live_next: Signal<Option<[f64; 4]>>,
    pub extend: Signal<Extend>,
    /// The model file the redraw path uses (Fix, Detail, Live, Extend).
    pub file: Signal<String>,
    /// The redraw models ComfyUI has: (family, file).
    pub installed: Signal<Vec<(&'static str, String)>>,
    /// The instruction model Remove uses: the last one picked in the list.
    pub instruct: Signal<Model>,
    /// The id of the user's own workflow picked in the list.
    pub mine: Signal<String>,
    /// The character Comic style draws in the selection ("" for none).
    pub style_cast: Signal<String>,
    /// The user's own workflows, as kept in comfyui/edit-workflows.json.
    pub workflows: Signal<Vec<comfy::EditWorkflow>>,
    /// Each layout panel's shot text, from the page.
    pub shots: Signal<Vec<String>>,
    /// Replace with character: who, and from which picture.
    pub swap: Signal<Swap>,
}

pub fn use_edit_state() -> EditState {
    EditState {
        selection: use_signal(Selection::default),
        results: use_signal(Vec::new),
        layers: use_signal(Vec::new),
        status: use_signal(|| None),
        busy: use_signal(|| false),
        steps: use_signal(|| None),
        target: use_signal(|| None),
        active: use_signal(|| None),
        prompt: use_signal(String::new),
        strength: use_signal(|| 100.0),
        model: use_signal(|| Model::Krea),
        instruct: use_signal(|| Model::Ideogram),
        mine: use_signal(String::new),
        style_cast: use_signal(String::new),
        workflows: use_signal(Vec::new),
        answers: use_signal(|| 1),
        guide: use_signal(Guide::default),
        guide_strength: use_signal(full),
        reference: use_signal(|| None),
        cancel: use_signal(|| false),
        taking: use_signal(|| false),
        selections: use_signal(Vec::new),
        drag: use_signal(|| None),
        renaming: use_signal(|| None),
        runs: use_signal(|| 0),
        run_seq: use_signal(|| 0),
        pending: use_signal(|| None),
        chosen: use_signal(|| None),
        live_strength: use_signal(|| LIVE_STRENGTH),
        live_next: use_signal(|| None),
        extend: use_signal(Extend::default),
        file: use_signal(|| crate::edit_models::DEFAULT_FILE.to_string()),
        installed: use_signal(Vec::new),
        shots: use_signal(Vec::new),
        swap: use_signal(Swap::default),
    }
}

fn valid_layer_id(id: &str) -> bool {
    id.len() <= 32 && id.starts_with("layer-") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A kept selection's id, as `sel-NNNN`: nothing that leaves the edit folder.
fn valid_sel_id(id: &str) -> bool {
    id.starts_with("sel-") && valid_layer_id(&id.replacen("sel-", "layer-", 1))
}

/// The take's layers, bottom first. A layer whose picture is missing is
/// left out. A damaged list is an error naming the file.
fn read_layers(target: &Target) -> Result<Vec<EditLayer>, String> {
    let folder = target.folder();
    let listed: Vec<EditLayer> = read_list(&folder.join("layers.json"))?;
    Ok(listed.into_iter()
        .filter(|layer| valid_layer_id(&layer.id) && folder.join(format!("{}.png", layer.id)).is_file())
        .map(|mut layer| {
            if let Some(r) = layer.recipe.as_mut() { workflow_apart(r.model, &mut r.file, &mut r.workflow) }
            EditLayer { opacity: layer.opacity.clamp(0.0, 1.0), ..layer }
        })
        .collect())
}

fn write_layers(target: &Target, layers: &[EditLayer]) -> Result<(), String> {
    write_list(&target.folder().join("layers.json"), layers, "layers").map_err(|e| format!("Could not save the layers: {e}"))
}

/// Read one of Edit's lists. Only a missing file is no list; an empty one
/// (a save cut off before it wrote anything) is an empty list. Anything
/// else that cannot be read is an error naming the file.
fn read_list<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<Vec<T>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{} could not be read ({e})", path.display())),
    };
    if bytes.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_slice(&bytes).map_err(|_| format!("{} is damaged", path.display()))
}

/// Write one of Edit's lists the safe way: to a new file, then renamed over
/// the old one, so a crash never leaves half a list. A list on disk that
/// cannot be read is not written over: it read as empty, and saving now
/// would wipe what it held. Read as bytes, so a list cut off inside a
/// letter like "é" counts as damaged, not as missing.
fn write_list<T: Serialize + serde::de::DeserializeOwned>(path: &std::path::Path, list: &[T], what: &str) -> Result<(), String> {
    if read_list::<T>(path).is_err() {
        return Err(format!("the list of {what} for this take is damaged or cannot be read, so it was not saved over. Move {} out of the take's edit folder to start a new list.", path.display()));
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, text).and_then(|_| std::fs::rename(&temp, path)).map_err(|e| e.to_string())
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
        let mut item = json!({"id": layer.id, "visible": layer.visible, "opacity": layer.opacity, "mask": layer.mask, "locked": layer.locked, "blend": layer.blend});
        if with_pictures.contains(&layer.id) {
            if let Ok(bytes) = std::fs::read(target.folder().join(format!("{}.png", layer.id))) {
                item["src"] = Value::String(data_url(&bytes));
            }
            if let Some(bytes) = std::fs::read(target.folder().join(format!("{}-mask.png", layer.id))).ok().filter(|_| layer.mask) {
                item["maskSrc"] = Value::String(data_url(&bytes));
            }
        }
        item
    }).collect())
}

/// Give the canvas the layers; what it returns answers once they are drawn.
fn show_layers(list: Value) -> document::Eval {
    let eval = document::eval(r#"const list = await dioxus.recv(); try { await document.getElementById("comicEditLayer")?.editLayers(list); } finally { dioxus.send(true); }"#);
    let _ = eval.send(list);
    eval
}

fn preview(src: Option<String>, place: Option<[f64; 4]>) {
    let eval = document::eval(r#"const [src, place] = await dioxus.recv(); await document.getElementById("comicEditLayer")?.editPreview(src, place);"#);
    let _ = eval.send((src, place));
}

/// Show an answer on the page, or the page as it is.
fn choose(mut edit: EditState, number: Option<usize>) {
    let found = number.and_then(|n| edit.results.peek().iter().find(|r| r.number == n).map(|r| (r.src.clone(), r.place)));
    edit.chosen.set(found.as_ref().and(number));
    match found {
        Some((src, place)) => preview(Some(src), Some(place)),
        None => preview(None, None),
    }
}

/// The Try being looked at: the chosen answer's, else the newest.
fn current_run(results: &[FixResult], chosen: Option<usize>) -> Option<usize> {
    chosen.and_then(|n| results.iter().find(|r| r.number == n)).or(results.last()).map(|r| r.run)
}

/// Step through the current Try's answers.
fn step(edit: EditState, by: isize) {
    let results = edit.results.peek().clone();
    let chosen = *edit.chosen.peek();
    let Some(run) = current_run(&results, chosen) else { return };
    let numbers: Vec<usize> = results.iter().filter(|r| r.run == run).map(|r| r.number).collect();
    let at = chosen.and_then(|n| numbers.iter().position(|m| *m == n));
    let next = match at {
        Some(i) => (i as isize + by).rem_euclid(numbers.len() as isize) as usize,
        None if by < 0 => numbers.len() - 1,
        None => 0,
    };
    choose(edit, numbers.get(next).copied());
}

/// Throw away a Try's answers.
fn drop_run(mut edit: EditState, run: usize) {
    edit.results.write().retain(|r| r.run != run);
    let chosen = *edit.chosen.peek();
    if chosen.is_some_and(|n| !edit.results.peek().iter().any(|r| r.number == n)) { choose(edit, None); }
}

/// An unkept answer as kept on disk in the take's `edit/tries/`: everything
/// but its pictures, which sit beside it as `<number>.png`, `-sel`, `-thumb`
/// and `-ref`.
#[derive(Serialize, Deserialize)]
struct SavedTry {
    number: usize,
    run: usize,
    place: [f64; 4],
    prompt: String,
    seed: u64,
    model: Model,
    strength: f64,
    #[serde(default)]
    guide: Guide,
    #[serde(default = "full")]
    guide_strength: f64,
    #[serde(default)]
    reference: Option<String>,
    #[serde(default)]
    detail: bool,
    #[serde(default)]
    remove: bool,
    #[serde(default)]
    character: bool,
    #[serde(default)]
    live: bool,
    #[serde(default)]
    extend: Option<Extend>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    workflow: Option<String>,
}

/// The take's unkept answers, oldest first. One whose picture is missing is
/// left out. A damaged list is an error naming the file.
fn read_tries(target: &Target) -> Result<Vec<FixResult>, String> {
    let folder = target.folder().join("tries");
    let listed: Vec<SavedTry> = read_list(&folder.join("tries.json"))?;
    let png = |name: String| std::fs::read(folder.join(name)).ok().map(|b| data_url(&b));
    Ok(listed.into_iter().filter_map(|mut t| {
        let n = t.number;
        workflow_apart(t.model, &mut t.file, &mut t.workflow);
        Some(FixResult {
            src: png(format!("{n}.png"))?, sel: png(format!("{n}-sel.png"))?, thumb: png(format!("{n}-thumb.png")).unwrap_or_default(),
            reference: t.reference.and_then(|name| Some(Reference { name, png: std::fs::read(folder.join(format!("{n}-ref.png"))).ok()? })),
            number: n, run: t.run, place: t.place, prompt: t.prompt, seed: t.seed, model: t.model, strength: t.strength,
            guide: t.guide, guide_strength: t.guide_strength, detail: t.detail, remove: t.remove, character: t.character, live: t.live, extend: t.extend, file: t.file, workflow: t.workflow,
        })
    }).collect())
}

/// Numbers each save of the unkept answers in the order it was asked for.
static TRIES_ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Make the take's `edit/tries/` match the unkept answers: new pictures
/// written, those of kept or thrown-away answers deleted. One at a time,
/// and in order: `asked` is from TRIES_ASKED, and a save that finds a
/// newer list already on disk does nothing (else a kept answer could come
/// back as a Try, or a new answer's picture be deleted).
fn write_tries(target: &Target, results: &[FixResult], asked: u64) -> Result<(), String> {
    static WRITTEN: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, u64>>> = std::sync::Mutex::new(None);
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    let written = written.get_or_insert_with(Default::default);
    let folder = target.folder().join("tries");
    if written.get(&folder).is_some_and(|newest| *newest > asked) {
        return Ok(());
    }
    written.insert(folder.clone(), asked);
    if results.is_empty() && !folder.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut keep = vec!["tries.json".to_string()];
    for r in results {
        let n = r.number;
        let mut files = vec![(format!("{n}.png"), from_data_url(&r.src)), (format!("{n}-sel.png"), from_data_url(&r.sel)), (format!("{n}-thumb.png"), from_data_url(&r.thumb))];
        if let Some(reference) = &r.reference { files.push((format!("{n}-ref.png"), Some(reference.png.clone()))); }
        for (name, bytes) in files {
            let path = folder.join(&name);
            if let (false, Some(bytes)) = (path.is_file(), bytes) {
                std::fs::write(&path, bytes).map_err(|e| format!("Could not keep the answers: {e}"))?;
            }
            keep.push(name);
        }
    }
    let list: Vec<SavedTry> = results.iter().map(|r| SavedTry {
        number: r.number, run: r.run, place: r.place, prompt: r.prompt.clone(), seed: r.seed, model: r.model, strength: r.strength,
        guide: r.guide, guide_strength: r.guide_strength, reference: r.reference.as_ref().map(|x| x.name.clone()), detail: r.detail, remove: r.remove, character: r.character, live: r.live, extend: r.extend, file: r.file.clone(), workflow: r.workflow.clone(),
    }).collect();
    write_list(&folder.join("tries.json"), &list, "answers").map_err(|e| format!("Could not keep the answers: {e}"))?;
    for entry in std::fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".png") && !keep.contains(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

fn read_selections(target: &Target) -> Result<Vec<SavedSelection>, String> {
    read_list(&target.folder().join("selections.json"))
}

fn write_selections(target: &Target, list: &[SavedSelection]) -> Result<(), String> {
    write_list(&target.folder().join("selections.json"), list, "kept selections")
}

/// Keep the selection with the take, as `sel-NNNN.png`, with the words
/// Fix each will ask for there (empty from the Select menu).
fn save_selection(mut edit: EditState, prompt: String) {
    let Some(target) = edit.target.peek().clone() else { return };
    spawn(async move {
        let mut ask = document::eval(r#"dioxus.send(document.getElementById("comicEditLayer")?.editMaskPng() ?? null);"#);
        let Some(bytes) = ask.recv::<Option<String>>().await.ok().flatten().as_deref().and_then(from_data_url) else { return };
        let mut list = edit.selections.peek().clone();
        let next = list.iter().filter_map(|s| s.id.strip_prefix("sel-")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let id = format!("sel-{next:04}");
        list.push(SavedSelection { id: id.clone(), name: format!("Selection {next}"), prompt });
        let folder = target.folder();
        let saved = std::fs::create_dir_all(&folder)
            .and_then(|_| std::fs::write(folder.join(format!("{id}.png")), bytes))
            .map_err(|e| e.to_string())
            .and_then(|_| write_selections(&target, &list));
        match saved {
            Ok(()) => { edit.selections.set(list); edit.status.set(Some((format!("Kept as Selection {next}."), false))); }
            Err(e) => edit.status.set(Some((format!("Could not keep the selection: {e}"), true))),
        }
    });
}

/// Put a kept selection back, combined by the mode (or by `mode`); done
/// once the canvas has it, or why it could not be.
async fn load_selection(edit: EditState, id: &str, mode: Option<&str>) -> Result<(), String> {
    let Some(target) = edit.target.peek().clone() else { return Err("No take is open.".into()) };
    let name = edit.selections.peek().iter().find(|s| s.id == id).map_or_else(|| "This kept selection".to_string(), |s| s.name.clone());
    let missing = || format!("{name}'s picture is missing from the take's edit folder, so it cannot be selected again.");
    if !valid_sel_id(id) { return Err(missing()); }
    let Ok(bytes) = std::fs::read(target.folder().join(format!("{id}.png"))) else { return Err(missing()) };
    let mut load = document::eval(r#"
        const [src, mode] = await dioxus.recv();
        try { await document.getElementById("comicEditLayer").editLoadSel(src, mode); dioxus.send(true); } catch (e) { dioxus.send(false); }
    "#);
    let _ = load.send((data_url(&bytes), mode));
    match load.recv::<bool>().await {
        Ok(true) => Ok(()),
        _ => Err(format!("{name} could not be put back on the page.")),
    }
}

/// Put a kept selection back, saying so when it cannot be.
fn reselect(mut edit: EditState, id: String, mode: Option<&'static str>) {
    spawn(async move {
        if let Err(why) = load_selection(edit, &id, mode).await { edit.status.set(Some((why, true))) }
    });
}

fn forget_selection(mut edit: EditState, id: &str) {
    let Some(target) = edit.target.peek().clone() else { return };
    // selections.json can be edited by hand: its id must not name a file
    // outside the take's edit folder.
    if !valid_sel_id(id) { return }
    let mut list = edit.selections.peek().clone();
    list.retain(|s| s.id != id);
    if let Err(e) = write_selections(&target, &list) {
        edit.status.set(Some((format!("Could not forget the selection: {e}"), true)));
        return;
    }
    let _ = std::fs::remove_file(target.folder().join(format!("{id}.png")));
    edit.selections.set(list);
}

fn set_region_words(mut edit: EditState, id: &str, prompt: String) {
    let Some(target) = edit.target.peek().clone() else { return };
    let mut list = edit.selections.peek().clone();
    let Some(s) = list.iter_mut().find(|s| s.id == id) else { return };
    s.prompt = prompt;
    match write_selections(&target, &list) {
        Ok(()) => edit.selections.set(list),
        Err(e) => edit.status.set(Some((format!("Could not keep the words: {e}"), true))),
    }
}

/// Regions: Fix each kept selection that has words, one after the other,
/// each on the page as the one before left it, and keep each first answer
/// as a layer. Any model in the list works, as for Fix.
///
/// The panel stays busy from the first area to the last, so Fix, Fix each
/// and the rest wait; Cancel stops it, also between areas. It works on the
/// take it started on: if another take is opened meanwhile, it stops.
pub fn run_regions(ui: Ui, mut edit: EditState) {
    if *edit.busy.peek() { return }
    let Some(target) = edit.target.peek().clone() else { return };
    let list: Vec<SavedSelection> = edit.selections.peek().iter().filter(|s| !s.prompt.trim().is_empty()).cloned().collect();
    if list.is_empty() {
        edit.status.set(Some(("Give a kept selection some words first.".into(), true)));
        return;
    }
    let typed = edit.prompt.peek().clone();
    edit.busy.set(true);
    edit.cancel.set(false);
    spawn_run(edit, async move {
        let started = std::time::Instant::now();
        let total = list.len();
        let mut kept = 0;
        // Why it stopped early, and whether that is a failure; None when it
        // went through, or when the failed run has said why itself.
        let mut stopped: Option<(String, bool)> = None;
        let moved = |edit: EditState| edit.target.peek().as_ref() != Some(&target);
        let changed_take = |kept: usize| (format!("Fix each stopped: another take was opened. {kept} of {total} done on the take it started on."), true);
        for s in &list {
            if *edit.cancel.peek() {
                stopped = Some((format!("Cancelled after {kept} of {total}."), false));
                break;
            }
            if moved(edit) { stopped = Some(changed_take(kept)); break }
            if let Err(why) = load_selection(edit, &s.id, Some("replace")).await {
                stopped = Some((why, true));
                break;
            }
            edit.prompt.set(s.prompt.clone());
            let run = match plan(edit, Kind::Fix, true) {
                Ok(run) => run,
                Err(why) => { stopped = Some((why, true)); break }
            };
            let answered = run_planned(ui, edit, &run).await;
            if moved(edit) { stopped = Some(changed_take(kept)); break }
            let try_run = *edit.run_seq.peek();
            let first = edit.results.peek().iter().find(|r| r.run == try_run).cloned();
            match (answered, first) {
                // The next area is cut from the page as it looks with this layer
                // on it, so wait until the canvas has drawn it.
                (Some(n), Some(r)) if n > 0 => match keep(edit, r) {
                    Some(mut drawn) => { let _ = drawn.recv::<bool>().await; kept += 1 }
                    None => break,
                },
                (Some(0), _) => { stopped = Some((format!("Cancelled after {kept} of {total}."), false)); break }
                // Failed: the run has said why.
                _ => break,
            }
        }
        edit.prompt.set(typed);
        edit.cancel.set(false);
        edit.busy.set(false);
        live_waiting(ui, edit);
        let failed = edit.status.peek().as_ref().is_some_and(|(_, f)| *f);
        match stopped {
            Some(message) => edit.status.set(Some(message)),
            None if !failed && kept == total => edit.status.set(Some((format!("{kept} {} fixed in {} s, each kept as a layer.",
                if total == 1 { "area" } else { "areas" }, started.elapsed().as_secs()), false))),
            None => {}
        }
    });
}

/// A copy of a layer, mask and all, just above it.
fn duplicate_layer(mut edit: EditState, index: usize) {
    let Some(target) = edit.target.peek().clone() else { return };
    let mut layers = edit.layers.peek().clone();
    let Some(layer) = layers.get(index).cloned() else { return };
    let folder = target.folder();
    let id = next_layer_id(&layers, Some(&folder));
    let copied = std::fs::copy(folder.join(format!("{}.png", layer.id)), folder.join(format!("{id}.png")))
        .and_then(|_| if layer.mask { std::fs::copy(folder.join(format!("{}-mask.png", layer.id)), folder.join(format!("{id}-mask.png"))).map(|_| ()) } else { Ok(()) })
        .and_then(|_| ["sel", "ref"].into_iter().try_for_each(|kind| match std::fs::copy(folder.join(format!("{}-{kind}.png", layer.id)), folder.join(format!("{id}-{kind}.png"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }));
    if let Err(e) = copied {
        edit.status.set(Some((format!("Could not copy the layer: {e}"), true)));
        return;
    }
    layers.insert(index + 1, EditLayer { id: id.clone(), name: format!("{} copy", layer.name), locked: false, ..layer });
    if let Err(e) = write_layers(&target, &layers) {
        edit.status.set(Some((e, true)));
        return;
    }
    show_layers(layer_list(&target, &layers, &[id]));
    edit.layers.set(layers);
}

/// Merge a layer into the one under it; the lower one keeps its name.
fn merge_down(mut edit: EditState, index: usize) {
    let Some(target) = edit.target.peek().clone() else { return };
    let layers = edit.layers.peek().clone();
    if index == 0 || index >= layers.len() { return; }
    let (upper, lower) = (layers[index].clone(), layers[index - 1].clone());
    if lower.locked {
        edit.status.set(Some((format!("{} is locked.", lower.name), true)));
        return;
    }
    if !upper.visible {
        edit.status.set(Some((format!("{} is hidden: show it first to merge it down.", upper.name), true)));
        return;
    }
    if !lower.visible {
        edit.status.set(Some((format!("{} is hidden: show it first to merge into it.", lower.name), true)));
        return;
    }
    spawn(async move {
        let mut merge = document::eval(r#"const [u, l] = await dioxus.recv(); dioxus.send(document.getElementById("comicEditLayer")?.editMerge(u, l) ?? false);"#);
        let _ = merge.send((&upper.id, &lower.id));
        if !matches!(merge.recv::<bool>().await, Ok(true)) { return; }
        let folder = target.folder();
        for file in [format!("{}.png", upper.id), format!("{}-mask.png", upper.id), format!("{}-sel.png", upper.id), format!("{}-ref.png", upper.id), format!("{}-mask.png", lower.id)] {
            let _ = std::fs::remove_file(folder.join(file));
        }
        if edit.active.peek().as_ref().is_some_and(|(a, _)| *a == upper.id) { set_active(edit, Some((lower.id.clone(), false))); }
        // By id: a layer may have been moved or deleted during the wait.
        change_layers(edit, |l| {
            l.retain(|x| x.id != upper.id);
            if let Some(low) = l.iter_mut().find(|x| x.id == lower.id) {
                (low.mask, low.opacity, low.recipe) = (false, 1.0, None);
            }
        });
    });
}

/// Tell the canvas which layer (or mask) painting goes on.
fn set_active(mut edit: EditState, active: Option<(String, bool)>) {
    let eval = document::eval(r#"const [id, mask] = await dioxus.recv(); document.getElementById("comicEditLayer")?.editTarget(id, mask);"#);
    let _ = eval.send(active.clone().unwrap_or_default());
    edit.active.set(active);
    edit.status.set(None);
}

/// Write a layer or its mask as the canvas now has it.
fn save_layer_picture(mut edit: EditState, id: String, mask: bool) {
    let Some(target) = edit.target.peek().clone() else { return };
    if !valid_layer_id(&id) {
        return;
    }
    spawn(async move {
        let mut ask = document::eval(r#"const [id, mask] = await dioxus.recv(); dioxus.send(document.getElementById("comicEditLayer")?.editLayerPng(id, mask) ?? null);"#);
        let _ = ask.send((&id, mask));
        let picture: Option<String> = ask.recv().await.ok().flatten();
        let Some(bytes) = picture.as_deref().and_then(from_data_url) else { return };
        let folder = target.folder();
        let file = folder.join(if mask { format!("{id}-mask.png") } else { format!("{id}.png") });
        if let Err(e) = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(file, bytes)) {
            edit.status.set(Some((format!("Could not save the layer: {e}"), true)));
        }
    });
}

/// Delete a layer and its files, once the user has said yes. Found by id:
/// the list may have changed while the question was open.
fn delete_layer(mut edit: EditState, id: &str) {
    let Some(target) = edit.target.peek().clone() else { return };
    if !valid_layer_id(id) { return }
    let locked = edit.layers.peek().iter().find(|l| l.id == id).map(|l| (l.locked, l.name.clone()));
    match locked {
        None => return,
        Some((true, name)) => return edit.status.set(Some((format!("{name} was locked, so it was not deleted. Unlock it first."), true))),
        Some((false, _)) => {}
    }
    change_layers(edit, |l| l.retain(|layer| layer.id != id));
    // The list is saved first: if that failed, the layer and its files stay.
    if edit.layers.peek().iter().any(|l| l.id == id) {
        return;
    }
    for file in [format!("{id}.png"), format!("{id}-mask.png"), format!("{id}-sel.png"), format!("{id}-ref.png")] {
        let _ = std::fs::remove_file(target.folder().join(file));
    }
    if edit.active.peek().as_ref().is_some_and(|(a, _)| a == id) { set_active(edit, None); }
}

/// A new empty layer on top, to paint on.
fn new_paint_layer(edit: EditState) {
    let layers = edit.layers.peek().clone();
    let folder = edit.target.peek().as_ref().map(|t| t.folder());
    let id = next_layer_id(&layers, folder.as_deref());
    let paints = layers.iter().filter(|l| l.name.starts_with("Paint ")).count() + 1;
    change_layers(edit, |l| l.push(EditLayer { id: id.clone(), name: format!("Paint {paints}"), visible: true, opacity: 1.0, mask: false, locked: false, blend: String::new(), recipe: None }));
    set_active(edit, Some((id, false)));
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

/// The id for a new layer: one past every layer listed and every layer
/// picture in the take's folder, so a picture already on disk is never
/// written over (one was, when the list showed empty after a restart).
fn next_layer_id(layers: &[EditLayer], folder: Option<&std::path::Path>) -> String {
    let on_disk = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix("layer-")?.get(..4)?.parse::<u32>().ok());
    let next = layers.iter().filter_map(|l| l.id.strip_prefix("layer-")?.parse::<u32>().ok()).chain(on_disk).max().unwrap_or(0) + 1;
    format!("layer-{next:04}")
}

/// Keep a result as the top layer, with how it was made. Once kept, what
/// it returns answers when the canvas has drawn the new layer.
fn keep(mut edit: EditState, result: FixResult) -> Option<document::Eval> {
    let target = edit.target.peek().clone()?;
    let bytes = from_data_url(&result.src)?;
    let layers = edit.layers.peek().clone();
    let folder = target.folder();
    let id = next_layer_id(&layers, Some(&folder));
    let saved = std::fs::create_dir_all(&folder)
        .and_then(|_| std::fs::write(folder.join(format!("{id}.png")), bytes))
        .and_then(|_| match from_data_url(&result.sel) {
            Some(sel) => std::fs::write(folder.join(format!("{id}-sel.png")), sel),
            None => Ok(()),
        })
        .and_then(|_| match &result.reference {
            Some(reference) => std::fs::write(folder.join(format!("{id}-ref.png")), &reference.png),
            None => Ok(()),
        });
    if let Err(e) = saved {
        edit.status.set(Some((format!("Could not save the layer: {e}"), true)));
        return None;
    }
    let words: String = match swap_name(&result.prompt) {
        Some(name) => format!("as {name}"),
        None => result.prompt.split_whitespace().take(5).collect::<Vec<_>>().join(" "),
    };
    let mut layers = layers;
    layers.push(EditLayer {
        id: id.clone(), name: format!("{} {}{}", result.kind().label(), result.number, if words.is_empty() { String::new() } else { format!(": {words}") }), visible: true, opacity: 1.0, mask: false,
        locked: false, blend: String::new(),
        recipe: Some(Recipe { prompt: result.prompt.clone(), model: result.model, strength: result.strength, guide: result.guide, guide_strength: result.guide_strength, reference: result.reference.is_some(), detail: result.detail, remove: result.remove, character: result.character, extend: result.extend, live: result.live.then_some(result.place), file: result.file.clone(), workflow: result.workflow.clone() }),
    });
    if let Err(e) = write_layers(&target, &layers) {
        edit.status.set(Some((e, true)));
        return None;
    }
    choose(edit, None);
    let drawn = show_layers(layer_list(&target, &layers, &[id]));
    edit.layers.set(layers);
    edit.results.write().retain(|r| r.number != result.number);
    Some(drawn)
}

/// What a run does: a Fix, or one of the buttons beside it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fix,
    Detail,
    Remove,
    /// The selected person drawn again as a character from the library.
    Character,
    /// The area a paint stroke asked to have drawn again, as shares of the page.
    Live([f64; 4]),
    Extend(Extend),
}

impl Kind {
    fn of(detail: bool, remove: bool, character: bool, live: Option<[f64; 4]>, extend: Option<Extend>) -> Kind {
        match (detail, remove, live, extend) {
            _ if character => Kind::Character,
            (_, _, _, Some(x)) => Kind::Extend(x),
            (_, true, _, _) => Kind::Remove,
            (true, _, _, _) => Kind::Detail,
            (_, _, Some(place), _) => Kind::Live(place),
            _ => Kind::Fix,
        }
    }

    /// Its name on a Try, a kept layer and a layer's colour chip.
    fn label(self) -> &'static str {
        match self { Kind::Fix => "Fix", Kind::Detail => "Detail", Kind::Remove => "Remove", Kind::Character => "Character", Kind::Live(_) => "Live", Kind::Extend(_) => "Extend" }
    }

    fn live(self) -> Option<[f64; 4]> {
        if let Kind::Live(place) = self { Some(place) } else { None }
    }

    fn extend(self) -> Option<Extend> {
        if let Kind::Extend(x) = self { Some(x) } else { None }
    }
}

impl FixResult {
    fn kind(&self) -> Kind {
        Kind::of(self.detail, self.remove, self.character, self.live.then_some(self.place), self.extend)
    }
}

/// Change the selected part: the canvas cuts a square round the selection
/// from what is visible, ComfyUI fills it in once per answer asked for
/// (each with its own seed), and the canvas pastes each answer back inside
/// the selection as it was when Fix was pressed.
pub fn run_fix(ui: Ui, edit: EditState) {
    start_fix(ui, edit, Kind::Fix)
}

/// Make what is in the selection's box smaller and let the redraw model
/// picked draw the room round it: show more of the scene in a panel.
pub fn run_extend(ui: Ui, edit: EditState) {
    let extend = *edit.extend.peek();
    start_fix(ui, edit, Kind::Extend(extend))
}

/// Live: draw a paint stroke's area again from the prompt, as one answer
/// that replaces the last Live answer. A stroke made while a run is going
/// waits, its area joined to any other waiting one.
fn run_live(ui: Ui, mut edit: EditState, place: [f64; 4]) {
    let join = |p: [f64; 4], q: [f64; 4]| {
        let (x0, y0) = (p[0].min(q[0]), p[1].min(q[1]));
        let (x1, y1) = ((p[0] + p[2]).max(q[0] + q[2]), (p[1] + p[3]).max(q[1] + q[3]));
        [x0, y0, x1 - x0, y1 - y0]
    };
    if *edit.busy.peek() {
        let waiting = *edit.live_next.peek();
        edit.live_next.set(Some(waiting.map_or(place, |p| join(p, place))));
        return;
    }
    // The answer replaces the last Live one, so it covers that one's area too.
    let last = edit.results.peek().iter().rev().find(|r| r.live).map(|r| r.place);
    start_fix(ui, edit, Kind::Live(last.map_or(place, |p| join(p, place))))
}

/// Take the selected thing out and draw what is behind it, with the
/// instruction model picked last. The prompt is optional: it names what to
/// take out.
pub fn run_remove(ui: Ui, edit: EditState) {
    start_fix(ui, edit, Kind::Remove)
}

/// What Clean up asks the instruction model to take away.
const CLEANUP_WORDS: &str = "the stray marks, specks, smudges and blemishes";

/// Clean up: the brushed area (now the selection) is drawn again without
/// specks and stray marks, by Remove with its own words. What the Fix prompt
/// says is put back after; words typed there are used instead.
fn run_cleanup(ui: Ui, mut edit: EditState) {
    if *edit.busy.peek() || edit.target.peek().is_none() {
        return;
    }
    let typed = edit.prompt.peek().clone();
    if typed.trim().is_empty() {
        edit.prompt.set(CLEANUP_WORDS.into());
    }
    spawn_run(edit, async move {
        fix_now(ui, edit, Kind::Remove, false).await;
        edit.prompt.set(typed);
        live_waiting(ui, edit);
    });
}

/// Draw the selected person again as the character picked under Replace
/// with character, from its picture, in the same pose. With the
/// instruction model, which is shown the picture beside the page.
pub fn run_character(ui: Ui, edit: EditState) {
    start_fix(ui, edit, Kind::Character)
}

/// Draw the selected part again at four times the size and put it back:
/// finer lines and sharper eyes, same drawing. With the redraw model
/// picked, at 25%.
pub fn run_detail(ui: Ui, edit: EditState) {
    start_fix(ui, edit, Kind::Detail)
}

/// Start a run that holds the panel busy. It belongs to the component that
/// keeps the Edit state, not to the Fix or Layers panel it was started
/// from: those go when the user leaves the Edit tab, and their tasks with
/// them, which left `busy` set for good (Edit stuck until a restart), the
/// area words of Fix each in the prompt box, and a Redo's layer hidden.
/// The run and the state it must clear now live and die together.
fn spawn_run(edit: EditState, run: impl std::future::Future<Output = ()> + 'static) {
    dioxus::core::Runtime::current().spawn(edit.busy.origin_scope(), run);
}

fn start_fix(ui: Ui, edit: EditState, kind: Kind) {
    if *edit.busy.peek() || edit.target.peek().is_none() {
        return;
    }
    spawn_run(edit, async move {
        fix_now(ui, edit, kind, false).await;
        live_waiting(ui, edit);
    });
}

/// Run the Live stroke that waited for the panel to be free, if one did.
/// Every run that holds the panel busy ends with this, so a stroke never
/// waits for some later, unrelated run.
fn live_waiting(ui: Ui, mut edit: EditState) {
    let waiting = edit.live_next.take();
    if let Some(place) = waiting { run_live(ui, edit, place) }
}

/// One run's settings, read from the Fix panel as it starts.
struct Run {
    /// The take it works on; its answers belong to no other.
    target: Target,
    kind: Kind,
    prompt: String,
    /// 0-1.
    strength: f64,
    model: Model,
    /// The redraw model file, for the redraw path.
    file: String,
    /// The user's own workflow, when it is the model.
    mine: Option<comfy::EditWorkflow>,
    guide: Guide,
    guide_strength: f64,
    reference: Option<Reference>,
    answers: usize,
}

impl Run {
    /// Who does the work, in the messages.
    fn name(&self) -> &str {
        match self.model {
            Model::Krea => crate::edit_models::family_of(&self.file).map_or("The model", |f| f.name),
            Model::Ideogram | Model::Fibo => self.model.name(),
            Model::Mine => self.mine.as_ref().map_or("Your workflow", |w| w.name.as_str()),
        }
    }
}

/// The comic's Style Lab settings (Use settings for comic) as a redraw of
/// the selection: same model, LoRAs, sampler and steps.
fn comic_style(target: &Target) -> Result<comfy::EditWorkflow, String> {
    let setup = comfy::StyleSetup::load(&target.data.join("style-lab/active-workflow.json"))
        .ok_or("This comic has no Style Lab settings yet. In Style Lab, pick a test and press Use settings for comic.")?;
    comfy::style_as_edit(&setup)
}

/// Whether this comic has Style Lab settings Edit can redraw with.
fn has_comic_style(target: &Target) -> bool {
    target.data.join("style-lab/active-workflow.json").is_file()
}

/// What Comic style is told: the words typed, else the shot of the panel
/// the selection is in; then the character chosen and the comic's look.
fn comic_style_words(edit: EditState, target: &Target, typed: &str) -> String {
    let comics = target.data.clone();
    let page = pw_core::comic::pages(&comics).into_iter().find(|p| p.id() == target.page);
    let mut parts: Vec<String> = Vec::new();
    if !typed.is_empty() {
        parts.push(typed.to_string());
    } else if let Some(page) = &page {
        // The panel the Panel tool picked, else the one the selection's middle is in.
        let at = edit.selection.peek().panel.or_else(|| {
            let [x, y, w, h] = edit.selection.peek().box_?;
            let (pw, ph) = pw_core::comic::render_size(&comics, &target.page, &target.render)?;
            let (cx, cy) = ((x as f64 + w as f64 / 2.0) / pw as f64 * page.layout.width, (y as f64 + h as f64 / 2.0) / ph as f64 * page.layout.height);
            page.layout.panels.iter().position(|r| cx >= r.x && cx <= r.right() && cy >= r.y && cy <= r.bottom())
        });
        if let Some(shot) = at.and_then(|i| page.texts.get(i)).map(|t| t.trim()).filter(|t| !t.is_empty()) {
            parts.push(shot.to_string());
        }
    }
    let who = edit.style_cast.peek().clone();
    if !who.is_empty() {
        // The library: a comic of its own lives in <library>/comics/projects/<id>.
        let library = match target.data.parent().and_then(|p| p.file_name()) {
            Some(name) if name == "projects" => target.data.ancestors().nth(3).unwrap_or(&target.data).to_path_buf(),
            _ => target.data.clone(),
        };
        let people = pw_core::characters::load(&library);
        if let Some(c) = people.iter().find(|c| c.id() == who) {
            let name = c.get("name").trim().to_string();
            let look = pw_core::comic::look(c);
            parts.push(if look.is_empty() { name } else { format!("{name}: {look}") });
        }
    }
    let style = page.as_ref().map(|p| p.style_override.trim().to_string()).filter(|s| !s.is_empty())
        .unwrap_or_else(|| pw_core::comic::load_comic(&comics).style.trim().to_string());
    if !style.is_empty() {
        parts.push(style);
    }
    parts.join(". ")
}

/// What a press of Fix (or Detail, Remove, Live, Extend) will do, from the
/// panel as it is now; or why it cannot. `one` asks for a single answer
/// whatever the dots say.
fn plan(edit: EditState, kind: Kind, one: bool) -> Result<Run, String> {
    let target = edit.target.peek().clone().ok_or("No take is open.")?;
    let prompt = edit.prompt.peek().trim().to_string();
    let in_comic_style = *edit.model.peek() == Model::Mine && *edit.mine.peek() == comfy::COMIC_STYLE_ID;
    // Comic style draws the panel's own shot when nothing is written.
    let prompt = if in_comic_style && matches!(kind, Kind::Fix | Kind::Live(_)) { comic_style_words(edit, &target, &prompt) } else { prompt };
    if prompt.is_empty() && kind == Kind::Fix {
        return Err("Say what the selected part should become.".into());
    }
    // Replace with character: the whole instruction from the panel, unless
    // a Redo put a kept one in the box.
    let swap = (kind == Kind::Character && !prompt.starts_with(SWAP_LEAD)).then(|| edit.swap.peek().clone());
    if let Some(swap) = &swap {
        if swap.reference.is_none() {
            return Err("Pick a character under Replace with character.".into());
        }
    }
    let prompt = match &swap {
        Some(Swap { custom: Some(custom), .. }) if !custom.trim().is_empty() => custom.trim().to_string(),
        Some(swap) => swap_instruction(&swap.name, swap.keep_clothes, &prompt),
        None => prompt,
    };
    let file = edit.file.peek().clone();
    // Comic style is the comic's Style Lab setup. Only a redraw with it
    // (Fix, Live, Extend) needs one; Replace with character, Remove and
    // Detail use their own models and run without it.
    let redraws_with_mine = *edit.model.peek() == Model::Mine && matches!(kind, Kind::Fix | Kind::Live(_) | Kind::Extend(_));
    let mine = if *edit.mine.peek() == comfy::COMIC_STYLE_ID {
        match comic_style(&target) {
            Ok(workflow) => Some(workflow),
            Err(why) if redraws_with_mine => return Err(why),
            Err(_) => None,
        }
    } else {
        edit.workflows.peek().iter().find(|w| w.id == *edit.mine.peek()).cloned()
    };
    // A workflow of the user's that masks can stand in for the redraw
    // model; one that does not, for the instruction model.
    let masks = mine.as_ref().map(|w| w.mask().is_some());
    let redraw = if *edit.model.peek() == Model::Mine && masks == Some(true) { Model::Mine } else { Model::Krea };
    let dots = (*edit.answers.peek()).clamp(1, 8);
    let (strength, model, answers) = match kind {
        Kind::Detail => (DETAIL_STRENGTH, Model::Krea, dots),
        Kind::Remove => {
            let instruct = match *edit.instruct.peek() { Model::Mine if masks != Some(false) => Model::Ideogram, m => m };
            (1.0, instruct, dots)
        }
        // The picture must reach the model: a workflow of the user's only
        // when it has a reference input and does not mask.
        Kind::Character => {
            let takes = mine.as_ref().is_some_and(|w| w.mask().is_none() && w.reference().is_some());
            let instruct = match *edit.instruct.peek() { Model::Mine if !takes => Model::Ideogram, m => m };
            (1.0, instruct, dots)
        }
        Kind::Live(_) => ((*edit.live_strength.peek()).clamp(10.0, 100.0) / 100.0, redraw, 1),
        Kind::Extend(_) => (1.0, redraw, dots),
        Kind::Fix if *edit.model.peek() == Model::Mine && mine.is_none() => {
            return Err("That workflow is gone. Pick another in the Model list.".into());
        }
        Kind::Fix => (*edit.strength.peek() / 100.0, *edit.model.peek(), dots),
    };
    let guides = crate::edit_models::family_of(&file).is_some_and(|f| f.guide);
    let guide = if model == Model::Krea && guides && kind == Kind::Fix { *edit.guide.peek() } else { Guide::Off };
    let mine = mine.filter(|_| model == Model::Mine);
    let reference = match &swap {
        Some(swap) => swap.reference.clone(),
        None if model != Model::Krea && kind != Kind::Remove && mine.as_ref().is_none_or(|w| w.reference().is_some()) => edit.reference.peek().clone(),
        None => None,
    };
    Ok(Run {
        target, kind, prompt, strength, model, file, mine, guide, guide_strength: *edit.guide_strength.peek(), reference,
        answers: if one { 1 } else { answers },
    })
}

/// One press of Fix (or Detail, Remove, Live, Extend) from start to end;
/// how many answers came, or None when it was refused or failed. `one`
/// asks for a single answer whatever the dots say.
async fn fix_now(ui: Ui, mut edit: EditState, kind: Kind, one: bool) -> Option<usize> {
    if *edit.busy.peek() || edit.target.peek().is_none() {
        return None;
    }
    let run = match plan(edit, kind, one) {
        Ok(run) => run,
        Err(why) => { edit.status.set(Some((why, true))); return None; }
    };
    edit.busy.set(true);
    edit.cancel.set(false);
    let done = run_planned(ui, edit, &run).await;
    // A Cancel is for this run only: SAM 3 (Object, By words) looks at the
    // same flag, and would cancel itself until the next Fix.
    edit.cancel.set(false);
    edit.busy.set(false);
    done
}

/// A planned run, with the panel already busy; how many answers came.
async fn run_planned(ui: Ui, mut edit: EditState, run: &Run) -> Option<usize> {
    let kind = run.kind;
    edit.status.set(Some(("Preparing the selection…".into(), false)));
    let address = ui.gen.peek().settings.address.clone();
    let started = std::time::Instant::now();
    let outcome = fix(address, run, edit).await;
    // One Live answer at a time: the newest replaces the others.
    if kind.live().is_some() && matches!(outcome, Ok(n) if n > 0) {
        let newest = *edit.run_seq.peek();
        edit.results.write().retain(|r| !r.live || r.run == newest);
    }
    let done = match outcome {
        Ok(0) => Some(0),
        Ok(n) => {
            edit.status.set(Some((format!(
                "{n} {} in {} s, on the page now. {}Enter keeps it as a layer.",
                if n == 1 { "answer" } else { "answers" }, started.elapsed().as_secs(),
                if n == 1 { String::new() } else { format!("Keys 1-{n} or the mouse wheel step through them; ") }), false)));
            Some(n)
        }
        Err(why) => { edit.status.set(Some((why, true))); None }
    };
    done
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|e| Err(e.to_string()))
}

/// What the canvas cut for a run: its job (kept by the canvas until
/// `editDone`), the selection's box as shares of the page, the selection
/// as a PNG data URL, and the square and its mask for ComfyUI.
struct Prepared {
    job: String,
    place: [f64; 4],
    sel: String,
    image: Vec<u8>,
    mask: Vec<u8>,
    /// Where the selection is in the picture sent ("on the left of"), for
    /// a model that takes no mask; empty when it fills the middle.
    side: String,
}

async fn prepare(run: &Run) -> Result<Prepared, String> {
    let kind = run.kind;
    let mut ask = document::eval(r#"
        const [detail, region, extend, grow, tight] = await dioxus.recv();
        const layer = document.getElementById("comicEditLayer");
        try { dioxus.send(layer.editPrepare(detail, region, extend, grow, tight)); } catch (e) { dioxus.send({error: e.message || String(e)}); }
    "#);
    // An instruction model (Ideogram, FIBO) gets no mask: only the picture
    // says where to work. It gets the selection's own box, not a roomy
    // square: in a square of a tall page it saw the whole page in grey
    // bars, changed someone else and left the selected person as he was.
    let tight = run.mine.is_none() && matches!(run.model, Model::Ideogram | Model::Fibo);
    // A new person seldom fits the old one's outline: Replace with
    // character gets room round it (a share of the page's longer side).
    let grow = if kind == Kind::Character { 0.025 } else { 0.0 };
    let _ = ask.send((kind == Kind::Detail, kind.live(), kind.extend(), grow, tight));
    let prepared: Value = ask.recv().await.map_err(|e| e.to_string())?;
    if let Some(why) = prepared["error"].as_str() {
        return Err(why.to_string());
    }
    let p = |i: usize| prepared["place"][i].as_f64().unwrap_or_default();
    let job = prepared["job"].as_str().unwrap_or_default().to_string();
    let (Some(image), Some(mask)) = (prepared["image"].as_str().and_then(from_data_url), prepared["mask"].as_str().and_then(from_data_url)) else {
        job_done(&job);
        return Err("The page could not be read from the screen. Try again.".into());
    };
    let side = prepared["side"].as_str().unwrap_or_default().to_string();
    Ok(Prepared { job, place: [p(0), p(1), p(2), p(3)], sel: prepared["sel"].as_str().unwrap_or_default().to_string(), image, mask, side })
}

/// Let the canvas drop a run's working pictures.
fn job_done(job: &str) {
    let finished = document::eval(r#"const job = await dioxus.recv(); document.getElementById("comicEditLayer")?.editDone(job);"#);
    let _ = finished.send(job);
}

/// Run a Fix and put each answer in the results strip as it comes; how many came.
async fn fix(address: String, run: &Run, mut edit: EditState) -> Result<usize, String> {
    let ready = prepare(run).await?;
    let try_run = { let mut seq = edit.run_seq.write(); *seq += 1; *seq };
    edit.pending.set(Some((try_run, run.answers, ready.place)));
    edit.status.set(Some(("Checking ComfyUI for the models…".into(), false)));
    let mut done = 0;
    // However the run ends, the canvas lets go of its working pictures.
    let outcome = async {
        let workflow = build_graph(&address, run, ready.image.clone(), ready.mask.clone(), &ready.side, edit).await?;
        answers(&address, run, &ready, try_run, workflow, &mut done, edit).await
    }.await;
    edit.pending.set(None);
    job_done(&ready.job);
    match outcome {
        Err(why) if why == CANCELLED => {
            edit.status.set(Some((format!("Cancelled after {done} {}.", if done == 1 { "answer" } else { "answers" }), false)));
            Ok(0)
        }
        Err(why) => Err(why),
        Ok(()) => Ok(done),
    }
}

/// What the redraw path tells the model: the prompt, or for Detail, Live
/// and Extend with it the words that make them work.
fn redraw_words(prompt: &str, kind: Kind) -> String {
    match (kind, prompt.is_empty()) {
        (Kind::Detail, true) => DETAIL_WORDS.to_string(),
        (Kind::Detail, false) => format!("{prompt}, {DETAIL_WORDS}"),
        (Kind::Live(_), true) => LIVE_WORDS.to_string(),
        (Kind::Extend(_), true) => EXTEND_WORDS.to_string(),
        (Kind::Extend(_), false) => format!("{prompt}, {EXTEND_WORDS}"),
        _ => prompt.to_string(),
    }
}

/// The graph to queue for a run, with the square, its mask, the reference
/// and the words in it; the seed is set per answer.
async fn build_graph(address: &str, run: &Run, image: Vec<u8>, mask: Vec<u8>, side: &str, mut edit: EditState) -> Result<Value, String> {
    let (model, prompt, kind) = (run.model, run.prompt.as_str(), run.kind);
    if let Some(wf) = &run.mine {
        return mine_workflow(address, wf, (image, mask), run.reference.as_ref().map(|r| r.png.clone()), &mine_words(prompt, kind), run.strength).await;
    }
    let graph = match model {
        Model::Ideogram => serde_json::from_str(IDEOGRAM_EDIT).map_err(|e| e.to_string())?,
        Model::Fibo => serde_json::from_str(FIBO_EDIT).map_err(|e| e.to_string())?,
        _ => { let (a, f) = (address.to_string(), run.file.clone()); blocking(move || crate::edit_models::graph(&a, &f)).await? }
    };
    let Value::Object(graph) = graph else { return Err(format!("PromptWaffle's own workflow for {} could not be read.", run.name())) };
    let (graph, missing, reached) = crate::generate::resolve_models(address.to_string(), graph).await;
    if !reached {
        return Err("ComfyUI did not answer. Is it running?".into());
    }
    if !missing.is_empty() {
        return Err(format!("ComfyUI does not have what {} needs: {}.", run.name(), missing.join(", ")));
    }
    let mut workflow = Value::Object(graph);
    if model == Model::Krea {
        workflow["5"]["inputs"]["text"] = json!(crate::edit_models::words(&run.file, &redraw_words(prompt, kind)));
        workflow["11"]["inputs"]["denoise"] = json!(run.strength.clamp(0.05, 1.0));
        if kind == Kind::Detail {
            let a = address.to_string();
            let upscaler = blocking(move || upscale_model(&a)).await?;
            add_upscale(&mut workflow, &upscaler);
        }
        if run.guide != Guide::Off {
            let (a, guide) = (address.to_string(), run.guide);
            let found = blocking(move || guide_file(&a, guide)).await?;
            add_guide(&mut workflow, run.guide, run.guide_strength / 100.0, &found);
        }
    } else {
        workflow["5"]["inputs"]["value"] = json!(match &run.reference {
            _ if kind == Kind::Remove => remove_instruction(prompt),
            // Its prompt already says how to follow image 2. With two people
            // in the picture, "centred on" picked the wrong one: it is told
            // where the selected one stands.
            _ if kind == Kind::Character && !side.is_empty() => prompt.replacen(SWAP_WHO, &format!("The person to replace is the one {side} image 1;"), 1),
            _ if kind == Kind::Character => prompt.to_string(),
            // Ideogram follows a reference when the prompt names it as image 2.
            Some(_) => format!("{prompt}\n\nImage 2 is a reference: draw it with the same look as in image 2 (face, hair, clothes, colours and details), in image 1's style. Keep everything else in image 1 unchanged."),
            None => prompt.to_string(),
        });
        workflow["18"]["inputs"]["filename_prefix"] = json!("promptwaffle/edit");
    }
    edit.status.set(Some(("Sent to ComfyUI…".into(), false)));
    let a = address.to_string();
    let reference_png = run.reference.as_ref().map(|r| r.png.clone());
    blocking(move || {
        let crop = crate::generate::upload_bytes(&a, image, "image/png", "edit-crop.png")?;
        if model == Model::Krea {
            workflow["7"]["inputs"]["image"] = json!(crop);
            workflow["8"]["inputs"]["image"] = json!(crate::generate::upload_bytes(&a, mask, "image/png", "edit-mask.png")?);
        } else {
            workflow["55"]["inputs"]["image"] = json!(crop);
            if let Some(reference) = reference_png {
                let name = crate::generate::upload_bytes(&a, reference, "image/png", "edit-reference.png")?;
                workflow["70"] = json!({"class_type": "LoadImage", "inputs": {"image": name}});
                if model == Model::Fibo {
                    workflow["9"]["inputs"]["images.image_2"] = json!(["70", 0]);
                } else {
                    workflow["59"]["inputs"]["images.image1"] = json!(["70", 0]);
                    workflow["7"]["inputs"]["images.image2"] = json!(["70", 0]);
                }
            }
        }
        Ok(workflow)
    }).await
}

/// Queue the graph once per answer, each with its own seed, and put each
/// answer on the page and in the Try as it comes; `done` counts them.
async fn answers(address: &str, run: &Run, ready: &Prepared, try_run: usize, workflow: Value, done: &mut usize, mut edit: EditState) -> Result<(), String> {
    let model = run.model;
    let selection_only = model == Model::Krea || run.mine.as_ref().is_some_and(|w| w.mask().is_some());
    for n in 0..run.answers {
        let seed = crate::generate::random_seed() % (1 << 48);
        let mut graph = workflow.clone();
        if model == Model::Mine {
            if let Some(nodes) = graph.as_object_mut() { comfy::EditWorkflow::reseed(nodes, seed % (1 << 32)) }
        } else if model == Model::Krea {
            graph["11"]["inputs"]["seed"] = json!(seed);
        } else {
            graph["11"]["inputs"]["noise_seed"] = json!(seed);
            if model == Model::Ideogram { graph["7"]["inputs"]["seed"] = json!(seed) }
        }
        let of = if run.answers > 1 { format!(" ({} of {})", n + 1, run.answers) } else { String::new() };
        edit.status.set(Some((format!("{} is working on it{of}…", run.name()), false)));
        let bytes = run_graph(address, graph, edit).await?;
        let mut paste = document::eval(r#"
            const [job, src, mode] = await dioxus.recv();
            try {
                const layer = document.getElementById("comicEditLayer");
                if (!layer) throw new Error("The Edit tab was closed while this ran, so the answer was not put on the page.");
                dioxus.send(await layer.editPaste(job, src, mode));
            } catch (e) { dioxus.send({error: e.message || String(e)}); }
        "#);
        let _ = paste.send((&ready.job, data_url(&bytes), if selection_only { "selection" } else { "changed" }));
        let pasted: Value = paste.recv().await.map_err(|e| e.to_string())?;
        let (Some(src), Some(thumb)) = (pasted["layer"].as_str(), pasted["thumb"].as_str()) else {
            return Err(pasted["error"].as_str().unwrap_or("The answer could not be pasted back.").to_string());
        };
        // Another take opened meanwhile has its own answers; this is not one.
        if edit.target.peek().as_ref() != Some(&run.target) {
            return Err("Another take was opened while this ran, so the answer was not kept.".into());
        }
        let number = { let mut runs = edit.runs.write(); *runs += 1; *runs };
        let kind = run.kind;
        edit.results.write().push(FixResult {
            number, run: try_run, place: ready.place, prompt: run.prompt.clone(), seed, src: src.to_string(), thumb: thumb.to_string(),
            sel: ready.sel.clone(), model, strength: run.strength * 100.0, guide: run.guide, guide_strength: run.guide_strength, reference: run.reference.clone(),
            detail: kind == Kind::Detail, remove: kind == Kind::Remove, character: kind == Kind::Character, live: kind.live().is_some(), extend: kind.extend(),
            file: (model == Model::Krea).then(|| run.file.clone()), workflow: run.mine.as_ref().map(|w| w.id.clone()),
        });
        if n == 0 { choose(edit, Some(number)); }
        *done += 1;
    }
    Ok(())
}

const CANCELLED: &str = "Cancelled.";

/// What a workflow of the user's is told: the prompt, or for Remove, Live
/// and Extend the words the built-in models get.
fn mine_words(prompt: &str, kind: Kind) -> String {
    match (prompt.is_empty(), kind) {
        (_, Kind::Remove) => remove_instruction(prompt),
        (_, Kind::Character) => prompt.to_string(),
        (true, Kind::Live(_)) => LIVE_WORDS.to_string(),
        (true, Kind::Extend(_)) => EXTEND_WORDS.to_string(),
        (false, Kind::Extend(_)) => format!("{prompt}, {EXTEND_WORDS}"),
        _ => prompt.to_string(),
    }
}

/// A workflow of the user's with the selection in it: the picture (with
/// the mask as its transparency when that is how it reads the mask), the
/// mask, a reference and the prompt, sent to ComfyUI's input folder.
async fn mine_workflow(address: &str, wf: &comfy::EditWorkflow, (image, mask): (Vec<u8>, Vec<u8>), reference: Option<Vec<u8>>, words: &str, strength: f64) -> Result<Value, String> {
    if let Some(why) = wf.problem() {
        return Err(format!("{}: {why}", wf.name));
    }
    let (a, wf, words) = (address.to_string(), wf.clone(), words.to_string());
    blocking(move || {
        let alpha = wf.mask() == Some(comfy::EditMask::Alpha);
        let picture = if alpha { comfy::picture_with_mask(&image, &mask)? } else { image };
        let picture = crate::generate::upload_bytes(&a, picture, "image/png", "edit-crop.png")?;
        let mask = match wf.mask() {
            Some(comfy::EditMask::Node(_)) => Some(crate::generate::upload_bytes(&a, mask, "image/png", "edit-mask.png")?),
            _ => None,
        };
        let reference = match reference {
            Some(png) => Some(crate::generate::upload_bytes(&a, png, "image/png", "edit-reference.png")?),
            None => None,
        };
        wf.filled(&picture, mask.as_deref(), reference.as_deref(), &words, 0, strength)
            .map(Value::Object)
            .ok_or_else(|| format!("{} has no text input for the prompt (a CLIP Text Encode or a text node).", wf.name))
    }).await
}

/// The upscale model a Detail pass uses: OmniSR x4 if ComfyUI has it, else
/// another 4x one, else any. 4x_NMKD-Superscale left scratchy light marks in
/// hair at every strength and seed tried; OmniSR left none.
fn upscale_model(address: &str) -> Result<String, String> {
    let info = crate::generate::get_json(address, "/object_info/UpscaleModelLoader")
        .map_err(|_| "ComfyUI did not answer. Is it running?".to_string())?;
    let input = &info["UpscaleModelLoader"]["input"]["required"]["model_name"];
    // Older ComfyUI: [[names]]; newer: ["COMBO", {"options": [names]}].
    let listed = input[0].as_array().or_else(|| input[1]["options"].as_array());
    let names: Vec<String> = listed.into_iter().flatten().filter_map(Value::as_str)
        // Latent upscalers belong to video models and take no picture.
        .filter(|n| !n.to_lowercase().contains("latent")).map(String::from).collect();
    pick_upscaler(&names).ok_or_else(|| "Detail needs an upscale model in ComfyUI's models/upscale_models folder (for example 4x_NMKD-Superscale or OmniSR_X4).".into())
}

fn pick_upscaler(names: &[String]) -> Option<String> {
    let four = |n: &&String| { let l = n.to_lowercase(); l.contains("4x") || l.contains("x4") };
    let omni = |n: &&String| four(n) && n.to_lowercase().contains("omnisr");
    names.iter().find(omni).or_else(|| names.iter().find(four)).or(names.first()).cloned()
}

/// Enlarge the crop with the upscale model, then fit it to the 1024 square
/// Krea 2 draws in, so the model has the small part's pixels to work with.
fn add_upscale(workflow: &mut Value, model: &str) {
    workflow["30"] = json!({"class_type": "UpscaleModelLoader", "inputs": {"model_name": model}});
    workflow["31"] = json!({"class_type": "ImageUpscaleWithModel", "inputs": {"upscale_model": ["30", 0], "image": ["7", 0]}});
    workflow["32"] = json!({"class_type": "ImageScale", "inputs": {"image": ["31", 0], "upscale_method": "lanczos", "width": 1024, "height": 1024, "crop": "disabled"}});
    workflow["9"]["inputs"]["pixels"] = json!(["32", 0]);
}

/// Make a picture the reference, or say why not.
fn set_reference(mut edit: EditState, name: String, bytes: Vec<u8>) {
    spawn(async move {
        match blocking(move || pw_core::images::reference_png(&bytes, 1024)).await {
            Ok(png) => {
                edit.reference.set(Some(Reference { name, png }));
                edit.status.set(None);
            }
            Err(why) => edit.status.set(Some((why, true))),
        }
    });
}

fn reference_from_file(edit: EditState) {
    spawn(async move {
        let Some(file) = rfd::AsyncFileDialog::new().set_title("Reference picture")
            .add_filter("Pictures", &pw_core::images::EXTENSIONS).pick_file().await else { return };
        set_reference(edit, file.file_name(), file.read().await);
    });
}

fn reference_from_selection(mut edit: EditState) {
    spawn(async move {
        let mut grab = document::eval(r#"
            try { dioxus.send(document.getElementById("comicEditLayer").editSelectionPng()); }
            catch (e) { dioxus.send("error:" + (e.message || String(e))); }
        "#);
        match grab.recv::<String>().await {
            Ok(src) => match src.strip_prefix("error:") {
                Some(why) => edit.status.set(Some((why.to_string(), true))),
                None => if let Some(bytes) = from_data_url(&src) { set_reference(edit, "Part of the page".into(), bytes) },
            },
            Err(e) => edit.status.set(Some((e.to_string(), true))),
        }
    });
}

/// A character with pictures to use: id, name, and its pictures whose
/// files are there as (slot, name): the reference pictures first, by their
/// names, then the display picture.
pub(crate) type Pictured = (String, String, Vec<(u8, String)>);

/// The characters with a picture to replace someone with, or to show the
/// instruction model.
pub(crate) fn characters_with_pictures(library: &std::path::Path) -> Vec<Pictured> {
    pw_core::characters::load(library).iter()
        .map(|c| {
            let mut pictures: Vec<(u8, String)> = c.references().into_iter()
                .filter(|r| c.reference_file(library, r.slot).is_some())
                .map(|r| (r.slot, r.name)).collect();
            if c.reference_file(library, 1).is_some() {
                pictures.push((1, "Display picture".into()));
            }
            (c.id().to_string(), c.get("name").to_string(), pictures)
        })
        .filter(|(_, _, pictures)| !pictures.is_empty())
        .collect()
}

/// Pick the character (and picture) for Replace with character: the slot
/// asked for, else its first reference picture, else its display picture.
/// An empty id picks no one.
fn swap_pick(mut edit: EditState, library: std::path::PathBuf, id: String, slot: Option<u8>) {
    if id.is_empty() {
        let keep_clothes = edit.swap.peek().keep_clothes;
        return edit.swap.set(Swap { keep_clothes, ..Swap::default() });
    }
    let people = pw_core::characters::load(&library);
    let Some(person) = people.iter().find(|c| c.id() == id) else { return };
    let first = person.references().into_iter().map(|r| r.slot).chain([1])
        .find(|&n| person.reference_file(&library, n).is_some());
    let Some((slot, file)) = slot.or(first).and_then(|n| person.reference_file(&library, n).map(|f| (n, f))) else {
        return edit.status.set(Some((format!("{} has no picture to use.", person.get("name")), true)));
    };
    let name = person.get("name").to_string();
    let keep_clothes = edit.swap.peek().keep_clothes;
    edit.swap.set(Swap { id: id.clone(), name: name.clone(), slot, keep_clothes, reference: None, custom: None });
    spawn(async move {
        let made = blocking(move || {
            let bytes = std::fs::read(&file).map_err(|e| format!("Could not read {name}'s picture: {e}"))?;
            pw_core::images::reference_png(&bytes, 1024).map(|png| Reference { name: format!("{name}'s picture"), png })
        }).await;
        // Only if this is still the pick.
        if edit.swap.peek().id != id || edit.swap.peek().slot != slot { return }
        match made {
            Ok(reference) => { edit.swap.write().reference = Some(reference); edit.status.set(None); }
            Err(why) => edit.status.set(Some((why, true))),
        }
    });
}

/// `value` is "<character id>:<slot>": that picture as the reference.
fn reference_from_character(mut edit: EditState, library: std::path::PathBuf, value: String) {
    let Some((id, slot)) = value.rsplit_once(':').and_then(|(id, n)| Some((id.to_string(), n.parse::<u8>().ok()?))) else { return };
    let people = pw_core::characters::load(&library);
    let Some(person) = people.iter().find(|c| c.id() == id) else { return };
    let what = if slot == 1 { "display picture".to_string() } else { person.reference_name(slot) };
    match person.reference_file(&library, slot).map(std::fs::read) {
        Some(Ok(bytes)) => set_reference(edit, format!("{}: {what}", person.get("name")), bytes),
        _ => edit.status.set(Some((format!("{} has no {what} to read.", person.get("name")), true))),
    }
}

/// What PromptWaffle's own guide nodes need, found in ComfyUI: the Krea 2
/// control file (in its loras folder) and, for Depth, the depth model; or
/// why they are not there. Any control file with "control" and the guide's
/// word in its name counts, so new ones work once they are there.
fn guide_file(address: &str, guide: Guide) -> Result<(String, String), String> {
    let info = crate::generate::get_json(address, "/object_info/PromptWaffleKrea2Guide")?;
    let Some(files) = info["PromptWaffleKrea2Guide"]["input"]["required"]["control_file"][0].as_array() else {
        return Err("Guides need PromptWaffle's own ComfyUI nodes: run install-comfyui-node.bat, then restart ComfyUI.".into());
    };
    let names = |list: &Value| list.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    let mut depth_model = String::new();
    if guide == Guide::Depth {
        let info = crate::generate::get_json(address, "/object_info/PromptWaffleDepth")?;
        let models = names(&info["PromptWaffleDepth"]["input"]["required"]["depth_model"][0]);
        depth_model = models.iter().find(|m| m.to_lowercase().contains("large")).or(models.first()).cloned().ok_or(
            "The Depth guide needs a Depth Anything V2 model in ComfyUI's models/depth_anything folder: the folder of depth-anything/Depth-Anything-V2-Large-hf from Hugging Face.")?;
    }
    let words: &[&str] = if guide == Guide::Depth { &["depth"] } else { &["canny", "line"] };
    let file = names(&Value::Array(files.clone())).into_iter()
        .find(|f| { let f = f.to_lowercase(); f.contains("control") && words.iter().any(|w| f.contains(w)) })
        .ok_or_else(|| if guide == Guide::Depth {
            "ComfyUI has no Krea 2 depth control in its loras folder: put depth-control-lora.safetensors from Patil/Krea-2-depth-controlnet there.".to_string()
        } else {
            "ComfyUI has no Krea 2 lines control in its loras folder: a Krea 2 control file with \"canny\" or \"line\" in its name.".to_string()
        })?;
    Ok((file, depth_model))
}

/// Make the control picture from the crop (node 7) and put PromptWaffle's
/// Krea 2 Guide node between the model and the sampler.
fn add_guide(workflow: &mut Value, guide: Guide, strength: f64, (file, depth_model): &(String, String)) {
    let depth = guide == Guide::Depth;
    workflow["20"] = if depth {
        json!({"class_type": "PromptWaffleDepth", "inputs": {"image": ["7", 0], "depth_model": depth_model}})
    } else {
        json!({"class_type": "Canny", "inputs": {"image": ["7", 0], "low_threshold": 0.4, "high_threshold": 0.8}})
    };
    workflow["21"] = json!({"class_type": "PromptWaffleKrea2Guide", "inputs": {
        "model": ["1", 0], "vae": ["3", 0], "latent": ["9", 0], "control_image": ["20", 0],
        "control_file": file, "strength": strength.clamp(0.0, 2.0), "depth": depth}});
    workflow["4"]["inputs"]["model"] = json!(["21", 0]);
}

/// Stop the running Fix. Only the flag is set here: the run itself takes
/// its own prompt back from ComfyUI (see `take_back`), so Cancel between
/// Fix each's areas, or before anything was queued, stops nothing else
/// ComfyUI is doing (a Generate run, say). Make take cannot be cancelled.
fn cancel_fix(mut edit: EditState) {
    if *edit.taking.peek() { return }
    edit.cancel.set(true);
    // A stroke waiting for Live is cancelled with the run.
    edit.live_next.set(None);
    edit.status.set(Some(("Cancelling…".into(), false)));
}

/// Take Edit's own prompt back from ComfyUI: off the queue if it waits,
/// stopped if it is the one running. ComfyUI is told to stop only when
/// its running prompt is this one, and with its id, so a run of anything
/// else carries on.
fn take_back(address: &str, id: &str) {
    let _ = crate::generate::post_json(address, "/queue", &json!({"delete": [id]}));
    let running = crate::generate::get_json(address, "/queue").is_ok_and(|queue| {
        queue["queue_running"].as_array().is_some_and(|list| list.iter().any(|run| run[1] == id))
    });
    if running {
        let _ = crate::generate::post_json(address, "/interrupt", &json!({"prompt_id": id}));
    }
}

/// Pick the model a Try or a kept layer was made with, so Again and Redo
/// run on it: its redraw file, its instruction model or the user's own
/// workflow. Detail always redraws with the file; Remove uses the
/// instruction model, so the model picked for Fix stays as it is.
/// A workflow taken out of the list since is refused, list unchanged.
fn pick_model(mut edit: EditState, kind: Kind, model: Model, file: Option<String>, workflow: Option<String>) -> Result<(), String> {
    if let Some(id) = &workflow {
        if !edit.workflows.peek().iter().any(|w| w.id == *id) {
            return Err("The workflow this was made with is no longer in the Model list. Add it again, or pick another model and press Fix.".into());
        }
    }
    if let Some(file) = file { edit.file.set(file) }
    if let Some(id) = workflow { edit.mine.set(id) }
    match kind {
        Kind::Detail => {}
        Kind::Remove | Kind::Character => edit.instruct.set(model),
        _ => {
            edit.model.set(model);
            if matches!(model, Model::Ideogram | Model::Fibo) { edit.instruct.set(model) }
        }
    }
    Ok(())
}

/// The Fix panel's settings, so Redo can run a recipe and leave them as
/// the user had them.
struct Panel {
    prompt: String,
    model: Model,
    instruct: Model,
    file: String,
    mine: String,
    strength: f64,
    live_strength: f64,
    guide: Guide,
    guide_strength: f64,
    reference: Option<Reference>,
}

impl Panel {
    fn read(edit: EditState) -> Panel {
        Panel {
            prompt: edit.prompt.peek().clone(), model: *edit.model.peek(), instruct: *edit.instruct.peek(),
            file: edit.file.peek().clone(), mine: edit.mine.peek().clone(), strength: *edit.strength.peek(),
            live_strength: *edit.live_strength.peek(), guide: *edit.guide.peek(), guide_strength: *edit.guide_strength.peek(),
            reference: edit.reference.peek().clone(),
        }
    }

    fn put(self, mut edit: EditState) {
        edit.prompt.set(self.prompt);
        edit.model.set(self.model);
        edit.instruct.set(self.instruct);
        edit.file.set(self.file);
        edit.mine.set(self.mine);
        edit.strength.set(self.strength);
        edit.live_strength.set(self.live_strength);
        edit.guide.set(self.guide);
        edit.guide_strength.set(self.guide_strength);
        edit.reference.set(self.reference);
    }
}

/// Make a kept result again with its prompt and selection, on the page as
/// it is now: the layer itself is hidden while it runs, so the model sees
/// what is under it today, not what was under it then. The Fix panel keeps
/// the user's own settings; a Redo that makes no answer shows the layer again.
fn redo_layer(ui: Ui, mut edit: EditState, index: usize) {
    if *edit.busy.peek() { return }
    let Some(target) = edit.target.peek().clone() else { return };
    let Some(layer) = edit.layers.peek().get(index).cloned() else { return };
    let Some(recipe) = layer.recipe.clone() else { return };
    let Ok(sel) = std::fs::read(target.folder().join(format!("{}-sel.png", layer.id))) else {
        edit.status.set(Some(("This layer's selection was not kept, so it cannot be redone.".into(), true)));
        return;
    };
    let reference = if recipe.reference {
        let Ok(png) = std::fs::read(target.folder().join(format!("{}-ref.png", layer.id))) else {
            edit.status.set(Some(("This layer's reference picture was not kept, so it cannot be redone.".into(), true)));
            return;
        };
        Some(Reference { name: format!("{}'s reference", layer.name), png })
    } else {
        None
    };
    // The recipe goes into the panel only long enough to plan the run.
    let users = Panel::read(edit);
    let kind = Kind::of(recipe.detail, recipe.remove, recipe.character, recipe.live, recipe.extend);
    if let Err(why) = pick_model(edit, kind, recipe.model, recipe.file.clone(), recipe.workflow.clone()) {
        return edit.status.set(Some((why, true)));
    }
    edit.prompt.set(recipe.prompt);
    edit.strength.set(recipe.strength);
    edit.live_strength.set(recipe.strength);
    edit.guide.set(recipe.guide);
    edit.guide_strength.set(recipe.guide_strength);
    edit.reference.set(reference);
    let planned = plan(edit, kind, false);
    users.put(edit);
    let run = match planned {
        Ok(run) => run,
        Err(why) => return edit.status.set(Some((why, true))),
    };
    let id = layer.id.clone();
    let show = move |edit: EditState, visible: bool| change_layers(edit, |l| if let Some(x) = l.iter_mut().find(|x| x.id == id) { x.visible = visible });
    edit.busy.set(true);
    edit.cancel.set(false);
    show(edit, false);
    spawn_run(edit, async move {
        let mut load = document::eval(r#"const src = await dioxus.recv(); await document.getElementById("comicEditLayer")?.editLoadSel(src, "replace"); dioxus.send(true);"#);
        let _ = load.send(data_url(&sel));
        let _ = load.recv::<bool>().await;
        let answered = run_planned(ui, edit, &run).await;
        if !matches!(answered, Some(n) if n > 0) {
            if edit.target.peek().as_ref() == Some(&run.target) {
                show(edit, true);
            } else if let Err(why) = show_on_disk(&run.target, &layer.id) {
                // Another take is open now: its own list is not touched.
                let mut edit = edit;
                edit.status.set(Some((format!("{} stays hidden on the take it was redone on: {why}", layer.name), true)));
            }
        }
        edit.cancel.set(false);
        edit.busy.set(false);
        live_waiting(ui, edit);
    });
}

/// Show a layer again in a take's saved list when that take is no longer
/// the one open (a Redo that ended after another take was opened). The
/// list is read as saved, not filtered, so nothing else in it changes.
fn show_on_disk(target: &Target, id: &str) -> Result<(), String> {
    let path = target.folder().join("layers.json");
    let mut layers: Vec<EditLayer> = read_list(&path)?;
    let Some(layer) = layers.iter_mut().find(|l| l.id == id) else { return Ok(()) };
    layer.visible = true;
    write_list(&path, &layers, "layers")
}

/// Queue a graph in ComfyUI, wait for it, and fetch the first picture it
/// saved. A run ComfyUI loses (restart, cleared queue) is an error.
async fn run_graph(address: &str, workflow: Value, mut edit: EditState) -> Result<Vec<u8>, String> {
    // Cancelled while the page was being cut or sent: nothing is queued.
    if *edit.cancel.peek() {
        return Err(CANCELLED.into());
    }
    let a = address.to_string();
    let watch = crate::generate::StepWatch::start(address);
    let client = watch.client.clone();
    edit.steps.set(None);
    let id = blocking(move || {
        let (status, answer) = crate::generate::post_json(&a, "/prompt", &json!({"prompt": workflow, "client_id": client}))?;
        match answer["prompt_id"].as_str() {
            Some(id) if status == 200 && answer["node_errors"].as_object().is_none_or(|n| n.is_empty()) => Ok(id.to_string()),
            _ => Err(comfy::refusal(&answer)),
        }
    }).await?;
    let images = loop {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        if watch.steps() != *edit.steps.peek() {
            edit.steps.set(watch.steps());
        }
        if *edit.cancel.peek() {
            let (a, i) = (address.to_string(), id.clone());
            let _ = blocking(move || { take_back(&a, &i); Ok(()) }).await;
            return Err(CANCELLED.into());
        }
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
        let mut r = crate::generate::picture_agent().get(&comfy::view_url(&a, &picture)).call().map_err(|e| e.to_string())?;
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
            run_graph(&address, workflow, edit).await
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
    /// The layout panel the Panel tool picked last, while the selection is that.
    pub panel: Option<usize>,
}

#[derive(Deserialize)]
struct Report {
    pixels: u64,
    #[serde(rename = "box")]
    bounds: Option<[u32; 4]>,
    #[serde(default)]
    panel: Option<usize>,
    #[serde(default)]
    undo: usize,
    #[serde(default)]
    redo: usize,
}

/// Every selection tool, grouped as in the tool box: (group, tool, icon, name, how).
/// The tool box, by group: name, colour, tools (id, icon, name, how to use).
/// The colour marks the group and the chosen tool: select blue, by colour and
/// brush (wand, similar colour, selection brush and eraser) cyan, paint
/// orange, comic green, find (AI) violet.
/// Each tool: name in the canvas, its key, icon, label, how to use it.
/// L, R and P are taken (Layout, Render, Final proof; see tutorial.rs).
const TOOLS: &[(&str, &str, &[(&str, &str, &str, &str, &str)])] = &[
    ("Select", "#60a5fa", &[
        ("rect", "M", "square", "Rectangle", "Drag. Hold Shift while dragging for a square."),
        ("ellipse", "O", "circle", "Ellipse", "Drag. Hold Shift while dragging for a circle."),
        ("polygon", "G", "triangle", "Polygon", "Click each corner. Click the first point, double-click or press Enter to close; Esc cancels."),
        ("lasso", "A", "edit-3", "Lasso", "Draw round the area; letting go closes it."),
        ("curve", "C", "git-commit", "Bezier", "Click for a corner, press and drag for a curve. Click the first point, double-click or press Enter to close."),
        ("magnetic", "N", "link", "Magnetic lasso", "Click points round a shape: the line between them follows its edges. Close as with the polygon."),
        ("transform", "T", "move", "Move selection", "Drag inside the selection to move it; drag a corner of its box to scale it (Shift keeps its shape)."),
    ]),
    // One short word, so the label fits the box on one line.
    ("Brush", "#22d3ee", &[
        ("wand", "W", "zap", "Magic wand", "Click a colour: selects the touching area within the threshold."),
        ("similar", "S", "droplet", "Similar colour", "Click a colour: selects it everywhere on the page."),
        ("brush", "B", "edit-2", "Selection brush", "Paint the selection on."),
        ("erase", "X", "delete", "Selection eraser", "Paint the selection off."),
    ]),
    ("Paint", "#fb923c", &[
        ("paint", "D", "pen-tool", "Paint", "Paint on the chosen layer in the Colour. On a mask it hides. A selection keeps strokes inside it."),
        ("rub", "E", "minus-circle", "Eraser", "Rub out the chosen layer (Paint layer first, or a Try kept as a layer). On a mask it shows again. Size and Softness are above the page."),
        ("stamp", "K", "copy", "Stamp", "Copy one part of the picture over another, onto the chosen layer. Alt+click the spot to copy from, then paint where it goes. Copy from: the page as seen, or only the chosen layer."),
        ("heal", "J", "wind", "Clean up", "Brush over specks, stray lines or smudges: the instruction model draws that spot again without them (words typed in the Fix prompt are used instead)."),
    ]),
    ("Comic", "#4ade80", &[
        ("panel", "F", "columns", "Panel", "Click a panel: selects it inside its drawn frame."),
    ]),
    ("Find", "#a78bfa", &[
        ("object", "Q", "crosshair", "Object", "Click a thing: SAM 3 finds all of it, inside that panel."),
        ("words", "Y", "search", "By words", "Click on the page: a box opens there; type what to find and press Enter. That panel is searched."),
    ]),
];

/// The tool box beside the picture.
#[component]
pub fn EditTools() -> Element {
    rsx! {
        div { class: "comic-edit-tools", role: "toolbar", aria_label: "Selection tools",
            for (group, colour, tools) in TOOLS.iter() {
                div { key: "{group}", class: "comic-edit-toolgroup", style: "--group: {colour}", role: "group", aria_label: "{group}",
                span { class: "comic-edit-group", "{group}" }
                div { class: "comic-edit-grid",
                    for (tool, letter, icon, name, how) in tools.iter() {
                        button {
                            key: "{tool}", r#type: "button", class: "comic-edit-tool",
                            "data-edit-tool": *tool, "data-edit-key": letter.to_ascii_lowercase(), aria_pressed: "false",
                            title: "{name} ({letter}): {how}", aria_label: "{name}", aria_keyshortcuts: "{letter}",
                            Icon { name: icon }
                        }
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
    let mut shots = edit.shots;
    use_effect(move || shots.set(plan().panels.iter().map(|p| p.shot.clone()).collect()));
    // Leaving Edit drops the selection; a message about it goes too.
    use_drop(move || {
        let mut status = edit.status;
        let _ = status.try_write().map(|mut said| *said = None);
    });
    // A new take: its own layers and its own unkept answers.
    use_hook(move || {
        let mut edit = edit;
        // A damaged list shows as empty and is not saved over; say so now,
        // not at the first save.
        fn or_empty<T>(read: Result<Vec<T>, String>, damaged: &mut Vec<String>) -> Vec<T> {
            read.unwrap_or_else(|why| { damaged.push(why); Vec::new() })
        }
        let mut damaged = Vec::new();
        let layers = or_empty(read_layers(&target), &mut damaged);
        let tries = or_empty(read_tries(&target), &mut damaged);
        let selections = or_empty(read_selections(&target), &mut damaged);
        if !damaged.is_empty() {
            edit.status.set(Some((format!("Part of this take's Edit work could not be read, so it shows as empty and will not be saved over: {}. Move that file out of the take's edit folder to start afresh.", damaged.join("; ")), true)));
        }
        // Numbered on from the take's kept and unkept answers, so names do not repeat.
        let kept = layers.iter().filter_map(|l| {
            let rest = ["Fix ", "Detail ", "Remove ", "Character ", "Live ", "Extend "].iter().find_map(|p| l.name.strip_prefix(p))?;
            rest.split(':').next()?.parse::<usize>().ok()
        });
        edit.runs.set(kept.chain(tries.iter().map(|t| t.number)).max().unwrap_or(0));
        edit.run_seq.set(tries.iter().map(|t| t.run).max().unwrap_or(0));
        edit.results.set(tries);
        edit.chosen.set(None);
        edit.layers.set(layers);
        edit.selections.set(selections);
        edit.target.set(Some(target));
        edit.active.set(None);
    });
    // Unkept answers follow the take to disk, so switching takes, leaving
    // Edit or closing the app does not lose them.
    use_effect(move || {
        let results = edit.results.read().clone();
        let Some(target) = edit.target.peek().clone() else { return };
        let mut ui = ui;
        let asked = TRIES_ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        spawn(async move {
            if let Err(why) = blocking(move || write_tries(&target, &results, asked)).await {
                ui.toast("error", why);
            }
        });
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
                    if !value.starts_with(r#"{"kind":"selection""#) {
                        let Ok(note) = serde_json::from_str::<Value>(&value) else { return };
                        match note["kind"].as_str() {
                            Some("sam") => run_sam(ui, edit, note),
                            Some("live") => {
                                let p = |i: usize| note["place"][i].as_f64().unwrap_or_default();
                                run_live(ui, edit, [p(0), p(1), p(2), p(3)]);
                            }
                            Some("layer_changed") => save_layer_picture(edit, note["id"].as_str().unwrap_or_default().to_string(), note["mask"] == true),
                            Some("say") => { let mut edit = edit; edit.status.set(Some((note["text"].as_str().unwrap_or_default().to_string(), note["ok"] != true))); }
                            Some("cleanup") => run_cleanup(ui, edit),
                            _ => {}
                        }
                        return;
                    }
                    if let Ok(report) = serde_json::from_str::<Report>(&value) {
                        selection.set(Selection { pixels: report.pixels, box_: report.bounds, undo: report.undo, redo: report.redo, panel: report.panel });
                    }
                },
            }
            EditReel { edit }
        }
    }
}

/// The row above the picture: the selection mode, the active tool's settings,
/// selection undo and the Select menu.
#[component]
pub fn EditOptions(edit: EditState) -> Element {
    let ui = use_context::<Ui>();
    let selection = edit.selection;
    let live_strength = (edit.live_strength)();
    // Each mode drawn as the old selection (left square) and the new shape
    // (right square), filled where the result is.
    const A: &str = "M1 1h11v9H1z";
    const B: &str = "M7 5h11v9H7z";
    const BOTH: &str = "M7 5h5v5H7z";
    let modes = [
        ("replace", "Replace", "A new selection replaces the old one", B.to_string()),
        ("add", "Add", "Add to the selection (or hold Shift)", format!("{A}M12 5h6v9H7v-4h5z")),
        ("subtract", "Subtract", "Take away from the selection (or hold Alt)", format!("{A}{BOTH}")),
        ("intersect", "Intersect", "Keep only where both overlap (or hold Shift+Alt)", BOTH.to_string()),
        ("either", "Either", "Keep where one or the other is, not both", format!("{A}{B}")),
    ];
    let menu: &[(&str, &str, &str)] = &[
        ("all", "Select all", "Ctrl+A"),
        ("none", "Deselect", "Esc or Ctrl+Shift+A"),
        ("reselect", "Reselect", "Ctrl+Shift+D"),
        ("invert", "Invert", "Ctrl+I"),
        ("grow", "Grow", "by Amount"),
        ("shrink", "Shrink", "by Amount"),
        ("border", "Border", "Amount wide"),
        ("feather", "Feather", "by Amount"),
        ("smooth", "Smooth", ""),
        ("overlay", "Show as mask", "Ctrl+H"),
        ("from_layer", "From chosen layer", "what it covers"),
    ];
    let saved = (edit.selections)();
    let s = selection();
    let readout = match s.box_ {
        Some([x0, y0, x1, y1]) => format!("{} × {} px selected", x1 - x0, y1 - y0),
        None => "Nothing selected".to_string(),
    };
    rsx! {
        div { class: "comic-edit-options",
            span { class: "comic-edit-mode-label comic-edit-opt-select", "Mode" }
            div { class: "comic-edit-modes comic-edit-opt-select", role: "group", aria_label: "Selection mode",
                for (mode, name, how, fill) in modes {
                    button { key: "{mode}", r#type: "button", class: "control-btn", "data-edit-mode": mode,
                        aria_pressed: if mode == "replace" { "true" } else { "false" }, aria_label: name, title: "{name}: {how}",
                        svg { view_box: "0 0 19 15", width: "25", height: "20", "aria-hidden": "true",
                            path { d: "{fill}", fill: "currentColor", fill_rule: "evenodd", opacity: "0.85" }
                            path { d: "{A}{B}", fill: "none", stroke: "currentColor", stroke_width: "0.9" }
                        }
                    }
                }
            }
            label { class: "comic-edit-opt-select", title: "Feather: a soft edge for each new shape you draw, in pixels. 0 cuts hard; 10-30 lets a Fix blend into what is round it instead of ending in a seam.", "Feather"
                input { id: "editFeather", class: "comic-input", r#type: "number", min: "0", max: "200", value: "0" }
            }
            label { class: "comic-edit-edge", title: "Edge: moves the selection's edge out (right) or in (left), in pixels, so a change covers a little more or less. Drag right after Find to take in hair, outlines and shadows it missed.",
                "Edge"
                input { id: "editEdge", r#type: "range", min: "-60", max: "60", step: "2", value: "0", disabled: s.pixels == 0 }
                span { id: "editEdgeValue", class: "comic-edit-edge-value", "0 px" }
            }
            label { class: "comic-edit-opt-colour-tools", title: "What the colour tools read, and what Stamp copies: the page as seen, or only the chosen layer", "Sample"
                select { id: "editSample", class: "comic-input",
                    option { value: "page", "Page" }
                    option { value: "layer", "Chosen layer" }
                }
            }
            label { class: "comic-edit-opt-colour-tools", title: "How far a colour may be from the clicked one (0-255), for the colour tools", "Threshold"
                input { id: "editThreshold", class: "comic-input", r#type: "number", min: "0", max: "255", value: "40" }
            }
            label { class: "comic-edit-opt-brush comic-edit-edge", title: "Brush size, in pixels. [ and ] make it smaller and bigger.", "Size"
                input { id: "editBrush", r#type: "range", min: "2", max: "400", step: "1", value: "40",
                    oninput: |e: FormEvent| { let v = e.value(); document::eval(&format!("document.getElementById('editBrushValue').textContent = '{} px'", v.parse::<u32>().unwrap_or(40))); } }
                span { id: "editBrushValue", class: "comic-edit-edge-value", "40 px" }
            }
            label { class: "comic-edit-opt-soft comic-edit-edge", title: "Softness: 0 is a hard edge; higher fades the brush's edge so a stroke or copy blends in.", "Softness"
                input { id: "editSoft", r#type: "range", min: "0", max: "100", step: "5", value: "30",
                    oninput: |e: FormEvent| { let v = e.value(); document::eval(&format!("document.getElementById('editSoftValue').textContent = '{}%'", v.parse::<u32>().unwrap_or(0))); } }
                span { id: "editSoftValue", class: "comic-edit-edge-value", "30%" }
            }
            label { class: "comic-edit-opt-words", title: "What By words looks for, e.g. cat, red mug, the woman's sweater", "Find"
                input { id: "editWords", class: "comic-input comic-edit-words", r#type: "text", placeholder: "e.g. cat" }
            }
            label { class: "comic-edit-opt-paint", title: "The colour Paint uses", "Colour"
                input { id: "editColour", class: "comic-edit-colour", r#type: "color", value: "#1a1a1a" }
            }
            label { class: "comic-edit-check comic-edit-opt-paint",
                title: "Live: each time you let go of a paint stroke, the redraw model picked in the Model list draws the area round it again from the Fix prompt (or as plain comic art with none). The answer waits on the page; Enter keeps it, and the next stroke's answer replaces it.",
                input { id: "editLive", r#type: "checkbox" }
                "Live"
            }
            label { class: "comic-edit-opt-paint", title: "How much Live redraws: lower keeps more of the strokes as painted", "Strength"
                input { id: "editLiveStrength", class: "comic-input", r#type: "number", min: "10", max: "100", step: "5", value: "{live_strength}",
                    oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { let mut s = edit.live_strength; s.set(v.clamp(10.0, 100.0)) } }
                "%"
            }
            label { class: "comic-edit-check comic-edit-opt-shape", title: "Smooth (anti-aliased) edges on shapes",
                input { id: "editSmooth", r#type: "checkbox", checked: true }
                "Smooth edges"
            }
            span { class: "comic-edit-spacer" }
            // Undo and redo are on the tab row, where every tab has them.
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
                    button { r#type: "button", role: "menuitem", disabled: s.pixels == 0,
                        onclick: move |e: MouseEvent| { e.stop_propagation(); save_selection(edit, String::new()); document::eval("document.querySelector('.comic-edit-menu')?.removeAttribute('open')"); },
                        span { "Keep selection" } span { class: "comic-edit-key", "with this take" } }
                    for sel in saved {
                        div { key: "{sel.id}", class: "comic-edit-saved", role: "menuitem",
                            button { r#type: "button", title: "Put this selection back (the mode says how it combines)",
                                onclick: { let id = sel.id.clone(); move |_| { let id = id.clone(); reselect(edit, id, None); document::eval("document.querySelector('.comic-edit-menu')?.removeAttribute('open')"); } },
                                "{sel.name}" }
                            button { r#type: "button", class: "comic-icon-btn", title: "Forget this selection", aria_label: "Forget {sel.name}",
                                onclick: { let id = sel.id.clone(); move |_| forget_selection(edit, &id) },
                                Icon { name: "x" } }
                        }
                    }
                }
            }
            p { class: "comic-readout", role: "status", "{readout}" }
            button { id: "editDeselect", r#type: "button", class: "control-btn comic-edit-deselect", "data-edit-cmd": "none",
                disabled: s.pixels == 0, title: "Drop the selection (Esc or Ctrl+Shift+A)",
                Icon { name: "x-square" } span { "Deselect" } }
            // The clear "I'm happy with this" step: Lettering opens on it.
            button { id: "editUseThisBtn", r#type: "button", class: "control-btn comic-edit-use-this",
                disabled: (edit.busy)() || (edit.target)().is_none(),
                title: "Use the page as you see it now: saved as a new take if there are layers, and made the page's preferred take, which Lettering, the Pages list and the book use",
                onclick: move |_| use_this_one(ui, edit),
                Icon { name: "check-circle" } span { "Use this one" } }
        }
    }
}

/// Keep the user's own workflows as they are in the list now.
fn save_workflows(ui: Ui, mut edit: EditState) {
    if let Err(e) = comfy::save_edit_workflows(&ui.data.peek(), &edit.workflows.peek()) {
        edit.status.set(Some((format!("Could not keep the workflow list: {e}"), true)));
    }
}

/// Take the workflow ComfyUI last ran into Edit's Model list, if Edit can
/// use it: a Load Image for the picture, a text input for the prompt and a
/// Save Image for the answer.
fn add_workflow(ui: Ui, mut edit: EditState) {
    let address = ui.gen.peek().settings.address.clone();
    edit.status.set(Some(("Asking ComfyUI for its last run…".into(), false)));
    // "Add…" is an action, not a choice: show the current choice again.
    document::eval(r#"const s = document.getElementById("editModel"); const o = [...s.options].find(o => o.defaultSelected); if (o) s.value = o.value;"#);
    spawn(async move {
        let a = address.clone();
        let got = blocking(move || crate::generate::get_json(&a, "/history?max_items=1")).await;
        let nodes = match got.map(|h| comfy::workflow_from_history(&h)) {
            Ok(Some(n)) => n,
            Ok(None) => return edit.status.set(Some(("ComfyUI has no finished run yet. Run your edit workflow once in ComfyUI, then add it.".into(), true))),
            Err(e) => return edit.status.set(Some((e, true))),
        };
        // A workflow with paid partner nodes costs money each run: refused.
        if let Err(why) = crate::generate::refuse_paid_nodes(address, nodes.clone()).await {
            return edit.status.set(Some((why, true)));
        }
        let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()));
        let wf = comfy::EditWorkflow { id: id.clone(), name: comfy::edit_workflow_name(&nodes), nodes };
        let why = wf.problem().or(wf.prompt_target().is_none().then_some("It has no text input for the prompt."));
        if let Some(why) = why {
            return edit.status.set(Some((format!("ComfyUI's last run cannot be used in Edit. {why}"), true)));
        }
        if let Some(same) = edit.workflows.peek().iter().find(|w| w.nodes == wf.nodes) {
            let (id, name) = (same.id.clone(), same.name.clone());
            edit.mine.set(id);
            edit.model.set(Model::Mine);
            return edit.status.set(Some((format!("That workflow is in the list already, as {name}."), false)));
        }
        let kind = if wf.mask().is_some() { "it redraws the selection" } else { "it follows what you write" };
        let name = wf.name.clone();
        edit.workflows.write().push(wf);
        save_workflows(ui, edit);
        edit.mine.set(id.clone());
        edit.model.set(Model::Mine);
        let data = ui.data.peek().clone();
        let _ = pw_core::state::save_setting(&data, "editMine", &format!("mine:{id}"));
        let _ = pw_core::state::save_setting(&data, "editModelKind", "mine");
        edit.status.set(Some((format!("Added {name}: {kind}. Rename it beside the list."), false)));
    });
}

/// A model file's name without its folder and extension.
fn short_name(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.trim_end_matches(".safetensors").to_string()
}

/// Say what the selection should become and run it: the panel at the top of
/// the Edit tab's right column. Its answers wait as a Try (see EditTry).
#[component]
pub fn EditFix(edit: EditState) -> Element {
    let ui = use_context::<Ui>();
    let selected = (edit.selection)().pixels > 0;
    let (mut prompt, mut strength, mut model, mut answers, mut guide) = (edit.prompt, edit.strength, edit.model, edit.answers, edit.guide);
    let mut guide_strength = edit.guide_strength;
    let mut reference = edit.reference;
    let library = ui.data;
    let cast = use_memo(move || characters_with_pictures(&library()));
    let swap = (edit.swap)();
    let swap_src = use_memo(move || edit.swap.read().reference.as_ref().map(|r| data_url(&r.png)));
    let chosen_person = cast().into_iter().find(|(id, ..)| *id == swap.id);
    let reference_src = use_memo(move || reference.read().as_ref().map(|r| data_url(&r.png)));
    let busy = (edit.busy)();
    let status = (edit.status)();
    // A refusal is said under the buttons; bring it on screen, or the
    // press looks like it did nothing.
    use_effect(move || {
        if edit.status.read().as_ref().is_some_and(|(_, failed)| *failed) {
            let _ = document::eval("requestAnimationFrame(() => document.querySelector('.comic-edit-status.failed')?.scrollIntoView({block: 'nearest'}))");
        }
    });
    let krea = model() == Model::Krea;
    let mut file = edit.file;
    let installed = edit.installed;
    let mut instruct = edit.instruct;
    let (mut mine, mut workflows) = (edit.mine, edit.workflows);
    let picked = workflows().into_iter().find(|w| w.id == mine());
    let style_on = model() == Model::Mine && mine() == comfy::COMIC_STYLE_ID;
    let mine_masks = style_on || picked.as_ref().is_some_and(|w| w.mask().is_some());
    let has_style = edit.target.read().as_ref().is_some_and(has_comic_style);
    let mut style_cast = edit.style_cast;
    let people: Vec<(String, String)> = if style_on {
        let mut list: Vec<(String, String)> = pw_core::characters::load(&ui.data.peek()).iter()
            .map(|c| (c.id().to_string(), c.get("name").trim().to_string())).filter(|(_, n)| !n.is_empty()).collect();
        list.sort_by_key(|(_, n)| n.to_lowercase());
        list
    } else { Vec::new() };
    // Strength means something to models that redraw a masked part.
    let redraws = krea || (model() == Model::Mine && mine_masks);
    let mut naming = use_signal(|| false);
    use_hook(move || {
        let data = ui.data.peek().clone();
        workflows.set(comfy::load_edit_workflows(&data));
        let saved = pw_core::state::load_setting(&data, "editModelFile");
        if let Some(id) = pw_core::state::load_setting(&data, "editMine").strip_prefix("mine:").map(String::from) {
            if id == comfy::COMIC_STYLE_ID || workflows.peek().iter().any(|w| w.id == id) { mine.set(id) }
        }
        match pw_core::state::load_setting(&data, "editInstructModel").as_str() {
            "fibo" => instruct.set(Model::Fibo),
            "mine" if workflows.peek().iter().any(|w| w.id == *mine.peek() && w.mask().is_none()) => instruct.set(Model::Mine),
            _ => {}
        }
        if pw_core::state::load_setting(&data, "editModelKind") == "mine" && !mine.peek().is_empty() { model.set(Model::Mine) }
        let address = ui.gen.peek().settings.address.clone();
        spawn(async move {
            let Ok(list) = blocking(move || crate::edit_models::installed(&address)).await else { return };
            let mut file = file;
            let mut installed = installed;
            if list.iter().any(|(_, f)| *f == saved) { file.set(saved) }
            else if !list.iter().any(|(_, f)| *f == *file.peek()) {
                // The tested Krea 2 file is missing: take the first Krea 2, else the first.
                let pick = list.iter().find(|(fam, _)| *fam == "Krea 2").or(list.first()).map(|(_, f)| f.clone());
                if let Some(f) = pick { file.set(f) }
            }
            installed.set(list);
        });
    });
    let has_fibo = installed().iter().any(|(fam, _)| *fam == crate::edit_models::INSTRUCT_FIBO);
    // Families in order, each with its files; the chosen file is listed
    // even before ComfyUI has answered.
    let groups: Vec<(&'static str, Vec<String>)> = {
        let list: Vec<_> = installed().into_iter().filter(|(fam, _)| *fam != crate::edit_models::INSTRUCT_FIBO).collect();
        let mut groups: Vec<(&'static str, Vec<String>)> = Vec::new();
        for (fam, f) in list.iter() {
            match groups.last_mut() { Some((g, fs)) if g == fam => fs.push(f.clone()), _ => groups.push((fam, vec![f.clone()])) }
        }
        if !list.iter().any(|(_, f)| *f == file()) {
            let fam = crate::edit_models::family_of(&file()).map_or("Redraw", |f| f.name);
            groups.insert(0, (fam, vec![file()]));
        }
        groups
    };
    let regions = (edit.selections)();
    // The Panel tool picked a panel with shot text: offer its words.
    let panel_words = (edit.selection)().panel
        .and_then(|i| Some((i, edit.shots.read().get(i)?.clone())))
        .filter(|(_, w)| !w.is_empty() && *w != prompt());
    // Guide works only with a family it was made for (Krea 2).
    let guides = krea && crate::edit_models::family_of(&file()).is_some_and(|f| f.guide);
    let extras = [guides && guide() != Guide::Off, !krea && reference().is_some()].iter().filter(|on| **on).count();
    rsx! {
        div { class: "comic-edit-fix", role: "group", aria_label: "Fix",
            div { class: "comic-edit-fix-head",
                span { class: "comic-edit-group", "Fix" }
                select { id: "editModel", class: "comic-input", aria_label: "Model",
                    title: "Who makes the change. Redraw models draw only inside the selection; Fix, Detail, Live and Extend use the one picked. Instruction models (Ideogram 4.6, FIBO 2 Edit) follow what you write and can use a reference picture; Remove uses the one picked last.",
                    onchange: move |e| {
                        let v = e.value();
                        let data = ui.data.peek().clone();
                        if v == "add" {
                            add_workflow(ui, edit);
                        } else if let Some(id) = v.strip_prefix("mine:") {
                            let masks = id == comfy::COMIC_STYLE_ID || workflows.peek().iter().find(|w| w.id == id).is_some_and(|w| w.mask().is_some());
                            mine.set(id.to_string());
                            model.set(Model::Mine);
                            let _ = pw_core::state::save_setting(&data, "editMine", &v);
                            let _ = pw_core::state::save_setting(&data, "editModelKind", "mine");
                            if !masks {
                                instruct.set(Model::Mine);
                                let _ = pw_core::state::save_setting(&data, "editInstructModel", "mine");
                            }
                        } else if v == "ideogram" || v == "fibo" {
                            let m = if v == "fibo" { Model::Fibo } else { Model::Ideogram };
                            model.set(m);
                            instruct.set(m);
                            let _ = pw_core::state::save_setting(&data, "editInstructModel", &v);
                            let _ = pw_core::state::save_setting(&data, "editModelKind", "");
                        } else {
                            model.set(Model::Krea);
                            let _ = pw_core::state::save_setting(&data, "editModelFile", &v);
                            let _ = pw_core::state::save_setting(&data, "editModelKind", "");
                            file.set(v);
                        }
                    },
                    for (family, files) in groups.iter().cloned() {
                        optgroup { label: "{family}",
                            for f in files {
                                option { value: "{f}", selected: krea && f == file(), {short_name(&f)} }
                            }
                        }
                    }
                    if has_style || style_on {
                        optgroup { label: "This comic",
                            option { value: "mine:{comfy::COMIC_STYLE_ID}", selected: style_on, "Comic style (Style Lab)" }
                        }
                    }
                    optgroup { label: "Instruction edit",
                        option { value: "ideogram", selected: model() == Model::Ideogram, "Ideogram 4.6" }
                        if has_fibo || model() == Model::Fibo {
                            option { value: "fibo", selected: model() == Model::Fibo, "FIBO 2 Edit (fast)" }
                        }
                    }
                    optgroup { label: "Your workflows",
                        for w in workflows() {
                            option { value: "mine:{w.id}", selected: model() == Model::Mine && w.id == mine(), "{w.name}" }
                        }
                        option { value: "add", selected: false, "Add my ComfyUI workflow (last run)…" }
                    }
                }
            }
            if let (Some(w), true) = (picked.clone(), model() == Model::Mine) {
                div { class: "comic-edit-mine",
                    if naming() {
                        input { id: "editMineName", class: "comic-input", value: "{w.name}", aria_label: "Workflow name",
                            onmounted: move |e| { spawn(async move { let _ = e.set_focus(true).await; }); },
                            onkeydown: move |e| if e.key() == Key::Enter || e.key() == Key::Escape { naming.set(false) },
                            onchange: {
                                let id = w.id.clone();
                                move |e: Event<FormData>| {
                                    let name = e.value().trim().to_string();
                                    if !name.is_empty() {
                                        if let Some(x) = workflows.write().iter_mut().find(|x| x.id == id) { x.name = name }
                                        save_workflows(ui, edit);
                                    }
                                    naming.set(false);
                                }
                            },
                        }
                    } else {
                        span { class: "comic-edit-mine-kind",
                            if w.mask().is_some() { "Redraws the selection" } else { "Follows what you write" } }
                        button { id: "editMineRename", r#type: "button", class: "control-btn", title: "Change this workflow's name",
                            onclick: move |_| naming.set(true), "Rename" }
                        button { id: "editMineDrop", r#type: "button", class: "control-btn comic-icon-btn",
                            title: "Take this workflow out of the list (ComfyUI keeps it)", aria_label: "Take this workflow out of the list",
                            onclick: {
                                let id = w.id.clone();
                                move |_| {
                                    workflows.write().retain(|x| x.id != id);
                                    save_workflows(ui, edit);
                                    model.set(Model::Krea);
                                    if *instruct.peek() == Model::Mine { instruct.set(Model::Ideogram) }
                                    let _ = pw_core::state::save_setting(&ui.data.peek(), "editModelKind", "");
                                }
                            },
                            Icon { name: "x" } }
                    }
                }
            }
            if style_on {
                p { class: "comic-edit-answers-what",
                    "Redraws the selection with this comic's Style Lab settings (its model, LoRAs and sampler). With the box empty it draws the shot of the panel the selection is in; the character and the comic's look are added." }
                label { class: "comic-edit-style-cast", title: "A character to draw in the selection: their look from Character Builder goes into the prompt",
                    "Character"
                    select { id: "editStyleCharacter", class: "comic-input",
                        onchange: move |e| style_cast.set(e.value()),
                        option { value: "", selected: style_cast().is_empty(), "None" }
                        for (id, name) in people {
                            option { key: "{id}", value: "{id}", selected: style_cast() == id, "{name}" }
                        }
                    }
                }
            }
            textarea {
                id: "editPrompt", class: "comic-input", rows: "2",
                placeholder: "What the selected part should become, e.g. a rubber duck",
                value: "{prompt}",
                oninput: move |e| prompt.set(e.value()),
                onkeydown: move |e| if e.key() == Key::Enter && !e.modifiers().shift() && selected && !busy { e.prevent_default(); run_fix(ui, edit) },
            }
            if let Some((i, words)) = panel_words {
                button { id: "editPanelWords", r#type: "button", class: "control-btn comic-edit-panel-words",
                    title: "Put panel {i + 1}'s shot text from the page in the box: Fix then draws the panel again from it",
                    onclick: move |_| prompt.set(words.clone()), "Use panel {i + 1}'s words" }
            }
            if redraws {
                label { class: "comic-edit-strength", title: "100% draws the selection anew. Lower keeps more of what is there (Refine).",
                    "Strength"
                    input { id: "editStrength", r#type: "range", min: "5", max: "100", step: "5", value: "{strength}",
                        oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { strength.set(v.clamp(5.0, 100.0)) } }
                    span { class: "comic-edit-strength-value", "{strength}%" }
                }
                p { class: "comic-edit-answers-what",
                    if strength() >= 100.0 { "Strength 100%: the selected part is drawn anew from your words. Lower it to keep more of what is there: around 40-70% changes colours and details but keeps the shapes." }
                    else { "Strength {strength}%: keeps the shapes and some of what is there; higher draws more anew, lower changes less." }
                }
            }
            div { class: "comic-edit-answers",
                span { class: "comic-edit-answers-label", "Answers" }
                div { id: "editAnswers", class: "comic-edit-dots", role: "radiogroup", aria_label: "How many answers",
                    for n in 1..=8usize {
                        button { key: "{n}", r#type: "button", role: "radio", aria_checked: "{answers() == n}",
                            class: if n == answers() { "on" } else { "" },
                            aria_label: "{n}", title: if n == 1 { "Make 1 answer".to_string() } else { format!("Make {n} answers to choose from") },
                            onclick: move |_| answers.set(n), "{n}" }
                    }
                }
                p { class: "comic-edit-answers-what",
                    if answers() == 1 { "Fix makes one version. Pick more to get several, each a little different, and keep the one you like." }
                    else { "Fix makes {answers()} versions, each a little different. They show on the page as they finish; keep the one you like." }
                }
            }
            div { class: "comic-edit-fix-run",
                if busy {
                    // Make take only saves the page: nothing to cancel.
                    button { id: "editCancelBtn", r#type: "button", class: "control-btn", disabled: (edit.cancel)() || (edit.taking)(),
                        title: if (edit.taking)() { "Saving the new take…" } else { "Stop this run; answers already made stay" },
                        onclick: move |_| cancel_fix(edit), "Cancel" }
                } else {
                    button {
                        id: "editFixBtn", r#type: "button", class: "control-btn primary",
                        disabled: !selected || (prompt.read().trim().is_empty() && !style_on),
                        title: if !selected { "Select a part of the page first" } else { "Change the selected part" },
                        onclick: move |_| run_fix(ui, edit),
                        if strength() < 100.0 && redraws { "Refine" } else { "Fix" }
                    }
                    button {
                        id: "editDetailBtn", r#type: "button", class: "control-btn",
                        disabled: !selected,
                        title: "Draw the selected part again at four times the size, for finer lines and sharper eyes; the drawing stays the same. Uses the redraw model picked in the Model list, at 25%; the prompt is optional (say what it is, like \"a woman's face\").",
                        onclick: move |_| run_detail(ui, edit),
                        "Detail"
                    }
                    button {
                        id: "editRemoveBtn", r#type: "button", class: "control-btn",
                        disabled: !selected,
                        title: "Take the selected thing out and draw what is behind it. Uses the instruction model picked last in the Model list (Ideogram 4.6 to start); the prompt is optional (name what to take out, like \"the rubber duck and its splash\").",
                        onclick: move |_| run_remove(ui, edit),
                        "Remove"
                    }
                    button {
                        id: "editExtendBtn", r#type: "button", class: "control-btn",
                        disabled: !selected,
                        title: "Show more of the scene: what is in the selection's box is made smaller and the redraw model picked in the Model list draws the room round it. Select a panel with the Panel tool (F) to do it inside its frame; Ctrl+A for a one-picture page. Which sides and how much are under the gear; the prompt is optional (naming the place helps).",
                        onclick: move |_| run_extend(ui, edit),
                        "Extend"
                    }
                }
                details { class: "comic-edit-menu comic-edit-more",
                    summary { class: "control-btn comic-icon-btn", title: if guides { "Extend and Guide" } else if krea { "Extend" } else { "Extend and Reference picture" },
                        aria_label: "More settings", Icon { name: "settings" }
                        if extras > 0 { span { class: "comic-edit-more-on" } } }
                    div { class: "comic-edit-menu-list",
                        div { class: "comic-edit-extend", role: "group", aria_label: "Extend",
                            title: "Where Extend puts the new room, and how much smaller what is there becomes. With no side ticked on a direction, the room is split on both sides.",
                            span { class: "comic-edit-reference-label", "Extend" }
                            for (side, label) in [("left", "Left"), ("right", "Right"), ("top", "Top"), ("bottom", "Bottom")] {
                                label { key: "{side}", class: "comic-edit-check",
                                    input { r#type: "checkbox", "data-extend-side": side,
                                        checked: { let x = (edit.extend)(); match side { "left" => x.left, "right" => x.right, "top" => x.top, _ => x.bottom } },
                                        onchange: move |e| { let on = e.checked(); let mut sig = edit.extend; let mut x = *sig.peek();
                                            match side { "left" => x.left = on, "right" => x.right = on, "top" => x.top = on, _ => x.bottom = on }; sig.set(x) } }
                                    "{label}"
                                }
                            }
                            label { "By"
                                input { id: "editExtendAmount", class: "comic-input", r#type: "number", min: "5", max: "50", step: "5",
                                    value: "{((edit.extend)().amount * 100.0).round()}",
                                    oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { let mut sig = edit.extend; let mut x = *sig.peek(); x.amount = (v / 100.0).clamp(0.05, 0.5); sig.set(x) } }
                                "%"
                            }
                        }
                        if guides {
                            label { title: "Keep the shape of what is there while it is redrawn: Depth keeps shapes and distances, Lines keeps outlines. Needs PromptWaffle's ComfyUI nodes and a Krea 2 control file.",
                                "Guide"
                                select { id: "editGuide", class: "comic-input",
                                    onchange: move |e| guide.set(match e.value().as_str() { "depth" => Guide::Depth, "lines" => Guide::Lines, _ => Guide::Off }),
                                    option { value: "off", selected: guide() == Guide::Off, "None" }
                                    option { value: "depth", selected: guide() == Guide::Depth, "Depth" }
                                    option { value: "lines", selected: guide() == Guide::Lines, "Lines" }
                                }
                            }
                            label { hidden: guide() == Guide::Off,
                                title: "How hard the guide holds the shape. 100% holds it; on the test mug it let go below about 70%. Above 100% holds harder at some cost to the picture.",
                                "Hold"
                                input { id: "editGuideStrength", class: "comic-input", r#type: "number", min: "10", max: "150", step: "10", value: "{guide_strength}",
                                    oninput: move |e| if let Ok(v) = e.value().parse::<f64>() { guide_strength.set(v.clamp(10.0, 150.0)) } }
                                "%"
                            }
                        } else if !krea {
                            div { class: "comic-edit-reference", role: "group", aria_label: "Reference picture",
                                title: "A picture the instruction model is shown beside the page, so what it draws looks like it: a character's sheet, a file, or a selected part of the page.",
                                span { class: "comic-edit-reference-label", "Reference" }
                                if let (Some(r), Some(src)) = (reference(), reference_src()) {
                                    img { class: "comic-edit-reference-thumb", src: "{src}", alt: "{r.name}", title: "{r.name}" }
                                    button { id: "editReferenceClear", r#type: "button", class: "control-btn comic-icon-btn", title: "No reference",
                                        aria_label: "Remove the reference picture", onclick: move |_| reference.set(None), Icon { name: "x" } }
                                }
                            }
                            if !cast().is_empty() {
                                // Every picture of every character, by the names given in the Character Builder.
                                select { id: "editReferenceCharacter", class: "comic-input", aria_label: "Use one of a character's pictures",
                                    onchange: move |e| { let v = e.value(); if !v.is_empty() { reference_from_character(edit, library.peek().clone(), v) } },
                                    option { value: "", selected: true, "Character…" }
                                    for (id, name, pictures) in cast() {
                                        optgroup { key: "{id}", label: "{name}",
                                            for (slot, what) in pictures { option { key: "{slot}", value: "{id}:{slot}", "{name}: {what}" } }
                                        }
                                    }
                                }
                            }
                            div { class: "comic-edit-fix-run",
                                button { id: "editReferenceFile", r#type: "button", class: "control-btn", title: "Pick a picture file", onclick: move |_| reference_from_file(edit), "File…" }
                                button { id: "editReferenceSelection", r#type: "button", class: "control-btn", disabled: !selected,
                                    title: "Use the selected part of the page as the reference; then select what to change", onclick: move |_| reference_from_selection(edit), "From selection" }
                            }
                        }
                    }
                }
            }
            details { id: "editSwap", class: "comic-edit-regions comic-edit-swap", open: !swap.id.is_empty(),
                summary { title: "Draw the selected person again as a character from your library, in the same pose", "Replace with character" }
                if cast().is_empty() {
                    p { class: "comic-edit-swap-what", "No character has a picture yet. Give one a display picture or a reference sheet in Characters." }
                } else {
                    p { class: "comic-edit-swap-what",
                        "Select the person first (Object or By words finds them). They are drawn again as the character, keeping their pose, size, angle and expression. The selection is widened a little for it; if hair or an outline still shows, drag Edge (row above the page) to the right." }
                    div { class: "comic-edit-swap-pick",
                        if let Some(src) = swap_src() {
                            img { class: "comic-edit-swap-thumb", src: "{src}", alt: "{swap.name}" }
                        } else {
                            div { class: "comic-edit-swap-thumb empty", if swap.id.is_empty() { Icon { name: "user" } } else { div { class: "comic-edit-spinner now" } } }
                        }
                        select { id: "editSwapCharacter", class: "comic-input", aria_label: "Character to replace the person with",
                            onchange: move |e| swap_pick(edit, library.peek().clone(), e.value(), None),
                            option { value: "", selected: swap.id.is_empty(), "Choose a character…" }
                            for (id, name, ..) in cast() { option { key: "{id}", value: "{id}", selected: id == swap.id, "{name}" } }
                        }
                    }
                    if let Some((id, _, pictures)) = chosen_person.clone() {
                        if pictures.len() > 1 {
                            // Its reference pictures (outfits, looks) by name, and the display picture.
                            label { class: "comic-edit-swap-row",
                                span { "Picture" }
                                select { id: "editSwapPicture", class: "comic-input", aria_label: "Which of the character's pictures to use",
                                    onchange: move |e| swap_pick(edit, library.peek().clone(), id.clone(), e.value().parse().ok()),
                                    for (slot, what) in pictures { option { key: "{slot}", value: "{slot}", selected: slot == swap.slot, "{what}" } }
                                }
                            }
                        }
                    }
                    div { class: "comic-edit-swap-row", role: "radiogroup", aria_label: "Clothes",
                        span { "Clothes" }
                        button { r#type: "button", role: "radio", class: "control-btn", aria_checked: "{!swap.keep_clothes}", "data-swap-clothes": "theirs",
                            title: "Dress them as in the character's picture",
                            onclick: move |_| edit.swap.write().keep_clothes = false, "The character's" }
                        button { r#type: "button", role: "radio", class: "control-btn", aria_checked: "{swap.keep_clothes}", "data-swap-clothes": "keep",
                            title: "Keep the clothes the person wears on the page; change only who they are",
                            onclick: move |_| edit.swap.write().keep_clothes = true, "Keep what is drawn" }
                    }
                    p { class: "comic-edit-swap-what",
                        "Model: {instruct().name()}. Words in the box above are added (e.g. smiling, holding a sword). Answers above says how many to make." }
                    // What the model is told, to read or rewrite before it goes.
                    details { id: "editSwapPrompt", class: "comic-edit-swap-prompt",
                        summary { if swap.custom.is_some() { "Prompt sent (changed)" } else { "Prompt sent" } }
                        textarea { id: "editSwapPromptText", class: "comic-input", rows: "8",
                            aria_label: "Prompt sent for Replace with character",
                            value: swap.custom.clone().unwrap_or_else(|| swap_instruction(if swap.name.is_empty() { "the character" } else { &swap.name }, swap.keep_clothes, prompt().trim())),
                            oninput: move |e| edit.swap.write().custom = Some(e.value()) }
                        if swap.custom.is_some() {
                            button { r#type: "button", class: "control-btn", title: "Forget your changes and send the prompt made from the choices above",
                                onclick: move |_| edit.swap.write().custom = None, "Use the made prompt" }
                        }
                    }
                    div { class: "comic-edit-fix-run",
                        button { id: "editSwapBtn", r#type: "button", class: "control-btn primary",
                            disabled: busy || !selected || swap.reference.is_none(),
                            title: if !selected { "Select the person to replace first" } else if swap.reference.is_none() { "Choose a character" } else { "Draw the selected person again as this character" },
                            onclick: move |_| run_character(ui, edit),
                            Icon { name: "user-check" } span { if swap.name.is_empty() { "Replace" } else { "Replace with {swap.name}" } } }
                    }
                }
            }
            details { class: "comic-edit-regions", open: !regions.is_empty(),
                summary { title: "Several areas, each with its own words, fixed one after the other", "Regions"
                    if !regions.is_empty() { span { class: "comic-edit-regions-count", " ({regions.len()})" } } }
                for (i, sel) in regions.iter().cloned().enumerate() {
                    div { key: "{sel.id}", class: "comic-edit-region",
                        button { r#type: "button", class: "control-btn", title: "{sel.name}: select this area again", aria_label: "Select {sel.name} again",
                            onclick: { let id = sel.id.clone(); move |_| { let id = id.clone(); reselect(edit, id, Some("replace")); } },
                            "{i + 1}" }
                        input { class: "comic-input", value: "{sel.prompt}", placeholder: "What this area should become",
                            aria_label: "Words for {sel.name}",
                            onchange: { let id = sel.id.clone(); move |e: Event<FormData>| set_region_words(edit, &id, e.value().trim().to_string()) } }
                        button { r#type: "button", class: "control-btn comic-icon-btn", title: "Forget this area", aria_label: "Forget {sel.name}",
                            onclick: { let id = sel.id.clone(); move |_| forget_selection(edit, &id) },
                            Icon { name: "x" } }
                    }
                }
                div { class: "comic-edit-fix-run",
                    button { id: "editRegionAdd", r#type: "button", class: "control-btn", disabled: !selected || busy,
                        title: "Keep the selection as an area, with the words in the box above",
                        onclick: move |_| save_selection(edit, prompt.peek().trim().to_string()), "Add area" }
                    button { id: "editRegionsBtn", r#type: "button", class: "control-btn primary",
                        disabled: busy || !regions.iter().any(|s| !s.prompt.trim().is_empty()),
                        title: "Fix each area with its own words, one after the other, with the model picked above; each answer is kept as a layer",
                        onclick: move |_| run_regions(ui, edit), "Fix each" }
                }
            }
            if let Some((text, failed)) = status {
                p { class: if failed { "comic-edit-status failed" } else { "comic-edit-status" }, role: "status", "{text}" }
            }
        }
    }
}

/// The answers of one press of Fix, waiting at the top of Layers: step
/// through them, keep one, make more, or throw them away. Earlier Tries
/// fold up under it.
#[component]
fn EditTry(edit: EditState) -> Element {
    let ui = use_context::<Ui>();
    let results = (edit.results)();
    let chosen = (edit.chosen)();
    let Some(run) = current_run(&results, chosen) else { return rsx! {} };
    let answers: Vec<FixResult> = results.iter().filter(|r| r.run == run).cloned().collect();
    let Some(first) = answers.first().cloned() else { return rsx! {} };
    let at = chosen.and_then(|n| answers.iter().position(|r| r.number == n));
    let mut runs: Vec<(usize, String, usize)> = Vec::new();
    for r in results.iter().rev().filter(|r| r.run != run) {
        match runs.iter_mut().find(|(id, _, _)| *id == r.run) {
            Some(found) => found.2 += 1,
            None => runs.push((r.run, if r.prompt.is_empty() { r.kind().label().to_string() } else { r.prompt.clone() }, 1)),
        }
    }
    let busy = (edit.busy)();
    let kind = first.kind();
    let label = match swap_name(&first.prompt) {
        Some(name) => format!("as {name}"),
        None if first.prompt.is_empty() => kind.label().to_string(),
        None => first.prompt.clone(),
    };
    let head = if kind == Kind::Fix { "Try" } else { kind.label() };
    rsx! {
        div { class: match kind { Kind::Detail => "comic-edit-try detail", Kind::Remove => "comic-edit-try remove", Kind::Character => "comic-edit-try character", Kind::Extend(_) => "comic-edit-try extend", _ => "comic-edit-try" }, role: "group", aria_label: "Try: {label}",
            div { class: "comic-edit-try-head",
                span { class: "comic-edit-try-chip" }
                b { "{head}" }
                span { class: "comic-edit-layer-name", title: "{label}", "{label}" }
                span { class: "comic-edit-try-count", if let Some(i) = at { "{i + 1}/{answers.len()}" } else { "{answers.len()}" } }
            }
            div { class: "comic-edit-try-dots", role: "group", aria_label: "Answers",
                for (i, answer) in answers.iter().enumerate() {
                    button { key: "{answer.number}", r#type: "button",
                        aria_pressed: "{chosen == Some(answer.number)}", aria_label: "Answer {i + 1}",
                        title: "Answer {i + 1} (seed {answer.seed}); keys 1-8 too",
                        onclick: { let n = answer.number; move |_| choose(edit, if chosen == Some(n) { None } else { Some(n) }) } }
                }
            }
            div { class: "comic-edit-try-run",
                button { id: "editTryKeep", r#type: "button", class: "control-btn primary", disabled: at.is_none(),
                    title: "Make the answer on the page a layer (Enter)",
                    onclick: move |_| if let Some(r) = chosen.and_then(|n| edit.results.peek().iter().find(|r| r.number == n).cloned()) { keep(edit, r); },
                    if let Some(i) = at { "Keep {i + 1}" } else { "Keep" } }
                button { id: "editTryAgain", r#type: "button", class: "control-btn", disabled: busy || (edit.selection)().pixels == 0,
                    title: "More answers to the same prompt, on the selection as it is now. The Model list switches to the model this Try was made with.",
                    onclick: {
                        let (prompt, file, workflow) = (first.prompt.clone(), first.file.clone(), first.workflow.clone());
                        let made_by = first.model;
                        move |_| {
                            let mut edit = edit;
                            // Again switches the Model list to the Try's model, and leaves it there.
                            if let Err(why) = pick_model(edit, kind, made_by, file.clone(), workflow.clone()) {
                                return edit.status.set(Some((why, true)));
                            }
                            edit.prompt.set(prompt.clone());
                            match kind {
                                Kind::Live(place) => run_live(ui, edit, place),
                                Kind::Extend(x) => { edit.extend.set(x); start_fix(ui, edit, kind) }
                                _ => start_fix(ui, edit, kind),
                            }
                        }
                    },
                    "Again" }
                button { id: "editTryDrop", r#type: "button", class: "control-btn comic-icon-btn", title: "Throw these answers away", aria_label: "Throw this Try away",
                    onclick: move |_| drop_run(edit, run), Icon { name: "x" } }
            }
            if !runs.is_empty() {
                details { class: "comic-edit-try-older",
                    summary { if runs.len() == 1 { "1 earlier try" } else { "{runs.len()} earlier tries" } }
                    for (id, prompt, count) in runs {
                        button { key: "{id}", r#type: "button", title: "Look at this Try again",
                            onclick: move |_| {
                                let first = edit.results.peek().iter().find(|r| r.run == id).map(|r| r.number);
                                choose(edit, first);
                            },
                            span { class: "comic-edit-layer-name", "{prompt}" }
                            span { class: "comic-edit-try-count", "{count}" }
                        }
                    }
                }
            }
        }
    }
}

/// The Try's answers on the page, by the selection they were made for. The
/// chosen one is drawn in place; a line across the selection wipes between the
/// page and the answer.
#[component]
fn EditReel(edit: EditState) -> Element {
    let results = (edit.results)();
    let chosen = (edit.chosen)();
    // A Try being made is shown, unless an answer of another is looked at.
    let pending = (edit.pending)().filter(|(run, ..)| chosen.is_none_or(|n| results.iter().any(|r| r.number == n && r.run == *run)));
    let Some(run) = pending.map(|(run, ..)| run).or_else(|| current_run(&results, chosen)) else { return rsx! {} };
    let answers: Vec<FixResult> = results.into_iter().filter(|r| r.run == run).collect();
    let waiting = pending.map_or(0, |(_, asked, _)| asked.saturating_sub(answers.len()));
    let Some([x, y, w, h]) = answers.first().map(|a| a.place).or(pending.map(|(.., place)| place)) else { return rsx! {} };
    // Under the selection if there is room, else over it, else inside the
    // page's foot (a selection the page's height left it off the screen).
    // It can be dragged by its grip, and is kept inside the view.
    let below = y + h < 0.82;
    let top = if below { (y + h) * 100.0 } else if y > 0.1 { y * 100.0 } else { 100.0 };
    let left = ((x + w / 2.0) * 100.0).clamp(12.0, 88.0);
    rsx! {
        if waiting > 0 {
            div { class: "comic-edit-working", aria_hidden: "true",
                style: "left: {x * 100.0}%; top: {y * 100.0}%; width: {w * 100.0}%; height: {h * 100.0}%;" }
        }
        div { class: "comic-edit-reel-move",
        div { class: if below { "comic-edit-reel below" } else { "comic-edit-reel above" },
            style: "left: {left}%; top: {top}%;", role: "group", aria_label: "Answers on the page",
            span { class: "comic-edit-reel-grip", title: "Drag to move the answers; double-click to put them back",
                Icon { name: "move" } }
            button { r#type: "button", class: "comic-edit-reel-step", "data-try-step": "-1", title: "Previous answer (mouse wheel)", aria_label: "Previous answer",
                onclick: move |_| step(edit, -1), Icon { name: "chevron-left" } }
            for (i, answer) in answers.iter().enumerate() {
                button { key: "{answer.number}", r#type: "button", "data-try-pick": "{i + 1}",
                    aria_pressed: "{chosen == Some(answer.number)}", aria_label: "Answer {i + 1}",
                    title: "Answer {i + 1}: click to see it on the page, again to go back",
                    onclick: { let n = answer.number; move |_| choose(edit, if chosen == Some(n) { None } else { Some(n) }) },
                    img { src: "{answer.thumb}", alt: "" }
                    span { "{i + 1}" }
                }
            }
            for i in answers.len()..answers.len() + waiting {
                div { key: "wait-{i}", class: "comic-edit-reel-wait", role: "status",
                    title: if i == answers.len() { "Answer {i + 1}: being made now" } else { "Answer {i + 1}: waiting its turn" },
                    aria_label: "Answer {i + 1} is being made",
                    span { "{i + 1}" }
                    if let Some((step, of)) = (i == answers.len()).then(|| (edit.steps)()).flatten() {
                        span { class: "comic-edit-reel-steps", "{step}/{of}" }
                    }
                    div { class: if i == answers.len() { "comic-edit-spinner now" } else { "comic-edit-spinner" } }
                }
            }
            button { r#type: "button", class: "comic-edit-reel-step", "data-try-step": "1", title: "Next answer (mouse wheel)", aria_label: "Next answer",
                onclick: move |_| step(edit, 1), Icon { name: "chevron-right" } }
            button { id: "editTryBack", r#type: "button", hidden: true, onclick: move |_| choose(edit, None) }
        }
        }
    }
}

fn lock_icon(locked: bool) -> &'static str {
    if locked { "lock" } else { "unlock" }
}

fn eye(visible: bool) -> &'static str {
    if visible { "eye" } else { "eye-off" }
}

/// Use this one: the page as seen becomes the page's preferred take, the
/// one Lettering, the Pages list and the book use. With visible layers it
/// is first saved as a new take (Make take); without, the open take is it.
fn use_this_one(ui: Ui, mut edit: EditState) {
    let Some(target) = edit.target.peek().clone() else { return };
    if *edit.busy.peek() {
        return;
    }
    if edit.layers.peek().iter().any(|l| l.visible && l.opacity > 0.0) {
        return make_take_then(ui, edit, true);
    }
    let mut ui = ui;
    ui.gen.write().prefer_comic_render = Some((target.page, target.render));
    edit.status.set(Some(("This take is now the page's preferred one: Lettering opens on it.".into(), false)));
}

/// Save the page as it is seen, the take with its visible layers, as a
/// new take of the page. Its layers stay with the old take.
fn make_take(ui: Ui, edit: EditState) {
    make_take_then(ui, edit, false)
}

fn make_take_then(ui: Ui, mut edit: EditState, prefer: bool) {
    let Some(target) = edit.target.peek().clone() else { return };
    if *edit.busy.peek() {
        return;
    }
    let names: Vec<String> = edit.layers.peek().iter().filter(|l| l.visible && l.opacity > 0.0).map(|l| l.name.clone()).collect();
    if names.is_empty() {
        return;
    }
    edit.busy.set(true);
    edit.taking.set(true);
    spawn_run(edit, async move {
        // Always answers, also when Edit was left meanwhile, so busy is cleared.
        let mut flatten = document::eval(r#"let p = null; try { p = document.getElementById("comicEditLayer").editFlatten(); } catch (e) {} dioxus.send(p);"#);
        let saved = async {
            let picture = flatten.recv::<Option<String>>().await.ok().flatten().unwrap_or_default();
            let bytes = from_data_url(&picture).ok_or("The page could not be read from the screen. Try again.")?;
            let source = pw_core::comic::renders(&target.data, &target.page).into_iter().find(|r| r.id == target.render)
                .ok_or("The take being edited is gone.")?;
            pw_core::comic::save_render_with_workflow(
                &target.data, &target.page, pw_core::comic::Output::ImageEdit, &names.join("; "), source.seed,
                source.art_pass().cloned(), Some("Edit tab".into()), &bytes,
            ).map_err(|e| format!("Could not save the new take: {e}"))
        }.await;
        edit.taking.set(false);
        edit.cancel.set(false);
        edit.busy.set(false);
        // A Live stroke made while the take was saved is dropped: the new
        // take opens now, and a failure's message should stay readable.
        edit.live_next.set(None);
        match saved {
            Ok(render) => {
                edit.status.set(Some((if prefer {
                    "Saved as a new take and made the page's preferred one: Lettering opens on it. The layers stay with the take they were made on."
                } else {
                    "Saved as a new take, now open. Its layers stay with the take they were made on."
                }.into(), false)));
                let mut ui = ui;
                let mut g = ui.gen.write();
                g.last_comic_render = Some((target.page.clone(), render.id.clone()));
                if prefer {
                    g.prefer_comic_render = Some((target.page.clone(), render.id));
                }
            }
            Err(why) => edit.status.set(Some((why, true))),
        }
    });
}

/// What kind of layer it is, for its colour chip: a kept Fix, a kept Detail,
/// paint, marks, or something else (a copy keeps its original's name and kind).
fn layer_kind(layer: &EditLayer) -> (&'static str, &'static str) {
    let made = |kind: Kind| match kind {
        Kind::Detail => ("detail", "Detail"),
        Kind::Remove => ("remove", "Remove"),
        Kind::Character => ("character", "Character"),
        Kind::Extend(_) => ("extend", "Extend"),
        // Live is drawn like a Fix: its chip has the Fix colour.
        kind => ("fix", kind.label()),
    };
    let named = [Kind::Detail, Kind::Remove, Kind::Character, Kind::Extend(Extend::default()), Kind::Live([0.0; 4]), Kind::Fix].into_iter()
        .find(|k| layer.name.starts_with(k.label()));
    match (&layer.recipe, named) {
        (Some(r), _) => made(Kind::of(r.detail, r.remove, r.character, r.live, r.extend)),
        (None, Some(kind)) => made(kind),
        _ if layer.name.starts_with("Paint") => ("paint", "Paint"),
        _ if layer.name.to_lowercase().contains("mark") => ("marks", "Marks"),
        _ => ("other", "Layer"),
    }
}

/// The layers over the take, top first, as in a paint program. Each is one
/// row; the chosen one opens to show its strength, blend and buttons.
#[component]
pub fn EditLayers(edit: EditState) -> Element {
    let ui = use_context::<Ui>();
    let layers = (edit.layers)();
    let count = layers.len();
    let can_take = !(edit.busy)() && layers.iter().any(|l| l.visible && l.opacity > 0.0);
    let active = (edit.active)();
    let on_mask = active.as_ref().is_some_and(|(_, mask)| *mask);
    let (mut drag, mut renaming) = (edit.drag, edit.renaming);
    let renaming_now = renaming();
    rsx! {
        div { class: "comic-edit-layers", aria_label: "Layers",
            // The two actions are buttons in the heading, always in sight
            // and never squeezed by a long list.
            div { class: "comic-edit-layers-head",
                span { class: "comic-edit-group", "Layers" }
                button { id: "editNewPaintBtn", r#type: "button", class: "control-btn", title: "A new empty layer on top, to paint on",
                    onclick: move |_| new_paint_layer(edit), Icon { name: "plus" } span { "Paint layer" } }
                button { id: "editMakeTakeBtn", r#type: "button", class: "control-btn", disabled: !can_take,
                    title: "Save the page as you see it as a new take",
                    onclick: move |_| make_take(ui, edit), "Make take" }
            }
            EditTry { edit }
            if count == 0 {
                p { class: "comic-hint", "Results you keep come here." }
            }
            for (index, layer) in layers.into_iter().enumerate().rev() {
                {
                let chosen = active.as_ref().is_some_and(|(id, _)| *id == layer.id);
                let (kind, kind_name) = layer_kind(&layer);
                rsx! {
                div { key: "{layer.id}",
                    class: format!("comic-edit-layer {kind}{}", if chosen { " active" } else { "" }),
                    title: "Click to paint on this layer. Drag to move it.",
                    draggable: renaming_now.as_deref() != Some(layer.id.as_str()),
                    ondragstart: move |_| drag.set(Some(index)),
                    ondragend: move |_| drag.set(None),
                    ondragover: move |e| e.prevent_default(),
                    ondrop: move |e| {
                        e.prevent_default();
                        if let Some(from) = drag.take().filter(|from| *from != index) {
                            change_layers(edit, |l| { let moved = l.remove(from); l.insert(index, moved); });
                        }
                    },
                    onclick: { let id = layer.id.clone(); move |_| set_active(edit, Some((id.clone(), false))) },
                    button { r#type: "button", class: "comic-edit-eye", aria_pressed: "{layer.visible}",
                        title: "Show or hide this layer",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); change_layers(edit, |l| l[index].visible = !l[index].visible) },
                        Icon { name: eye(layer.visible) } }
                    span { class: "comic-edit-kind", title: "{kind_name}" }
                    if renaming_now.as_deref() == Some(layer.id.as_str()) {
                        input { class: "comic-input comic-edit-rename", r#type: "text", value: "{layer.name}", aria_label: "Layer name",
                            onmounted: move |e| { let el = e.data(); spawn(async move { let _ = el.set_focus(true).await; }); },
                            onclick: move |e: MouseEvent| e.stop_propagation(),
                            onkeydown: move |e| if e.key() == Key::Escape { renaming.set(None) },
                            onchange: move |e| {
                                let name = e.value().trim().to_string();
                                if !name.is_empty() { change_layers(edit, |l| l[index].name = name); }
                                renaming.set(None);
                            } }
                    } else {
                        span { class: "comic-edit-layer-name", title: "{layer.name} (double-click to rename)",
                            ondoubleclick: { let id = layer.id.clone(); move |e: MouseEvent| { e.stop_propagation(); renaming.set(Some(id.clone())) } },
                            "{layer.name}" }
                    }
                    button { r#type: "button", class: "comic-edit-eye", aria_pressed: "{layer.locked}",
                        title: if layer.locked { "Locked: no painting, masking or merging into it. Click to unlock." } else { "Lock this layer" },
                        aria_label: if layer.locked { "Unlock layer" } else { "Lock layer" },
                        onclick: move |e: MouseEvent| { e.stop_propagation(); change_layers(edit, |l| l[index].locked = !l[index].locked) },
                        Icon { name: lock_icon(layer.locked) } }
                    if layer.mask || layer.opacity < 1.0 || !layer.blend.is_empty() {
                        span { class: "comic-edit-layer-marks",
                            if layer.mask { span { class: "comic-edit-mask-mark", title: "Has a mask" } }
                            if layer.opacity < 1.0 { span { title: "Strength", "{(layer.opacity * 100.0).round()}%" } }
                            if !layer.blend.is_empty() { span { title: "Blend", "{layer.blend}" } }
                        }
                    }
                    if chosen {
                    div { class: "comic-edit-layer-more",
                    input { r#type: "range", min: "0", max: "100", value: "{(layer.opacity * 100.0).round()}",
                        title: "Opacity", aria_label: "Opacity of {layer.name}",
                        onclick: move |e: MouseEvent| e.stop_propagation(),
                        oninput: { let id = layer.id.clone(); move |e: FormEvent| if let Ok(v) = e.value().parse::<f32>() {
                            let eval = document::eval(r#"const [id, v] = await dioxus.recv(); document.getElementById("comicEditLayer")?.editOpacity(id, v);"#);
                            let _ = eval.send((id.clone(), (v / 100.0).clamp(0.0, 1.0)));
                        } },
                        onchange: move |e| if let Ok(v) = e.value().parse::<f32>() { change_layers(edit, |l| l[index].opacity = (v / 100.0).clamp(0.0, 1.0)) } }
                    select { class: "comic-input comic-edit-blend", title: "How this layer mixes with what is under it", aria_label: "Blend of {layer.name}",
                        onclick: move |e: MouseEvent| e.stop_propagation(),
                        onchange: move |e| { let v = e.value(); change_layers(edit, |l| l[index].blend = v) },
                        for (value, name) in BLENDS {
                            option { key: "{value}", value: value, selected: layer.blend == value, "{name}" }
                        }
                    }
                    div { class: "comic-edit-layer-tools",
                        button { r#type: "button", class: "comic-edit-mask-btn", disabled: layer.locked,
                            aria_pressed: "{active.as_ref().is_some_and(|(id, mask)| *id == layer.id && *mask)}",
                            title: if layer.mask { "Paint on this layer's mask: Paint hides, Eraser shows" } else { "Add a mask, to hide parts of this layer without rubbing them out" },
                            onclick: {
                                let (id, has) = (layer.id.clone(), layer.mask);
                                move |e: MouseEvent| {
                                    e.stop_propagation();
                                    if !has { change_layers(edit, |l| l[index].mask = true); }
                                    set_active(edit, Some((id.clone(), true)));
                                }
                            },
                            if layer.mask { "Mask" } else { "+ Mask" } }
                        if layer.recipe.is_some() {
                            button { r#type: "button", title: "Redo: make this again with its prompt and selection, on the page as it is now (this layer is hidden first)",
                                aria_label: "Redo on what is visible now", disabled: (edit.busy)(),
                                onclick: move |e: MouseEvent| { e.stop_propagation(); redo_layer(ui, edit, index) },
                                Icon { name: "refresh-cw" } }
                        }
                        button { r#type: "button", title: "Duplicate this layer", aria_label: "Duplicate layer",
                            onclick: move |e: MouseEvent| { e.stop_propagation(); duplicate_layer(edit, index) }, Icon { name: "copy" } }
                        button { r#type: "button", title: "Merge into the layer under it", aria_label: "Merge down", disabled: index == 0,
                            onclick: move |e: MouseEvent| { e.stop_propagation(); merge_down(edit, index) }, Icon { name: "layers" } }
                        button { r#type: "button", title: "Move up", aria_label: "Move up", disabled: index + 1 == count,
                            onclick: move |e: MouseEvent| { e.stop_propagation(); change_layers(edit, |l| l.swap(index, index + 1)) }, Icon { name: "chevron-up" } }
                        button { r#type: "button", title: "Move down", aria_label: "Move down", disabled: index == 0,
                            onclick: move |e: MouseEvent| { e.stop_propagation(); change_layers(edit, |l| l.swap(index, index - 1)) }, Icon { name: "chevron-down" } }
                        button { r#type: "button", title: "Delete this layer", aria_label: "Delete layer", disabled: layer.locked,
                            onclick: {
                                let (id, name) = (layer.id.clone(), layer.name.clone());
                                move |e: MouseEvent| {
                                    e.stop_propagation();
                                    let mut ui = ui;
                                    let id = id.clone();
                                    ui.modal.set(Modal::Confirm {
                                        title: "Delete layer".into(),
                                        message: format!("Delete the layer \"{name}\"? Its picture, its mask and how it was made are deleted for good; this cannot be undone."),
                                        confirm: "Delete layer".into(),
                                        action: Pending::DeleteComicPage(EventHandler::new(move |_| delete_layer(edit, &id))),
                                    });
                                }
                            },
                            Icon { name: "trash-2" } }
                    }
                    }
                    }
                }
                }
                }
            }
            div { class: "comic-edit-layer base", span { class: "comic-edit-base-icon", Icon { name: "image" } } span { class: "comic-edit-kind" } span { class: "comic-edit-layer-name", "Take" } }
            if on_mask {
                div { class: "comic-edit-mask-tools",
                    button { r#type: "button", class: "control-btn", "data-edit-cmd": "hide_sel", title: "Hide the selected part of this layer", "Hide selected" }
                    button { r#type: "button", class: "control-btn", "data-edit-cmd": "show_sel", title: "Show the selected part of this layer again", "Show selected" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_damaged_list_is_not_written_over() {
        let folder = std::env::temp_dir().join(format!("pw-edit-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join("selections.json");
        let one = vec![super::SavedSelection { id: "sel-0001".into(), name: "Selection 1".into(), prompt: String::new() }];
        super::write_list(&path, &one, "kept selections").unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("sel-0001"));
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::write(&path, "[{\"id\": \"sel-0001\", \"na").unwrap();
        assert!(super::write_list::<super::SavedSelection>(&path, &[], "kept selections").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[{\"id\": \"sel-0001\", \"na");
        assert!(super::read_list::<super::SavedSelection>(&path).err().unwrap().contains("selections.json"));
        // Cut off inside "é": not text at all, but still a damaged list, not a missing one.
        std::fs::write(&path, b"[{\"id\": \"sel-0001\", \"name\": \"Caf\xC3").unwrap();
        assert!(super::write_list::<super::SavedSelection>(&path, &[], "kept selections").is_err());
        // An empty file held nothing: it may be written over.
        std::fs::write(&path, b"").unwrap();
        assert!(super::read_list::<super::SavedSelection>(&path).unwrap().is_empty());
        super::write_list(&path, &one, "kept selections").unwrap();
        assert_eq!(super::read_list::<super::SavedSelection>(&path).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_old_recipe_keeps_its_workflow_apart_from_the_file() {
        let mut r: super::Recipe = serde_json::from_str(r#"{"prompt": "a duck", "model": "mine", "strength": 100.0, "file": "18c0ffee"}"#).unwrap();
        super::workflow_apart(r.model, &mut r.file, &mut r.workflow);
        assert_eq!((r.file, r.workflow.as_deref()), (None, Some("18c0ffee")));
        let mut k: super::Recipe = serde_json::from_str(r#"{"prompt": "a duck", "model": "krea", "strength": 100.0, "file": "krea2.safetensors"}"#).unwrap();
        super::workflow_apart(k.model, &mut k.file, &mut k.workflow);
        assert_eq!((k.file.as_deref(), k.workflow), (Some("krea2.safetensors"), None));
    }

    #[test]
    fn an_older_save_of_the_tries_does_not_undo_a_newer_one() {
        let data = std::env::temp_dir().join(format!("pw-edit-tries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let target = super::Target { data: data.clone(), page: "p".into(), render: "r".into() };
        let answer = |number: usize| super::FixResult {
            number, run: 1, place: [0.0; 4], prompt: "a duck".into(), seed: 1, src: super::data_url(b"x"), sel: super::data_url(b"s"),
            model: super::Model::Krea, strength: 100.0, guide: super::Guide::Off, guide_strength: 100.0, reference: None,
            detail: false, remove: false, character: false, live: false, extend: None, file: None, workflow: None, thumb: super::data_url(b"t"),
        };
        super::write_tries(&target, &[answer(1), answer(2)], 20).unwrap();
        // Asked for earlier, finished later: it must not drop answer 2.
        super::write_tries(&target, &[answer(1)], 10).unwrap();
        let tries = target.folder().join("tries");
        assert!(tries.join("2.png").is_file());
        assert_eq!(super::read_tries(&target).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn detail_prefers_a_4x_upscaler() {
        let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(super::pick_upscaler(&names(&["4x_NMKD-Superscale-SP_178000_G.pth", "OmniSR_X2_DIV2K.safetensors", "OmniSR_X4_DIV2K.safetensors"])).as_deref(), Some("OmniSR_X4_DIV2K.safetensors"));
        assert_eq!(super::pick_upscaler(&names(&["4x_NMKD-Superscale-SP_178000_G.pth", "OmniSR_X2_DIV2K.safetensors"])).as_deref(), Some("4x_NMKD-Superscale-SP_178000_G.pth"));
        assert_eq!(super::pick_upscaler(&names(&["OmniSR_X2.safetensors", "OmniSR_X4_DIV2K.safetensors"])).as_deref(), Some("OmniSR_X4_DIV2K.safetensors"));
        assert_eq!(super::pick_upscaler(&names(&["RealESRGAN_2x.pth"])).as_deref(), Some("RealESRGAN_2x.pth"));
        assert_eq!(super::pick_upscaler(&[]), None);
    }
}
