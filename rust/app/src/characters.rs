//! Character Builder (#characterBuilderModal, src/utils/characterBuilder.js):
//! the character library on the left, the editor with its live prompt
//! preview on the right.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::characters::{self as ch, Character, Form, ImageRole, Picked};
use std::collections::HashMap;

#[derive(Clone, Default, PartialEq)]
pub struct Builder {
    pub open: bool,
    pub characters: Vec<Character>,
    add_to_comic: Option<Callback<String, bool>>,
    /// None shows the whole library; an empty id shows shared characters.
    library_folder: Option<String>,
    project_folder: String,
    /// The character being edited (currentCharacter).
    current: Character,
    form: Form,
    /// closeModal leaves `transform: translate(0px, 0px)` on the content.
    closed_once: bool,
    /// Images picked for slots 1 (display) to 5 (the four references),
    /// written at the next save.
    pending: [Option<Picked>; ch::SLOTS],
    /// Slots emptied by Remove (Electron leaves the preview blank).
    cleared: [bool; ch::SLOTS],
    /// Each character image as a data: URL (None: no such file).
    urls: HashMap<String, Option<String>>,
}

impl Builder {
    /// A fresh editor: nothing picked or removed.
    fn reset_editor(&mut self, current: Character) {
        self.project_folder = current.project_id().to_owned();
        self.form = current.form();
        self.current = current;
        self.pending = Default::default();
        self.cleared = Default::default();
    }

    fn new_in_folder(&mut self) {
        let mut character = ch::new_character();
        character.set_project_id(self.library_folder.as_deref().unwrap_or_default());
        self.reset_editor(character);
    }

    /// Read the open character's reference pictures, for its slots.
    fn refresh_sheet(&mut self, data: &std::path::Path) {
        for r in self.current.references() {
            let url = ch::image_file(data, &r.path).and_then(|f| crate::images::file_data_url(&f, &r.path));
            self.urls.insert(r.path, url);
        }
    }

    /// Re-read the image files the characters point at.
    fn refresh_urls(&mut self, data: &std::path::Path) {
        self.urls.clear();
        let paths: Vec<String> = self
            .characters
            .iter()
            .chain(std::iter::once(&self.current))
            .map(|c| c.display_image_path().to_owned())
            .filter(|p| !p.is_empty())
            .collect();
        for p in paths {
            let url = ch::image_file(data, &p).and_then(|f| crate::images::file_data_url(&f, &p));
            self.urls.insert(p, url);
        }
        self.refresh_sheet(data);
    }

    /// What slot `n` (1 to 5) shows: an image URL, or None.
    fn slot_url(&self, n: usize) -> Option<String> {
        if let Some(p) = &self.pending[n - 1] {
            return Some(format!(
                "data:{};base64,{}",
                pw_core::images::mime_for(&p.name),
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &p.bytes)
            ));
        }
        if self.cleared[n - 1] {
            return None;
        }
        self.urls.get(self.current.get(&format!("imagePath{n}"))).cloned().flatten()
    }
}

/// Electron's form: label, id, placeholder, in page order (FIELDS index).
const INPUTS: [(&str, &str, &str, usize); 14] = [
    (
        "Name",
        "characterName",
        "e.g., Remi",
        0,
    ),
    (
        "@ name (in shots)",
        "characterHandle",
        "Blank: the first name, e.g. @remi",
        13,
    ),
    (
        "Gender",
        "characterGender",
        "e.g., male, female, non-binary…",
        1,
    ),
    (
        "Age",
        "characterAge",
        "e.g., young adult, elderly…",
        2,
    ),
    (
        "Hair",
        "characterHair",
        "e.g., long blonde hair…",
        3,
    ),
    (
        "Eyes",
        "characterEyes",
        "e.g., blue eyes, cybernetic eyes…",
        4,
    ),
    (
        "Body",
        "characterBody",
        "e.g., dark brown skin, tall and broad, lean…",
        12,
    ),
    (
        "Ears",
        "characterEars",
        "e.g., fox ears, pointed elf ears…",
        10,
    ),
    (
        "Tail",
        "characterTail",
        "e.g., fluffy orange cat tail, none…",
        11,
    ),
    (
        "Clothing",
        "characterClothing",
        "e.g., leather jacket, formal suit…",
        5,
    ),
    (
        "Style or theme",
        "characterStyle",
        "e.g., cyberpunk, medieval…",
        6,
    ),
    (
        "Personality",
        "characterPersonality",
        "e.g., confident, cheerful…",
        7,
    ),
    (
        "Genitals",
        "characterGenitals",
        "e.g., penis, vagina, both, none…",
        8,
    ),
    (
        "Tags",
        "characterTags",
        "e.g., warrior, mage",
        9,
    ),
];

