//! Generating through ComfyUI's HTTP API: the workflow (API format, the
//! node map ComfyUI itself queues), where the board's prompt goes in it,
//! and what a finished run produced. No network here; the app does that.

use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Where ComfyUI listens unless the user says otherwise.
pub const DEFAULT_ADDRESS: &str = "http://127.0.0.1:8188";

/// Input names that hold prompt text on the usual text nodes.
const TEXT_INPUTS: [&str; 11] = [
    "text",
    "value",
    "string",
    "prompt",
    "wildcard_text",
    "text_g",
    "text_l",
    "clip_l",
    "clip_g",
    "t5xxl",
    "positive",
];

/// The text boxes of one encoder node, one per text encoder it feeds
/// (CLIPTextEncodeSDXL, CLIPTextEncodeFlux, CLIPTextEncodeSD3): the prompt
/// goes into each of them, or the others keep the workflow's old text.
const ENCODER_INPUTS: [&str; 5] = ["text_g", "text_l", "clip_l", "clip_g", "t5xxl"];

/// Seeds sent stay below this: some nodes take no more than 32 bits, and
/// ComfyUI drops every output that depends on a node it finds out of range.
const SEED_LIMIT: u64 = 1 << 32;

/// The class of PromptWaffle's own ComfyUI node (comfyui-node/promptwaffle).
pub const PROMPT_NODE: &str = "PromptWafflePrompt";

/// What that node's pack is sent (`POST /promptwaffle/prompt`) when the
/// board changes: the prompt and its parts with their card colours, from
/// `Boards::compiled`.
pub fn feed(parts: &[(String, String, bool)]) -> Value {
    json!({
        "text": crate::board::compiled_text(parts),
        "sections": parts
            .iter()
            .map(|(text, color, joined)| json!({"text": text, "color": color, "joined": joined}))
            .collect::<Vec<_>>(),
    })
}

/// A text input of a workflow node the prompt can be written to.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub node: String,
    pub input: String,
    /// "Positive prompt (CLIPTextEncode, node 6)".
    pub label: String,
}

/// The Generate panel's saved choices (comfyui/generate.json).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub address: String,
    /// The chosen target as (node, input); None follows `default_target`.
    pub target: Option<(String, String)>,
    /// Display name supplied by the editor that exported the current graph.
    pub workflow_name: Option<String>,
    pub board_size: Option<CanvasSize>,
    /// The seed the next run is sent with.
    pub seed: u64,
    /// What happens to `seed` once a run is sent.
    pub seed_mode: SeedMode,
}

/// What the seed does after each run, as ComfyUI's "control after generate".
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SeedMode {
    #[default]
    Random,
    Hold,
    Forward,
    Back,
}

/// Saved by name ("Random", "Hold"…); an unknown name reads as Hold.
impl Serialize for SeedMode {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for SeedMode {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(SeedMode::from_name(&String::deserialize(from)?).unwrap_or(SeedMode::Hold))
    }
}

fn fixed_seed() -> SeedMode {
    SeedMode::Hold
}

impl SeedMode {
    pub const ALL: [SeedMode; 4] = [SeedMode::Random, SeedMode::Hold, SeedMode::Forward, SeedMode::Back];

    /// The name saved in generate.json and shown in the panel.
    pub fn name(self) -> &'static str {
        match self {
            SeedMode::Random => "Random",
            SeedMode::Hold => "Hold",
            SeedMode::Forward => "Forward",
            SeedMode::Back => "Back",
        }
    }

    /// The word shown for it in the Generate panel.
    pub fn label(self) -> &'static str {
        match self {
            SeedMode::Random => "Random",
            SeedMode::Hold => "Fixed",
            SeedMode::Forward => "Incremental",
            SeedMode::Back => "Decremental",
        }
    }

    pub fn from_name(name: &str) -> Option<SeedMode> {
        SeedMode::ALL.into_iter().find(|m| m.name() == name)
    }

    /// The seed after a run that used `seed`; `random` is used by Random.
    /// Forward and Back wrap inside the range ComfyUI is sent.
    pub fn next(self, seed: u64, random: u64) -> u64 {
        let seed = seed % SEED_LIMIT;
        match self {
            SeedMode::Random => random % SEED_LIMIT,
            SeedMode::Hold => seed,
            SeedMode::Forward => (seed + 1) % SEED_LIMIT,
            SeedMode::Back => (seed + SEED_LIMIT - 1) % SEED_LIMIT,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            address: DEFAULT_ADDRESS.into(),
            target: None,
            workflow_name: None,
            board_size: None,
            seed: 0,
            seed_mode: SeedMode::Random,
        }
    }
}

