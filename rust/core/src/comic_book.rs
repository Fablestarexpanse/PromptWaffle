//! The finished book: each page's chosen picture, bundled for a reader.

use crate::comic::{self, Book};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    /// A fixed-layout e-book, one page a screen.
    Epub,
    /// A comic archive with a `ComicInfo.xml`.
    Cbz,
    Pdf,
    /// Numbered pictures in a folder.
    Folder,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Epub, Format::Cbz, Format::Pdf, Format::Folder];

    /// The file ending, or `None` for a folder.
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Format::Epub => Some("epub"),
            Format::Cbz => Some("cbz"),
            Format::Pdf => Some("pdf"),
            Format::Folder => None,
        }
    }
}

/// One page as the proof shows it.
#[derive(Clone, PartialEq, Debug)]
pub struct ProofPage {
    pub name: String,
    pub id: String,
    /// The picture that would be exported: the preferred render, or the newest.
    pub render: Option<String>,
    pub approved: bool,
    pub note: String,
    /// The chapter that starts on this page, if one does.
    pub chapter: String,
    /// Lettering is placed on that picture but not drawn: the book would
    /// have the page without its words.
    pub words_waiting: bool,
    /// Lettering is placed, but for panels moved since that picture was
    /// made: it cannot be drawn on it until the art matches again.
    pub words_stale: bool,
}

/// Every page in reading order with the picture an export would use.
pub fn proof(data: &Path) -> Vec<ProofPage> {
    comic::pages(data)
        .into_iter()
        .map(|page| {
            let render = chosen(data, &page);
            let shown = render.as_deref().and_then(|id| comic::renders(data, page.id()).into_iter().find(|r| r.id == id));
            let words_waiting = shown.as_ref().is_some_and(|r| page.words_to_draw(r).is_some());
            let words_stale = shown.as_ref().is_some_and(|r| {
                !matches!(r.output, comic::Output::LetteringEdit | comic::Output::LetteringOverlay)
                    && page.lettering_plan(r).is_some_and(|plan| !plan.editable && !plan.panels.is_empty())
            });
            ProofPage {
                words_waiting,
                words_stale,
                approved: page.approved_render().is_some(),
                id: page.id().to_owned(),
                note: page.note.clone(),
                chapter: page.chapter.trim().to_owned(),
                name: page.name,
                render,
            }
        })
        .collect()
}

/// The picture an export uses for `page`: the preferred render, or the newest.
fn chosen(data: &Path, page: &comic::Page) -> Option<String> {
    let history = comic::renders(data, page.id());
    page.preferred_render
        .as_ref()
        .filter(|id| history.iter().any(|render| &render.id == *id))
        .or(history.first().map(|render| &render.id))
        .cloned()
}

struct Art {
    name: String,
    chapter: String,
    path: PathBuf,
    extension: String,
    width: u32,
    height: u32,
}

/// Each page's picture; with `approved_only`, its approved one, and a page
/// without approval refuses.
fn art(data: &Path, approved_only: bool) -> io::Result<Vec<Art>> {
    let pages = comic::pages(data);
    if pages.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "This comic has no saved pages"));
    }
    pages
        .into_iter()
        .map(|page| {
            let render = if approved_only {
                let unapproved = || io::Error::new(io::ErrorKind::InvalidInput, format!("{} needs approval", page.name));
                Some(page.approved_render().ok_or_else(unapproved)?.to_owned())
            } else {
                chosen(data, &page)
            };
            let missing = || io::Error::new(io::ErrorKind::NotFound, format!("{} has no picture to export", page.name));
            let (path, _) = render
                .as_deref()
                .and_then(|render| comic::render_image(data, page.id(), render))
                .ok_or_else(missing)?;
            let (width, height) = image::image_dimensions(&path)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {error}", page.name)))?;
            let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("png").to_owned();
            Ok(Art { name: page.name, chapter: page.chapter, path, extension, width, height })
        })
        .collect()
}

/// Write the book to `destination` (a folder for [`Format::Folder`], a file
/// otherwise) and say how many pages went in. `title` stands in when the
/// book's own title is empty. Unapproved pages are exported like the rest; a
/// page with no picture at all refuses the export.
pub fn export(data: &Path, title: &str, destination: &Path, format: Format) -> io::Result<usize> {
    bundle(data, title, destination, format, false)
}

