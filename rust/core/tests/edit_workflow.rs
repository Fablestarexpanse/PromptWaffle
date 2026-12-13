use pw_core::comfy::{EditMask, EditWorkflow};
use serde_json::{json, Map, Value};

fn wf(v: Value) -> EditWorkflow {
    EditWorkflow { id: "a".into(), name: "x".into(), nodes: v.as_object().unwrap().clone() }
}

#[test]
fn finds_mask_node_alpha_or_none() {
    let node = wf(json!({
        "1": {"class_type": "LoadImage", "inputs": {"image": "a.png"}},
        "2": {"class_type": "LoadImageMask", "inputs": {"image": "m.png", "channel": "alpha"}},
        "3": {"class_type": "CLIPTextEncode", "inputs": {"text": "x", "clip": ["9", 0]}},
        "4": {"class_type": "KSampler", "inputs": {"positive": ["3", 0], "seed": 1, "denoise": 0.5}},
        "5": {"class_type": "SaveImage", "inputs": {"images": ["4", 0]}}
    }));
    assert_eq!(node.mask(), Some(EditMask::Node("2")));
    let filled: Map<String, Value> = node.filled("crop.png", Some("mask.png"), None, "a duck", 7, 0.8).unwrap();
    assert_eq!(filled["1"]["inputs"]["image"], "crop.png");
    assert_eq!(filled["2"]["inputs"]["image"], "mask.png");
    assert_eq!(filled["2"]["inputs"]["channel"], "red");
    assert_eq!(filled["3"]["inputs"]["text"], "a duck");
    assert_eq!(filled["4"]["inputs"]["seed"], 7);
    assert_eq!(filled["4"]["inputs"]["denoise"], 0.8);

    let alpha = wf(json!({
        "1": {"class_type": "LoadImage", "inputs": {"image": "a.png"}},
        "2": {"class_type": "SetLatentNoiseMask", "inputs": {"mask": ["1", 1]}},
        "5": {"class_type": "SaveImage", "inputs": {"images": ["2", 0]}}
    }));
    assert_eq!(alpha.mask(), Some(EditMask::Alpha));

    let instruct = wf(json!({
        "1": {"class_type": "LoadImage", "inputs": {"image": "a.png"}},
        "2": {"class_type": "VAEEncode", "inputs": {"pixels": ["1", 0]}},
        "5": {"class_type": "SaveImage", "inputs": {"images": ["2", 0]}}
    }));
    assert_eq!(instruct.mask(), None);
    assert!(instruct.problem().is_none());
    assert!(wf(json!({"1": {"class_type": "SaveImage", "inputs": {}}})).problem().is_some());
}

#[test]
fn picture_and_reference_are_told_apart_by_what_they_feed() {
    // The reference has the lower node number; the picture is the one encoded.
    let w = wf(json!({
        "3": {"class_type": "LoadImage", "inputs": {"image": "ref.png"}},
        "8": {"class_type": "LoadImage", "inputs": {"image": "page.png"}},
        "10": {"class_type": "VAEEncode", "inputs": {"pixels": ["8", 0]}},
        "11": {"class_type": "TextEncodeQwenImageEditPlus", "inputs": {"image1": ["8", 0], "image2": ["3", 0]}},
        "12": {"class_type": "SaveImage", "inputs": {"images": ["10", 0]}}
    }));
    assert_eq!(w.picture(), Some("8"));
    assert_eq!(w.reference(), Some("3"));

    // Inpaint through the picture's transparency: its MASK output marks it.
    let alpha = wf(json!({
        "1": {"class_type": "LoadImage", "inputs": {"image": "other.png"}},
        "2": {"class_type": "LoadImage", "inputs": {"image": "page.png"}},
        "4": {"class_type": "SetLatentNoiseMask", "inputs": {"mask": ["2", 1]}},
        "5": {"class_type": "SaveImage", "inputs": {"images": ["4", 0]}}
    }));
    assert_eq!(alpha.picture(), Some("2"));
    assert_eq!(alpha.reference(), Some("1"));

    // Nothing tells them apart: the first is the picture, as before.
    let plain = wf(json!({
        "1": {"class_type": "LoadImage", "inputs": {"image": "a.png"}},
        "2": {"class_type": "LoadImage", "inputs": {"image": "b.png"}},
        "5": {"class_type": "SaveImage", "inputs": {"images": ["1", 0]}}
    }));
    assert_eq!((plain.picture(), plain.reference()), (Some("1"), Some("2")));
}

#[test]
fn a_seed_fed_from_its_own_node_is_changed_too() {
    let mut nodes = json!({
        "4": {"class_type": "KSampler", "inputs": {"seed": ["9", 0], "denoise": 1.0}},
        "6": {"class_type": "RandomNoise", "inputs": {"noise_seed": 5}},
        "9": {"class_type": "PrimitiveInt", "inputs": {"value": 123}}
    }).as_object().unwrap().clone();
    EditWorkflow::reseed(&mut nodes, 77);
    assert_eq!(nodes["4"]["inputs"]["seed"], json!(["9", 0]));
    assert_eq!(nodes["6"]["inputs"]["noise_seed"], 77);
    assert_eq!(nodes["9"]["inputs"]["value"], 77);
}