/// openModal: the library read from disk, a new empty character, the
/// name field focused. (Electron reads the library once at startup.)
pub fn open(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let mut skipped = Vec::new();
    let characters = ch::load_reporting(&data, &mut skipped);
    if !skipped.is_empty() {
        ui.toast("warning", format!("Some character files could not be read and are not listed: {}. They are in the characters folder of your library.", skipped.join("; ")));
    }
    // Closing (Escape, x, backdrop) keeps an unsaved draft: it is still
    // here when the builder is opened again, until saved or cleared.
    {
        let mut b = ui.builder.write();
        b.characters = characters;
        if !dirty(&b) {
            b.new_in_folder();
        }
        b.refresh_urls(&data);
        b.add_to_comic = None;
        b.open = true;
    }
    document::eval(
        "const t = setInterval(() => {
           const n = document.getElementById('characterName');
           if (!n) return;
           clearInterval(t);
           n.focus();
         }, 20);
         setTimeout(() => clearInterval(t), 2000);",
    );
}

pub(crate) fn open_for_comic(mut ui: Ui, project: String, add: Callback<String, bool>) {
    open(ui);
    let mut b = ui.builder.write();
    b.library_folder = Some(project);
    if !dirty(&b) {
        b.new_in_folder();
    }
    b.add_to_comic = Some(add);
}

pub(crate) fn close_comic_editor(mut ui: Ui) {
    if let Ok(mut builder) = ui.builder.try_write() {
        if builder.add_to_comic.take().is_some() {
            builder.open = false;
            builder.closed_once = true;
        }
    }
}

pub(crate) fn close(mut ui: Ui) {
    let mut b = ui.builder.write();
    b.open = false;
    b.closed_once = true;
    b.add_to_comic = None;
}

fn select(mut ui: Ui, i: usize) {
    let data = ui.data.peek().clone();
    let mut b = ui.builder.write();
    if let Some(c) = b.characters.get(i).cloned() {
        b.reset_editor(c);
        b.refresh_sheet(&data);
    }
}

/// The Clear button: unsaved changes are confirmed first; a saved,
/// unchanged character just leaves the editor.
fn ask_clear(mut ui: Ui) {
    if dirty(&ui.builder.peek()) {
        ui.modal.set(crate::ui::Modal::Confirm {
            title: "Discard changes".into(),
            message: "Clear the form? Unsaved changes to this character are lost.".into(),
            confirm: "Discard changes".into(),
            action: crate::ui::Pending::ClearCharacter,
        });
    } else {
        clear(ui);
    }
}

/// Edits not yet saved: fields, picked images, or cleared images.
fn dirty(b: &Builder) -> bool {
    // A reference picture's name is typed straight into the character.
    let renamed = b.characters.iter().find(|c| c.id() == b.current.id()).is_some_and(|saved| {
        ch::REFERENCE_SLOTS.into_iter().any(|n| saved.get(&format!("imageName{n}")) != b.current.get(&format!("imageName{n}")))
    });
    b.form != b.current.form() || b.project_folder != b.current.project_id()
        || b.pending.iter().any(Option::is_some) || b.cleared.iter().any(|c| *c) || renamed
}

/// clearEditor: a new empty character.
pub(crate) fn clear(mut ui: Ui) {
    ui.builder.write().new_in_folder();
}

/// saveCharacter: write the file, put it in the library and the sidebar.
fn save(mut ui: Ui) -> bool {
    let (mut current, form, pending, project, refused) = {
        let b = ui.builder.peek();
        let refused = ch::check_save(&b.form, b.current.id(), &b.characters).err();
        (
            b.current.clone(),
            b.form.clone(),
            b.pending.clone(),
            b.project_folder.clone(),
            refused,
        )
    };
    if let Some(message) = refused {
        ui.toast("warning", message);
        return false;
    }
    let data = ui.data.peek().clone();
    let moved = current.project_id() != project;
    current.set_project_id(&project);
    if let Err(e) = ch::save(&data, &mut current, &form, &pending) {
        ui.toast("error", format!("Could not save the character: {e}. Check that the data folder is writable, then try Save again."));
        return false;
    }
    {
        let mut b = ui.builder.write();
        match b.characters.iter().position(|c| c.id() == current.id()) {
            Some(i) => b.characters[i] = current.clone(),
            None => b.characters.push(current.clone()),
        }
        b.current = current;
        if moved && b.library_folder.is_some() {
            b.library_folder = Some(project);
        }
        // The picked images are on disk now.
        for n in 0..ch::SLOTS {
            if b.pending[n].take().is_some() {
                b.cleared[n] = false;
            }
        }
        b.refresh_urls(&data);
    }
    ui.reload();
    let name = if form[0].is_empty() {
        "Unnamed"
    } else {
        &form[0]
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" saved"),
    );
    true
}


