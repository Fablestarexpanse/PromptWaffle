use dioxus::prelude::*;
use pw_core::comfy::{self, StyleSetup};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex};

use crate::ui::Ui;

const FIELDS: &[(&str, &str)] = &[
    ("ckpt_name", "Checkpoint"), ("unet_name", "Diffusion model"), ("vae_name", "VAE"),
    ("clip_name", "Text encoder"), ("lora_name", "LoRA"),
    ("strength_model", "Model strength"), ("strength_clip", "CLIP strength"),
    ("steps", "Steps"), ("cfg", "CFG"), ("guidance", "Guidance"),
    ("denoise", "Denoise"), ("sampler_name", "Sampler"), ("scheduler", "Scheduler"),
];

type Choices = BTreeMap<(String, String), Vec<String>>;

fn choices_at(address: &str, classes: BTreeSet<String>) -> Result<Choices, String> {
    let mut choices = Choices::new();
    for class in classes {
        let info = crate::generate::get_json(address, &format!("/object_info/{class}"))?;
        for (field, _) in FIELDS {
            let required = &info[&class]["input"]["required"][field];
            let spec = if required.is_null() { &info[&class]["input"]["optional"][field] } else { required };
            if let Some(options) = spec[0].as_array().or_else(|| spec[1]["options"].as_array()) {
                choices.insert((class.clone(), (*field).into()), options.iter().filter_map(Value::as_str).map(str::to_owned).collect());
            }
        }
    }
    Ok(choices)
}

