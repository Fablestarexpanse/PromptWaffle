//! The model families Edit can redraw a selection with. Each family loads
//! the same way in ComfyUI (a diffusion model, a text encoder of its own
//! type, a VAE) and differs in settings, so one graph serves them all.
//! Settings are from the ComfyUI helper's model guidance (2026-12-12);
//! `tested` says which were run in Edit.

use serde_json::{json, Map, Value};

pub struct Family {
    pub name: &'static str,
    /// Lowercase pieces of a model file's name that mark the family.
    patterns: &'static [&'static str],
    /// Text encoder files, most wanted first, and the encoder's type.
    clip: &'static [&'static str],
    clip_type: &'static str,
    vae: &'static [&'static str],
    steps: u32,
    cfg: f64,
    sampler: &'static str,
    scheduler: &'static str,
    /// ModelSamplingAuraFlow shift, where the family's own workflow sets one.
    shift: Option<f64>,
    /// A negative prompt; None feeds the prompt through ConditioningZeroOut
    /// (distilled models run at CFG 1, where a negative does nothing).
    negative: Option<&'static str>,
    /// Put in front of the prompt.
    prefix: &'static str,
    /// Whether the Krea 2 Guide (control LoRA) fits.
    pub guide: bool,
}

/// Checked in this order: a MOSS file whose name also says Krea is MOSS.
pub const FAMILIES: &[Family] = &[
    Family { name: "MOSS", patterns: &["moss"], clip: &["qwen35formossimage"], clip_type: "moss_image",
        vae: &["flux2-vae_small", "flux2-vae"], steps: 30, cfg: 3.0, sampler: "dpmpp_2m_sde", scheduler: "beta",
        shift: None, negative: Some(""), prefix: "", guide: false },
    Family { name: "Krea 2", patterns: &["krea2", "krea 2"], clip: &["qwen3vl_4b_fp8", "qwen3vl_4b"], clip_type: "krea2",
        vae: &["qwen_image_vae"], steps: 8, cfg: 1.0, sampler: "euler", scheduler: "simple",
        shift: None, negative: None, prefix: "", guide: true },
    Family { name: "Qwen Image 2.1", patterns: &["qwen_image_2.1", "qwen-image-2.1"], clip: &["qwen3vl_8b_int8", "qwen3vl_8b_bf16", "qwen3vl_8b"], clip_type: "qwen_image",
        vae: &["qwen_image_2.1_vae"], steps: 20, cfg: 1.0, sampler: "euler", scheduler: "simple",
        shift: None, negative: None, prefix: "", guide: false },
    Family { name: "Flux 3 Klein", patterns: &["flux3", "flux_3"], clip: &["qwen3vl_4b_bf16", "qwen3vl_4b_int8", "qwen3vl_4b"], clip_type: "flux3",
        vae: &["flux2-vae.safetensors", "flux2-vae"], steps: 16, cfg: 1.0, sampler: "euler", scheduler: "simple",
        shift: None, negative: None, prefix: "", guide: false },
    Family { name: "Anima", patterns: &["anima"], clip: &["qwen_3_06b_base"], clip_type: "stable_diffusion",
        vae: &["qwen_image_vae"], steps: 30, cfg: 4.0, sampler: "er_sde", scheduler: "simple",
        shift: Some(3.0), negative: Some("worst quality, low quality, score_1, score_2, score_3, blurry, jpeg artifacts"),
        prefix: "masterpiece, best quality, score_7, safe, ", guide: false },
    Family { name: "H3 Image", patterns: &["minimax_h3_image_pruned"], clip: &["qwen3vl_32b_minimax_h3_int8", "qwen3vl_32b_minimax_h3"], clip_type: "minimax",
        vae: &["minimax_h3_image_vae"], steps: 6, cfg: 1.0, sampler: "euler", scheduler: "simple",
        shift: None, negative: None, prefix: "", guide: false },
    Family { name: "FIBO 2", patterns: &["fibo2_dev"], clip: &["qwen3vl_4b_bf16", "qwen3vl_4b"], clip_type: "fibo2",
        vae: &["flux2-vae.safetensors", "flux2-vae"], steps: 20, cfg: 5.0, sampler: "euler", scheduler: "simple",
        shift: None, negative: Some(""), prefix: "", guide: false },
];

