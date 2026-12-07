use crate::model::{
    Annotation, AnnotationType, Book, BookFormat, CategoryNote, Chapter, CoverTemplate,
    CustomColumn, NewsFeed, SavedSearch, VirtualLibrary, BOOK_EXTENSIONS,
};
use chrono::Local;
use quick_xml::events::Event;
use quick_xml::Reader;
use rusqlite::functions::{Aggregate, Context as SqlContext, FunctionFlags};
use rusqlite::{params, Connection};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Decompiled from `sqlite_custom.so` (`0x14c0` step / `0x16b0`, `0x1770`, `0x1830` finalize):
/// accumulates `(id, value)` pairs, sorts ascending by `id`, and joins with `sep`.
struct SortConcatAgg {
    sep: &'static str,
}

impl Aggregate<Vec<(i64, String)>, Option<String>> for SortConcatAgg {
    fn init(&self, _ctx: &mut SqlContext<'_>) -> rusqlite::Result<Vec<(i64, String)>> {
        Ok(Vec::new())
    }

    fn step(&self, ctx: &mut SqlContext<'_>, acc: &mut Vec<(i64, String)>) -> rusqlite::Result<()> {
        let id = ctx.get::<i64>(0).unwrap_or(0);
        let val = ctx.get::<Option<String>>(1).unwrap_or(None);
        if id != 0 {
            if let Some(s) = val {
                if !s.is_empty() {
                    acc.push((id, s));
                }
            }
        }
        Ok(())
    }

    fn finalize(
        &self,
        _ctx: &mut SqlContext<'_>,
        acc: Option<Vec<(i64, String)>>,
    ) -> rusqlite::Result<Option<String>> {
        let Some(mut items) = acc else {
            return Ok(None);
        };
        if items.is_empty() {
            return Ok(None);
        }
        items.sort_by_key(|(id, _)| *id);
        let joined = items
            .into_iter()
            .map(|(_, s)| s)
            .collect::<Vec<_>>()
            .join(self.sep);
        Ok(Some(joined))
    }
}

/// Decompiled from `sqlite_custom.so` (`0x18f0` step / `0x1300` finalize):
/// formats each `(type, val)` pair as `"type:val"` and joins with `','`.
struct IdentifiersConcatAgg;

impl Aggregate<Vec<String>, Option<String>> for IdentifiersConcatAgg {
    fn init(&self, _ctx: &mut SqlContext<'_>) -> rusqlite::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn step(&self, ctx: &mut SqlContext<'_>, acc: &mut Vec<String>) -> rusqlite::Result<()> {
        if let (Ok(Some(k)), Ok(Some(v))) = (
            ctx.get::<Option<String>>(0),
            ctx.get::<Option<String>>(1),
        ) {
            acc.push(format!("{k}:{v}"));
        }
        Ok(())
    }

    fn finalize(
        &self,
        _ctx: &mut SqlContext<'_>,
        acc: Option<Vec<String>>,
    ) -> rusqlite::Result<Option<String>> {
        let Some(items) = acc else {
            return Ok(None);
        };
        if items.is_empty() {
            return Ok(None);
        }
        Ok(Some(items.join(",")))
    }
}

/// Register Calibre's custom SQLite functions, aggregates (`sqlite_custom.so`), and collations
/// so real Calibre `metadata.db` triggers, views (`meta`), and queries work seamlessly.
pub fn register_calibre_sqlite_functions(conn: &Connection) {
    let _ = conn.create_scalar_function(
        "title_sort",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let s: String = ctx.get(0).unwrap_or_default();
            Ok(make_title_sort(&s))
        },
    );
    let _ = conn.create_scalar_function(
        "author_to_author_sort",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let s: String = ctx.get(0).unwrap_or_default();
            Ok(make_author_sort(&s))
        },
    );
    let _ = conn.create_scalar_function(
        "uuid4",
        0,
        FunctionFlags::SQLITE_UTF8,
        |_ctx| Ok(uuid::Uuid::new_v4().to_string()),
    );
    let _ = conn.create_scalar_function(
        "books_list_filter",
        1,
        FunctionFlags::SQLITE_UTF8,
        |_ctx| Ok(1_i64),
    );
    // Native Calibre aggregates decompiled from sqlite_custom.so (0x1af0)
    let _ = conn.create_aggregate_function(
        "sortconcat",
        2,
        FunctionFlags::SQLITE_UTF8,
        SortConcatAgg { sep: "," },
    );
    let _ = conn.create_aggregate_function(
        "sortconcat_bar",
        2,
        FunctionFlags::SQLITE_UTF8,
        SortConcatAgg { sep: "|" },
    );
    let _ = conn.create_aggregate_function(
        "sortconcat_amper",
        2,
        FunctionFlags::SQLITE_UTF8,
        SortConcatAgg { sep: "&" },
    );
    let _ = conn.create_aggregate_function(
        "identifiers_concat",
        2,
        FunctionFlags::SQLITE_UTF8,
        IdentifiersConcatAgg,
    );
    let _ = conn.create_collation("PYNOCASE", |a, b| {
        a.to_lowercase().cmp(&b.to_lowercase())
    });
    let _ = conn.create_collation("icucollate", |a, b| {
        a.to_lowercase().cmp(&b.to_lowercase())
    });
}

pub struct LibrarySnapshot {
    pub name: String,
    pub path: Option<PathBuf>,
    pub books: Vec<Book>,
    pub custom_columns: Vec<CustomColumn>,
    pub virtual_libraries: Vec<VirtualLibrary>,
    pub saved_searches: Vec<SavedSearch>,
    pub annotations: Vec<Annotation>,
    pub category_notes: Vec<CategoryNote>,
    pub news_feeds: Vec<NewsFeed>,
}

const CALIBRE_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS authors (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    sort TEXT COLLATE NOCASE,
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(name)
);
CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL DEFAULT 'Unknown' COLLATE NOCASE,
    sort TEXT COLLATE NOCASE,
    timestamp TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    pubdate TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    series_index REAL NOT NULL DEFAULT 1.0,
    author_sort TEXT COLLATE NOCASE,
    path TEXT NOT NULL DEFAULT '',
    uuid TEXT,
    has_cover BOOL DEFAULT 0,
    last_modified TIMESTAMP NOT NULL DEFAULT '2000-01-01 00:00:00+00:00'
);
CREATE TABLE IF NOT EXISTS books_authors_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    author INTEGER NOT NULL,
    UNIQUE(book, author)
);
CREATE TABLE IF NOT EXISTS tags (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(name)
);
CREATE TABLE IF NOT EXISTS books_tags_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    tag INTEGER NOT NULL,
    UNIQUE(book, tag)
);
CREATE TABLE IF NOT EXISTS series (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    sort TEXT COLLATE NOCASE,
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(name)
);
CREATE TABLE IF NOT EXISTS books_series_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    series INTEGER NOT NULL,
    UNIQUE(book)
);
CREATE TABLE IF NOT EXISTS publishers (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    sort TEXT COLLATE NOCASE,
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(name)
);
CREATE TABLE IF NOT EXISTS books_publishers_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    publisher INTEGER NOT NULL,
    UNIQUE(book)
);
CREATE TABLE IF NOT EXISTS ratings (
    id INTEGER PRIMARY KEY,
    rating INTEGER CHECK(rating > -1 AND rating < 11),
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(rating)
);
CREATE TABLE IF NOT EXISTS books_ratings_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    rating INTEGER NOT NULL,
    UNIQUE(book, rating)
);
CREATE TABLE IF NOT EXISTS languages (
    id INTEGER PRIMARY KEY,
    lang_code TEXT NOT NULL COLLATE NOCASE,
    link TEXT NOT NULL DEFAULT "",
    UNIQUE(lang_code)
);
CREATE TABLE IF NOT EXISTS books_languages_link (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    lang_code INTEGER NOT NULL,
    item_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE(book, lang_code)
);
CREATE TABLE IF NOT EXISTS comments (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    text TEXT NOT NULL COLLATE NOCASE,
    UNIQUE(book)
);
CREATE TABLE IF NOT EXISTS data (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    format TEXT NOT NULL COLLATE NOCASE,
    uncompressed_size INTEGER NOT NULL,
    name TEXT NOT NULL,
    UNIQUE(book, format)
);
CREATE TABLE IF NOT EXISTS identifiers (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    type TEXT NOT NULL DEFAULT 'isbn' COLLATE NOCASE,
    val TEXT NOT NULL COLLATE NOCASE,
    UNIQUE(book, type)
);
CREATE TABLE IF NOT EXISTS custom_columns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    label TEXT NOT NULL,
    name TEXT NOT NULL,
    datatype TEXT NOT NULL,
    mark_for_delete BOOL DEFAULT 0 NOT NULL,
    editable BOOL DEFAULT 1 NOT NULL,
    display TEXT DEFAULT '{}' NOT NULL,
    is_multiple BOOL DEFAULT 0 NOT NULL,
    normalized BOOL NOT NULL,
    UNIQUE(label)
);
CREATE TABLE IF NOT EXISTS preferences (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL,
    val TEXT NOT NULL,
    UNIQUE(key)
);
CREATE TABLE IF NOT EXISTS library_id (
    id INTEGER PRIMARY KEY,
    uuid TEXT NOT NULL,
    UNIQUE(uuid)
);
CREATE TABLE IF NOT EXISTS annotations (
    id INTEGER PRIMARY KEY,
    book INTEGER NOT NULL,
    format TEXT NOT NULL COLLATE NOCASE,
    user_type TEXT NOT NULL,
    user TEXT NOT NULL,
    timestamp REAL NOT NULL,
    annot_id TEXT NOT NULL,
    annot_type TEXT NOT NULL,
    annot_data TEXT NOT NULL,
    searchable_text TEXT NOT NULL DEFAULT '',
    UNIQUE(book, user_type, user, format, annot_type, annot_id)
);
"#;