/// As [`export`], with each page's approved picture; a page not approved
/// refuses the export.
pub fn export_approved(data: &Path, title: &str, destination: &Path, format: Format) -> io::Result<usize> {
    bundle(data, title, destination, format, true)
}

fn bundle(data: &Path, title: &str, destination: &Path, format: Format, approved_only: bool) -> io::Result<usize> {
    let mut book = comic::load_comic(data).book;
    if book.title.trim().is_empty() {
        book.title = title.to_owned();
    }
    let pages = art(data, approved_only)?;
    let mut name = destination.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = destination.with_file_name(name);
    if format == Format::Folder {
        return folder(&pages, destination, &part);
    }
    // The save dialog has already asked before replacing a file. Written
    // beside the destination and renamed, so a failed export leaves the old
    // file as it was.
    let result = (|| {
        let file = File::create(&part)?;
        match format {
            Format::Epub => epub(file, &book, &pages)?,
            Format::Cbz => cbz(file, &book, &pages)?,
            _ => pdf(file, &book, &pages)?,
        }
        .sync_all()?;
        fs::rename(&part, destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map(|()| pages.len())
}

/// The pictures in a fresh folder, swapped in for `destination` once all are
/// written: a shorter export never leaves an earlier one's last pages behind.
/// A folder that holds anything but an earlier export's pictures is refused.
fn folder(pages: &[Art], destination: &Path, part: &Path) -> io::Result<usize> {
    let ours = |entry: &fs::DirEntry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // Windows and macOS put these into picture folders on their own.
        if ["desktop.ini", "thumbs.db", ".ds_store"].contains(&name.as_str()) {
            return true;
        }
        let (stem, extension) = name.split_once('.').unwrap_or((&name, ""));
        entry.path().is_file() && stem.len() == 4 && stem.bytes().all(|b| b.is_ascii_digit())
            && ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&extension)
    };
    if destination.exists() && !fs::read_dir(destination)?.flatten().all(|entry| ours(&entry)) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!(
            "{} already holds other files. Choose another place, or move them out first.", destination.display())));
    }
    let _ = fs::remove_dir_all(part);
    let written = (|| {
        fs::create_dir_all(part)?;
        for (index, page) in pages.iter().enumerate() {
            fs::copy(&page.path, part.join(format!("{:04}.{}", index + 1, page.extension)))?;
        }
        Ok(())
    })();
    if let Err(error) = written {
        let _ = fs::remove_dir_all(part);
        return Err(error);
    }
    // From here the new pictures are whole in the ".part" folder, which is
    // left in place if the swap fails.
    // The old export is moved aside before the new one goes in, so a picture
    // held open in a viewer cannot leave it half deleted.
    let old = part.with_extension("old");
    if destination.exists() {
        let _ = fs::remove_dir_all(&old);
        fs::rename(destination, &old)?;
    }
    if let Err(error) = fs::rename(part, destination) {
        if old.exists() {
            let _ = fs::rename(&old, destination);
        }
        return Err(error);
    }
    let _ = fs::remove_dir_all(&old);
    Ok(pages.len())
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn entry(zip: &mut ZipWriter<File>, name: &str, text: &str) -> io::Result<()> {
    zip.start_file(name, SimpleFileOptions::default())?;
    zip.write_all(text.as_bytes())
}

fn cbz(file: File, book: &Book, pages: &[Art]) -> io::Result<File> {
    let mut zip = ZipWriter::new(file);
    for (index, page) in pages.iter().enumerate() {
        zip.start_file(format!("{:04}.{}", index + 1, page.extension), SimpleFileOptions::default())?;
        io::copy(&mut File::open(&page.path)?, &mut zip)?;
    }
    // Elements in the order the ComicInfo schema lists them.
    let mut info = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo>\n");
    let tags = book.tag_list().join(", ");
    let pairs = [
        ("Title", book.title.as_str()),
        ("Series", &book.series),
        ("Number", &book.issue),
        ("Summary", &book.summary),
        // ComicInfo has no rights element; Notes is where readers show it.
        ("Notes", &book.rights),
        ("Year", book.year_number().unwrap_or("")),
        ("Writer", &book.author),
        ("Penciller", &book.artist),
        ("Letterer", &book.letterer),
        ("Publisher", &book.publisher),
        ("Genre", &book.genre),
        ("Tags", &tags),
        ("Web", &book.website),
    ];
    for (tag, value) in pairs {
        if !value.trim().is_empty() {
            info.push_str(&format!("<{tag}>{}</{tag}>\n", xml(value.trim())));
        }
    }
    info.push_str(&format!("<PageCount>{}</PageCount>\n", pages.len()));
    if !book.language.trim().is_empty() {
        info.push_str(&format!("<LanguageISO>{}</LanguageISO>\n", book.language_tag()));
    }
    if book.rtl {
        info.push_str("<Manga>YesAndRightToLeft</Manga>\n");
    }
    if let Some(rating) = comic::AGE_RATINGS.iter().find(|r| **r == book.age_rating.trim()) {
        info.push_str(&format!("<AgeRating>{rating}</AgeRating>\n"));
    }
    info.push_str("</ComicInfo>\n");
    entry(&mut zip, "ComicInfo.xml", &info)?;
    Ok(zip.finish()?)
}

