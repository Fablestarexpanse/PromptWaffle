//! The Image Metadata panel beside the board (src/utils/metadata-panel.js):
//! nine fields per board, a lock, collapse, Paste / Clear / Copy. Values are
//! kept in boards/metadata.json (pw_core::metadata), not localStorage.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::metadata::{self as meta, Fields};

const SAMPLERS: [&str; 19] = [
    "Euler a",
    "Euler",
    "LMS",
    "Heun",
    "DPM2",
    "DPM2 a",
    "DPM++ 2S a",
    "DPM++ 2M",
    "DPM++ SDE",
    "DPM fast",
    "DPM adaptive",
    "LMS Karras",
    "DPM2 Karras",
    "DPM2 a Karras",
    "DPM++ 2S a Karras",
    "DPM++ 2M Karras",
    "DPM++ SDE Karras",
    "DDIM",
    "PLMS",
];

const SCHEDULERS: [(&str, &str); 20] = [
    ("simple", "Simple"),
    ("sgm_uniform", "SGM Uniform"),
    ("karras", "Karras"),
    ("exponential", "Exponential"),
    ("ddim_uniform", "DDIM Uniform"),
    ("beta", "Beta"),
    ("normal", "Normal"),
    ("linear_quadratic", "Linear Quadratic"),
    ("kl_optimal", "KL Optimal"),
    ("UniPC", "UniPC"),
    ("Linear", "Linear"),
    ("Cosine", "Cosine"),
    ("Cosine with Restarts", "Cosine with Restarts"),
    ("Polynomial", "Polynomial"),
    ("Constant", "Constant"),
    ("SGDR", "SGDR"),
    ("Inverse", "Inverse"),
    ("Inverse Sqrt", "Inverse Sqrt"),
    ("Cosine Annealing", "Cosine Annealing"),
    (
        "Cosine Annealing Warm Restarts",
        "Cosine Annealing Warm Restarts",
    ),
];

/// An HTML "valid floating-point number": what a number input keeps.
fn valid_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let (mant, exp) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    let mant_ok = match mant.split_once('.') {
        Some((a, b)) => (a.is_empty() || digits(a)) && digits(b),
        None => digits(mant),
    };
    let exp_ok = exp.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    mant_ok && exp_ok
}

/// What each field shows (and so what Copy reads, as Electron reads the
/// inputs): a number input drops a non-number, a select a value it has no
/// option for.
fn shown(f: &Fields) -> Fields {
    let mut out = f.clone();
    for (k, v) in out.iter_mut() {
        let s = v.as_str().unwrap_or("");
        let keep = match k.as_str() {
            "cfg" | "seed" | "steps" | "clipskip" => s.is_empty() || valid_number(s),
            "sampler" => s.is_empty() || SAMPLERS.contains(&s),
            "scheduler" => s.is_empty() || SCHEDULERS.iter().any(|(v, _)| *v == s),
            _ => true,
        };
        if !keep {
            *v = "".into();
        }
    }
    out
}

fn save(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let result = ui.meta.peek().save(&data);
    if let Err(e) = result {
        ui.toast("error", format!("Could not save metadata: {e}"));
    }
}

fn set_fields(mut ui: Ui, f: &Fields) {
    let id = ui.active_board_id.peek().clone();
    ui.meta.write().set_fields(&id, f);
    save(ui);
}

/// The input handler: save the field (not while locked).
fn edit(ui: Ui, key: &'static str, value: String) {
    let id = ui.active_board_id.peek().clone();
    if ui.meta.peek().locked(&id) {
        return;
    }
    let mut f = ui.meta.peek().fields(&id);
    f.insert(key.into(), value.into());
    set_fields(ui, &f);
}

fn toggle_lock(mut ui: Ui) {
    let id = ui.active_board_id.peek().clone();
    let locked = !ui.meta.peek().locked(&id);
    ui.meta.write().set_locked(&id, locked);
    save(ui);
    ui.toast(
        "info",
        if locked {
            "Metadata fields locked (read-only)"
        } else {
            "Metadata fields unlocked (editable)"
        },
    );
}

fn paste(mut ui: Ui) {
    let id = ui.active_board_id.peek().clone();
    if ui.meta.peek().locked(&id) {
        ui.toast("warning", "Metadata is locked. Unlock it to paste.");
        return;
    }
    let Ok(text) = crate::board::read_clipboard() else {
        ui.toast("error", "Could not read the clipboard. Copy the metadata text again, then paste.");
        return;
    };
    if text.is_empty() {
        ui.toast("warning", "The clipboard has no text. Copy the image's metadata first.");
        return;
    }
    let parsed = meta::parse_text(&text);
    if parsed.is_empty() {
        ui.toast("warning", "No metadata found in the clipboard. Copy the parameters text from ComfyUI or A1111.");
        return;
    }
    let mut f = ui.meta.peek().fields(&id);
    f.extend(parsed);
    set_fields(ui, &f);
    // The fields show the result.
}

