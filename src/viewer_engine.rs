use crate::model::Chapter;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use zip::ZipArchive;

/// Strip illegal XML 1.0 control characters (common in PDFs, e.g. form-feed 0x0C)
/// so converted EPUB/XHTML documents are always 100% valid XML.
pub fn sanitize_xml_text(s: &str) -> String {
    s.chars()
        .filter(|&c| matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'))
        .collect()
}

/// Convert XHTML/HTML chapter source into cleanly structured, readable paragraphs & headings:
/// - Completely drops `<head>`, `<style>`, `<script>`, `<svg>` contents
/// - Converts `<h1>`..`<h4>` into clean `# Heading` markers
/// - Inserts paragraph breaks on `<p>`, `<div>`, `<li>`, `<blockquote>`, `<pre>`, `<br>`, `<tr>`
/// - Decodes named and numeric HTML entities (`&amp;`, `&mdash;`, `&#8217;`, `&#x2019;`, etc.)
pub fn html_to_structured_text(html: &str) -> (Option<String>, String) {
    let mut extracted_title: Option<String> = None;
    let mut out = String::with_capacity(html.len() / 2);
    let bytes = html.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    let mut skip_tag: Option<&'static str> = None;
    let mut in_title_tag = false;
    let mut title_buf = String::new();
    let mut in_heading = false;
    let mut heading_buf = String::new();

    while i < len {
        if bytes[i] == b'<' {
            let start = i + 1;
            let mut end = start;
            while end < len && bytes[end] != b'>' {
                end += 1;
            }
            let raw_tag = String::from_utf8_lossy(&bytes[start..end]).trim().to_owned();
            i = (end + 1).min(len);

            let is_close = raw_tag.starts_with('/');
            let tag_name = raw_tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            if let Some(st) = skip_tag {
                if is_close && tag_name == st {
                    skip_tag = None;
                }
                continue;
            }

            if !is_close {
                match tag_name.as_str() {
                    "style" => {
                        skip_tag = Some("style");
                        continue;
                    }
                    "script" => {
                        skip_tag = Some("script");
                        continue;
                    }
                    "head" => {
                        // Still allow <title> inside head? Skip head noise cleanly
                        skip_tag = Some("head");
                        continue;
                    }
                    "svg" => {
                        skip_tag = Some("svg");
                        continue;
                    }
                    "title" => {
                        in_title_tag = true;
                        title_buf.clear();
                    }
                    "h1" | "h2" | "h3" | "h4" => {
                        push_para_break(&mut out);
                        in_heading = true;
                        heading_buf.clear();
                    }
                    "p" | "div" | "blockquote" | "pre" | "section" | "article" | "tr" => {
                        push_para_break(&mut out);
                    }
                    "li" => {
                        push_para_break(&mut out);
                        out.push_str("• ");
                    }
                    "br" | "hr" => {
                        out.push('\n');
                    }
                    _ => {}
                }
            } else {
                match tag_name.as_str() {
                    "title" => {
                        in_title_tag = false;
                        let t = decode_html_entities(&title_buf).trim().to_owned();
                        if !t.is_empty() && extracted_title.is_none() {
                            extracted_title = Some(t);
                        }
                    }
                    "h1" | "h2" | "h3" | "h4" => {
                        in_heading = false;
                        let h = decode_html_entities(&heading_buf).trim().to_owned();
                        if !h.is_empty() {
                            if extracted_title.is_none() {
                                extracted_title = Some(h.clone());
                            }
                            out.push_str("## ");
                            out.push_str(&h);
                            push_para_break(&mut out);
                        }
                        heading_buf.clear();
                    }
                    "p" | "div" | "blockquote" | "pre" | "li" | "tr" => {
                        push_para_break(&mut out);
                    }
                    _ => {}
                }
            }
        } else {
            let start = i;
            while i < len && bytes[i] != b'<' {
                i += 1;
            }
            if skip_tag.is_some() {
                continue;
            }
            let chunk = String::from_utf8_lossy(&bytes[start..i]);
            if in_title_tag {
                title_buf.push_str(&chunk);
            } else if in_heading {
                heading_buf.push_str(&chunk);
            } else {
                out.push_str(&chunk);
            }
        }
    }

    let decoded = decode_html_entities(&out);
    // Normalize whitespace inside each paragraph while preserving double-newline paragraph breaks
    let mut paragraphs = Vec::new();
    for raw_para in decoded.split("\n\n") {
        let collapsed = raw_para
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let clean = sanitize_xml_text(&collapsed).trim().to_owned();
        if !clean.is_empty() {
            paragraphs.push(clean);
        }
    }

    (extracted_title, paragraphs.join("\n\n"))
}

fn push_para_break(out: &mut String) {
    if !out.is_empty() && !out.ends_with("\n\n") {
        if out.ends_with('\n') {
            out.push('\n');
        } else {
            out.push_str("\n\n");
        }
    }
}

pub fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            let mut ent = String::new();
            let mut found_semi = false;
            while let Some(&nc) = chars.peek() {
                if nc == ';' {
                    chars.next();
                    found_semi = true;
                    break;
                }
                if ent.len() > 12 || nc.is_whitespace() || nc == '&' {
                    break;
                }
                ent.push(nc);
                chars.next();
            }
            if found_semi {
                match ent.as_str() {
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "apos" => out.push('\''),
                    "nbsp" => out.push(' '),
                    "mdash" => out.push('—'),
                    "ndash" => out.push('–'),
                    "hellip" => out.push('…'),
                    "lsquo" => out.push('‘'),
                    "rsquo" => out.push('’'),
                    "ldquo" => out.push('“'),
                    "rdquo" => out.push('”'),
                    "copy" => out.push('©'),
                    "laquo" => out.push('«'),
                    "raquo" => out.push('»'),
                    e if e.starts_with("#x") || e.starts_with("#X") => {
                        if let Ok(cp) = u32::from_str_radix(&e[2..], 16) {
                            if let Some(ch) = char::from_u32(cp) {
                                out.push(ch);
                                continue;
                            }
                        }
                        out.push(' ');
                    }
                    e if e.starts_with('#') => {
                        if let Ok(cp) = e[1..].parse::<u32>() {
                            if let Some(ch) = char::from_u32(cp) {
                                out.push(ch);
                                continue;
                            }
                        }
                        out.push(' ');
                    }
                    _ => {
                        out.push('&');
                        out.push_str(&ent);
                        out.push(';');
                    }
                }
            } else {
                out.push('&');
                out.push_str(&ent);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Simple percent-decoding for EPUB manifest hrefs (e.g. `chapter%201.xhtml`).
pub fn percent_decode_href(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Detect the page count of a PDF file safely (never panics).
pub fn pdf_page_count(path: &Path) -> usize {
    if !path.exists() {
        return 0;
    }
    if let Ok(out) = Command::new("pdfinfo").arg(path).output() {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("Pages:") {
                    if let Ok(n) = rest.trim().parse::<usize>() {
                        if n > 0 {
                            return n;
                        }
                    }
                }
            }
        }
    }
    // Pure-Rust fallback: count "/Type /Page" (excluding "/Type /Pages") in PDF bytes
    if let Ok(bytes) = fs::read(path) {
        let s = String::from_utf8_lossy(&bytes);
        let mut count = 0usize;
        for part in s.split("/Type").skip(1) {
            let trimmed = part.trim_start();
            if trimmed.starts_with("/Page") && !trimmed.starts_with("/Pages") {
                count += 1;
            }
        }
        if count > 0 {
            return count;
        }
    }
    1
}

/// Render a single 1-based PDF page directly to RGBA pixels in memory for the native viewer.
/// Uses `pdftoppm` piped to stdout (zero temporary files, zero external windows).
pub fn render_pdf_page_rgba(
    path: &Path,
    page_1based: usize,
    dpi: u32,
) -> Result<(usize, usize, Vec<u8>), String> {
    if !path.exists() {
        return Err(format!("PDF file not found: {}", path.display()));
    }
    let page_str = page_1based.max(1).to_string();
    let dpi_str = dpi.clamp(72, 240).to_string();

    let output = Command::new("pdftoppm")
        .args(["-png", "-r", &dpi_str, "-f", &page_str, "-l", &page_str])
        .arg(path)
        .output()
        .map_err(|e| format!("PDF renderer unavailable (pdftoppm): {e}"))?;

    if !output.status.success() || output.stdout.is_empty() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed rendering PDF page {page_1based}: {}", err.trim()));
    }

    let img = image::load_from_memory(&output.stdout)
        .map_err(|e| format!("Failed decoding rendered PDF page: {e}"))?;
    let rgba = img.to_rgba8();
    Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

/// Extract text chapters from a real PDF file cleanly for both native reading and PDF -> EPUB conversion.
pub fn extract_pdf_chapters(path: &Path, book_title: &str) -> Vec<Chapter> {
    if !path.exists() {
        return Vec::new();
    }

    // 1. Primary path: pdftotext (fast, UTF-8 clean, separates pages with \x0C)
    if let Ok(output) = Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(path)
        .arg("-")
        .output()
    {
        if output.status.success() && !output.stdout.is_empty() {
            let raw = String::from_utf8_lossy(&output.stdout);
            let mut chapters = Vec::new();
            let raw_pages: Vec<&str> = raw.split('\x0C').collect();

            // Group pages into clean readable chapters (or 1 chapter per page for shorter PDFs)
            let group_size = if raw_pages.len() <= 40 { 1 } else { 5 };
            for (g_idx, chunk) in raw_pages.chunks(group_size).enumerate() {
                let mut combined = String::new();
                for p in chunk {
                    let clean = sanitize_xml_text(p).trim().to_owned();
                    if !clean.is_empty() {
                        if !combined.is_empty() {
                            combined.push_str("\n\n");
                        }
                        combined.push_str(&clean);
                    }
                }
                if combined.is_empty() {
                    continue;
                }
                let start_pg = g_idx * group_size + 1;
                let end_pg = (start_pg + chunk.len() - 1).min(raw_pages.len());
                let heading = if group_size == 1 {
                    let first_line = combined
                        .lines()
                        .find(|l| l.trim().len() >= 3)
                        .map(|l| l.trim().chars().take(48).collect::<String>())
                        .unwrap_or_else(|| format!("Page {start_pg}"));
                    format!("Page {start_pg} — {first_line}")
                } else {
                    format!("Pages {start_pg}–{end_pg}")
                };
                chapters.push(Chapter {
                    title: heading,
                    href: format!("Text/pdf_sec_{:03}.xhtml", chapters.len() + 1),
                    content: combined,
                });
            }
            if !chapters.is_empty() {
                return chapters;
            }
        }
    }

    // 2. Pure-Rust fallback: extract parenthesized PDF literal text strings from uncompressed streams
    if let Ok(bytes) = fs::read(path) {
        let extracted = extract_pdf_ascii_fallback(&bytes);
        if !extracted.trim().is_empty() {
            return vec![Chapter {
                title: format!("{book_title} (Extracted Text)"),
                href: "Text/pdf_001.xhtml".to_owned(),
                content: sanitize_xml_text(&extracted),
            }];
        }
    }

    // 3. Scanned / image-only PDF fallback (never empty, never crashes!)
    let pages = pdf_page_count(path);
    vec![Chapter {
        title: format!("{book_title} ({pages} visual pages)"),
        href: "Text/pdf_001.xhtml".to_owned(),
        content: format!(
            "{book_title}\n\nThis PDF contains {pages} visual page(s) without an embedded text layer (scanned or image-based document). Use Visual Page Mode in the native PDF viewer to inspect every page at full clarity."
        ),
    }]
}

fn extract_pdf_ascii_fallback(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut in_paren = false;
    let mut escaped = false;
    let mut cur = String::new();

    for &b in bytes.iter().take(2_000_000) {
        if in_paren {
            if escaped {
                escaped = false;
                if (0x20..=0x7E).contains(&b) {
                    cur.push(b as char);
                }
            } else if b == b'\\' {
                escaped = true;
            } else if b == b')' {
                in_paren = false;
                if cur.len() >= 3 && cur.chars().any(|c| c.is_alphabetic()) {
                    out.push_str(&cur);
                    out.push(' ');
                }
                cur.clear();
            } else if (0x20..=0x7E).contains(&b) {
                cur.push(b as char);
            }
        } else if b == b'(' {
            in_paren = true;
            cur.clear();
        }
        if out.len() > 120_000 {
            break;
        }
    }
    out
}

/// Extract page 1 of a PDF as PNG bytes for use as cover art.
pub fn extract_pdf_cover_png(path: &Path) -> Option<Vec<u8>> {
    let out = Command::new("pdftoppm")
        .args(["-png", "-r", "110", "-f", "1", "-l", "1"])
        .arg(path)
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(out.stdout)
    } else {
        None
    }
}

