//! The Generate panel's workflow handling: where the prompt goes, what is
//! queued, and what a run's history entry means.

use pw_core::comfy::{
    base, default_target, feed, is_workflow, prepare, refusal, run_state, targets, view_url,
    workflow_from_history, Image, Run, SeedMode, Settings,
};

#[test]
fn lettering_workflow_requires_an_explicit_image_choice_when_there_are_multiple() {
    use pw_core::comfy::{load_lettering_workflow, put_input_image, save_lettering_workflow, LetteringWorkflow};
    let data = tempfile::tempdir().unwrap();
    let mut workflow = serde_json::json!({
        "2": {"class_type":"TextEncodeFibo2", "inputs":{"prompt":"Old prompt","image_1":["8",0]}},
        "8": {"class_type":"LoadImage", "inputs":{"image":"old.png"}, "_meta":{"title":"Page"}},
        "11": {"class_type":"LoadImage", "inputs":{"image":"reference.png"}},
        "12": {"class_type":"PreviewImage", "inputs":{"images":["8",0]}},
    }).as_object().unwrap().clone();
    let mut edit = LetteringWorkflow::new(workflow.clone(), Some("FIBO2 edit".into()));
    assert!(edit.image_target().is_none());
    assert_eq!(edit.prompt_target().unwrap().node, "2");
    edit.image_node = Some("8".into());
    assert_eq!(edit.image_target().unwrap().label, "Page (node 8)");
    save_lettering_workflow(data.path(), &edit).unwrap();
    assert_eq!(load_lettering_workflow(data.path()), Some(edit));

    assert!(put_input_image(&mut workflow, "8", "promptwaffle/comics/new.png"));
    assert!(!put_input_image(&mut workflow, "12", "other.png"));
    assert_eq!(workflow["8"]["inputs"]["image"], "promptwaffle/comics/new.png");
    assert_eq!(workflow["11"]["inputs"]["image"], "reference.png");

    workflow["2"]["inputs"]["prompt"] = serde_json::json!(["13",0]);
    workflow.insert("12".into(), serde_json::json!({"class_type":"PrimitiveStringMultiline", "inputs":{"value":"System instructions"}, "_meta":{"title":"String (System Prompt VGL)"}}));
    workflow.insert("13".into(), serde_json::json!({"class_type":"PrimitiveStringMultiline", "inputs":{"value":"User instructions"}, "_meta":{"title":"String (User Prompt)"}}));
    let edit = LetteringWorkflow::new(workflow, None);
    assert_eq!(edit.prompt_target().unwrap().node, "13");
}
use serde_json::{json, Map, Value};