/// Now, as `2026-12-10T08:30:00Z`.
fn utc_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs / 86400, secs % 86400);
    // Days since 1970 to a calendar date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// The same book exported twice keeps its identity, so a reader replaces
/// the old copy instead of shelving a second one.
fn book_id(book: &Book) -> String {
    let mut digest = Sha256::new();
    for part in [&book.title, &book.author, &book.series, &book.issue] {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    let hex: String = digest.finalize().iter().take(16).map(|byte| format!("{byte:02x}")).collect();
    format!("urn:uuid:{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

fn epub(file: File, book: &Book, pages: &[Art]) -> io::Result<File> {
    let mut zip = ZipWriter::new(file);
    // First and uncompressed, which is how a reader recognises an EPUB.
    zip.start_file("mimetype", SimpleFileOptions::default().compression_method(CompressionMethod::Stored))?;
    zip.write_all(b"application/epub+zip")?;
    entry(
        &mut zip,
        "META-INF/container.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n",
    )?;
    let (mut manifest, mut spine, mut toc) = (String::new(), String::new(), String::new());
    // A book with chapters lists its chapters, each with its pages under it;
    // one without lists its pages as before.
    let chapters = pages.iter().any(|page| !page.chapter.is_empty());
    let mut in_chapter = false;
    for (index, page) in pages.iter().enumerate() {
        let n = index + 1;
        // EPUB readers are not required to show BMP, so that one becomes PNG.
        let bmp = page.extension.eq_ignore_ascii_case("bmp");
        let extension = if bmp { "png" } else { page.extension.as_str() };
        let mime = match extension.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        };
        zip.start_file(format!("OEBPS/i{n:04}.{extension}"), SimpleFileOptions::default())?;
        if bmp {
            let mut png = io::Cursor::new(Vec::new());
            image::open(&page.path)
                .and_then(|picture| picture.write_to(&mut png, image::ImageFormat::Png))
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {error}", page.name)))?;
            zip.write_all(png.get_ref())?;
        } else {
            io::copy(&mut File::open(&page.path)?, &mut zip)?;
        }
        let (width, height, name) = (page.width, page.height, xml(&page.name));
        entry(
            &mut zip,
            &format!("OEBPS/p{n:04}.xhtml"),
            &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><meta charset=\"UTF-8\"/><title>{name}</title><meta name=\"viewport\" content=\"width={width}, height={height}\"/><style>html,body{{margin:0;padding:0}}img{{display:block;width:{width}px;height:{height}px}}</style></head><body><img src=\"i{n:04}.{extension}\" alt=\"{name}\"/></body></html>\n"
            ),
        )?;
        let cover = if index == 0 { " properties=\"cover-image\"" } else { "" };
        manifest.push_str(&format!(
            "<item id=\"p{n:04}\" href=\"p{n:04}.xhtml\" media-type=\"application/xhtml+xml\"/>\n<item id=\"i{n:04}\" href=\"i{n:04}.{extension}\" media-type=\"{mime}\"{cover}/>\n"
        ));
        spine.push_str(&format!("<itemref idref=\"p{n:04}\"/>\n"));
        if chapters && (index == 0 || !page.chapter.is_empty()) {
            if in_chapter {
                toc.push_str("</ol></li>\n");
            }
            let chapter = if page.chapter.is_empty() { "Opening".to_string() } else { xml(&page.chapter) };
            toc.push_str(&format!("<li><a href=\"p{n:04}.xhtml\">{chapter}</a><ol>\n"));
            in_chapter = true;
        }
        toc.push_str(&format!("<li><a href=\"p{n:04}.xhtml\">{name}</a></li>\n"));
    }
    if in_chapter {
        toc.push_str("</ol></li>\n");
    }
    let title = xml(book.title.trim());
    entry(
        &mut zip,
        "OEBPS/nav.xhtml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><meta charset=\"UTF-8\"/><title>{title}</title></head><body><nav epub:type=\"toc\"><h1>{title}</h1><ol>\n{toc}</ol></nav></body></html>\n"
        ),
    )?;
    let mut details = String::new();
    if !book.author.trim().is_empty() {
        details.push_str(&format!("<dc:creator>{}</dc:creator>\n", xml(book.author.trim())));
    }
    for (id, name, role) in [("artist", &book.artist, "ill"), ("letterer", &book.letterer, "ctb")] {
        if !name.trim().is_empty() {
            details.push_str(&format!(
                "<dc:contributor id=\"{id}\">{}</dc:contributor>\n<meta refines=\"#{id}\" property=\"role\" scheme=\"marc:relators\">{role}</meta>\n",
                xml(name.trim())
            ));
        }
    }
    if !book.summary.trim().is_empty() {
        details.push_str(&format!("<dc:description>{}</dc:description>\n", xml(book.summary.trim())));
    }
    if !book.publisher.trim().is_empty() {
        details.push_str(&format!("<dc:publisher>{}</dc:publisher>\n", xml(book.publisher.trim())));
    }
    if let Some(year) = book.year_number() {
        details.push_str(&format!("<dc:date>{year}</dc:date>\n"));
    }
    for subject in std::iter::once(book.genre.trim()).filter(|g| !g.is_empty()).chain(book.tag_list()) {
        details.push_str(&format!("<dc:subject>{}</dc:subject>\n", xml(subject)));
    }
    if !book.rights.trim().is_empty() {
        details.push_str(&format!("<dc:rights>{}</dc:rights>\n", xml(book.rights.trim())));
    }
    if !book.series.trim().is_empty() {
        details.push_str(&format!(
            "<meta property=\"belongs-to-collection\" id=\"series\">{}</meta>\n<meta refines=\"#series\" property=\"collection-type\">series</meta>\n",
            xml(book.series.trim())
        ));
        // A position has to be a number; "1A" is left out rather than written wrong.
        if let Ok(position) = book.issue.trim().parse::<f64>() {
            details.push_str(&format!("<meta refines=\"#series\" property=\"group-position\">{position}</meta>\n"));
        }
    }
    let direction = if book.rtl { "rtl" } else { "ltr" };
    let language = book.language_tag();
    entry(
        &mut zip,
        "OEBPS/content.opf",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"id\">{}</dc:identifier>\n<dc:title>{title}</dc:title>\n<dc:language>{language}</dc:language>\n{details}<meta property=\"dcterms:modified\">{}</meta>\n<meta property=\"rendition:layout\">pre-paginated</meta>\n<meta property=\"rendition:orientation\">auto</meta>\n<meta property=\"rendition:spread\">landscape</meta>\n<meta name=\"cover\" content=\"i0001\"/>\n</metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n{manifest}</manifest>\n<spine page-progression-direction=\"{direction}\">\n{spine}</spine>\n</package>\n",
            book_id(book),
            utc_now()
        ),
    )?;
    Ok(zip.finish()?)
}