#[component]
pub(crate) fn WorkflowEditor(value: StyleSetup, busy: bool, on_change: EventHandler<StyleSetup>,
    /// The prompt input, seed and size are set elsewhere (the Generate panel
    /// has its own), so they are not shown here.
    #[props(default)] basics_elsewhere: bool) -> Element {
    let ui = use_context::<Ui>();
    let mut source = use_signal(String::new);
    let mut catalog = use_signal(Choices::new);
    // LoRA preview pictures by file: the picker fills it, the added LoRAs show it.
    let lora_pictures = use_signal(HashMap::<String, String>::new);
    let mut status = use_signal(String::new);
    let mut loading = use_signal(|| false);
    let workflow = use_signal(|| value.clone());
    use_effect(use_reactive!(|value| {
        let mut workflow = workflow;
        workflow.set(value);
    }));
    let edit = move |change: &dyn Fn(&mut StyleSetup)| {
        let mut updated = workflow.peek().clone();
        change(&mut updated);
        on_change.call(updated);
    };
    let targets = comfy::targets(&value.nodes);
    let target = value.prompt_target();
    let size = comfy::canvas_size(&value.nodes);
    let branches = value.lora_sources();
    let chosen_branch = branches.iter().find(|id| **id == source()).or_else(|| branches.first()).cloned();
    let refresh = move |_| {
        if loading() { return; }
        loading.set(true);
        status.set("Reading options from ComfyUI…".into());
        let address = ui.gen.peek().settings.address.clone();
        let mut classes: BTreeSet<String> = workflow.peek().nodes.values().filter_map(|node| {
            FIELDS.iter().any(|(field, _)| node["inputs"].get(field).is_some()).then(|| {
                node["class_type"].as_str().filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).map(str::to_owned)
            }).flatten()
        }).collect();
        classes.extend(["LoraLoader".into(), "LoraLoaderModelOnly".into()]);
        spawn(async move {
            match tokio::task::spawn_blocking(move || choices_at(&address, classes)).await {
                Ok(Ok(options)) => { catalog.set(options); status.set("ComfyUI options loaded.".into()); }
                Ok(Err(error)) => status.set(error),
                Err(error) => status.set(error.to_string()),
            }
            loading.set(false);
        });
    };
    rsx! {
        // Folded in the Generate panel, so its pictures are not pushed far
        // below the settings.
        details { class: "style-workflow", open: !basics_elsewhere,
            summary { "Workflow settings" }
            p { class: "comic-hint", {value.name.as_deref().unwrap_or("Copied workflow")} }
            if !basics_elsewhere { fieldset { disabled: busy, class: "style-workflow-fields",
                label { class: "generate-field", span { "Prompt input" }
                    select {
                        id: "stylePromptTarget",
                        onchange: move |e| {
                            if let Some((node, input)) = e.value().split_once('|') {
                                edit(&|setup| setup.target = Some((node.into(), input.into())));
                            }
                        },
                        for item in targets {
                            option { value: "{item.node}|{item.input}", selected: target.as_ref() == Some(&item), "{item.label}" }
                        }
                    }
                }
                label { class: "generate-field", span { "Test seed" }
                    input { id: "styleSeed", r#type: "number", min: "0", max: "4294967295", value: "{value.seed}",
                        onchange: move |e| if let Ok(seed) = e.value().parse::<u32>() { edit(&|s| s.seed = u64::from(seed)); }
                    }
                }
                label { class: "generate-field", span { "After each test" }
                    select { id: "styleSeedMode",
                        onchange: move |e| if let Some(mode) = comfy::SeedMode::from_name(&e.value()) { edit(&|s| s.seed_mode = mode); },
                        for mode in comfy::SeedMode::ALL {
                            option { value: mode.name(), selected: value.seed_mode == mode, "{mode.label()}" }
                        }
                    }
                }
                if let Some(size) = size {
                    for (width, label, current) in [(true, "Test width", size.width), (false, "Test height", size.height)] {
                        label { class: "generate-field", span { "{label}" }
                            input { id: if width { "styleWidth" } else { "styleHeight" }, r#type: "number", min: "16", max: "16384", value: "{current}",
                                onchange: move |e| if let Ok(pixels) = e.value().parse::<u32>() {
                                    if (16..=16384).contains(&pixels) {
                                        let size = if width { comfy::CanvasSize { width: pixels, ..size } } else { comfy::CanvasSize { height: pixels, ..size } };
                                        edit(&|s| { comfy::put_canvas_size(&mut s.nodes, size); });
                                    }
                                }
                            }
                        }
                    }
                }
            }
            }
            button { class: "control-btn", disabled: loading(), onclick: refresh, "Load options from ComfyUI" }
            if !status.read().is_empty() {
                p { class: "comic-hint", role: "status", "{status}" }
            }
            for (id, node) in &value.nodes {
                {
                    let class = node["class_type"].as_str().unwrap_or_default();
                    let is_lora = matches!(class, "LoraLoader" | "LoraLoaderModelOnly");
                    // A LoRA shows its picture and name instead of the file path.
                    let lora_file = node["inputs"]["lora_name"].as_str().filter(|_| is_lora).map(str::to_owned);
                    let fields: Vec<_> = FIELDS.iter()
                        .filter(|(name, _)| node["inputs"][name].is_string() || node["inputs"][name].is_number())
                        .filter(|(name, _)| !(lora_file.is_some() && *name == "lora_name"))
                        .collect();
                    rsx! {
                        if !fields.is_empty() {
                            fieldset { disabled: busy, class: "style-workflow-fields", key: "{id}",
                                legend { if is_lora { "LoRA · node {id}" } else { "{class} · node {id}" } }
                                if let Some(file) = lora_file {
                                    {
                                        let (folder, shown) = lora_label(&file);
                                        let picture = lora_pictures.read().get(&file).cloned();
                                        rsx! {
                                            div { class: "lora-chosen", title: "{file}",
                                                if let Some(src) = picture {
                                                    img { src, alt: "" }
                                                } else {
                                                    span { class: "lora-card-blank", aria_hidden: "true", "LoRA" }
                                                }
                                                div { class: "lora-chosen-text",
                                                    strong { "{shown}" }
                                                    if !folder.is_empty() { small { "{folder}" } }
                                                }
                                            }
                                        }
                                    }
                                }
                                for (name, label) in fields {
                                    {
                                        let stored = &node["inputs"][name];
                                        let text = stored.as_str().map_or_else(|| stored.to_string(), str::to_owned);
                                        let options = catalog.read().get(&(class.into(), (*name).into())).cloned().unwrap_or_default();
                                        let on_input = {
                                            let node_id = id.clone();
                                            let stored = stored.clone();
                                            move |event: FormEvent| {
                                                let typed = event.value();
                                                // ComfyUI often saves `denoise: 1` or `cfg: 7`: a whole
                                                // number stored there must still take 0.6 or 7.5. Width,
                                                // seed, steps and the like stay whole: ComfyUI refuses
                                                // a decimal there.
                                                let decimal = stored.is_f64() || takes_decimal(name);
                                                let input = if stored.is_number() {
                                                    typed.parse::<u64>().ok().map(Value::from)
                                                        .or_else(|| typed.parse::<i64>().ok().map(Value::from))
                                                        .or_else(|| decimal.then(|| typed.parse::<f64>().ok().filter(|n| n.is_finite()).map(Value::from)).flatten())
                                                } else { Some(Value::from(typed)) };
                                                if let Some(input) = input {
                                                    edit(&|s| s.nodes.get_mut(&node_id).unwrap()["inputs"][name] = input.clone());
                                                }
                                            }
                                        };
                                        rsx! {
                                            label { class: "generate-field", span { "{label}" }
                                                if options.is_empty() {
                                                    input {
                                                        r#type: if stored.is_number() { "number" } else { "text" }, step: "any",
                                                        value: "{text}", onchange: on_input,
                                                    }
                                                } else {
                                                    select { onchange: on_input,
                                                        if !options.contains(&text) {
                                                            option { selected: true, value: "{text}", "{text}" }
                                                        }
                                                        for option in options {
                                                            option { value: "{option}", selected: option == text, "{option}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if is_lora {
                                    if value.earlier_lora(id).is_some() {
                                        button { class: "control-btn", title: "Move this LoRA earlier in the chain", onclick: {
                                            let id = id.clone();
                                            move |_| edit(&|setup| setup.move_lora_earlier(&id))
                                        }, "Move up" }
                                    }
                                    button { class: "control-btn", title: "Remove this LoRA", onclick: {
                                        let id = id.clone();
                                        move |_| edit(&|setup| { setup.remove_lora(&id); })
                                    }, "Remove" }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(branch) = chosen_branch {
                fieldset { class: "style-workflow-fields", disabled: busy,
                    legend { "Add a LoRA" }
                    label { class: "generate-field", span { "Insert after" }
                        select { onchange: move |e| source.set(e.value()),
                            for id in branches {
                                {
                                    let class = value.nodes[&id]["class_type"].as_str().unwrap_or_default();
                                    rsx! { option { value: "{id}", selected: id == branch, "{class} · node {id}" } }
                                }
                            }
                        }
                    }
                    LoraPicker {
                        address: ui.gen.peek().settings.address.clone(),
                        pictures: lora_pictures,
                        chosen: value.nodes.values().filter_map(|node| node["inputs"]["lora_name"].as_str().map(str::to_owned)).collect::<Vec<_>>(),
                        models: value.nodes.values().filter_map(|node| {
                            node["inputs"]["unet_name"].as_str().or_else(|| node["inputs"]["ckpt_name"].as_str()).map(str::to_lowercase)
                        }).collect::<Vec<_>>(),
                        on_pick: move |name: String| edit(&|setup| { setup.add_lora(&branch, &name); }),
                    }
                }
            } else {
                p { class: "comic-hint", "This workflow has no supported MODEL loader for adding LoRAs here. Add the loader in Workflow, then copy the graph into Style Lab." }
            }
        }
    }
}

/// Number settings that take a decimal even when the workflow saved a whole
/// number there (`cfg: 7`, `denoise: 1`).
fn takes_decimal(name: &str) -> bool {
    const DECIMAL: [&str; 9] = ["cfg", "denoise", "guidance", "shift", "strength", "weight", "scale", "ratio", "megapixels"];
    let name = name.to_ascii_lowercase();
    DECIMAL.iter().any(|d| name.contains(d))
}

/// A LoRA ComfyUI has: the file as LoraLoader names it, and the index of
/// the models folder it is in, which its preview picture needs (None: an
/// older ComfyUI that only lists names).
#[derive(Clone, PartialEq)]
struct Lora {
    name: String,
    folder: Option<usize>,
}

/// A LoRA file as people read it: its folders ("MOSS Image / styles") and
/// its name without the ending.
fn lora_label(file: &str) -> (String, String) {
    let parts: Vec<&str> = file.split(['\\', '/']).collect();
    let name = parts.last().copied().unwrap_or_default();
    let shown = name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_owned();
    (parts[..parts.len().saturating_sub(1)].join(" / "), shown)
}

/// Preview pictures already read, by address and file (None: it has
/// none), so the picker fills at once the next time it opens.
static PREVIEWS: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);

fn loras_at(address: &str) -> Result<Vec<Lora>, String> {
    if let Ok(Value::Array(list)) = crate::generate::get_json(address, "/experiment/models/loras") {
        return Ok(list.iter().filter_map(|m| Some(Lora {
            name: m["name"].as_str()?.to_owned(),
            folder: m["pathIndex"].as_u64().map(|i| i as usize),
        })).collect());
    }
    let choices = choices_at(address, BTreeSet::from(["LoraLoader".to_owned()]))?;
    Ok(choices.get(&("LoraLoader".into(), "lora_name".into())).cloned().unwrap_or_default()
        .into_iter().map(|name| Lora { name, folder: None }).collect())
}

fn preview(address: &str, folder: usize, name: &str) -> Option<String> {
    use base64::Engine;
    let mut r = crate::generate::picture_agent().get(&comfy::lora_preview_url(address, folder, name)).call().ok()?;
    if r.status() != 200 {
        return None;
    }
    let mime = r.headers().get("content-type")?.to_str().ok()?.split(';').next()?.trim().to_owned();
    if !mime.starts_with("image/") {
        return None;
    }
    let bytes = r.body_mut().with_config().limit(16 * 1024 * 1024).read_to_vec().ok()?;
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Every LoRA ComfyUI has, with its preview picture, grouped by its top
/// folder; a click adds it. The list is read when the picker opens.
#[component]
fn LoraPicker(
    address: String,
    chosen: Vec<String>,
    /// The workflow's model files, lower case: a folder named for one of
    /// them ("MOSS Image" for moss_image_…) is listed first.
    models: Vec<String>,
    /// Filled with each preview picture as it is read.
    pictures: Signal<HashMap<String, String>>,
    on_pick: EventHandler<String>,
) -> Element {
    let mut pictures = pictures;
    let mut list = use_signal(|| None::<Result<Vec<Lora>, String>>);
    let mut search = use_signal(String::new);
    use_hook(move || {
        spawn(async move {
            let at = address.clone();
            let found = tokio::task::spawn_blocking(move || loras_at(&at)).await
                .unwrap_or_else(|e| Err(e.to_string()));
            let todo = found.clone().unwrap_or_default();
            list.set(Some(found));
            for lora in todo {
                let Some(folder) = lora.folder else { continue };
                let key = format!("{address}|{}", lora.name);
                let known = PREVIEWS.lock().ok().and_then(|seen| seen.get(&key).cloned());
                let picture = match known {
                    Some(picture) => picture,
                    None => {
                        let (at, name) = (address.clone(), lora.name.clone());
                        let picture = tokio::task::spawn_blocking(move || preview(&at, folder, &name)).await.ok().flatten();
                        if let Ok(mut seen) = PREVIEWS.lock() {
                            seen.insert(key, picture.clone());
                        }
                        picture
                    }
                };
                if let Some(picture) = picture {
                    pictures.write().insert(lora.name, picture);
                }
            }
        });
    });
    let query = search.read().trim().to_lowercase();
    let groups: BTreeMap<String, Vec<(String, String)>> = match &*list.read() {
        Some(Ok(all)) => {
            let mut groups = BTreeMap::<String, Vec<(String, String)>>::new();
            for lora in all.iter().filter(|l| query.is_empty() || l.name.to_lowercase().contains(&query)) {
                let (folder, shown) = lora_label(&lora.name);
                let group = folder.split(" / ").next().filter(|g| !g.is_empty()).unwrap_or("Not in a folder").to_owned();
                groups.entry(group).or_default().push((lora.name.clone(), shown));
            }
            groups
        }
        _ => BTreeMap::new(),
    };
    let fits = |group: &str| {
        group.split_whitespace().next().map(str::to_lowercase)
            .is_some_and(|word| word.len() >= 3 && models.iter().any(|model| model.contains(&word)))
    };
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(group, _)| !fits(group));
    rsx! {
        div { class: "lora-picker",
            match &*list.read() {
                None => rsx! { p { class: "comic-hint", role: "status", "Reading the LoRAs ComfyUI has…" } },
                Some(Err(error)) => rsx! { p { class: "comic-hint", role: "status", "Could not read the LoRAs: {error}" } },
                Some(Ok(all)) if all.is_empty() => rsx! { p { class: "comic-hint", "ComfyUI has no LoRAs in its loras folder." } },
                Some(Ok(_)) => rsx! {
                    input { id: "styleLoraSearch", class: "comic-input wide", r#type: "search", placeholder: "Find a LoRA",
                        aria_label: "Find a LoRA", value: "{search}", oninput: move |e| search.set(e.value()) }
                    div { class: "lora-picker-list",
                        if groups.is_empty() {
                            p { class: "comic-hint", "No LoRA matches." }
                        }
                        for (group, items) in groups {
                            h4 { class: "lora-picker-group",
                                "{group}"
                                if fits(&group) { span { class: "lora-picker-fits", " · fits this model" } }
                            }
                            div { class: "lora-picker-grid",
                                for (name, shown) in items {
                                    {
                                        let added = chosen.contains(&name);
                                        let picture = pictures.read().get(&name).cloned();
                                        let pick = name.clone();
                                        rsx! {
                                            button { key: "{name}", class: "lora-card", r#type: "button", title: "{name}",
                                                aria_pressed: "{added}",
                                                onclick: move |_| on_pick.call(pick.clone()),
                                                if let Some(src) = picture {
                                                    img { src, alt: "", loading: "lazy" }
                                                } else {
                                                    span { class: "lora-card-blank", aria_hidden: "true", "LoRA" }
                                                }
                                                span { class: "lora-card-name", "{shown}" }
                                                if added { span { class: "lora-card-added", "Added" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}