/// The base Krea 2 Turbo file, as ComfyUI's own template names it, and so
/// the default. Missing, Edit takes the first Krea 2 ComfyUI has.
pub const DEFAULT_FILE: &str = "krea2_turbo_fp8_scaled.safetensors";

fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase()
}

pub fn family_of(file: &str) -> Option<&'static Family> {
    let name = file_name(file);
    FAMILIES.iter().find(|f| f.patterns.iter().any(|p| name.contains(p)))
}

fn turbo(file: &str) -> bool {
    file_name(file).contains("turbo")
}

fn listed(address: &str, class: &str, input: &str) -> Result<Vec<String>, String> {
    let info = crate::generate::get_json(address, &format!("/object_info/{class}"))
        .map_err(|_| "ComfyUI did not answer. Is it running?".to_string())?;
    let field = &info[class]["input"]["required"][input];
    let list = field[0].as_array().or_else(|| field[1]["options"].as_array());
    Ok(list.into_iter().flatten().filter_map(Value::as_str).map(String::from).collect())
}

/// Listed by `installed` for the FIBO 2 Edit files, which follow an
/// instruction (like Ideogram 4.6) rather than redraw a selection.
pub const INSTRUCT_FIBO: &str = "FIBO 2 Edit";

/// The diffusion models ComfyUI has that Edit can redraw with, by family,
/// Krea 2 first, plus FIBO 2 Edit files under `INSTRUCT_FIBO`.
pub fn installed(address: &str) -> Result<Vec<(&'static str, String)>, String> {
    let files = listed(address, "UNETLoader", "unet_name")?;
    let mut out: Vec<(&'static str, String)> = files.into_iter()
        .filter_map(|f| match family_of(&f) {
            Some(fam) => Some((fam.name, f)),
            None if file_name(&f).contains("fibo2_edit") => Some((INSTRUCT_FIBO, f)),
            None => None,
        })
        .collect();
    // Krea 2, the default, first; the rest in table order.
    let rank = |name: &str| if name == "Krea 2" { 0 } else { 1 + FAMILIES.iter().position(|f| f.name == name).unwrap_or(usize::MAX - 1) };
    out.sort_by(|a, b| rank(a.0).cmp(&rank(b.0)).then(file_name(&a.1).cmp(&file_name(&b.1))));
    Ok(out)
}

/// The inpaint graph for `file`, with the same node ids as the bundled
/// Krea 2 one (5 prompt, 7 picture, 8 mask, 9 encode, 11 sampler), so
/// Detail's upscale and the Guide fit into it the same way.
pub fn graph(address: &str, file: &str) -> Result<Value, String> {
    let family = family_of(file).ok_or_else(|| {
        let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
        format!("{name} is not a model Edit can redraw with. Pick another in the Model list.")
    })?;
    let (clip, vae) = parts(address, family)?;
    let (steps, cfg, sampler) = sampling(family, file);
    let mut g = Map::new();
    g.insert("1".into(), json!({"class_type": "UNETLoader", "inputs": {"unet_name": file, "weight_dtype": "default"}}));
    g.insert("2".into(), json!({"class_type": "CLIPLoader", "inputs": {"clip_name": clip, "type": family.clip_type, "device": "default"}}));
    g.insert("3".into(), json!({"class_type": "VAELoader", "inputs": {"vae_name": vae}}));
    let model = match family.shift {
        Some(shift) => {
            g.insert("14".into(), json!({"class_type": "ModelSamplingAuraFlow", "inputs": {"model": ["1", 0], "shift": shift}}));
            json!(["14", 0])
        }
        None => json!(["1", 0]),
    };
    g.insert("4".into(), json!({"class_type": "DifferentialDiffusion", "inputs": {"model": model}}));
    g.insert("5".into(), json!({"class_type": "CLIPTextEncode", "inputs": {"clip": ["2", 0], "text": ""}}));
    // As art_graph: real CFG needs a real negative; a zeroed one turned
    // Krea 2 Raw's Fix, Extend and Live into speckled noise.
    match (cfg > 1.0).then(|| family.negative.unwrap_or("")) {
        Some(text) => g.insert("6".into(), json!({"class_type": "CLIPTextEncode", "inputs": {"clip": ["2", 0], "text": text}})),
        None => g.insert("6".into(), json!({"class_type": "ConditioningZeroOut", "inputs": {"conditioning": ["5", 0]}})),
    };
    g.insert("7".into(), json!({"class_type": "LoadImage", "inputs": {"image": ""}}));
    g.insert("8".into(), json!({"class_type": "LoadImageMask", "inputs": {"image": "", "channel": "red"}}));
    g.insert("9".into(), json!({"class_type": "VAEEncode", "inputs": {"pixels": ["7", 0], "vae": ["3", 0]}}));
    g.insert("10".into(), json!({"class_type": "SetLatentNoiseMask", "inputs": {"samples": ["9", 0], "mask": ["8", 0]}}));
    g.insert("11".into(), json!({"class_type": "KSampler", "inputs": {"model": ["4", 0], "seed": 0, "steps": steps, "cfg": cfg,
        "sampler_name": sampler, "scheduler": family.scheduler,
        "positive": ["5", 0], "negative": ["6", 0], "latent_image": ["10", 0], "denoise": 1.0}}));
    g.insert("12".into(), json!({"class_type": "VAEDecode", "inputs": {"samples": ["11", 0], "vae": ["3", 0]}}));
    g.insert("13".into(), json!({"class_type": "SaveImage", "inputs": {"images": ["12", 0], "filename_prefix": "promptwaffle/edit"}}));
    Ok(Value::Object(g))
}

/// The text encoder and VAE ComfyUI has for `family`, most wanted first.
fn parts(address: &str, family: &Family) -> Result<(String, String), String> {
    let pick = |class: &str, input: &str, wanted: &[&str]| -> Result<String, String> {
        let have = listed(address, class, input)?;
        wanted.iter()
            .find_map(|w| have.iter().find(|h| file_name(h).contains(w)))
            .cloned()
            .ok_or_else(|| format!("{} needs a {} ComfyUI does not have ({}).", family.name,
                if class == "VAELoader" { "VAE" } else { "text encoder" }, wanted[0]))
    };
    Ok((pick("CLIPLoader", "clip_name", family.clip)?, pick("VAELoader", "vae_name", family.vae)?))
}

/// Steps, CFG and sampler for `file`: a turbo build of a family with real
/// CFG runs like the distilled ones, and Krea 2 Raw, the undistilled base,
/// needs real CFG (at 8 steps and CFG 1 it comes out a pale sketch).
fn sampling(family: &Family, file: &str) -> (u32, f64, &'static str) {
    if turbo(file) && family.cfg > 1.0 {
        (10, 1.0, "euler")
    } else if family.name == "Krea 2" && file_name(file).contains("krea2_raw") {
        (28, 3.5, "euler")
    } else {
        (family.steps, family.cfg, family.sampler)
    }
}

/// A plain text-to-image graph for `file`, laid out as the bundled art
/// workflows are (5 the prompt, 30 and 31 the width and height), so Style
/// Lab's prompt, size, seed and LoRA tools work on it as on those.
pub fn art_graph(address: &str, file: &str) -> Result<Map<String, Value>, String> {
    let family = family_of(file).ok_or_else(|| format!("{} is not a model PromptWaffle knows how to run.", file_name(file)))?;
    let (clip, vae) = parts(address, family)?;
    let (steps, cfg, sampler) = sampling(family, file);
    // A 2:3 page at the size each family was trained for.
    let (width, height) = match family.name {
        "Krea 2" | "FIBO 2" => (832, 1248),
        "Anima" => (896, 1344),
        "Qwen Image 2.1" => (1344, 2016),
        "H3 Image" => (2048, 3072),
        _ => (1024, 1536),
    };
    // Families decoded with the Flux 2 VAE take its own empty canvas.
    let latent = if family.vae[0].starts_with("flux2") { "EmptyFlux2LatentImage" } else { "EmptyLatentImage" };
    let mut g = Map::new();
    g.insert("1".into(), json!({"class_type": "UNETLoader", "inputs": {"unet_name": file, "weight_dtype": "default"}}));
    g.insert("2".into(), json!({"class_type": "CLIPLoader", "inputs": {"clip_name": clip, "type": family.clip_type, "device": "default"}}));
    g.insert("3".into(), json!({"class_type": "VAELoader", "inputs": {"vae_name": vae}}));
    g.insert("5".into(), json!({"class_type": "PrimitiveStringMultiline", "inputs": {"value": ""}, "_meta": {"title": "Prompt"}}));
    let text = if family.prefix.is_empty() {
        json!(["5", 0])
    } else {
        g.insert("11".into(), json!({"class_type": "StringConcatenate", "inputs": {"string_a": family.prefix, "string_b": ["5", 0], "delimiter": ""}, "_meta": {"title": "Quality words"}}));
        json!(["11", 0])
    };
    g.insert("6".into(), json!({"class_type": "CLIPTextEncode", "inputs": {"clip": ["2", 0], "text": text}}));
    // Real CFG needs a real negative: a zeroed one burns Krea 2 Raw to a
    // speckled sketch.
    match (cfg > 1.0).then(|| family.negative.unwrap_or("")) {
        Some(words) => g.insert("7".into(), json!({"class_type": "CLIPTextEncode", "inputs": {"clip": ["2", 0], "text": words}, "_meta": {"title": "Negative prompt"}})),
        None => g.insert("7".into(), json!({"class_type": "ConditioningZeroOut", "inputs": {"conditioning": ["6", 0]}})),
    };
    let model = match family.shift {
        Some(shift) => {
            g.insert("10".into(), json!({"class_type": "ModelSamplingAuraFlow", "inputs": {"model": ["1", 0], "shift": shift}}));
            json!(["10", 0])
        }
        None => json!(["1", 0]),
    };
    g.insert("30".into(), json!({"class_type": "PrimitiveInt", "inputs": {"value": width}, "_meta": {"title": "Page width"}}));
    g.insert("31".into(), json!({"class_type": "PrimitiveInt", "inputs": {"value": height}, "_meta": {"title": "Page height"}}));
    g.insert("4".into(), json!({"class_type": latent, "inputs": {"width": ["30", 0], "height": ["31", 0], "batch_size": 1}}));
    g.insert("8".into(), json!({"class_type": "KSampler", "inputs": {"model": model, "seed": 0, "steps": steps, "cfg": cfg,
        "sampler_name": sampler, "scheduler": family.scheduler,
        "positive": ["6", 0], "negative": ["7", 0], "latent_image": ["4", 0], "denoise": 1.0}}));
    g.insert("9".into(), json!({"class_type": "VAEDecode", "inputs": {"samples": ["8", 0], "vae": ["3", 0]}}));
    g.insert("18".into(), json!({"class_type": "SaveImage", "inputs": {"images": ["9", 0], "filename_prefix": "promptwaffle_comic"}}));
    Ok(g)
}

/// Put the family's prefix in front of what is said to the model.
pub fn words(file: &str, text: &str) -> String {
    match family_of(file) {
        Some(f) if !f.prefix.is_empty() => format!("{}{text}", f.prefix),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_are_told_apart() {
        assert_eq!(family_of("moss\\moss_image_sft_int8_convrot.safetensors").unwrap().name, "MOSS");
        assert_eq!(family_of("moss_krea2_merge.safetensors").unwrap().name, "MOSS");
        assert_eq!(family_of("Krea2\\krea2_raw_int8_convrot.safetensors").unwrap().name, "Krea 2");
        assert_eq!(family_of(DEFAULT_FILE).unwrap().name, "Krea 2");
        assert_eq!(family_of("Qwen\\qwen_image_2.1_int8_convrot.safetensors").unwrap().name, "Qwen Image 2.1");
        assert_eq!(family_of("anima-base.safetensors").unwrap().name, "Anima");
        assert_eq!(family_of("H3\\minimax_h3_image_pruned_int8_convrot.safetensors").unwrap().name, "H3 Image");
        // Video, music and the instruction-edit FIBO are not for redrawing a selection.
        assert!(family_of("H3\\minimax_h3_ref2va_pruned_fp8_scaled.safetensors").is_none());
        assert!(family_of("Fibo2\\fibo2_edit_turbo_int8_convrot.safetensors").is_none());
        assert!(family_of("ideogram_4.6_bf16.safetensors").is_none());
    }

    #[test]
    fn krea_2_raw_runs_with_real_cfg() {
        let krea = family_of("Krea2\\krea2_raw_int8_convrot.safetensors").unwrap();
        assert_eq!(sampling(krea, "Krea2\\krea2_raw_int8_convrot.safetensors"), (28, 3.5, "euler"));
        assert_eq!(sampling(krea, DEFAULT_FILE), (8, 1.0, "euler"));
    }
}

