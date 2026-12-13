//! Wildcard Studio (#promptKitModal, src/utils/promptkit-ui.js): pick a
//! profile, roll wildcards (dice per list, shuffle per category), lock
//! lists, send each list to the top, middle or bottom of the prompt.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::wildcards::{self as wc, Category, Profile};
use std::collections::{HashMap, HashSet};

/// The studio's state. Locks and the two forms outlive a close, as the
/// Electron modal's DOM and `wildcardLocks` do.
#[derive(Clone, Default, PartialEq)]
pub struct Studio {
    pub open: bool,
    pub categories: Vec<Category>,
    pub profiles: Vec<Profile>,
    /// Category ids at the last load: None before the first open.
    known: Option<Vec<String>>,
    /// Selected profile id ("" none).
    profile: String,
    /// (category_wildcard key, item) in first-roll order.
    selections: Vec<(String, String)>,
    sections: HashMap<String, String>,
    locks: HashSet<String>,
    expanded: HashSet<String>,
    /// Dice buttons and categories whose roll animation has run (they
    /// keep `transform: scale(1)`), and the one mid-animation.
    rolled: HashSet<String>,
    shuffled: HashSet<String>,
    pulse: Option<String>,
    pub profile_name: String,
    pub profile_description: String,
    pub profile_positive: String,
    /// Create New Profile is unfolded (it also shows while its form holds text).
    pub profile_form_open: bool,
    pub snippet_name: String,
    pub snippet_tags: String,
    pub snippet_folder: String,
    /// Save was pressed with no snippet name: shown under the field.
    pub name_error: bool,
}

fn key(c: &Category, w: &wc::Wildcard) -> String {
    format!("{}_{}", c.id, w.id)
}

fn plural(n: usize) -> &'static str {
    if n > 1 {
        "categories"
    } else {
        "category"
    }
}

/// openModal: reload the lists (toasting categories that came or went
/// since the last open) and the profiles, start with nothing rolled.
pub fn open(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let categories = match wc::load_categories(&data) {
        Ok(c) => c,
        Err(e) => {
            ui.toast("error", format!("Could not read the wildcards folder: {e}. Check that it exists in the data folder."));
            return;
        }
    };
    let ids: Vec<String> = categories.iter().map(|c| c.id.clone()).collect();
    let known = ui.studio.peek().known.clone();
    if let Some(before) = known {
        let new: Vec<&String> = ids.iter().filter(|i| !before.contains(i)).collect();
        let gone: Vec<&String> = before.iter().filter(|i| !ids.contains(i)).collect();
        let list = |v: &[&String]| v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        if !new.is_empty() {
            ui.toast(
                "success",
                format!(
                    "Found {} new wildcard {}: {}",
                    new.len(),
                    plural(new.len()),
                    list(&new)
                ),
            );
        }
        if !gone.is_empty() {
            ui.toast(
                "info",
                format!(
                    "Removed {} wildcard {}: {}",
                    gone.len(),
                    plural(gone.len()),
                    list(&gone)
                ),
            );
        }
    }
    let mut skipped = Vec::new();
    let profiles = wc::load_profiles_reporting(&data, &mut skipped);
    if !skipped.is_empty() {
        ui.toast("warning", format!("Some profile files could not be read and are not listed: {}. They are in the profiles folder of your library.", skipped.join(", ")));
    }
    let mut s = ui.studio.write();
    // Closing keeps the work: if the wildcards are the same as last time
    // and something was picked, the picks come back with the studio.
    let kept = s.known.as_ref() == Some(&ids)
        && (!s.selections.is_empty() || !s.sections.is_empty() || !s.profile.is_empty());
    s.open = true;
    s.known = Some(ids.clone());
    s.categories = categories;
    s.profiles = profiles;
    s.pulse = None;
    if kept {
        return;
    }
    s.expanded = ids.first().cloned().into_iter().collect();
    s.profile.clear();
    // populateFolderDropdown rebuilds the select: back to "Root folder".
    s.snippet_folder.clear();
    s.selections.clear();
    s.sections.clear();
    s.rolled.clear();
    s.shuffled.clear();
}

fn pulse(mut ui: Ui, id: String) {
    ui.studio.write().pulse = Some(id.clone());
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let mut s = ui.studio.write();
        if s.pulse.as_ref() == Some(&id) {
            s.pulse = None;
        }
    });
}