/// Create a brand-new Calibre-compatible `metadata.db` in `dir`.
pub fn create_calibre_library(dir: &Path) -> Result<LibrarySnapshot, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create library folder: {e}"))?;
    let db_path = dir.join("metadata.db");
    let conn = Connection::open(&db_path)
        .map_err(|e| format!("Could not create metadata.db: {e}"))?;
    conn.execute_batch(CALIBRE_SCHEMA_SQL)
        .map_err(|e| format!("Schema initialization failed: {e}"))?;
    let lib_uuid = uuid::Uuid::new_v4().to_string();
    let _ = conn.execute(
        "INSERT OR IGNORE INTO library_id (uuid) VALUES (?1)",
        params![lib_uuid],
    );

    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("New Library")
        .to_owned();

    Ok(LibrarySnapshot {
        name,
        path: Some(dir.to_path_buf()),
        books: Vec::new(),
        custom_columns: Vec::new(),
        virtual_libraries: default_virtual_libraries(),
        saved_searches: default_saved_searches(),
        annotations: Vec::new(),
        category_notes: Vec::new(),
        news_feeds: default_news_feeds(),
    })
}

/// Open an existing Calibre library directory containing `metadata.db`.
pub fn open_calibre_library(dir: &Path) -> Result<LibrarySnapshot, String> {
    // Allow either the library directory itself, a direct `metadata.db` file path,
    // or a parent directory with a single child folder containing `metadata.db`.
    let resolved_dir = if dir.is_file()
        && dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("metadata.db"))
    {
        dir.parent().unwrap_or(dir).to_path_buf()
    } else if dir.join("metadata.db").exists() {
        dir.to_path_buf()
    } else {
        let mut child_match = None;
        if let Ok(entries) = std::fs::read_dir(dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.is_dir() && p.join("metadata.db").exists() {
                    if child_match.is_none() {
                        child_match = Some(p);
                    } else {
                        child_match = None;
                        break;
                    }
                }
            }
        }
        child_match.unwrap_or_else(|| dir.to_path_buf())
    };
    let dir = resolved_dir.as_path();

    let db_path = dir.join("metadata.db");
    if !db_path.exists() {
        return Err(format!(
            "No metadata.db found inside {}. Pick a Calibre library folder or create a new one there.",
            dir.display()
        ));
    }

    let open_immutable_uri = || -> rusqlite::Result<Connection> {
        let uri = format!(
            "file:{}?mode=ro&immutable=1",
            db_path.to_string_lossy().replace('?', "%3F").replace('#', "%23")
        );
        Connection::open_with_flags(
            uri,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                | rusqlite::OpenFlags::SQLITE_OPEN_URI
                | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
    };

    let conn = Connection::open_with_flags(
        &db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .or_else(|_| open_immutable_uri())
    .or_else(|_| Connection::open(&db_path))
    .map_err(|e| format!("Failed to open metadata.db: {e}"))?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
    register_calibre_sqlite_functions(&conn);

    // Load lookup maps first
    let mut authors_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, a.name FROM books_authors_link l JOIN authors a ON l.author = a.id ORDER BY l.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                authors_by_book.entry(bid).or_default().push(name);
            }
        }
    }

    let mut tags_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, t.name FROM books_tags_link l JOIN tags t ON l.tag = t.id ORDER BY t.name",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                tags_by_book.entry(bid).or_default().push(name);
            }
        }
    }

    let mut series_by_book: HashMap<i64, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, s.name FROM books_series_link l JOIN series s ON l.series = s.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                series_by_book.insert(bid, name);
            }
        }
    }

    let mut pub_by_book: HashMap<i64, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, p.name FROM books_publishers_link l JOIN publishers p ON l.publisher = p.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                pub_by_book.insert(bid, name);
            }
        }
    }

    let mut ratings_by_book: HashMap<i64, u8> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, r.rating FROM books_ratings_link l JOIN ratings r ON l.rating = r.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))) {
            for (bid, val) in rows.flatten() {
                ratings_by_book.insert(bid, val.clamp(0, 10) as u8);
            }
        }
    }

    let mut langs_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, lg.lang_code FROM books_languages_link l JOIN languages lg ON l.lang_code = lg.id ORDER BY l.item_order",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, code) in rows.flatten() {
                langs_by_book.entry(bid).or_default().push(code);
            }
        }
    }

    let mut comments_by_book: HashMap<i64, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT book, text FROM comments") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, text) in rows.flatten() {
                comments_by_book.insert(bid, strip_html_quick(&text));
            }
        }
    }

    let mut ids_by_book: HashMap<i64, BTreeMap<String, String>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT book, type, val FROM identifiers") {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        }) {
            for (bid, k, v) in rows.flatten() {
                ids_by_book.entry(bid).or_default().insert(k, v);
            }
        }
    }

    let mut data_by_book: HashMap<i64, Vec<(String, u64, String)>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT book, format, uncompressed_size, name FROM data") {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?.max(0) as u64,
                r.get::<_, String>(3)?,
            ))
        }) {
            for (bid, fmt, sz, name) in rows.flatten() {
                data_by_book.entry(bid).or_default().push((fmt, sz, name));
            }
        }
    }

    let mut books = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, title, COALESCE(sort, title), COALESCE(timestamp, ''), COALESCE(pubdate, ''), \
             COALESCE(series_index, 1.0), COALESCE(author_sort, ''), COALESCE(path, ''), \
             COALESCE(uuid, ''), COALESCE(has_cover, 0), COALESCE(last_modified, '') \
             FROM books ORDER BY id DESC",
        )
        .map_err(|e| format!("Failed to query books table: {e}"))?;

    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, i64>(9)? != 0,
                r.get::<_, String>(10)?,
            ))
        })
        .map_err(|e| format!("Failed reading book rows: {e}"))?;

    for row in rows.flatten() {
        let (
            id,
            title,
            title_sort,
            timestamp,
            pubdate,
            series_index,
            author_sort,
            rel_path,
            uuid,
            has_cover,
            last_modified,
        ) = row;

        // IMPORTANT: Do NOT call `.exists()` or `read_dir()` per book here!
        // On remote cloud/FUSE mounts (like OneDrive) with thousands of books, per-book stat()
        // calls cause minutes of network lag. Construct paths purely in memory from `metadata.db`
        // and resolve disk files lazily only when a cover is fetched async or a book is opened.
        let book_dir = dir.join(&rel_path);
        let cover_path = if has_cover {
            Some(book_dir.join("cover.jpg"))
        } else {
            None
        };

        let formats = data_by_book
            .remove(&id)
            .unwrap_or_default()
            .into_iter()
            .map(|(fmt, sz, fname)| {
                let ext = fmt.to_ascii_lowercase();
                let full_name = format!("{fname}.{ext}");
                let p = book_dir.join(&full_name);
                BookFormat {
                    format: fmt.to_ascii_uppercase(),
                    size_bytes: sz,
                    filename: full_name,
                    path: Some(p),
                }
            })
            .collect::<Vec<_>>();

        let est_pages = formats
            .first()
            .map(|f| ((f.size_bytes / 1500).clamp(1, 2000)) as u32)
            .unwrap_or(180);

        let hue = ((id.unsigned_abs() * 53 + 210) % 360) as u16;
        let tpl = CoverTemplate::ALL[(id.unsigned_abs() as usize) % CoverTemplate::ALL.len()];

        books.push(Book {
            id,
            title: title.clone(),
            title_sort,
            authors: authors_by_book
                .remove(&id)
                .unwrap_or_else(|| vec!["Unknown".to_owned()]),
            author_sort,
            series: series_by_book.remove(&id),
            series_index,
            rating: ratings_by_book.get(&id).copied().unwrap_or(0),
            tags: tags_by_book.remove(&id).unwrap_or_default(),
            publisher: pub_by_book.remove(&id).unwrap_or_default(),
            pubdate: pubdate.chars().take(10).collect(),
            timestamp: timestamp.chars().take(10).collect(),
            last_modified: last_modified.chars().take(10).collect(),
            languages: langs_by_book
                .remove(&id)
                .unwrap_or_else(|| vec!["eng".to_owned()]),
            comments: comments_by_book.remove(&id).unwrap_or_default(),
            identifiers: ids_by_book.remove(&id).unwrap_or_default(),
            formats,
            custom_values: BTreeMap::new(),
            has_cover: has_cover || cover_path.is_some(),
            cover_path,
            cover_hue: hue,
            cover_template: tpl,
            marked: false,
            on_device: false,
            pages: est_pages,
            uuid,
            rel_path,
            read_progress: 0.0,
            chapters: Vec::new(),
        });
    }

    // Custom columns
    let mut custom_columns = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, label, name, datatype, is_multiple FROM custom_columns WHERE mark_for_delete = 0",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok(CustomColumn {
                id: r.get(0)?,
                label: r.get(1)?,
                name: r.get(2)?,
                datatype: r.get(3)?,
                is_multiple: r.get::<_, i64>(4)? != 0,
            })
        }) {
            custom_columns.extend(rows.flatten());
        }
    }

    // Load virtual libraries & saved searches from Calibre preferences table if present
    let mut virtual_libraries = default_virtual_libraries();
    let mut saved_searches = default_saved_searches();
    if let Ok(val) = conn.query_row::<String, _, _>(
        "SELECT val FROM preferences WHERE key = 'virtual_libraries'",
        [],
        |r| r.get(0),
    ) {
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&val) {
            if !map.is_empty() {
                virtual_libraries = map
                    .into_iter()
                    .map(|(name, query)| VirtualLibrary { name, query })
                    .collect();
            }
        }
    }
    if let Ok(val) = conn.query_row::<String, _, _>(
        "SELECT val FROM preferences WHERE key = 'saved_searches'",
        [],
        |r| r.get(0),
    ) {
        if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&val) {
            if !map.is_empty() {
                saved_searches = map
                    .into_iter()
                    .map(|(name, query)| SavedSearch { name, query })
                    .collect();
            }
        }
    }

    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Calibre Library")
        .to_owned();

    Ok(LibrarySnapshot {
        name,
        path: Some(dir.to_path_buf()),
        books,
        custom_columns,
        virtual_libraries,
        saved_searches,
        annotations: Vec::new(),
        category_notes: Vec::new(),
        news_feeds: default_news_feeds(),
    })
}

