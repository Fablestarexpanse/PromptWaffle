use dioxus::prelude::*;
use pw_core::comfy::{self, StyleSetup};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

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
pub(crate) fn WorkflowEditor(value: StyleSetup, busy: bool, on_change: EventHandler<StyleSetup>) -> Element {
    let ui = use_context::<Ui>();
    let mut lora_name = use_signal(String::new);
    let mut source = use_signal(String::new);
    let mut catalog = use_signal(Choices::new);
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
    let model_only = chosen_branch.as_ref().is_some_and(|id| {
        matches!(value.nodes[id]["class_type"].as_str(), Some("UNETLoader" | "LoraLoaderModelOnly"))
    });
    let loader = if model_only { "LoraLoaderModelOnly" } else { "LoraLoader" };
    let available = catalog.read().get(&(loader.into(), "lora_name".into())).cloned().unwrap_or_default();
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
        details { class: "style-workflow", open: true,
            summary { "Workflow settings" }
            p { class: "comic-hint", {value.name.as_deref().unwrap_or("Copied workflow")} }
            fieldset { disabled: busy, class: "style-workflow-fields",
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
            button { class: "control-btn", disabled: loading(), onclick: refresh, "Load options from ComfyUI" }
            if !status.read().is_empty() {
                p { class: "comic-hint", role: "status", "{status}" }
            }
            for (id, node) in &value.nodes {
                {
                    let class = node["class_type"].as_str().unwrap_or_default();
                    let fields: Vec<_> = FIELDS.iter().filter(|(name, _)| node["inputs"][name].is_string() || node["inputs"][name].is_number()).collect();
                    let is_lora = matches!(class, "LoraLoader" | "LoraLoaderModelOnly");
                    rsx! {
                        if !fields.is_empty() {
                            fieldset { disabled: busy, class: "style-workflow-fields", key: "{id}",
                                legend { "{class} · node {id}" }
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
                                        button { class: "control-btn", onclick: {
                                            let id = id.clone();
                                            move |_| edit(&|setup| setup.move_lora_earlier(&id))
                                        }, "Move LoRA earlier" }
                                    }
                                    button { class: "control-btn", onclick: {
                                        let id = id.clone();
                                        move |_| edit(&|setup| { setup.remove_lora(&id); })
                                    }, "Remove LoRA" }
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
                    label { class: "generate-field", span { "LoRA file on ComfyUI" }
                        input { id: "styleLoraName", value: "{lora_name}", list: "styleLoraOptions", oninput: move |e| lora_name.set(e.value()) }
                        datalist { id: "styleLoraOptions", for name in available { option { value: "{name}" } } }
                    }
                    button { id: "styleAddLora", class: "control-btn", disabled: lora_name.read().trim().is_empty(),
                        onclick: move |_| {
                            edit(&|setup| { setup.add_lora(&branch, lora_name.peek().trim()); });
                            lora_name.set(String::new());
                        },
                        "Add LoRA"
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