fn copy(mut ui: Ui) {
    let prompt = ch::prompt(&ui.builder.peek().form);
    if prompt.trim().is_empty() {
        ui.toast("warning", "Fill in at least one field to copy a prompt.");
        return;
    }
    if crate::board::write_clipboard(&prompt) {
        ui.toast("success", "Character prompt copied to clipboard!");
    }
}

/// addCharacterToBoard: a card for the saved character at a random spot.
fn add_to_board(mut ui: Ui) {
    let (prompt, file) = {
        let b = ui.builder.peek();
        (ch::prompt(&b.form), b.current.get("filePath").to_string())
    };
    if prompt.trim().is_empty() {
        ui.toast("warning", "Fill in at least one field to add the character to the board.");
        return;
    }
    let Some(rel) = file.strip_prefix("snippets/").map(String::from) else {
        ui.toast("error", "Save the character before adding it to the board");
        return;
    };
    // At the first free spot, as a click on a snippet does (it used to
    // land at a random place, often on top of other cards).
    crate::board::add_to_board(ui, &rel);
    close(ui);

}

/// deleteCharacter's confirmation.
fn ask_delete(mut ui: Ui, id: String) {
    let name = ui
        .builder
        .peek()
        .characters
        .iter()
        .find(|c| c.id() == id)
        .map(|c| c.get("name").to_string());
    let Some(name) = name else { return };
    let name = if name.is_empty() {
        "this character".to_string()
    } else {
        name
    };
    ui.modal.set(crate::dialogs::delete_confirmation(
        &name,
        "character",
        crate::ui::Pending::DeleteCharacter(id),
    ));
}

/// deleteCharacter after the confirmation: the file (not its images), the
/// library entry, the sidebar entry; the editor starts over if it held it.
pub fn delete(mut ui: Ui, id: &str) {
    let Some(c) = ui
        .builder
        .peek()
        .characters
        .iter()
        .find(|c| c.id() == id)
        .cloned()
    else {
        return;
    };
    let data = ui.data.peek().clone();
    // A file that is still there would bring the character back at the
    // next start: say so, and leave it listed.
    if let Err(e) = ch::delete(&data, &c) {
        ui.toast("error", format!("Could not delete the character: {e}"));
        return;
    }
    {
        let mut b = ui.builder.write();
        b.characters.retain(|c| c.id() != id);
        if b.current.id() == id {
            b.new_in_folder();
        }
    }
    ui.reload();
    let name = match c.get("name") {
        "" => "Unnamed",
        n => n,
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" deleted successfully!"),
    );
}

fn duplicate(mut ui: Ui, id: String) {
    let (original, names) = {
        let b = ui.builder.peek();
        let names: Vec<String> = b
            .characters
            .iter()
            .map(|c| c.get("name").to_string())
            .collect();
        (b.characters.iter().find(|c| c.id() == id).cloned(), names)
    };
    let Some(original) = original else { return };
    let data = ui.data.peek().clone();
    let taken: Vec<&str> = names.iter().map(String::as_str).collect();
    match ch::duplicate(&data, &original, &taken) {
        Ok(copy) => {
            let name = copy.get("name").to_string();
            let lost: Vec<String> = (1..=2)
                .filter(|n| !original.get(&format!("imagePath{n}")).is_empty() && copy.get(&format!("imagePath{n}")).is_empty())
                .map(|n| n.to_string())
                .collect();
            if !lost.is_empty() {
                ui.toast("warning", format!("The copy was made without picture {}: it could not be copied.", lost.join(" and ")));
            }
            {
                let mut b = ui.builder.write();
                b.characters.push(copy);
                b.refresh_urls(&data);
            }
            ui.reload();
            // Electron redraws the library, dropping the clicked button's focus.
            document::eval("document.activeElement?.blur()");
            ui.toast(
                "success",
                format!("Character \"{name}\" duplicated successfully!"),
            );
        }
        Err(e) => ui.toast("error", format!("Error duplicating character: {e}")),
    }
}

/// Image file types the picker takes (`file.type.startsWith('image/')`).
const IMAGE_TYPES: [&str; 12] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif", "ico", "tif", "tiff", "jfif",
];