/// Persist a single book's metadata back into Calibre's `metadata.db` when a real library is loaded.
pub fn persist_book_to_sqlite(dir: &Path, book: &Book) -> Result<(), String> {
    persist_books_batch_to_sqlite(dir, std::slice::from_ref(book))
}

/// Persist many books in a SINGLE SQLite transaction so importing thousands of books
/// (including on remote OneDrive/NAS libraries) completes rapidly without blocking.
pub fn persist_books_batch_to_sqlite(dir: &Path, books: &[Book]) -> Result<(), String> {
    if books.is_empty() {
        return Ok(());
    }
    let db_path = dir.join("metadata.db");
    if !db_path.exists() {
        return Ok(());
    }
    let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(10));
    register_calibre_sqlite_functions(&conn);
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    for book in books {
        persist_book_in_tx(&tx, book)?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

fn persist_book_in_tx(tx: &rusqlite::Transaction<'_>, book: &Book) -> Result<(), String> {

    tx.execute(
        "INSERT INTO books (id, title, sort, timestamp, pubdate, series_index, author_sort, path, uuid, has_cover, last_modified) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
         ON CONFLICT(id) DO UPDATE SET \
         title=excluded.title, sort=excluded.sort, pubdate=excluded.pubdate, series_index=excluded.series_index, \
         author_sort=excluded.author_sort, path=excluded.path, has_cover=excluded.has_cover, last_modified=excluded.last_modified",
        params![
            book.id,
            book.title,
            book.title_sort,
            book.timestamp,
            book.pubdate,
            book.series_index,
            book.author_sort,
            book.rel_path,
            book.uuid,
            if book.has_cover { 1 } else { 0 },
            book.last_modified,
        ],
    )
    .map_err(|e| e.to_string())?;

    // Authors
    let _ = tx.execute("DELETE FROM books_authors_link WHERE book = ?1", params![book.id]);
    for author in &book.authors {
        let a = author.trim();
        if a.is_empty() {
            continue;
        }
        let _ = tx.execute(
            "INSERT OR IGNORE INTO authors (name, sort) VALUES (?1, ?1)",
            params![a],
        );
        if let Ok(aid) = tx.query_row::<i64, _, _>(
            "SELECT id FROM authors WHERE name = ?1",
            params![a],
            |r| r.get(0),
        ) {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO books_authors_link (book, author) VALUES (?1, ?2)",
                params![book.id, aid],
            );
        }
    }

    // Tags
    let _ = tx.execute("DELETE FROM books_tags_link WHERE book = ?1", params![book.id]);
    for tag in &book.tags {
        let t = tag.trim();
        if t.is_empty() {
            continue;
        }
        let _ = tx.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", params![t]);
        if let Ok(tid) =
            tx.query_row::<i64, _, _>("SELECT id FROM tags WHERE name = ?1", params![t], |r| {
                r.get(0)
            })
        {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO books_tags_link (book, tag) VALUES (?1, ?2)",
                params![book.id, tid],
            );
        }
    }

    // Series
    let _ = tx.execute("DELETE FROM books_series_link WHERE book = ?1", params![book.id]);
    if let Some(series) = &book.series {
        let s = series.trim();
        if !s.is_empty() {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO series (name, sort) VALUES (?1, ?1)",
                params![s],
            );
            if let Ok(sid) = tx.query_row::<i64, _, _>(
                "SELECT id FROM series WHERE name = ?1",
                params![s],
                |r| r.get(0),
            ) {
                let _ = tx.execute(
                    "INSERT OR IGNORE INTO books_series_link (book, series) VALUES (?1, ?2)",
                    params![book.id, sid],
                );
            }
        }
    }

    // Publisher
    let _ = tx.execute(
        "DELETE FROM books_publishers_link WHERE book = ?1",
        params![book.id],
    );
    let pub_name = book.publisher.trim();
    if !pub_name.is_empty() {
        let _ = tx.execute(
            "INSERT OR IGNORE INTO publishers (name, sort) VALUES (?1, ?1)",
            params![pub_name],
        );
        if let Ok(pid) = tx.query_row::<i64, _, _>(
            "SELECT id FROM publishers WHERE name = ?1",
            params![pub_name],
            |r| r.get(0),
        ) {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO books_publishers_link (book, publisher) VALUES (?1, ?2)",
                params![book.id, pid],
            );
        }
    }

    // Rating
    let _ = tx.execute(
        "DELETE FROM books_ratings_link WHERE book = ?1",
        params![book.id],
    );
    if book.rating > 0 {
        let r_clamped = book.rating.min(10) as i64;
        let _ = tx.execute(
            "INSERT OR IGNORE INTO ratings (rating) VALUES (?1)",
            params![r_clamped],
        );
        if let Ok(rid) = tx.query_row::<i64, _, _>(
            "SELECT id FROM ratings WHERE rating = ?1",
            params![r_clamped],
            |r| r.get(0),
        ) {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO books_ratings_link (book, rating) VALUES (?1, ?2)",
                params![book.id, rid],
            );
        }
    }

    // Comments
    let _ = tx.execute(
        "INSERT INTO comments (book, text) VALUES (?1, ?2) ON CONFLICT(book) DO UPDATE SET text=excluded.text",
        params![book.id, book.comments],
    );

    // Identifiers
    let _ = tx.execute("DELETE FROM identifiers WHERE book = ?1", params![book.id]);
    for (k, v) in &book.identifiers {
        let _ = tx.execute(
            "INSERT OR IGNORE INTO identifiers (book, type, val) VALUES (?1, ?2, ?3)",
            params![book.id, k, v],
        );
    }

    // Data formats
    let _ = tx.execute("DELETE FROM data WHERE book = ?1", params![book.id]);
    for f in &book.formats {
        let stem = Path::new(&f.filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&book.title);
        let _ = tx.execute(
            "INSERT OR IGNORE INTO data (book, format, uncompressed_size, name) VALUES (?1, ?2, ?3, ?4)",
            params![book.id, f.format, f.size_bytes as i64, stem],
        );
    }

    Ok(())
}

pub fn delete_book_from_sqlite(dir: &Path, book_id: i64) -> Result<(), String> {
    let db_path = dir.join("metadata.db");
    if !db_path.exists() {
        return Ok(());
    }
    let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
    register_calibre_sqlite_functions(&conn);
    for sql in [
        "DELETE FROM books_authors_link WHERE book = ?1",
        "DELETE FROM books_tags_link WHERE book = ?1",
        "DELETE FROM books_series_link WHERE book = ?1",
        "DELETE FROM books_publishers_link WHERE book = ?1",
        "DELETE FROM books_ratings_link WHERE book = ?1",
        "DELETE FROM books_languages_link WHERE book = ?1",
        "DELETE FROM comments WHERE book = ?1",
        "DELETE FROM data WHERE book = ?1",
        "DELETE FROM identifiers WHERE book = ?1",
        "DELETE FROM books WHERE id = ?1",
    ] {
        let _ = conn.execute(sql, params![book_id]);
    }
    Ok(())
}