fn dir(data: &Path) -> PathBuf {
    data.join("comfyui")
}

impl Settings {
    pub fn load(data: &Path) -> Settings {
        let Ok(m) = Store::read_object(&dir(data).join("generate.json")) else {
            return Settings::default();
        };
        let text = |k: &str| m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
        Settings {
            address: text("address").unwrap_or(DEFAULT_ADDRESS).to_string(),
            target: text("targetNode")
                .zip(text("targetInput"))
                .map(|(n, i)| (n.to_string(), i.to_string())),
            workflow_name: text("workflowName").map(str::to_owned),
            board_size: m.get("boardSize").cloned()
                .and_then(|value| serde_json::from_value::<CanvasSize>(value).ok())
                .filter(|size| size.valid()),
            seed: m.get("seed").and_then(Value::as_u64).unwrap_or(0) % SEED_LIMIT,
            // "newSeed": false is the older file's way of saying Hold.
            seed_mode: text("seedMode").and_then(SeedMode::from_name).unwrap_or(
                if m.get("newSeed") == Some(&json!(false)) { SeedMode::Hold } else { SeedMode::Random },
            ),
        }
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir(data))?;
        let (node, input) = self.target.clone().unwrap_or_default();
        Store::write_json(
            &dir(data).join("generate.json"),
            &json!({
                "address": self.address,
                "targetNode": node,
                "targetInput": input,
                "workflowName": self.workflow_name,
                "boardSize": self.board_size,
                "seed": self.seed,
                "seedMode": self.seed_mode.name(),
            }),
        )
    }
}

/// The workflow kept for generating (comfyui/workflow.json), if any.
pub fn load_workflow(data: &Path) -> Option<Map<String, Value>> {
    Store::read_object(&dir(data).join("workflow.json"))
        .ok()
        .filter(is_workflow)
}

pub fn save_workflow(data: &Path, workflow: &Map<String, Value>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir(data))?;
    Store::write_json(
        &dir(data).join("workflow.json"),
        &Value::Object(workflow.clone()),
    )
}

/// A workflow with its prompt input and seed, as the Generate panel's
/// workflow settings edit it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleSetup {
    pub nodes: Map<String, Value>,
    pub target: Option<(String, String)>,
    pub name: Option<String>,
    pub seed: u64,
    /// What the seed does after each run. A setup written before this
    /// existed keeps its seed (Hold).
    #[serde(default = "fixed_seed")]
    pub seed_mode: SeedMode,
}

impl StyleSetup {
    pub fn prompt_target(&self) -> Option<Target> {
        self.target.as_ref().and_then(|(node, input)| {
            targets(&self.nodes).into_iter().find(|t| &t.node == node && &t.input == input)
        }).or_else(|| default_target(&self.nodes))
    }

    /// Standard nodes that supply MODEL, with or without a paired CLIP.
    pub fn lora_sources(&self) -> Vec<String> {
        self.nodes.iter().filter_map(|(id, node)| {
            matches!(node["class_type"].as_str(), Some("CheckpointLoaderSimple" | "CheckpointLoader" | "LoraLoader" | "UNETLoader" | "LoraLoaderModelOnly"))
                .then(|| id.clone())
        }).collect()
    }