fn workflow() -> Map<String, Value> {
    json!({
        "3": {"class_type": "KSampler", "inputs": {"seed": 5, "steps": 20, "positive": ["11", 0], "negative": ["7", 0]}},
        "4": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": "model.safetensors"}},
        "6": {"class_type": "PrimitiveStringMultiline", "_meta": {"title": "My prompt"}, "inputs": {"value": "a cat"}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry", "clip": ["4", 1]}},
        "11": {"class_type": "CLIPTextEncode", "inputs": {"text": ["6", 0], "clip": ["4", 1]}},
        "20": {"class_type": "RandomNoise", "inputs": {"noise_seed": 9}}
    })
    .as_object()
    .unwrap()
    .clone()
}

#[test]
fn text_inputs_are_listed_and_the_positive_one_is_the_default() {
    let w = workflow();
    let all = targets(&w);
    let ids: Vec<(&str, &str)> = all.iter().map(|t| (t.node.as_str(), t.input.as_str())).collect();
    // Node 11's text is a link, not text; the checkpoint name is not a prompt.
    assert_eq!(ids, [("6", "value"), ("7", "text")]);
    assert_eq!(all[0].label, "My prompt (PrimitiveStringMultiline, node 6)");
    assert_eq!(all[1].label, "CLIPTextEncode, node 7");
    // The sampler's positive input leads through node 11 to node 6.
    assert_eq!(default_target(&w).unwrap().node, "6");
}

#[test]
fn prepare_writes_the_prompt_and_a_new_seed() {
    let w = workflow();
    let t = default_target(&w).unwrap();
    let out = prepare(&w, &t, "a dog, studio light", Some(42)).unwrap();
    assert_eq!(out["6"]["inputs"]["value"], "a dog, studio light");
    assert_eq!(out["3"]["inputs"]["seed"], 42);
    assert_eq!(out["20"]["inputs"]["noise_seed"], 42);
    assert_eq!(out["7"]["inputs"]["text"], "blurry");
    // Seeds stay as they are when a new one is not wanted.
    let kept = prepare(&w, &t, "x", None).unwrap();
    assert_eq!(kept["3"]["inputs"]["seed"], 5);
    // A seed past what a JSON number holds exactly is folded into range.
    let big = prepare(&w, &t, "x", Some(u64::MAX)).unwrap();
    assert!(big["3"]["inputs"]["seed"].as_u64().unwrap() < 1 << 32);
    // A wildcard node runs on populated_text: it gets the prompt too.
    let mut w = workflow();
    w.insert("4".into(), json!({"class_type": "ImpactWildcardProcessor", "inputs": {"wildcard_text": "old", "populated_text": "old"}}));
    let t = targets(&w).into_iter().find(|t| t.input == "wildcard_text").unwrap();
    let out = prepare(&w, &t, "new", None).unwrap();
    assert_eq!(out["4"]["inputs"]["wildcard_text"], "new");
    assert_eq!(out["4"]["inputs"]["populated_text"], "new");
}

#[test]
fn prepare_refuses_a_target_the_workflow_does_not_have() {
    let w = workflow();
    let mut t = default_target(&w).unwrap();
    t.node = "99".into();
    assert_eq!(prepare(&w, &t, "x", None), None);
    // A linked input is not a place for text either.
    t.node = "11".into();
    t.input = "text".into();
    assert_eq!(prepare(&w, &t, "x", None), None);
}

#[test]
fn only_api_format_counts_as_a_workflow() {
    assert!(is_workflow(&workflow()));
    let editor = json!({"nodes": [], "links": [], "version": 0.4});
    assert!(!is_workflow(editor.as_object().unwrap()));
    assert!(!is_workflow(&Map::new()));
    let history = json!({"abc": {"prompt": [1, "abc", workflow(), {}, []]}});
    assert_eq!(workflow_from_history(&history), Some(workflow()));
    assert_eq!(workflow_from_history(&json!({})), None);
}

#[test]
fn history_says_pending_done_or_failed() {
    assert_eq!(run_state(&json!({}), "id"), Run::Pending);
    let done = json!({"id": {
        "status": {"status_str": "success", "completed": true},
        "outputs": {
            "49": {"images": [{"filename": "tmp.png", "subfolder": "", "type": "temp"}]},
            "9": {"images": [{"filename": "out 1.png", "subfolder": "a/b", "type": "output"}]},
            "35": {"text": ["hello"]}
        }
    }});
    let Run::Done(images) = run_state(&done, "id") else { panic!("not done") };
    // A saved picture: the previews are left out.
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].filename, "out 1.png");
    // No saved picture: the previews are what there is.
    let preview = json!({"id": {
        "status": {"status_str": "success", "completed": true},
        "outputs": {"49": {"images": [{"filename": "tmp.png", "subfolder": "", "type": "temp"}]}}
    }});
    let Run::Done(images) = run_state(&preview, "id") else { panic!("not done") };
    assert_eq!(images[0].kind, "temp");
    let failed = json!({"id": {"status": {"status_str": "error", "completed": false, "messages": [
        ["execution_start", {}],
        ["execution_error", {"exception_message": "CUDA out of memory\n"}]
    ]}}});
    assert_eq!(run_state(&failed, "id"), Run::Failed("CUDA out of memory".into()));
}

