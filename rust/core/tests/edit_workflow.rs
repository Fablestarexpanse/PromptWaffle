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