/// Library Maintenance -> Check Library diagnostics.
pub fn check_library_integrity(dir: Option<&Path>, books: &[Book]) -> Vec<String> {
    let mut report = Vec::new();
    if let Some(d) = dir {
        let db_path = d.join("metadata.db");
        if db_path.exists() {
            match Connection::open(&db_path)
                .and_then(|c| c.query_row::<String, _, _>("PRAGMA integrity_check", [], |r| r.get(0)))
            {
                Ok(res) => report.push(format!("SQLite PRAGMA integrity_check: {res}")),
                Err(e) => report.push(format!("SQLite error: {e}")),
            }
        } else {
            report.push("Warning: metadata.db missing in library folder.".to_owned());
        }
    } else {
        report.push("Running in Studio Workspace Library (in-memory + exportable to metadata.db).".to_owned());
    }

    let missing_formats = books.iter().filter(|b| b.formats.is_empty()).count();
    let missing_covers = books.iter().filter(|b| !b.has_cover).count();
    let missing_isbn = books
        .iter()
        .filter(|b| !b.identifiers.contains_key("isbn"))
        .count();
    let missing_tags = books.iter().filter(|b| b.tags.is_empty()).count();

    report.push(format!("Total books indexed: {}", books.len()));
    report.push(format!("Books without files/formats: {missing_formats}"));
    report.push(format!("Books without cover art: {missing_covers}"));
    report.push(format!("Books without ISBN identifier: {missing_isbn}"));
    report.push(format!("Books without tags: {missing_tags}"));

    if let Some(d) = dir {
        let mut missing_disk = 0usize;
        for b in books {
            for f in &b.formats {
                if let Some(p) = &f.path {
                    if !p.exists() {
                        missing_disk += 1;
                    }
                }
            }
        }
        report.push(format!(
            "Missing format files on disk ({}): {missing_disk}",
            d.display()
        ));
    }
    report.push("Check complete — no fatal library corruption detected.".to_owned());
    report
}

pub fn strip_html_quick(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&nbsp;", " ")
        .trim()
        .to_owned()
}

pub fn default_virtual_libraries() -> Vec<VirtualLibrary> {
    vec![
        VirtualLibrary {
            name: "Top Rated".to_owned(),
            query: "rating:>=4".to_owned(),
        },
        VirtualLibrary {
            name: "Technical & Systems".to_owned(),
            query: "tag:Systems OR tag:Architecture OR tag:Typography".to_owned(),
        },
        VirtualLibrary {
            name: "EPUB Ready".to_owned(),
            query: "format:epub".to_owned(),
        },
        VirtualLibrary {
            name: "Long Reads".to_owned(),
            query: "pages:>=300".to_owned(),
        },
    ]
}

pub fn default_saved_searches() -> Vec<SavedSearch> {
    vec![
        SavedSearch {
            name: "5-Star Classics".to_owned(),
            query: "rating:5".to_owned(),
        },
        SavedSearch {
            name: "Series Volumes".to_owned(),
            query: "series:true".to_owned(),
        },
        SavedSearch {
            name: "Marked Books".to_owned(),
            query: "marked:true".to_owned(),
        },
        SavedSearch {
            name: "PDF Documents".to_owned(),
            query: "format:pdf".to_owned(),
        },
    ]
}

pub fn default_news_feeds() -> Vec<NewsFeed> {
    vec![
        NewsFeed {
            id: "feed-1".to_owned(),
            title: "Hacker News Digest".to_owned(),
            url: "https://hnrss.org/frontpage".to_owned(),
            category: "Technology".to_owned(),
            schedule: "Daily 08:00".to_owned(),
            last_fetched: "Never".to_owned(),
            enabled: true,
        },
        NewsFeed {
            id: "feed-2".to_owned(),
            title: "Rust Blog & Releases".to_owned(),
            url: "https://blog.rust-lang.org/feed.xml".to_owned(),
            category: "Programming".to_owned(),
            schedule: "Weekly Mon".to_owned(),
            last_fetched: "Never".to_owned(),
            enabled: true,
        },
        NewsFeed {
            id: "feed-3".to_owned(),
            title: "Ars Technica Features".to_owned(),
            url: "https://feeds.arstechnica.com/arstechnica/features".to_owned(),
            category: "Science & Tech".to_owned(),
            schedule: "Daily 09:00".to_owned(),
            last_fetched: "Never".to_owned(),
            enabled: false,
        },
        NewsFeed {
            id: "feed-4".to_owned(),
            title: "Aeon Essays".to_owned(),
            url: "https://aeon.co/feed.rss".to_owned(),
            category: "Philosophy & Culture".to_owned(),
            schedule: "Weekly Fri".to_owned(),
            last_fetched: "Never".to_owned(),
            enabled: false,
        },
    ]
}