    /// Insert on the chosen MODEL/CLIP branch. Leave VAE and other outputs
    /// alone, including the connections going into the loader itself.
    pub fn add_lora(&mut self, source: &str, name: &str) -> bool {
        if name.trim().is_empty() || !self.lora_sources().iter().any(|id| id == source) {
            return false;
        }
        let model_only = matches!(self.nodes[source]["class_type"].as_str(), Some("UNETLoader" | "LoraLoaderModelOnly"));
        let id = (1..).map(|n| n.to_string()).find(|id| !self.nodes.contains_key(id)).unwrap();
        for node in self.nodes.values_mut() {
            let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else { continue };
            for value in inputs.values_mut() {
                if value == &json!([source, 0]) {
                    *value = json!([id, 0]);
                } else if !model_only && value == &json!([source, 1]) {
                    *value = json!([id, 1]);
                }
            }
        }
        let loader = if model_only {
            json!({
                "class_type": "LoraLoaderModelOnly",
                "inputs": {"model": [source, 0], "lora_name": name, "strength_model": 1.0}
            })
        } else {
            json!({
                "class_type": "LoraLoader",
                "inputs": {
                    "model": [source, 0], "clip": [source, 1],
                    "lora_name": name, "strength_model": 1.0, "strength_clip": 1.0
                }
            })
        };
        self.nodes.insert(id, loader);
        true
    }

    /// Two adjacent compatible LoRAs can trade places on an unbranched chain.
    pub fn earlier_lora(&self, id: &str) -> Option<&str> {
        let node = self.nodes.get(id)?;
        let class = node["class_type"].as_str()?;
        let model_only = class == "LoraLoaderModelOnly";
        if !model_only && class != "LoraLoader" {
            return None;
        }
        let model = &node["inputs"]["model"];
        let upstream = model.get(0)?.as_str()?;
        if self.nodes.get(upstream)?["class_type"] != class || model[1] != 0
            || (!model_only && node["inputs"]["clip"] != json!([upstream, 1])) {
            return None;
        }
        let branches = self.nodes.iter().any(|(other, next)| {
            other != id && next["inputs"].as_object().is_some_and(|inputs| inputs.values().any(|v| {
                v == &json!([upstream, 0]) || (!model_only && v == &json!([upstream, 1]))
            }))
        });
        (!branches).then_some(upstream)
    }

    pub fn move_lora_earlier(&mut self, id: &str) {
        let Some(upstream) = self.earlier_lora(id).map(str::to_owned) else { return };
        for key in ["lora_name", "strength_model", "strength_clip"] {
            let first = self.nodes[&upstream]["inputs"].get(key).cloned();
            let second = self.nodes[id]["inputs"].get(key).cloned();
            if let (Some(first), Some(second)) = (first, second) {
                self.nodes.get_mut(&upstream).unwrap()["inputs"][key] = second;
                self.nodes.get_mut(id).unwrap()["inputs"][key] = first;
            }
        }
    }

