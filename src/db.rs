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
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// Process-wide write lock so concurrent background DB operations never race on
/// staging, atomic replacement, or remote FUSE/OneDrive writes.
static DB_WRITE_LOCK: Mutex<()> = Mutex::new(());

const SQLITE_HEADER_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const SQLITE_MIN_VALID_SIZE: u64 = 4096;
const CALIBRE_USER_VERSION: i64 = 25;
const SCAN_WORKER_THREADS: usize = 6;

/// RAII temporary directory guard that cleans up staging artifacts on drop.
struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create local staging directory: {e}"))?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn has_valid_sqlite_header(path: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    f.read_exact(&mut header).is_ok() && &header == SQLITE_HEADER_MAGIC
}

/// Copy `metadata.db` (and any non-empty `-wal` / `-journal` sidecar, never `-shm`)
/// sequentially into a local temp staging directory so SQLite never locks or does random
/// 4KB I/O directly on a remote FUSE/rclone/OneDrive mount.
fn stage_db_to_local(dir: &Path) -> Result<(TempDirGuard, PathBuf, Vec<String>), String> {
    let orig_db = dir.join("metadata.db");
    if !orig_db.exists() {
        return Err(format!(
            "No metadata.db found inside {}. Pick a Calibre library folder or create a new one there.",
            dir.display()
        ));
    }

    let guard = TempDirGuard::new("ferrishelves_stage")?;
    let staged_db = guard.path().join("metadata.db");
    std::fs::copy(&orig_db, &staged_db)
        .map_err(|e| format!("Failed to stage metadata.db locally: {e}"))?;

    let mut sidecars_found = Vec::new();
    for sidecar in ["metadata.db-wal", "metadata.db-shm", "metadata.db-journal"] {
        let src = dir.join(sidecar);
        if let Ok(meta) = std::fs::metadata(&src) {
            if meta.is_file() {
                sidecars_found.push(format!("{sidecar} ({} bytes)", meta.len()));
                // Never copy -shm (SQLite regenerates it cleanly on the local filesystem).
                if sidecar != "metadata.db-shm" && meta.len() > 0 {
                    let dst = guard.path().join(sidecar);
                    let _ = std::fs::copy(&src, &dst);
                }
            }
        }
    }

    Ok((guard, staged_db, sidecars_found))
}

fn open_immutable_sqlite(path: &Path) -> rusqlite::Result<Connection> {
    let uri = format!(
        "file:{}?mode=ro&immutable=1",
        path.to_string_lossy()
            .replace('?', "%3F")
            .replace('#', "%23")
    );
    let conn = Connection::open_with_flags(
        uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_URI
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
    register_calibre_sqlite_functions(&conn);
    Ok(conn)
}

/// Open a locally-staged `metadata.db` safely for reading.
/// If a non-empty `-wal` or `-journal` sidecar was staged alongside it, first try to replay
/// it locally in RW mode; if that fails (e.g. stale/garbage sidecar), remove staged sidecars
/// and fall back to opening the main DB file immutably.
fn open_staged_sqlite_readonly(staged_db: &Path) -> Result<Connection, String> {
    let parent = staged_db.parent().unwrap_or_else(|| Path::new("."));
    let wal_path = parent.join("metadata.db-wal");
    let shm_path = parent.join("metadata.db-shm");
    let journal_path = parent.join("metadata.db-journal");

    let has_wal = std::fs::metadata(&wal_path).is_ok_and(|m| m.len() > 0);
    let has_journal = std::fs::metadata(&journal_path).is_ok_and(|m| m.len() > 0);

    if has_wal || has_journal {
        if let Ok(conn) = Connection::open(staged_db) {
            let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
            register_calibre_sqlite_functions(&conn);
            let _ = conn.execute_batch("PRAGMA journal_mode = DELETE;");
            let probe = conn.query_row::<Option<String>, _, _>(
                "SELECT name FROM sqlite_master LIMIT 1",
                [],
                |r| r.get(0),
            );
            if probe.is_ok() {
                return Ok(conn);
            }
        }
        // Stale or corrupt WAL/journal sidecar — drop staged copies and fall back to immutable RO.
        let _ = std::fs::remove_file(&wal_path);
        let _ = std::fs::remove_file(&shm_path);
        let _ = std::fs::remove_file(&journal_path);
    }

    open_immutable_sqlite(staged_db).map_err(|e| format!("Failed to open staged metadata.db: {e}"))
}

fn stream_copy_and_sync(src: &Path, dst: &Path) -> Result<u64, String> {
    let mut reader =
        std::fs::File::open(src).map_err(|e| format!("Could not open source DB: {e}"))?;
    let mut writer =
        std::fs::File::create(dst).map_err(|e| format!("Could not create target DB file: {e}"))?;
    let copied = std::io::copy(&mut reader, &mut writer)
        .map_err(|e| format!("Failed streaming DB bytes: {e}"))?;
    writer
        .flush()
        .map_err(|e| format!("Failed flushing target DB file: {e}"))?;
    writer
        .sync_all()
        .map_err(|e| format!("Failed syncing target DB file: {e}"))?;
    drop(writer);
    Ok(copied)
}

/// Atomically and verifiably replace `target_dir/metadata.db` with a clean local SQLite file.
/// Streams sequentially into a temp file on the destination, verifies size, cleans stale
/// sidecars, renames atomically (with safe swap/direct fallback for restrictive FUSE mounts),
/// and verifies both final file size and SQLite magic header.
fn atomic_replace_db(local_clean_db: &Path, target_dir: &Path) -> Result<u64, String> {
    let meta = std::fs::metadata(local_clean_db)
        .map_err(|e| format!("Clean staged database missing: {e}"))?;
    let expected_len = meta.len();
    if expected_len < SQLITE_MIN_VALID_SIZE {
        return Err(format!(
            "Clean staged database is unexpectedly small ({expected_len} bytes); aborting replace."
        ));
    }
    if !has_valid_sqlite_header(local_clean_db) {
        return Err("Clean staged database has an invalid SQLite header; aborting replace.".to_owned());
    }

    let dest = target_dir.join("metadata.db");
    let tmp_dest = target_dir.join(format!(
        ".metadata.db.ferrishelves-tmp-{}",
        uuid::Uuid::new_v4()
    ));

    let copied = stream_copy_and_sync(local_clean_db, &tmp_dest)?;
    let tmp_len = std::fs::metadata(&tmp_dest).map(|m| m.len()).unwrap_or(0);
    if copied != expected_len || tmp_len != expected_len {
        let _ = std::fs::remove_file(&tmp_dest);
        return Err(format!(
            "Size mismatch while staging replacement metadata.db (expected {expected_len}, got {tmp_len}); original preserved."
        ));
    }

    // Clean stale WAL/SHM/journal sidecars on destination before swap.
    for sidecar in ["metadata.db-wal", "metadata.db-shm", "metadata.db-journal"] {
        let p = target_dir.join(sidecar);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }

    // Primary atomic rename; swap fallback for Windows/FUSE; final streaming fallback if rename forbidden.
    if std::fs::rename(&tmp_dest, &dest).is_err() {
        let old_swap = target_dir.join(format!(
            ".metadata.db.ferrishelves-old-{}",
            uuid::Uuid::new_v4()
        ));
        let moved_old = dest.exists() && std::fs::rename(&dest, &old_swap).is_ok();
        if std::fs::rename(&tmp_dest, &dest).is_ok() {
            if moved_old {
                let _ = std::fs::remove_file(&old_swap);
            }
        } else {
            if moved_old {
                let _ = std::fs::rename(&old_swap, &dest);
            }
            let _ = std::fs::remove_file(&tmp_dest);
            stream_copy_and_sync(local_clean_db, &dest).map_err(|e| {
                format!("Failed to write repaired metadata.db into library folder: {e}")
            })?;
        }
    }

    let final_len = std::fs::metadata(&dest)
        .map_err(|e| format!("Could not verify written metadata.db: {e}"))?
        .len();
    if final_len != expected_len {
        return Err(format!(
            "Post-write verification failed for metadata.db (expected {expected_len}, found {final_len} bytes)."
        ));
    }
    if !has_valid_sqlite_header(&dest) {
        return Err("Post-write verification failed: metadata.db header is not valid SQLite.".to_owned());
    }

    Ok(expected_len)
}

fn format_bytes_short(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.2} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn local_backup_dir_for(dir: &Path) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    let lib_label = dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(sanitize_filename)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "library".to_owned());
    let backup_dir = base.join("ferrishelves").join("backups").join(lib_label);
    std::fs::create_dir_all(&backup_dir).ok()?;
    Some(backup_dir)
}

/// Resolve user-supplied library path (directory, direct `metadata.db` file, or parent containing one library).
fn resolve_library_dir(dir: &Path) -> PathBuf {
    if dir.is_file()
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
    }
}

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
CREATE INDEX IF NOT EXISTS books_authors_link_bidx ON books_authors_link(book);
CREATE INDEX IF NOT EXISTS books_tags_link_bidx ON books_tags_link(book);
CREATE INDEX IF NOT EXISTS books_series_link_bidx ON books_series_link(book);
CREATE INDEX IF NOT EXISTS books_publishers_link_bidx ON books_publishers_link(book);
CREATE INDEX IF NOT EXISTS books_ratings_link_bidx ON books_ratings_link(book);
CREATE INDEX IF NOT EXISTS books_languages_link_bidx ON books_languages_link(book);
CREATE INDEX IF NOT EXISTS comments_idx ON comments(book);
CREATE INDEX IF NOT EXISTS data_idx ON data(book);
CREATE INDEX IF NOT EXISTS identifiers_idx ON identifiers(book);
"#;