#[test]
fn refusals_and_addresses_read_plainly() {
    let answer = json!({
        "error": {"message": "Prompt outputs failed validation"},
        "node_errors": {"4": {"class_type": "CheckpointLoaderSimple", "errors": [{"message": "Value not in list", "details": "ckpt_name: 'x' not in list"}]}}
    });
    assert_eq!(
        refusal(&answer),
        "Prompt outputs failed validation: CheckpointLoaderSimple: Value not in list (ckpt_name: 'x' not in list)"
    );
    assert_eq!(refusal(&json!({})), "ComfyUI refused the workflow");
    assert_eq!(base("127.0.0.1:8188/"), "http://127.0.0.1:8188");
    assert_eq!(base(" https://box:1/ "), "https://box:1");
    let image = Image { filename: "out 1.png".into(), subfolder: "a/b".into(), kind: "output".into() };
    assert_eq!(
        view_url("127.0.0.1:8188", &image),
        "http://127.0.0.1:8188/view?filename=out%201.png&subfolder=a%2Fb&type=output"
    );
}

#[test]
fn settings_round_trip_and_default_when_missing() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Settings::load(dir.path()), Settings::default());
    let s = Settings {
        address: "http://box:9000".into(),
        target: Some(("6".into(), "value".into())),
        workflow_name: Some("Last Ferry Moss".into()),
        seed: 77,
        seed_mode: SeedMode::Back,
    };
    s.save(dir.path()).unwrap();
    assert_eq!(Settings::load(dir.path()), s);
    // The older file had only "newSeed": off meant the seed stays.
    std::fs::write(dir.path().join("comfyui/generate.json"), r#"{"newSeed": false}"#).unwrap();
    assert_eq!(Settings::load(dir.path()).seed_mode, SeedMode::Hold);
    assert_eq!(Settings::load(dir.path()).workflow_name, None);
}

#[test]
fn the_seed_holds_steps_or_is_drawn_again_after_a_run() {
    assert_eq!(SeedMode::Hold.next(5, 99), 5);
    assert_eq!(SeedMode::Random.next(5, 99), 99);
    assert_eq!(SeedMode::Forward.next(5, 99), 6);
    assert_eq!(SeedMode::Back.next(5, 99), 4);
    // Both ends wrap, inside what ComfyUI is sent.
    let top = (1u64 << 32) - 1;
    assert_eq!(SeedMode::Back.next(0, 99), top);
    assert_eq!(SeedMode::Forward.next(top, 99), 0);
    assert_eq!(SeedMode::from_name("Forward"), Some(SeedMode::Forward));
    assert_eq!(SeedMode::from_name("x"), None);
}

#[test]
fn list_widget_values_are_wrapped_and_links_are_not() {
    let mut w = workflow();
    w.insert(
        "46".into(),
        json!({"class_type": "CreateBoundingBoxes", "inputs": {
            "width": ["3", 0],
            "editor_state": [{"x": 1}],
            "pair": ["not a node", 0],
            "empty": []
        }}),
    );
    let t = default_target(&w).unwrap();
    let out = prepare(&w, &t, "x", None).unwrap();
    let i = &out["46"]["inputs"];
    assert_eq!(i["width"], json!(["3", 0]));
    assert_eq!(i["editor_state"], json!({"__value__": [{"x": 1}]}));
    assert_eq!(i["pair"], json!({"__value__": ["not a node", 0]}));
    assert_eq!(i["empty"], json!({"__value__": []}));
    // Links elsewhere are untouched.
    assert_eq!(out["11"]["inputs"]["text"], json!(["6", 0]));
}

#[test]
fn the_prompt_node_is_fed_sections_and_is_the_default_target() {
    let parts = [
        ("blue sky".to_string(), "#112233".to_string(), false),
        ("at night".to_string(), "#445566".to_string(), true),
        ("red dress".to_string(), "#778899".to_string(), false),
    ];
    assert_eq!(
        feed(&parts),
        json!({"text": "blue sky at night,red dress", "sections": [
            {"text": "blue sky", "color": "#112233", "joined": false},
            {"text": "at night", "color": "#445566", "joined": true},
            {"text": "red dress", "color": "#778899", "joined": false}
        ]})
    );
    // Our own node wins over the one the sampler's positive input leads to.
    let mut w = workflow();
    w.insert("40".into(), json!({"class_type": "PromptWafflePrompt", "inputs": {"text": ""}}));
    let t = default_target(&w).unwrap();
    assert_eq!((t.node.as_str(), t.input.as_str()), ("40", "text"));
}
