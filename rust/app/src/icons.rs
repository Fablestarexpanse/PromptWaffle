//! Feather icons (MIT, assets/feather-icons.LICENSE), drawn as inline SVG with
//! the same markup `feather.replace()` produced, so style.css applies as-is.

use dioxus::prelude::*;
use std::collections::HashMap;
use std::sync::LazyLock;

static ICONS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/feather-icons.json")).expect("bundled icons.json")
});

#[component]
pub fn Icon(name: &'static str, #[props(default)] class: &'static str) -> Element {
    // Borrowed from the static table: no copy of the path data per icon drawn.
    let inner: &'static str = ICONS.get(name).map_or("", String::as_str);
    let class = if class.is_empty() {
        format!("feather feather-{name}")
    } else {
        format!("feather feather-{name} {class}")
    };
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "24",
            height: "24",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class,
            dangerous_inner_html: inner,
        }
    }
}