fn select(s: &mut Studio, k: String, item: String) -> Option<String> {
    match s.selections.iter_mut().find(|(x, _)| *x == k) {
        Some((_, v)) => Some(std::mem::replace(v, item)),
        None => {
            s.selections.push((k, item));
            None
        }
    }
}

fn pick(items: &[String]) -> String {
    use std::hash::{BuildHasher, Hasher};
    let r = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    items[(r % items.len() as u64) as usize].clone()
}

/// rollWildcard: the dice button.
fn roll(mut ui: Ui, ci: usize, wi: usize) {
    let (c, w) = {
        let s = ui.studio.peek();
        let c = &s.categories[ci];
        (c.clone(), c.wildcards[wi].clone())
    };
    let k = key(&c, &w);
    if ui.studio.peek().locks.contains(&k) {
        ui.toast(
            "warning",
            format!("{} is locked and cannot be randomized", w.name),
        );
        return;
    }
    let item = pick(&w.items);
    {
        let mut s = ui.studio.write();
        s.rolled.insert(format!("dice:{k}"));
        select(&mut s, k.clone(), item);
    }
    // No toast: the pick shows on the row and in the prompt, and a toast
    // here covered the next rows (critique 8 F4).
    pulse(ui, format!("dice:{k}"));
}

/// randomizeCategory: every unlocked list of the category.
fn shuffle(mut ui: Ui, ci: usize) {
    let c = ui.studio.peek().categories[ci].clone();
    if c.wildcards.is_empty() {
        ui.toast("info", "No wildcards to randomize in this category");
        return;
    }
    {
        let mut s = ui.studio.write();
        for w in &c.wildcards {
            let k = key(&c, w);
            if s.locks.contains(&k) {
                continue;
            }
            select(&mut s, k, pick(&w.items));
        }
        s.shuffled.insert(c.id.clone());
    }
    // The rows show their new picks; no toast (F4).
    pulse(ui, format!("category:{}", c.id));
}

/// The lock button shows its state (icon, aria-pressed); no toast (F4).
fn toggle_lock(mut ui: Ui, k: String) {
    let mut s = ui.studio.write();
    if !s.locks.remove(&k) {
        s.locks.insert(k);
    }
}

/// saveAsSnippet: the final prompt as a snippet in the chosen folder; the
/// studio closes.
fn save_snippet(mut ui: Ui, place: bool) {
    let (name, tags, folder, text) = {
        let s = ui.studio.peek();
        let profile = s.profiles.iter().find(|p| p.id == s.profile);
        let text = wc::assemble(profile, &s.selections, &s.sections).positive;
        (
            s.snippet_name.trim().to_string(),
            s.snippet_tags.trim().to_string(),
            s.snippet_folder.clone(),
            text,
        )
    };
    if name.is_empty() {
        // Said under the field, which is in the pinned footer, and focused.
        ui.studio.write().name_error = true;
        document::eval("document.getElementById('promptKitSnippetName')?.focus();");
        return;
    }
    match ui.store().save_studio_snippet(&folder, &name, &text, &tags) {
        Ok(rel) => {
            ui.reload();
            {
                // Saved: nothing is left to keep for the next open.
                let mut s = ui.studio.write();
                s.open = false;
                s.selections.clear();
                s.sections.clear();
                s.profile.clear();
                s.name_error = false;
            }
            if place {
                crate::board::add_to_board(ui, &rel);
                ui.toast("success", format!("Snippet \"{name}\" saved and added to the board"));
            } else {
                ui.toast("success", format!("Snippet \"{name}\" saved successfully!"));
            }
        }
        Err(e) => {
            ui.toast("error", format!("Could not save the snippet: {e}. Check that the folder is writable, then save again."));
        }
    }
}