    /// Bypass a standard LoRA loader whose required inputs are linked.
    pub fn remove_lora(&mut self, id: &str) -> bool {
        let Some(node) = self.nodes.get(id) else { return false };
        let model = node["inputs"]["model"].clone();
        let clip = node["inputs"]["clip"].clone();
        let model_only = node["class_type"] == "LoraLoaderModelOnly";
        if (!model_only && node["class_type"] != "LoraLoader")
            || !is_link(&model, &self.nodes) || (!model_only && !is_link(&clip, &self.nodes)) {
            return false;
        }
        self.nodes.remove(id);
        for node in self.nodes.values_mut() {
            let Some(inputs) = node.get_mut("inputs").and_then(Value::as_object_mut) else { continue };
            for value in inputs.values_mut() {
                if value == &json!([id, 0]) {
                    *value = model.clone();
                } else if !model_only && value == &json!([id, 1]) {
                    *value = clip.clone();
                }
            }
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasSize {
    pub width: u32,
    pub height: u32,
}

impl CanvasSize {
    pub const MIN: u32 = 16;
    pub const MAX: u32 = 16_384;
    pub const ASPECT_PRESETS: [(u32, u32); 7] = [(16, 9), (3, 2), (4, 3), (1, 1), (4, 5), (3, 4), (2, 3)];
    pub const MEGAPIXEL_PRESETS: [u32; 6] = [1, 2, 3, 4, 5, 6];
    // The standard one-megapixel model canvas is 1024 × 1024.
    const PIXELS_PER_PRESET_MEGAPIXEL: f64 = 1024.0 * 1024.0;

    fn valid(self) -> bool {
        [self.width, self.height].into_iter().all(|size| (Self::MIN..=Self::MAX).contains(&size))
    }

    pub fn for_preset((x, y): (u32, u32), megapixels: u32) -> Option<Self> {
        if x == 0 || y == 0 || !Self::MEGAPIXEL_PRESETS.contains(&megapixels) {
            return None;
        }
        let (x, y) = (f64::from(x), f64::from(y));
        let scale = (f64::from(megapixels) * Self::PIXELS_PER_PRESET_MEGAPIXEL / (x * y)).sqrt();
        let snap = |side: f64| ((side * scale / 16.0).round() * 16.0) as u32;
        let size = Self { width: snap(x), height: snap(y) };
        size.valid().then_some(size)
    }

    pub fn preset_aspect(self) -> Option<(u32, u32)> {
        let ratio = f64::from(self.width) / f64::from(self.height);
        Self::ASPECT_PRESETS.into_iter().find(|&(x, y)| {
            let aspect = f64::from(x) / f64::from(y);
            (ratio / aspect - 1.0).abs() <= 0.0175
        })
    }

    pub fn preset_megapixels(self) -> Option<u32> {
        let units = f64::from(self.width) * f64::from(self.height) / Self::PIXELS_PER_PRESET_MEGAPIXEL;
        Self::MEGAPIXEL_PRESETS.into_iter().find(|&mp| (units / f64::from(mp) - 1.0).abs() <= 0.025)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SizeInput<'a> {
    node: &'a str,
    field: &'a str,
}

/// Follow an empty canvas to its editable size, including the common
/// resolution node and linked integers. Require one independent pair.
fn canvas_inputs(workflow: &Map<String, Value>) -> Option<[SizeInput<'_>; 2]> {
    fn source<'a>(workflow: &'a Map<String, Value>, node: &'a str, field: &'static str, output: u64) -> Option<SizeInput<'a>> {
        let value = &workflow[node]["inputs"][field];
        if value.is_u64() {
            return Some(SizeInput { node, field });
        }
        let source = value.get(0)?.as_str()?;
        let slot = value.get(1)?.as_u64()?;
        let graph_node = workflow.get(source)?;
        let inputs = &graph_node["inputs"];
        let field = match graph_node["class_type"].as_str()? {
            "ResolutionMaster" if slot == output && inputs["auto_detect"] != true => field,
            "PrimitiveInt" if slot == 0 => "value",
            _ => return None,
        };
        inputs[field].is_u64().then_some(SizeInput { node: source, field })
    }

    let mut pair = None;
    for (id, node) in workflow {
        let class = node["class_type"].as_str().unwrap_or_default();
        if !(class.starts_with("Empty") && class.ends_with("LatentImage")) {
            continue;
        }
        let inputs = [
            source(workflow, id, "width", 0)?,
            source(workflow, id, "height", 1)?,
        ];
        if inputs[0] == inputs[1] || pair.is_some_and(|previous| previous != inputs) {
            return None;
        }
        pair = Some(inputs);
    }
    pair
}

pub fn canvas_size(workflow: &Map<String, Value>) -> Option<CanvasSize> {
    let [width, height] = canvas_inputs(workflow)?;
    let value = |input: SizeInput<'_>| workflow[input.node]["inputs"][input.field].as_u64()?.try_into().ok();
    let size = CanvasSize { width: value(width)?, height: value(height)? };
    size.valid().then_some(size)
}

pub fn put_canvas_size(workflow: &mut Map<String, Value>, size: CanvasSize) -> Option<()> {
    if !size.valid() {
        return None;
    }
    let [width, height] = canvas_inputs(workflow)?.map(|input| (input.node.to_owned(), input.field.to_owned()));
    workflow[&width.0]["inputs"][&width.1] = json!(size.width);
    workflow[&height.0]["inputs"][&height.1] = json!(size.height);
    Some(())
}

pub fn image_targets(workflow: &Map<String, Value>) -> Vec<Target> {
    ordered(workflow).into_iter().filter_map(|id| {
        let node = &workflow[id];
        image_slot(node).then(|| Target {
            node: id.clone(),
            input: "image".into(),
            label: format!("{} (node {id})", title(node)),
        })
    }).collect()
}

fn image_slot(node: &Value) -> bool {
    node["class_type"] == "LoadImage" && node["inputs"]["image"].is_string()
}

pub fn put_input_image(workflow: &mut Map<String, Value>, id: &str, image: &str) -> bool {
    let Some(node) = workflow.get_mut(id).filter(|node| image_slot(node)) else { return false };
    node["inputs"]["image"] = json!(image);
    true
}

/// API format: a non-empty map of node id to `{class_type, inputs}`. (The
/// editor's own save format has `nodes` and `links` arrays instead.)
pub fn is_workflow(workflow: &Map<String, Value>) -> bool {
    !workflow.is_empty()
        && workflow
            .values()
            .all(|n| n["class_type"].is_string() && n["inputs"].is_object())
}

/// The choices ComfyUI's `/object_info` answer lists for a node's pick-one
/// input: `[[choices…], {…}]`, or `["COMBO", {"options": [choices…]}]` as
/// newer (V3) nodes give it. Empty when the input is not there.
pub fn choices<'a>(object_info: &'a Value, class: &str, input: &str) -> Vec<&'a str> {
    let inputs = &object_info[class]["input"];
    let field = if inputs["required"][input].is_null() { &inputs["optional"][input] } else { &inputs["required"][input] };
    let list = field[0].as_array().or_else(|| field[1]["options"].as_array());
    list.into_iter().flatten().filter_map(Value::as_str).collect()
}

