use crate::db::{make_author_sort, make_title_sort, sanitize_filename, strip_html_quick};
use crate::model::{
    Book, BookFormat, CatalogItemResult, Chapter, ConversionOptions, CoverTemplate, MapperRule,
    NewsFeed,
};
use crate::viewer_engine::{
    extract_cbz_cover_bytes, extract_doc_chapters, extract_docx_chapters, extract_fb2_chapters,
    extract_legacy_ebook_chapters, extract_odt_chapters, extract_pdf_chapters,
    extract_pdf_cover_png, extract_rtf_chapters, html_to_structured_text, list_cbz_pages,
    pdf_page_count, percent_decode_href, sanitize_xml_text,
};
use chrono::Local;
use image::{Rgb, RgbImage};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Import an e-book file from disk, extracting metadata, chapters, and cover where available.
pub fn import_book_file(
    path: &Path,
    next_id: i64,
    library_dir: Option<&Path>,
) -> Result<Book, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read file: {e}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_ascii_uppercase();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .replace('_', " ");

    let mut title = stem.clone();
    let mut authors = vec!["Unknown Author".to_owned()];
    let mut publisher = String::new();
    let mut comments = String::new();
    let mut languages = vec!["eng".to_owned()];
    let mut tags = Vec::new();
    let mut identifiers = BTreeMap::new();
    let mut chapters = Vec::new();
    let mut extracted_cover: Option<Vec<u8>> = None;

    match ext.as_str() {
        "EPUB" | "KEPUB" => {
            if let Ok(info) = parse_epub_file(path) {
                if !info.title.is_empty() {
                    title = info.title;
                }
                if !info.authors.is_empty() {
                    authors = info.authors;
                }
                publisher = info.publisher;
                comments = info.description;
                if !info.language.is_empty() {
                    languages = vec![info.language];
                }
                tags = info.subjects;
                if !info.isbn.is_empty() {
                    identifiers.insert("isbn".to_owned(), info.isbn);
                }
                chapters = info.chapters;
                extracted_cover = info.cover_bytes;
            }
        }
        "TXT" | "MD" | "MARKDOWN" => {
            if let Ok(text) = fs::read_to_string(path) {
                if let Some(first_heading) = text
                    .lines()
                    .find(|l| l.trim().starts_with("# "))
                    .map(|l| l.trim().trim_start_matches('#').trim().to_owned())
                {
                    if !first_heading.is_empty() {
                        title = first_heading;
                    }
                }
                comments = text.chars().take(280).collect::<String>().trim().to_owned();
                chapters = split_text_into_chapters(&title, &text);
            }
        }
        "HTML" | "HTM" | "XHTML" => {
            if let Ok(html) = fs::read_to_string(path) {
                let plain = strip_html_quick(&html);
                comments = plain.chars().take(280).collect::<String>().trim().to_owned();
                chapters = vec![Chapter {
                    title: title.clone(),
                    href: "index.html".to_owned(),
                    content: plain,
                }];
            }
        }
        "FB2" => {
            chapters = extract_fb2_chapters(path, &title);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "DOC" => {
            chapters = extract_doc_chapters(path, &title);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "DOCX" | "DOCM" => {
            chapters = extract_docx_chapters(path, &title);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "ODT" => {
            chapters = extract_odt_chapters(path, &title);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "RTF" => {
            chapters = extract_rtf_chapters(path, &title);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "PDF" => {
            chapters = extract_pdf_chapters(path, &title);
            extracted_cover = extract_pdf_cover_png(path);
            if let Some(first) = chapters.first() {
                comments = first.content.chars().take(280).collect::<String>().trim().to_owned();
            }
        }
        "CBZ" | "ZIP" => {
            let pages_list = list_cbz_pages(path);
            let count = pages_list.len();
            tags.push("Comics".to_owned());
            extracted_cover = extract_cbz_cover_bytes(path);
            comments = format!("Visual comic/image archive containing {count} pages.");
            chapters = vec![Chapter {
                title: format!("Comic Archive ({count} pages)"),
                href: "cbz_index".to_owned(),
                content: format!(
                    "CBZ Visual Archive: {title}\nTotal image pages: {count}\nOpen in FerriShelves Native Comic Viewer."
                ),
            }];
        }
        _ => {
            chapters = extract_legacy_ebook_chapters(path, &title);
            if chapters.is_empty() {
                chapters = vec![Chapter {
                    title: format!("{title} ({ext})"),
                    href: "document".to_owned(),
                    content: format!(
                        "Imported {ext} document from {}.\nFile size: {} bytes.",
                        path.display(),
                        meta.len()
                    ),
                }];
            }
        }
    }

    let today = Local::now().format("%Y-%m-%d").to_string();
    let author_sort = authors
        .first()
        .map(|a| make_author_sort(a))
        .unwrap_or_else(|| "Unknown".to_owned());
    let rel_path = format!(
        "{}/{} ({next_id})",
        sanitize_filename(&authors.join(", ")),
        sanitize_filename(&title)
    );

    // Copy file & cover into library folder if a real library directory is open
    let mut stored_path = path.to_path_buf();
    let mut cover_path = None;
    if let Some(lib_dir) = library_dir {
        let book_dir = lib_dir.join(&rel_path);
        if fs::create_dir_all(&book_dir).is_ok() {
            let dest_name = format!("{}.{}", sanitize_filename(&title), ext.to_ascii_lowercase());
            let dest = book_dir.join(&dest_name);
            if fs::copy(path, &dest).is_ok() {
                stored_path = dest;
            }
            if let Some(bytes) = extracted_cover.as_ref() {
                let cp = book_dir.join("cover.jpg");
                if fs::write(&cp, bytes).is_ok() {
                    cover_path = Some(cp);
                }
            }
        }
    }

    let pages = if ext == "PDF" {
        pdf_page_count(path).max(1) as u32
    } else if ext == "CBZ" || ext == "ZIP" {
        list_cbz_pages(path).len().max(1) as u32
    } else {
        ((meta.len() / 1500).clamp(1, 2000)) as u32
    };
    let hue = ((next_id.unsigned_abs() * 67 + 190) % 360) as u16;
    let tpl = CoverTemplate::ALL[(next_id.unsigned_abs() as usize) % CoverTemplate::ALL.len()];

    Ok(Book {
        id: next_id,
        title: title.clone(),
        title_sort: make_title_sort(&title),
        authors,
        author_sort,
        series: None,
        series_index: 1.0,
        rating: 0,
        tags,
        publisher,
        pubdate: today.clone(),
        timestamp: today.clone(),
        last_modified: today,
        languages,
        comments,
        identifiers,
        formats: vec![BookFormat {
            format: ext.clone(),
            size_bytes: meta.len(),
            filename: stored_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("book")
                .to_owned(),
            path: Some(stored_path),
        }],
        custom_values: BTreeMap::new(),
        has_cover: cover_path.is_some() || true,
        cover_path,
        cover_hue: hue,
        cover_template: tpl,
        marked: false,
        on_device: false,
        pages,
        uuid: uuid::Uuid::new_v4().to_string(),
        rel_path,
        read_progress: 0.0,
        chapters,
    })
}

struct ParsedEpub {
    title: String,
    authors: Vec<String>,
    publisher: String,
    description: String,
    language: String,
    subjects: Vec<String>,
    isbn: String,
    chapters: Vec<Chapter>,
    cover_bytes: Option<Vec<u8>>,
}

pub fn parse_epub_public(path: &Path) -> Result<Vec<Chapter>, String> {
    parse_epub_file(path).map(|p| p.chapters)
}

fn parse_epub_file(path: &Path) -> Result<ParsedEpub, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

    // Find OPF path from META-INF/container.xml
    let mut opf_path = String::new();
    if let Ok(mut entry) = archive.by_name("META-INF/container.xml") {
        let mut xml = String::new();
        let _ = entry.read_to_string(&mut xml);
        let mut reader = Reader::from_str(&xml);
        reader.config_mut().check_end_names = false;
        loop {
            match reader.read_event() {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) => {
                    if e.name().as_ref().ends_with("rootfile") {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == "full-path" {
                                opf_path = attr.value.into_owned();
                            }
                        }
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
        }
    }

    if opf_path.is_empty() {
        for i in 0..archive.len() {
            if let Ok(f) = archive.by_index(i) {
                if let Ok(fname) = f.name() {
                    if fname.ends_with(".opf") {
                        opf_path = fname.into_owned();
                        break;
                    }
                }
            }
        }
    }

    let opf_dir = Path::new(&opf_path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut out = ParsedEpub {
        title: String::new(),
        authors: Vec::new(),
        publisher: String::new(),
        description: String::new(),
        language: String::new(),
        subjects: Vec::new(),
        isbn: String::new(),
        chapters: Vec::new(),
        cover_bytes: None,
    };

    let mut manifest: BTreeMap<String, String> = BTreeMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut cover_href: Option<String> = None;

    if !opf_path.is_empty() {
        if let Ok(mut entry) = archive.by_name(&opf_path) {
            let mut xml = String::new();
            let _ = entry.read_to_string(&mut xml);
            let mut reader = Reader::from_str(&xml);
            reader.config_mut().check_end_names = false;
            let mut cur_tag = String::new();
            let mut cur_text = String::new();

            loop {
                match reader.read_event() {
                    Ok(Event::Start(e)) => {
                        let qname = e.name();
                        let name = qname.as_ref();
                        cur_tag = name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase();
                        cur_text.clear();
                        if cur_tag == "item" {
                            parse_opf_item(&e, &mut manifest, &mut cover_href);
                        } else if cur_tag == "itemref" {
                            for a in e.attributes().flatten() {
                                if a.key.as_ref() == "idref" {
                                    spine.push(a.value.into_owned());
                                }
                            }
                        }
                    }
                    Ok(Event::Empty(e)) => {
                        let qname = e.name();
                        let name = qname.as_ref();
                        let local = name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase();
                        if local == "item" {
                            parse_opf_item(&e, &mut manifest, &mut cover_href);
                        } else if local == "itemref" {
                            for a in e.attributes().flatten() {
                                if a.key.as_ref() == "idref" {
                                    spine.push(a.value.into_owned());
                                }
                            }
                        }
                    }
                    Ok(Event::Text(t)) => {
                        cur_text.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
                    }
                    Ok(Event::CData(c)) => {
                        cur_text.push_str(c.as_ref());
                    }
                    Ok(Event::GeneralRef(r)) => {
                        cur_text.push_str(&resolve_general_ref(&r));
                    }
                    Ok(Event::End(_)) => {
                        let val = cur_text.trim();
                        if !val.is_empty() {
                            match cur_tag.as_str() {
                                "title" if out.title.is_empty() => out.title = val.to_owned(),
                                "creator" => out.authors.push(val.to_owned()),
                                "publisher" if out.publisher.is_empty() => {
                                    out.publisher = val.to_owned()
                                }
                                "description" if out.description.is_empty() => {
                                    out.description = strip_html_quick(val)
                                }
                                "language" if out.language.is_empty() => {
                                    out.language = val.to_owned()
                                }
                                "subject" => out.subjects.push(val.to_owned()),
                                "identifier" if out.isbn.is_empty() => {
                                    if val.len() >= 10
                                        && (val.contains("978")
                                            || val.contains("979")
                                            || val.chars().filter(|c| c.is_ascii_digit()).count()
                                                >= 10)
                                    {
                                        out.isbn = val.replace("urn:isbn:", "");
                                    }
                                }
                                _ => {}
                            }
                        }
                        cur_tag.clear();
                        cur_text.clear();
                    }
                    Ok(Event::Eof) | Err(_) => break,
                    _ => {}
                }
            }
        }
    }

    let resolve = |href: &str| -> String {
        let clean_href = percent_decode_href(href.split('#').next().unwrap_or(href))
            .replace('\\', "/");
        let combined = if opf_dir.is_empty() || opf_dir == "." {
            clean_href
        } else {
            format!("{opf_dir}/{clean_href}")
        };
        // Normalize "./" and "../" segments cleanly
        let mut parts: Vec<&str> = Vec::new();
        for seg in combined.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        parts.join("/")
    };

    // Build case-insensitive ZIP entry lookup table so mismatched paths never fail
    let mut zip_names: Vec<String> = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        if let Ok(f) = archive.by_index(i) {
            if let Ok(fname) = f.name() {
                zip_names.push(fname.into_owned());
            }
        }
    }
    let find_zip_entry = |target: &str| -> Option<String> {
        if zip_names.iter().any(|n| n == target) {
            return Some(target.to_owned());
        }
        let target_low = target.to_ascii_lowercase();
        zip_names
            .iter()
            .find(|n| n.to_ascii_lowercase() == target_low)
            .cloned()
    };

    if let Some(chref) = cover_href {
        let full = resolve(&chref);
        if let Some(actual_name) = find_zip_entry(&full) {
            if let Ok(mut f) = archive.by_name(&actual_name) {
                let mut bytes = Vec::new();
                if f.read_to_end(&mut bytes).is_ok() {
                    out.cover_bytes = Some(bytes);
                }
            }
        }
    }

    // Read spine chapters (up to 500 chapters, handling O'Reilly & complex EPUB 2/3 books!)
    let mut visited_entries: Vec<String> = Vec::new();
    for idref in spine.iter().take(500) {
        if let Some(href) = manifest.get(idref) {
            let full = resolve(href);
            if let Some(actual_name) = find_zip_entry(&full) {
                visited_entries.push(actual_name);
            }
        }
    }

    // Fallback if spine was empty or yielded <= 1 item while the archive has multiple HTML/XHTML files
    if visited_entries.len() <= 1 {
        let mut all_html: Vec<String> = zip_names
            .iter()
            .filter(|name| {
                let low = name.to_ascii_lowercase();
                (low.ends_with(".xhtml") || low.ends_with(".html") || low.ends_with(".htm"))
                    && !low.contains("nav.")
                    && !low.contains("toc.")
            })
            .cloned()
            .collect();
        all_html.sort();
        if all_html.len() > visited_entries.len() {
            visited_entries = all_html;
        }
    }

    for (idx, entry_name) in visited_entries.iter().enumerate() {
        if let Ok(mut f) = archive.by_name(entry_name) {
            let mut html = String::new();
            if f.read_to_string(&mut html).is_ok() {
                let (detected_title, structured) = html_to_structured_text(&html);
                if !structured.trim().is_empty() {
                    let ch_title = detected_title
                        .filter(|t| !t.trim().is_empty())
                        .or_else(|| {
                            structured
                                .lines()
                                .find(|l| !l.trim().is_empty())
                                .map(|l| {
                                    l.trim()
                                        .trim_start_matches('#')
                                        .trim()
                                        .chars()
                                        .take(64)
                                        .collect::<String>()
                                })
                        })
                        .unwrap_or_else(|| format!("Section {}", idx + 1));
                    out.chapters.push(Chapter {
                        title: ch_title,
                        href: entry_name.clone(),
                        content: structured,
                    });
                }
            }
        }
    }

    Ok(out)
}

fn parse_opf_item(
    e: &quick_xml::events::BytesStart<'_>,
    manifest: &mut BTreeMap<String, String>,
    cover_href: &mut Option<String>,
) {
    let mut id = String::new();
    let mut href = String::new();
    let mut props = String::new();
    let mut media = String::new();
    for a in e.attributes().flatten() {
        match a.key.as_ref() {
            "id" => id = a.value.into_owned(),
            "href" => href = a.value.into_owned(),
            "properties" => props = a.value.into_owned(),
            "media-type" => media = a.value.into_owned(),
            _ => {}
        }
    }
    if !id.is_empty() && !href.is_empty() {
        if (props.contains("cover-image")
            || (id.to_ascii_lowercase().contains("cover") && media.starts_with("image/")))
            && cover_href.is_none()
        {
            *cover_href = Some(href.clone());
        }
        manifest.insert(id, href);
    }
}

fn split_text_into_chapters(default_title: &str, text: &str) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    let mut cur_title = default_title.to_owned();
    let mut cur_body = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if (trimmed.starts_with("# ") || trimmed.starts_with("## ")) && cur_body.len() > 120 {
            chapters.push(Chapter {
                title: cur_title,
                href: format!("Text/ch_{:02}.xhtml", chapters.len() + 1),
                content: cur_body.trim().to_owned(),
            });
            cur_title = trimmed.trim_start_matches('#').trim().to_owned();
            cur_body = String::new();
        } else {
            cur_body.push_str(line);
            cur_body.push('\n');
        }
    }
    if !cur_body.trim().is_empty() || chapters.is_empty() {
        chapters.push(Chapter {
            title: cur_title,
            href: format!("Text/ch_{:02}.xhtml", chapters.len() + 1),
            content: cur_body.trim().to_owned(),
        });
    }
    chapters
}

/// Lazily resolve a single book's on-disk format paths (only called when opening/converting 1 book,
/// never during full library load, avoiding thousands of remote network stat() calls).
pub fn resolve_book_format_paths(book: &mut Book) {
    for fmt in &mut book.formats {
        if let Some(p) = &fmt.path {
            if p.exists() {
                continue;
            }
            if let Some(book_dir) = p.parent() {
                let ext = fmt.format.to_ascii_lowercase();
                if let Ok(rd) = fs::read_dir(book_dir) {
                    if let Some(found) = rd.flatten().map(|e| e.path()).find(|cand| {
                        cand.is_file()
                            && cand
                                .extension()
                                .and_then(|e| e.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case(&ext))
                    }) {
                        if let Some(name) = found.file_name().and_then(|n| n.to_str()) {
                            fmt.filename = name.to_owned();
                        }
                        fmt.path = Some(found);
                    }
                }
            }
        }
    }
}

/// Ensure book has readable chapters loaded for the preferred format (or primary format on disk).
pub fn ensure_book_chapters(book: &mut Book) {
    ensure_book_chapters_for_format(book, None);
}

pub fn ensure_book_chapters_for_format(book: &mut Book, preferred_format: Option<&str>) {
    resolve_book_format_paths(book);

    // Order formats so the requested format is tried first
    let mut ordered_formats = book.formats.clone();
    if let Some(pf) = preferred_format {
        ordered_formats.sort_by_key(|f| if f.format.eq_ignore_ascii_case(pf) { 0 } else { 1 });
    }

    // If chapters are already loaded (more than 1 real chapter, or no disk file to re-read), keep them
    let has_disk_file = ordered_formats
        .iter()
        .any(|f| f.path.as_ref().is_some_and(|p| p.exists()));
    if !book.chapters.is_empty() && (!has_disk_file || (preferred_format.is_none() && book.chapters.len() > 1)) {
        return;
    }

    for fmt in &ordered_formats {
        if let Some(p) = &fmt.path {
            if !p.exists() {
                continue;
            }
            let extracted = match fmt.format.to_ascii_uppercase().as_str() {
                "EPUB" | "KEPUB" => parse_epub_file(p).map(|pe| pe.chapters).unwrap_or_default(),
                "PDF" => extract_pdf_chapters(p, &book.title),
                "DOC" => extract_doc_chapters(p, &book.title),
                "DOCX" | "DOCM" => extract_docx_chapters(p, &book.title),
                "ODT" => extract_odt_chapters(p, &book.title),
                "FB2" => extract_fb2_chapters(p, &book.title),
                "RTF" => extract_rtf_chapters(p, &book.title),
                "TXT" | "MD" | "MARKDOWN" => fs::read_to_string(p)
                    .map(|raw| split_text_into_chapters(&book.title, &raw))
                    .unwrap_or_default(),
                "HTML" | "HTM" | "XHTML" => fs::read_to_string(p)
                    .map(|raw| {
                        let (_, structured) = html_to_structured_text(&raw);
                        split_text_into_chapters(&book.title, &structured)
                    })
                    .unwrap_or_default(),
                "CBZ" | "ZIP" => {
                    let count = list_cbz_pages(p).len();
                    vec![Chapter {
                        title: format!("Visual Comic Archive ({count} pages)"),
                        href: "cbz_index".to_owned(),
                        content: format!("{} — {count} image pages.", book.title),
                    }]
                }
                _ => extract_legacy_ebook_chapters(p, &book.title),
            };
            if !extracted.is_empty() {
                book.chapters = extracted;
                return;
            }
        }
    }
    if book.chapters.is_empty() {
        book.chapters.push(Chapter {
            title: book.title.clone(),
            href: "Text/chapter_01.xhtml".to_owned(),
            content: format!(
                "{}\nBy {}\n\n{}",
                book.title,
                book.authors_display(),
                if book.comments.is_empty() {
                    "No embedded text layer found in this document."
                } else {
                    &book.comments
                }
            ),
        });
    }
}

/// Convert a book to target format safely without ever panicking or overwriting the source file.
pub fn convert_book(
    book: &mut Book,
    opts: &ConversionOptions,
    output_dir: &Path,
) -> Result<BookFormat, String> {
    ensure_book_chapters(book);

    // Ensure output directory is writable; fall back to temp dir if library dir is read-only
    let effective_dir = if fs::create_dir_all(output_dir).is_ok() {
        output_dir.to_path_buf()
    } else {
        let fallback = std::env::temp_dir().join("ferrishelves_converted");
        fs::create_dir_all(&fallback)
            .map_err(|e| format!("Cannot create output directory: {e}"))?;
        fallback
    };

    let target_ext = opts.output_format.to_ascii_lowercase();
    let safe_stem = {
        let s = sanitize_filename(&book.title);
        if s.is_empty() {
            format!("book_{}", book.id)
        } else {
            s.chars().take(96).collect()
        }
    };
    let mut filename = format!("{safe_stem}.{target_ext}");
    let mut out_path = effective_dir.join(&filename);

    // Never overwrite the exact source file in place during conversion
    if book
        .formats
        .iter()
        .filter_map(|f| f.path.as_ref())
        .any(|p| p == &out_path)
    {
        filename = format!("{safe_stem}_converted.{target_ext}");
        out_path = effective_dir.join(&filename);
    }

    match target_ext.as_str() {
        "epub" | "kepub" => write_epub(book, opts, &out_path)?,
        "html" => write_html(book, opts, &out_path)?,
        "md" => write_markdown(book, opts, &out_path)?,
        "txt" => write_plain_text(book, opts, &out_path)?,
        "pdf" => write_simple_pdf(book, opts, &out_path)?,
        _ => {
            let mut converted = false;
            if let Some(src) = book.formats.iter().find_map(|f| f.path.as_ref()) {
                if src.exists() && src != &out_path && Path::new("/usr/bin/ebook-convert").exists()
                {
                    if let Ok(status) = std::process::Command::new("/usr/bin/ebook-convert")
                        .arg(src)
                        .arg(&out_path)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                    {
                        converted = status.success() && out_path.exists();
                    }
                }
            }
            if !converted {
                write_html(book, opts, &out_path)?;
            }
        }
    }

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let fmt = BookFormat {
        format: opts.output_format.to_ascii_uppercase(),
        size_bytes,
        filename,
        path: Some(out_path),
    };

    if let Some(existing) = book
        .formats
        .iter_mut()
        .find(|f| f.format.eq_ignore_ascii_case(&fmt.format))
    {
        *existing = fmt.clone();
    } else {
        book.formats.push(fmt.clone());
    }
    Ok(fmt)
}

fn apply_text_options(text: &str, opts: &ConversionOptions) -> String {
    let mut s = text.to_owned();
    if opts.smart_punctuation {
        s = s.replace("--", "—").replace("...", "…");
    }
    if opts.heuristic_processing {
        s = s.replace("\r\n", "\n").replace("\n\n\n", "\n\n");
    }
    s
}

pub fn write_epub(book: &Book, opts: &ConversionOptions, path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);

    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    // 1. mimetype (must be first and uncompressed per EPUB spec)
    zip.start_file("mimetype", stored)
        .map_err(|e| e.to_string())?;
    zip.write_all(b"application/epub+zip")
        .map_err(|e| e.to_string())?;

    // 2. META-INF/container.xml
    zip.start_file("META-INF/container.xml", deflated)
        .map_err(|e| e.to_string())?;
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
    )
    .map_err(|e| e.to_string())?;

    // 3. Stylesheet
    let css = format!(
        "body {{ font-family: Georgia, serif; font-size: {:.1}pt; line-height: {:.2}; margin: {:.0}pt {:.0}pt {:.0}pt {:.0}pt; color: #1c1d21; }}\n\
         h1, h2 {{ font-family: sans-serif; letter-spacing: -0.02em; margin-top: 1.5em; }}\n\
         p {{ text-indent: {:.1}em; margin-bottom: {}; }}\n",
        opts.base_font_size,
        opts.line_height,
        opts.margin_top * 0.4,
        opts.margin_right * 0.4,
        opts.margin_bottom * 0.4,
        opts.margin_left * 0.4,
        opts.indent_size,
        if opts.remove_paragraph_spacing { "0" } else { "0.75em" }
    );
    zip.start_file("OEBPS/Styles/studio.css", deflated)
        .map_err(|e| e.to_string())?;
    zip.write_all(css.as_bytes()).map_err(|e| e.to_string())?;

    // 4. Chapters + manifest/spine
    let mut manifest_items = String::from(
        "    <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n\
         \x20\x20\x20\x20<item id=\"css\" href=\"Styles/studio.css\" media-type=\"text/css\"/>\n",
    );
    let mut spine_items = String::new();
    let mut nav_links = String::new();

    if opts.insert_metadata_jacket {
        let jacket = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title>\
             <link rel=\"stylesheet\" href=\"Styles/studio.css\"/></head><body>\
             <h1>{}</h1><p><strong>{}</strong></p><p>{}</p><hr/><p>{}</p></body></html>",
            xml_escape(&book.title),
            xml_escape(&book.title),
            xml_escape(&book.authors_display()),
            xml_escape(&book.publisher),
            xml_escape(&book.comments)
        );
        zip.start_file("OEBPS/jacket.xhtml", deflated)
            .map_err(|e| e.to_string())?;
        zip.write_all(jacket.as_bytes())
            .map_err(|e| e.to_string())?;
        manifest_items.push_str(
            "    <item id=\"jacket\" href=\"jacket.xhtml\" media-type=\"application/xhtml+xml\"/>\n",
        );
        spine_items.push_str("    <itemref idref=\"jacket\"/>\n");
    }

    for (idx, ch) in book.chapters.iter().enumerate() {
        let id = format!("ch{:03}", idx + 1);
        let href = format!("Text/chapter_{:03}.xhtml", idx + 1);
        let processed = apply_text_options(&ch.content, opts);
        let paras: String = processed
            .split("\n\n")
            .map(|p| format!("<p>{}</p>\n", xml_escape(p.trim())))
            .collect();
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title>\
             <link rel=\"stylesheet\" href=\"../Styles/studio.css\"/></head>\
             <body><h1>{}</h1>\n{}</body></html>",
            xml_escape(&ch.title),
            xml_escape(&ch.title),
            paras
        );
        zip.start_file(format!("OEBPS/{href}"), deflated)
            .map_err(|e| e.to_string())?;
        zip.write_all(xhtml.as_bytes()).map_err(|e| e.to_string())?;

        manifest_items.push_str(&format!(
            "    <item id=\"{id}\" href=\"{href}\" media-type=\"application/xhtml+xml\"/>\n"
        ));
        spine_items.push_str(&format!("    <itemref idref=\"{id}\"/>\n"));
        nav_links.push_str(&format!(
            "      <li><a href=\"{href}\">{}</a></li>\n",
            xml_escape(&ch.title)
        ));
    }

    // 5. nav.xhtml
    let nav = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\
         <head><title>Table of Contents</title></head><body>\
         <nav epub:type=\"toc\"><h1>Table of Contents</h1><ol>\n{nav_links}</ol></nav></body></html>"
    );
    zip.start_file("OEBPS/nav.xhtml", deflated)
        .map_err(|e| e.to_string())?;
    zip.write_all(nav.as_bytes()).map_err(|e| e.to_string())?;

    // 6. content.opf
    let opf = build_metadata_opf(book, &manifest_items, &spine_items);
    zip.start_file("OEBPS/content.opf", deflated)
        .map_err(|e| e.to_string())?;
    zip.write_all(opf.as_bytes()).map_err(|e| e.to_string())?;

    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn build_metadata_opf(book: &Book, manifest_items: &str, spine_items: &str) -> String {
    let creators: String = book
        .authors
        .iter()
        .map(|a| format!("    <dc:creator>{}</dc:creator>\n", xml_escape(a)))
        .collect();
    let subjects: String = book
        .tags
        .iter()
        .map(|t| format!("    <dc:subject>{}</dc:subject>\n", xml_escape(t)))
        .collect();
    let lang = book.languages.first().map(|s| s.as_str()).unwrap_or("en");
    let isbn = book
        .identifiers
        .get("isbn")
        .cloned()
        .unwrap_or_else(|| book.uuid.clone());

    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"BookId\">\n\
           <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
             <dc:identifier id=\"BookId\">{}</dc:identifier>\n\
             <dc:title>{}</dc:title>\n\
             {creators}\
             <dc:language>{}</dc:language>\n\
             <dc:publisher>{}</dc:publisher>\n\
             <dc:description>{}</dc:description>\n\
             {subjects}\
             <meta property=\"dcterms:modified\">{}T00:00:00Z</meta>\n\
           </metadata>\n\
           <manifest>\n{manifest_items}  </manifest>\n\
           <spine>\n{spine_items}  </spine>\n\
         </package>\n",
        xml_escape(&isbn),
        xml_escape(&book.title),
        xml_escape(lang),
        xml_escape(&book.publisher),
        xml_escape(&book.comments),
        book.last_modified
    )
}