/// createNewProfile: write it, list it, clear the form.
fn create_profile(mut ui: Ui) {
    let (name, description, positive) = {
        let s = ui.studio.peek();
        (
            s.profile_name.clone(),
            s.profile_description.clone(),
            s.profile_positive.clone(),
        )
    };
    if let Err(msg) = wc::check_profile(&name, &positive) {
        ui.toast("error", msg);
        return;
    }
    let data = ui.data.peek().clone();
    match wc::create_profile(&data, &name, &description, &positive) {
        Ok(p) => {
            let profiles = wc::load_profiles(&data);
            let mut s = ui.studio.write();
            s.profiles = profiles;
            s.profile_name.clear();
            s.profile_description.clear();
            s.profile_positive.clear();
            s.profile_form_open = false;
            drop(s);
            ui.toast(
                "success",
                format!("Profile \"{}\" created successfully!", p.name),
            );
        }
        Err(e) => {
            ui.toast("error", format!("Could not create the profile: {e}."));
        }
    }
}

/// The snippet menus' "Create Wildcard Studio Profile": open the studio
/// with the profile form filled from the snippet, the name field focused.
pub fn profile_from_snippet(mut ui: Ui, path: &str) {
    let text = ui.find_snippet(path).and_then(|s| s.text);
    open(ui);
    if !ui.studio.peek().open {
        return;
    }
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        ui.toast("error", "No snippet content to create profile from");
        return;
    };
    let (name, description, positive) = wc::profile_from_snippet(&text);
    {
        let mut s = ui.studio.write();
        s.profile_name = name;
        s.profile_description = description;
        s.profile_positive = positive;
    }
    // Once the studio is on screen (it renders after this handler).
    document::eval(
        "const t = setInterval(() => {
           const n = document.getElementById('newProfileName');
           if (!n) return;
           clearInterval(t);
           document.querySelector('.promptkit-profile-creator')?.scrollIntoView({ behavior: 'smooth', block: 'center' });
           n.focus();
           n.select();
         }, 20);
         setTimeout(() => clearInterval(t), 2000);",
    );
    ui.toast("success", "Profile form populated from snippet!");
}

fn clear_all(mut ui: Ui) {
    {
        let mut s = ui.studio.write();
        s.selections.clear();
        s.sections.clear();
        s.profile.clear();
    }
    ui.toast("success", "All selections cleared");
}