/// The nodes of `workflow` that ComfyUI's `/object_info` answer marks as
/// paid partner nodes (they run on someone else's server and cost money):
/// `api_node` true, or filed under ComfyUI's "api node" category. Each as
/// "title (class)", or the class when the title is the class.
pub fn paid_nodes(object_info: &Value, workflow: &Map<String, Value>) -> Vec<String> {
    let mut found = Vec::new();
    for id in ordered(workflow) {
        let node = &workflow[id];
        let Some(class) = node["class_type"].as_str() else { continue };
        let info = &object_info[class];
        let paid = info["api_node"] == true
            || info["category"].as_str().is_some_and(|c| c.to_lowercase().starts_with("api node"));
        let name = if title(node) == class { class.to_string() } else { format!("{} ({class})", title(node)) };
        if paid && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// The workflow of the newest run in ComfyUI's `/history?max_items=1`
/// answer: what the user last queued from the editor.
pub fn workflow_from_history(history: &Value) -> Option<Map<String, Value>> {
    history
        .as_object()?
        .values()
        .next_back()?
        .get("prompt")?
        .get(2)?
        .as_object()
        .filter(|w| is_workflow(w))
        .cloned()
}

fn title(node: &Value) -> &str {
    node["_meta"]["title"]
        .as_str()
        .filter(|t| !t.is_empty())
        .or(node["class_type"].as_str())
        .unwrap_or("Node")
}

/// Node ids in number order where they are numbers, as the editor shows them.
fn ordered(workflow: &Map<String, Value>) -> Vec<&String> {
    let mut ids: Vec<&String> = workflow.keys().collect();
    ids.sort_by_key(|id| (id.parse::<u64>().unwrap_or(u64::MAX), id.to_string()));
    ids
}

/// Every text input the prompt could go to: a string-valued input with one
/// of the usual prompt names. (An input fed by a link is not text.)
pub fn targets(workflow: &Map<String, Value>) -> Vec<Target> {
    ordered(workflow)
        .into_iter()
        .flat_map(|id| {
            let node = &workflow[id];
            let class = node["class_type"].as_str().unwrap_or_default();
            let inputs = node["inputs"].as_object();
            TEXT_INPUTS
                .iter()
                .filter(move |name| inputs.is_some_and(|i| i.get(**name).is_some_and(Value::is_string)))
                .map(move |name| Target {
                    node: id.clone(),
                    input: name.to_string(),
                    label: if title(node) == class {
                        format!("{class}, node {id}")
                    } else {
                        format!("{} ({class}, node {id})", title(node))
                    },
                })
        })
        .collect()
}

/// The nodes `nodes` are fed from, themselves included, leaving out the
/// model, CLIP and VAE loaders.
fn branch<'a>(workflow: &'a Map<String, Value>, mut nodes: Vec<&'a str>) -> std::collections::HashSet<&'a str> {
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = nodes.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(inputs) = workflow.get(id).and_then(|node| node["inputs"].as_object()) {
            nodes.extend(inputs.iter().filter_map(|(name, input)| {
                if matches!(name.as_str(), "model" | "clip" | "vae") {
                    return None;
                }
                input.get(0).and_then(Value::as_str)
            }));
        }
    }
    seen
}

/// Every node that feeds a `negative` input.
fn negative_nodes(workflow: &Map<String, Value>) -> std::collections::HashSet<&str> {
    branch(workflow, workflow.values()
        .filter_map(|node| node["inputs"].get("negative")?.get(0)?.as_str())
        .collect())
}

/// The target to use when none is chosen: the first text input found
/// walking back from a sampler's `positive` input (the positive prompt,
/// however many nodes it passes through), else the first target that does
/// not feed a negative prompt. None rather than a guess at the negative.
pub fn default_target(workflow: &Map<String, Value>) -> Option<Target> {
    let all = targets(workflow);
    // PromptWaffle's own node is there to take the prompt.
    if let Some(own) = all.iter().find(|t| workflow[&t.node]["class_type"] == PROMPT_NODE) {
        return Some(own.clone());
    }
    let linked = |v: &Value| v.get(0).and_then(Value::as_str).map(String::from);
    let mut queue: Vec<String> = ordered(workflow)
        .into_iter()
        .filter_map(|id| linked(&workflow[id]["inputs"]["positive"]))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    while !queue.is_empty() {
        let id = queue.remove(0);
        if seen.contains(&id) {
            continue;
        }
        if let Some(t) = all.iter().find(|t| t.node == id) {
            return Some(t.clone());
        }
        if let Some(inputs) = workflow.get(&id).and_then(|n| n["inputs"].as_object()) {
            queue.extend(inputs.values().filter_map(linked));
        }
        seen.push(id);
    }
    let negative = negative_nodes(workflow);
    all.into_iter().find(|t| !negative.contains(t.node.as_str()))
}

/// A link to another node's output: `[node id, output index]`.
fn is_link(v: &Value, workflow: &Map<String, Value>) -> bool {
    v.as_array().is_some_and(|a| {
        a.len() == 2 && a[0].as_str().is_some_and(|id| workflow.contains_key(id)) && a[1].is_u64()
    })
}

/// The workflow to queue: `prompt` written to `target`, and with `seed`
/// every number input named `seed` or `noise_seed` set to it (ComfyUI
/// skips a run whose inputs are unchanged, so the same seed makes nothing
/// new). None if the target is not in the workflow.
pub fn prepare(
    workflow: &Map<String, Value>,
    target: &Target,
    prompt: &str,
    seed: Option<u64>,
) -> Option<Map<String, Value>> {
    let mut out = workflow.clone();
    put_prompt(&mut out, target, prompt)?;
    for node in out.values_mut() {
        let Some(inputs) = node["inputs"].as_object_mut() else {
            continue;
        };
        // A list that is a widget's value, not a link, is sent wrapped, as
        // ComfyUI's editor sends it: bare, the server reads it as a broken
        // link. (The history hands it back unwrapped.)
        for v in inputs.values_mut() {
            if v.is_array() && !is_link(v, workflow) {
                *v = json!({ "__value__": v.take() });
            }
        }
        if let Some(seed) = seed {
            for name in ["seed", "noise_seed"] {
                if inputs.get(name).is_some_and(Value::is_number) {
                    inputs.insert(name.into(), json!(seed % SEED_LIMIT));
                }
            }
        }
    }
    Some(out)
}

pub fn put_prompt(workflow: &mut Map<String, Value>, target: &Target, prompt: &str) -> Option<()> {
    let inputs = workflow.get_mut(&target.node)?.get_mut("inputs")?;
    let slot = inputs.get_mut(&target.input).filter(|value| value.is_string())?;
    let old = slot.as_str().unwrap_or_default().to_string();
    *slot = json!(prompt);
    // An encoder with a text box per text encoder gets the prompt in each.
    // SDXL's text_l is the exception when it holds words of its own (a
    // style line, say, not the same text as text_g): those are kept.
    if ENCODER_INPUTS.contains(&target.input.as_str()) {
        for name in ENCODER_INPUTS {
            if let Some(other) = inputs.get_mut(name).filter(|v| v.is_string()) {
                let own_words = target.input == "text_g" && name == "text_l"
                    && other.as_str().is_some_and(|text| !text.trim().is_empty() && text.trim() != old.trim());
                if !own_words {
                    *other = json!(prompt);
                }
            }
        }
    }
    // Impact's wildcard node consumes the populated value.
    if target.input == "wildcard_text" {
        if let Some(populated) = inputs.get_mut("populated_text").filter(|v| v.is_string()) {
            *populated = json!(prompt);
        }
    }
    Some(())
}

/// A picture ComfyUI made, as `/view` wants it named.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub filename: String,
    pub subfolder: String,
    /// "output" (saved) or "temp" (a preview node).
    pub kind: String,
}

