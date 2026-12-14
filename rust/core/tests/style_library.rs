use pw_core::{comfy::{SeedMode, StyleSetup}, style_library as lib};
use serde_json::json;

fn setup() -> StyleSetup {
    let nodes = json!({
        "5": {"class_type": "PrimitiveStringMultiline", "inputs": {"value": ""}, "_meta": {"title": "Prompt"}},
        "6": {"class_type": "CLIPTextEncode", "inputs": {"text": ["5", 0], "clip": ["2", 0]}},
        "8": {"class_type": "KSampler", "inputs": {"seed": 7}},
    });
    StyleSetup { nodes: nodes.as_object().unwrap().clone(), target: Some(("5".into(), "value".into())), name: Some("Anima".into()), seed: 7, seed_mode: SeedMode::Random }
}

fn png() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 8, image::Rgb([9, 9, 9])).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[test]
fn a_style_saves_exports_imports_and_comes_back_from_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    assert!(lib::save(data, "  ", "x", &setup(), None).is_err());
    let id = lib::save(data, "Ink cats", "bold ink, flat colours", &setup(), Some(&png())).unwrap();
    assert!(lib::cover(data, &id).is_some());
    let file = data.join("ink.png");
    lib::export(data, &id, &file).unwrap();
    // Still a picture, with the style inside.
    assert_eq!(image::open(&file).unwrap().width(), 8);
    let copy = lib::import(data, &file).unwrap();
    let all = lib::styles(data);
    assert_eq!(all.len(), 2);
    let imported = all.iter().find(|s| s.id == copy).unwrap();
    assert_eq!((imported.name.as_str(), imported.prompt.as_str(), &imported.setup), ("Ink cats", "bold ink, flat colours", &setup()));
    lib::delete(data, &id, "Ink cats").unwrap();
    assert_eq!(lib::styles(data).len(), 1);
    let bin = lib::deleted(data);
    assert_eq!((bin.len(), bin[0].kind), (1, pw_core::comic::TrashKind::Style));
    lib::restore(data, &bin[0].id).unwrap();
    assert_eq!(lib::styles(data).len(), 2);
    assert!(lib::delete(data, "../x", "x").is_err());
    assert!(lib::rename(data, &id, " ").is_err());
    lib::rename(data, &id, "  Ink cats, flat ").unwrap();
    let renamed = lib::styles(data).into_iter().find(|s| s.id == id).unwrap();
    assert_eq!((renamed.name.as_str(), renamed.prompt.as_str()), ("Ink cats, flat", "bold ink, flat colours"));
}

#[test]
fn a_comfyui_picture_imports_with_its_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    // As ComfyUI saves: the API graph in a tEXt chunk called "prompt".
    let graph = json!({
        "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "a cat in ink, flat colours", "clip": ["2", 0]}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry", "clip": ["2", 0]}},
        "8": {"class_type": "KSampler", "inputs": {"seed": 99}},
    });
    let mut picture = png();
    let end = picture.len() - 12;
    let mut body = b"prompt\0".to_vec();
    body.extend_from_slice(graph.to_string().as_bytes());
    let mut chunk = (body.len() as u32).to_be_bytes().to_vec();
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(&body);
    let mut crc = crc32fast::Hasher::new();
    crc.update(b"tEXt");
    crc.update(&body);
    chunk.extend_from_slice(&crc.finalize().to_be_bytes());
    picture.splice(end..end, chunk);
    let file = data.join("ComfyUI_00001_.png");
    std::fs::write(&file, &picture).unwrap();
    let id = lib::import(data, &file).unwrap();
    let style = lib::styles(data).into_iter().find(|s| s.id == id).unwrap();
    assert_eq!((style.name.as_str(), style.prompt.as_str(), style.setup.seed), ("ComfyUI_00001_", "a cat in ink, flat colours", 99));
    assert_eq!(style.setup.target, Some(("3".into(), "text".into())));
    // A picture without either chunk says so.
    let plain = data.join("plain.png");
    std::fs::write(&plain, png()).unwrap();
    assert!(lib::import(data, &plain).unwrap_err().contains("no style"));
}