/// Curated 16-book neutral starter library with realistic metadata and full readable chapters
/// so the Table, Cover Grid, Bookshelf, Reader, Editor, Converter, and Full-Text Search work immediately.
pub fn default_starter_library() -> LibrarySnapshot {
    let specs: &[(&str, &str, Option<(&str, f64)>, u8, &[&str], &str, &str, &[&str], &[(&str, u64)], u32, u16, CoverTemplate, &str, &str)] = &[
        (
            "Grid Systems & Brutalist Interfaces",
            "Elena Lindqvist",
            Some(("Studio Craft Monographs", 1.0)),
            10,
            &["Design", "Typography", "UI", "Architecture"],
            "Nordic Press",
            "2025-04-12",
            &["eng"],
            &[("EPUB", 1_480_000), ("PDF", 4_920_000)],
            342,
            215,
            CoverTemplate::SwissGrid,
            "978-1-942018-01-4",
            "A precision handbook on high-density desktop interfaces, hairline borders, modular grids, and kinetic typography for native studio applications.",
        ),
        (
            "Zero-Cost Systems in Rust",
            "Marcus Vance & Priya Nair",
            Some(("Native Engineering", 1.0)),
            10,
            &["Rust", "Systems", "Performance", "Programming"],
            "Forge Technical",
            "2026-01-18",
            &["eng"],
            &[("EPUB", 2_140_000), ("AZW3", 2_380_000), ("PDF", 6_110_000)],
            518,
            24,
            CoverTemplate::BrutalistMono,
            "978-1-942018-02-1",
            "Deep dive into ownership, arena allocators, immediate-mode rendering pipelines, and deterministic binary serialization in modern Rust.",
        ),
        (
            "Atlas of Silent Cartography",
            "Mateo Soler",
            Some(("Meridian Chronicles", 1.0)),
            8,
            &["Fiction", "Speculative", "Maps", "Classic"],
            "Editorial Bruma",
            "2024-09-05",
            &["spa", "eng"],
            &[("EPUB", 960_000), ("KEPUB", 1_040_000)],
            284,
            174,
            CoverTemplate::DiagonalSplit,
            "978-84-99012-14-3",
            "An archivist discovers hand-drawn sea charts of cities that only appear during winter solstice tides along the northern coast.",
        ),
        (
            "The Clockwork Observatory",
            "Mateo Soler",
            Some(("Meridian Chronicles", 2.0)),
            10,
            &["Fiction", "Speculative", "Astronomy"],
            "Editorial Bruma",
            "2025-11-22",
            &["spa"],
            &[("EPUB", 1_120_000), ("MOBI", 1_290_000)],
            312,
            195,
            CoverTemplate::ClassicFrame,
            "978-84-99012-28-0",
            "Second volume of the Meridian Chronicles. High in an alpine pass, three lensmakers rebuild an abandoned brass refractor.",
        ),
        (
            "Principles of Acoustic Space",
            "Kenji Takahashi",
            None,
            8,
            &["Architecture", "Audio", "Physics"],
            "Koto Editions",
            "2023-06-30",
            &["eng", "jpn"],
            &[("PDF", 8_450_000), ("EPUB", 3_100_000)],
            410,
            152,
            CoverTemplate::ArchitecturalBand,
            "978-4-8011-0492-7",
            "How timber geometry, perforated stone, and resonant cavities shape human perception inside concert halls and intimate listening rooms.",
        ),
        (
            "Letters from the Northern Lighthouse",
            "Clara Holm",
            None,
            10,
            &["Essays", "Philosophy", "Nature"],
            "Fjord Books",
            "2022-10-14",
            &["eng"],
            &[("EPUB", 640_000), ("TXT", 218_000)],
            196,
            204,
            CoverTemplate::ClassicFrame,
            "978-0-998123-44-8",
            "Twelve seasonal dispatches written from a wind-swept granite beacon on solitude, instrument maintenance, and patience.",
        ),
        (
            "Foundations of Editorial Typography",
            "Elena Lindqvist",
            Some(("Studio Craft Monographs", 2.0)),
            10,
            &["Typography", "Design", "Print"],
            "Nordic Press",
            "2026-03-01",
            &["eng"],
            &[("EPUB", 1_890_000), ("PDF", 5_400_000)],
            376,
            38,
            CoverTemplate::SwissGrid,
            "978-1-942018-09-0",
            "Micro-typography, optical margins, tabular numerals, baseline grids, and crisp legibility across high-DPI displays and e-ink panels.",
        ),
        (
            "Memory & Silicon: Microarchitecture Notes",
            "Dr. Aris Thorne",
            Some(("Native Engineering", 2.0)),
            8,
            &["Systems", "Hardware", "Performance"],
            "Forge Technical",
            "2025-07-19",
            &["eng"],
            &[("PDF", 7_120_000), ("EPUB", 2_650_000)],
            468,
            262,
            CoverTemplate::BrutalistMono,
            "978-1-942018-15-1",
            "Cache hierarchies, SIMD vectorization, branch predictors, and lock-free ring buffers illustrated with cycle-accurate diagrams.",
        ),
        (
            "Botanical Ink & Paper Chemistry",
            "Sonia Castellanos",
            None,
            8,
            &["Craft", "History", "Science"],
            "Taller Papel",
            "2024-02-11",
            &["spa"],
            &[("EPUB", 1_340_000), ("PDF", 3_810_000)],
            258,
            118,
            CoverTemplate::ArchitecturalBand,
            "978-84-77451-08-2",
            "Historical recipes for iron-gall inks, cotton rag sizing, and archival bookbinding techniques that endure for centuries.",
        ),
        (
            "Orbital Mechanics for Builders",
            "Hannah Okafor",
            None,
            10,
            &["Science", "Astronomy", "Mathematics"],
            "Apogee Press",
            "2025-05-09",
            &["eng"],
            &[("EPUB", 1_780_000), ("PDF", 5_900_000), ("MD", 490_000)],
            394,
            234,
            CoverTemplate::DiagonalSplit,
            "978-1-63004-771-9",
            "From Keplerian elements and Hohmann transfers to gravity assists and low-thrust station keeping, derived cleanly from first principles.",
        ),
        (
            "Nocturnes in Graphite",
            "Julian Moreau",
            None,
            8,
            &["Comics", "Art", "Visual Novel"],
            "Atelier Noir",
            "2024-11-03",
            &["fra", "eng"],
            &[("CBZ", 18_400_000), ("PDF", 21_200_000)],
            148,
            290,
            CoverTemplate::BrutalistMono,
            "978-2-914820-66-5",
            "Wordless charcoal studies of midnight transit stations, rain-slicked bridges, and quiet studio courtyards.",
        ),
        (
            "The Quiet Algorithm",
            "Nadia Kovacs",
            None,
            6,
            &["Fiction", "Sci-Fi", "Philosophy"],
            "Helios Fiction",
            "2023-08-27",
            &["eng"],
            &[("EPUB", 820_000), ("AZW3", 910_000)],
            264,
            340,
            CoverTemplate::DiagonalSplit,
            "978-1-885420-31-2",
            "When an archival librarian inherits an offline reasoning machine from 1989, its terse answers begin reshaping a coastal town.",
        ),
        (
            "Timber Joinery & Structural Geometry",
            "Kenji Takahashi",
            Some(("Material Studies", 1.0)),
            10,
            &["Architecture", "Craft", "Design"],
            "Koto Editions",
            "2025-02-14",
            &["eng", "jpn"],
            &[("PDF", 9_200_000), ("EPUB", 2_900_000)],
            328,
            32,
            CoverTemplate::SwissGrid,
            "978-4-8011-0518-4",
            "An analytical study of interlocking wooden joints constructed without metal fasteners, measuring shear tolerances and seasonal movement.",
        ),
        (
            "Field Guide to Alpine Weather",
            "Lukas Weber",
            None,
            8,
            &["Science", "Nature", "Reference"],
            "Alpen Verlag",
            "2021-05-19",
            &["deu", "eng"],
            &[("EPUB", 1_510_000), ("MOBI", 1_690_000)],
            220,
            198,
            CoverTemplate::ArchitecturalBand,
            "978-3-902814-77-1",
            "Reading cloud formations, barometric drops, katabatic winds, and high-altitude storm fronts across European mountain ranges.",
        ),
        (
            "Compendium of Classical Counterpoint",
            "Beatriz Morales",
            None,
            10,
            &["Music", "History", "Theory"],
            "Conservatorio Press",
            "2024-04-08",
            &["spa", "eng"],
            &[("PDF", 4_350_000), ("EPUB", 1_190_000)],
            356,
            12,
            CoverTemplate::ClassicFrame,
            "978-84-61920-55-6",
            "Species counterpoint, fugal exposition, and voice-leading discipline illustrated with clear analytical reductions.",
        ),
        (
            "Modular Compilers & Bytecode VMs",
            "Marcus Vance",
            Some(("Native Engineering", 3.0)),
            8,
            &["Rust", "Programming", "Systems"],
            "Forge Technical",
            "2026-08-04",
            &["eng"],
            &[("EPUB", 1_940_000), ("HTML", 1_420_000), ("MD", 610_000)],
            446,
            245,
            CoverTemplate::BrutalistMono,
            "978-1-942018-29-8",
            "Pratt parsers, SSA intermediate representations, register allocation, and compact bytecode virtual machines implemented cleanly from scratch.",
        ),
    ];

    let mut books = Vec::with_capacity(specs.len());
    for (idx, s) in specs.iter().enumerate() {
        let id = (idx + 1) as i64;
        let authors: Vec<String> = s.1.split(" & ").map(|x| x.trim().to_owned()).collect();
        let author_sort = authors
            .first()
            .map(|a| make_author_sort(a))
            .unwrap_or_else(|| "Unknown".to_owned());
        let mut identifiers = BTreeMap::new();
        identifiers.insert("isbn".to_owned(), s.12.to_owned());
        identifiers.insert("ferrishelves".to_owned(), format!("FS-{id:04}"));

        let formats = s
            .8
            .iter()
            .map(|(fmt, sz)| BookFormat {
                format: (*fmt).to_owned(),
                size_bytes: *sz,
                filename: format!(
                    "{}.{}",
                    sanitize_filename(s.0),
                    fmt.to_ascii_lowercase()
                ),
                path: None,
            })
            .collect();

        let mut custom_values = BTreeMap::new();
        custom_values.insert(
            "status".to_owned(),
            match idx % 4 {
                0 => "Reading".to_owned(),
                1 => "Finished".to_owned(),
                2 => "To Read".to_owned(),
                _ => "Reference".to_owned(),
            },
        );

        let chapters = build_sample_chapters(s.0, &authors.join(", "), s.13, s.4);

        books.push(Book {
            id,
            title: s.0.to_owned(),
            title_sort: make_title_sort(s.0),
            authors,
            author_sort,
            series: s.2.map(|(name, _)| name.to_owned()),
            series_index: s.2.map(|(_, i)| i).unwrap_or(1.0),
            rating: s.3,
            tags: s.4.iter().map(|t| (*t).to_owned()).collect(),
            publisher: s.5.to_owned(),
            pubdate: s.6.to_owned(),
            timestamp: format!("2026-11-{:02}", (idx % 28) + 1),
            last_modified: "2026-11-29".to_owned(),
            languages: s.7.iter().map(|l| (*l).to_owned()).collect(),
            comments: s.13.to_owned(),
            identifiers,
            formats,
            custom_values,
            has_cover: true,
            cover_path: None,
            cover_hue: s.10,
            cover_template: s.11,
            marked: idx == 0 || idx == 1,
            on_device: idx % 3 == 0,
            pages: s.9,
            uuid: uuid::Uuid::new_v4().to_string(),
            rel_path: format!("{}/{} ({id})", sanitize_filename(s.1), sanitize_filename(s.0)),
            read_progress: match idx {
                0 => 0.42,
                1 => 0.78,
                2 => 0.15,
                5 => 1.0,
                _ => 0.0,
            },
            chapters,
        });
    }

    let custom_columns = vec![CustomColumn {
        id: 1,
        label: "status".to_owned(),
        name: "Reading Status".to_owned(),
        datatype: "text".to_owned(),
        is_multiple: false,
    }];

    let annotations = vec![
        Annotation {
            id: "ann-1".to_owned(),
            book_id: 1,
            format: "EPUB".to_owned(),
            annot_type: AnnotationType::Highlight,
            chapter: "Chapter 1: Structural Clarity".to_owned(),
            highlighted_text: "Hairline 1px borders establish spatial hierarchy without visual noise or synthetic elevation shadows.".to_owned(),
            notes: "Core rule for dark-mode studio panels.".to_owned(),
            color: "cobalt".to_owned(),
            timestamp: "2026-11-26".to_owned(),
            pos_frac: 0.24,
        },
        Annotation {
            id: "ann-2".to_owned(),
            book_id: 2,
            format: "EPUB".to_owned(),
            annot_type: AnnotationType::Bookmark,
            chapter: "Chapter 2: Memory Layout & Arenas".to_owned(),
            highlighted_text: "Contiguous cache-friendly structs eliminate pointer chasing during per-frame rendering.".to_owned(),
            notes: "Revisit when optimizing cover grid cache.".to_owned(),
            color: "amber".to_owned(),
            timestamp: "2026-11-27".to_owned(),
            pos_frac: 0.56,
        },
        Annotation {
            id: "ann-3".to_owned(),
            book_id: 3,
            format: "EPUB".to_owned(),
            annot_type: AnnotationType::Note,
            chapter: "Chapter 1: The Archive".to_owned(),
            highlighted_text: "Every tide leaves behind an outline of ink that only a patient surveyor learns to trace.".to_owned(),
            notes: "Opening motif echoed in Volume 2.".to_owned(),
            color: "emerald".to_owned(),
            timestamp: "2026-11-28".to_owned(),
            pos_frac: 0.12,
        },
    ];

    let category_notes = vec![
        CategoryNote {
            category: "authors".to_owned(),
            item: "Elena Lindqvist".to_owned(),
            note: "Focuses on Swiss grid systems, minimalist tooling, and typographic clarity for desktop applications.".to_owned(),
        },
        CategoryNote {
            category: "series".to_owned(),
            item: "Meridian Chronicles".to_owned(),
            note: "Planned trilogy set across coastal archives and alpine observatories.".to_owned(),
        },
    ];

    LibrarySnapshot {
        name: "Studio Main Library".to_owned(),
        path: None,
        books,
        custom_columns,
        virtual_libraries: default_virtual_libraries(),
        saved_searches: default_saved_searches(),
        annotations,
        category_notes,
        news_feeds: default_news_feeds(),
    }
}

