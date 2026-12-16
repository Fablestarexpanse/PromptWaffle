//! Comic project discovery: the comics in a library, and which one is open.

use crate::{comic, store::Store};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const DEFAULT: &str = "default";

pub fn data_for(library: &Path, id: &str) -> Option<PathBuf> {
    if id == DEFAULT {
        return Some(library.to_owned());
    }
    if id.len() != 16 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let path = library.join("comics/projects").join(id);
    path.join("title.txt").is_file().then_some(path)
}

pub fn list(library: &Path) -> Vec<(String, String)> {
    let mut projects: Vec<_> = fs::read_dir(library.join("comics/projects"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            let path = data_for(library, &id)?;
            let title = fs::read_to_string(path.join("title.txt")).ok()?;
            Some((id, title))
        })
        .collect();
    projects.sort_by_key(|(_, title)| title.to_lowercase());
    projects.insert(0, (DEFAULT.into(), "Original comic".into()));
    projects
}

pub fn create(library: &Path, title: &str) -> io::Result<String> {
    let first = comic::Page::new("Page 1", comic::first_layout(library));
    create_with_pages(library, title, "", &[first], comic::Book::default())
}

pub fn create_with_pages(
    library: &Path,
    title: &str,
    style: &str,
    pages: &[comic::Page],
    book: comic::Book,
) -> io::Result<String> {
    let title = free_title(library, title, None)?;
    // A script that starts at a later page ("Page 3", written to follow a
    // comic's Page 2) starts this new comic at Page 1.
    let pages: Vec<comic::Page> = pages.iter().enumerate().map(|(i, page)| {
        let mut page = page.clone();
        if let Some(name) = comic::renumbered(&page.name, i + 1) {
            page.name = name;
        }
        page
    }).collect();
    let pages = pages.as_slice();
    let first = pages.first().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "A comic needs at least one page",
        )
    })?;
    // Two pages with one name would share a file: the second would be lost.
    let mut names: Vec<String> = pages.iter().map(|page| page.name.trim().to_lowercase()).collect();
    names.sort();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Two pages have the same name"));
    }
    let parent = library.join("comics/projects");
    let id = first.id().to_owned();
    let path = parent.join(&id);
    fs::create_dir_all(&parent)?;
    fs::create_dir(&path)?;
    let result = (|| {
        for page in pages {
            comic::save_page(&path, page)?;
        }
        comic::save_comic(
            &path,
            &comic::Comic {
                style: style.into(),
                page: first.name.clone(),
                order: Vec::new(),
                lettering_style: String::new(),
                book,
            },
        )?;
        // The title is the discovery marker. Until this final step the project is hidden.
        fs::write(path.join("title.txt"), title)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&path);
    }
    result?;
    Ok(id)
}

/// The title trimmed, or why it cannot be used: empty, too long, or taken
/// by a comic other than `own`.
pub(crate) fn free_title<'a>(library: &Path, title: &'a str, own: Option<&str>) -> io::Result<&'a str> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.contains(['\r', '\n']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a comic title from 1 to 120 characters",
        ));
    }
    if list(library)
        .iter()
        .any(|(id, existing)| Some(id.as_str()) != own && existing.eq_ignore_ascii_case(title))
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "A comic already has that title",
        ));
    }
    Ok(title)
}

/// The original comic is the library's own `comics` folder: it has no title
/// file to change and is not a folder that can be taken away.
fn project_dir(library: &Path, id: &str) -> io::Result<PathBuf> {
    if id == DEFAULT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The original comic cannot be renamed or deleted",
        ));
    }
    data_for(library, id).ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "This comic is missing from the library")
    })
}

pub fn rename(library: &Path, id: &str, title: &str) -> io::Result<()> {
    let path = project_dir(library, id)?;
    let title = free_title(library, title, Some(id))?;
    fs::write(path.join("title.txt"), title)
}

/// Delete a comic with its pages and renders. The title file goes first, so
/// a folder the filesystem will not fully remove is no longer listed.
pub fn delete(library: &Path, id: &str) -> io::Result<()> {
    let path = project_dir(library, id)?;
    let title = fs::read_to_string(path.join("title.txt")).unwrap_or_default();
    comic::bin(library, comic::TrashKind::Comic, title.trim(), &[format!("comics/projects/{id}")])
}

pub fn active(library: &Path) -> String {
    let id = fs::read_to_string(library.join("comics/active.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<String>(&text).ok());
    id.filter(|id| data_for(library, id).is_some())
        .unwrap_or_else(|| DEFAULT.into())
}

pub fn set_active(library: &Path, id: &str) -> io::Result<()> {
    if data_for(library, id).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "This comic is missing from the library",
        ));
    }
    fs::create_dir_all(library.join("comics"))?;
    Store::write_json(&library.join("comics/active.json"), &serde_json::json!(id))
}