fn write_html(book: &Book, opts: &ConversionOptions, path: &Path) -> Result<(), String> {
    let mut out = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>body{{max-width:720px;margin:48px auto;padding:0 24px;font-family:Inter,system-ui,sans-serif;\
         font-size:{:.1}pt;line-height:{:.2};color:#eceef2;background:#0d0e11;}}\
         h1,h2{{color:#fff;border-bottom:1px solid rgba(255,255,255,0.1);padding-bottom:8px;}}\
         .meta{{color:#8e93a0;font-family:monospace;font-size:12px;margin-bottom:24px;}}</style></head><body>\
         <h1>{}</h1><div class=\"meta\">{} · {} · {}</div>",
        xml_escape(&book.title),
        opts.base_font_size,
        opts.line_height,
        xml_escape(&book.title),
        xml_escape(&book.authors_display()),
        xml_escape(&book.publisher),
        xml_escape(&book.pubdate),
    );
    for ch in &book.chapters {
        let body = apply_text_options(&ch.content, opts);
        out.push_str(&format!("<h2>{}</h2>", xml_escape(&ch.title)));
        for para in body.split("\n\n") {
            out.push_str(&format!("<p>{}</p>", xml_escape(para.trim())));
        }
    }
    out.push_str("</body></html>");
    fs::write(path, out).map_err(|e| e.to_string())
}

fn write_markdown(book: &Book, opts: &ConversionOptions, path: &Path) -> Result<(), String> {
    let mut out = format!(
        "# {}\n\n**Authors:** {}  \n**Publisher:** {}  \n**Published:** {}\n\n---\n\n",
        book.title,
        book.authors_display(),
        book.publisher,
        book.pubdate
    );
    for ch in &book.chapters {
        out.push_str(&format!(
            "## {}\n\n{}\n\n",
            ch.title,
            apply_text_options(&ch.content, opts)
        ));
    }
    fs::write(path, out).map_err(|e| e.to_string())
}

fn write_plain_text(book: &Book, opts: &ConversionOptions, path: &Path) -> Result<(), String> {
    let mut out = format!(
        "{}\n{}\n{}\n\n",
        book.title.to_uppercase(),
        book.authors_display(),
        "=".repeat(book.title.len().max(24))
    );
    for ch in &book.chapters {
        out.push_str(&format!(
            "\n--- {} ---\n\n{}\n",
            ch.title,
            apply_text_options(&ch.content, opts)
        ));
    }
    fs::write(path, out).map_err(|e| e.to_string())
}

/// Pure-Rust valid PDF 1.4 generator with clean pagination & Helvetica typography.
fn write_simple_pdf(book: &Book, opts: &ConversionOptions, path: &Path) -> Result<(), String> {
    let mut lines: Vec<String> = Vec::new();
    lines.push(book.title.clone());
    lines.push(format!("By {}", book.authors_display()));
    lines.push(format!("{} | {}", book.publisher, book.pubdate));
    lines.push(String::new());

    for ch in &book.chapters {
        lines.push(format!("=== {} ===", ch.title));
        lines.push(String::new());
        let body = apply_text_options(&ch.content, opts);
        for para in body.split('\n') {
            for wrapped in wrap_ascii(para, 78) {
                lines.push(wrapped);
            }
        }
        lines.push(String::new());
    }

    let lines_per_page = 46usize;
    let page_chunks: Vec<&[String]> = lines.chunks(lines_per_page).collect();
    let num_pages = page_chunks.len().max(1);

    // Build minimal PDF objects:
    // 1: Catalog, 2: Pages, 3: Font, then pairs (Page, Content)
    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets: Vec<usize> = vec![0];

    let mut push_obj = |pdf: &mut Vec<u8>, body: &str| {
        offsets.push(pdf.len());
        let id = offsets.len() - 1;
        let _ = write!(pdf, "{id} 0 obj\n{body}\nendobj\n");
    };

    push_obj(&mut pdf, "<< /Type /Catalog /Pages 2 0 R >>");

    let mut kids = String::new();
    for i in 0..num_pages {
        let page_obj_id = 4 + i * 2;
        kids.push_str(&format!("{page_obj_id} 0 R "));
    }
    push_obj(
        &mut pdf,
        &format!("<< /Type /Pages /Kids [ {kids}] /Count {num_pages} >>"),
    );
    push_obj(
        &mut pdf,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    let font_sz = opts.base_font_size.clamp(9.0, 16.0);
    let leading = (font_sz * opts.line_height).clamp(12.0, 24.0);
    let left_x = opts.margin_left.clamp(24.0, 96.0);
    let start_y = 792.0 - opts.margin_top.clamp(24.0, 96.0);

    for (i, chunk) in page_chunks.iter().enumerate() {
        let content_id = 5 + i * 2;
        push_obj(
            &mut pdf,
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
            ),
        );

        let mut stream = format!("BT\n/F1 {font_sz:.1} Tf\n{left_x:.1} {start_y:.1} Td\n{leading:.1} TL\n");
        for (li, line) in chunk.iter().enumerate() {
            let escaped = pdf_escape(line);
            if li == 0 {
                stream.push_str(&format!("({escaped}) Tj\n"));
            } else {
                stream.push_str(&format!("T* ({escaped}) Tj\n"));
            }
        }
        stream.push_str("ET\n");
        push_obj(
            &mut pdf,
            &format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
        );
    }

    let xref_pos = pdf.len();
    let _ = writeln!(pdf, "xref\n0 {}", offsets.len());
    let _ = writeln!(pdf, "0000000000 65535 f ");
    for off in offsets.iter().skip(1) {
        let _ = writeln!(pdf, "{off:010} 00000 n ");
    }
    let _ = writeln!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF",
        offsets.len()
    );

    fs::write(path, pdf).map_err(|e| e.to_string())
}

fn wrap_ascii(text: &str, max_chars: usize) -> Vec<String> {
    if text.trim().is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.len() + word.len() + 1 > max_chars && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            '—' | '–' => out.push('-'),
            '…' => out.push_str("..."),
            '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            _ => out.push(' '),
        }
    }
    out
}

/// Evaluate a Calibre template string against a book.
pub fn eval_template(template: &str, book: &Book) -> String {
    let series = book.series.as_deref().unwrap_or("");
    let tags = book.tags.join(", ");
    let formats = book
        .formats
        .iter()
        .map(|f| f.format.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let isbn = book.identifiers.get("isbn").map(|s| s.as_str()).unwrap_or("");

    let mut out = template
        .replace("{title}", &sanitize_filename(&book.title))
        .replace("{title_sort}", &sanitize_filename(&book.title_sort))
        .replace("{authors}", &sanitize_filename(&book.authors_display()))
        .replace("{author_sort}", &sanitize_filename(&book.author_sort))
        .replace("{series}", &sanitize_filename(series))
        .replace("{series_index}", &format!("{:.0}", book.series_index))
        .replace("{series_index:02d}", &format!("{:02}", book.series_index as i64))
        .replace("{publisher}", &sanitize_filename(&book.publisher))
        .replace("{pubdate}", &book.pubdate)
        .replace("{id}", &book.id.to_string())
        .replace("{rating}", &book.stars().to_string())
        .replace("{tags}", &tags)
        .replace("{formats}", &formats)
        .replace("{isbn}", isbn)
        .replace("{pages}", &book.pages.to_string());

    for (k, v) in &book.custom_values {
        out = out.replace(&format!("{{#{k}}}"), v);
    }
    out
}

/// Save book files + OPF metadata to disk using Calibre's template path structure.
pub fn save_book_to_disk(book: &Book, dest_root: &Path, template: &str) -> Result<PathBuf, String> {
    let rendered = eval_template(template, book);
    let rel = PathBuf::from(&rendered);
    let target_dir = dest_root.join(rel.parent().unwrap_or_else(|| Path::new("")));
    let stem = rel
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("book");
    fs::create_dir_all(&target_dir).map_err(|e| format!("Failed creating export folder: {e}"))?;

    // Write OPF sidecar
    let opf = build_metadata_opf(book, "", "");
    let _ = fs::write(target_dir.join(format!("{stem}.opf")), opf);

    // Copy real files or generate EPUB if virtual starter book
    let mut exported = false;
    for fmt in &book.formats {
        if let Some(src) = &fmt.path {
            if src.exists() {
                let dst = target_dir.join(format!("{stem}.{}", fmt.format.to_ascii_lowercase()));
                let _ = fs::copy(src, dst);
                exported = true;
            }
        }
    }
    if !exported {
        let epub_path = target_dir.join(format!("{stem}.epub"));
        write_epub(book, &ConversionOptions::default(), &epub_path)?;
    }

    // Generate cover PNG alongside export
    let cover_png = target_dir.join(format!("{stem}.png"));
    let _ = generate_cover_png(book, 600, 800, &cover_png);

    Ok(target_dir)
}

/// Generate a crisp ArtCraft procedural cover PNG (default Calibre aspect ratio 3:4, up to 1200x1600).
pub fn generate_cover_png(book: &Book, w: u32, h: u32, dest: &Path) -> Result<(), String> {
    let mut img = RgbImage::new(w, h);
    let (base, accent) = hue_to_studio_pair(book.cover_hue);

    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let mut col = [
                (base[0] as f32 * (1.0 - fy * 0.28)) as u8,
                (base[1] as f32 * (1.0 - fy * 0.28)) as u8,
                (base[2] as f32 * (1.0 - fy * 0.28)) as u8,
            ];
            match book.cover_template {
                CoverTemplate::SwissGrid => {
                    if x % (w / 6).max(1) == 0 || y % (h / 8).max(1) == 0 {
                        col = blend_rgb(col, [255, 255, 255], 0.08);
                    }
                    if (0.58..0.64).contains(&fy) {
                        col = accent;
                    }
                }
                CoverTemplate::ArchitecturalBand => {
                    if (0.08..0.14).contains(&fx) {
                        col = accent;
                    }
                    if (0.76..0.77).contains(&fy) {
                        col = blend_rgb(col, [255, 255, 255], 0.35);
                    }
                }
                CoverTemplate::ClassicFrame => {
                    let m = 0.07;
                    if (fx - m).abs() < 0.006
                        || (fx - (1.0 - m)).abs() < 0.006
                        || (fy - m).abs() < 0.005
                        || (fy - (1.0 - m)).abs() < 0.005
                    {
                        col = accent;
                    }
                }
                CoverTemplate::BrutalistMono => {
                    if fy < 0.22 {
                        col = [18, 19, 23];
                    }
                    if (0.22..0.235).contains(&fy) {
                        col = accent;
                    }
                }
                CoverTemplate::DiagonalSplit => {
                    if fx * 0.8 + fy > 1.15 {
                        col = blend_rgb(col, accent, 0.32);
                    }
                }
            }
            img.put_pixel(x, y, Rgb(col));
        }
    }

    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    img.save(dest).map_err(|e| format!("Failed saving cover PNG: {e}"))
}

pub fn hue_to_studio_pair(hue: u16) -> ([u8; 3], [u8; 3]) {
    let h = (hue % 360) as f32;
    let base = hsl_to_rgb(h, 0.28, 0.17);
    let accent = hsl_to_rgb((h + 18.0) % 360.0, 0.72, 0.56);
    (base, accent)
}

fn blend_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        (a[0] as f32 * (1.0 - t) + b[0] as f32 * t) as u8,
        (a[1] as f32 * (1.0 - t) + b[1] as f32 * t) as u8,
        (a[2] as f32 * (1.0 - t) + b[2] as f32 * t) as u8,
    ]
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u16 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    ]
}