/// handleImageUpload: an image of 5 MB at most, kept for the next save.
fn picked(ui: Ui, n: usize, files: Vec<dioxus::html::FileData>) {
    let Some(file) = files.into_iter().next() else {
        return;
    };
    spawn(async move {
        let name = file.name();
        let size = file.size();
        let bytes = if accept(&name, size) {
            file.read_bytes()
                .await
                .map(|b| b.to_vec())
                .map_err(|e| e.to_string())
        } else {
            return;
        };
        keep_pick(ui, n, name, bytes);
    });
}

/// Open the builder with `bytes` as a reference picture: in the first free
/// image slot of the draft that is there, or of a new character. Returns
/// false (and says why) when both slots are taken.
pub fn open_with_image(mut ui: Ui, name: String, bytes: Vec<u8>) -> bool {
    open(ui);
    let free = {
        let b = ui.builder.peek();
        (0..ch::SLOTS).find(|&i| {
            b.pending[i].is_none() && (b.cleared[i] || b.current.get(&format!("imagePath{}", i + 1)).is_empty())
        })
    };
    let Some(i) = free else {
        ui.toast("warning", "This character already has a profile picture and four reference pictures. Remove one, or start a new character.");
        return false;
    };
    let mut b = ui.builder.write();
    b.pending[i] = Some(Picked { bytes, name });
    b.cleared[i] = false;
    let data = ui.data.peek().clone();
    b.refresh_urls(&data);
    true
}

pub(crate) fn assign_generated_image(mut ui: Ui, id: &str, role: ImageRole, image: Picked) -> bool {
    let data = ui.data.peek().clone();
    let Some(character) = ch::load(&data).into_iter().find(|character| character.id() == id) else {
        ui.toast("error", "This character is no longer in the library.");
        return false;
    };
    let updated = match ch::assign_image(&data, &character, role, &image) {
        Ok(updated) => updated,
        Err(error) => {
            ui.toast("error", format!("Could not assign the picture: {error}"));
            return false;
        }
    };
    {
        let mut builder = ui.builder.write();
        if builder.current.id() == id {
            builder.current = updated.clone();
        }
        if let Some(character) = builder.characters.iter_mut().find(|character| character.id() == id) {
            *character = updated;
        }
    }
    ui.reload();
    let what = match role {
        ImageRole::Display => "Profile picture".to_string(),
        ImageRole::Reference(slot) => character.reference_name(slot),
    };
    ui.toast("success", format!("{what} saved for {}", character.get("name")));
    true
}

/// handleImageUpload's checks: an image type, 5 MB at most.
fn accept(name: &str, size: u64) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    if !name.contains('.') || !IMAGE_TYPES.contains(&ext.as_str()) {
        document::eval("alert('Please select a valid image file.')");
        return false;
    }
    if size > 5 * 1024 * 1024 {
        document::eval(
            "alert('Image file is too large. Please select an image smaller than 5MB.')",
        );
        return false;
    }
    true
}

fn keep_pick(mut ui: Ui, n: usize, name: String, bytes: Result<Vec<u8>, String>) {
    match bytes {
        Ok(bytes) => {
            let mut b = ui.builder.write();
            b.pending[n - 1] = Some(Picked { bytes, name });
            b.cleared[n - 1] = false;
        }
        Err(e) => ui.toast("error", format!("Could not read that picture: {e}. Please try again.")),
    }
}

/// A file put on the input by the page itself (not through Dioxus's own
/// file dialog, which reaches `picked`): read in the page and sent over.
fn watch_input(ui: Ui, n: usize) {
    spawn(async move {
        let mut ev = document::eval(&format!(
            "const input = document.getElementById('characterImage{n}');
             input.addEventListener('change', () => {{
               const f = input.files && input.files[0];
               if (!f) return;
               const r = new FileReader();
               r.onload = () => dioxus.send([f.name, f.size, String(r.result).split(',')[1] || '']);
               r.readAsDataURL(f);
             }});"
        ));
        while let Ok((name, size, b64)) = ev.recv::<(String, u64, String)>().await {
            if accept(&name, size) {
                let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
                    .map_err(|e| e.to_string());
                keep_pick(ui, n, name, bytes);
            }
        }
    });
}

fn ask_remove_image(mut ui: Ui, n: u8) {
    let label = image_label(n).to_lowercase();
    ui.modal.set(crate::ui::Modal::Confirm {
        title: "Delete image".into(),
        message: format!(
            "Permanently delete this character's {label}? This action cannot be undone."
        ),
        confirm: "Delete image".into(),
        action: crate::ui::Pending::RemoveCharacterImage(n),
    });
}

