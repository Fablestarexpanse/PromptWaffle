use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use pw_core::comic::{
    self, LetteringKind, LetteringPlan, LetteringPoint, LetteringStyle, Output, Page,
};
use pw_core::comic_styles::Preset;
use std::path::PathBuf;
use serde::Deserialize;
use serde_json::{json, Value};

/// Balloon shapes; "" is the kind's own.
const SHAPE: &[(&str, &str)] = &[
    ("", "Auto"),
    ("oval", "Oval"),
    ("rounded", "Rounded"),
    ("box", "Box"),
    ("cloud", "Cloud"),
    ("burst", "Burst"),
    ("plain", "Plain text"),
];

/// Type styles; "" is the kind's own.
const TREATMENT: &[(&str, &str)] = &[
    ("", "Auto"),
    ("regular", "Regular"),
    ("bold", "Bold"),
    ("italic", "Italic"),
    ("bold_italic", "Bold italic"),
];

/// Fonts. The first two ship inside the app. The rest come with Windows;
/// one that is missing falls back to the app's own.
const FONT: &[(&str, &str)] = &[
    ("", "Auto"),
    ("Comic Neue", "Comic Neue"),
    ("Bangers", "Bangers"),
    ("Comic Sans MS", "Comic Sans MS"),
    ("Ink Free", "Ink Free"),
    ("Segoe Print", "Segoe Print"),
    ("Segoe Script", "Segoe Script"),
    ("Impact", "Impact"),
    ("Arial Black", "Arial Black"),
    ("Georgia", "Georgia"),
    ("Courier New", "Courier New"),
];

const DRAW_LETTERING: &str = concat!(
    include_str!("../assets/comic_lettering.js"),
    r#"
const request = await dioxus.recv();
try {
    const png = await drawComicLettering(request.image, request.plan);
    for (let i = 0; i < png.length; i += 262144) {
        dioxus.send({chunk: png.slice(i, i + 262144)});
    }
    dioxus.send(null);
} catch (error) {
    dioxus.send({error: error.message || String(error)});
}
// Stay alive until the app has read everything: an eval that has returned
// drops what it sent and has not been read yet.
await dioxus.recv();
"#
);

const PREVIEW_LETTERING: &str = concat!(
    include_str!("../assets/comic_lettering.js"),
    r#"
const plan = await dioxus.recv();
const layer = document.getElementById("comicLetteringLayer");
if (layer) await previewComicLettering(layer, plan);
"#
);

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Handle {
    Position,
    Tip,
    Origin,
    Select,
    Pin,
    Size,
    Resize,
    Add,
    Text,
    Delete,
    Rotate,
}

#[derive(Deserialize)]
struct Placement {
    panel: usize,
    #[serde(default)]
    row: usize,
    kind: Handle,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    positions: Vec<(usize, LetteringPoint)>,
    #[serde(default)]
    width: u16,
    #[serde(default)]
    height: u16,
    #[serde(default)]
    tip: Option<LetteringPoint>,
    /// What kind of lettering `Add` makes.
    #[serde(default)]
    lettering: Option<LetteringKind>,
    #[serde(default)]
    text: String,
    /// The balloon shape `Add` starts with, for a tool such as Shout.
    #[serde(default)]
    shape: String,
}