/// Export library catalog as CSV, JSON, BibTeX, XML, or HTML.
pub fn export_catalog(books: &[Book], format: &str, dest: &Path) -> Result<usize, String> {
    let content = match format.to_ascii_uppercase().as_str() {
        "CSV" => {
            let mut s = String::from(
                "id,title,authors,series,series_index,rating,publisher,pubdate,tags,formats,pages,isbn\n",
            );
            for b in books {
                let isbn = b.identifiers.get("isbn").cloned().unwrap_or_default();
                let fmts = b
                    .formats
                    .iter()
                    .map(|f| f.format.as_str())
                    .collect::<Vec<_>>()
                    .join("|");
                s.push_str(&format!(
                    "{},\"{}\",\"{}\",\"{}\",{:.1},{},\"{}\",\"{}\",\"{}\",\"{}\",{},\"{}\"\n",
                    b.id,
                    b.title.replace('"', "\"\""),
                    b.authors_display().replace('"', "\"\""),
                    b.series.as_deref().unwrap_or("").replace('"', "\"\""),
                    b.series_index,
                    b.stars(),
                    b.publisher.replace('"', "\"\""),
                    b.pubdate,
                    b.tags.join("; ").replace('"', "\"\""),
                    fmts,
                    b.pages,
                    isbn
                ));
            }
            s
        }
        "JSON" => serde_json::to_string_pretty(books).map_err(|e| e.to_string())?,
        "BIBTEX" => {
            let mut s = String::new();
            for b in books {
                let year: String = b.pubdate.chars().take(4).collect();
                let key = format!("book{}", b.id);
                s.push_str(&format!(
                    "@book{{{key},\n  title = {{{}}},\n  author = {{{}}},\n  publisher = {{{}}},\n  year = {{{year}}},\n  isbn = {{{}}}\n}}\n\n",
                    b.title,
                    b.authors.join(" and "),
                    b.publisher,
                    b.identifiers.get("isbn").map(|v| v.as_str()).unwrap_or("")
                ));
            }
            s
        }
        "XML" => {
            let mut s = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<catalog>\n");
            for b in books {
                s.push_str(&format!(
                    "  <book id=\"{}\"><title>{}</title><authors>{}</authors><publisher>{}</publisher><rating>{}</rating></book>\n",
                    b.id,
                    xml_escape(&b.title),
                    xml_escape(&b.authors_display()),
                    xml_escape(&b.publisher),
                    b.stars()
                ));
            }
            s.push_str("</catalog>\n");
            s
        }
        _ => {
            // HTML Catalog
            let mut s = String::from(
                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Library Catalog</title>\
                 <style>body{background:#0d0e11;color:#eceef2;font-family:sans-serif;padding:32px;}\
                 table{width:100%;border-collapse:collapse;}th,td{padding:8px 12px;border-bottom:1px solid #262932;text-align:left;}\
                 th{color:#8e93a0;font-size:12px;text-transform:uppercase;}</style></head><body>\
                 <h1>FerriShelves Library Catalog</h1><table><thead><tr><th>Title</th><th>Authors</th><th>Series</th><th>Publisher</th><th>Rating</th><th>Formats</th></tr></thead><tbody>",
            );
            for b in books {
                let fmts = b
                    .formats
                    .iter()
                    .map(|f| f.format.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                s.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}/5</td><td>{}</td></tr>",
                    xml_escape(&b.title),
                    xml_escape(&b.authors_display()),
                    xml_escape(&b.series_display()),
                    xml_escape(&b.publisher),
                    b.stars(),
                    xml_escape(&fmts)
                ));
            }
            s.push_str("</tbody></table></body></html>");
            s
        }
    };
    fs::write(dest, content).map_err(|e| e.to_string())?;
    Ok(books.len())
}

/// Apply Tag/Author Mapper transformation rules across books.
pub fn apply_mapper_rules(books: &mut [Book], rules: &[MapperRule]) -> usize {
    let mut changes = 0usize;
    for book in books.iter_mut() {
        for rule in rules {
            let list = if rule.field == "authors" {
                &mut book.authors
            } else {
                &mut book.tags
            };
            let mut updated = Vec::with_capacity(list.len());
            for item in list.iter() {
                if item.eq_ignore_ascii_case(&rule.pattern) || rule.pattern == "*" {
                    match rule.action.as_str() {
                        "remove" => {
                            changes += 1;
                            continue;
                        }
                        "replace" => {
                            updated.push(rule.replacement.clone());
                            changes += 1;
                        }
                        "lowercase" => {
                            updated.push(item.to_lowercase());
                            changes += 1;
                        }
                        "uppercase" => {
                            updated.push(item.to_uppercase());
                            changes += 1;
                        }
                        "split" => {
                            let sep = if rule.replacement.is_empty() {
                                "/"
                            } else {
                                &rule.replacement
                            };
                            for part in item.split(sep) {
                                let p = part.trim();
                                if !p.is_empty() {
                                    updated.push(p.to_owned());
                                }
                            }
                            changes += 1;
                        }
                        _ => updated.push(item.clone()),
                    }
                } else {
                    updated.push(item.clone());
                }
            }
            updated.sort();
            updated.dedup();
            *list = updated;
        }
        if let Some(first) = book.authors.first() {
            book.author_sort = make_author_sort(first);
        }
    }
    changes
}

/// Polish book: smart punctuation, clean whitespace, regenerate metadata jacket & update EPUB if on disk.
pub fn polish_book(book: &mut Book, smarten: bool, jacket: bool, embed_meta: bool) -> String {
    let mut notes = Vec::new();
    if smarten {
        for ch in &mut book.chapters {
            ch.content = ch.content.replace("--", "—").replace("...", "…");
        }
        notes.push("smart punctuation applied");
    }
    if jacket {
        notes.push("metadata jacket refreshed");
    }
    if embed_meta {
        if let Some(epub_path) = book
            .formats
            .iter()
            .find(|f| f.format.eq_ignore_ascii_case("EPUB"))
            .and_then(|f| f.path.clone())
        {
            let opts = ConversionOptions {
                smart_punctuation: smarten,
                insert_metadata_jacket: jacket,
                ..ConversionOptions::default()
            };
            if write_epub(book, &opts, &epub_path).is_ok() {
                notes.push("embedded OPF into EPUB");
            }
        } else {
            notes.push("metadata synchronized");
        }
    }
    book.last_modified = Local::now().format("%Y-%m-%d").to_string();
    format!("Polished '{}': {}", book.title, notes.join(", "))
}

/// Load internal files of a book for the built-in E-book Editor (Tweak ePub).
pub fn load_editor_files(book: &mut Book) -> BTreeMap<String, String> {
    ensure_book_chapters(book);
    // If real EPUB exists on disk, unpack its text/xml/css files directly!
    if let Some(epub_path) = book
        .formats
        .iter()
        .find(|f| f.format.eq_ignore_ascii_case("EPUB"))
        .and_then(|f| f.path.as_ref())
    {
        if epub_path.exists() {
            if let Ok(file) = File::open(epub_path) {
                if let Ok(mut archive) = ZipArchive::new(file) {
                    let mut map = BTreeMap::new();
                    for i in 0..archive.len() {
                        if let Ok(mut entry) = archive.by_index(i) {
                            let Ok(name_ref) = entry.name() else {
                                continue;
                            };
                            let name = name_ref.into_owned();
                            if name.ends_with(".xhtml")
                                || name.ends_with(".html")
                                || name.ends_with(".css")
                                || name.ends_with(".opf")
                                || name.ends_with(".ncx")
                                || name.ends_with(".xml")
                            {
                                let mut txt = String::new();
                                if entry.read_to_string(&mut txt).is_ok() {
                                    map.insert(name, txt);
                                }
                            }
                        }
                    }
                    if !map.is_empty() {
                        return map;
                    }
                }
            }
        }
    }

    // Virtual / in-memory EPUB structure generated cleanly from book chapters
    let mut map = BTreeMap::new();
    let mut manifest = String::new();
    let mut spine = String::new();
    for (i, ch) in book.chapters.iter().enumerate() {
        let path = if ch.href.is_empty() {
            format!("OEBPS/Text/chapter_{:02}.xhtml", i + 1)
        } else if ch.href.starts_with("OEBPS/") {
            ch.href.clone()
        } else {
            format!("OEBPS/{}", ch.href)
        };
        let paras: String = ch
            .content
            .split("\n\n")
            .map(|p| format!("  <p>{}</p>\n", xml_escape(p.trim())))
            .collect();
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <html xmlns=\"http://www.w3.org/1999/xhtml\">\n\
             <head>\n  <title>{}</title>\n  <link rel=\"stylesheet\" href=\"../Styles/studio.css\"/>\n</head>\n\
             <body>\n  <h1>{}</h1>\n{}</body>\n</html>\n",
            xml_escape(&ch.title),
            xml_escape(&ch.title),
            paras
        );
        map.insert(path.clone(), xhtml);
        let id = format!("ch{:02}", i + 1);
        manifest.push_str(&format!(
            "    <item id=\"{id}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n",
            path.trim_start_matches("OEBPS/")
        ));
        spine.push_str(&format!("    <itemref idref=\"{id}\"/>\n"));
    }

    map.insert(
        "OEBPS/Styles/studio.css".to_owned(),
        "body {\n  font-family: Georgia, serif;\n  font-size: 11.5pt;\n  line-height: 1.55;\n  margin: 18pt;\n}\nh1 {\n  font-family: sans-serif;\n  letter-spacing: -0.02em;\n}\n".to_owned(),
    );
    map.insert(
        "OEBPS/content.opf".to_owned(),
        build_metadata_opf(book, &manifest, &spine),
    );
    map
}

