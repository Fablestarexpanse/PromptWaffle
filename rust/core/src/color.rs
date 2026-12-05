//! The colour picker's maths (src/ui/menus/color.js), same results as the JS
//! down to rounding: `Math.round` is floor(x + 0.5).

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `#RRGGBB`, any case.
pub fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn hex_to_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

pub fn rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    let c = |v: f64| js_round(v).clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", c(r), c(g), c(b))
}

/// h, s, l in 0..=1 -> r, g, b in 0..=255.
pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let (h, s, l) = (h.clamp(0.0, 1.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let (r, g, b) = if s == 0.0 {
        (l, l, l)
    } else {
        let hue2rgb = |p: f64, q: f64, mut t: f64| {
            if t < 0.0 {
                t += 1.0;
            }
            if t > 1.0 {
                t -= 1.0;
            }
            if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 1.0 / 2.0 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            }
        };
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        (
            hue2rgb(p, q, h + 1.0 / 3.0),
            hue2rgb(p, q, h),
            hue2rgb(p, q, h - 1.0 / 3.0),
        )
    };
    (
        js_round(r * 255.0),
        js_round(g * 255.0),
        js_round(b * 255.0),
    )
}

/// r, g, b in 0..=255 -> h in 0..=360, s and l in 0..=100.
pub fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (r, g, b) = (
        r.clamp(0.0, 255.0) / 255.0,
        g.clamp(0.0, 255.0) / 255.0,
        b.clamp(0.0, 255.0) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let (h, s) = if max == min {
        (0.0, 0.0)
    } else {
        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h / 6.0, s)
    };
    (
        (h * 360.0).clamp(0.0, 360.0),
        (s * 100.0).clamp(0.0, 100.0),
        (l * 100.0).clamp(0.0, 100.0),
    )
}

/// getColorFromWheelEvent + updateColorFromWheel: a click at (x, y) inside a
/// wheel `w` x `h` px -> the colour and where the pointer goes.
pub fn wheel_pick(x: f64, y: f64, w: f64, h: f64) -> (String, f64, f64) {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (dx, dy) = (x - cx, y - cy);
    let distance = (dx * dx + dy * dy).sqrt().min(cx);
    let hue = (dy.atan2(dx).to_degrees() + 360.0) % 360.0;
    let saturation = (distance / cx * 100.0).clamp(0.0, 100.0);
    let (r, g, b) = hsl_to_rgb(hue.clamp(0.0, 360.0) / 360.0, saturation / 100.0, 0.5);
    (rgb_to_hex(r, g, b), dx + cx, dy + cy)
}

/// Pointer position for a colour on the 240 px wheel: hue as the angle
/// (0 at the right, clockwise, as `wheel_pick` reads it) and saturation as
/// the distance from the centre. Electron multiplied saturation 0..100 by
/// the radius, so almost every colour sat on the rim; critique 7 F1.
pub fn pointer_for(hex: &str) -> Option<(f64, f64)> {
    if !is_hex6(hex) {
        return None;
    }
    let (r, g, b) = hex_to_rgb(hex)?;
    let (h, s, _) = rgb_to_hsl(r as f64, g as f64, b as f64);
    let c = 120.0;
    let angle = h.to_radians();
    let distance = (s / 100.0 * c).clamp(0.0, c);
    Some((c + angle.cos() * distance, c + angle.sin() * distance))
}

/// Lightness 0..=100 of a `#RRGGBB` colour, for the picker's slider.
pub fn lightness(hex: &str) -> Option<f64> {
    let (r, g, b) = hex_to_rgb(hex)?;
    Some(rgb_to_hsl(r as f64, g as f64, b as f64).2)
}

/// The same hue and saturation at lightness `l` (0..=100). The wheel only
/// gives 50% lightness; the slider under it reaches the deeper and paler
/// shades (critique 8 F35).
pub fn with_lightness(hex: &str, l: f64) -> Option<String> {
    let (r, g, b) = hex_to_rgb(hex)?;
    let (h, s, _) = rgb_to_hsl(r as f64, g as f64, b as f64);
    let (r, g, b) = hsl_to_rgb(h / 360.0, s / 100.0, l.clamp(0.0, 100.0) / 100.0);
    Some(rgb_to_hex(r, g, b))
}