/// removeCharacterImage after the confirmation: the file, the slot, then a
/// save (with its own refusals).
pub fn remove_image(mut ui: Ui, n: u8) {
    let key = format!("imagePath{n}");
    let path = ui.builder.peek().current.get(&key).to_string();
    let data = ui.data.peek().clone();
    {
        let mut b = ui.builder.write();
        if !path.is_empty() && ch::delete_image(&data, &path) {
            b.current.data.insert(key, serde_json::Value::Null);
            b.current.data.remove(&format!("imageName{n}"));
        }
        let i = usize::from(n) - 1;
        b.pending[i] = None;
        b.cleared[i] = true;
    }
    save(ui);
}

/// exportToMarkdown: the prompt and fields as `<name>_export.md`, where
/// the save dialog says.
fn export_markdown(mut ui: Ui) {
    let form = ui.builder.peek().form.clone();
    if ch::prompt(&form).trim().is_empty() {
        ui.toast("warning", "Fill in at least one field to export.");
        return;
    }
    let date = pw_core::store::iso_time(pw_core::store::now_ms())[..10].to_string();
    let md = ch::markdown(&form, &date);
    let name = if form[0].is_empty() {
        "character"
    } else {
        &form[0]
    };
    let file_name = format!("{name}_export.md");
    spawn(async move {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(file_name)
            .add_filter("Markdown", &["md"])
            .save_file()
            .await
        else {
            return;
        };
        match std::fs::write(file.path(), md) {
            Ok(()) => ui.toast("success", "Character exported to markdown!"),
            Err(e) => ui.toast("error", format!("Could not write the Markdown file: {e}. Pick another folder and try again.")),
        }
    });
}

/// setupDraggable: the header moves the box (`transform: translate`).
const DRAG_JS: &str = "if (!window.__pwCharacterDrag) {
  window.__pwCharacterDrag = true;
  let dragging = false, ix = 0, iy = 0, x = 0, y = 0;
  const header = () => document.querySelector('#characterBuilderModal .character-builder-header');
  document.addEventListener('mousedown', e => {
    const h = header();
    if (!h || !h.contains(e.target) || e.target.classList.contains('close-btn')) return;
    const content = h.closest('.character-builder-modal-content');
    const m = /translate\\((-?[\\d.]+)px, (-?[\\d.]+)px\\)/.exec(content.style.transform || '');
    x = m ? +m[1] : 0; y = m ? +m[2] : 0;
    ix = e.clientX - x; iy = e.clientY - y;
    dragging = true;
    h.style.cursor = 'grabbing';
  });
  document.addEventListener('mousemove', e => {
    if (!dragging) return;
    e.preventDefault();
    x = e.clientX - ix; y = e.clientY - iy;
    const content = document.querySelector('#characterBuilderModal .character-builder-modal-content');
    if (content) content.style.transform = `translate(${x}px, ${y}px)`;
  });
  document.addEventListener('mouseup', () => {
    if (!dragging) return;
    dragging = false;
    const h = header();
    if (h) h.style.cursor = 'move';
  });
}";