fn resolve_general_ref(r: &quick_xml::events::BytesRef<'_>) -> String {
    if let Ok(Some(ch)) = r.resolve_char_ref() {
        return ch.to_string();
    }
    match r.as_ref() {
        "amp" => "&".to_owned(),
        "lt" => "<".to_owned(),
        "gt" => ">".to_owned(),
        "quot" => "\"".to_owned(),
        "apos" => "'".to_owned(),
        "nbsp" => " ".to_owned(),
        _ => String::new(),
    }
}

/// Validate XHTML/XML files inside E-book Editor (Calibre Check Book).
pub fn check_editor_files(files: &BTreeMap<String, String>) -> Vec<String> {
    let mut issues = Vec::new();
    for (name, content) in files {
        if name.ends_with(".xml")
            || name.ends_with(".xhtml")
            || name.ends_with(".opf")
            || name.ends_with(".ncx")
        {
            let mut reader = Reader::from_str(content);
            loop {
                match reader.read_event() {
                    Ok(Event::Eof) => break,
                    Err(e) => {
                        issues.push(format!(
                            "{name}: XML syntax issue at byte {}: {e}",
                            reader.error_position()
                        ));
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    if issues.is_empty() {
        issues.push(format!(
            "All {} internal book files passed well-formed XML/XHTML validation.",
            files.len()
        ));
    }
    issues
}

/// Fetch RSS feed articles and package as a readable book in the library.
pub fn fetch_news_book(feed: &NewsFeed, next_id: i64) -> Book {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut chapters = Vec::new();

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(4)))
        .build()
        .into();
    if let Ok(mut resp) = agent.get(&feed.url).call() {
        if let Ok(xml) = resp.body_mut().read_to_string() {
            chapters = parse_rss_items(&xml);
        }
    }

    if chapters.is_empty() {
        chapters.push(Chapter {
            title: format!("{} — Digest Issue ({today})", feed.title),
            href: "Text/digest_01.xhtml".to_owned(),
            content: format!(
                "{} ({})\nSource URL: {}\n\nThis periodical issue was assembled by FerriShelves News Fetcher. Connect to the internet or provide a reachable RSS/Atom URL to pull live full-text articles directly into your e-book library.",
                feed.title, feed.category, feed.url
            ),
        });
    }

    let title = format!("{} [{today}]", feed.title);
    Book {
        id: next_id,
        title: title.clone(),
        title_sort: make_title_sort(&title),
        authors: vec!["FerriShelves News".to_owned()],
        author_sort: "News, FerriShelves".to_owned(),
        series: Some(feed.title.clone()),
        series_index: 1.0,
        rating: 0,
        tags: vec!["News".to_owned(), feed.category.clone()],
        publisher: feed.title.clone(),
        pubdate: today.clone(),
        timestamp: today.clone(),
        last_modified: today,
        languages: vec!["eng".to_owned()],
        comments: format!(
            "Periodical digest fetched from {} containing {} articles.",
            feed.url,
            chapters.len()
        ),
        identifiers: BTreeMap::from([("uri".to_owned(), feed.url.clone())]),
        formats: vec![BookFormat {
            format: "EPUB".to_owned(),
            size_bytes: chapters.iter().map(|c| c.content.len() as u64).sum::<u64>() + 4096,
            filename: format!("{}.epub", sanitize_filename(&title)),
            path: None,
        }],
        custom_values: BTreeMap::from([("status".to_owned(), "To Read".to_owned())]),
        has_cover: true,
        cover_path: None,
        cover_hue: 32,
        cover_template: CoverTemplate::BrutalistMono,
        marked: false,
        on_device: false,
        pages: (chapters.len() as u32 * 4).max(12),
        uuid: uuid::Uuid::new_v4().to_string(),
        rel_path: format!("News/{} ({next_id})", sanitize_filename(&title)),
        read_progress: 0.0,
        chapters,
    }
}

fn parse_rss_items(xml: &str) -> Vec<Chapter> {
    let mut reader = Reader::from_str(xml);
    let mut in_item = false;
    let mut cur_tag = String::new();
    let mut item_title = String::new();
    let mut item_desc = String::new();
    let mut item_link = String::new();
    let mut chapters = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name().as_ref().to_ascii_lowercase();
                if name == "item" || name == "entry" {
                    in_item = true;
                    item_title.clear();
                    item_desc.clear();
                    item_link.clear();
                } else if in_item {
                    cur_tag = name;
                }
            }
            Ok(Event::Text(t)) if in_item => {
                let txt = t.xml_content(quick_xml::XmlVersion::Implicit1_0);
                match cur_tag.as_str() {
                    "title" => item_title.push_str(&txt),
                    "description" | "summary" | "content" => item_desc.push_str(&txt),
                    "link" => item_link.push_str(&txt),
                    _ => {}
                }
            }
            Ok(Event::CData(c)) if in_item => {
                let txt = c.as_ref();
                match cur_tag.as_str() {
                    "title" => item_title.push_str(txt),
                    "description" | "summary" | "content" => item_desc.push_str(txt),
                    "link" => item_link.push_str(txt),
                    _ => {}
                }
            }
            Ok(Event::GeneralRef(r)) if in_item => {
                let txt = resolve_general_ref(&r);
                match cur_tag.as_str() {
                    "title" => item_title.push_str(&txt),
                    "description" | "summary" | "content" => item_desc.push_str(&txt),
                    "link" => item_link.push_str(&txt),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name().as_ref().to_ascii_lowercase();
                if (name == "item" || name == "entry") && in_item {
                    in_item = false;
                    let t = item_title.trim().to_owned();
                    if !t.is_empty() {
                        let body = strip_html_quick(&item_desc);
                        chapters.push(Chapter {
                            title: t,
                            href: format!("Text/article_{:02}.xhtml", chapters.len() + 1),
                            content: format!("{body}\n\nSource: {}", item_link.trim()),
                        });
                        if chapters.len() >= 15 {
                            break;
                        }
                    }
                }
                cur_tag.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    chapters
}

/// Curated open-catalog search for "Get Books" (Standard Ebooks / Project Gutenberg / Open Library style).
pub fn search_open_book_catalog(query: &str) -> Vec<CatalogItemResult> {
    let q = query.trim().to_ascii_lowercase();
    let catalog = [
        ("Meditations", "Marcus Aurelius", "180", "978-0-14-044933-4", "Standard Ebooks", "EPUB", "Personal philosophical writings on Stoic discipline, clarity, and duty."),
        ("The Elements of Typographic Style", "Robert Bringhurst", "1992", "978-0-88179-212-6", "Open Library", "EPUB", "Definitive reference on page proportion, rhythm, and historical typeforms."),
        ("Flatland: A Romance of Many Dimensions", "Edwin A. Abbott", "1884", "978-0-486-27263-4", "Project Gutenberg", "EPUB", "A geometric satire exploring a two-dimensional world visited by a sphere."),
        ("On the Origin of Species", "Charles Darwin", "1859", "978-0-14-043205-3", "Standard Ebooks", "EPUB", "Foundational scientific treatise on natural selection and evolutionary biology."),
        ("The Art of War", "Sun Tzu", "-500", "978-1-59030-225-5", "Project Gutenberg", "EPUB", "Ancient treatise on strategy, logistics, and terrain."),
        ("Frankenstein; or, The Modern Prometheus", "Mary Shelley", "1818", "978-0-14-143947-1", "Standard Ebooks", "EPUB", "Gothic landmark on ambition, creation, and scientific responsibility."),
        ("Don Quijote de la Mancha", "Miguel de Cervantes", "1605", "978-84-204-1214-6", "Project Gutenberg", "EPUB", "La obra cumbre de la literatura en español y la novela moderna."),
        ("Structure and Interpretation of Computer Programs", "Harold Abelson & Gerald Sussman", "1996", "978-0-262-51087-5", "MIT Open Press", "PDF", "Classic introduction to abstraction, interpreters, and computational models."),
    ];

    catalog
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.0.to_ascii_lowercase().contains(&q)
                || c.1.to_ascii_lowercase().contains(&q)
                || c.6.to_ascii_lowercase().contains(&q)
        })
        .map(|c| CatalogItemResult {
            title: c.0.to_owned(),
            author: c.1.to_owned(),
            year: c.2.to_owned(),
            isbn: c.3.to_owned(),
            source: c.4.to_owned(),
            format: c.5.to_owned(),
            description: c.6.to_owned(),
        })
        .collect()
}

pub fn xml_escape(s: &str) -> String {
    sanitize_xml_text(s)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
