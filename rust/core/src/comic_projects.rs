//! Comic project discovery and ordered comic-book archives.

use crate::{comic, store::Store};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};
use zip::{ZipWriter, write::SimpleFileOptions};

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
    create_with_pages(library, title, "", &[first])
}

pub fn create_with_pages(
    library: &Path,
    title: &str,
    style: &str,
    pages: &[comic::Page],
) -> io::Result<String> {
    let title = free_title(library, title, None)?;
    let first = pages.first().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "A comic needs at least one page",
        )
    })?;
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
                book: comic::Book::default(),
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

/// Publish every page in reading order, refusing incomplete issues.
pub fn export(data: &Path, destination: &Path) -> io::Result<usize> {
    export_pages(data, destination, false)
}

pub fn export_approved(data: &Path, destination: &Path) -> io::Result<usize> {
    export_pages(data, destination, true)
}

fn export_pages(data: &Path, destination: &Path, approved_only: bool) -> io::Result<usize> {
    let files = comic::pages(data)
        .into_iter()
        .map(|page| {
            let history = comic::renders(data, page.id());
            let preferred = if approved_only {
                Some(page.approved_render().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("{} needs approval", page.name),
                    )
                })?)
            } else {
                page.preferred_render.as_deref()
            };
            let chosen = if let Some(id) = preferred {
                history.iter().find(|render| render.id == id)
            } else {
                history.first()
            };
            chosen
                .and_then(|render| comic::render_image(data, page.id(), &render.id))
                .map(|(path, _)| path)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotFound,
                        format!("{} has no available render to export", page.name),
                    )
                })
        })
        .collect::<io::Result<Vec<_>>>()?;
    if files.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "This comic has no saved pages",
        ));
    }
    // The save dialog has already asked before replacing a file. Written
    // beside the destination and renamed, so a failed export leaves the old
    // archive as it was.
    let mut name = destination.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = destination.with_file_name(name);
    let result = (|| {
        let mut zip = ZipWriter::new(File::create(&part)?);
        for (index, path) in files.iter().enumerate() {
            let extension = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("png");
            zip.start_file(
                format!("{:04}.{extension}", index + 1),
                SimpleFileOptions::default(),
            )?;
            io::copy(&mut File::open(path)?, &mut zip)?;
        }
        zip.finish()?.sync_all()?;
        fs::rename(&part, destination)?;
        Ok(files.len())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}
