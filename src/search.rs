use crate::model::{Book, FtsHit, TriFilter, VirtualLibrary};
use std::collections::BTreeMap;

/// Evaluate a Calibre-compatible search query against a book.
/// Supports:
/// - Free-text substring search across title, authors, tags, series, publisher, comments, formats, identifiers
/// - Boolean operators: AND, OR, NOT, leading '-' negation
/// - Quoted phrases: "science fiction"
/// - Field prefixes: title:, author:/authors:, tag:/tags:, series:, publisher:, format:/formats:,
///   rating: (>=, <=, >, <, =, e.g. rating:>=4 or rating:5), language:/languages:, isbn:,
///   identifiers:, pubdate:, size:, pages:, marked:true|false, cover:true|false, comments:, vl:, #custom:
/// - Exact match prefix '=' after field (e.g. tag:=Rust)
pub fn matches_query(book: &Book, query: &str, vls: &[VirtualLibrary]) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let tokens = tokenize(trimmed);
    if tokens.is_empty() {
        return true;
    }
    eval_or(&tokens, book, vls)
}

fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn eval_or(tokens: &[String], book: &Book, vls: &[VirtualLibrary]) -> bool {
    // Split on top-level "OR" (case-insensitive)
    let mut groups: Vec<&[String]> = Vec::new();
    let mut start = 0;
    for (i, tok) in tokens.iter().enumerate() {
        if tok.eq_ignore_ascii_case("OR") {
            if i > start {
                groups.push(&tokens[start..i]);
            }
            start = i + 1;
        }
    }
    if start < tokens.len() {
        groups.push(&tokens[start..]);
    }
    if groups.is_empty() {
        return true;
    }
    groups.iter().any(|g| eval_and(g, book, vls))
}

fn eval_and(tokens: &[String], book: &Book, vls: &[VirtualLibrary]) -> bool {
    let mut i = 0;
    let mut negate_next = false;
    while i < tokens.len() {
        let tok = &tokens[i];
        i += 1;
        if tok.eq_ignore_ascii_case("AND") {
            continue;
        }
        if tok.eq_ignore_ascii_case("NOT") {
            negate_next = !negate_next;
            continue;
        }
        let (neg, raw) = if let Some(rest) = tok.strip_prefix('-') {
            (!negate_next, rest)
        } else {
            (negate_next, tok.as_str())
        };
        negate_next = false;

        if raw.is_empty() {
            continue;
        }
        let m = eval_atom(raw, book, vls);
        let ok = if neg { !m } else { m };
        if !ok {
            return false;
        }
    }
    true
}

fn eval_atom(raw: &str, book: &Book, vls: &[VirtualLibrary]) -> bool {
    if let Some((field_raw, val_raw)) = raw.split_once(':') {
        let field = field_raw.to_ascii_lowercase();
        let val = val_raw.trim();
        let (exact, needle) = if let Some(rest) = val.strip_prefix('=') {
            (true, rest.to_ascii_lowercase())
        } else {
            (false, val.to_ascii_lowercase())
        };

        let match_str = |hay: &str| -> bool {
            let h = hay.to_ascii_lowercase();
            if exact {
                h == needle
            } else {
                h.contains(&needle)
            }
        };

        match field.as_str() {
            "title" => return match_str(&book.title),
            "author" | "authors" => {
                return book.authors.iter().any(|a| match_str(a))
                    || match_str(&book.author_sort);
            }
            "tag" | "tags" => {
                if needle == "false" {
                    return book.tags.is_empty();
                }
                if needle == "true" {
                    return !book.tags.is_empty();
                }
                return book.tags.iter().any(|t| match_str(t));
            }
            "series" => {
                if needle == "false" {
                    return book.series.is_none();
                }
                if needle == "true" {
                    return book.series.is_some();
                }
                return book.series.as_deref().is_some_and(match_str);
            }
            "publisher" | "publishers" => return match_str(&book.publisher),
            "format" | "formats" => {
                if needle == "false" {
                    return book.formats.is_empty();
                }
                return book.formats.iter().any(|f| match_str(&f.format));
            }
            "language" | "languages" => return book.languages.iter().any(|l| match_str(l)),
            "comments" => return match_str(&book.comments),
            "pubdate" => return match_str(&book.pubdate),
            "isbn" => {
                return book
                    .identifiers
                    .get("isbn")
                    .is_some_and(|v| match_str(v));
            }
            "identifiers" | "id" => {
                if let Ok(num) = needle.parse::<i64>() {
                    if book.id == num {
                        return true;
                    }
                }
                return book
                    .identifiers
                    .iter()
                    .any(|(k, v)| match_str(k) || match_str(v) || match_str(&format!("{k}:{v}")));
            }
            "marked" => {
                return match needle.as_str() {
                    "true" | "yes" | "1" => book.marked,
                    "false" | "no" | "0" => !book.marked,
                    _ => book.marked,
                };
            }
            "ondevice" => {
                return match needle.as_str() {
                    "true" | "yes" | "1" => book.on_device,
                    "false" | "no" | "0" => !book.on_device,
                    _ => book.on_device,
                };
            }
            "cover" | "has_cover" => {
                return match needle.as_str() {
                    "true" | "yes" | "1" => book.has_cover,
                    "false" | "no" | "0" => !book.has_cover,
                    _ => book.has_cover,
                };
            }
            "rating" => {
                let stars = book.stars() as f64;
                return eval_numeric_cmp(stars, val);
            }
            "pages" => {
                return eval_numeric_cmp(book.pages as f64, val);
            }
            "size" => {
                let kb = (book.primary_size_bytes() as f64) / 1024.0;
                return eval_numeric_cmp(kb, val);
            }
            "vl" => {
                if let Some(vl) = vls.iter().find(|v| v.name.to_ascii_lowercase() == needle) {
                    return matches_query(book, &vl.query, vls);
                }
                return false;
            }
            f if f.starts_with('#') => {
                let key = &f[1..];
                return book
                    .custom_values
                    .get(key)
                    .is_some_and(|v| match_str(v));
            }
            _ => {}
        }
    }

    // Default: search across all common metadata fields
    let q = raw.to_ascii_lowercase();
    book.title.to_ascii_lowercase().contains(&q)
        || book
            .authors
            .iter()
            .any(|a| a.to_ascii_lowercase().contains(&q))
        || book
            .tags
            .iter()
            .any(|t| t.to_ascii_lowercase().contains(&q))
        || book
            .series
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains(&q))
        || book.publisher.to_ascii_lowercase().contains(&q)
        || book
            .formats
            .iter()
            .any(|f| f.format.to_ascii_lowercase().contains(&q))
        || book
            .identifiers
            .values()
            .any(|v| v.to_ascii_lowercase().contains(&q))
        || book.comments.to_ascii_lowercase().contains(&q)
        || book
            .custom_values
            .values()
            .any(|v| v.to_ascii_lowercase().contains(&q))
}