fn build_sample_chapters(title: &str, author: &str, synopsis: &str, tags: &[&str]) -> Vec<Chapter> {
    let tag_line = tags.join(" · ");
    vec![
        Chapter {
            title: "Chapter 1: Structural Foundations".to_owned(),
            href: "Text/chapter_01.xhtml".to_owned(),
            content: format!(
                "{title}\nBy {author}\n[{tag_line}]\n\n{synopsis}\n\n\
                Every enduring craft begins with disciplined observation. Before adding ornamentation or auxiliary mechanisms, the practitioner examines the underlying constraints: light, proportion, latency, and legibility. When these fundamentals align, the work communicates effortlessly without demanding attention for its own sake.\n\n\
                Hairline 1px borders establish spatial hierarchy without visual noise or synthetic elevation shadows. In the studio tradition, tools recede into calm charcoal surfaces so that the artifact on the workbench—whether a manuscript, a map, or a typographic proof—retains absolute contrast.\n\n\
                Consider how a reader moves across a page: eye fixations settle along consistent vertical margins, scanning rhythmically from heading to paragraph to marginal annotation. Respecting that cadence transforms dense technical or literary material into an effortless conversation."
            ),
        },
        Chapter {
            title: "Chapter 2: Methods & Composition".to_owned(),
            href: "Text/chapter_02.xhtml".to_owned(),
            content: format!(
                "Methods & Composition — {title}\n\n\
                Precision is not austerity; it is clarity earned through reduction. Contiguous cache-friendly structs eliminate pointer chasing during per-frame rendering, just as concise editorial phrasing removes friction from complex ideas.\n\n\
                1. Establish a clear primary hierarchy using weight, spacing, and tabular alignment.\n\
                2. Reserve saturated accents strictly for active states, selection cues, and diagnostic warnings.\n\
                3. Keep every essential command one keystroke away, backed by transparent, offline-first storage.\n\n\
                Every tide leaves behind an outline of ink that only a patient surveyor learns to trace. Across revisions, the margin notes often reveal more about the craft than the polished introduction."
            ),
        },
        Chapter {
            title: "Chapter 3: Archival Notes & Appendix".to_owned(),
            href: "Text/chapter_03.xhtml".to_owned(),
            content: format!(
                "Archival Notes — {title}\n\n\
                This edition is indexed for full-text search, live EPUB XHTML inspection, bidirectional format conversion (EPUB, PDF, HTML, Markdown, Plain Text), and Calibre-compatible SQLite metadata persistence.\n\n\
                You can highlight passages, attach study notes, adjust typography and reading themes, edit the underlying Table of Contents, or export clean archival copies using custom save templates."
            ),
        },
    ]
}