/// The lettering of the open render, drawn over it and edited on it: tools
/// to drop a new piece onto the page, and each piece moved, sized, reworded
/// or removed where it sits.
#[component]
pub fn LetteringPreview(
    plan: ReadSignal<LetteringPlan>,
    mut page: Signal<Page>,
    save: EventHandler<()>,
    select: EventHandler<(usize, usize)>,
    removed: EventHandler<()>,
) -> Element {
    use_effect(move || {
        let preview = document::eval(PREVIEW_LETTERING);
        let _ = preview.send(&*plan.read());
    });
    let (editable, text_in_art, sfx_in_art) = {
        let plan = plan.read();
        (plan.editable, plan.text_in_art, plan.sfx_in_art)
    };
    let tools = [
        ("balloon", "", "message-circle", "Speech", text_in_art),
        ("balloon", "burst", "alert-octagon", "Shout", text_in_art),
        ("thought", "", "cloud", "Thought", text_in_art),
        ("caption", "", "square", "Caption", text_in_art),
        ("sfx", "", "zap", "SFX", sfx_in_art),
    ];
    rsx! {
        if editable {
            div { class: "comic-letter-tools", role: "toolbar", aria_label: "Add lettering",
                for (kind, shape, icon, name, in_art) in tools {
                    button {
                        key: "{name}",
                        r#type: "button", class: "comic-letter-tool", "data-letter-kind": kind,
                        "data-letter-shape": shape,
                        aria_pressed: "false", disabled: in_art,
                        title: if in_art { "This picture was rendered with these drawn into the art" }
                            else { "Drag onto the page, or click here and then click the page" },
                        crate::icons::Icon { name: icon }
                        span { "{name}" }
                    }
                }
            }
        }
        div { id: "comicLetteringLayer",
            p { class: "comic-proof-status", role: "status" }
            textarea {
                hidden: true,
                oninput: move |event: FormEvent| {
                    let Ok(update) = serde_json::from_str::<Placement>(&event.value()) else { return };
                    {
                        let plan = plan.peek();
                        // New lettering may go in a panel that has none yet.
                        let known = if matches!(update.kind, Handle::Add) { update.panel < plan.frames.len() }
                            else { plan.panels.iter().any(|panel| panel.panel == update.panel) };
                        if !plan.editable || !known {
                            return;
                        }
                    }
                    // A placed piece may sit outside its panel, anywhere on the page.
                    let point = Some(LetteringPoint {
                        x: update.x.clamp(-50.0, 50.0),
                        y: update.y.clamp(-50.0, 50.0),
                    });
                    let words = update.text.trim().to_string();
                    match update.kind {
                        Handle::Select => return select.call((update.panel, update.row)),
                        Handle::Add => {
                            let Some(kind) = update.lettering.filter(|_| !words.is_empty()) else { return };
                            let mut index = 0;
                            page.write().edit_lettering(update.panel, |rows| {
                                let style = LetteringStyle {
                                    shape: if update.shape == "burst" { update.shape.clone() } else { String::new() },
                                    ..Default::default()
                                };
                                rows.push(pw_core::comic::Lettering { kind, text: words, position: point, style, ..Default::default() });
                                index = rows.len() - 1;
                            });
                            save.call(());
                            return select.call((update.panel, index));
                        }
                        Handle::Delete => {
                            page.write().edit_lettering(update.panel, |rows| {
                                if update.row < rows.len() {
                                    rows.remove(update.row);
                                }
                            });
                            save.call(());
                            return removed.call(());
                        }
                        Handle::Pin => page.write().edit_lettering(update.panel, |rows| {
                            for (index, point) in update.positions {
                                if let Some(row) = rows.get_mut(index) {
                                    row.position = Some(point);
                                }
                            }
                        }),
                        _ => page.write().edit_lettering(update.panel, |rows| {
                            let Some(row) = rows.get_mut(update.row) else { return };
                            match update.kind {
                                Handle::Position => row.position = point,
                                Handle::Tip => row.tip = point,
                                Handle::Origin => row.tail_origin = Some(LetteringPoint {
                                    x: update.x.clamp(0.0, 1.0),
                                    y: update.y.clamp(0.0, 1.0),
                                }),
                                Handle::Size => {
                                    row.style.font_size = Some(update.x.clamp(8.0, 180.0) as u16);
                                    row.style.fit_to_box = false;
                                }
                                Handle::Resize => {
                                    row.position = point;
                                    if let Some(tip) = update.tip { row.tip = Some(tip); }
                                    row.style.width = Some(update.width.clamp(2, 400));
                                    row.style.height = Some(update.height.clamp(2, 400));
                                    row.style.fit_to_box = true;
                                }
                                Handle::Rotate => row.rotation = update.x.clamp(-180.0, 180.0).round(),
                                Handle::Text if !words.is_empty() => row.text = words,
                                _ => {}
                            }
                        }),
                    }
                    save.call(());
                }
            }
        }
    }
}