/// The watched folder's newest picture, if one is shown.
fn newest_image(ui: Ui) -> Option<String> {
    match ui.live.read().as_ref().map(|l| &l.shown) {
        Some(crate::live::Shown::Newest(img, _, _)) => Some(img.path.clone()),
        _ => None,
    }
}

/// Fill the panel from the newest watched picture's own parameters text,
/// so nothing has to be copied by hand.
fn fill_from_image(mut ui: Ui, path: &str) {
    let id = ui.active_board_id.peek().clone();
    if ui.meta.peek().locked(&id) {
        ui.toast("warning", "Metadata is locked. Unlock it to fill it.");
        return;
    }
    let text = match std::fs::read(path) {
        Ok(bytes) => meta::png_parameters(&bytes),
        Err(e) => {
            ui.toast("error", format!("Could not read the image: {e}."));
            return;
        }
    };
    let parsed = text.as_deref().map(meta::from_parameters).unwrap_or_default();
    if parsed.is_empty() {
        ui.toast("warning", "This image has no A1111-style parameters text. ComfyUI saves its workflow instead; paste the settings by hand.");
        return;
    }
    let mut f = ui.meta.peek().fields(&id);
    f.extend(parsed);
    set_fields(ui, &f);
}

fn clear(mut ui: Ui) {
    let id = ui.active_board_id.peek().clone();
    if ui.meta.peek().locked(&id) {
        ui.toast("warning", "Metadata is locked. Unlock it to clear.");
        return;
    }
    set_fields(ui, &meta::empty());
    ui.toast("info", "Metadata cleared!");
}

fn copy(mut ui: Ui) {
    let id = ui.active_board_id.peek().clone();
    let text = meta::format_for_copy(&shown(&ui.meta.peek().fields(&id)));
    crate::board::write_clipboard(&text);
    ui.toast("success", "Metadata copied to clipboard!");
}

