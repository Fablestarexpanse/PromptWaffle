use pw_core::metadata::{from_parameters, get, png_parameters};

fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut v = (data.len() as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(data);
    v.extend_from_slice(&[0, 0, 0, 0]); // CRC is not checked
    v
}

const PARAMS: &str = "a cat\nNegative prompt: blurry\nSteps: 28, Sampler: DPM++ 2M, Schedule type: Karras, CFG scale: 6.5, Seed: 42, Size: 832x1216, Model: juggernautXL";

#[test]
fn reads_parameters_from_a_png() {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(chunk(b"IHDR", &[0; 13]));
    png.extend(chunk(b"tEXt", format!("parameters\0{PARAMS}").as_bytes()));
    png.extend(chunk(b"IEND", &[]));
    assert_eq!(png_parameters(&png).as_deref(), Some(PARAMS));

    let mut itxt = b"\x89PNG\r\n\x1a\n".to_vec();
    itxt.extend(chunk(b"iTXt", format!("parameters\0\0\0\0\0{PARAMS}").as_bytes()));
    assert_eq!(png_parameters(&itxt).as_deref(), Some(PARAMS));

    assert_eq!(png_parameters(b"not a png"), None);
}

#[test]
fn settings_line_fills_the_panel() {
    let f = from_parameters(PARAMS);
    assert_eq!(get(&f, "checkpoint"), "juggernautXL");
    assert_eq!(get(&f, "steps"), "28");
    assert_eq!(get(&f, "sampler"), "DPM++ 2M");
    assert_eq!(get(&f, "scheduler"), "Karras");
    assert_eq!(get(&f, "cfg"), "6.5");
    assert_eq!(get(&f, "seed"), "42");
    assert_eq!(get(&f, "size"), "832x1216");
    assert_eq!(get(&f, "negativePrompt"), "blurry");
}