/// List image pages inside a CBZ/ZIP comic archive, sorted naturally.
pub fn list_cbz_pages(path: &Path) -> Vec<String> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            if entry.is_dir() {
                continue;
            }
            let Ok(name_ref) = entry.name() else {
                continue;
            };
            let name = name_ref.into_owned();
            let lower = name.to_ascii_lowercase();
            if !lower.contains("__macosx")
                && (lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".png")
                    || lower.ends_with(".webp")
                    || lower.ends_with(".gif")
                    || lower.ends_with(".bmp"))
            {
                names.push(name);
            }
        }
    }
    names.sort_by(|a, b| natural_cmp(a, b));
    names
}

/// Load a specific page image from a CBZ/ZIP comic archive into RGBA pixels.
pub fn load_cbz_page_rgba(
    path: &Path,
    entry_name: &str,
) -> Result<(usize, usize, Vec<u8>), String> {
    let file = File::open(path).map_err(|e| format!("Cannot open CBZ: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid CBZ archive: {e}"))?;
    let mut entry = archive
        .by_name(entry_name)
        .map_err(|e| format!("Missing page '{entry_name}': {e}"))?;
    let mut bytes = Vec::new();
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading CBZ page: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Failed decoding comic image: {e}"))?;
    let rgba = img.to_rgba8();
    Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

/// Extract first image from CBZ for cover preview.
pub fn extract_cbz_cover_bytes(path: &Path) -> Option<Vec<u8>> {
    let pages = list_cbz_pages(path);
    let first = pages.first()?;
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(first).ok()?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Pure-Rust DOCX (`word/document.xml`) extractor.
pub fn extract_docx_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Vec::new();
    };
    let Ok(mut doc) = archive.by_name("word/document.xml") else {
        return Vec::new();
    };
    let mut xml = String::new();
    if doc.read_to_string(&mut xml).is_err() {
        return Vec::new();
    }

    let mut reader = Reader::from_str(&xml);
    let mut paragraphs = Vec::new();
    let mut cur_para = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Text(t)) => {
                cur_para.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
            }
            Ok(Event::GeneralRef(r)) => {
                if let Ok(Some(ch)) = r.resolve_char_ref() {
                    cur_para.push(ch);
                } else {
                    match r.as_ref() {
                        "amp" => cur_para.push('&'),
                        "lt" => cur_para.push('<'),
                        "gt" => cur_para.push('>'),
                        "quot" => cur_para.push('"'),
                        "apos" => cur_para.push('\''),
                        "nbsp" => cur_para.push(' '),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                if e.name().as_ref().ends_with(":p") || e.name().as_ref() == "p" {
                    let clean = sanitize_xml_text(&cur_para).trim().to_owned();
                    if !clean.is_empty() {
                        paragraphs.push(clean);
                    }
                    cur_para.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    if paragraphs.is_empty() {
        return Vec::new();
    }
    vec![Chapter {
        title: title.to_owned(),
        href: "Text/docx_001.xhtml".to_owned(),
        content: paragraphs.join("\n\n"),
    }]
}

/// Pure-Rust ODT (`content.xml`) extractor.
pub fn extract_odt_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Vec::new();
    };
    let Ok(mut doc) = archive.by_name("content.xml") else {
        return Vec::new();
    };
    let mut xml = String::new();
    if doc.read_to_string(&mut xml).is_err() {
        return Vec::new();
    }
    let mut reader = Reader::from_str(&xml);
    let mut paragraphs = Vec::new();
    let mut cur = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Text(t)) => {
                cur.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
            }
            Ok(Event::GeneralRef(r)) => {
                if let Ok(Some(ch)) = r.resolve_char_ref() {
                    cur.push(ch);
                } else {
                    match r.as_ref() {
                        "amp" => cur.push('&'),
                        "lt" => cur.push('<'),
                        "gt" => cur.push('>'),
                        "quot" => cur.push('"'),
                        "apos" => cur.push('\''),
                        "nbsp" => cur.push(' '),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let n = e.name();
                if n.as_ref().ends_with(":p") || n.as_ref().ends_with(":h") {
                    let clean = sanitize_xml_text(&cur).trim().to_owned();
                    if !clean.is_empty() {
                        paragraphs.push(clean);
                    }
                    cur.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    if paragraphs.is_empty() {
        return Vec::new();
    }
    vec![Chapter {
        title: title.to_owned(),
        href: "Text/odt_001.xhtml".to_owned(),
        content: paragraphs.join("\n\n"),
    }]
}

/// Pure-Rust FB2 XML extractor into chapters.
pub fn extract_fb2_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let Ok(xml) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut reader = Reader::from_str(&xml);
    let mut chapters = Vec::new();
    let mut in_title = false;
    let mut cur_title = String::new();
    let mut cur_body = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let n = e.name().as_ref().to_ascii_lowercase();
                if n == "section" && !cur_body.trim().is_empty() {
                    chapters.push(Chapter {
                        title: if cur_title.trim().is_empty() {
                            format!("Section {}", chapters.len() + 1)
                        } else {
                            cur_title.trim().to_owned()
                        },
                        href: format!("Text/fb2_{:03}.xhtml", chapters.len() + 1),
                        content: sanitize_xml_text(&cur_body).trim().to_owned(),
                    });
                    cur_title.clear();
                    cur_body.clear();
                } else if n == "title" {
                    in_title = true;
                }
            }
            Ok(Event::End(e)) => {
                let n = e.name().as_ref().to_ascii_lowercase();
                if n == "title" {
                    in_title = false;
                } else if n == "p" {
                    cur_body.push_str("\n\n");
                }
            }
            Ok(Event::Text(t)) => {
                let txt = t.xml_content(quick_xml::XmlVersion::Implicit1_0);
                if in_title {
                    cur_title.push_str(&txt);
                    cur_title.push(' ');
                } else {
                    cur_body.push_str(&txt);
                }
            }
            Ok(Event::GeneralRef(r)) => {
                let ch = if let Ok(Some(c)) = r.resolve_char_ref() {
                    c.to_string()
                } else {
                    match r.as_ref() {
                        "amp" => "&".to_owned(),
                        "lt" => "<".to_owned(),
                        "gt" => ">".to_owned(),
                        "quot" => "\"".to_owned(),
                        "apos" => "'".to_owned(),
                        "nbsp" => " ".to_owned(),
                        _ => String::new(),
                    }
                };
                if in_title {
                    cur_title.push_str(&ch);
                } else {
                    cur_body.push_str(&ch);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    if !cur_body.trim().is_empty() {
        chapters.push(Chapter {
            title: if cur_title.trim().is_empty() {
                title.to_owned()
            } else {
                cur_title.trim().to_owned()
            },
            href: format!("Text/fb2_{:03}.xhtml", chapters.len() + 1),
            content: sanitize_xml_text(&cur_body).trim().to_owned(),
        });
    }
    chapters
}

/// Pure-Rust RTF control-word decoder.
pub fn extract_rtf_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = String::with_capacity(raw.len() / 2);
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => {
                if let Some(&next) = chars.peek() {
                    if matches!(next, '\\' | '{' | '}') {
                        out.push(next);
                        chars.next();
                    } else {
                        let mut word = String::new();
                        while let Some(&ch) = chars.peek() {
                            if ch.is_ascii_alphanumeric() || ch == '-' {
                                word.push(ch);
                                chars.next();
                            } else {
                                if ch == ' ' {
                                    chars.next();
                                }
                                break;
                            }
                        }
                        if word == "par" || word == "line" {
                            out.push_str("\n\n");
                        }
                    }
                }
            }
            '\r' | '\n' => {}
            other => out.push(other),
        }
    }
    let clean = sanitize_xml_text(&out).trim().to_owned();
    if clean.is_empty() {
        Vec::new()
    } else {
        vec![Chapter {
            title: title.to_owned(),
            href: "Text/rtf_001.xhtml".to_owned(),
            content: clean,
        }]
    }
}

/// Extract readable chapters from legacy Microsoft Word binary `.doc` files (OLE2 / Word 97-2003),
/// as well as misnamed `.doc` files that are actually DOCX, RTF, or HTML.
/// Never dumps raw binary garbage into the viewer.
pub fn extract_doc_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    if bytes.is_empty() {
        return Vec::new();
    }

    // 1. Magic byte detection for renamed DOCX / RTF / HTML files with `.doc` extension
    if bytes.starts_with(b"PK\x03\x04") {
        let chs = extract_docx_chapters(path, title);
        if !chs.is_empty() {
            return chs;
        }
    }
    if bytes.starts_with(b"{\\rtf") {
        let chs = extract_rtf_chapters(path, title);
        if !chs.is_empty() {
            return chs;
        }
    }
    let head_ascii = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if head_ascii.contains("<html") || head_ascii.contains("<!doctype html") || head_ascii.contains("<body") {
        let raw = String::from_utf8_lossy(&bytes);
        let (_, structured) = html_to_structured_text(&raw);
        if !structured.trim().is_empty() {
            return chunk_plain_text(title, &structured);
        }
    }

    // 2. External converters if installed on system (antiword / catdoc)
    for (tool, args) in [("antiword", &["-m", "UTF-8.txt"][..]), ("catdoc", &["-d", "utf-8"][..])] {
        if let Ok(out) = Command::new(tool).args(args).arg(path).output() {
            if out.status.success() && !out.stdout.is_empty() {
                let text = sanitize_xml_text(&String::from_utf8_lossy(&out.stdout));
                if text.trim().len() > 20 {
                    return chunk_plain_text(title, &text);
                }
            }
        }
    }

    // 3. Pure-Rust OLE2 Compound File + MS-DOC Piece Table (Clx / PlcPcd) parser
    if bytes.len() >= 512 && bytes[0..8] == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
        if let Some(text) = extract_ole2_word_doc_text(&bytes) {
            if text.trim().len() > 20 {
                return chunk_plain_text(title, &text);
            }
        }
    }

    // 4. Clean UTF-16LE / CP1252 prose extractor fallback (strictly rejects binary noise)
    let fallback = extract_clean_prose_runs(&bytes);
    if fallback.trim().len() > 40 {
        return chunk_plain_text(title, &fallback);
    }

    vec![Chapter {
        title: format!("{title} (Legacy DOC)"),
        href: "Text/doc_001.xhtml".to_owned(),
        content: format!(
            "{title}\n\nThis legacy Microsoft Word (.doc) file uses an unsupported or encrypted binary layout. Convert it to DOCX or EPUB for complete formatting preservation."
        ),
    }]
}

