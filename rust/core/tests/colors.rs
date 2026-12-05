//! Colour picker maths against values printed by the JS in
//! src/ui/menus/color.js (run through node).

use pw_core::color::{hex_to_rgb, is_hex6, pointer_for, rgb_to_hex, wheel_pick};

#[test]
fn wheel_picks_match_js() {
    let cases = [
        ((120.0, 120.0), "#808080"),
        ((240.0, 120.0), "#FF0000"),
        ((0.0, 0.0), "#0040FF"),
        ((200.0, 60.0), "#EA1598"),
        ((37.0, 201.0), "#04FB45"),
        ((119.5, 3.0), "#7E03FC"),
    ];
    for ((x, y), hex) in cases {
        let (got, px, py) = wheel_pick(x, y, 240.0, 240.0);
        assert_eq!(got, hex, "at {x},{y}");
        assert_eq!((px, py), (x, y));
    }
}

#[test]
fn pointer_sits_where_wheel_pick_reads_the_colour() {
    // Saturation is the distance from the centre (Electron clamped almost
    // every colour to the rim; critique 7 F1).
    let cases = [
        ("#40444b", 112.5353231290613, 114.12971322437986),
        ("#E74C3C", 213.24920150579402, 129.16622649074208),
        ("#FFFFFF", 120.0, 120.0),
        ("#2F3136", 113.90333096695986, 114.34311782447949),
        ("#808080", 120.0, 120.0),
        ("#123456", 52.050314472297885, 80.76923076923075),
    ];
    for (hex, x, y) in cases {
        let (px, py) = pointer_for(hex).unwrap();
        assert!(
            (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9,
            "{hex}: {px},{py}"
        );
    }
    assert_eq!(pointer_for("#12345"), None);
}

#[test]
fn hex_helpers() {
    assert!(is_hex6("#aBcDeF"));
    assert!(!is_hex6("aBcDeF1"));
    assert_eq!(hex_to_rgb("40444b"), Some((0x40, 0x44, 0x4b)));
    assert_eq!(rgb_to_hex(255.4, 0.5, 300.0), "#FF01FF");
}

#[test]
fn slider_changes_only_lightness() {
    use pw_core::color::{lightness, rgb_to_hsl, hex_to_rgb, with_lightness};
    let hsl = |h: &str| {
        let (r, g, b) = hex_to_rgb(h).unwrap();
        rgb_to_hsl(r as f64, g as f64, b as f64)
    };
    let deep = with_lightness("#3498DB", 25.0).unwrap();
    assert!((lightness(&deep).unwrap() - 25.0).abs() < 1.0, "{deep}");
    let (h0, s0, _) = hsl("#3498DB");
    let (h1, s1, _) = hsl(&deep);
    assert!((h0 - h1).abs() < 2.0 && (s0 - s1).abs() < 2.0, "{deep}");
    assert_eq!(with_lightness("#3498DB", 100.0).as_deref(), Some("#FFFFFF"));
    assert_eq!(with_lightness("nope", 50.0), None);
}