fn init_calibre_schema(db_path: &Path) -> Result<(), String> {
    let conn = Connection::open(db_path)
        .map_err(|e| format!("Could not create metadata.db: {e}"))?;
    register_calibre_sqlite_functions(&conn);
    conn.execute_batch(&format!(
        "PRAGMA journal_mode = DELETE;\nPRAGMA user_version = {CALIBRE_USER_VERSION};\n{CALIBRE_SCHEMA_SQL}"
    ))
    .map_err(|e| format!("Schema initialization failed: {e}"))?;
    let lib_uuid = uuid::Uuid::new_v4().to_string();
    let _ = conn.execute(
        "INSERT OR IGNORE INTO library_id (uuid) VALUES (?1)",
        params![lib_uuid],
    );
    Ok(())
}

/// Create a brand-new Calibre-compatible `metadata.db` in `dir` via local staging + atomic replace.
pub fn create_calibre_library(dir: &Path) -> Result<LibrarySnapshot, String> {
    let _guard = DB_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create library folder: {e}"))?;

    let stage = TempDirGuard::new("ferrishelves_create")?;
    let staged_db = stage.path().join("metadata.db");
    init_calibre_schema(&staged_db)?;
    atomic_replace_db(&staged_db, dir)?;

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
/// Always stages `metadata.db` locally first so remote OneDrive/rclone FUSE mounts
/// never suffer SQLite locking failures or corruption.
pub fn open_calibre_library(dir: &Path) -> Result<LibrarySnapshot, String> {
    let resolved_dir = resolve_library_dir(dir);
    let dir = resolved_dir.as_path();

    let (_stage, staged_db, _sidecars) = stage_db_to_local(dir)?;
    let conn = open_staged_sqlite_readonly(&staged_db)?;
    read_library_snapshot_from_conn(&conn, dir)
}

fn read_library_snapshot_from_conn(conn: &Connection, dir: &Path) -> Result<LibrarySnapshot, String> {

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
    let book_select_base = "SELECT id, title, COALESCE(sort, title), COALESCE(timestamp, ''), COALESCE(pubdate, ''), \
                            COALESCE(series_index, 1.0), COALESCE(author_sort, ''), COALESCE(path, ''), \
                            COALESCE(uuid, ''), COALESCE(has_cover, 0), COALESCE(last_modified, '') \
                            FROM books";
    let mut stmt = conn
        .prepare(&format!("{book_select_base} ORDER BY id DESC"))
        .or_else(|_| conn.prepare(book_select_base))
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

    for row in rows {
        let Ok((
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
        )) = row
        else {
            continue;
        };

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
            has_cover,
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
    books.sort_by(|a, b| b.id.cmp(&a.id));

    // Load annotations if present
    let mut annotations = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, book, format, annot_id, annot_type, annot_data, searchable_text, timestamp FROM annotations",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, f64>(7).unwrap_or(0.0),
            ))
        }) {
            for (_row_id, book_id, format, annot_id, annot_type_str, annot_data, searchable_text, ts) in rows.flatten() {
                let annot_type = match annot_type_str.to_ascii_lowercase().as_str() {
                    "bookmark" => AnnotationType::Bookmark,
                    "note" => AnnotationType::Note,
                    _ => AnnotationType::Highlight,
                };
                let (highlighted_text, notes, color, chapter) = if let Ok(v) = serde_json::from_str::<serde_json::Value>(&annot_data) {
                    (
                        v.get("highlighted_text").and_then(|x| x.as_str()).unwrap_or(&searchable_text).to_owned(),
                        v.get("notes").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
                        v.get("color").and_then(|x| x.as_str()).unwrap_or("amber").to_owned(),
                        v.get("chapter").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
                    )
                } else {
                    (searchable_text, String::new(), "amber".to_owned(), String::new())
                };
                annotations.push(Annotation {
                    id: annot_id,
                    book_id,
                    format: format.to_ascii_uppercase(),
                    annot_type,
                    chapter,
                    highlighted_text,
                    notes,
                    color,
                    timestamp: format!("{ts:.0}"),
                    pos_frac: 0.0,
                });
            }
        }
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
        annotations,
        category_notes: Vec::new(),
        news_feeds: default_news_feeds(),
    })
}

#[allow(dead_code)]
/// Persist a single book's metadata back into Calibre's `metadata.db` when a real library is loaded.
pub fn persist_book_to_sqlite(dir: &Path, book: &Book) -> Result<(), String> {
    persist_books_batch_to_sqlite(dir, std::slice::from_ref(book))
}

/// Persist many books in a SINGLE local SQLite transaction, verify `PRAGMA quick_check`,
/// and atomically replace `dir/metadata.db` so cloud/rclone/OneDrive mounts never corrupt.
pub fn persist_books_batch_to_sqlite(dir: &Path, books: &[Book]) -> Result<(), String> {
    if books.is_empty() {
        return Ok(());
    }
    let db_path = dir.join("metadata.db");
    if !db_path.exists() {
        return Ok(());
    }
    let _guard = DB_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_stage, staged_db, _sidecars) = stage_db_to_local(dir)?;

    {
        let conn = Connection::open(&staged_db).map_err(|e| e.to_string())?;
        let _ = conn.busy_timeout(std::time::Duration::from_secs(10));
        register_calibre_sqlite_functions(&conn);
        let _ = conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;");
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

        for book in books {
            persist_book_in_tx(&tx, book)?;
        }

        tx.commit().map_err(|e| e.to_string())?;

        let check = conn
            .query_row::<String, _, _>("PRAGMA quick_check;", [], |r| r.get(0))
            .map_err(|e| format!("Post-write quick_check failed: {e}"))?;
        if !check.eq_ignore_ascii_case("ok") {
            return Err(format!(
                "Refusing to overwrite metadata.db because quick_check returned: {check}"
            ));
        }
    }

    atomic_replace_db(&staged_db, dir)?;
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
        let author_sort = make_author_sort(a);
        let _ = tx.execute(
            "INSERT OR IGNORE INTO authors (name, sort) VALUES (?1, ?2)",
            params![a, author_sort],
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
            let series_sort = make_title_sort(s);
            let _ = tx.execute(
                "INSERT OR IGNORE INTO series (name, sort) VALUES (?1, ?2)",
                params![s, series_sort],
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

    // Languages
    let _ = tx.execute(
        "DELETE FROM books_languages_link WHERE book = ?1",
        params![book.id],
    );
    for (idx, lang) in book.languages.iter().enumerate() {
        let code = lang.trim().to_ascii_lowercase();
        if code.is_empty() {
            continue;
        }
        let _ = tx.execute(
            "INSERT OR IGNORE INTO languages (lang_code) VALUES (?1)",
            params![code],
        );
        if let Ok(lid) = tx.query_row::<i64, _, _>(
            "SELECT id FROM languages WHERE lang_code = ?1",
            params![code],
            |r| r.get(0),
        ) {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO books_languages_link (book, lang_code, item_order) VALUES (?1, ?2, ?3)",
                params![book.id, lid, idx as i64],
            );
        }
    }

    // Comments
    if book.comments.trim().is_empty() {
        let _ = tx.execute("DELETE FROM comments WHERE book = ?1", params![book.id]);
    } else {
        let _ = tx.execute(
            "INSERT INTO comments (book, text) VALUES (?1, ?2) ON CONFLICT(book) DO UPDATE SET text=excluded.text",
            params![book.id, book.comments],
        );
    }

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

#[allow(dead_code)]
pub fn delete_book_from_sqlite(dir: &Path, book_id: i64) -> Result<(), String> {
    delete_books_batch_from_sqlite(dir, &[book_id])
}

/// Delete one or more books from `metadata.db` via local staging + `quick_check` + atomic replace.
pub fn delete_books_batch_from_sqlite(dir: &Path, book_ids: &[i64]) -> Result<(), String> {
    if book_ids.is_empty() {
        return Ok(());
    }
    let db_path = dir.join("metadata.db");
    if !db_path.exists() {
        return Ok(());
    }
    let _guard = DB_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_stage, staged_db, _sidecars) = stage_db_to_local(dir)?;

    {
        let conn = Connection::open(&staged_db).map_err(|e| e.to_string())?;
        let _ = conn.busy_timeout(std::time::Duration::from_secs(10));
        register_calibre_sqlite_functions(&conn);
        let _ = conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;");
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for &book_id in book_ids {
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
                "DELETE FROM annotations WHERE book = ?1",
                "DELETE FROM books WHERE id = ?1",
            ] {
                let _ = tx.execute(sql, params![book_id]);
            }
        }
        tx.commit().map_err(|e| e.to_string())?;

        let check = conn
            .query_row::<String, _, _>("PRAGMA quick_check;", [], |r| r.get(0))
            .map_err(|e| format!("Post-delete quick_check failed: {e}"))?;
        if !check.eq_ignore_ascii_case("ok") {
            return Err(format!(
                "Refusing to overwrite metadata.db because quick_check returned: {check}"
            ));
        }
    }

    atomic_replace_db(&staged_db, dir)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorruptionKind {
    Healthy,
    Missing,
    InvalidHeaderOrTruncated,
    IndexOrCollationOnly,
    BTreeOrTableCorruption,
    IoOrLockError(String),
}

