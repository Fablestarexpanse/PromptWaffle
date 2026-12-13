//! The Generate panel's workflow handling: where the prompt goes, what is
//! queued, and what a run's history entry means.

use pw_core::comfy::{
    base, default_target, feed, in_queue, is_workflow, loads_moss, prepare, refusal, run_state, targets, view_url,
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
fn negative_prompt_requires_its_own_writable_branch() {
    use pw_core::comfy::{negative_target, put_prompt};

    let mut w = workflow();
    let positive = default_target(&w).unwrap();
    let negative = negative_target(&w, &positive).unwrap();
    assert_eq!(negative.node, "7");
    let mut sent = prepare(&w, &positive, "New art", Some(42)).unwrap();
    put_prompt(&mut sent, &negative, "lettering").unwrap();
    assert_eq!(sent["7"]["inputs"]["text"], "lettering");
    assert_eq!(sent["6"]["inputs"]["value"], "New art");
    assert_eq!(w["7"]["inputs"]["text"], "blurry");
    put_prompt(&mut sent, &negative, "").unwrap();
    assert_eq!(sent["7"]["inputs"]["text"], "");

    w["7"]["inputs"]["text"] = json!(["6", 0]);
    assert!(negative_target(&w, &positive).is_none());
    w["3"]["inputs"].as_object_mut().unwrap().remove("negative");
    assert!(negative_target(&w, &positive).is_none());
}

#[test]
fn flux_and_sd3_encoders_get_the_prompt_in_every_text_box() {
    use pw_core::comfy::{negative_target, put_prompt};
    // Flux: no sampler `positive`; the guider takes the conditioning.
    let flux = json!({
        "6": {"class_type": "CLIPTextEncodeFlux", "inputs": {"clip_l": "old", "t5xxl": "old", "guidance": 3.5, "clip": ["11", 0]}},
        "11": {"class_type": "DualCLIPLoader", "inputs": {"clip_name1": "clip_l.safetensors"}},
        "22": {"class_type": "BasicGuider", "inputs": {"conditioning": ["6", 0]}}
    }).as_object().unwrap().clone();
    let t = default_target(&flux).unwrap();
    assert_eq!(t.node, "6");
    let out = prepare(&flux, &t, "a castle", None).unwrap();
    assert_eq!(out["6"]["inputs"]["clip_l"], "a castle");
    assert_eq!(out["6"]["inputs"]["t5xxl"], "a castle");

    let sd3 = json!({
        "3": {"class_type": "KSampler", "inputs": {"seed": 1, "positive": ["6", 0], "negative": ["7", 0]}},
        "6": {"class_type": "CLIPTextEncodeSD3", "inputs": {"clip_l": "old", "clip_g": "old", "t5xxl": "old", "empty_padding": "none"}},
        "7": {"class_type": "CLIPTextEncodeSD3", "inputs": {"clip_l": "bad", "clip_g": "bad", "t5xxl": "bad", "empty_padding": "none"}}
    }).as_object().unwrap().clone();
    let t = default_target(&sd3).unwrap();
    assert_eq!(t.node, "6");
    let mut out = prepare(&sd3, &t, "a castle", None).unwrap();
    for input in ["clip_l", "clip_g", "t5xxl"] {
        assert_eq!(out["6"]["inputs"][input], "a castle");
        assert_eq!(out["7"]["inputs"][input], "bad");
    }
    // The negative encoder is one node, though it has three text boxes.
    let negative = negative_target(&sd3, &t).unwrap();
    assert_eq!(negative.node, "7");
    put_prompt(&mut out, &negative, "blurry").unwrap();
    for input in ["clip_l", "clip_g", "t5xxl"] {
        assert_eq!(out["7"]["inputs"][input], "blurry");
    }
}

#[test]
fn model_choices_are_read_in_both_forms_comfyui_gives() {
    use pw_core::comfy::choices;
    let older = json!({"UNETLoader": {"input": {"required": {
        "unet_name": [["flux/a.safetensors", "b.safetensors"]], "weight_dtype": [["default"]]
    }}}});
    assert_eq!(choices(&older, "UNETLoader", "unet_name"), ["flux/a.safetensors", "b.safetensors"]);
    let v3 = json!({"UNETLoader": {"input": {"required": {
        "unet_name": ["COMBO", {"options": ["krea/k.safetensors"], "multiselect": false}]
    }}}});
    assert_eq!(choices(&v3, "UNETLoader", "unet_name"), ["krea/k.safetensors"]);
    let optional = json!({"LoraLoader": {"input": {"optional": {"lora_name": [["x.safetensors"]]}}}});
    assert_eq!(choices(&optional, "LoraLoader", "lora_name"), ["x.safetensors"]);
    assert!(choices(&v3, "UNETLoader", "missing").is_empty());
    assert!(choices(&json!({}), "UNETLoader", "unet_name").is_empty());
}

#[test]
fn sdxl_text_l_keeps_words_of_its_own() {
    use pw_core::comfy::{put_prompt, Target};
    let target = Target { node: "6".into(), input: "text_g".into(), label: String::new() };
    let sdxl = |l: &str| json!({
        "6": {"class_type": "CLIPTextEncodeSDXL", "inputs": {"text_g": "a dog", "text_l": l, "width": 1024}}
    }).as_object().unwrap().clone();
    // The same text in both boxes: both get the new prompt.
    let mut w = sdxl("a dog");
    put_prompt(&mut w, &target, "a castle").unwrap();
    assert_eq!((w["6"]["inputs"]["text_g"].as_str(), w["6"]["inputs"]["text_l"].as_str()), (Some("a castle"), Some("a castle")));
    // An empty text_l is filled too.
    let mut w = sdxl("");
    put_prompt(&mut w, &target, "a castle").unwrap();
    assert_eq!(w["6"]["inputs"]["text_l"], "a castle");
    // A style line of its own stays.
    let mut w = sdxl("ink drawing, bold lines");
    put_prompt(&mut w, &target, "a castle").unwrap();
    assert_eq!(w["6"]["inputs"]["text_g"], "a castle");
    assert_eq!(w["6"]["inputs"]["text_l"], "ink drawing, bold lines");
}

#[test]
fn the_default_target_is_never_a_text_box_that_feeds_the_negative() {
    // The positive text is linked from a node the app does not know.
    let w = json!({
        "3": {"class_type": "KSampler", "inputs": {"positive": ["9", 0], "negative": ["7", 0]}},
        "7": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry"}},
        "9": {"class_type": "SomeoneElsesEncoder", "inputs": {"words": "a cat"}}
    }).as_object().unwrap().clone();
    assert_eq!(default_target(&w), None);
}

#[test]
fn paid_partner_nodes_are_found_by_object_info() {
    use pw_core::comfy::paid_nodes;
    let w = json!({
        "1": {"class_type": "FluxProUltraImageNode", "inputs": {"prompt": "x"}},
        "2": {"class_type": "OpenAIGPTImage1", "_meta": {"title": "GPT picture"}, "inputs": {"prompt": "x"}},
        "3": {"class_type": "KSampler", "inputs": {"seed": 1}},
        "4": {"class_type": "NotInstalled", "inputs": {}}
    }).as_object().unwrap().clone();
    let info = json!({
        "FluxProUltraImageNode": {"category": "api node/image/BFL"},
        "OpenAIGPTImage1": {"api_node": true, "category": "image"},
        "KSampler": {"api_node": false, "category": "sampling"}
    });
    assert_eq!(paid_nodes(&info, &w), ["FluxProUltraImageNode", "GPT picture (OpenAIGPTImage1)"]);
    assert!(paid_nodes(&info, &workflow()).is_empty());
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
fn canvas_size_follows_a_shared_resolution_source_without_breaking_links() {
    use pw_core::comfy::{CanvasSize, canvas_size, put_canvas_size};

    let mut w = workflow();
    w.insert("22".into(), json!({"class_type":"ResolutionMaster","inputs":{"width":1155,"height":1732,"auto_detect":false}}));
    w.insert("23".into(), json!({"class_type":"EmptyLatentImage","inputs":{"width":["22",0],"height":["22",1]}}));
    w.insert("47".into(), json!({"class_type":"MOSSImageLayoutPrompt","inputs":{"width":["22",0],"height":["22",1]}}));
    assert_eq!(canvas_size(&w), Some(CanvasSize { width: 1155, height: 1732 }));
    let size = CanvasSize { width: 512, height: 768 };
    put_canvas_size(&mut w, size).unwrap();
    assert_eq!(canvas_size(&w), Some(size));
    assert_eq!(w["23"]["inputs"]["height"], json!(["22",1]));
    assert_eq!(w["47"]["inputs"]["width"], json!(["22",0]));

    w["22"]["inputs"]["auto_detect"] = json!(true);
    assert!(put_canvas_size(&mut w, size).is_none());
    w["23"]["inputs"] = json!({"width":640,"height":896});
    assert_eq!(canvas_size(&w), Some(CanvasSize { width: 640, height: 896 }));
    w.insert("24".into(), json!({"class_type":"EmptyFlux2LatentImage","inputs":{"width":640,"height":896}}));
    assert!(canvas_size(&w).is_none());
}

#[test]
fn common_aspect_presets_scale_in_megapixel_steps() {
    use pw_core::comfy::CanvasSize;

    let standard = CanvasSize::for_preset((1, 1), 1).unwrap();
    assert_eq!(standard, CanvasSize { width: 1024, height: 1024 });
    for ratio in CanvasSize::ASPECT_PRESETS {
        let mut previous_area = 0;
        for mp in CanvasSize::MEGAPIXEL_PRESETS {
            let size = CanvasSize::for_preset(ratio, mp).unwrap();
            assert_eq!(size.preset_aspect(), Some(ratio));
            assert_eq!(size.preset_megapixels(), Some(mp));
            assert_eq!((size.width % 16, size.height % 16), (0, 0));
            assert!(size.width * size.height > previous_area);
            previous_area = size.width * size.height;
        }
    }
    assert_eq!(CanvasSize::for_preset((2, 3), 1).unwrap(), CanvasSize { width: 832, height: 1248 });
    assert!(CanvasSize::for_preset((16, 16384), 1).is_none());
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
        board_size: Some(pw_core::comfy::CanvasSize { width: 768, height: 1024 }),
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

#[test]
fn the_bundled_art_workflows_take_the_prompt_the_seed_and_the_page_size() {
    for graph in [include_str!("../../app/assets/ideogram46_art.json"), include_str!("../../app/assets/moss_art.json")] {
        let workflow: Map<String, Value> = serde_json::from_str(graph).unwrap();
        assert!(pw_core::comfy::is_workflow(&workflow));
        let target = pw_core::comfy::default_target(&workflow).unwrap();
        assert_eq!((target.node.as_str(), target.input.as_str()), ("5", "value"));
        assert_eq!(pw_core::comfy::canvas_size(&workflow), Some(pw_core::comfy::CanvasSize { width: 1024, height: 1536 }));
        let mut sized = workflow.clone();
        pw_core::comfy::put_canvas_size(&mut sized, pw_core::comfy::CanvasSize { width: 1536, height: 1024 }).unwrap();
        assert_eq!(sized["30"]["inputs"]["value"], 1536);
        let sent = pw_core::comfy::prepare(&workflow, &target, "a cat", Some(7)).unwrap();
        assert_eq!(sent["5"]["inputs"]["value"], "a cat");
        let seeds: Vec<&Value> = sent.values().flat_map(|n| ["seed", "noise_seed"].map(|k| &n["inputs"][k])).filter(|v| v.is_number()).collect();
        assert_eq!(seeds, [&serde_json::json!(7)]);
    }
    // Moss has a negative prompt of its own for the page to override.
    let moss: Map<String, Value> = serde_json::from_str(include_str!("../../app/assets/moss_art.json")).unwrap();
    let target = pw_core::comfy::default_target(&moss).unwrap();
    assert_eq!(pw_core::comfy::negative_target(&moss, &target).unwrap().node, "7");
}

#[test]
fn a_run_is_found_in_the_queue_running_or_waiting() {
    let queue = json!({
        "queue_running": [[3, "run-a", {}, {}, []]],
        "queue_pending": [[4, "run-b", {}, {}, []]],
    });
    assert!(in_queue(&queue, "run-a"));
    assert!(in_queue(&queue, "run-b"));
    assert!(!in_queue(&queue, "run-c"));
    // After a restart the queue is empty.
    assert!(!in_queue(&json!({"queue_running": [], "queue_pending": []}), "run-a"));
}

#[test]
fn a_moss_workflow_is_known_by_its_model_files() {
    let moss = json!({
        "1": {"class_type": "UNETLoader", "inputs": {"unet_name": "moss\\moss_image_sft_int8_convrot.safetensors"}},
        "2": {"class_type": "CLIPTextEncode", "inputs": {"text": "a cat", "clip": ["3", 0]}},
    });
    assert!(loads_moss(moss.as_object().unwrap()));
    let encoder = json!({"1": {"class_type": "CLIPLoader", "inputs": {"clip_name": "qwen35ForMossImage_v10_int8.safetensors"}}});
    assert!(loads_moss(encoder.as_object().unwrap()));
    // Another model, even with the word in its prompt, is not one.
    let other = json!({
        "1": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": "animaXL_v3.safetensors"}},
        "2": {"class_type": "CLIPTextEncode", "inputs": {"text": "moss on a stone", "clip": ["1", 1]}},
    });
    assert!(!loads_moss(other.as_object().unwrap()));
}

#[test]
fn style_lab_loras_keep_workflow_connections() {
    use pw_core::comfy::StyleSetup;
    let graph = serde_json::json!({
        "1": {"class_type": "CheckpointLoaderSimple", "inputs": {}},
        "4": {"class_type": "KSampler", "inputs": {"model": ["1", 0], "steps": 20}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"clip": ["1", 1], "text": "look"}},
        "6": {"class_type": "VAEDecode", "inputs": {"vae": ["1", 2]}},
        "7": {"class_type": "UNETLoader", "inputs": {}},
        "8": {"class_type": "KSampler", "inputs": {"model": ["7", 0], "steps": 20}}
    });
    let mut setup = StyleSetup { nodes: graph.as_object().unwrap().clone(), target: None, name: None, seed: 42, seed_mode: pw_core::comfy::SeedMode::Hold };
    assert!(setup.add_lora("1", "A.safetensors"));
    assert!(setup.add_lora("2", "B.safetensors"));
    assert_eq!(setup.nodes["4"]["inputs"]["model"], serde_json::json!(["3", 0]));
    assert_eq!(setup.nodes["5"]["inputs"]["clip"], serde_json::json!(["3", 1]));
    assert_eq!(setup.nodes["6"]["inputs"]["vae"], serde_json::json!(["1", 2]));
    setup.move_lora_earlier("3");
    assert_eq!(setup.nodes["2"]["inputs"]["lora_name"], "B.safetensors");
    assert_eq!(setup.nodes["3"]["inputs"]["lora_name"], "A.safetensors");
    assert!(setup.remove_lora("2"));
    assert!(setup.remove_lora("3"));
    assert_eq!(setup.nodes, *graph.as_object().unwrap());

    assert!(setup.add_lora("7", "model.safetensors"));
    assert_eq!(setup.nodes["2"]["class_type"], "LoraLoaderModelOnly");
    assert_eq!(setup.nodes["8"]["inputs"]["model"], serde_json::json!(["2", 0]));
    assert!(setup.remove_lora("2"));
    assert_eq!(setup.nodes, *graph.as_object().unwrap());
}

#[test]
fn style_setup_seed_rule_is_saved_and_old_setups_stay_fixed() {
    use pw_core::comfy::{SeedMode, StyleSetup};
    let old: StyleSetup = serde_json::from_value(serde_json::json!({
        "nodes": {}, "target": null, "name": null, "seed": 7
    })).unwrap();
    assert_eq!(old.seed_mode, SeedMode::Hold);
    let mut setup = old.clone();
    setup.seed_mode = SeedMode::Forward;
    let text = serde_json::to_value(&setup).unwrap();
    assert_eq!(text["seed_mode"], "Forward");
    let back: StyleSetup = serde_json::from_value(text).unwrap();
    assert_eq!(back.seed_mode, SeedMode::Forward);
    assert_eq!(back.seed_mode.next(back.seed, 0), 8);
}