#[component]
pub fn WildcardStudio() -> Element {
    let mut ui = use_context::<Ui>();
    let mut confirm_clear = use_signal(|| false);
    let s = ui.studio.read();
    if !s.open {
        return rsx! {};
    }
    let profile = s.profiles.iter().find(|p| p.id == s.profile);
    let prompt = wc::assemble(profile, &s.selections, &s.sections);
    let empty = prompt.positive.trim().is_empty();
    let creating = s.profile_form_open
        || !(s.profile_name.is_empty() && s.profile_description.is_empty() && s.profile_positive.is_empty());
    rsx! {
        div { id: "promptKitModal", class: "promptkit-modal", role: "dialog", aria_modal: "true", aria_labelledby: "promptKitTitle", style: "display: flex;",
            div { class: "promptkit-modal-content",
                div { class: "promptkit-header",
                    div { class: "promptkit-heading",
                        h2 { id: "promptKitTitle", "Wildcard Studio" }
                        p { class: "promptkit-intro",
                            "Pick a profile for fixed terms, then roll wildcards for the rest. Lock a wildcard to keep its pick; choose where each one goes in the prompt."
                        }
                    }
                    button {
                        class: "promptkit-close",
                        title: "Close (Esc)",
                        aria_label: "Close Wildcard Studio",
                        onclick: move |_| ui.studio.write().open = false,
                        Icon { name: "x" }
                    }
                }
                div { class: "promptkit-left",
                    div { class: "promptkit-section promptkit-profiles",
                        h3 { "Profile" }
                        // The dropdown and, beside it, the way to make a
                        // new one (rare, so its form stays folded).
                        div { class: "profile-row",
                            select {
                                id: "promptKitProfileSelect",
                                value: "{s.profile}",
                                onchange: move |e| ui.studio.write().profile = e.value(),
                                option { value: "", selected: s.profile.is_empty(), "Select a profile…" }
                                for p in s.profiles.iter() {
                                    option { value: "{p.id}", selected: p.id == s.profile, "{p.label()}" }
                                }
                            }
                            button {
                                id: "profileCreatorToggle",
                                class: "promptkit-btn promptkit-btn-secondary profile-new-btn",
                                title: if creating { "Close the new profile form" } else { "Create a new profile" },
                                aria_expanded: "{creating}",
                                aria_controls: "profileCreatorForm",
                                onclick: move |_| {
                                    let mut s = ui.studio.write();
                                    s.profile_form_open = !creating;
                                    if creating {
                                        s.profile_name.clear();
                                        s.profile_description.clear();
                                        s.profile_positive.clear();
                                    }
                                },
                                if creating {
                                    Icon { name: "x" }
                                } else {
                                    Icon { name: "plus" }
                                }
                                "New"
                            }
                        }
                    }
                    div { class: "promptkit-section promptkit-profile-creator",
                        if creating {
                        div { id: "profileCreatorForm", class: "profile-creator-form",
                            div { class: "form-group",
                                label { r#for: "newProfileName", "Profile name" }
                                input {
                                    r#type: "text",
                                    id: "newProfileName",
                                    placeholder: "e.g., Noir portrait",
                                    value: "{s.profile_name}",
                                    oninput: move |e| ui.studio.write().profile_name = e.value(),
                                }
                            }
                            div { class: "form-group",
                                label { r#for: "newProfileDescription", "Description" }
                                input {
                                    r#type: "text",
                                    id: "newProfileDescription",
                                    placeholder: "e.g., Moody black-and-white portraits",
                                    value: "{s.profile_description}",
                                    oninput: move |e| ui.studio.write().profile_description = e.value(),
                                }
                            }
                            div { class: "form-group",
                                label { r#for: "newProfilePositive", "Profile terms" }
                                textarea {
                                    id: "newProfilePositive",
                                    placeholder: "e.g., film noir, high contrast, rim light",
                                    value: "{s.profile_positive}",
                                    oninput: move |e| ui.studio.write().profile_positive = e.value(),
                                }
                            }
                            div { class: "profile-creator-actions",
                                button {
                                    id: "createProfileBtn",
                                    class: "promptkit-btn promptkit-btn-secondary",
                                    onclick: move |_| create_profile(ui),
                                    "Create profile"
                                }
                                button {
                                    id: "clearProfileFormBtn",
                                    class: "promptkit-btn promptkit-btn-secondary",
                                    onclick: move |_| {
                                        let mut s = ui.studio.write();
                                        s.profile_name.clear();
                                        s.profile_description.clear();
                                        s.profile_positive.clear();
                                    },
                                    "Clear form"
                                }
                            }
                        }
                        }
                    }
                    div { class: "promptkit-section",
                        h3 { "Categories" }
                        div { id: "promptKitWildcardCategories", class: "promptkit-wildcard-categories",
                            for (ci, c) in s.categories.iter().enumerate() {
                                CategoryView { key: "{c.id}", ci, category: c.clone(),
                                    // Two folders can give one name ("Art Style"
                                    // and "art_style"): then show the folder.
                                    same_name: s.categories.iter().filter(|o| o.name == c.name).count() > 1 }
                            }
                        }
                    }
                }
                div { class: "promptkit-right",
                    div { class: "promptkit-section promptkit-output",
                        Output { id: "promptKitPositiveOutput", label: "Prompt",
                            placeholder: "Roll a wildcard or pick a profile to start a prompt.", value: prompt.positive }
                        // The three parts the prompt is built from: only for
                        // checking where a term landed, so folded away.
                        details { class: "promptkit-parts",
                            summary { "Start, middle and end parts" }
                            div { class: "promptkit-prompt-sections",
                                Output { id: "promptKitTopSection", label: "Start (profile terms)",
                                    placeholder: "Profile terms go here.", value: prompt.top }
                                Output { id: "promptKitMiddleSection", label: "Middle (wildcards)",
                                    placeholder: "Wildcards placed in the middle go here.", value: prompt.middle }
                                Output { id: "promptKitBottomSection", label: "End (additional)",
                                    placeholder: "Wildcards placed at the end go here.", value: prompt.bottom }
                            }
                        }
                    }
                }
                // Pinned: what the snippet is called and where it goes sit
                // beside the buttons that save it.
                div { class: "promptkit-actions",
                    // What to call it and where to put it, once there is a
                    // prompt to save.
                    if !empty { div { class: "promptkit-save-fields",
                        div { class: if s.name_error { "promptkit-field invalid" } else { "promptkit-field" },
                            label { r#for: "promptKitSnippetName", "Snippet name" }
                            input {
                                r#type: "text",
                                id: "promptKitSnippetName",
                                placeholder: "e.g., Neon portrait",
                                value: "{s.snippet_name}",
                                aria_invalid: "{s.name_error}",
                                aria_describedby: if s.name_error { "promptKitNameError" } else { "" },
                                oninput: move |e| {
                                    let mut s = ui.studio.write();
                                    s.snippet_name = e.value();
                                    s.name_error = false;
                                },
                            }
                            if s.name_error {
                                span { id: "promptKitNameError", class: "promptkit-field-error", "Name the snippet to save it." }
                            }
                        }
                        div { class: "promptkit-field",
                            label { r#for: "promptKitSnippetTags", "Tags" }
                            input {
                                r#type: "text",
                                id: "promptKitSnippetTags",
                                placeholder: "e.g., portrait, neon",
                                value: "{s.snippet_tags}",
                                oninput: move |e| ui.studio.write().snippet_tags = e.value(),
                            }
                        }
                        div { class: "promptkit-field",
                            label { r#for: "promptKitSnippetFolder", "Folder" }
                            select {
                                id: "promptKitSnippetFolder",
                                value: "{s.snippet_folder}",
                                onchange: move |e| ui.studio.write().snippet_folder = e.value(),
                                crate::dialogs::FolderOptions { selected: s.snippet_folder.clone() }
                            }
                        }
                    } }
                    div { class: "promptkit-action-buttons",
                        button {
                            id: "promptKitClearBtn",
                            class: "promptkit-btn promptkit-btn-danger",
                            onclick: move |_| {
                                let has_work = {
                                    let s = ui.studio.peek();
                                    !s.selections.is_empty() || !s.sections.is_empty() || !s.profile.is_empty()
                                };
                                if has_work && !confirm_clear() {
                                    confirm_clear.set(true);
                                    spawn(async move {
                                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                                        confirm_clear.set(false);
                                    });
                                    return;
                                }
                                confirm_clear.set(false);
                                clear_all(ui);
                            },
                            if confirm_clear() { "Click again to clear" } else { "Clear all" }
                        }
                        button {
                            id: "promptKitCancelBtn",
                            class: "promptkit-btn promptkit-btn-secondary",
                            onclick: move |_| ui.studio.write().open = false,
                            "Cancel"
                        }
                        button {
                            id: "promptKitAddToBoardBtn",
                            class: "promptkit-btn promptkit-btn-secondary",
                            disabled: empty,
                            title: "Save the snippet and put it on the board",
                            onclick: move |_| save_snippet(ui, true),
                            "Save and add to board"
                        }
                        button {
                            id: "promptKitSaveBtn",
                            class: "promptkit-btn promptkit-btn-primary",
                            disabled: empty,
                            title: if empty { "Roll a wildcard or pick a profile first" } else { "Save the prompt as a snippet" },
                            onclick: move |_| save_snippet(ui, false),
                            "Save snippet"
                        }
                    }
                }
            }
        }
    }
}

/// A read-only prompt textarea with its label.
#[component]
fn Output(
    id: &'static str,
    label: &'static str,
    placeholder: &'static str,
    value: String,
) -> Element {
    rsx! {
        // A result, not a field: the prompt is built from the picks, so
        // it reads as output (selectable, not editable).
        div { class: "promptkit-section-group",
            span { class: "promptkit-result-label", id: "{id}Label", "{label}" }
            output {
                id,
                class: if value.trim().is_empty() { "promptkit-result empty" } else { "promptkit-result" },
                aria_labelledby: "{id}Label",
                aria_live: "polite",
                if value.trim().is_empty() { "{placeholder}" } else { "{value}" }
            }
        }
    }
}

/// createWildcardCategoryElement.
#[component]
fn CategoryView(ci: usize, category: Category, same_name: bool) -> Element {
    let mut ui = use_context::<Ui>();
    let s = ui.studio.read();
    let c = &category;
    let expanded = s.expanded.contains(&c.id);
    let pulse_id = format!("category:{}", c.id);
    let style = if s.pulse.as_ref() == Some(&pulse_id) {
        Some("transform: scale(1.02);")
    } else if s.shuffled.contains(&c.id) {
        Some("transform: scale(1);")
    } else {
        None
    };
    let id = c.id.clone();
    // Two categories with one name are told apart by folder in what the
    // randomize button says too (critique 7 F6).
    let label = if same_name { format!("{} ({})", c.name, c.id) } else { c.name.clone() };
    rsx! {
        div {
            class: if expanded { "promptkit-wildcard-category expanded" } else { "promptkit-wildcard-category" },
            "data-category": "{c.id}",
            style,
            div {
                class: "promptkit-wildcard-category-header",
                onclick: move |_| {
                    let mut s = ui.studio.write();
                    if !s.expanded.remove(&id) {
                        s.expanded.insert(id.clone());
                    }
                },
                // Two categories with one name are titled by their folder
                // too (critique 8 F24).
                div { class: "header-content", title: "{c.description()}",
                    "{label}"
                }
                button {
                    class: "category-randomize-btn",
                    title: "Randomize all wildcards in {label}",
                    aria_label: "Randomize all wildcards in {label}",
                    onclick: move |e| {
                        e.stop_propagation();
                        shuffle(ui, ci);
                    },
                    i { "data-feather": "refresh-cw", Icon { name: "refresh-cw" } }
                }
            }
            div { class: "promptkit-wildcard-grid",
                for (wi, w) in c.wildcards.iter().enumerate() {
                    WildcardView { key: "{w.id}", ci, wi, category: c.clone(), wildcard: w.clone() }
                }
            }
        }
    }
}

/// createWildcardElement: name, count, lock, section, dice.
#[component]
fn WildcardView(ci: usize, wi: usize, category: Category, wildcard: wc::Wildcard) -> Element {
    let mut ui = use_context::<Ui>();
    let s = ui.studio.read();
    let k = key(&category, &wildcard);
    let locked = s.locks.contains(&k);
    let section = s
        .sections
        .get(&k)
        .cloned()
        .unwrap_or_else(|| "middle".into());
    let dice = format!("dice:{k}");
    let dice_style = if s.pulse.as_ref() == Some(&dice) {
        Some("transform: scale(1.1);")
    } else if s.rolled.contains(&dice) {
        Some("transform: scale(1);")
    } else {
        None
    };
    let n = wildcard.items.len();
    // What this wildcard put in the prompt, shown on its row (F7).
    let current = s.selections.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone());
    let (k_lock, k_section) = (k.clone(), k.clone());
    let picked = current.is_some();
    rsx! {
        div { class: "promptkit-wildcard-item",
            div { class: "wildcard-info",
                div { class: "wildcard-name", "{wildcard.name}" }
                div { class: "wildcard-count", "{n} items" }
                if let Some(v) = current {
                    div { class: "wildcard-pick", title: "{v}", "{v}" }
                }
            }
            div { class: "wildcard-controls-row",
                // Named, with its state, and only once there is a pick to
                // keep (critique 8 F25, F26).
                button {
                    class: if locked { "wildcard-lock-btn locked" } else { "wildcard-lock-btn" },
                    title: if !picked { "Roll first, then lock the pick to keep it" } else if locked { "Unlock: rolls may change it" } else { "Lock: keep this pick when rolling" },
                    aria_label: "Lock {wildcard.name}",
                    aria_pressed: "{locked}",
                    disabled: !picked && !locked,
                    onclick: move |e| {
                        e.stop_propagation();
                        toggle_lock(ui, k_lock.clone());
                    },
                    if locked {
                        i { "data-feather": "lock", Icon { name: "lock" } }
                    } else {
                        i { "data-feather": "unlock", Icon { name: "unlock" } }
                    }
                }
                select {
                    class: "wildcard-section-selector",
                    title: "Where {wildcard.name} goes in the prompt",
                    aria_label: "Place {wildcard.name} at the prompt's start, middle or end",
                    value: "{section}",
                    onchange: move |e| {
                        ui.studio.write().sections.insert(k_section.clone(), e.value());
                    },
                    option { value: "top", selected: section == "top", "Start" }
                    option { value: "middle", selected: section == "middle", "Middle" }
                    option { value: "bottom", selected: section == "bottom", "End" }
                }
                button {
                    class: "dice-button",
                    title: "Randomize {wildcard.name} ({n} items)",
                    style: dice_style,
                    onclick: move |e| {
                        e.stop_propagation();
                        roll(ui, ci, wi);
                    },
                    i { "data-feather": "refresh-cw", Icon { name: "refresh-cw" } }
                }
            }
        }
    }
}