/// .metadata-panel.
#[component]
pub fn MetadataPanel() -> Element {
    let mut ui = use_context::<Ui>();
    // Collapsed until used: on start and on each board switch, open only
    // when the board has metadata filled in.
    use_effect(move || {
        let id = ui.active_board_id.read().clone();
        let empty = meta::format_for_copy(&ui.meta.peek().fields(&id)).is_empty();
        ui.meta_collapsed.set(empty);
    });
    let id = ui.active_board_id.read().clone();
    let saved = ui.meta.read();
    let f = saved.fields(&id);
    let locked = saved.locked(&id);
    let collapsed = *ui.meta_collapsed.read();
    let v = |k: &str| meta::get(&f, k).to_string();
    // updateInputFieldsState's inline styles.
    let (opacity, field_cursor, btn_cursor) = if locked {
        ("0.6", "not-allowed", "not-allowed")
    } else {
        ("1", "text", "pointer")
    };
    let (chevron, toggle_title) = if collapsed {
        ("chevron-left", "Show image metadata")
    } else {
        ("chevron-right", "Hide image metadata")
    };
    let lock_icon = if locked { "lock" } else { "unlock" };
    let newest = newest_image(ui);
    rsx! {
        div { class: if collapsed { "metadata-panel collapsed" } else { "metadata-panel" },
            button {
                id: "toggleMetadataBtn",
                class: "metadata-toggle-btn",
                title: toggle_title,
                onclick: move |_| {
                    let c = *ui.meta_collapsed.peek();
                    ui.meta_collapsed.set(!c);
                },
                Icon { name: chevron }
            }
            div { class: "metadata-header",
                h3 { "Image metadata" }
                div { class: "metadata-header-controls",
                    button {
                        id: "lockMetadataBtn",
                        class: if locked { "metadata-lock-btn locked" } else { "metadata-lock-btn" },
                        title: "Lock metadata fields (prevent editing)",
                        onclick: move |_| toggle_lock(ui),
                        Icon { name: lock_icon }
                    }
                }
            }
            div { class: "metadata-content",
                div { class: "metadata-field",
                    label { r#for: "checkpointInput", "Checkpoint" }
                    input {
                        r#type: "text",
                        id: "checkpointInput",
                        placeholder: "e.g., realisticVisionV51",
                        value: v("checkpoint"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "checkpoint", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "cfgInput", "CFG Scale" }
                    input {
                        r#type: "number",
                        id: "cfgInput",
                        placeholder: "e.g., 7",
                        min: "1",
                        max: "30",
                        step: "0.5",
                        value: v("cfg"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "cfg", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "seedInput", "Seed" }
                    input {
                        r#type: "number",
                        id: "seedInput",
                        placeholder: "e.g., 123456789",
                        value: v("seed"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "seed", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "stepsInput", "Steps" }
                    input {
                        r#type: "number",
                        id: "stepsInput",
                        placeholder: "e.g., 20",
                        min: "1",
                        max: "150",
                        value: v("steps"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "steps", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "samplerInput", "Sampler" }
                    select {
                        id: "samplerInput",
                        value: v("sampler"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "sampler", e.value()),
                        option { value: "", "Select sampler..." }
                        for s in SAMPLERS {
                            option { value: s, selected: v("sampler") == s, "{s}" }
                        }
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "schedulerInput", "Scheduler" }
                    select {
                        id: "schedulerInput",
                        value: v("scheduler"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "scheduler", e.value()),
                        option { value: "", "Select scheduler..." }
                        for (val, label) in SCHEDULERS {
                            option { value: val, selected: v("scheduler") == val, "{label}" }
                        }
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "clipskipInput", "Clip Skip" }
                    input {
                        r#type: "number",
                        id: "clipskipInput",
                        placeholder: "e.g., 1",
                        min: "1",
                        max: "12",
                        value: v("clipskip"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "clipskip", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "sizeInput", "Size" }
                    input {
                        r#type: "text",
                        id: "sizeInput",
                        placeholder: "e.g., 512x768",
                        value: v("size"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "size", e.value()),
                    }
                }
                div { class: "metadata-field",
                    label { r#for: "negativePromptInput", "Negative Prompt" }
                    textarea {
                        id: "negativePromptInput",
                        placeholder: "Enter negative prompt...",
                        rows: "3",
                        value: v("negativePrompt"),
                        disabled: locked,
                        opacity,
                        cursor: field_cursor,
                        oninput: move |e| edit(ui, "negativePrompt", e.value()),
                    }
                }
                div { class: "metadata-actions",
                    if let Some(img) = newest.clone() {
                        button {
                            id: "fillMetadataFromImageBtn",
                            class: "metadata-btn secondary",
                            title: "Read the settings saved in the newest watched image",
                            disabled: locked,
                            opacity,
                            cursor: btn_cursor,
                            onclick: move |_| fill_from_image(ui, &img),
                            Icon { name: "image" }
                            "From image"
                        }
                    }
                    button {
                        id: "pasteMetadataBtn",
                        class: "metadata-btn primary",
                        disabled: locked,
                        opacity,
                        cursor: btn_cursor,
                        onclick: move |_| paste(ui),
                        Icon { name: "clipboard" }
                        "Paste"
                    }
                    button {
                        id: "clearMetadataBtn",
                        class: "metadata-btn secondary",
                        disabled: locked,
                        opacity,
                        cursor: btn_cursor,
                        onclick: move |_| clear(ui),
                        Icon { name: "trash-2" }
                        "Clear"
                    }
                    button {
                        id: "copyMetadataBtn",
                        class: "metadata-btn secondary",
                        opacity: "1",
                        cursor: "pointer",
                        onclick: move |_| copy(ui),
                        Icon { name: "copy" }
                        "Copy"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_inputs_keep_only_numbers() {
        for ok in [
            "7",
            "-1",
            "0.5",
            ".5",
            "1e3",
            "2E-2",
            "12345678901234567890",
        ] {
            assert!(valid_number(ok), "{ok}");
        }
        for bad in ["", "abc", "1.", "+1", "1e", "--1", "1.2.3", " 7"] {
            assert!(!valid_number(bad), "{bad}");
        }
    }

    #[test]
    fn shown_drops_what_the_inputs_cannot_hold() {
        let mut f = meta::empty();
        f.insert("seed".into(), "abc".into());
        f.insert("sampler".into(), "euler a".into());
        f.insert("scheduler".into(), "karras".into());
        f.insert("checkpoint".into(), "x".into());
        let s = shown(&f);
        assert_eq!(s["seed"], "");
        assert_eq!(s["sampler"], "", "options match case");
        assert_eq!(s["scheduler"], "karras");
        assert_eq!(s["checkpoint"], "x");
    }
}