#[derive(Debug, Clone)]
pub struct DatabaseDiagnostics {
    pub db_path: PathBuf,
    pub db_exists: bool,
    pub file_size_bytes: u64,
    pub has_valid_header: bool,
    pub sidecars_present: Vec<String>,
    pub journal_mode: String,
    pub user_version: i64,
    pub integrity_ok: bool,
    pub integrity_errors: Vec<String>,
    pub corruption_kind: CorruptionKind,
    pub table_counts: Vec<(String, Result<usize, String>)>,
    pub human_summary: String,
    pub recommended_action: String,
}

impl DatabaseDiagnostics {
    pub fn to_report_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let status_badge = match self.corruption_kind {
            CorruptionKind::Healthy => "✓ HEALTHY",
            CorruptionKind::IndexOrCollationOnly => "⚠ INDEX / COLLATION ISSUE (TABLES READABLE)",
            CorruptionKind::Missing => "✗ MISSING",
            CorruptionKind::InvalidHeaderOrTruncated => "✗ INVALID / TRUNCATED FILE",
            CorruptionKind::BTreeOrTableCorruption => "✗ CORRUPTED B-TREE / TABLE",
            CorruptionKind::IoOrLockError(_) => "✗ I/O OR LOCK ERROR",
        };
        lines.push(format!("Status: {status_badge}"));
        lines.push(format!(
            "Database: {} ({})",
            self.db_path.display(),
            format_bytes_short(self.file_size_bytes)
        ));
        if self.db_exists {
            lines.push(format!(
                "Header valid: {}   |   journal_mode: {}   |   user_version: {}",
                if self.has_valid_header { "yes" } else { "NO" },
                if self.journal_mode.is_empty() {
                    "unknown"
                } else {
                    self.journal_mode.as_str()
                },
                self.user_version
            ));
        }
        if !self.sidecars_present.is_empty() {
            lines.push(format!(
                "⚠ Sidecar files found: {} (stale WAL/SHM/journal sidecars often cause corruption on OneDrive/rclone)",
                self.sidecars_present.join(", ")
            ));
        }
        lines.push(format!("Summary: {}", self.human_summary));
        lines.push(format!("Recommended: {}", self.recommended_action));

        if !self.integrity_ok && !self.integrity_errors.is_empty() {
            let shown = self.integrity_errors.len().min(20);
            lines.push(format!(
                "PRAGMA integrity_check findings (showing {shown} of {}):",
                self.integrity_errors.len()
            ));
            for err in self.integrity_errors.iter().take(20) {
                lines.push(format!("  • {err}"));
            }
            if self.integrity_errors.len() > 20 {
                lines.push(format!(
                    "  … ({} more findings omitted)",
                    self.integrity_errors.len() - 20
                ));
            }
        }

        if !self.table_counts.is_empty() {
            lines.push("Table readability & row counts:".to_owned());
            let mut row_parts = Vec::new();
            let mut failing_tables = Vec::new();
            for (tbl, res) in &self.table_counts {
                match res {
                    Ok(cnt) => row_parts.push(format!("{tbl}: {cnt}")),
                    Err(e) => failing_tables.push(format!("  ✗ {tbl}: {e}")),
                }
            }
            if !row_parts.is_empty() {
                for chunk in row_parts.chunks(4) {
                    lines.push(format!("  {}", chunk.join("   |   ")));
                }
            }
            for f in failing_tables {
                lines.push(f);
            }
        }

        lines
    }

    pub fn concise_status(&self) -> String {
        if self.integrity_ok {
            "ok".to_owned()
        } else if let Some(first) = self.integrity_errors.first() {
            if self.integrity_errors.len() > 1 {
                format!("{first} (+{} more)", self.integrity_errors.len() - 1)
            } else {
                first.clone()
            }
        } else {
            self.human_summary.clone()
        }
    }
}

const CORE_CALIBRE_TABLES: &[&str] = &[
    "books",
    "authors",
    "tags",
    "series",
    "publishers",
    "ratings",
    "languages",
    "comments",
    "data",
    "identifiers",
    "custom_columns",
    "preferences",
    "annotations",
    "library_id",
];

fn is_index_or_collation_error(err: &str) -> bool {
    let low = err.to_ascii_lowercase();
    low.contains("index")
        || low.contains("collation")
        || low.contains("wrong # of entries")
        || low.contains("missing from index")
}