#[component]
pub fn CharacterBuilder() -> Element {
    let mut ui = use_context::<Ui>();
    let b = ui.builder.read();
    if !b.open {
        return rsx! {};
    }
    let preview = ch::prompt(&b.form);
    let current_id = b.current.id().to_string();
    // Update and Add to Board act on a saved, selected character (a new
    // one already has an id, but no file yet).
    let none_selected = b.current.get("filePath").is_empty();
    // Why Save is off, shown beside it rather than after a click.
    let refused = ch::check_save(&b.form, b.current.id(), &b.characters).err();
    let can_clear = dirty(&b) || !none_selected;
    let blank = ch::prompt(&b.form).trim().is_empty();
    let unchanged = !none_selected && !dirty(&b);
    let add_to_comic = b.add_to_comic;
    let folders = pw_core::comic_projects::list(&ui.data.read());
    let library_folder = b.library_folder.as_deref().unwrap_or("all").to_owned();
    let project_folder = b.project_folder.clone();
    let project_available = folders.iter().any(|(id, _)| *id == project_folder);
    let characters: Vec<_> = b.characters.iter().enumerate()
        .filter(|(_, character)| b.library_folder.as_deref().is_none_or(|id| character.project_id() == id))
        .map(|(i, character)| (i, character.clone()))
        .collect();
    let form = b.form.clone();
    let content_style = b.closed_once.then_some("transform: translate(0px, 0px);");
    rsx! {
        div {
            id: "characterBuilderModal",
            class: "character-builder-modal", role: "dialog", aria_modal: "true",
            style: "display: flex;",
            onclick: move |_| close(ui),
            div {
                class: "character-builder-modal-content",
                style: content_style,
                onmounted: move |_| {
                    document::eval(DRAG_JS);
                },
                onclick: move |e| e.stop_propagation(),
                div { class: "character-builder-header",
                    h2 { "Character Builder" }
                    button {
                        class: "close-btn dialog-close",
                        id: "closeCharacterBuilder",
                        title: "Close (Esc)",
                        aria_label: "Close Character Builder",
                        onclick: move |_| close(ui),
                        Icon { name: "x" }
                    }
                }
                div { class: "character-builder-body",
                    div { class: "character-builder-left",
                        div { class: "character-builder-section",
                            div { class: "character-library-header",
                                h3 { "Library" }
                                // Starts a blank character; unsaved changes are
                                // confirmed first. (Was "Clear" in the footer.)
                                button {
                                    id: "clearCharacterBtn",
                                    class: "character-builder-btn character-builder-ghost",
                                    title: "Start a new, empty character",
                                    disabled: !can_clear,
                                    onclick: move |_| ask_clear(ui),
                                    Icon { name: "plus" }
                                    "New character"
                                }
                            }
                            div { class: "form-group character-library-folder",
                                label { r#for: "characterLibraryFolder", "Library folder" }
                                select {
                                    id: "characterLibraryFolder",
                                    value: "{library_folder}",
                                    onchange: move |e| {
                                        let folder = e.value();
                                        let mut builder = ui.builder.write();
                                        let fresh = builder.current.get("filePath").is_empty() && !dirty(&builder);
                                        builder.library_folder = (folder != "all").then_some(folder);
                                        if fresh {
                                            builder.new_in_folder();
                                        }
                                    },
                                    option { value: "all", selected: library_folder == "all", "All characters" }
                                    option { value: "", selected: library_folder.is_empty(), "Shared characters" }
                                    optgroup { label: "Comic projects",
                                        for (id, title) in &folders {
                                            option { key: "{id}", value: "{id}", selected: *id == library_folder, "{title}" }
                                        }
                                    }
                                }
                            }
                            div { id: "characterLibrary", class: "character-library",
                                if characters.is_empty() {
                                    div { class: "character-item",
                                        div { class: "character-info",
                                            div { class: "character-name", "No characters in this folder" }
                                            div { class: "character-description",
                                                "Create a character here or browse another folder."
                                            }
                                        }
                                    }
                                }
                                for (i, c) in characters {
                                    LibraryItem { key: "{c.id()}", i, selected: c.id() == current_id, character: c }
                                }
                            }
                        }
                    }
                    div { class: "character-builder-right",
                        div { class: "character-builder-section",
                            h3 { "Editor" }
                            div { id: "characterEditor", class: "character-editor",
                                div { class: "character-form-section",
                                    for (label, id, placeholder, f) in INPUTS {
                                        div { class: "form-group",
                                            label { r#for: id, "{label}" }
                                            input {
                                                r#type: "text",
                                                id,
                                                // No browser list of past entries over the fields.
                                                autocomplete: "off",
                                                // Blank @ name: the one it gets, from the first name.
                                                placeholder: match form[0].split_whitespace().next() {
                                                    Some(first) if f == 13 => format!("@{} (blank: from the first name)", first.to_lowercase()),
                                                    _ => placeholder.to_string(),
                                                },
                                                value: "{form[f]}",
                                                oninput: move |e| ui.builder.write().form[f] = e.value(),
                                            }
                                        }
                                    }
                                    div { class: "form-group",
                                        label { r#for: "characterProjectFolder", "Project folder" }
                                        select {
                                            id: "characterProjectFolder",
                                            value: "{project_folder}",
                                            onchange: move |e| ui.builder.write().project_folder = e.value(),
                                            option { value: "", selected: project_folder.is_empty(), "Shared characters" }
                                            if !project_folder.is_empty() && !project_available {
                                                option { value: "{project_folder}", selected: true, "Unavailable project" }
                                            }
                                            for (id, title) in &folders {
                                                option { key: "{id}", value: "{id}", selected: *id == project_folder, "{title}" }
                                            }
                                        }
                                    }
                                }
                                // Second column: the prompt being built stays in
                                // view beside the fields, the images under it.
                                div { class: "character-side",
                                    div { class: "character-preview-section",
                                        h4 { "Prompt preview" }
                                        div { id: "characterPreview",
                                            class: if preview.trim().is_empty() { "character-preview-text empty" } else { "character-preview-text" },
                                            aria_live: "polite",
                                            if preview.trim().is_empty() { "Fill in the fields to build the character's prompt." } else { "{preview}" }
                                        }
                                    }
                                    div { class: "form-group",
                                        label { "Character images" }
                                        div { class: "character-image-sections",
                                            ImageSlot { n: 1 }
                                            for n in shown_reference_slots(&ui.builder.read()) {
                                                ImageSlot { key: "{n}", n }
                                            }
                                        }
                                    }
                                }
                            }
                            // One footer: the outputs as quiet buttons, Add to
                            // Board, then the one primary, Save.
                            div { class: "character-builder-actions",
                                if let Some(why) = refused.clone().filter(|_| !blank) {
                                    span { id: "characterSaveHint", class: "promptkit-field-error", role: "status", "{why}" }
                                }
                                div { class: "main-actions",
                                    button {
                                        id: "copyToClipboardBtn",
                                        class: "character-builder-btn character-builder-ghost",
                                        title: "Copy the character prompt",
                                        disabled: blank,
                                        onclick: move |_| copy(ui),
                                        Icon { name: "copy" }
                                        "Copy character"
                                    }
                                    button {
                                        id: "exportMarkdownBtn",
                                        class: "character-builder-btn character-builder-ghost",
                                        title: "Export the character to a Markdown file",
                                        disabled: blank,
                                        onclick: move |_| export_markdown(ui),
                                        Icon { name: "file-text" }
                                        "Export"
                                    }
                                    button {
                                        id: "cancelCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-secondary",
                                        title: "Close without saving (Esc)",
                                        onclick: move |_| close(ui),
                                        "Cancel"
                                    }
                                    if add_to_comic.is_none() {
                                        button {
                                            id: "addToBoardBtn",
                                            class: "character-builder-btn character-builder-btn-secondary",
                                            // A new character is saved first, then added.
                                            disabled: blank || (none_selected && refused.is_some()),
                                            title: "Put this character on the board",
                                            onclick: move |_| {
                                                if none_selected && !save(ui) {
                                                    return;
                                                }
                                                add_to_board(ui);
                                            },
                                            if none_selected { "Save and add to board" } else { "Add to board" }
                                        }
                                    }
                                    button {
                                        id: "saveCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-primary",
                                        title: if add_to_comic.is_some() { "Add this character to the comic page" } else if none_selected { "Save as a new character in the library" } else if unchanged { "No changes to save" } else { "Save changes to this character" },
                                        // A saved character with no edits has nothing to save.
                                        disabled: refused.is_some() || (unchanged && add_to_comic.is_none()),
                                        aria_describedby: if refused.is_some() && !blank { "characterSaveHint" } else { "" },
                                        onclick: move |_| {
                                            if !unchanged && !save(ui) {
                                                return;
                                            }
                                            if let Some(add) = add_to_comic {
                                                if !*ui.comic_view.peek() {
                                                    ui.toast("info", "Open the comic page to add the saved character.");
                                                    return;
                                                }
                                                let character = ui.builder.peek().current.id().to_owned();
                                                if add.call(character) {
                                                    close(ui);
                                                }
                                            }
                                        },
                                        if add_to_comic.is_some() {
                                            if unchanged { "Add to page" } else { "Save and add to page" }
                                        } else if none_selected { "Save character" } else { "Save changes" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LibraryItem(i: usize, selected: bool, character: Character) -> Element {
    let ui = use_context::<Ui>();
    let name = match character.get("name") {
        "" => "Unnamed character".to_string(),
        n => n.to_string(),
    };
    let image = character.display_image_path().to_string();
    // loadCharacterImage: shown once loaded, hidden if the file is gone.
    let url = ui.builder.read().urls.get(&image).cloned().flatten();
    let (src, shown) = match url {
        Some(u) => (u, "display: block;"),
        None => (String::new(), "display: none;"),
    };
    let id = character.id().to_string();
    let (dup_id, del_id) = (id.clone(), id.clone());
    rsx! {
        div {
            class: if selected { "character-item selected" } else { "character-item" },
            onclick: move |_| select(ui, i),
            div { class: "character-image-container",
                if image.is_empty() {
                    div { class: "character-library-image-placeholder",
                        i { "data-feather": "user", Icon { name: "user" } }
                    }
                } else {
                    img {
                        src: "{src}",
                        alt: "{name}",
                        class: "character-library-image",
                        "data-image-path": "{image}",
                        style: shown,
                    }
                }
            }
            // The keyboard way in: the name and description are one
            // button that loads the character (the row also takes a click).
            button {
                r#type: "button",
                class: "character-info character-select",
                aria_current: if selected { "true" } else { "false" },
                aria_label: if selected { "{name}, in the editor" } else { "Edit {name}" },
                onclick: move |e| {
                    e.stop_propagation();
                    select(ui, i);
                },
                span { class: "character-name", "{name}" }
                span { class: "character-description", "{character.description()}" }
            }
            div { class: "character-actions",
                button {
                    class: "character-action-btn secondary",
                    "data-action": "duplicate",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        duplicate(ui, dup_id.clone());
                    },
                    title: "Duplicate {name}",
                    aria_label: "Duplicate {name}",
                    Icon { name: "copy" }
                }
                button {
                    class: "character-action-btn danger",
                    "data-action": "delete",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        ask_delete(ui, del_id.clone());
                    },
                    title: "Delete {name}",
                    aria_label: "Delete {name}",
                    Icon { name: "trash-2" }
                }
            }
        }
    }
}

fn image_label(slot: u8) -> String {
    // The same names as everywhere else: the Generate panel's Use as list,
    // the toasts, the pickers.
    if slot == 1 { "Profile picture".into() } else { format!("Reference picture {}", slot - 1) }
}

/// Which reference slots to show: those with a picture, then one empty
/// one to add the next, up to four.
fn shown_reference_slots(b: &Builder) -> Vec<u8> {
    let filled = |n: u8| b.slot_url(usize::from(n)).is_some();
    let mut slots: Vec<u8> = ch::REFERENCE_SLOTS.into_iter().filter(|&n| filled(n)).collect();
    if let Some(free) = ch::REFERENCE_SLOTS.into_iter().find(|&n| !filled(n)) {
        slots.push(free);
    }
    slots
}

/// The display image (slot 1) and up to four named reference pictures
/// (slots 2-5; slot 2 is what older characters call the reference sheet).
#[component]
fn ImageSlot(n: u8) -> Element {
    let mut ui = use_context::<Ui>();
    let (url, cleared, name) = {
        let b = ui.builder.read();
        (b.slot_url(usize::from(n)), b.cleared[usize::from(n) - 1], b.current.get(&format!("imageName{n}")).to_string())
    };
    let shown = url.is_some();
    let label = image_label(n);
    let purpose = if n == 1 { "Shown in the library and cast." } else { "A look for model edits: an outfit, a scene, a character sheet." };
    rsx! {
        // No image yet: only the Choose button, in a small row.
        div { class: if shown { "character-image-section" } else { "character-image-section empty" },
            div { class: "character-image-role",
                strong { "{label}" }
                span { "{purpose}" }
            }
            if n > 1 && shown {
                // Its name shows wherever a picture is picked.
                input { class: "character-image-name", id: "characterImageName{n}", r#type: "text",
                    placeholder: "Name, e.g. Winter coat", value: "{name}", aria_label: "Name of {label}",
                    oninput: move |e| { ui.builder.write().current.data.insert(format!("imageName{n}"), serde_json::json!(e.value())); } }
            }
            div { class: "character-image-preview", id: "characterImagePreview{n}",
                if let Some(src) = url {
                    img {
                        src: "{src}",
                        alt: "{label}",
                        class: if n > 1 { "character-sheet-preview" } else { "character-display-preview" },
                    }
                } else if !cleared {
                    // feather.replace() swaps the <i> for the <svg>.
                    div { class: "image-placeholder",
                        Icon { name: "image" }
                        span { "No image" }
                    }
                }
            }
            input {
                r#type: "file",
                id: "characterImage{n}",
                accept: "image/*",
                style: "display: none",
                onchange: move |e| picked(ui, usize::from(n), e.files()),
                onmounted: move |_| watch_input(ui, usize::from(n)),
            }
            div { class: "image-section-buttons",
                button {
                    r#type: "button",
                    id: "characterImageBtn{n}",
                    class: "character-image-btn",
                    aria_label: if shown { "Change {label}" } else { "Choose {label}" },
                    onclick: move |_| {
                        document::eval(&format!("document.getElementById('characterImage{n}').click()"));
                    },
                    if shown { "Change" } else { "Choose image" }
                }
                button {
                    r#type: "button",
                    id: "removeImageBtn{n}",
                    class: "character-image-remove",
                    aria_label: "Remove {label}",
                    style: if shown { "display: inline-block;" } else { "display: none" },
                    onclick: move |_| ask_remove_image(ui, n),
                    "Remove"
                }
            }
        }
    }
}