#[component]
pub fn LetteringAppearance(
    mut page: Signal<Page>,
    panel: usize,
    number: usize,
    index: usize,
    kind: LetteringKind,
    style: LetteringStyle,
    scope: Memo<PathBuf>,
    custom_styles: Signal<Vec<Preset>>,
    save: EventHandler<()>,
) -> Element {
    let alignment: &'static [(&str, &str)] = &[
        ("", "Auto"),
        ("left", "Left"),
        ("center", "Center"),
        ("right", "Right"),
    ];
    let tail_style: &'static [(&str, &str)] = &[
        ("", "Auto"),
        ("straight", "Straight"),
        ("curved", "Curved"),
        ("dots", "Dots"),
        ("none", "None"),
    ];
    let has_tail = kind.has_tail() && style.shape != "plain";
    let show_tail_width = has_tail && style.tail_style != "none";
    let mut edit = move |change: &dyn Fn(&mut LetteringStyle)| {
        page.write().edit_lettering(panel, |rows| {
            if let Some(row) = rows.get_mut(index) {
                change(&mut row.style);
            }
        });
        save.call(());
    };
    let sizes = [
        ("font", "Size (px)", style.font_size, 8, 180, true),
        ("width", "Width (%)", style.width, 2, 400, true),
        ("height", "Height (%)", style.height, 2, 400, true),
        (
            "tail_width",
            "Tail width",
            style.tail_width,
            2,
            80,
            show_tail_width,
        ),
        (
            "outline",
            "Outline (px)",
            style.outline_width,
            0,
            24,
            true,
        ),
    ];
    let options = [
        ("font", "Font", style.font.as_str(), FONT, true),
        ("shape", "Shape", style.shape.as_str(), SHAPE, true),
        (
            "align",
            "Align",
            style.align.as_str(),
            alignment,
            true,
        ),
        (
            "treatment",
            "Type",
            style.treatment.as_str(),
            TREATMENT,
            true,
        ),
        (
            "tail_style",
            "Tail style",
            style.tail_style.as_str(),
            tail_style,
            has_tail,
        ),
    ];
    let automatic_ink = if kind == LetteringKind::Sfx {
        "#fff4ce"
    } else {
        "#161319"
    };
    let automatic_fill = if kind == LetteringKind::Caption {
        "#fff0ca"
    } else {
        "#fffdf7"
    };
    let colors = [
        ("ink", "Text", style.ink.as_str(), automatic_ink, true),
        (
            "fill",
            "Fill",
            style.fill.as_str(),
            automatic_fill,
            style.shape != "plain" && !(style.shape.is_empty() && kind == LetteringKind::Sfx),
        ),
        (
            "outline_color",
            "Outline color",
            style.outline_color.as_str(),
            "#231e22",
            style.outline_width.unwrap_or_default() > 0 || kind == LetteringKind::Sfx,
        ),
    ];
    rsx! {
        div { class: "comic-lettering-appearance",
            div { class: "comic-appearance-head",
                h4 { class: "comic-lettering-appearance-title", "Appearance" }
                if style != LetteringStyle::default() {
                    button {
                        class: "control-btn comic-appearance-reset",
                        aria_label: "Reset appearance of lettering {index + 1} in panel {number}",
                        onclick: move |_| edit(&|style| *style = LetteringStyle::default()),
                        "Reset"
                    }
                }
            }
            // How the piece sits on the art: first, as it is the most used.
            div { class: "comic-appearance-mix",
                label { class: "comic-edit-field comic-appearance-opacity",
                    span { "Opacity" span { class: "comic-note", " {style.opacity.unwrap_or(100)}%" } }
                    input {
                        id: "comicLetterOpacity", r#type: "range", min: "0", max: "100", step: "1",
                        value: "{style.opacity.unwrap_or(100)}",
                        aria_label: "Panel {number}, lettering {index + 1} opacity",
                        oninput: move |event: FormEvent| {
                            let Ok(value) = event.value().parse::<u8>() else { return };
                            edit(&|style| style.opacity = (value < 100).then_some(value.min(100)));
                        },
                    }
                }
                label { class: "comic-edit-field",
                    span { "Blend" }
                    select {
                        id: "comicLetterBlend", class: "comic-select",
                        aria_label: "Panel {number}, lettering {index + 1} blend",
                        onchange: move |event: FormEvent| {
                            let value = event.value();
                            if !pw_core::comic::LETTERING_BLENDS.iter().any(|(key, _)| *key == value) { return }
                            edit(&|style| style.blend.clone_from(&value));
                        },
                        for (value, text) in pw_core::comic::LETTERING_BLENDS {
                            option { value: *value, selected: style.blend == *value, "{text}" }
                        }
                    }
                }
            }
            crate::comic_production::LetteringPresets {
                page, panel, number, index, scope, custom: custom_styles, save
            }
            div { class: "comic-appearance-fields",
                for (property, label, current, choices, visible) in options {
                    if visible {
                        label { key: "{property}", class: "comic-edit-field",
                            span { "{label}" }
                            select {
                                class: "comic-select",
                                aria_label: "Panel {number}, lettering {index + 1} {label}",
                                onchange: move |event: FormEvent| {
                                    let value = event.value();
                                    if !choices.iter().any(|(key, _)| *key == value) { return }
                                    edit(&|style| match property {
                                        "font" => style.font.clone_from(&value),
                                        "shape" => style.shape.clone_from(&value),
                                        "align" => style.align.clone_from(&value),
                                        "treatment" => style.treatment.clone_from(&value),
                                        _ => style.tail_style.clone_from(&value),
                                    });
                                },
                                for (value, text) in choices {
                                    option { value: *value, selected: current == *value, "{text}" }
                                }
                            }
                        }
                    }
                }
                for (property, label, current, min, max, visible) in sizes {
                    if visible {
                        label { key: "{property}", class: "comic-edit-field",
                            span { "{label}" }
                            input {
                                class: "comic-input", r#type: "number", min: "{min}", max: "{max}",
                                placeholder: "Auto",
                                value: current.map(|value| value.to_string()).unwrap_or_default(),
                                aria_label: "Panel {number}, lettering {index + 1} {label}",
                                onchange: move |event: FormEvent| {
                                    let value = event.value().parse::<u16>().ok().map(|n| n.clamp(min, max));
                                    edit(&|style| match property {
                                        "font" => {
                                            style.font_size = value;
                                            style.fit_to_box = false;
                                        }
                                        "width" => {
                                            style.width = value;
                                            style.fit_to_box = true;
                                        }
                                        "height" => {
                                            style.height = value;
                                            style.fit_to_box = true;
                                        }
                                        "tail_width" => style.tail_width = value,
                                        _ => style.outline_width = value,
                                    });
                                },
                            }
                        }
                    }
                }
                for (property, label, current, fallback, visible) in colors {
                    if visible {
                        label { key: "{property}", class: "comic-edit-field",
                            span { "{label}" }
                            input {
                                class: "comic-color", r#type: "color",
                                value: if current.is_empty() { fallback } else { current },
                                aria_label: "Panel {number}, lettering {index + 1} {label}",
                                onchange: move |event: FormEvent| {
                                    let value = event.value();
                                    edit(&|style| match property {
                                        "ink" => style.ink.clone_from(&value),
                                        "fill" => style.fill.clone_from(&value),
                                        _ => style.outline_color.clone_from(&value),
                                    });
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

pub async fn apply(
    mut ui: Ui,
    data: std::path::PathBuf,
    page: String,
    image: String,
    render_id: &str,
    mut plan: LetteringPlan,
    prompt: String,
    seed: u64,
) -> Result<String, String> {
    // Heads not looked for yet (the Lettering tab was not open on this
    // take): look now, so the balloons keep off faces. Without SAM 3 the
    // lettering goes where it always did.
    let stored = |data: &std::path::Path| pw_core::comic::renders(data, &page).into_iter().find(|r| r.id == render_id).and_then(|r| r.faces);
    let faces = match stored(&data) {
        Some(faces) => Some(faces),
        None => {
            let address = ui.gen.peek().settings.address.clone();
            let library = ui.data.peek().clone();
            find_faces(address, data.clone(), library, page.clone(), render_id.to_string()).await.ok().and_then(|_| stored(&data))
        }
    };
    if let Some(faces) = faces {
        plan.faces = faces.iter().map(|f| f.on_page(plan.width, plan.height)).collect();
    }
    let mut drawing = document::eval(DRAW_LETTERING);
    drawing
        .send(json!({"image": image, "plan": plan}))
        .map_err(|e| e.to_string())?;
    let mut png = String::new();
    loop {
        let message = drawing.recv::<Value>().await.map_err(|e| e.to_string())?;
        if message.is_null() {
            let _ = drawing.send(Value::Null);
            break;
        }
        if let Some(error) = message["error"].as_str() {
            let _ = drawing.send(Value::Null);
            return Err(error.into());
        }
        let chunk = message["chunk"]
            .as_str()
            .ok_or("The lettering pass did not return an image.")?;
        png.push_str(chunk);
    }
    let render = tokio::task::spawn_blocking(move || {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(png)
            .map_err(|e| e.to_string())?;
        comic::save_render_with_workflow(
            &data,
            &page,
            Output::LetteringOverlay,
            &prompt,
            seed,
            None,
            Some("PromptWaffle lettering".into()),
            &bytes,
        )
        .map(|render| (page, render.id))
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    let id = render.1.clone();
    ui.gen.write().last_comic_render = Some(render);
    Ok(id)
}

/// The chosen piece's most used looks, in the tool row above the art, so a
/// balloon can be restyled without opening the Panel tab. `more` opens the
/// full Appearance there.
#[component]
pub fn LetteringQuick(mut page: Signal<Page>, chosen: Option<(usize, usize)>, save: EventHandler<()>, more: EventHandler<()>) -> Element {
    let Some((panel, index)) = chosen else {
        return rsx! { p { class: "comic-hint comic-letter-quick-empty", "Click a piece of lettering on the page: its style shows in this row." } };
    };
    let Some(row) = page.read().lettering(panel).get(index).cloned() else { return rsx! {} };
    let mut edit = move |change: &dyn Fn(&mut LetteringStyle)| {
        page.write().edit_lettering(panel, |rows| {
            if let Some(row) = rows.get_mut(index) {
                change(&mut row.style);
            }
        });
        save.call(());
    };
    let size = row.style.font_size.map(|s| s.to_string()).unwrap_or_default();
    let words: String = row.text.chars().take(24).collect();
    rsx! {
        div { class: "comic-letter-quick", role: "group", aria_label: "Style the chosen lettering",
            span { class: "comic-letter-quick-name", title: "{row.text}", "“{words}”" }
            label { "Font"
                select { id: "letterQuickFont", class: "comic-select",
                    onchange: move |e| { let v = e.value(); edit(&|s| s.font.clone_from(&v)) },
                    for (value, name) in FONT.iter() { option { value: "{value}", selected: row.style.font == *value, "{name}" } }
                }
            }
            if row.kind.has_tail() || row.kind == LetteringKind::Caption {
                label { "Shape"
                    select { id: "letterQuickShape", class: "comic-select",
                        onchange: move |e| { let v = e.value(); edit(&|s| s.shape.clone_from(&v)) },
                        for (value, name) in SHAPE.iter() { option { value: "{value}", selected: row.style.shape == *value, "{name}" } }
                    }
                }
            }
            label { "Size"
                input { id: "letterQuickSize", class: "comic-input", r#type: "number", min: "8", max: "180", placeholder: "Auto", value: "{size}",
                    onchange: move |e| {
                        let v = e.value().trim().parse::<u16>().ok().map(|n| n.clamp(8, 180));
                        edit(&|s| s.font_size = v)
                    },
                }
            }
            label { "Type"
                select { id: "letterQuickType", class: "comic-select",
                    onchange: move |e| { let v = e.value(); edit(&|s| s.treatment.clone_from(&v)) },
                    for (value, name) in TREATMENT.iter() { option { value: "{value}", selected: row.style.treatment == *value, "{name}" } }
                }
            }
            label { class: "comic-letter-quick-opacity", title: "How much of the piece shows",
                "Opacity"
                input { id: "letterQuickOpacity", r#type: "range", min: "0", max: "100", step: "1",
                    value: "{row.style.opacity.unwrap_or(100)}",
                    oninput: move |e| {
                        let Ok(v) = e.value().parse::<u8>() else { return };
                        edit(&|s| s.opacity = (v < 100).then_some(v.min(100)))
                    },
                }
                span { class: "comic-note", "{row.style.opacity.unwrap_or(100)}%" }
            }
            label { "Blend"
                select { id: "letterQuickBlend", class: "comic-select", title: "How the piece mixes with the art under it",
                    onchange: move |e| {
                        let v = e.value();
                        if pw_core::comic::LETTERING_BLENDS.iter().any(|(key, _)| *key == v) { edit(&|s| s.blend.clone_from(&v)) }
                    },
                    for (value, name) in pw_core::comic::LETTERING_BLENDS.iter() { option { value: "{value}", selected: row.style.blend == *value, "{name}" } }
                }
            }
            button { id: "letterQuickMore", class: "control-btn", title: "Colours, outline, tail and the rest, in Appearance on the right", onclick: move |_| more.call(()), "More…" }
        }
    }
}

const FIND_HEADS: &str = include_str!("../assets/sam3_select.json");

/// Find the heads in a render with SAM 3 and keep their boxes with it, so
/// automatic lettering keeps off faces, and find each of the page's cast
/// (by what they wear), so a tail goes to its speaker's head. "head:20"
/// asks for up to twenty; plain words find only the best one.
pub async fn find_faces(address: String, data: PathBuf, library: PathBuf, page_id: String, render_id: String) -> Result<(), String> {
    let graph: serde_json::Map<String, Value> = serde_json::from_str(FIND_HEADS).map_err(|e| e.to_string())?;
    let (graph, missing, reached) = crate::generate::resolve_models(address.clone(), graph).await;
    if !reached || !missing.is_empty() {
        return Err("SAM 3 is not there to find faces.".into());
    }
    tokio::task::spawn_blocking(move || {
        use pw_core::comfy::{self, Run};
        let page = pw_core::comic::pages(&data).into_iter().find(|p| p.id() == page_id).ok_or("The page is missing.")?;
        let wanted = pw_core::comic::who_to_find(&page, &pw_core::characters::load(&library));
        let (file, mime) = pw_core::comic::render_image(&data, &page_id, &render_id).ok_or("The render is missing.")?;
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        let find = |picture: &str, words: &str| -> Result<Vec<u8>, String> {
            let mut graph = Value::Object(graph.clone());
            graph["2"]["inputs"]["image"] = json!(picture);
            graph["3"]["inputs"]["text"] = json!(words);
            graph["4"]["inputs"]["threshold"] = json!(0.3);
            graph["6"]["inputs"]["filename_prefix"] = json!("promptwaffle/heads");
            let (status, answer) = crate::generate::post_json(&address, "/prompt", &json!({"prompt": graph}))?;
            let id = answer["prompt_id"].as_str().filter(|_| status == 200).ok_or_else(|| comfy::refusal(&answer))?.to_string();
            let started = std::time::Instant::now();
            let mask = loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                match comfy::run_state(&crate::generate::get_json(&address, &format!("/history/{id}"))?, &id) {
                    Run::Done(images) => break images.into_iter().next().ok_or("SAM 3 saved no mask.")?,
                    Run::Failed(why) => return Err(why),
                    Run::Pending if started.elapsed().as_secs() > 120 => return Err("SAM 3 took too long.".into()),
                    Run::Pending => {}
                }
            };
            let mut r = crate::generate::picture_agent().get(&comfy::view_url(&address, &mask)).call().map_err(|e| e.to_string())?;
            r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())
        };
        let whole = crate::generate::upload_bytes(&address, bytes.clone(), mime, "lettering-heads.png")?;
        let heads = pw_core::comic::mask_boxes(&find(&whole, "head:20")?);
        // Who is who, panel by panel (the whole page finds the wrong one):
        // a help, not a need; one SAM 3 cannot find leaves a head unnamed.
        let mut masks = Vec::new();
        let mut sent: Vec<(pw_core::comic::Rect, String)> = Vec::new();
        for (at, name, words) in if heads.is_empty() { Vec::new() } else { wanted } {
            let picture = match sent.iter().find(|(done, _)| *done == at) {
                Some((_, name)) => name.clone(),
                None => {
                    let Some(part) = pw_core::comic::crop_share(&bytes, at) else { continue };
                    let Ok(name) = crate::generate::upload_bytes(&address, part, "image/png", "lettering-panel.png") else { continue };
                    sent.push((at, name.clone()));
                    name
                }
            };
            if let Ok(mask) = find(&picture, &words) {
                masks.push((name, at, mask));
            }
        }
        pw_core::comic::save_render_faces(&data, &page_id, &render_id, pw_core::comic::whose_heads(heads, &masks)).map_err(|e| e.to_string())
    }).await.unwrap_or_else(|e| Err(e.to_string()))
}