fn diagnose_staged_db(
    staged_db: &Path,
    orig_db: &Path,
    sidecars_present: Vec<String>,
) -> DatabaseDiagnostics {
    let file_size_bytes = std::fs::metadata(staged_db)
        .or_else(|_| std::fs::metadata(orig_db))
        .map(|m| m.len())
        .unwrap_or(0);
    let valid_header = file_size_bytes >= SQLITE_MIN_VALID_SIZE && has_valid_sqlite_header(staged_db);

    if !valid_header {
        return DatabaseDiagnostics {
            db_path: orig_db.to_path_buf(),
            db_exists: true,
            file_size_bytes,
            has_valid_header: false,
            sidecars_present,
            journal_mode: String::new(),
            user_version: 0,
            integrity_ok: false,
            integrity_errors: vec![format!(
                "Invalid SQLite header or truncated file ({} bytes)",
                file_size_bytes
            )],
            corruption_kind: CorruptionKind::InvalidHeaderOrTruncated,
            table_counts: Vec::new(),
            human_summary: "metadata.db is truncated or does not contain a valid SQLite header (common after an interrupted rclone/OneDrive upload).".to_owned(),
            recommended_action: "Run 'Rebuild from metadata.opf' (or 'Repair SQLite (Safe)' which falls back to fast parallel OPF rebuild automatically).".to_owned(),
        };
    }

    let conn = match open_staged_sqlite_readonly(staged_db) {
        Ok(c) => c,
        Err(e) => {
            return DatabaseDiagnostics {
                db_path: orig_db.to_path_buf(),
                db_exists: true,
                file_size_bytes,
                has_valid_header: true,
                sidecars_present,
                journal_mode: String::new(),
                user_version: 0,
                integrity_ok: false,
                integrity_errors: vec![e.clone()],
                corruption_kind: CorruptionKind::IoOrLockError(e.clone()),
                table_counts: Vec::new(),
                human_summary: format!("Could not open staged copy of metadata.db: {e}"),
                recommended_action: "Run 'Repair SQLite (Safe)' or 'Rebuild from metadata.opf'.".to_owned(),
            };
        }
    };

    let journal_mode = conn
        .query_row("PRAGMA journal_mode;", [], |r| r.get::<_, String>(0))
        .unwrap_or_default();
    let user_version = conn
        .query_row("PRAGMA user_version;", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0);

    let mut integrity_errors = Vec::new();
    match conn.prepare("PRAGMA integrity_check(50);") {
        Ok(mut stmt) => match stmt.query_map([], |r| r.get::<_, String>(0)) {
            Ok(rows) => {
                for row in rows {
                    match row {
                        Ok(s) => integrity_errors.push(s),
                        Err(e) => integrity_errors.push(format!("integrity_check error: {e}")),
                    }
                }
            }
            Err(e) => integrity_errors.push(format!("integrity_check query failed: {e}")),
        },
        Err(e) => integrity_errors.push(format!("integrity_check prepare failed: {e}")),
    }

    let integrity_ok = integrity_errors.len() == 1
        && integrity_errors[0].eq_ignore_ascii_case("ok");

    let mut table_counts = Vec::with_capacity(CORE_CALIBRE_TABLES.len());
    for &tbl in CORE_CALIBRE_TABLES {
        let count_res = conn
            .query_row(&format!("SELECT COUNT(*) FROM \"{tbl}\""), [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n.max(0) as usize)
            .map_err(|e| e.to_string());
        table_counts.push((tbl.to_owned(), count_res));
    }

    let books_readable = table_counts
        .iter()
        .find(|(t, _)| t == "books")
        .is_some_and(|(_, r)| r.is_ok());

    let (corruption_kind, human_summary, recommended_action) = if integrity_ok {
        let books_cnt = table_counts
            .iter()
            .find(|(t, _)| t == "books")
            .and_then(|(_, r)| r.as_ref().ok())
            .copied()
            .unwrap_or(0);
        if !sidecars_present.is_empty() {
            (
                CorruptionKind::Healthy,
                format!("SQLite integrity is OK ({books_cnt} books), though stale sidecar files exist on the library folder."),
                "Run 'Repair SQLite (Safe)' once to clean stale sidecars and ensure journal_mode=DELETE for OneDrive/rclone safety.".to_owned(),
            )
        } else {
            (
                CorruptionKind::Healthy,
                format!("SQLite database is healthy ({books_cnt} books indexed, zero integrity errors)."),
                "No repair needed.".to_owned(),
            )
        }
    } else {
        let all_index_or_coll = !integrity_errors.is_empty()
            && integrity_errors.iter().all(|e| is_index_or_collation_error(e));
        if all_index_or_coll && books_readable {
            (
                CorruptionKind::IndexOrCollationOnly,
                "All data tables are readable, but one or more SQLite indexes or Calibre collation sequences are out of sync (common after rclone/OneDrive sync or Calibre ICU collation differences).".to_owned(),
                "Run 'Repair SQLite (Safe)' — fast local REINDEX + VACUUM INTO will fix this in seconds without re-scanning folders.".to_owned(),
            )
        } else if books_readable {
            (
                CorruptionKind::BTreeOrTableCorruption,
                "SQLite detected structural corruption, but the books table is still readable. Fast local salvage can likely recover rows without scanning every folder.".to_owned(),
                "Run 'Repair SQLite (Safe)' first (tries local REINDEX/VACUUM INTO, then row-by-row salvage before falling back to OPF rebuild).".to_owned(),
            )
        } else {
            (
                CorruptionKind::BTreeOrTableCorruption,
                "SQLite detected severe corruption preventing full reads of the books table.".to_owned(),
                "Run 'Repair SQLite (Safe)' or 'Rebuild from metadata.opf' to reconstruct metadata.db from your book folders in parallel.".to_owned(),
            )
        }
    };

    DatabaseDiagnostics {
        db_path: orig_db.to_path_buf(),
        db_exists: true,
        file_size_bytes,
        has_valid_header: true,
        sidecars_present,
        journal_mode,
        user_version,
        integrity_ok,
        integrity_errors: if integrity_ok {
            Vec::new()
        } else {
            integrity_errors
        },
        corruption_kind,
        table_counts,
        human_summary,
        recommended_action,
    }
}

/// Perform deep, read-only local-staged diagnostics on a Calibre library's `metadata.db`.
/// Safe to run on OneDrive / rclone FUSE mounts — never opens RW or holds locks on the remote file.
pub fn diagnose_calibre_database(dir: &Path) -> DatabaseDiagnostics {
    let resolved = resolve_library_dir(dir);
    let db_path = resolved.join("metadata.db");
    if !db_path.exists() {
        return DatabaseDiagnostics {
            db_path,
            db_exists: false,
            file_size_bytes: 0,
            has_valid_header: false,
            sidecars_present: Vec::new(),
            journal_mode: String::new(),
            user_version: 0,
            integrity_ok: false,
            integrity_errors: vec!["metadata.db not found".to_owned()],
            corruption_kind: CorruptionKind::Missing,
            table_counts: Vec::new(),
            human_summary: "No metadata.db file exists in this folder.".to_owned(),
            recommended_action: "Run 'Rebuild from metadata.opf' to recreate metadata.db from your book folders.".to_owned(),
        };
    }

    match stage_db_to_local(&resolved) {
        Ok((_stage, staged_db, sidecars)) => diagnose_staged_db(&staged_db, &db_path, sidecars),
        Err(e) => DatabaseDiagnostics {
            db_path,
            db_exists: true,
            file_size_bytes: std::fs::metadata(resolved.join("metadata.db"))
                .map(|m| m.len())
                .unwrap_or(0),
            has_valid_header: false,
            sidecars_present: Vec::new(),
            journal_mode: String::new(),
            user_version: 0,
            integrity_ok: false,
            integrity_errors: vec![e.clone()],
            corruption_kind: CorruptionKind::IoOrLockError(e.clone()),
            table_counts: Vec::new(),
            human_summary: format!("Could not copy metadata.db locally for inspection: {e}"),
            recommended_action: "Wait for rclone/OneDrive to finish syncing or ensure the folder is accessible, then retry.".to_owned(),
        },
    }
}

/// Library Maintenance -> Check Library diagnostics (cloud/rclone safe — zero per-book FUSE stat calls).
pub fn check_library_integrity(dir: Option<&Path>, books: &[Book]) -> Vec<String> {
    let mut report = Vec::new();
    if let Some(d) = dir {
        let diag = diagnose_calibre_database(d);
        report.extend(diag.to_report_lines());
        report.push(String::new());
    } else {
        report.push(
            "Running in Studio Workspace Library (in-memory + exportable to metadata.db)."
                .to_owned(),
        );
    }

    let missing_formats = books.iter().filter(|b| b.formats.is_empty()).count();
    let missing_covers = books.iter().filter(|b| !b.has_cover).count();
    let missing_isbn = books
        .iter()
        .filter(|b| !b.identifiers.contains_key("isbn"))
        .count();
    let missing_tags = books.iter().filter(|b| b.tags.is_empty()).count();

    report.push("Loaded workspace summary:".to_owned());
    report.push(format!("  Total books indexed: {}", books.len()));
    report.push(format!("  Books without files/formats: {missing_formats}"));
    report.push(format!("  Books without cover art: {missing_covers}"));
    report.push(format!("  Books without ISBN identifier: {missing_isbn}"));
    report.push(format!("  Books without tags: {missing_tags}"));

    if dir.is_some() {
        report.push(
            "  Disk file verification is performed asynchronously via 'Rescan Folder…' to keep cloud/rclone libraries responsive."
                .to_owned(),
        );
    }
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

#[derive(Debug, Clone, Default)]
pub struct RepairProgress {
    pub phase: String,
    pub detail: String,
    pub done: usize,
    pub total: usize,
    pub books_found: usize,
    pub opf_read: usize,
}

#[derive(Default)]
struct OpfMetadata {
    calibre_id: Option<i64>,
    uuid: Option<String>,
    timestamp: String,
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

fn parse_calibre_metadata_opf(path: &Path) -> Option<OpfMetadata> {
    let xml = std::fs::read_to_string(path).ok()?;
    let mut reader = Reader::from_str(&xml);
    let mut cur_tag = String::new();
    let mut cur_text = String::new();
    let mut cur_id_scheme = String::new();
    let mut out = OpfMetadata {
        series_index: 1.0,
        ..Default::default()
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let qname = e.name();
                let raw = qname.as_ref();
                let local = raw.rsplit(':').next().unwrap_or(raw).to_ascii_lowercase();
                cur_tag = local.clone();
                cur_text.clear();
                if local == "identifier" {
                    cur_id_scheme = "isbn".to_owned();
                    for a in e.attributes().flatten() {
                        let k = a.key.as_ref().to_ascii_lowercase();
                        if k.ends_with("scheme") {
                            cur_id_scheme = a.value.to_ascii_lowercase();
                        }
                    }
                } else if local == "meta" {
                    parse_calibre_opf_meta_attrs(&e, &mut out);
                }
            }
            Ok(Event::Empty(e)) => {
                let qname = e.name();
                let raw = qname.as_ref();
                let local = raw.rsplit(':').next().unwrap_or(raw).to_ascii_lowercase();
                if local == "meta" {
                    parse_calibre_opf_meta_attrs(&e, &mut out);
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
                            if cur_id_scheme == "calibre" {
                                if let Ok(id) = val.parse::<i64>() {
                                    if id > 0 {
                                        out.calibre_id = Some(id);
                                    }
                                }
                            } else if cur_id_scheme == "uuid" {
                                if !val.is_empty() {
                                    out.uuid = Some(val.to_owned());
                                }
                            } else {
                                out.identifiers
                                    .insert(cur_id_scheme.clone(), val.replace("urn:isbn:", ""));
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

    Some(out)
}

fn parse_calibre_opf_meta_attrs(e: &quick_xml::events::BytesStart<'_>, out: &mut OpfMetadata) {
    let mut name = String::new();
    let mut content = String::new();
    for a in e.attributes().flatten() {
        match a.key.as_ref() {
            "name" => name = a.value.into_owned(),
            "content" => content = a.value.into_owned(),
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
        "calibre:timestamp" => {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                out.timestamp = trimmed.chars().take(10).collect();
            }
        }
        _ => {}
    }
}

fn extract_calibre_id_suffix(folder_name: &str) -> Option<i64> {
    let trimmed = folder_name.trim();
    let open_idx = trimmed.rfind(" (")?;
    if !trimmed.ends_with(')') {
        return None;
    }
    let inside = &trimmed[open_idx + 2..trimmed.len() - 1];
    if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit()) {
        inside.parse::<i64>().ok().filter(|&id| id > 0)
    } else {
        None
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

struct ScannedDir {
    dir: PathBuf,
    files: Vec<(PathBuf, u64)>,
    opf_path: Option<PathBuf>,
    cover_path: Option<PathBuf>,
}

fn emit_progress(
    on_progress: Option<&(dyn Fn(RepairProgress) + Send + Sync)>,
    phase: &str,
    detail: impl Into<String>,
    done: usize,
    total: usize,
    books_found: usize,
    opf_read: usize,
) {
    if let Some(cb) = on_progress {
        cb(RepairProgress {
            phase: phase.to_owned(),
            detail: detail.into(),
            done,
            total,
            books_found,
            opf_read,
        });
    }
}

fn is_cancelled(cancel: Option<&Arc<AtomicBool>>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

#[allow(dead_code)]
/// Recursively scan a Calibre library folder (compat wrapper with default options).
pub fn scan_library_directory_for_orphans(
    root_dir: &Path,
    existing_books: &[Book],
    start_next_id: i64,
) -> LibraryRescanReport {
    scan_library_directory_for_orphans_with_progress(
        root_dir,
        existing_books,
        start_next_id,
        false,
        None,
        None,
    )
    .unwrap_or_default()
}

/// Fast, parallel, cancellable single-pass Calibre folder scanner:
/// - Zero `std::fs::canonicalize()` and zero redundant `.exists()`/`is_dir()` calls
/// - Uses `entry.file_type()` and captures file size + `metadata.opf` + `cover.*` in the single `read_dir` pass
/// - Bounded 6-thread parallel directory walk and 6-thread parallel OPF parsing
/// - Never downloads/parses full EPUB archives (cloud/rclone safe)
pub fn scan_library_directory_for_orphans_with_progress(
    root_dir: &Path,
    existing_books: &[Book],
    start_next_id: i64,
    preserve_calibre_ids: bool,
    cancel: Option<&Arc<AtomicBool>>,
    on_progress: Option<&(dyn Fn(RepairProgress) + Send + Sync)>,
) -> Result<LibraryRescanReport, String> {
    let mut report = LibraryRescanReport {
        root_dir: root_dir.to_path_buf(),
        ..Default::default()
    };
    if !root_dir.exists() || !root_dir.is_dir() {
        return Ok(report);
    }

    let ext_set: HashSet<&str> = BOOK_EXTENSIONS.iter().copied().collect();

    // Map normalized relative directories -> existing book index
    // Map normalized relative file paths -> present in existing library
    let mut indexed_dirs: HashMap<String, usize> = HashMap::new();
    let mut indexed_rel_files: HashSet<String> = HashSet::new();
    for (i, b) in existing_books.iter().enumerate() {
        if !b.rel_path.trim().is_empty() {
            indexed_dirs.insert(normalize_rel_path(Path::new(&b.rel_path)), i);
        }
        for f in &b.formats {
            if let Some(p) = &f.path {
                if let Ok(rel) = p.strip_prefix(root_dir) {
                    indexed_rel_files.insert(normalize_rel_path(rel));
                }
            } else if !b.rel_path.trim().is_empty() {
                indexed_rel_files.insert(normalize_rel_path(
                    &Path::new(&b.rel_path).join(&f.filename),
                ));
            }
        }
    }

    // Phase 1: Bounded 6-thread single-pass parallel directory walk
    let scanned_dirs_count = AtomicUsize::new(0);
    let scanned_files_count = AtomicUsize::new(0);
    let discovered_book_dirs = AtomicUsize::new(0);

    let queue_state: (Mutex<(Vec<PathBuf>, usize)>, Condvar) =
        (Mutex::new((vec![root_dir.to_path_buf()], 0)), Condvar::new());
    let collected_dirs: Mutex<Vec<ScannedDir>> = Mutex::new(Vec::new());

    emit_progress(
        on_progress,
        "Scanning library folders",
        format!("Starting parallel scan of {}", root_dir.display()),
        0,
        0,
        0,
        0,
    );

    std::thread::scope(|scope| {
        for _ in 0..SCAN_WORKER_THREADS {
            scope.spawn(|| {
                let (lock, cvar) = &queue_state;
                let mut local_dirs: Vec<ScannedDir> = Vec::new();
                'work: loop {
                    if is_cancelled(cancel) {
                        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                        st.0.clear();
                        cvar.notify_all();
                        break 'work;
                    }

                    let dir = {
                        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if is_cancelled(cancel) {
                                st.0.clear();
                                cvar.notify_all();
                                break 'work;
                            }
                            if let Some(next) = st.0.pop() {
                                st.1 += 1;
                                break next;
                            }
                            if st.1 == 0 {
                                cvar.notify_all();
                                break 'work;
                            }
                            st = cvar.wait(st).unwrap_or_else(|e| e.into_inner());
                        }
                    };

                    let mut subdirs: Vec<PathBuf> = Vec::new();
                    let mut ebook_files: Vec<(PathBuf, u64)> = Vec::new();
                    let mut opf_path: Option<PathBuf> = None;
                    let mut cover_path: Option<PathBuf> = None;
                    let mut file_count = 0usize;

                    if let Ok(entries) = std::fs::read_dir(&dir) {
                        let d_cnt = scanned_dirs_count.fetch_add(1, Ordering::Relaxed) + 1;
                        for entry in entries.flatten() {
                            if is_cancelled(cancel) {
                                break;
                            }
                            let fname = entry.file_name();
                            let fname_str = fname.to_string_lossy();
                            if fname_str.starts_with('.') {
                                continue;
                            }
                            let Ok(ft) = entry.file_type() else {
                                continue;
                            };
                            if ft.is_dir() {
                                subdirs.push(entry.path());
                            } else if ft.is_file() {
                                file_count += 1;
                                let lower = fname_str.to_ascii_lowercase();
                                if lower == "metadata.opf" {
                                    opf_path = Some(entry.path());
                                    continue;
                                }
                                if cover_path.is_none()
                                    && matches!(lower.as_str(), "cover.jpg" | "cover.png" | "cover.webp")
                                {
                                    cover_path = Some(entry.path());
                                    continue;
                                }
                                if let Some(ext) = lower.rsplit('.').next() {
                                    if lower.contains('.') && ext_set.contains(ext) {
                                        let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                                        ebook_files.push((entry.path(), sz));
                                    }
                                }
                            }
                        }

                        if file_count > 0 {
                            scanned_files_count.fetch_add(file_count, Ordering::Relaxed);
                        }
                        if !ebook_files.is_empty() {
                            discovered_book_dirs.fetch_add(1, Ordering::Relaxed);
                            local_dirs.push(ScannedDir {
                                dir,
                                files: ebook_files,
                                opf_path,
                                cover_path,
                            });
                        }
                        if d_cnt % 100 == 0 {
                            emit_progress(
                                on_progress,
                                "Scanning library folders",
                                format!(
                                    "Scanned {d_cnt} folders ({} book folders found)…",
                                    discovered_book_dirs.load(Ordering::Relaxed)
                                ),
                                d_cnt,
                                0,
                                discovered_book_dirs.load(Ordering::Relaxed),
                                0,
                            );
                        }
                    }

                    {
                        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                        st.1 -= 1;
                        if !subdirs.is_empty() && !is_cancelled(cancel) {
                            st.0.extend(subdirs);
                            cvar.notify_all();
                        } else if st.0.is_empty() && st.1 == 0 {
                            cvar.notify_all();
                        }
                    }
                }

                if !local_dirs.is_empty() {
                    let mut out = collected_dirs.lock().unwrap_or_else(|e| e.into_inner());
                    out.extend(local_dirs);
                }
            });
        }
    });

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    report.scanned_dirs = scanned_dirs_count.load(Ordering::Relaxed);
    report.scanned_files = scanned_files_count.load(Ordering::Relaxed);

    let mut dir_entries = collected_dirs.into_inner().unwrap_or_else(|e| e.into_inner());
    dir_entries.sort_by(|a, b| a.dir.cmp(&b.dir));

    // Separate already-indexed directories (for extra formats) from unindexed book directories
    let mut unindexed_dirs: Vec<(ScannedDir, String, Vec<(PathBuf, u64)>)> = Vec::new();
    for mut sd in dir_entries {
        sd.files.sort_by(|a, b| a.0.cmp(&b.0));
        let rel = sd.dir.strip_prefix(root_dir).unwrap_or(&sd.dir);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let rel_norm = normalize_rel_path(rel);

        if let Some(&existing_idx) = indexed_dirs.get(&rel_norm) {
            let existing = &existing_books[existing_idx];
            for (file, sz) in sd.files {
                let f_rel_norm = file
                    .strip_prefix(root_dir)
                    .map(normalize_rel_path)
                    .unwrap_or_else(|_| normalize_rel_path(&file));
                if indexed_rel_files.contains(&f_rel_norm) {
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

        let unindexed_files: Vec<(PathBuf, u64)> = sd
            .files
            .drain(..)
            .filter(|(f, _)| {
                let f_rel_norm = f
                    .strip_prefix(root_dir)
                    .map(normalize_rel_path)
                    .unwrap_or_else(|_| normalize_rel_path(f));
                !indexed_rel_files.contains(&f_rel_norm)
            })
            .collect();
        if !unindexed_files.is_empty() {
            unindexed_dirs.push((sd, rel_str, unindexed_files));
        }
    }

    // Phase 2: Bounded 6-thread parallel OPF parsing
    let total_unindexed = unindexed_dirs.len();
    let opf_done = AtomicUsize::new(0);
    let opf_read_count = AtomicUsize::new(0);
    let next_idx = AtomicUsize::new(0);
    let parsed_results: Mutex<Vec<Option<OpfMetadata>>> =
        Mutex::new((0..total_unindexed).map(|_| None).collect());

    if total_unindexed > 0 {
        emit_progress(
            on_progress,
            "Reading metadata.opf files",
            format!("Parsing metadata for {total_unindexed} book folder(s)…"),
            0,
            total_unindexed,
            total_unindexed,
            0,
        );

        std::thread::scope(|scope| {
            for _ in 0..SCAN_WORKER_THREADS.min(total_unindexed.max(1)) {
                scope.spawn(|| {
                    let mut local_parsed: Vec<(usize, OpfMetadata)> = Vec::new();
                    loop {
                        if is_cancelled(cancel) {
                            break;
                        }
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= total_unindexed {
                            break;
                        }
                        if let Some(opf_path) = &unindexed_dirs[idx].0.opf_path {
                            if let Some(meta) = parse_calibre_metadata_opf(opf_path) {
                                opf_read_count.fetch_add(1, Ordering::Relaxed);
                                local_parsed.push((idx, meta));
                            }
                        }
                        let done = opf_done.fetch_add(1, Ordering::Relaxed) + 1;
                        if done % 25 == 0 || done == total_unindexed {
                            emit_progress(
                                on_progress,
                                "Reading metadata.opf files",
                                format!("Read {done} / {total_unindexed} book folders…"),
                                done,
                                total_unindexed,
                                total_unindexed,
                                opf_read_count.load(Ordering::Relaxed),
                            );
                        }
                    }
                    if !local_parsed.is_empty() {
                        let mut guard = parsed_results.lock().unwrap_or_else(|e| e.into_inner());
                        for (i, m) in local_parsed {
                            guard[i] = Some(m);
                        }
                    }
                });
            }
        });
    }

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    let opf_metas = parsed_results.into_inner().unwrap_or_else(|e| e.into_inner());
    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut next_id = start_next_id.max(1);
    let mut used_ids: HashSet<i64> = existing_books.iter().map(|b| b.id).collect();

    for ((sd, rel_str, unindexed_files), opf_meta) in unindexed_dirs.into_iter().zip(opf_metas) {
        let has_opf = opf_meta.is_some();
        let cover_path = sd.cover_path;
        let has_cover = cover_path.is_some();

        // If this is a flat multi-file directory directly at library root with no metadata.opf,
        // treat each standalone file as its own book; otherwise group all formats in the folder as 1 book.
        let group_per_file = rel_str.is_empty() && !has_opf;
        let groups: Vec<Vec<(PathBuf, u64)>> = if group_per_file {
            unindexed_files.into_iter().map(|f| vec![f]).collect()
        } else {
            vec![unindexed_files]
        };

        let raw_folder_name = sd.dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let folder_id_hint = extract_calibre_id_suffix(raw_folder_name);
        let folder_title = strip_calibre_id_suffix(raw_folder_name);
        let folder_author = sd
            .dir
            .parent()
            .filter(|p| *p != root_dir && p.starts_with(root_dir))
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());

        for group in groups {
            let (primary_file, _) = &group[0];
            let file_stem = primary_file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .replace('_', " ");

            let assigned_id = if preserve_calibre_ids {
                let candidate_id = opf_meta
                    .as_ref()
                    .and_then(|m| m.calibre_id)
                    .or(if !group_per_file { folder_id_hint } else { None });
                if let Some(cid) = candidate_id {
                    if cid > 0 && used_ids.insert(cid) {
                        cid
                    } else {
                        while !used_ids.insert(next_id) {
                            next_id += 1;
                        }
                        let id = next_id;
                        next_id += 1;
                        id
                    }
                } else {
                    while !used_ids.insert(next_id) {
                        next_id += 1;
                    }
                    let id = next_id;
                    next_id += 1;
                    id
                }
            } else {
                let id = next_id;
                used_ids.insert(id);
                next_id += 1;
                id
            };

            let title = if let Some(ref m) = opf_meta {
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

            let authors = if let Some(ref m) = opf_meta {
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

            let publisher = opf_meta
                .as_ref()
                .map(|m| m.publisher.clone())
                .unwrap_or_default();
            let comments = opf_meta
                .as_ref()
                .map(|m| m.description.clone())
                .unwrap_or_default();
            let pubdate = opf_meta
                .as_ref()
                .filter(|m| !m.pubdate.is_empty())
                .map(|m| m.pubdate.clone())
                .unwrap_or_else(|| today.clone());
            let timestamp = opf_meta
                .as_ref()
                .filter(|m| !m.timestamp.is_empty())
                .map(|m| m.timestamp.clone())
                .unwrap_or_else(|| today.clone());
            let languages = opf_meta
                .as_ref()
                .filter(|m| !m.languages.is_empty())
                .map(|m| m.languages.clone())
                .unwrap_or_else(|| vec!["eng".to_owned()]);
            let tags = opf_meta
                .as_ref()
                .map(|m| m.tags.clone())
                .unwrap_or_default();
            let identifiers = opf_meta
                .as_ref()
                .map(|m| m.identifiers.clone())
                .unwrap_or_default();
            let series = opf_meta.as_ref().and_then(|m| m.series.clone());
            let series_index = opf_meta.as_ref().map(|m| m.series_index).unwrap_or(1.0);
            let rating = opf_meta.as_ref().map(|m| m.rating).unwrap_or(0);
            let book_uuid = opf_meta
                .as_ref()
                .and_then(|m| m.uuid.clone())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

            let mut formats = Vec::new();
            let mut total_size = 0u64;
            for (f, sz) in &group {
                let ext = f
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("BIN")
                    .to_ascii_uppercase();
                total_size += *sz;
                let fname = f
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("book")
                    .to_owned();
                if !formats.iter().any(|x: &BookFormat| x.format == ext) {
                    formats.push(BookFormat {
                        format: ext,
                        size_bytes: *sz,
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
            let hue = ((assigned_id.unsigned_abs() * 59 + 195) % 360) as u16;
            let tpl = CoverTemplate::ALL
                [(assigned_id.unsigned_abs() as usize) % CoverTemplate::ALL.len()];

            let computed_rel_path = if rel_str.is_empty() {
                format!(
                    "{}/{} ({assigned_id})",
                    sanitize_filename(&author_sort),
                    sanitize_filename(&title)
                )
            } else {
                rel_str.clone()
            };

            let book = Book {
                id: assigned_id,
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
                timestamp,
                last_modified: today.clone(),
                languages,
                comments,
                identifiers,
                formats,
                custom_values: BTreeMap::new(),
                has_cover,
                cover_path: cover_path.clone(),
                cover_hue: hue,
                cover_template: tpl,
                marked: false,
                on_device: false,
                pages: est_pages,
                uuid: book_uuid,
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
        }
    }

    Ok(report)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRepairMode {
    /// Backup existing metadata.db, try fast local REINDEX + VACUUM INTO, then resilient
    /// row-by-row SQLite salvage, falling back to fast parallel OPF rebuild only if needed.
    SafeRepairOrRebuild,
    /// Backup existing metadata.db and rebuild a brand-new SQLite database from all
    /// metadata.opf files and book folders in parallel (Calibre "Restore database" equivalent).
    FullRebuildFromOpf,
}

pub struct LibraryRepairReport {
    pub root_dir: PathBuf,
    pub backup_path: Option<PathBuf>,
    pub local_backup_path: Option<PathBuf>,
    pub diagnostics_before: Option<DatabaseDiagnostics>,
    pub integrity_before: String,
    pub integrity_after: String,
    pub strategy_used: String,
    pub books_recovered: usize,
    pub opf_files_used: usize,
    pub warnings: Vec<String>,
    pub elapsed_ms: u64,
    pub snapshot: LibrarySnapshot,
}

struct SalvagedAuxData {
    custom_columns: Vec<(i64, String, String, String, bool, bool, String, bool, bool)>,
    preferences: Vec<(String, String)>,
    library_uuids: Vec<String>,
    annotations: Vec<(i64, String, String, String, f64, String, String, String, String)>,
}

fn try_tier1a_reindex_vacuum_into(staged_db: &Path, out_db: &Path) -> Result<usize, String> {
    let work_stage = TempDirGuard::new("ferrishelves_work")?;
    let work_db = work_stage.path().join("work.db");
    std::fs::copy(staged_db, &work_db)
        .map_err(|e| format!("Failed copying staged DB for REINDEX: {e}"))?;

    // Replay WAL locally if present alongside staged_db
    if let Some(sp) = staged_db.parent() {
        let wal = sp.join("metadata.db-wal");
        if std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0) {
            let _ = std::fs::copy(&wal, work_stage.path().join("work.db-wal"));
        }
    }

    let conn = Connection::open(&work_db).map_err(|e| format!("Open work DB failed: {e}"))?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(10));
    register_calibre_sqlite_functions(&conn);
    let _ = conn.execute_batch("PRAGMA journal_mode = DELETE;");
    // Best-effort REINDEX before compacting; ignore errors on custom ICU collations.
    let _ = conn.execute_batch("REINDEX;");

    conn.execute(
        "VACUUM INTO ?1",
        params![out_db.to_string_lossy().as_ref()],
    )
    .map_err(|e| format!("VACUUM INTO failed: {e}"))?;
    drop(conn);

    // Ensure journal_mode=DELETE, user_version>=25, and verify integrity + books > 0
    let verify = Connection::open(out_db).map_err(|e| format!("Verify output DB failed: {e}"))?;
    register_calibre_sqlite_functions(&verify);
    let _ = verify.execute_batch("PRAGMA journal_mode = DELETE;");
    let uv: i64 = verify
        .query_row("PRAGMA user_version;", [], |r| r.get(0))
        .unwrap_or(0);
    if uv == 0 {
        let _ = verify.execute_batch(&format!("PRAGMA user_version = {CALIBRE_USER_VERSION};"));
    }

    let mut stmt = verify
        .prepare("PRAGMA integrity_check(50);")
        .map_err(|e| format!("integrity_check prepare failed: {e}"))?;
    let results: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("integrity_check query failed: {e}"))?
        .filter_map(|r| r.ok())
        .collect();
    if results.len() != 1 || !results[0].eq_ignore_ascii_case("ok") {
        let first = results.first().cloned().unwrap_or_else(|| "unknown error".to_owned());
        return Err(format!("Compacted DB failed integrity_check: {first}"));
    }

    let book_count: i64 = verify
        .query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0))
        .map_err(|e| format!("Could not count books after VACUUM INTO: {e}"))?;
    if book_count <= 0 {
        return Err("Compacted DB contains 0 books.".to_owned());
    }
    Ok(book_count as usize)
}

fn salvage_books_resilient(conn: &Connection, dir: &Path, warnings: &mut Vec<String>) -> Vec<Book> {
    let mut authors_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    let mut tags_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    let mut series_by_book: HashMap<i64, String> = HashMap::new();
    let mut pub_by_book: HashMap<i64, String> = HashMap::new();
    let mut ratings_by_book: HashMap<i64, u8> = HashMap::new();
    let mut langs_by_book: HashMap<i64, Vec<String>> = HashMap::new();
    let mut comments_by_book: HashMap<i64, String> = HashMap::new();
    let mut ids_by_book: HashMap<i64, BTreeMap<String, String>> = HashMap::new();
    let mut data_by_book: HashMap<i64, Vec<(String, u64, String)>> = HashMap::new();

    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, a.name FROM books_authors_link l JOIN authors a ON l.author = a.id ORDER BY l.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for r in rows {
                match r {
                    Ok((bid, name)) => authors_by_book.entry(bid).or_default().push(name),
                    Err(e) => {
                        warnings.push(format!("Partial authors read stopped: {e}"));
                        break;
                    }
                }
            }
        }
    } else {
        warnings.push("Could not read authors table during salvage.".to_owned());
    }

    if let Ok(mut stmt) =
        conn.prepare("SELECT l.book, t.name FROM books_tags_link l JOIN tags t ON l.tag = t.id")
    {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for r in rows {
                match r {
                    Ok((bid, name)) => tags_by_book.entry(bid).or_default().push(name),
                    Err(e) => {
                        warnings.push(format!("Partial tags read stopped: {e}"));
                        break;
                    }
                }
            }
        }
    }

    if let Ok(mut stmt) = conn
        .prepare("SELECT l.book, s.name FROM books_series_link l JOIN series s ON l.series = s.id")
    {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                series_by_book.insert(bid, name);
            }
        }
    }

    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, p.name FROM books_publishers_link l JOIN publishers p ON l.publisher = p.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, name) in rows.flatten() {
                pub_by_book.insert(bid, name);
            }
        }
    }

    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, r.rating FROM books_ratings_link l JOIN ratings r ON l.rating = r.id",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))) {
            for (bid, val) in rows.flatten() {
                ratings_by_book.insert(bid, val.clamp(0, 10) as u8);
            }
        }
    }

    if let Ok(mut stmt) = conn.prepare(
        "SELECT l.book, lg.lang_code FROM books_languages_link l JOIN languages lg ON l.lang_code = lg.id ORDER BY l.item_order",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, code) in rows.flatten() {
                langs_by_book.entry(bid).or_default().push(code);
            }
        }
    }

    if let Ok(mut stmt) = conn.prepare("SELECT book, text FROM comments") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            for (bid, text) in rows.flatten() {
                comments_by_book.insert(bid, strip_html_quick(&text));
            }
        }
    }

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

    type RawBookRow = (
        i64,
        String,
        String,
        String,
        String,
        f64,
        String,
        String,
        String,
        bool,
        String,
    );
    let select_sql = "SELECT id, title, COALESCE(sort, title), COALESCE(timestamp, ''), COALESCE(pubdate, ''), \
                      COALESCE(series_index, 1.0), COALESCE(author_sort, ''), COALESCE(path, ''), \
                      COALESCE(uuid, ''), COALESCE(has_cover, 0), COALESCE(last_modified, '') FROM books";

    let mut raw_by_id: BTreeMap<i64, RawBookRow> = BTreeMap::new();
    let mut scan_hit_error = false;
    if let Ok(mut stmt) = conn.prepare(select_sql) {
        if let Ok(rows) = stmt.query_map([], |r| {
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
        }) {
            for r in rows {
                match r {
                    Ok(row) => {
                        raw_by_id.insert(row.0, row);
                    }
                    Err(e) => {
                        warnings.push(format!(
                            "Full scan of books hit a corrupt page after {} rows ({e}); attempting ID probe…",
                            raw_by_id.len()
                        ));
                        scan_hit_error = true;
                        break;
                    }
                }
            }
        }
    } else {
        scan_hit_error = true;
    }

    if scan_hit_error {
        let max_hint = raw_by_id
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .max(
                conn.query_row::<Option<i64>, _, _>("SELECT MAX(id) FROM books", [], |r| r.get(0))
                    .ok()
                    .flatten()
                    .unwrap_or(0),
            )
            .max(
                data_by_book
                    .keys()
                    .copied()
                    .max()
                    .unwrap_or(0),
            );
        if max_hint > 0 && max_hint <= 200_000 {
            if let Ok(mut by_id) = conn.prepare(&format!("{select_sql} WHERE id = ?1")) {
                for id in 1..=max_hint {
                    if raw_by_id.contains_key(&id) {
                        continue;
                    }
                    if let Ok(row) = by_id.query_row(params![id], |r| {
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
                    }) {
                        raw_by_id.insert(id, row);
                    }
                }
            }
        }
    }

    let mut books = Vec::with_capacity(raw_by_id.len());
    for (
        id,
        title,
        title_sort,
        timestamp,
        pubdate,
        series_index,
        author_sort,
        rel_path,
        book_uuid,
        has_cover,
        last_modified,
    ) in raw_by_id.into_values()
    {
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
            title,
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
            has_cover,
            cover_path,
            cover_hue: hue,
            cover_template: tpl,
            marked: false,
            on_device: false,
            pages: est_pages,
            uuid: if book_uuid.is_empty() {
                uuid::Uuid::new_v4().to_string()
            } else {
                book_uuid
            },
            rel_path,
            read_progress: 0.0,
            chapters: Vec::new(),
        });
    }
    books.sort_by(|a, b| b.id.cmp(&a.id));
    books
}