/// A PDF text string: UTF-16 in hex, so any title is safe.
fn pdf_text(text: &str) -> String {
    let hex: String = text.encode_utf16().map(|unit| format!("{unit:04X}")).collect();
    format!("<FEFF{hex}>")
}

/// One page a sheet, each picture stored as a JPEG at 300 to the inch.
fn pdf(mut file: File, book: &Book, pages: &[Art]) -> io::Result<File> {
    // Objects 1 to 3 are the catalog, the page list and the details; each
    // page then takes three: the sheet, what is drawn on it, the picture.
    // A book with chapters ends with its bookmarks: their root, then one a
    // chapter, with "Opening" for pages before the first, as in the EPUB.
    let mut chapters: Vec<(usize, &str)> = pages
        .iter()
        .enumerate()
        .filter(|(_, page)| !page.chapter.is_empty())
        .map(|(index, page)| (index, page.chapter.as_str()))
        .collect();
    if chapters.first().is_some_and(|(index, _)| *index > 0) {
        chapters.insert(0, (0, "Opening"));
    }
    let outline = 4 + pages.len() * 3;
    let bookmarks = if chapters.is_empty() { 0 } else { 1 + chapters.len() };
    let mut offsets = vec![0u64; 3 + pages.len() * 3 + bookmarks];
    let header = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n";
    file.write_all(header)?;
    let mut at = header.len() as u64;
    let mut write = |file: &mut File, number: usize, head: String, stream: Option<&[u8]>| -> io::Result<()> {
        offsets[number - 1] = at;
        let mut bytes = format!("{number} 0 obj\n{head}\n").into_bytes();
        if let Some(stream) = stream {
            bytes.extend(b"stream\n");
            bytes.extend(stream);
            bytes.extend(b"\nendstream\n");
        }
        bytes.extend(b"endobj\n");
        at += bytes.len() as u64;
        file.write_all(&bytes)
    };
    let direction = if book.rtl { " /ViewerPreferences << /Direction /R2L >>" } else { "" };
    let contents = if chapters.is_empty() { String::new() } else { format!(" /Outlines {outline} 0 R /PageMode /UseOutlines") };
    write(
        &mut file,
        1,
        format!("<< /Type /Catalog /Pages 2 0 R /Lang ({}){direction}{contents} >>", book.language_tag()),
        None,
    )?;
    let kids: String = (0..pages.len()).map(|index| format!("{} 0 R ", 4 + index * 3)).collect();
    write(&mut file, 2, format!("<< /Type /Pages /Count {} /Kids [ {kids}] >>", pages.len()), None)?;
    let mut info = format!("<< /Title {} /Producer (PromptWaffle)", pdf_text(book.title.trim()));
    if !book.author.trim().is_empty() {
        info.push_str(&format!(" /Author {}", pdf_text(book.author.trim())));
    }
    if !book.summary.trim().is_empty() {
        info.push_str(&format!(" /Subject {}", pdf_text(book.summary.trim())));
    }
    let keywords: Vec<&str> = std::iter::once(book.genre.trim()).filter(|g| !g.is_empty()).chain(book.tag_list()).collect();
    if !keywords.is_empty() {
        info.push_str(&format!(" /Keywords {}", pdf_text(&keywords.join(", "))));
    }
    write(&mut file, 3, info + " >>", None)?;
    for (index, page) in pages.iter().enumerate() {
        let sheet = 4 + index * 3;
        let mut jpeg = Vec::new();
        image::open(&page.path)
            .and_then(|picture| {
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92).encode_image(&picture.to_rgb8())
            })
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {error}", page.name)))?;
        let (width, height) = (f64::from(page.width) * 0.24, f64::from(page.height) * 0.24);
        write(
            &mut file,
            sheet,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.2} {height:.2}] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                sheet + 2,
                sheet + 1
            ),
            None,
        )?;
        let draw = format!("q {width:.2} 0 0 {height:.2} 0 0 cm /Im0 Do Q");
        write(&mut file, sheet + 1, format!("<< /Length {} >>", draw.len()), Some(draw.as_bytes()))?;
        write(
            &mut file,
            sheet + 2,
            format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>",
                page.width,
                page.height,
                jpeg.len()
            ),
            Some(&jpeg),
        )?;
    }
    if !chapters.is_empty() {
        let last = outline + chapters.len();
        write(
            &mut file,
            outline,
            format!("<< /Type /Outlines /First {} 0 R /Last {last} 0 R /Count {} >>", outline + 1, chapters.len()),
            None,
        )?;
        for (n, (page, title)) in chapters.iter().enumerate() {
            let number = outline + 1 + n;
            let mut item = format!("<< /Title {} /Parent {outline} 0 R /Dest [{} 0 R /Fit]", pdf_text(title), 4 + page * 3);
            if n > 0 {
                item.push_str(&format!(" /Prev {} 0 R", number - 1));
            }
            if number < last {
                item.push_str(&format!(" /Next {} 0 R", number + 1));
            }
            write(&mut file, number, item + " >>", None)?;
        }
    }
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for offset in &offsets {
        tail.push_str(&format!("{offset:010} 00000 n \n"));
    }
    tail.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{at}\n%%EOF\n",
        offsets.len() + 1
    ));
    file.write_all(tail.as_bytes())?;
    Ok(file)
}