/// Pure-Rust OLE2 Compound Binary File reader + MS-DOC WordDocument Piece Table parser.
fn extract_ole2_word_doc_text(data: &[u8]) -> Option<String> {
    if data.len() < 512 {
        return None;
    }
    let u16_le = |off: usize| -> u16 {
        u16::from_le_bytes([data[off], data[off + 1]])
    };
    let u32_le = |off: usize| -> u32 {
        u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
    };

    let sector_shift = u16_le(30) as u32;
    let sector_size = 1usize.checked_shl(sector_shift)?;
    if sector_size < 512 || sector_size > 4096 {
        return None;
    }
    let dir_start = u32_le(48);

    // Read FAT sectors from the 109 DIFAT entries in the OLE2 header (offset 76..512)
    let mut fat: Vec<u32> = Vec::new();
    for i in 0..109 {
        let sec = u32_le(76 + i * 4);
        if sec >= 0xFFFF_FFFC {
            continue;
        }
        let off = 512 + (sec as usize) * sector_size;
        if off + sector_size > data.len() {
            break;
        }
        for j in (0..sector_size).step_by(4) {
            fat.push(u32_le(off + j));
        }
    }

    let read_chain = |start_sec: u32, max_len: usize| -> Vec<u8> {
        let mut out = Vec::new();
        let mut cur = start_sec;
        let mut steps = 0usize;
        while cur < 0xFFFF_FFFC && steps < 65536 {
            let off = 512 + (cur as usize) * sector_size;
            if off + sector_size > data.len() {
                break;
            }
            out.extend_from_slice(&data[off..off + sector_size]);
            if out.len() >= max_len {
                out.truncate(max_len);
                break;
            }
            let next = fat.get(cur as usize).copied().unwrap_or(0xFFFF_FFFE);
            if next == cur {
                break;
            }
            cur = next;
            steps += 1;
        }
        out
    };

    // Parse OLE2 Directory stream (128-byte entries) to locate WordDocument, 1Table, 0Table
    let dir_bytes = read_chain(dir_start, 2 * 1024 * 1024);
    let mut word_doc: Option<Vec<u8>> = None;
    let mut table1: Option<Vec<u8>> = None;
    let mut table0: Option<Vec<u8>> = None;

    for chunk in dir_bytes.chunks_exact(128) {
        let name_len = u16::from_le_bytes([chunk[64], chunk[65]]) as usize;
        if name_len < 2 || name_len > 64 {
            continue;
        }
        let utf16_units: Vec<u16> = chunk[0..name_len - 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let entry_name = String::from_utf16_lossy(&utf16_units);
        let entry_type = chunk[66];
        if entry_type != 2 {
            // 2 = Stream object
            continue;
        }
        let start_sec = u32::from_le_bytes([chunk[116], chunk[117], chunk[118], chunk[119]]);
        let stream_size = u32::from_le_bytes([chunk[120], chunk[121], chunk[122], chunk[123]]) as usize;
        if stream_size == 0 || stream_size > 64 * 1024 * 1024 {
            continue;
        }
        match entry_name.as_str() {
            "WordDocument" => word_doc = Some(read_chain(start_sec, stream_size)),
            "1Table" => table1 = Some(read_chain(start_sec, stream_size)),
            "0Table" => table0 = Some(read_chain(start_sec, stream_size)),
            _ => {}
        }
    }

    let wd = word_doc?;
    if wd.len() < 0x01AA {
        return None;
    }

    let flags = u16::from_le_bytes([wd[0x000A], wd[0x000B]]);
    let encrypted = (flags & 0x0100) != 0;
    if encrypted {
        return None;
    }
    let use_1table = (flags & 0x0200) != 0;
    let table_stream = if use_1table {
        table1.as_ref().or(table0.as_ref())
    } else {
        table0.as_ref().or(table1.as_ref())
    };

    // Try exact MS-DOC Piece Table (Clx -> Pcdt -> PlcPcd)
    if let Some(tbl) = table_stream {
        let fc_clx = u32::from_le_bytes([wd[0x01A2], wd[0x01A3], wd[0x01A4], wd[0x01A5]]) as usize;
        let lcb_clx = u32::from_le_bytes([wd[0x01A6], wd[0x01A7], wd[0x01A8], wd[0x01A9]]) as usize;
        if lcb_clx > 5 && fc_clx + lcb_clx <= tbl.len() {
            let clx = &tbl[fc_clx..fc_clx + lcb_clx];
            let mut pos = 0usize;
            // Skip any Prc (0x01) records before Pcdt (0x02)
            while pos < clx.len() && clx[pos] == 0x01 {
                if pos + 3 > clx.len() {
                    break;
                }
                let cb = u16::from_le_bytes([clx[pos + 1], clx[pos + 2]]) as usize;
                pos += 3 + cb;
            }
            if pos + 5 <= clx.len() && clx[pos] == 0x02 {
                let lcb_pcdt = u32::from_le_bytes([
                    clx[pos + 1],
                    clx[pos + 2],
                    clx[pos + 3],
                    clx[pos + 4],
                ]) as usize;
                let pcd_start = pos + 5;
                if lcb_pcdt >= 12 && pcd_start + lcb_pcdt <= clx.len() {
                    let plcpcd = &clx[pcd_start..pcd_start + lcb_pcdt];
                    // Number of pieces n satisfies: 4*(n+1) + 8*n = lcb_pcdt => n = (lcb_pcdt - 4) / 12
                    let n = (lcb_pcdt - 4) / 12;
                    let mut text = String::new();
                    for i in 0..n {
                        let cp_start = u32::from_le_bytes([
                            plcpcd[i * 4],
                            plcpcd[i * 4 + 1],
                            plcpcd[i * 4 + 2],
                            plcpcd[i * 4 + 3],
                        ]);
                        let cp_end = u32::from_le_bytes([
                            plcpcd[(i + 1) * 4],
                            plcpcd[(i + 1) * 4 + 1],
                            plcpcd[(i + 1) * 4 + 2],
                            plcpcd[(i + 1) * 4 + 3],
                        ]);
                        if cp_end <= cp_start {
                            continue;
                        }
                        let char_count = (cp_end - cp_start) as usize;
                        let pcd_off = (n + 1) * 4 + i * 8;
                        if pcd_off + 6 > plcpcd.len() {
                            break;
                        }
                        let fc_raw = u32::from_le_bytes([
                            plcpcd[pcd_off + 2],
                            plcpcd[pcd_off + 3],
                            plcpcd[pcd_off + 4],
                            plcpcd[pcd_off + 5],
                        ]);
                        let is_compressed = (fc_raw & 0x4000_0000) != 0;
                        let fc = (fc_raw & 0x3FFF_FFFF) as usize;

                        if is_compressed {
                            let byte_off = fc / 2;
                            let byte_end = (byte_off + char_count).min(wd.len());
                            if byte_off < byte_end {
                                for &b in &wd[byte_off..byte_end] {
                                    push_word_char(&mut text, cp1252_to_char(b));
                                }
                            }
                        } else {
                            let byte_off = fc;
                            let byte_end = (byte_off + char_count * 2).min(wd.len());
                            if byte_off + 1 < byte_end {
                                for pair in wd[byte_off..byte_end].chunks_exact(2) {
                                    let unit = u16::from_le_bytes([pair[0], pair[1]]);
                                    if let Some(ch) = char::from_u32(unit as u32) {
                                        push_word_char(&mut text, ch);
                                    }
                                }
                            }
                        }
                    }
                    let cleaned = normalize_doc_paragraphs(&text);
                    if cleaned.len() > 20 {
                        return Some(cleaned);
                    }
                }
            }
        }
    }

    // Fallback: extract clean prose from the WordDocument stream itself (skipping the 512-byte FIB)
    if wd.len() > 512 {
        let prose = extract_clean_prose_runs(&wd[512..]);
        if prose.len() > 40 {
            return Some(prose);
        }
    }
    None
}

fn push_word_char(out: &mut String, ch: char) {
    match ch {
        '\r' | '\u{000B}' | '\u{000C}' => out.push_str("\n\n"),
        '\t' => out.push(' '),
        '\u{0007}' => out.push_str("  "), // Word table cell separator
        '\u{0001}'..='\u{001F}' => {}     // Strip Word field/picture control markers (0x13, 0x14, 0x15, etc.)
        c => out.push(c),
    }
}

fn cp1252_to_char(b: u8) -> char {
    match b {
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        other => other as char,
    }
}

fn normalize_doc_paragraphs(raw: &str) -> String {
    let mut paras = Vec::new();
    for part in raw.split("\n\n") {
        let collapsed = part.split_whitespace().collect::<Vec<_>>().join(" ");
        let clean = sanitize_xml_text(&collapsed).trim().to_owned();
        if !clean.is_empty() {
            paras.push(clean);
        }
    }
    paras.join("\n\n")
}

/// Extract clean human-readable UTF-16LE or CP1252 prose paragraphs while rejecting binary structs.
fn extract_clean_prose_runs(bytes: &[u8]) -> String {
    // Try UTF-16LE prose scan first (most Word 97+ files)
    let mut utf16_paras = Vec::new();
    let mut cur = String::new();
    for pair in bytes.chunks_exact(2) {
        let u = u16::from_le_bytes([pair[0], pair[1]]);
        let ch = char::from_u32(u as u32);
        match ch {
            Some('\r') | Some('\n') => {
                if is_human_prose(&cur) {
                    utf16_paras.push(cur.trim().to_owned());
                }
                cur.clear();
            }
            Some(c) if c == ' ' || c == '\t' || (c >= ' ' && c <= '~') || (c >= '\u{00A0}' && c <= '\u{024F}') => {
                cur.push(c);
            }
            _ => {
                if is_human_prose(&cur) {
                    utf16_paras.push(cur.trim().to_owned());
                }
                cur.clear();
            }
        }
    }
    if is_human_prose(&cur) {
        utf16_paras.push(cur.trim().to_owned());
    }
    if utf16_paras.len() >= 3 {
        return utf16_paras.join("\n\n");
    }

    // CP1252 prose scan fallback
    let mut ascii_paras = Vec::new();
    cur.clear();
    for &b in bytes {
        let c = cp1252_to_char(b);
        if b == b'\r' || b == b'\n' {
            if is_human_prose(&cur) {
                ascii_paras.push(cur.trim().to_owned());
            }
            cur.clear();
        } else if (0x20..=0x7E).contains(&b) || b >= 0xA0 {
            cur.push(c);
        } else {
            if is_human_prose(&cur) {
                ascii_paras.push(cur.trim().to_owned());
            }
            cur.clear();
        }
    }
    if is_human_prose(&cur) {
        ascii_paras.push(cur.trim().to_owned());
    }
    ascii_paras.join("\n\n")
}

fn is_human_prose(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 16 {
        return false;
    }
    // Reject OLE2 stream & Microsoft internal boilerplate names
    let forbidden = [
        "Root Entry",
        "WordDocument",
        "SummaryInformation",
        "CompObj",
        "Microsoft Word",
        "Times New Roman",
        "Calibri",
        "Normal.dot",
        "MsoDataStore",
    ];
    if forbidden.iter().any(|f| t.contains(f)) {
        return false;
    }
    let words = t.split_whitespace().count();
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    words >= 3 && letters * 100 / t.len().max(1) >= 55
}

/// Extract readable chapters from MOBI, AZW3, PRC, PDB, LIT, CHM, PDR, MBP formats
/// natively inside the app without ever launching an external viewer or dumping binary garbage.
pub fn extract_legacy_ebook_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Handle Mobipocket/Palm sidecar annotation files (.mbp, .pdr) gracefully
    if ext == "mbp" || ext == "pdr" {
        if let Some(parent) = path.parent() {
            if let Ok(rd) = fs::read_dir(parent) {
                // If a companion real book (.mobi, .epub, .pdf, .prc, .pdb, .azw3) sits alongside this sidecar, read it!
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_file() && p != path {
                        let e2 = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        match e2.as_str() {
                            "epub" | "kepub" => {
                                if let Ok(parsed) = crate::ebook::parse_epub_public(&p) {
                                    if !parsed.is_empty() {
                                        return parsed;
                                    }
                                }
                            }
                            "pdf" => {
                                let chs = extract_pdf_chapters(&p, title);
                                if !chs.is_empty() {
                                    return chs;
                                }
                            }
                            "mobi" | "azw3" | "azw" | "prc" | "pdb" => {
                                let chs = extract_legacy_ebook_chapters(&p, title);
                                if !chs.is_empty() {
                                    return chs;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let prose = fs::read(path)
            .map(|b| extract_clean_prose_runs(&b))
            .unwrap_or_default();
        return vec![Chapter {
            title: format!("{title} ({} sidecar)", ext.to_uppercase()),
            href: "Text/sidecar_001.xhtml".to_owned(),
            content: if prose.len() > 24 {
                prose
            } else {
                format!(
                    "{title}\n\nThis .{} file is a Mobipocket/Palm reader metadata & bookmarks sidecar rather than a full book body. Open the companion MOBI, EPUB, or PDF file to read the complete book.",
                    ext
                )
            },
        }];
    }

    // Primary path for MOBI / AZW3 / PDB / PRC / LIT / CHM:
    // Silently convert to a temporary EPUB (preserving REAL chapters & ToC!) via local ebook-convert
    if Path::new("/usr/bin/ebook-convert").exists() && path.exists() {
        let tmp_epub = std::env::temp_dir().join(format!(
            "ferrishelves_view_{}.epub",
            uuid::Uuid::new_v4()
        ));
        if let Ok(status) = Command::new("/usr/bin/ebook-convert")
            .arg(path)
            .arg(&tmp_epub)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
        {
            if status.success() && tmp_epub.exists() {
                if let Ok(chapters) = crate::ebook::parse_epub_public(&tmp_epub) {
                    let _ = fs::remove_file(&tmp_epub);
                    if !chapters.is_empty() {
                        return chapters;
                    }
                }
            }
        }
        let _ = fs::remove_file(&tmp_epub);
    }

    // Pure-Rust clean prose fallback (strictly filters binary headers!)
    if let Ok(bytes) = fs::read(path) {
        let prose = extract_clean_prose_runs(&bytes);
        if prose.trim().len() > 40 {
            return chunk_plain_text(title, &prose);
        }
    }
    Vec::new()
}

fn chunk_plain_text(title: &str, text: &str) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    let mut cur = String::new();
    for para in text.split("\n\n") {
        let p = para.trim();
        if p.is_empty() {
            continue;
        }
        if cur.len() > 8000 {
            chapters.push(Chapter {
                title: format!("{title} — Part {}", chapters.len() + 1),
                href: format!("Text/part_{:03}.xhtml", chapters.len() + 1),
                content: std::mem::take(&mut cur),
            });
        }
        if !cur.is_empty() {
            cur.push_str("\n\n");
        }
        cur.push_str(p);
    }
    if !cur.is_empty() {
        chapters.push(Chapter {
            title: if chapters.is_empty() {
                title.to_owned()
            } else {
                format!("{title} — Part {}", chapters.len() + 1)
            },
            href: format!("Text/part_{:03}.xhtml", chapters.len() + 1),
            content: cur,
        });
    }
    chapters
}

/// Natural numeric string sorting ("page2.jpg" < "page10.jpg").
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(&ac), Some(&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut an = 0u64;
                while let Some(&c) = ai.peek() {
                    if let Some(d) = c.to_digit(10) {
                        an = an.saturating_mul(10).saturating_add(d as u64);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut bn = 0u64;
                while let Some(&c) = bi.peek() {
                    if let Some(d) = c.to_digit(10) {
                        bn = bn.saturating_mul(10).saturating_add(d as u64);
                        bi.next();
                    } else {
                        break;
                    }
                }
                if an != bn {
                    return an.cmp(&bn);
                }
            }
            (Some(&ac), Some(&bc)) => {
                let ord = ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase());
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}