fn salvage_aux_data(conn: &Connection) -> SalvagedAuxData {
    let mut custom_columns = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, label, name, datatype, mark_for_delete, editable, display, is_multiple, normalized FROM custom_columns",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? != 0,
                r.get::<_, i64>(5)? != 0,
                r.get::<_, String>(6)?,
                r.get::<_, i64>(7)? != 0,
                r.get::<_, i64>(8)? != 0,
            ))
        }) {
            custom_columns.extend(rows.flatten());
        }
    }

    let mut preferences = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT key, val FROM preferences") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            preferences.extend(rows.flatten());
        }
    }

    let mut library_uuids = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT uuid FROM library_id") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            library_uuids.extend(rows.flatten());
        }
    }

    let mut annotations = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT book, format, user_type, user, timestamp, annot_id, annot_type, annot_data, searchable_text FROM annotations",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
            ))
        }) {
            annotations.extend(rows.flatten());
        }
    }

    SalvagedAuxData {
        custom_columns,
        preferences,
        library_uuids,
        annotations,
    }
}

fn write_fresh_db_with_books(
    out_db: &Path,
    books: &[Book],
    aux: Option<&SalvagedAuxData>,
) -> Result<(), String> {
    init_calibre_schema(out_db)?;
    let conn = Connection::open(out_db).map_err(|e| format!("Failed opening output DB: {e}"))?;
    let _ = conn.busy_timeout(std::time::Duration::from_secs(10));
    register_calibre_sqlite_functions(&conn);
    let _ = conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;");
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    for book in books {
        persist_book_in_tx(&tx, book)?;
    }

    if let Some(a) = aux {
        if !a.library_uuids.is_empty() {
            let _ = tx.execute("DELETE FROM library_id", []);
            for u in &a.library_uuids {
                let _ = tx.execute("INSERT OR IGNORE INTO library_id (uuid) VALUES (?1)", params![u]);
            }
        }
        for (id, label, name, datatype, mark_for_delete, editable, display, is_multiple, normalized) in
            &a.custom_columns
        {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO custom_columns (id, label, name, datatype, mark_for_delete, editable, display, is_multiple, normalized) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    label,
                    name,
                    datatype,
                    if *mark_for_delete { 1 } else { 0 },
                    if *editable { 1 } else { 0 },
                    display,
                    if *is_multiple { 1 } else { 0 },
                    if *normalized { 1 } else { 0 },
                ],
            );
        }
        for (k, v) in &a.preferences {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO preferences (key, val) VALUES (?1, ?2)",
                params![k, v],
            );
        }
        for (book, format, user_type, user, ts, annot_id, annot_type, annot_data, searchable_text) in
            &a.annotations
        {
            let _ = tx.execute(
                "INSERT OR IGNORE INTO annotations (book, format, user_type, user, timestamp, annot_id, annot_type, annot_data, searchable_text) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![book, format, user_type, user, ts, annot_id, annot_type, annot_data, searchable_text],
            );
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    let check = conn
        .query_row::<String, _, _>("PRAGMA integrity_check(50);", [], |r| r.get(0))
        .map_err(|e| format!("Rebuilt DB integrity_check failed: {e}"))?;
    if !check.eq_ignore_ascii_case("ok") {
        return Err(format!(
            "Rebuilt database failed integrity verification: {check}"
        ));
    }
    Ok(())
}