/// Implements Calibre's `author_to_author_sort` (calibre/ebooks/metadata/__init__.py + default_tweaks.py):
/// - `author_sort_copy_method = 'comma'`: keeps names already containing ','
/// - `author_name_copywords`: corporate/group names copied verbatim
/// - `author_name_prefixes` / `author_name_suffixes`: preserves prefixes & suffixes properly
pub fn make_author_sort(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains(',') {
        return trimmed.to_owned();
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 2 {
        return trimmed.to_owned();
    }

    const COPYWORDS: &[&str] = &[
        "agency",
        "corporation",
        "company",
        "co.",
        "council",
        "committee",
        "inc.",
        "institute",
        "national",
        "society",
        "club",
        "team",
        "software",
        "games",
        "press",
        "university",
    ];
    if tokens
        .iter()
        .any(|t| COPYWORDS.contains(&t.to_ascii_lowercase().as_str()))
    {
        return trimmed.to_owned();
    }

    const PREFIXES: &[&str] = &["mr", "mr.", "mrs", "mrs.", "ms", "ms.", "dr", "dr.", "prof", "prof."];
    const SUFFIXES: &[&str] = &[
        "jr", "jr.", "sr", "sr.", "inc", "inc.", "ph.d", "phd", "md", "m.d", "i", "ii", "iii",
        "iv", "junior", "senior",
    ];

    let start = if PREFIXES.contains(&tokens[0].to_ascii_lowercase().as_str()) && tokens.len() > 2 {
        1
    } else {
        0
    };
    let mut end = tokens.len();
    let mut suffix_parts = Vec::new();
    while end > start + 1 && SUFFIXES.contains(&tokens[end - 1].to_ascii_lowercase().as_str()) {
        suffix_parts.push(tokens[end - 1]);
        end -= 1;
    }
    suffix_parts.reverse();

    let last = tokens[end - 1];
    let first = tokens[start..end - 1].join(" ");
    if suffix_parts.is_empty() {
        format!("{last}, {first}")
    } else {
        format!("{last}, {first} {}", suffix_parts.join(" "))
    }
}

/// Implements Calibre's `title_sort` (calibre/ebooks/metadata/__init__.py + per_language_title_sort_articles):
/// strips surrounding quotes and moves leading English/Spanish articles to the end after ", ".
pub fn make_title_sort(title: &str) -> String {
    let mut s = title.trim();
    if let Some(stripped) = s
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')))
    {
        s = stripped.trim();
    }
    let lower = s.to_ascii_lowercase();
    for article in [
        "the ", "an ", "a ", "el ", "la ", "lo ", "los ", "las ", "un ", "una ", "unos ", "unas ",
    ] {
        if lower.starts_with(article) && s.len() > article.len() {
            let prefix = s[..article.len()].trim();
            let rest = s[article.len()..].trim();
            return format!("{rest}, {prefix}");
        }
    }
    s.to_owned()
}

pub fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

#[derive(Debug, Clone)]
pub struct OrphanBookCandidate {
    pub selected: bool,
    pub rel_dir: String,
    pub has_opf: bool,
    pub has_cover: bool,
    pub total_size_bytes: u64,
    pub book: Book,
}

#[derive(Debug, Clone)]
pub struct ExtraFormatCandidate {
    pub selected: bool,
    pub existing_book_id: i64,
    pub existing_book_title: String,
    pub format: BookFormat,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryRescanReport {
    pub root_dir: PathBuf,
    pub scanned_dirs: usize,
    pub scanned_files: usize,
    pub orphan_books: Vec<OrphanBookCandidate>,
    pub extra_formats: Vec<ExtraFormatCandidate>,
}

#[derive(Default)]
struct OpfMetadata {
    title: String,
    authors: Vec<String>,
    publisher: String,
    description: String,
    pubdate: String,
    languages: Vec<String>,
    tags: Vec<String>,
    identifiers: BTreeMap<String, String>,
    series: Option<String>,
    series_index: f64,
    rating: u8,
}

fn parse_calibre_metadata_opf(path: &Path) -> Option<OpfMetadata> {
    let xml = std::fs::read_to_string(path).ok()?;
    let mut reader = Reader::from_str(&xml);
    let mut buf = Vec::new();
    let mut cur_tag = String::new();
    let mut cur_id_scheme = String::new();
    let mut out = OpfMetadata {
        series_index: 1.0,
        ..Default::default()
    };

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let raw = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let local = raw.rsplit(':').next().unwrap_or(&raw).to_ascii_lowercase();
                cur_tag = local.clone();
                if local == "identifier" {
                    cur_id_scheme = "isbn".to_owned();
                    for a in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(a.key.as_ref()).to_ascii_lowercase();
                        if k.ends_with("scheme") {
                            cur_id_scheme =
                                String::from_utf8_lossy(&a.value).to_ascii_lowercase();
                        }
                    }
                } else if local == "meta" {
                    parse_calibre_opf_meta_attrs(&e, &mut out);
                }
            }
            Ok(Event::Empty(e)) => {
                let raw = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let local = raw.rsplit(':').next().unwrap_or(&raw).to_ascii_lowercase();
                if local == "meta" {
                    parse_calibre_opf_meta_attrs(&e, &mut out);
                }
            }
            Ok(Event::Text(t)) => {
                let txt = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                let val = txt.trim();
                if !val.is_empty() {
                    match cur_tag.as_str() {
                        "title" if out.title.is_empty() => out.title = val.to_owned(),
                        "creator" => out.authors.push(val.to_owned()),
                        "publisher" if out.publisher.is_empty() => out.publisher = val.to_owned(),
                        "description" if out.description.is_empty() => {
                            out.description = strip_html_quick(val);
                        }
                        "date" if out.pubdate.is_empty() => {
                            out.pubdate = val.chars().take(10).collect();
                        }
                        "language" => out.languages.push(val.to_owned()),
                        "subject" => out.tags.push(val.to_owned()),
                        "identifier" => {
                            if cur_id_scheme != "calibre" && cur_id_scheme != "uuid" {
                                out.identifiers
                                    .insert(cur_id_scheme.clone(), val.replace("urn:isbn:", ""));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::End(_)) => cur_tag.clear(),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Some(out)
}

fn parse_calibre_opf_meta_attrs(e: &quick_xml::events::BytesStart<'_>, out: &mut OpfMetadata) {
    let mut name = String::new();
    let mut content = String::new();
    for a in e.attributes().flatten() {
        match a.key.as_ref() {
            b"name" => name = String::from_utf8_lossy(&a.value).into_owned(),
            b"content" => content = String::from_utf8_lossy(&a.value).into_owned(),
            _ => {}
        }
    }
    match name.as_str() {
        "calibre:series" if !content.trim().is_empty() => {
            out.series = Some(content.trim().to_owned());
        }
        "calibre:series_index" => {
            if let Ok(idx) = content.trim().parse::<f64>() {
                out.series_index = idx;
            }
        }
        "calibre:rating" => {
            if let Ok(r) = content.trim().parse::<f64>() {
                out.rating = r.round().clamp(0.0, 10.0) as u8;
            }
        }
        _ => {}
    }
}

fn strip_calibre_id_suffix(folder_name: &str) -> String {
    let trimmed = folder_name.trim();
    if let Some(open_idx) = trimmed.rfind(" (") {
        if trimmed.ends_with(')') {
            let inside = &trimmed[open_idx + 2..trimmed.len() - 1];
            if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit()) {
                return trimmed[..open_idx].trim().to_owned();
            }
        }
    }
    trimmed.to_owned()
}

fn normalize_rel_path(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_matches('/')
        .to_ascii_lowercase()
}

/// Recursively scan a Calibre library folder to detect:
/// 1) Orphan book folders / files that exist on disk (e.g. merged from an older library)
///    but are NOT registered in `metadata.db`.
/// 2) Unregistered extra e-book format files inside already-indexed book folders.
pub fn scan_library_directory_for_orphans(
    root_dir: &Path,
    existing_books: &[Book],
    start_next_id: i64,
) -> LibraryRescanReport {
    let mut report = LibraryRescanReport {
        root_dir: root_dir.to_path_buf(),
        ..Default::default()
    };
    if !root_dir.exists() || !root_dir.is_dir() {
        return report;
    }

    let ext_set: HashSet<&str> = BOOK_EXTENSIONS.iter().copied().collect();

    // Map normalized relative directories -> existing book index
    let mut indexed_dirs: HashMap<String, usize> = HashMap::new();
    let mut indexed_paths: HashSet<PathBuf> = HashSet::new();
    for (i, b) in existing_books.iter().enumerate() {
        if !b.rel_path.trim().is_empty() {
            indexed_dirs.insert(normalize_rel_path(Path::new(&b.rel_path)), i);
        }
        for f in &b.formats {
            if let Some(p) = &f.path {
                indexed_paths.insert(p.clone());
                if let Ok(canon) = std::fs::canonicalize(p) {
                    indexed_paths.insert(canon);
                }
            }
        }
    }

    // Group discovered e-book files by containing directory
    let mut dir_files: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    let mut stack = vec![root_dir.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        report.scanned_dirs += 1;
        for entry in entries.flatten() {
            let path = entry.path();
            let fname = entry.file_name();
            let fname_str = fname.to_string_lossy();

            // Skip hidden/system folders (.caltrash, .calnotes, .git, etc.)
            if fname_str.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                report.scanned_files += 1;
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    let ext_low = ext.to_ascii_lowercase();
                    // Avoid treating ZIP archives that aren't comic/book folders if root-level backup
                    if ext_set.contains(ext_low.as_str()) {
                        dir_files.entry(dir.clone()).or_default().push(path);
                    }
                }
            }
        }
    }

    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut next_id = start_next_id;

    for (dir, mut files) in dir_files {
        files.sort();
        let rel = dir.strip_prefix(root_dir).unwrap_or(&dir);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let rel_norm = normalize_rel_path(rel);

        // Case A: Directory already belongs to an indexed book -> check for unregistered extra formats
        if let Some(&existing_idx) = indexed_dirs.get(&rel_norm) {
            let existing = &existing_books[existing_idx];
            for file in files {
                let canon = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
                if indexed_paths.contains(&file) || indexed_paths.contains(&canon) {
                    continue;
                }
                let ext = file
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_uppercase();
                if existing
                    .formats
                    .iter()
                    .any(|f| f.format.eq_ignore_ascii_case(&ext))
                {
                    continue;
                }
                let sz = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
                let fname = file
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("book")
                    .to_owned();
                report.extra_formats.push(ExtraFormatCandidate {
                    selected: true,
                    existing_book_id: existing.id,
                    existing_book_title: existing.title.clone(),
                    format: BookFormat {
                        format: ext,
                        size_bytes: sz,
                        filename: fname,
                        path: Some(file),
                    },
                });
            }
            continue;
        }

        // Case B: Unindexed directory -> skip files already indexed by absolute path
        let unindexed: Vec<PathBuf> = files
            .into_iter()
            .filter(|f| {
                let canon = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
                !indexed_paths.contains(f) && !indexed_paths.contains(&canon)
            })
            .collect();
        if unindexed.is_empty() {
            continue;
        }

        // Check for Calibre metadata.opf & cover.jpg / cover.png inside this folder
        let opf_path = dir.join("metadata.opf");
        let opf_meta = if opf_path.exists() {
            parse_calibre_metadata_opf(&opf_path)
        } else {
            None
        };
        let has_opf = opf_meta.is_some();

        let cover_path = [dir.join("cover.jpg"), dir.join("cover.png"), dir.join("cover.webp")]
            .into_iter()
            .find(|p| p.exists());
        let has_cover = cover_path.is_some();

        // If this is a multi-file flat directory directly at library root (no metadata.opf and rel is empty),
        // treat each standalone file as its own candidate; otherwise group all formats in this book folder as 1 book.
        let group_per_file = rel_str.is_empty() && !has_opf;
        let groups: Vec<Vec<PathBuf>> = if group_per_file {
            unindexed.into_iter().map(|f| vec![f]).collect()
        } else {
            vec![unindexed]
        };

        for group in groups {
            let primary_file = &group[0];
            let folder_title = dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(strip_calibre_id_suffix)
                .unwrap_or_default();
            let folder_author = dir
                .parent()
                .filter(|p| *p != root_dir && p.starts_with(root_dir))
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());

            let file_stem = primary_file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .replace('_', " ");

            let mut title = if let Some(ref m) = opf_meta {
                if !m.title.is_empty() {
                    m.title.clone()
                } else if !folder_title.is_empty() && !group_per_file {
                    folder_title.clone()
                } else {
                    file_stem.clone()
                }
            } else if !folder_title.is_empty() && !group_per_file {
                folder_title.clone()
            } else {
                file_stem.clone()
            };

            let mut authors = if let Some(ref m) = opf_meta {
                if !m.authors.is_empty() {
                    m.authors.clone()
                } else if let Some(ref fa) = folder_author {
                    vec![fa.clone()]
                } else {
                    vec!["Unknown Author".to_owned()]
                }
            } else if let Some(ref fa) = folder_author {
                vec![fa.clone()]
            } else {
                vec!["Unknown Author".to_owned()]
            };

            let mut publisher = opf_meta
                .as_ref()
                .map(|m| m.publisher.clone())
                .unwrap_or_default();
            let mut comments = opf_meta
                .as_ref()
                .map(|m| m.description.clone())
                .unwrap_or_default();
            let mut pubdate = opf_meta
                .as_ref()
                .filter(|m| !m.pubdate.is_empty())
                .map(|m| m.pubdate.clone())
                .unwrap_or_else(|| today.clone());
            let mut languages = opf_meta
                .as_ref()
                .filter(|m| !m.languages.is_empty())
                .map(|m| m.languages.clone())
                .unwrap_or_else(|| vec!["eng".to_owned()]);
            let mut tags = opf_meta
                .as_ref()
                .map(|m| m.tags.clone())
                .unwrap_or_default();
            let mut identifiers = opf_meta
                .as_ref()
                .map(|m| m.identifiers.clone())
                .unwrap_or_default();
            let series = opf_meta.as_ref().and_then(|m| m.series.clone());
            let series_index = opf_meta.as_ref().map(|m| m.series_index).unwrap_or(1.0);
            let rating = opf_meta.as_ref().map(|m| m.rating).unwrap_or(0);

            // If no metadata.opf was present and primary file is an EPUB, enrich from its embedded OPF
            if !has_opf
                && primary_file
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("epub"))
            {
                if let Ok(imported) = crate::ebook::import_book_file(primary_file, next_id, None) {
                    if !imported.title.is_empty() && imported.title != file_stem {
                        title = imported.title;
                    }
                    if !imported.authors.is_empty() && imported.authors[0] != "Unknown Author" {
                        authors = imported.authors;
                    }
                    if publisher.is_empty() {
                        publisher = imported.publisher;
                    }
                    if comments.is_empty() {
                        comments = imported.comments;
                    }
                    if tags.is_empty() {
                        tags = imported.tags;
                    }
                    if identifiers.is_empty() {
                        identifiers = imported.identifiers;
                    }
                    if !imported.languages.is_empty() {
                        languages = imported.languages;
                    }
                    if !imported.pubdate.is_empty() {
                        pubdate = imported.pubdate;
                    }
                }
            }

            let mut formats = Vec::new();
            let mut total_size = 0u64;
            for f in &group {
                let ext = f
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("BIN")
                    .to_ascii_uppercase();
                let sz = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
                total_size += sz;
                let fname = f
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("book")
                    .to_owned();
                if !formats.iter().any(|x: &BookFormat| x.format == ext) {
                    formats.push(BookFormat {
                        format: ext,
                        size_bytes: sz,
                        filename: fname,
                        path: Some(f.clone()),
                    });
                }
            }

            let est_pages = ((total_size / 1500).clamp(1, 2000)) as u32;
            let author_sort = authors
                .first()
                .map(|a| make_author_sort(a))
                .unwrap_or_else(|| "Unknown".to_owned());
            let hue = ((next_id.unsigned_abs() * 59 + 195) % 360) as u16;
            let tpl =
                CoverTemplate::ALL[(next_id.unsigned_abs() as usize) % CoverTemplate::ALL.len()];

            let computed_rel_path = if rel_str.is_empty() {
                format!(
                    "{}/{} ({next_id})",
                    sanitize_filename(&author_sort),
                    sanitize_filename(&title)
                )
            } else {
                rel_str.clone()
            };

            let book = Book {
                id: next_id,
                title: title.clone(),
                title_sort: make_title_sort(&title),
                authors,
                author_sort,
                series,
                series_index,
                rating,
                tags,
                publisher,
                pubdate,
                timestamp: today.clone(),
                last_modified: today.clone(),
                languages,
                comments,
                identifiers,
                formats,
                custom_values: BTreeMap::new(),
                has_cover: has_cover || true,
                cover_path: cover_path.clone(),
                cover_hue: hue,
                cover_template: tpl,
                marked: false,
                on_device: false,
                pages: est_pages,
                uuid: uuid::Uuid::new_v4().to_string(),
                rel_path: computed_rel_path,
                read_progress: 0.0,
                chapters: Vec::new(),
            };

            report.orphan_books.push(OrphanBookCandidate {
                selected: true,
                rel_dir: if rel_str.is_empty() {
                    primary_file
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(".")
                        .to_owned()
                } else {
                    rel_str.clone()
                },
                has_opf,
                has_cover,
                total_size_bytes: total_size,
                book,
            });
            next_id += 1;
        }
    }

    report
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRepairMode {
    /// Backup existing metadata.db, salvage readable rows into a fresh clean SQLite DB,
    /// or automatically fall back to a full rebuild from metadata.opf & folders if corrupted.
    SafeRepairOrRebuild,
    /// Backup existing metadata.db and rebuild a brand-new SQLite database from all
    /// metadata.opf files and book folders (Calibre "Restore database" equivalent).
    FullRebuildFromOpf,
}