/// How a queued run stands in ComfyUI's `/history/<id>` answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    /// Not in the history yet: waiting or running.
    Pending,
    Done(Vec<Image>),
    Failed(String),
}

/// Whether ComfyUI's `/queue` answer still holds run `id`, running or
/// waiting. A run in neither the queue nor the history is lost: ComfyUI was
/// restarted or its queue was cleared.
pub fn in_queue(queue: &Value, id: &str) -> bool {
    ["queue_running", "queue_pending"]
        .into_iter()
        .filter_map(|list| queue[list].as_array())
        .flatten()
        .any(|run| run[1] == id)
}

/// Read `/history/<id>`. A finished run gives its saved pictures; previews
/// only when it saved none (they repeat the saved ones, or show working
/// steps).
pub fn run_state(history: &Value, id: &str) -> Run {
    let Some(entry) = history.get(id) else {
        return Run::Pending;
    };
    let status = &entry["status"];
    if status["status_str"] == "error" {
        let why = status["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|m| m[0] == "execution_error")
            .and_then(|m| m[1]["exception_message"].as_str())
            .unwrap_or("ComfyUI reported an error")
            .trim()
            .to_string();
        return Run::Failed(why);
    }
    if status["completed"] != true {
        return Run::Pending;
    }
    let mut images: Vec<Image> = entry["outputs"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .filter_map(|o| o["images"].as_array())
        .flatten()
        .filter_map(|i| {
            Some(Image {
                filename: i["filename"].as_str()?.to_string(),
                subfolder: i["subfolder"].as_str().unwrap_or_default().to_string(),
                kind: i["type"].as_str().unwrap_or("output").to_string(),
            })
        })
        .collect();
    if images.iter().any(|i| i.kind == "output") {
        images.retain(|i| i.kind == "output");
    }
    Run::Done(images)
}

/// Why ComfyUI refused a workflow, from `POST /prompt`'s error answer.
pub fn refusal(answer: &Value) -> String {
    let mut why = answer["error"]["message"]
        .as_str()
        .unwrap_or("ComfyUI refused the workflow")
        .to_string();
    let first = answer["node_errors"]
        .as_object()
        .and_then(|n| n.values().next())
        .and_then(|n| {
            let e = &n["errors"][0];
            Some((n["class_type"].as_str()?, e["message"].as_str()?, e["details"].as_str().unwrap_or_default()))
        });
    if let Some((class, message, details)) = first {
        why = format!("{why}: {class}: {message} ({details})");
    }
    why
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The preview picture ComfyUI keeps for a LoRA (`name.preview.png`,
/// `name.webp`… beside the file): `folder` is its models-folder index from
/// `/experiment/models/loras`, `name` the file as LoraLoader lists it.
pub fn lora_preview_url(address: &str, folder: usize, name: &str) -> String {
    let path: Vec<String> = name.split(['\\', '/']).map(encode).collect();
    format!("{}/experiment/models/preview/loras/{folder}/{}", base(address), path.join("/"))
}

/// The address with no trailing slash and a scheme ("127.0.0.1:8188" works).
pub fn base(address: &str) -> String {
    let a = address.trim().trim_end_matches('/');
    if a.contains("://") {
        a.to_string()
    } else {
        format!("http://{a}")
    }
}

pub fn view_url(address: &str, image: &Image) -> String {
    format!(
        "{}/view?filename={}&subfolder={}&type={}",
        base(address),
        encode(&image.filename),
        encode(&image.subfolder),
        encode(&image.kind)
    )
}