#[allow(dead_code)]
/// Safely repair or rebuild a Calibre SQLite library (`metadata.db`).
/// Compatibility wrapper without progress callback or cancel token.
pub fn repair_calibre_library(
    dir: &Path,
    mode: LibraryRepairMode,
) -> Result<LibraryRepairReport, String> {
    repair_calibre_library_with_progress(dir, mode, None, None)
}

/// Cloud/rclone-safe multi-tier SQLite repair & recovery pipeline:
/// 1. Stage `metadata.db` locally once and create both local and in-library backups.
/// 2. Run deep diagnostics (`diagnose_staged_db`) to identify exact corruption type.
/// 3. In `SafeRepairOrRebuild` mode:
///    - Tier 1A: fast local `REINDEX` + `VACUUM INTO` (preserves all Calibre tables & settings).
///    - Tier 1B: resilient row-by-row SQLite salvage into a clean DB.
///    - Tier 2: fast 6-thread parallel `metadata.opf` / folder rebuild if SQLite is unrecoverable.
/// 4. Verify integrity + atomically replace `metadata.db` (size + magic header verified) + reload.
pub fn repair_calibre_library_with_progress(
    dir: &Path,
    mode: LibraryRepairMode,
    cancel: Option<&Arc<AtomicBool>>,
    on_progress: Option<&(dyn Fn(RepairProgress) + Send + Sync)>,
) -> Result<LibraryRepairReport, String> {
    let started = Instant::now();
    if !dir.exists() || !dir.is_dir() {
        return Err(format!("Library folder does not exist: {}", dir.display()));
    }

    let db_path = dir.join("metadata.db");
    let mut warnings = Vec::new();
    let mut opf_files_used = 0usize;

    // Phase 1: Stage existing metadata.db locally & save backups (both local SSD & library folder)
    emit_progress(
        on_progress,
        "Staging & backing up metadata.db",
        format!("Copying metadata.db locally from {}…", dir.display()),
        0,
        0,
        0,
        0,
    );

    let staged_pair = if db_path.exists() {
        Some(stage_db_to_local(dir)?)
    } else {
        None
    };

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let mut local_backup_path = None;
    let mut backup_path = None;

    if let Some((_, ref staged_db, _)) = staged_pair {
        if let Some(local_bak_dir) = local_backup_dir_for(dir) {
            let lbak = local_bak_dir.join(format!("metadata.db.bak-{stamp}"));
            match std::fs::copy(staged_db, &lbak) {
                Ok(_) => local_backup_path = Some(lbak),
                Err(e) => warnings.push(format!("Could not write local SSD backup: {e}")),
            }
        }
        let remote_bak = dir.join(format!("metadata.db.bak-{stamp}"));
        match stream_copy_and_sync(staged_db, &remote_bak) {
            Ok(_) => backup_path = Some(remote_bak),
            Err(e) => {
                warnings.push(format!(
                    "Could not write backup inside library folder ({e}); using local backup."
                ));
                backup_path = local_backup_path.clone();
            }
        }
    }

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    // Phase 2: Deep diagnostics on the locally staged DB
    emit_progress(
        on_progress,
        "Diagnosing SQLite database",
        "Running PRAGMA integrity_check(50) & checking table readability…",
        0,
        0,
        0,
        0,
    );

    let diagnostics_before = if let Some((_, ref staged_db, ref sidecars)) = staged_pair {
        diagnose_staged_db(staged_db, &db_path, sidecars.clone())
    } else {
        DatabaseDiagnostics {
            db_path: db_path.clone(),
            db_exists: false,
            file_size_bytes: 0,
            has_valid_header: false,
            sidecars_present: Vec::new(),
            journal_mode: String::new(),
            user_version: 0,
            integrity_ok: false,
            integrity_errors: vec!["metadata.db not found".to_owned()],
            corruption_kind: CorruptionKind::Missing,
            table_counts: Vec::new(),
            human_summary: "No metadata.db found in library folder.".to_owned(),
            recommended_action: "Rebuild from metadata.opf files & folders.".to_owned(),
        }
    };
    let integrity_before = diagnostics_before.concise_status();
    let has_valid_header = diagnostics_before.has_valid_header;

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    // Phase 3: Multi-tier recovery into a clean local staging DB
    let out_stage = TempDirGuard::new("ferrishelves_repair_out")?;
    let out_db = out_stage.path().join("metadata.db");
    let mut strategy_used = String::new();
    let mut built = false;

    if mode == LibraryRepairMode::SafeRepairOrRebuild && has_valid_header {
        if let Some((_, ref staged_db, _)) = staged_pair {
            // Tier 1A: Fast local REINDEX + VACUUM INTO
            emit_progress(
                on_progress,
                "Repairing SQLite indexes",
                "Trying fast local REINDEX + VACUUM INTO (preserves all Calibre tables & settings)…",
                0,
                0,
                0,
                0,
            );
            match try_tier1a_reindex_vacuum_into(staged_db, &out_db) {
                Ok(cnt) => {
                    strategy_used = "Fast local SQLite REINDEX + VACUUM INTO (all Calibre tables, custom columns & settings preserved)".to_owned();
                    built = true;
                    emit_progress(
                        on_progress,
                        "Repairing SQLite indexes",
                        format!("Compacted & verified {cnt} books cleanly."),
                        cnt,
                        cnt,
                        cnt,
                        0,
                    );
                }
                Err(e) => {
                    warnings.push(format!("Fast REINDEX/VACUUM INTO skipped ({e}); trying row-by-row salvage."));
                }
            }

            if !built && !is_cancelled(cancel) {
                // Tier 1B: Resilient row-by-row SQLite salvage
                emit_progress(
                    on_progress,
                    "Salvaging SQLite rows",
                    "Reading surviving rows table-by-table into a fresh database…",
                    0,
                    0,
                    0,
                    0,
                );
                let salvaged_conn = open_staged_sqlite_readonly(staged_db)
                    .or_else(|_| open_immutable_sqlite(staged_db).map_err(|e| e.to_string()));
                if let Ok(conn) = salvaged_conn {
                    let books = salvage_books_resilient(&conn, dir, &mut warnings);
                    let aux = salvage_aux_data(&conn);
                    drop(conn);
                    if !books.is_empty() {
                        if let Err(e) = write_fresh_db_with_books(&out_db, &books, Some(&aux)) {
                            warnings.push(format!("Row-by-row salvage write failed ({e}); falling back to OPF rebuild."));
                        } else {
                            strategy_used = format!(
                                "Resilient row-by-row SQLite salvage into fresh metadata.db ({} books)",
                                books.len()
                            );
                            built = true;
                        }
                    } else {
                        warnings.push("No book rows could be salvaged from SQLite; falling back to parallel OPF rebuild.".to_owned());
                    }
                }
            }
        }
    }

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    if !built {
        // Tier 2: Fast parallel OPF & folder rebuild
        let scan = scan_library_directory_for_orphans_with_progress(
            dir,
            &[],
            1,
            true,
            cancel,
            on_progress,
        )?;
        opf_files_used = scan.orphan_books.iter().filter(|c| c.has_opf).count();
        let recovered: Vec<Book> = scan.orphan_books.into_iter().map(|c| c.book).collect();
        let n_rec = recovered.len();

        emit_progress(
            on_progress,
            "Building clean SQLite database",
            format!("Writing {n_rec} recovered book(s) into fresh metadata.db…"),
            0,
            n_rec,
            n_rec,
            opf_files_used,
        );

        write_fresh_db_with_books(&out_db, &recovered, None)?;
        strategy_used = "Fast parallel rebuild from metadata.opf files & book folders".to_owned();
    }

    if is_cancelled(cancel) {
        return Err("Operation cancelled by user.".to_owned());
    }

    // Verify clean output DB integrity one final time before touching the destination
    let integrity_after = {
        let verify = open_immutable_sqlite(&out_db)
            .map_err(|e| format!("Failed opening rebuilt DB for final verification: {e}"))?;
        let mut stmt = verify
            .prepare("PRAGMA integrity_check(50);")
            .map_err(|e| format!("Final integrity_check prepare failed: {e}"))?;
        let rows: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Final integrity_check query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        if rows.len() == 1 && rows[0].eq_ignore_ascii_case("ok") {
            "ok".to_owned()
        } else {
            return Err(format!(
                "Rebuilt database failed integrity verification: {}",
                rows.join("; ")
            ));
        }
    };

    // Phase 4: Verified atomic replacement (serialized under DB_WRITE_LOCK)
    emit_progress(
        on_progress,
        "Replacing metadata.db atomically",
        "Streaming verified clean DB, removing stale sidecars, and verifying size + header…",
        1,
        1,
        0,
        opf_files_used,
    );

    {
        let _guard = DB_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        atomic_replace_db(&out_db, dir)?;
    }

    // Build snapshot directly from the freshly replaced library to confirm end-to-end readability
    let snapshot = open_calibre_library(dir)?;
    let books_recovered = snapshot.books.len();
    let elapsed_ms = started.elapsed().as_millis() as u64;

    Ok(LibraryRepairReport {
        root_dir: dir.to_path_buf(),
        backup_path,
        local_backup_path,
        diagnostics_before: Some(diagnostics_before),
        integrity_before,
        integrity_after,
        strategy_used,
        books_recovered,
        opf_files_used,
        warnings,
        elapsed_ms,
        snapshot,
    })
}