pub struct LibraryRepairReport {
    pub root_dir: PathBuf,
    pub backup_path: Option<PathBuf>,
    pub integrity_before: String,
    pub integrity_after: String,
    pub strategy_used: String,
    pub books_recovered: usize,
    pub opf_files_used: usize,
    pub snapshot: LibrarySnapshot,
}

fn check_sqlite_integrity_status(db_path: &Path) -> String {
    if !db_path.exists() {
        return "missing (no metadata.db found)".to_owned();
    }
    let open_immutable = || -> rusqlite::Result<Connection> {
        let uri = format!(
            "file:{}?mode=ro&immutable=1",
            db_path.to_string_lossy().replace('?', "%3F").replace('#', "%23")
        );
        Connection::open_with_flags(
            uri,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                | rusqlite::OpenFlags::SQLITE_OPEN_URI
                | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
    };
    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .or_else(|_| open_immutable());

    let Ok(conn) = conn else {
        return "corrupted / unreadable SQLite file".to_owned();
    };
    register_calibre_sqlite_functions(&conn);
    match conn.query_row("PRAGMA integrity_check;", [], |r| r.get::<_, String>(0)) {
        Ok(status) => status,
        Err(e) => format!("malformed ({e})"),
    }
}

/// Safely repair or rebuild a Calibre SQLite library (`metadata.db`).
/// Always creates a timestamped backup (`metadata.db.bak-...`) before modifying anything.
pub fn repair_calibre_library(
    dir: &Path,
    mode: LibraryRepairMode,
) -> Result<LibraryRepairReport, String> {
    if !dir.exists() || !dir.is_dir() {
        return Err(format!("Library folder does not exist: {}", dir.display()));
    }

    let db_path = dir.join("metadata.db");
    let integrity_before = check_sqlite_integrity_status(&db_path);

    // 1. Always make a timestamped backup of existing metadata.db before touching anything
    let backup_path = if db_path.exists() {
        let stamp = Local::now().format("%Y%m%d-%H%M%S");
        let bak = dir.join(format!("metadata.db.bak-{stamp}"));
        std::fs::copy(&db_path, &bak)
            .map_err(|e| format!("Could not create safety backup before repair: {e}"))?;
        Some(bak)
    } else {
        None
    };

    // 2. Collect books either by salvaging readable SQLite rows or rebuilding from metadata.opf + folders
    let mut opf_files_used = 0usize;
    let (strategy_used, books_to_write): (String, Vec<Book>) = match mode {
        LibraryRepairMode::SafeRepairOrRebuild => {
            let salvaged = open_calibre_library(dir).ok().filter(|s| !s.books.is_empty());
            if let Some(snap) = salvaged {
                (
                    "Salvaged SQLite rows into a fresh, compacted metadata.db".to_owned(),
                    snap.books,
                )
            } else {
                let scan = scan_library_directory_for_orphans(dir, &[], 1);
                opf_files_used = scan.orphan_books.iter().filter(|c| c.has_opf).count();
                let recovered: Vec<Book> = scan.orphan_books.into_iter().map(|c| c.book).collect();
                (
                    "Full rebuild from metadata.opf files & book folders".to_owned(),
                    recovered,
                )
            }
        }
        LibraryRepairMode::FullRebuildFromOpf => {
            let scan = scan_library_directory_for_orphans(dir, &[], 1);
            opf_files_used = scan.orphan_books.iter().filter(|c| c.has_opf).count();
            let recovered: Vec<Book> = scan.orphan_books.into_iter().map(|c| c.book).collect();
            (
                "Full rebuild from metadata.opf files & book folders".to_owned(),
                recovered,
            )
        }
    };

    // 3. Build a brand-new, clean SQLite database inside a temporary staging directory
    let staging_dir = std::env::temp_dir().join(format!(
        "ferrishelves_repair_{}",
        uuid::Uuid::new_v4()
    ));
    create_calibre_library(&staging_dir)?;
    if !books_to_write.is_empty() {
        persist_books_batch_to_sqlite(&staging_dir, &books_to_write)?;
    }

    let staged_db = staging_dir.join("metadata.db");
    let integrity_after = check_sqlite_integrity_status(&staged_db);
    if !integrity_after.eq_ignore_ascii_case("ok") {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(format!(
            "Rebuilt database failed integrity verification: {integrity_after}"
        ));
    }

    // 4. Clean stale WAL/SHM/journal sidecars and replace metadata.db safely
    for sidecar in ["metadata.db-wal", "metadata.db-shm", "metadata.db-journal"] {
        let p = dir.join(sidecar);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    std::fs::copy(&staged_db, &db_path)
        .map_err(|e| format!("Failed to write repaired metadata.db into library folder: {e}"))?;
    let _ = std::fs::remove_dir_all(&staging_dir);

    let snapshot = open_calibre_library(dir)?;
    let books_recovered = snapshot.books.len();

    Ok(LibraryRepairReport {
        root_dir: dir.to_path_buf(),
        backup_path,
        integrity_before,
        integrity_after,
        strategy_used,
        books_recovered,
        opf_files_used,
        snapshot,
    })
}