fn eval_numeric_cmp(actual: f64, expr: &str) -> bool {
    let e = expr.trim();
    if e.eq_ignore_ascii_case("false") {
        return actual == 0.0;
    }
    if e.eq_ignore_ascii_case("true") {
        return actual > 0.0;
    }
    if let Some(rest) = e.strip_prefix(">=") {
        return rest.trim().parse::<f64>().is_ok_and(|n| actual >= n);
    }
    if let Some(rest) = e.strip_prefix("<=") {
        return rest.trim().parse::<f64>().is_ok_and(|n| actual <= n);
    }
    if let Some(rest) = e.strip_prefix('>') {
        return rest.trim().parse::<f64>().is_ok_and(|n| actual > n);
    }
    if let Some(rest) = e.strip_prefix('<') {
        return rest.trim().parse::<f64>().is_ok_and(|n| actual < n);
    }
    let clean = e.strip_prefix('=').unwrap_or(e);
    clean
        .trim()
        .parse::<f64>()
        .is_ok_and(|n| (actual - n).abs() < 0.01)
}

/// Evaluate Tag Browser tri-state filters (`(category, value) -> Include/Exclude`).
pub fn matches_tag_filters(
    book: &Book,
    filters: &BTreeMap<(String, String), TriFilter>,
    match_all: bool,
) -> bool {
    if filters.is_empty() {
        return true;
    }
    let mut includes = Vec::new();
    for ((cat, val), mode) in filters {
        let has = book_has_category_item(book, cat, val);
        match mode {
            TriFilter::Exclude => {
                if has {
                    return false;
                }
            }
            TriFilter::Include => {
                includes.push(has);
            }
        }
    }
    if includes.is_empty() {
        true
    } else if match_all {
        includes.into_iter().all(|v| v)
    } else {
        includes.into_iter().any(|v| v)
    }
}

pub fn book_has_category_item(book: &Book, cat: &str, val: &str) -> bool {
    match cat {
        "authors" => book.authors.iter().any(|a| a == val),
        "tags" => book.tags.iter().any(|t| t == val),
        "series" => book.series.as_deref() == Some(val),
        "publishers" => book.publisher == val,
        "formats" => book.formats.iter().any(|f| f.format.eq_ignore_ascii_case(val)),
        "languages" => book.languages.iter().any(|l| l == val),
        "ratings" => format!("{} Stars", book.stars()) == val,
        "identifiers" => book.identifiers.contains_key(val),
        "marked" => book.marked,
        c if c.starts_with('#') => book
            .custom_values
            .get(&c[1..])
            .is_some_and(|v| v == val),
        _ => false,
    }
}

/// Full-text search across every book's chapter content and synopsis.
pub fn run_full_text_search(books: &[Book], query: &str) -> Vec<FtsHit> {
    let q = query.trim().to_ascii_lowercase();
    if q.len() < 2 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for book in books {
        for (idx, ch) in book.chapters.iter().enumerate() {
            let lower = ch.content.to_ascii_lowercase();
            if let Some(byte_pos) = lower.find(&q) {
                let snippet = extract_snippet(&ch.content, byte_pos, q.len());
                hits.push(FtsHit {
                    book_id: book.id,
                    book_title: book.title.clone(),
                    authors: book.authors_display(),
                    chapter_idx: idx,
                    chapter_title: ch.title.clone(),
                    snippet,
                });
                if hits.len() >= 120 {
                    return hits;
                }
            }
        }
    }
    hits
}

fn extract_snippet(text: &str, byte_pos: usize, match_len: usize) -> String {
    let start_approx = byte_pos.saturating_sub(70);
    let end_approx = (byte_pos + match_len + 90).min(text.len());
    let mut start = start_approx;
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = end_approx;
    while end < text.len() && !text.is_char_boundary(end) {
        end += 1;
    }
    let slice = text[start..end].replace('\n', " ");
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        slice.trim(),
        if end < text.len() { "…" } else { "" }
    )
}
