pub mod book_details;
pub mod covers;
pub mod dialogs;
pub mod editor;
pub mod library_views;
pub mod reader;
pub mod start_screen;
pub mod tag_browser;

use crate::db::{
    check_library_integrity, create_calibre_library, default_starter_library,
    delete_books_batch_from_sqlite, open_calibre_library, persist_books_batch_to_sqlite,
    repair_calibre_library_with_progress, scan_library_directory_for_orphans_with_progress,
    strip_html_quick, LibraryRepairMode, LibraryRepairReport, LibraryRescanReport, LibrarySnapshot,
    RepairProgress,
};
use crate::ebook::{
    convert_book, ensure_book_chapters_for_format, import_book_file, load_editor_files,
    polish_book, resolve_book_format_paths,
};
use crate::icons::{paint_animated_icon, studio_tool_button, Icon};
use crate::model::{
    Annotation, AppPreferences, BackgroundJob, Book, CategoryNote, Chapter, CoverTemplate,
    CustomColumn, NewsFeed, SavedSearch, SortColumn, TrashEntry, TriFilter, ViewMode,
    VirtualLibrary, WorkspaceMode, BOOK_EXTENSIONS,
};
use crate::recent::{
    load_recent_libraries, save_recent_libraries, upsert_recent_library, RecentLibrary,
};
use crate::search::{matches_query, matches_tag_filters};
use crate::server::ContentServer;
use crate::theme::{apply_artcraft_theme, install_fonts, ArtCraftPalette, RADIUS};
use crate::ui::book_details::show_book_details;
use crate::ui::covers::CoverTextureCache;
use crate::ui::dialogs::{show_active_dialog, ActiveDialog, DialogOutcome, DialogState};
use crate::ui::editor::{show_editor_workspace, BookEditorState, EditorCommand, EditorTab};
use crate::ui::library_views::show_library_workspace;
use crate::ui::reader::{show_reader_panels, ReaderCommand, ReaderState};
use crate::ui::start_screen::show_start_screen;
use crate::ui::tag_browser::{show_tag_browser, TagBrowserCache};
use chrono::Local;
use egui::{pos2, vec2, Color32, Context, FontId, Key, RichText, Sense, Stroke, ViewportCommand};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

enum RepairEvent {
    Progress(RepairProgress),
    Done(Result<LibraryRepairReport, String>),
}

enum RescanEvent {
    Progress(RepairProgress),
    Done(Result<LibraryRescanReport, String>),
}

enum DbWriteOp {
    Persist(PathBuf, Vec<Book>, String),
    Delete(PathBuf, Vec<i64>, String),
}

struct ConversionJobResult {
    book_id: i64,
    book_title: String,
    target_format: String,
    result: Result<(crate::model::BookFormat, Vec<Chapter>), String>,
}

struct BookOpenJobResult {
    book_id: i64,
    preferred_format: Option<String>,
    chapter_idx: usize,
    updated_formats: Vec<crate::model::BookFormat>,
    chapters: Vec<Chapter>,
    reader_state: ReaderState,
}

pub struct FerriShelvesApp {
    library_name: String,
    library_path: Option<PathBuf>,
    books: Vec<Book>,
    custom_columns: Vec<CustomColumn>,
    virtual_libraries: Vec<VirtualLibrary>,
    active_vl: Option<String>,
    saved_searches: Vec<SavedSearch>,
    annotations: Vec<Annotation>,
    category_notes: Vec<CategoryNote>,
    news_feeds: Vec<NewsFeed>,
    trash: Vec<TrashEntry>,
    jobs: Vec<BackgroundJob>,

    // Navigation & selection
    workspace: WorkspaceMode,
    has_opened_workspace: bool,
    recent_libraries: Vec<RecentLibrary>,
    view_mode: ViewMode,
    sort_col: SortColumn,
    sort_asc: bool,
    search_query: String,
    tag_filter_input: String,
    tag_filters: BTreeMap<(String, String), TriFilter>,
    selected_ids: HashSet<i64>,
    primary_selected: Option<i64>,

    // Sub-workspaces & dialogs
    reader_state: Option<ReaderState>,
    editor_state: Option<BookEditorState>,
    dialog: DialogState,
    prefs: AppPreferences,
    cover_cache: CoverTextureCache,
    tag_browser_cache: TagBrowserCache,
    library_revision: u64,
    server: ContentServer,

    // Feedback & async jobs
    egui_ctx: Context,
    window_maximized: bool,
    toast_msg: String,
    active_conversion_label: Option<String>,
    conversion_rx: Option<Receiver<ConversionJobResult>>,
    rescan_rx: Option<Receiver<RescanEvent>>,
    rescan_cancel: Option<Arc<AtomicBool>>,
    repair_rx: Option<Receiver<RepairEvent>>,
    repair_cancel: Option<Arc<AtomicBool>>,
    integrity_rx: Option<Receiver<Vec<String>>>,
    db_write_tx: Sender<DbWriteOp>,
    db_write_res_rx: Receiver<Result<String, String>>,
    pending_db_writes: usize,
    library_load_rx: Option<Receiver<(PathBuf, Result<LibrarySnapshot, String>)>>,
    library_load_error: Option<(PathBuf, String)>,
    book_open_rx: Option<Receiver<BookOpenJobResult>>,
    busy_banner: Option<String>,

    // Screenshot automation mode (--screenshot <file.png>)
    screenshot_path: Option<PathBuf>,
    screenshot_frames: u32,
    screenshot_requested: bool,
    screenshot_saved: bool,
    screenshot_result: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
}

impl FerriShelvesApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_library: Option<PathBuf>,
        screenshot_path: Option<PathBuf>,
        start_in_reader: bool,
        start_on_welcome: bool,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        let prefs = AppPreferences::default();
        apply_artcraft_theme(&cc.egui_ctx, prefs.dark_mode);

        let snap = initial_library
            .as_deref()
            .and_then(|p| open_calibre_library(p).ok())
            .unwrap_or_else(default_starter_library);

        let first_id = snap.books.first().map(|b| b.id);
        let mut selected_ids = HashSet::new();
        if let Some(id) = first_id {
            selected_ids.insert(id);
        }

        let recent_libraries = load_recent_libraries();
        let initial_workspace = if start_on_welcome {
            WorkspaceMode::Start
        } else {
            WorkspaceMode::Library
        };

        let port = prefs.server_port;
        let (db_write_tx, db_write_rx) = mpsc::channel::<DbWriteOp>();
        let (db_write_res_tx, db_write_res_rx) = mpsc::channel::<Result<String, String>>();
        let db_wake = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            while let Ok(op) = db_write_rx.recv() {
                let res = match op {
                    DbWriteOp::Persist(dir, books, label) => {
                        persist_books_batch_to_sqlite(&dir, &books).map(|()| label)
                    }
                    DbWriteOp::Delete(dir, ids, label) => {
                        delete_books_batch_from_sqlite(&dir, &ids).map(|()| label)
                    }
                };
                let _ = db_write_res_tx.send(res);
                db_wake.request_repaint();
            }
        });

        let mut app = Self {
            library_name: snap.name,
            library_path: snap.path,
            books: snap.books,
            custom_columns: snap.custom_columns,
            virtual_libraries: snap.virtual_libraries,
            active_vl: None,
            saved_searches: snap.saved_searches,
            annotations: snap.annotations,
            category_notes: snap.category_notes,
            news_feeds: snap.news_feeds,
            trash: Vec::new(),
            jobs: Vec::new(),
            workspace: initial_workspace,
            has_opened_workspace: !start_on_welcome,
            recent_libraries,
            view_mode: ViewMode::Table,
            sort_col: SortColumn::Id,
            sort_asc: true,
            search_query: String::new(),
            tag_filter_input: String::new(),
            tag_filters: BTreeMap::new(),
            selected_ids,
            primary_selected: first_id,
            reader_state: None,
            editor_state: None,
            dialog: DialogState::default(),
            prefs,
            cover_cache: CoverTextureCache::default(),
            tag_browser_cache: TagBrowserCache::default(),
            library_revision: 1,
            server: ContentServer::new(port),
            egui_ctx: cc.egui_ctx.clone(),
            window_maximized: false,
            toast_msg: "Ready — Open a Calibre library or explore the studio sample".to_owned(),
            active_conversion_label: None,
            conversion_rx: None,
            rescan_rx: None,
            rescan_cancel: None,
            repair_rx: None,
            repair_cancel: None,
            integrity_rx: None,
            db_write_tx,
            db_write_res_rx,
            pending_db_writes: 0,
            library_load_rx: None,
            library_load_error: None,
            book_open_rx: None,
            busy_banner: None,
            screenshot_path,
            screenshot_frames: 0,
            screenshot_requested: false,
            screenshot_saved: false,
            screenshot_result: std::sync::Arc::new(std::sync::Mutex::new(None)),
        };
        if app.library_path.is_some() {
            app.record_recent_library();
        }
        if start_in_reader {
            if let Some(id) = first_id {
                app.open_reader_for(id, None, 0);
            }
        }
        app
    }

    fn record_recent_library(&mut self) {
        let Some(dir) = self.library_path.clone() else {
            return;
        };
        upsert_recent_library(
            &mut self.recent_libraries,
            self.library_name.clone(),
            dir,
            self.books.len(),
        );
        if self.screenshot_path.is_none() {
            save_recent_libraries(&self.recent_libraries);
        }
    }

    fn open_library_picker(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Open Calibre Library Folder")
            .pick_folder()
        {
            self.start_async_library_load(dir);
        }
    }

    fn create_library_picker(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("Choose Folder for New Calibre Library")
            .pick_folder()
        {
            self.create_library_at(dir);
        }
    }

    fn create_library_at(&mut self, dir: PathBuf) {
        match create_calibre_library(&dir) {
            Ok(snap) => {
                self.library_load_error = None;
                self.library_name = snap.name;
                self.library_path = snap.path;
                self.books = snap.books;
                self.custom_columns = snap.custom_columns;
                self.virtual_libraries = snap.virtual_libraries;
                self.saved_searches = snap.saved_searches;
                self.active_vl = None;
                self.tag_filters.clear();
                self.selected_ids.clear();
                self.primary_selected = None;
                self.workspace = WorkspaceMode::Library;
                self.has_opened_workspace = true;
                self.bump_library_revision();
                self.server.update_snapshot(&self.books);
                self.record_recent_library();
                self.notify(format!("Created new Calibre SQLite library at {}", dir.display()));
                self.egui_ctx.request_repaint();
            }
            Err(e) => {
                self.library_load_error = Some((dir, e.clone()));
                self.notify(e);
            }
        }
    }

    fn next_book_id(&self) -> i64 {
        self.books.iter().map(|b| b.id).max().unwrap_or(0) + 1
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast_msg = msg.into();
    }

    fn log_job(&mut self, title: impl Into<String>, status: impl Into<String>, log: impl Into<String>) {
        let id = self.jobs.len() + 1;
        self.jobs.push(BackgroundJob {
            id,
            title: title.into(),
            status: status.into(),
            progress: 1.0,
            log: log.into(),
            completed: true,
        });
    }

    fn add_books_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("E-books", BOOK_EXTENSIONS)
            .pick_files()
        {
            self.import_paths(&files);
        }
    }

    fn enqueue_db_persist(&mut self, books: Vec<Book>, label: impl Into<String>) {
        let Some(dir) = self.library_path.clone() else {
            return;
        };
        if books.is_empty() {
            return;
        }
        self.pending_db_writes += 1;
        let _ = self.db_write_tx.send(DbWriteOp::Persist(dir, books, label.into()));
        self.egui_ctx.request_repaint();
    }

    fn enqueue_db_delete(&mut self, ids: Vec<i64>, label: impl Into<String>) {
        let Some(dir) = self.library_path.clone() else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        self.pending_db_writes += 1;
        let _ = self.db_write_tx.send(DbWriteOp::Delete(dir, ids, label.into()));
        self.egui_ctx.request_repaint();
    }

    fn import_paths(&mut self, paths: &[PathBuf]) {
        let mut added = 0usize;
        let mut last_id = None;
        let mut to_persist: Vec<Book> = Vec::new();
        for p in paths {
            let next_id = self.next_book_id();
            match import_book_file(p, next_id, self.library_path.as_deref()) {
                Ok(book) => {
                    let bid = book.id;
                    if self.library_path.is_some() {
                        to_persist.push(book.clone());
                    }
                    self.books.insert(0, book);
                    last_id = Some(bid);
                    added += 1;
                }
                Err(e) => {
                    self.notify(format!("Import error: {e}"));
                }
            }
        }
        if added > 0 {
            if !to_persist.is_empty() {
                self.enqueue_db_persist(
                    to_persist,
                    format!("Saved {added} imported book(s) to metadata.db."),
                );
            }
            if let Some(id) = last_id {
                self.select_single(id);
            }
            self.bump_library_revision();
            self.server.update_snapshot(&self.books);
            self.record_recent_library();
            self.notify(format!("Imported {added} book(s) into library."));
            self.log_job("Add Books", "Done", format!("Imported {added} file(s)."));
        }
    }

    fn select_single(&mut self, id: i64) {
        self.selected_ids.clear();
        self.selected_ids.insert(id);
        self.primary_selected = Some(id);
    }

    fn bump_library_revision(&mut self) {
        self.library_revision = self.library_revision.wrapping_add(1).max(1);
    }

    fn open_reader_for(
        &mut self,
        book_id: i64,
        preferred_format: Option<&str>,
        chapter_idx: usize,
    ) {
        let Some(book) = self.books.iter().find(|b| b.id == book_id).cloned() else {
            return;
        };

        // Fast path: already loaded in memory with no disk I/O needed (e.g. demo or previously opened text book)
        let has_disk_file = book
            .formats
            .iter()
            .any(|f| f.path.is_some());
        if !has_disk_file && !book.chapters.is_empty() {
            self.reader_state = Some(ReaderState::new_for_book(&book, preferred_format, chapter_idx));
            self.workspace = WorkspaceMode::Reader;
            return;
        }

        // Background async load so remote OneDrive / large PDF / EPUB / MOBI files show loading cursor & banner immediately
        let title = book.title.clone();
        let pref_owned = preferred_format.map(|s| s.to_owned());
        let fmt_label = pref_owned
            .as_deref()
            .or_else(|| book.formats.first().map(|f| f.format.as_str()))
            .unwrap_or("BOOK")
            .to_uppercase();
        let (tx, rx) = mpsc::channel();
        self.book_open_rx = Some(rx);
        let msg = format!("Opening '{title}' [{fmt_label}]…");
        self.busy_banner = Some(msg.clone());
        self.notify(msg);

        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();
        std::thread::spawn(move || {
            let mut b = book;
            resolve_book_format_paths(&mut b);
            ensure_book_chapters_for_format(&mut b, pref_owned.as_deref());
            let rs = ReaderState::new_for_book(&b, pref_owned.as_deref(), chapter_idx);
            let _ = tx.send(BookOpenJobResult {
                book_id,
                preferred_format: pref_owned,
                chapter_idx,
                updated_formats: b.formats,
                chapters: b.chapters,
                reader_state: rs,
            });
            wake.request_repaint();
        });
    }

    fn poll_background_book_open(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.book_open_rx {
            if let Ok(res) = rx.try_recv() {
                done = Some(res);
            } else {
                ctx.request_repaint();
            }
        }
        if let Some(res) = done {
            self.book_open_rx = None;
            self.busy_banner = None;
            let _ = (&res.preferred_format, res.chapter_idx);
            if let Some(book) = self.books.iter_mut().find(|b| b.id == res.book_id) {
                book.formats = res.updated_formats;
                book.chapters = res.chapters;
            }
            self.reader_state = Some(res.reader_state);
            self.workspace = WorkspaceMode::Reader;
        }
    }

    fn is_busy(&self) -> bool {
        self.book_open_rx.is_some()
            || self.library_load_rx.is_some()
            || self.conversion_rx.is_some()
            || self.rescan_rx.is_some()
            || self.repair_rx.is_some()
            || self.integrity_rx.is_some()
            || self.pending_db_writes > 0
    }

    fn open_convert_dialog_for(&mut self, book_id: i64) {
        if let Some(book) = self.books.iter().find(|b| b.id == book_id).cloned() {
            self.dialog.open_convert_for(&book);
        }
    }

    fn open_editor_for(&mut self, book_id: i64, tab: EditorTab) {
        if let Some(book) = self.books.iter_mut().find(|b| b.id == book_id) {
            let files = load_editor_files(book);
            self.editor_state = Some(BookEditorState::new(book_id, files, tab));
            self.workspace = WorkspaceMode::Editor;
        }
    }

    fn remove_selected_books(&mut self, explicit_id: Option<i64>) {
        let targets: HashSet<i64> = if let Some(id) = explicit_id {
            if self.selected_ids.contains(&id) {
                self.selected_ids.clone()
            } else {
                HashSet::from([id])
            }
        } else if !self.selected_ids.is_empty() {
            self.selected_ids.clone()
        } else if let Some(id) = self.primary_selected {
            HashSet::from([id])
        } else {
            return;
        };

        let now = Local::now().format("%Y-%m-%d %H:%M").to_string();
        let mut removed = 0usize;
        let mut deleted_ids: Vec<i64> = Vec::new();
        let mut kept = Vec::with_capacity(self.books.len());
        for b in self.books.drain(..) {
            if targets.contains(&b.id) {
                deleted_ids.push(b.id);
                self.trash.push(TrashEntry {
                    book: b,
                    deleted_at: now.clone(),
                });
                removed += 1;
            } else {
                kept.push(b);
            }
        }
        self.books = kept;
        if !deleted_ids.is_empty() && self.library_path.is_some() {
            self.enqueue_db_delete(
                deleted_ids,
                format!("Removed {removed} book(s) from metadata.db."),
            );
        }
        self.selected_ids.clear();
        self.primary_selected = self.books.first().map(|b| b.id);
        if let Some(id) = self.primary_selected {
            self.selected_ids.insert(id);
        }
        self.bump_library_revision();
        self.server.update_snapshot(&self.books);
        self.notify(format!(
            "Moved {removed} book(s) to Trash (Library -> Restore Deleted Books)."
        ));
    }

    fn run_conversion(&mut self, book_id: i64, opts: crate::model::ConversionOptions) {
        let out_dir = self
            .library_path
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("ferrishelves_converted"));

        let Some(mut book_clone) = self.books.iter().find(|b| b.id == book_id).cloned() else {
            return;
        };

        let title = book_clone.title.clone();
        let target_format = opts.output_format.to_ascii_uppercase();
        let book_dir = if book_clone.rel_path.trim().is_empty() {
            out_dir.join(format!("book_{book_id}"))
        } else {
            out_dir.join(&book_clone.rel_path)
        };

        let (tx, rx) = mpsc::channel();
        self.active_conversion_label = Some(format!("Converting '{title}' → {target_format}…"));
        self.conversion_rx = Some(rx);
        self.notify(format!("Converting '{title}' to {target_format} in background…"));

        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();
        std::thread::spawn(move || {
            let safe_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let fmt = convert_book(&mut book_clone, &opts, &book_dir)?;
                Ok::<_, String>((fmt, book_clone.chapters))
            }));
            let final_res = match safe_res {
                Ok(inner) => inner,
                Err(_) => Err("Conversion aborted cleanly after encountering malformed document data.".to_owned()),
            };
            let _ = tx.send(ConversionJobResult {
                book_id,
                book_title: title,
                target_format,
                result: final_res,
            });
            wake.request_repaint();
        });
    }

    fn poll_background_conversion(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.conversion_rx {
            if let Ok(msg) = rx.try_recv() {
                done = Some(msg);
            } else {
                ctx.request_repaint();
            }
        }
        if let Some(msg) = done {
            self.conversion_rx = None;
            self.active_conversion_label = None;
            match msg.result {
                Ok((fmt, chapters)) => {
                    let sz = Book::format_size_human(fmt.size_bytes);
                    let fname = fmt.filename.clone();
                    let mut converted_book: Option<Book> = None;
                    if let Some(book) = self.books.iter_mut().find(|b| b.id == msg.book_id) {
                        if !chapters.is_empty() {
                            book.chapters = chapters;
                        }
                        if let Some(existing) = book
                            .formats
                            .iter_mut()
                            .find(|f| f.format.eq_ignore_ascii_case(&fmt.format))
                        {
                            *existing = fmt;
                        } else {
                            book.formats.push(fmt);
                        }
                        if self.library_path.is_some() {
                            converted_book = Some(book.clone());
                        }
                    }
                    if let Some(b) = converted_book {
                        self.enqueue_db_persist(
                            vec![b],
                            format!("Saved converted {} format to metadata.db.", msg.target_format),
                        );
                    }
                    self.server.update_snapshot(&self.books);
                    self.notify(format!(
                        "Converted '{}' → {} ({sz}).",
                        msg.book_title, msg.target_format
                    ));
                    self.log_job(
                        format!("Convert to {}", msg.target_format),
                        "Completed",
                        format!("'{}' → {fname} ({sz})", msg.book_title),
                    );
                }
                Err(e) => {
                    self.notify(format!("Conversion error: {e}"));
                    self.log_job(
                        format!("Convert to {}", msg.target_format),
                        "Failed",
                        format!("'{}': {e}", msg.book_title),
                    );
                }
            }
        }
    }

    fn start_library_rescan(&mut self, override_dir: Option<PathBuf>) {
        let Some(dir) = override_dir.or_else(|| self.library_path.clone()) else {
            self.dialog.active = ActiveDialog::RescanLibrary;
            self.notify("Choose a library folder to scan for unindexed books.");
            return;
        };

        let existing_snapshot = self.books.clone();
        let next_id = self.next_book_id();
        let (tx, rx) = mpsc::channel::<RescanEvent>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);

        self.dialog.active = ActiveDialog::RescanLibrary;
        self.dialog.rescan_in_progress = true;
        self.dialog.rescan_progress = None;
        self.dialog.rescan_report = None;
        self.rescan_rx = Some(rx);
        self.rescan_cancel = Some(cancel);
        self.active_conversion_label = Some(format!(
            "Scanning {} for unindexed books…",
            dir.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("library")
        ));
        self.notify(format!("Scanning {} for unindexed books…", dir.display()));

        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();
        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let wake_prog = wake.clone();
            let on_prog = move |p: RepairProgress| {
                let _ = tx_prog.send(RescanEvent::Progress(p));
                wake_prog.request_repaint();
            };
            let res = scan_library_directory_for_orphans_with_progress(
                &dir,
                &existing_snapshot,
                next_id,
                false,
                Some(&cancel_worker),
                Some(&on_prog),
            );
            let _ = tx.send(RescanEvent::Done(res));
            wake.request_repaint();
        });
    }

    fn poll_background_rescan(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.rescan_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    RescanEvent::Progress(p) => {
                        self.active_conversion_label = Some(format!(
                            "{}: {}",
                            p.phase, p.detail
                        ));
                        self.dialog.rescan_progress = Some(p);
                    }
                    RescanEvent::Done(res) => {
                        done = Some(res);
                        break;
                    }
                }
            }
            if done.is_none() {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
        if let Some(res) = done {
            self.rescan_rx = None;
            self.rescan_cancel = None;
            self.dialog.rescan_in_progress = false;
            self.dialog.rescan_progress = None;
            if self.conversion_rx.is_none()
                && self.pending_db_writes == 0
                && self.library_load_rx.is_none()
                && self.repair_rx.is_none()
                && self.integrity_rx.is_none()
            {
                self.active_conversion_label = None;
            }
            match res {
                Ok(rep) => {
                    let n_books = rep.orphan_books.len();
                    let n_extras = rep.extra_formats.len();
                    let dirs = rep.scanned_dirs;
                    self.dialog.rescan_report = Some(rep);
                    self.notify(format!(
                        "Scan complete ({dirs} folders): {n_books} unindexed book(s), {n_extras} extra format(s)."
                    ));
                }
                Err(e) => {
                    self.notify(format!("Rescan stopped: {e}"));
                }
            }
        }
    }

    fn commit_rescan_import(&mut self) {
        let Some(rep) = self.dialog.rescan_report.take() else {
            return;
        };

        let mut imported_books = 0usize;
        let mut added_formats = 0usize;
        let mut first_new_id = None;
        let mut to_persist: Vec<Book> = Vec::new();
        let mut next_id = self.next_book_id();

        for mut cand in rep.orphan_books {
            if !cand.selected {
                continue;
            }
            let bid = next_id;
            next_id += 1;
            cand.book.id = bid;
            if first_new_id.is_none() {
                first_new_id = Some(bid);
            }
            if self.library_path.is_some() {
                to_persist.push(cand.book.clone());
            }
            self.books.push(cand.book);
            imported_books += 1;
        }

        for extra in rep.extra_formats {
            if !extra.selected {
                continue;
            }
            if let Some(book) = self
                .books
                .iter_mut()
                .find(|b| b.id == extra.existing_book_id)
            {
                if !book
                    .formats
                    .iter()
                    .any(|f| f.format.eq_ignore_ascii_case(&extra.format.format))
                {
                    book.formats.push(extra.format);
                    if self.library_path.is_some() {
                        to_persist.push(book.clone());
                    }
                    added_formats += 1;
                }
            }
        }

        if let Some(id) = first_new_id {
            self.select_single(id);
        }
        self.bump_library_revision();
        self.server.update_snapshot(&self.books);
        self.record_recent_library();
        self.dialog.active = ActiveDialog::None;

        if self.library_path.is_some() && !to_persist.is_empty() {
            let count = to_persist.len();
            self.enqueue_db_persist(
                to_persist,
                format!("Saved {count} book(s) to metadata.db in 1 atomic batch."),
            );
        }

        let summary = format!(
            "Added {imported_books} missing book(s) and {added_formats} extra format(s) to library."
        );
        self.notify(summary.clone());
        self.log_job("Rescan Library Folder", "Completed", summary);
    }

    fn poll_background_db_persist(&mut self, ctx: &Context) {
        while let Ok(res) = self.db_write_res_rx.try_recv() {
            self.pending_db_writes = self.pending_db_writes.saturating_sub(1);
            match res {
                Ok(msg) => {
                    self.notify(msg);
                }
                Err(e) => {
                    self.notify(format!("Database save warning: {e}"));
                    self.log_job("Database Write", "Failed", e);
                }
            }
        }
        if self.pending_db_writes > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }

    fn start_integrity_check(&mut self) {
        if self.integrity_rx.is_some() {
            return;
        }
        let dir_opt = self.library_path.clone();
        let books_snapshot = self.books.clone();
        let (tx, rx) = mpsc::channel();
        self.integrity_rx = Some(rx);
        self.dialog.integrity_in_progress = true;
        self.dialog.active = ActiveDialog::LibraryMaintenance;
        self.dialog.maintenance_report = vec![
            "Analyzing metadata.db locally (read-only, safe for OneDrive/rclone)…".to_owned(),
        ];
        self.active_conversion_label = Some("Checking SQLite library integrity…".to_owned());
        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();
        std::thread::spawn(move || {
            let lines = check_library_integrity(dir_opt.as_deref(), &books_snapshot);
            let _ = tx.send(lines);
            wake.request_repaint();
        });
    }

    fn poll_background_integrity(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.integrity_rx {
            if let Ok(lines) = rx.try_recv() {
                done = Some(lines);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
        if let Some(lines) = done {
            self.integrity_rx = None;
            self.dialog.integrity_in_progress = false;
            if self.conversion_rx.is_none()
                && self.pending_db_writes == 0
                && self.library_load_rx.is_none()
                && self.repair_rx.is_none()
                && self.rescan_rx.is_none()
            {
                self.active_conversion_label = None;
            }
            self.dialog.maintenance_report = lines;
            ctx.request_repaint();
        }
    }

    fn start_async_library_load(&mut self, dir: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.library_load_rx = Some(rx);
        self.library_load_error = None;
        self.active_conversion_label = Some(format!(
            "Reading metadata.db from {}…",
            dir.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("library")
        ));
        self.notify(format!("Loading metadata.db from {}…", dir.display()));
        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();
        std::thread::spawn(move || {
            let res = open_calibre_library(&dir);
            let _ = tx.send((dir, res));
            wake.request_repaint();
        });
    }

    fn start_library_repair(&mut self, override_dir: Option<PathBuf>, mode: LibraryRepairMode) {
        let Some(dir) = override_dir.or_else(|| self.library_path.clone()) else {
            self.dialog.active = ActiveDialog::LibraryMaintenance;
            self.notify("Choose a library folder to repair in Library Maintenance.");
            return;
        };

        let (tx, rx) = mpsc::channel::<RepairEvent>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);

        self.repair_rx = Some(rx);
        self.repair_cancel = Some(cancel);
        self.library_load_error = None;
        self.dialog.active = ActiveDialog::LibraryMaintenance;
        self.dialog.repair_in_progress = true;
        self.dialog.repair_progress = None;
        self.dialog.maintenance_report = vec![
            format!("Target folder: {}", dir.display()),
            "Staging metadata.db locally for safe, atomic repair…".to_owned(),
        ];
        self.active_conversion_label = Some(format!(
            "Repairing SQLite library ({})…",
            dir.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("library")
        ));
        self.notify(format!("Repairing SQLite library ({})…", dir.display()));
        let wake = self.egui_ctx.clone();
        self.egui_ctx.request_repaint();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let wake_prog = wake.clone();
            let on_prog = move |p: RepairProgress| {
                let _ = tx_prog.send(RepairEvent::Progress(p));
                wake_prog.request_repaint();
            };
            let res = repair_calibre_library_with_progress(
                &dir,
                mode,
                Some(&cancel_worker),
                Some(&on_prog),
            );
            let _ = tx.send(RepairEvent::Done(res));
            wake.request_repaint();
        });
    }

    fn poll_background_repair(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.repair_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    RepairEvent::Progress(p) => {
                        self.active_conversion_label = Some(format!(
                            "{}: {}",
                            p.phase, p.detail
                        ));
                        self.dialog.repair_progress = Some(p);
                    }
                    RepairEvent::Done(res) => {
                        done = Some(res);
                        break;
                    }
                }
            }
            if done.is_none() {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
        if let Some(res) = done {
            self.repair_rx = None;
            self.repair_cancel = None;
            self.dialog.repair_in_progress = false;
            self.dialog.repair_progress = None;
            if self.conversion_rx.is_none()
                && self.pending_db_writes == 0
                && self.library_load_rx.is_none()
                && self.rescan_rx.is_none()
                && self.integrity_rx.is_none()
            {
                self.active_conversion_label = None;
            }
            match res {
                Ok(rep) => {
                    let backup_line = rep
                        .backup_path
                        .as_ref()
                        .map(|p| format!("Library backup:   {}", p.display()))
                        .unwrap_or_else(|| "Library backup:   none (no previous metadata.db)".to_owned());
                    let local_backup_line = rep
                        .local_backup_path
                        .as_ref()
                        .map(|p| format!("Local SSD backup: {}", p.display()));
                    let mut lines = vec![
                        format!(
                            "✓ SQLite library repair completed in {:.2}s!",
                            rep.elapsed_ms as f64 / 1000.0
                        ),
                        format!("Folder:           {}", rep.root_dir.display()),
                        backup_line,
                    ];
                    if let Some(lb) = local_backup_line {
                        lines.push(lb);
                    }
                    lines.push(format!("Integrity before: {}", rep.integrity_before));
                    lines.push(format!("Integrity after:  {}", rep.integrity_after));
                    lines.push(format!("Strategy used:    {}", rep.strategy_used));
                    lines.push(format!(
                        "Books recovered:  {} (metadata.opf files read: {})",
                        rep.books_recovered, rep.opf_files_used
                    ));
                    if !rep.warnings.is_empty() {
                        lines.push(String::new());
                        lines.push("Warnings:".to_owned());
                        for w in &rep.warnings {
                            lines.push(format!("  ⚠ {w}"));
                        }
                    }
                    if let Some(diag) = &rep.diagnostics_before {
                        lines.push(String::new());
                        lines.push("Diagnostics before repair:".to_owned());
                        lines.extend(diag.to_report_lines());
                    }

                    let snap = rep.snapshot;
                    self.library_load_error = None;
                    self.library_name = snap.name;
                    self.library_path = snap.path;
                    self.books = snap.books;
                    self.custom_columns = snap.custom_columns;
                    self.virtual_libraries = snap.virtual_libraries;
                    self.saved_searches = snap.saved_searches;
                    self.annotations = snap.annotations;
                    self.active_vl = None;
                    self.tag_filters.clear();
                    self.selected_ids.clear();
                    self.primary_selected = self.books.first().map(|b| b.id);
                    if let Some(id) = self.primary_selected {
                        self.selected_ids.insert(id);
                    }
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                    self.bump_library_revision();
                    self.server.update_snapshot(&self.books);
                    self.record_recent_library();
                    lines.push(String::new());
                    lines.push("✓ Library reloaded automatically into workspace.".to_owned());
                    self.dialog.maintenance_report = lines;
                    let summary = format!(
                        "SQLite repaired in {:.1}s: {} book(s) recovered (integrity: {}).",
                        rep.elapsed_ms as f64 / 1000.0,
                        rep.books_recovered,
                        rep.integrity_after
                    );
                    self.notify(summary.clone());
                    self.log_job("Repair SQLite Library", "Completed", summary);
                    ctx.request_repaint();
                }
                Err(e) => {
                    self.dialog.maintenance_report = vec![
                        "✗ SQLite library repair stopped:".to_owned(),
                        e.clone(),
                    ];
                    self.notify(format!("Repair stopped: {e}"));
                    self.log_job("Repair SQLite Library", "Failed", e);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn poll_background_library_load(&mut self, ctx: &Context) {
        let mut done = None;
        if let Some(rx) = &self.library_load_rx {
            if let Ok(res) = rx.try_recv() {
                done = Some(res);
            } else {
                ctx.request_repaint();
            }
        }
        if let Some((attempted_dir, res)) = done {
            self.library_load_rx = None;
            if self.conversion_rx.is_none()
                && self.pending_db_writes == 0
                && self.repair_rx.is_none()
                && self.rescan_rx.is_none()
                && self.integrity_rx.is_none()
            {
                self.active_conversion_label = None;
            }
            match res {
                Ok(snap) => {
                    self.library_load_error = None;
                    let dir_str = snap
                        .path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    self.library_name = snap.name;
                    self.library_path = snap.path;
                    self.books = snap.books;
                    self.custom_columns = snap.custom_columns;
                    self.virtual_libraries = snap.virtual_libraries;
                    self.saved_searches = snap.saved_searches;
                    self.annotations = snap.annotations;
                    self.active_vl = None;
                    self.tag_filters.clear();
                    self.selected_ids.clear();
                    self.primary_selected = self.books.first().map(|b| b.id);
                    if let Some(id) = self.primary_selected {
                        self.selected_ids.insert(id);
                    }
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                    self.bump_library_revision();
                    self.server.update_snapshot(&self.books);
                    self.record_recent_library();
                    self.notify(format!(
                        "Loaded {} books from metadata.db ({dir_str}).",
                        self.books.len()
                    ));
                    ctx.request_repaint();
                }
                Err(e) => {
                    self.library_load_error = Some((attempted_dir, e.clone()));
                    self.notify(e);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        // Escape returns from Reader/Editor/Start or closes active dialog
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.dialog.active != ActiveDialog::None {
                self.dialog.active = ActiveDialog::None;
                return;
            }
            if self.workspace == WorkspaceMode::Start {
                if self.has_opened_workspace {
                    self.workspace = WorkspaceMode::Library;
                }
                return;
            }
            if self.workspace != WorkspaceMode::Library {
                self.workspace = WorkspaceMode::Library;
                return;
            }
        }

        // Do not trigger shortcuts while typing in text inputs or inside modals
        if ctx.egui_wants_keyboard_input() || self.dialog.active != ActiveDialog::None {
            return;
        }

        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);

        // Global library shortcuts available from Start Screen & Library
        if matches!(self.workspace, WorkspaceMode::Start | WorkspaceMode::Library) {
            if ctrl && !shift && ctx.input(|i| i.key_pressed(Key::O)) {
                self.open_library_picker();
                return;
            }
            if ctrl && !shift && ctx.input(|i| i.key_pressed(Key::N)) {
                self.create_library_picker();
                return;
            }
            if ctrl && ctx.input(|i| i.key_pressed(Key::P)) {
                self.dialog.active = ActiveDialog::Preferences;
                return;
            }
            if ctrl && shift && ctx.input(|i| i.key_pressed(Key::R)) {
                self.workspace = WorkspaceMode::Library;
                self.has_opened_workspace = true;
                self.start_library_rescan(None);
                return;
            }
            if !ctrl && ctx.input(|i| i.key_pressed(Key::Questionmark)) {
                self.dialog.active = ActiveDialog::ShortcutsHelp;
                return;
            }
            if self.workspace == WorkspaceMode::Start && !ctrl && ctx.input(|i| i.key_pressed(Key::T)) {
                self.prefs.dark_mode = !self.prefs.dark_mode;
                return;
            }
        }

        if self.workspace != WorkspaceMode::Library {
            return;
        }

        if ctrl && ctx.input(|i| i.key_pressed(Key::Slash)) {
            self.dialog.active = ActiveDialog::FullTextSearch;
            return;
        }
        if ctrl && shift && ctx.input(|i| i.key_pressed(Key::N)) {
            self.dialog.active = ActiveDialog::BrowseNotes;
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::M)) {
            let targets: Vec<i64> = if self.selected_ids.is_empty() {
                self.primary_selected.into_iter().collect()
            } else {
                self.selected_ids.iter().copied().collect()
            };
            for b in &mut self.books {
                if targets.contains(&b.id) {
                    b.marked = !b.marked;
                }
            }
            self.notify("Toggled Mark flag on selected book(s).");
            return;
        }

        if ctrl {
            return;
        }

        let sel = self.primary_selected;
        if ctx.input(|i| i.key_pressed(Key::A)) {
            self.add_books_dialog();
        } else if ctx.input(|i| i.key_pressed(Key::E)) {
            if self.selected_ids.len() > 1 {
                self.dialog.active = ActiveDialog::BulkEditMetadata;
            } else if let Some(id) = sel {
                if let Some(b) = self.books.iter().find(|x| x.id == id).cloned() {
                    self.dialog.open_edit_metadata(&b);
                }
            }
        } else if ctx.input(|i| i.key_pressed(Key::C)) {
            if let Some(id) = sel {
                self.open_convert_dialog_for(id);
            }
        } else if ctx.input(|i| i.key_pressed(Key::V)) {
            if let Some(id) = sel {
                self.open_reader_for(id, None, 0);
            }
        } else if ctx.input(|i| i.key_pressed(Key::T)) {
            if let Some(id) = sel {
                self.open_editor_for(id, EditorTab::Code);
            }
        } else if ctx.input(|i| i.key_pressed(Key::K)) {
            if let Some(id) = sel {
                self.open_editor_for(id, EditorTab::Toc);
            }
        } else if ctx.input(|i| i.key_pressed(Key::P)) {
            if let Some(id) = sel {
                self.dialog.active = ActiveDialog::PolishBook(id);
            }
        } else if ctx.input(|i| i.key_pressed(Key::S)) {
            self.dialog.active = ActiveDialog::SaveToDisk;
        } else if ctx.input(|i| i.key_pressed(Key::D)) {
            self.dialog.active = ActiveDialog::SendToDevice;
        } else if ctx.input(|i| i.key_pressed(Key::Q)) {
            self.prefs.show_quickview = !self.prefs.show_quickview;
        } else if ctx.input(|i| i.key_pressed(Key::B)) {
            self.dialog.active = ActiveDialog::BrowseAnnotations;
        } else if ctx.input(|i| i.key_pressed(Key::F)) {
            self.dialog.active = ActiveDialog::FetchNews;
        } else if ctx.input(|i| i.key_pressed(Key::G)) {
            self.dialog.active = ActiveDialog::GetBooks;
        } else if ctx.input(|i| i.key_pressed(Key::Delete)) {
            self.remove_selected_books(None);
        } else if ctx.input(|i| i.key_pressed(Key::O)) {
            if let Some(id) = sel {
                self.open_book_folder(id);
            }
        }
    }

    fn open_book_folder(&mut self, book_id: i64) {
        if let Some(book) = self.books.iter().find(|b| b.id == book_id) {
            let folder = book
                .formats
                .iter()
                .find_map(|f| f.path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())))
                .or_else(|| self.library_path.as_ref().map(|d| d.join(&book.rel_path)));
            if let Some(dir) = folder {
                if dir.exists() {
                    let _ = open::that(&dir);
                    self.notify(format!("Opened folder {}", dir.display()));
                    return;
                }
            }
        }
        self.notify("Book is stored in workspace memory — use Save to Disk (S) or switch to a folder library.");
    }

    fn compute_visible_books(&self) -> (Vec<usize>, HashSet<i64>) {
        let vl_query = self.active_vl.as_deref().and_then(|name| {
            self.virtual_libraries
                .iter()
                .find(|v| v.name == name)
                .map(|v| v.query.as_str())
        });

        let mut indices = Vec::new();
        let mut highlighted = HashSet::new();

        for (idx, b) in self.books.iter().enumerate() {
            if let Some(vq) = vl_query {
                if !matches_query(b, vq, &self.virtual_libraries) {
                    continue;
                }
            }
            if !matches_tag_filters(b, &self.tag_filters, self.prefs.tag_browser_match_all) {
                continue;
            }
            let q_match = matches_query(b, &self.search_query, &self.virtual_libraries);
            if self.prefs.highlight_search_mode && !self.search_query.trim().is_empty() {
                if q_match {
                    highlighted.insert(b.id);
                }
                indices.push(idx);
            } else if q_match {
                indices.push(idx);
            }
        }

        indices.sort_by(|&ai, &bi| {
            let a = &self.books[ai];
            let b = &self.books[bi];
            let ord = match self.sort_col {
                SortColumn::Id => a.id.cmp(&b.id),
                SortColumn::Title => a.title_sort.to_lowercase().cmp(&b.title_sort.to_lowercase()),
                SortColumn::Authors => a.author_sort.to_lowercase().cmp(&b.author_sort.to_lowercase()),
                SortColumn::Rating => a.rating.cmp(&b.rating),
                SortColumn::Series => a.series_display().cmp(&b.series_display()),
                SortColumn::Publisher => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
                SortColumn::Published => a.pubdate.cmp(&b.pubdate),
                SortColumn::Added => a.timestamp.cmp(&b.timestamp),
                SortColumn::Size => a.primary_size_bytes().cmp(&b.primary_size_bytes()),
                SortColumn::Pages => a.pages.cmp(&b.pages),
                SortColumn::Languages => a.languages.cmp(&b.languages),
            };
            if self.sort_asc {
                ord
            } else {
                ord.reverse()
            }
        });

        (indices, highlighted)
    }

    fn handle_screenshot_mode(&mut self, ctx: &Context) {
        let Some(target) = self.screenshot_path.clone() else {
            return;
        };

        // Keep rendering continuously even when window is unfocused
        ctx.request_repaint();
        self.screenshot_frames += 1;

        // Check for incoming Screenshot callback result
        let captured = self
            .screenshot_result
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());

        if let Some(img) = captured {
            if !self.screenshot_saved {
                if let Some(parent) = target.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let w = img.width() as u32;
                let h = img.height() as u32;
                let bytes = img.as_raw();
                match image::save_buffer(&target, bytes, w, h, image::ColorType::Rgba8) {
                    Ok(()) => {
                        self.screenshot_saved = true;
                        eprintln!(
                            "FerriShelves screenshot saved ({w}x{h}) -> {}",
                            target.display()
                        );
                    }
                    Err(e) => {
                        eprintln!("Failed to save screenshot: {e}");
                    }
                }
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }

        if self.screenshot_frames == 120 && !self.screenshot_requested {
            self.screenshot_requested = true;
            let slot = std::sync::Arc::clone(&self.screenshot_result);
            ctx.request_screenshot(move |img| {
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(img);
                }
            });
        } else if self.screenshot_frames == 220 && !self.screenshot_saved {
            let slot = std::sync::Arc::clone(&self.screenshot_result);
            ctx.request_screenshot(move |img| {
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(img);
                }
            });
        } else if self.screenshot_frames >= 360 {
            eprintln!("Screenshot timeout reached; closing cleanly.");
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for FerriShelvesApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let palette = apply_artcraft_theme(ctx, self.prefs.dark_mode);
        handle_frameless_window_resize(ctx, &palette);
        self.cover_cache.begin_frame(ctx);
        self.poll_background_conversion(ctx);
        self.poll_background_rescan(ctx);
        self.poll_background_repair(ctx);
        self.poll_background_integrity(ctx);
        self.poll_background_db_persist(ctx);
        self.poll_background_library_load(ctx);
        self.poll_background_book_open(ctx);
        if self.is_busy() {
            ctx.set_cursor_icon(egui::CursorIcon::Progress);
        }
        self.handle_shortcuts(ctx);

        // Handle drag-and-drop e-book files onto window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.import_paths(&dropped);
        }

        // Sync tracked maximize state whenever the compositor reports it
        if let Some(m) = ctx.input(|i| i.viewport().maximized) {
            self.window_maximized = m;
        }

        // 1. TOP UNIFIED SLICE/SOLIDCRAFT HEADER BAR + LIBRARY TOOLBAR
        egui::Panel::top("artcraft_top_chrome")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline)),
            )
            .show(ui, |ui| {
                self.show_menu_bar(ctx, ui, &palette);
                if self.workspace == WorkspaceMode::Library {
                    self.show_toolbar(ui, &palette);
                    self.show_search_bar(ui, &palette);
                }
            });

        // 2. BOTTOM STUDIO STATUS BAR (always visible like SliceCraft picture-5.png & picture-6.png)
        let (visible_indices, highlighted_ids) = if self.workspace == WorkspaceMode::Start {
            (Vec::new(), HashSet::new())
        } else {
            self.compute_visible_books()
        };
        let visible_count = visible_indices.len();

        egui::Panel::bottom("artcraft_status_bar")
            .exact_size(26.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_recessed)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Emerald native engine pill (matching SliceCraft bottom-left badge)
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(
                            palette.emerald.r(),
                            palette.emerald.g(),
                            palette.emerald.b(),
                            26,
                        ))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(
                                palette.emerald.r(),
                                palette.emerald.g(),
                                palette.emerald.b(),
                                90,
                            ),
                        ))
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("● Pure Rust · Native SQLite")
                                    .font(FontId::monospace(10.0))
                                    .color(palette.emerald),
                            );
                        });
                    ui.add_space(6.0);
                    let db_sync_label = if self.pending_db_writes > 0 {
                        Some(format!("Syncing changes to metadata.db ({})…", self.pending_db_writes))
                    } else {
                        None
                    };
                    if let Some(busy_lbl) = self
                        .busy_banner
                        .as_deref()
                        .or(self.active_conversion_label.as_deref())
                        .or(db_sync_label.as_deref())
                    {
                        ui.spinner();
                        ui.label(
                            RichText::new(busy_lbl)
                                .font(FontId::monospace(11.0))
                                .color(palette.amber),
                        );
                    } else {
                        ui.label(
                            RichText::new(&self.toast_msg)
                                .size(11.5)
                                .color(palette.text_secondary),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Press ? for shortcuts")
                                .font(FontId::monospace(10.0))
                                .color(palette.text_muted),
                        );
                        ui.separator();
                        let srv_col = if self.server.is_running() {
                            palette.emerald
                        } else {
                            palette.text_muted
                        };
                        if ui
                            .small_button(
                                RichText::new(if self.server.is_running() {
                                    format!("● Server :{}", self.server.port())
                                } else {
                                    "○ Server".to_owned()
                                })
                                .font(FontId::monospace(10.0))
                                .color(srv_col),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.dialog.active = ActiveDialog::ContentServer;
                        }
                        if ui
                            .small_button(
                                RichText::new(format!("Jobs ({})", self.jobs.len()))
                                    .font(FontId::monospace(10.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.dialog.active = ActiveDialog::JobsLog;
                        }
                        if self.workspace != WorkspaceMode::Start {
                            ui.separator();
                            if ui
                                .selectable_label(
                                    self.prefs.show_quickview,
                                    RichText::new("Quickview").font(FontId::monospace(10.0)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.prefs.show_quickview = !self.prefs.show_quickview;
                            }
                            ui.separator();
                            ui.label(
                                RichText::new(format!(
                                    "{} books · {} shown · {} selected",
                                    self.books.len(),
                                    visible_count,
                                    self.selected_ids.len()
                                ))
                                .font(FontId::monospace(10.0))
                                .color(palette.text_secondary),
                            );
                        }
                    });
                });
            });

        // 3. MAIN WORKSPACE AREA
        match self.workspace {
            WorkspaceMode::Start => {
                let st = show_start_screen(
                    ui,
                    &palette,
                    &self.library_name,
                    self.has_opened_workspace,
                    &self.recent_libraries,
                    self.library_load_error.as_ref(),
                    self.books.len(),
                );
                if st.back_to_library {
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                }
                if st.open_library_dialog {
                    self.open_library_picker();
                }
                if st.create_library_dialog {
                    self.create_library_picker();
                }
                if let Some(target_dir) = st.create_library_at_dir {
                    self.create_library_at(target_dir);
                }
                if let Some(target_dir) = st.repair_library_at_dir {
                    self.start_library_repair(
                        Some(target_dir),
                        LibraryRepairMode::SafeRepairOrRebuild,
                    );
                }
                if let Some(recent_dir) = st.open_recent_library {
                    self.start_async_library_load(recent_dir);
                }
                if let Some(idx) = st.remove_recent_index {
                    if idx < self.recent_libraries.len() {
                        self.recent_libraries.remove(idx);
                        if self.screenshot_path.is_none() {
                            save_recent_libraries(&self.recent_libraries);
                        }
                    }
                }
                if let Some(target_view) = st.open_sample_view {
                    let snap = default_starter_library();
                    self.library_load_error = None;
                    self.library_name = snap.name;
                    self.library_path = snap.path;
                    self.books = snap.books;
                    self.custom_columns = snap.custom_columns;
                    self.virtual_libraries = snap.virtual_libraries;
                    self.saved_searches = snap.saved_searches;
                    self.active_vl = None;
                    self.tag_filters.clear();
                    self.selected_ids.clear();
                    self.primary_selected = self.books.first().map(|b| b.id);
                    if let Some(id) = self.primary_selected {
                        self.selected_ids.insert(id);
                    }
                    self.view_mode = target_view;
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                    self.bump_library_revision();
                    self.server.update_snapshot(&self.books);
                    self.notify(format!(
                        "Opened built-in Studio Sample Library ({}).",
                        target_view.label()
                    ));
                }
                if st.add_books {
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                    self.add_books_dialog();
                }
                if st.rescan_folder {
                    self.workspace = WorkspaceMode::Library;
                    self.has_opened_workspace = true;
                    self.start_library_rescan(None);
                }
                if st.open_maintenance {
                    self.start_integrity_check();
                }
                if st.open_server {
                    self.dialog.active = ActiveDialog::ContentServer;
                }
                if st.open_preferences {
                    self.dialog.active = ActiveDialog::Preferences;
                }
                if st.toggle_theme {
                    self.prefs.dark_mode = !self.prefs.dark_mode;
                }
                if st.open_shortcuts {
                    self.dialog.active = ActiveDialog::ShortcutsHelp;
                }
                if st.open_catalog {
                    self.dialog.active = ActiveDialog::CreateCatalog;
                }
                if st.dismiss_error {
                    self.library_load_error = None;
                }
            }
            WorkspaceMode::Library => {
                // Left Panel: Tag Browser + Virtual Libraries + Saved Searches
                if self.prefs.show_tag_browser {
                    egui::Panel::left("artcraft_tag_browser")
                        .resizable(true)
                        .default_size(214.0)
                        .min_size(180.0)
                        .max_size(340.0)
                        .frame(
                            egui::Frame::NONE
                                .fill(palette.bg_panel)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .inner_margin(egui::Margin::same(8)),
                        )
                        .show(ui, |ui| {
                            let tb = show_tag_browser(
                                ui,
                                &palette,
                                &self.library_name,
                                &self.books,
                                &self.custom_columns,
                                &self.virtual_libraries,
                                self.active_vl.as_deref(),
                                &self.saved_searches,
                                &self.tag_filters,
                                &mut self.tag_filter_input,
                                self.prefs.tag_browser_match_all,
                                self.prefs.tag_browser_show_counts,
                                self.library_revision,
                                &mut self.tag_browser_cache,
                            );

                            if let Some(vl_opt) = tb.select_vl {
                                self.active_vl = vl_opt;
                            }
                            if let Some(q) = tb.apply_saved_search {
                                self.search_query = q;
                            }
                            if let Some(key) = tb.toggle_filter {
                                match self.tag_filters.get(&key).copied() {
                                    None => {
                                        self.tag_filters.insert(key, TriFilter::Include);
                                    }
                                    Some(TriFilter::Include) => {
                                        self.tag_filters.insert(key, TriFilter::Exclude);
                                    }
                                    Some(TriFilter::Exclude) => {
                                        self.tag_filters.remove(&key);
                                    }
                                }
                            }
                            if tb.clear_filters {
                                self.tag_filters.clear();
                            }
                            if tb.toggle_match_all {
                                self.prefs.tag_browser_match_all =
                                    !self.prefs.tag_browser_match_all;
                            }
                            if tb.open_vl_manager {
                                self.dialog.active = ActiveDialog::VirtualLibraries;
                            }
                            if tb.open_choose_library {
                                self.dialog.active = ActiveDialog::ChooseLibrary;
                            }
                            if tb.open_rescan_library {
                                self.start_library_rescan(None);
                            }
                            if let Some((cat, item)) = tb.open_category_notes {
                                self.dialog.note_category = cat;
                                self.dialog.note_item = item;
                                self.dialog.active = ActiveDialog::BrowseNotes;
                            }
                        });
                }

                // Right Panel: Book Details & Inspector
                if self.prefs.show_book_details {
                    egui::Panel::right("artcraft_book_details")
                        .resizable(true)
                        .default_size(268.0)
                        .min_size(230.0)
                        .max_size(420.0)
                        .frame(
                            egui::Frame::NONE
                                .fill(palette.bg_panel)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .inner_margin(egui::Margin::same(10)),
                        )
                        .show(ui, |ui| {
                            let sel_book = self
                                .primary_selected
                                .and_then(|id| self.books.iter().find(|b| b.id == id));
                            let bd = show_book_details(
                                ctx,
                                ui,
                                &palette,
                                sel_book,
                                &self.custom_columns,
                                &self.annotations,
                                &mut self.cover_cache,
                            );

                            if let Some(id) = bd.open_reader {
                                self.open_reader_for(id, None, 0);
                            }
                            if let Some((id, fmt)) = bd.open_reader_format {
                                self.open_reader_for(id, Some(&fmt), 0);
                            }
                            if let Some(id) = bd.open_edit_metadata {
                                if let Some(b) = self.books.iter().find(|x| x.id == id).cloned() {
                                    self.dialog.open_edit_metadata(&b);
                                }
                            }
                            if let Some(id) = bd.open_convert {
                                self.open_convert_dialog_for(id);
                            }
                            if let Some(id) = bd.open_editor {
                                self.open_editor_for(id, EditorTab::Code);
                            }
                            if bd.save_to_disk.is_some() {
                                self.dialog.active = ActiveDialog::SaveToDisk;
                            }
                            if let Some((id, stars)) = bd.set_stars {
                                let mut to_save = None;
                                if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                    b.set_stars(stars);
                                    if self.library_path.is_some() {
                                        to_save = Some(b.clone());
                                    }
                                }
                                if let Some(book) = to_save {
                                    self.enqueue_db_persist(
                                        vec![book],
                                        "Saved rating update to metadata.db.",
                                    );
                                }
                            }
                            if let Some(id) = bd.toggle_mark {
                                if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                    b.marked = !b.marked;
                                }
                            }
                            if let Some(id) = bd.toggle_device {
                                if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                    b.on_device = !b.on_device;
                                }
                            }
                            if let Some(id) = bd.cycle_cover_style {
                                if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                    let cur = CoverTemplate::ALL
                                        .iter()
                                        .position(|t| *t == b.cover_template)
                                        .unwrap_or(0);
                                    b.cover_template =
                                        CoverTemplate::ALL[(cur + 1) % CoverTemplate::ALL.len()];
                                    b.cover_hue = (b.cover_hue + 37) % 360;
                                    b.cover_path = None;
                                }
                            }
                            if let Some(id) = bd.import_cover {
                                if let Some(file) = rfd::FileDialog::new()
                                    .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                                    .pick_file()
                                {
                                    if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                        b.cover_path = Some(file);
                                        b.has_cover = true;
                                    }
                                }
                            }
                            if let Some(q) = bd.filter_by_query {
                                self.search_query = q;
                            }
                            if bd.open_annotations {
                                self.dialog.active = ActiveDialog::BrowseAnnotations;
                            }
                        });
                }

                // Center Panel: Library Views
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(palette.bg_canvas))
                    .show(ui, |ui| {
                        let visible_refs: Vec<&Book> =
                            visible_indices.iter().map(|&i| &self.books[i]).collect();

                        let lv = show_library_workspace(
                            ctx,
                            ui,
                            &palette,
                            self.view_mode,
                            &visible_refs,
                            &self.books,
                            &highlighted_ids,
                            &self.selected_ids,
                            self.primary_selected,
                            self.sort_col,
                            self.sort_asc,
                            &mut self.prefs,
                            &mut self.cover_cache,
                        );

                        if let Some((id, additive)) = lv.select_book {
                            if additive {
                                if self.selected_ids.contains(&id) {
                                    self.selected_ids.remove(&id);
                                } else {
                                    self.selected_ids.insert(id);
                                }
                                self.primary_selected = Some(id);
                            } else {
                                self.select_single(id);
                            }
                        }
                        if let Some(id) = lv.open_reader {
                            self.open_reader_for(id, None, 0);
                        }
                        if let Some(id) = lv.open_edit_metadata {
                            if let Some(b) = self.books.iter().find(|x| x.id == id).cloned() {
                                self.dialog.open_edit_metadata(&b);
                            }
                        }
                        if let Some(id) = lv.open_convert {
                            self.open_convert_dialog_for(id);
                        }
                        if let Some(id) = lv.open_editor {
                            self.open_editor_for(id, EditorTab::Code);
                        }
                        if let Some(id) = lv.open_toc_editor {
                            self.open_editor_for(id, EditorTab::Toc);
                        }
                        if let Some(id) = lv.polish_book {
                            self.dialog.active = ActiveDialog::PolishBook(id);
                        }
                        if lv.save_to_disk.is_some() {
                            self.dialog.active = ActiveDialog::SaveToDisk;
                        }
                        if lv.send_to_device.is_some() {
                            self.dialog.active = ActiveDialog::SendToDevice;
                        }
                        if let Some(id) = lv.toggle_mark {
                            if let Some(b) = self.books.iter_mut().find(|x| x.id == id) {
                                b.marked = !b.marked;
                            }
                        }
                        if let Some(id) = lv.delete_book {
                            self.remove_selected_books(Some(id));
                        }
                        if let Some(id) = lv.open_folder {
                            self.open_book_folder(id);
                        }
                        if let Some((kind, val)) = lv.find_similar {
                            self.search_query = format!("{kind}:\"{val}\"");
                        }
                        if let Some(col) = lv.sort_by {
                            if self.sort_col == col {
                                self.sort_asc = !self.sort_asc;
                            } else {
                                self.sort_col = col;
                                self.sort_asc = true;
                            }
                        }
                    });
            }

            WorkspaceMode::Reader => {
                let mut cmd = ReaderCommand::None;
                if let Some(rs) = &mut self.reader_state {
                    if let Some(book) = self.books.iter().find(|b| b.id == rs.book_id) {
                        cmd = show_reader_panels(
                            ctx,
                            ui,
                            &palette,
                            rs,
                            book,
                            &self.annotations,
                            &mut self.prefs,
                        );
                    }
                }
                match cmd {
                    ReaderCommand::None => {}
                    ReaderCommand::CloseReader => {
                        self.workspace = WorkspaceMode::Library;
                    }
                    ReaderCommand::AddAnnotation(ann) => {
                        self.annotations.insert(0, ann);
                        self.notify("Saved annotation to library.");
                    }
                    ReaderCommand::UpdateProgress(bid, frac) => {
                        if let Some(b) = self.books.iter_mut().find(|x| x.id == bid) {
                            b.read_progress = frac.clamp(0.0, 1.0);
                        }
                    }
                }
            }

            WorkspaceMode::Editor => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(palette.bg_canvas))
                    .show(ui, |ui| {
                        let mut cmd = EditorCommand::None;
                        if let Some(es) = &mut self.editor_state {
                            if let Some(book) = self.books.iter_mut().find(|b| b.id == es.book_id) {
                                cmd = show_editor_workspace(ui, &palette, es, book);
                            }
                        }
                        match cmd {
                            EditorCommand::None => {}
                            EditorCommand::Close => {
                                self.workspace = WorkspaceMode::Library;
                            }
                            EditorCommand::SaveBackToBook => {
                                if let Some(es) = &mut self.editor_state {
                                    if let Some(book) =
                                        self.books.iter_mut().find(|b| b.id == es.book_id)
                                    {
                                        // Sync edited XHTML files back into chapters
                                        let mut updated_chapters = Vec::new();
                                        for (path, content) in &es.files {
                                            if path.ends_with(".xhtml") || path.ends_with(".html") {
                                                let plain = strip_html_quick(content);
                                                let heading = plain
                                                    .lines()
                                                    .find(|l| !l.trim().is_empty())
                                                    .unwrap_or("Chapter")
                                                    .trim()
                                                    .chars()
                                                    .take(64)
                                                    .collect();
                                                updated_chapters.push(Chapter {
                                                    title: heading,
                                                    href: path
                                                        .trim_start_matches("OEBPS/")
                                                        .to_owned(),
                                                    content: plain,
                                                });
                                            }
                                        }
                                        if es.tab == EditorTab::Code && !updated_chapters.is_empty()
                                        {
                                            book.chapters = updated_chapters;
                                        }
                                        let msg = polish_book(book, false, false, true);
                                        es.dirty = false;
                                        self.notify(format!("Saved edits — {msg}"));
                                    }
                                }
                            }
                        }
                    });
            }
        }

        // 4. ACTIVE DIALOG / MODAL LAYER
        let selected_vec: Vec<i64> = self.selected_ids.iter().copied().collect();
        let outcome = show_active_dialog(
            ctx,
            &palette,
            &mut self.dialog,
            &mut self.books,
            &selected_vec,
            self.primary_selected,
            self.library_path.as_ref(),
            &mut self.custom_columns,
            &mut self.virtual_libraries,
            &mut self.saved_searches,
            &mut self.annotations,
            &mut self.category_notes,
            &mut self.news_feeds,
            &mut self.trash,
            &mut self.jobs,
            &mut self.prefs,
            &mut self.server,
        );

        match outcome {
            DialogOutcome::None => {}
            DialogOutcome::Toast(m) => self.notify(m),
            DialogOutcome::OpenBookInReader(bid, ch) => self.open_reader_for(bid, None, ch),
            DialogOutcome::ConvertBookNow(bid, opts) => self.run_conversion(bid, opts),
            DialogOutcome::SwitchLibrary(dir) => {
                self.start_async_library_load(dir);
            }
            DialogOutcome::CreateLibrary(dir) => self.create_library_at(dir),
            DialogOutcome::PersistBook(bid) => {
                if let Some(book) = self.books.iter().find(|b| b.id == bid).cloned() {
                    self.enqueue_db_persist(vec![book], "Saved metadata changes to metadata.db.");
                }
                self.bump_library_revision();
                self.server.update_snapshot(&self.books);
                self.notify("Saved metadata changes.");
            }
            DialogOutcome::RestoreTrash(idx) => {
                if idx < self.trash.len() {
                    let entry = self.trash.remove(idx);
                    let bid = entry.book.id;
                    if self.library_path.is_some() {
                        self.enqueue_db_persist(
                            vec![entry.book.clone()],
                            "Restored book to metadata.db.",
                        );
                    }
                    self.books.insert(0, entry.book);
                    self.select_single(bid);
                    self.bump_library_revision();
                    self.notify("Restored book from Trash.");
                }
            }
            DialogOutcome::AddCatalogBook(book) => {
                let bid = book.id;
                let title = book.title.clone();
                if self.library_path.is_some() {
                    self.enqueue_db_persist(
                        vec![book.clone()],
                        format!("Saved '{title}' to metadata.db."),
                    );
                }
                self.books.insert(0, book);
                self.select_single(bid);
                self.bump_library_revision();
                self.server.update_snapshot(&self.books);
                self.notify(format!("Added '{title}' to library."));
            }
            DialogOutcome::StartRescan(dir_opt) => {
                self.start_library_rescan(dir_opt);
            }
            DialogOutcome::CommitRescanImport => {
                self.commit_rescan_import();
            }
            DialogOutcome::CancelRescan => {
                if let Some(c) = &self.rescan_cancel {
                    c.store(true, Ordering::Relaxed);
                }
                self.notify("Cancelling library folder rescan…");
            }
            DialogOutcome::StartRepair(dir_opt, mode) => {
                self.start_library_repair(dir_opt, mode);
            }
            DialogOutcome::CancelRepair => {
                if let Some(c) = &self.repair_cancel {
                    c.store(true, Ordering::Relaxed);
                }
                self.notify("Cancelling SQLite repair…");
            }
            DialogOutcome::RunIntegrityCheck => {
                self.start_integrity_check();
            }
        }

        // 5. --screenshot automation lifecycle
        self.handle_screenshot_mode(ctx);
    }
}

impl FerriShelvesApp {
    fn toggle_window_maximize(&mut self, ctx: &Context) {
        self.window_maximized = !self.window_maximized;
        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.window_maximized));
    }

    fn show_menu_bar(&mut self, ctx: &Context, ui: &mut egui::Ui, palette: &ArtCraftPalette) {
        let on_start = self.workspace == WorkspaceMode::Start;
        let is_maximized = self.window_maximized;
        let mut toggle_max = false;
        let mut any_interactive_hovered = false;

        let bar_resp = egui::Frame::NONE
            .fill(palette.bg_recessed)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.set_min_height(26.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // 1. SliceCraft / SolidCraft geometric brand icon + wordmark + version
                    let (badge_rect, badge_resp) =
                        ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(badge_rect, 4.0, palette.accent);
                    ui.painter().line_segment(
                        [
                            pos2(badge_rect.left() + 5.0, badge_rect.top() + 4.0),
                            pos2(badge_rect.left() + 5.0, badge_rect.bottom() - 4.0),
                        ],
                        Stroke::new(1.5_f32, Color32::WHITE),
                    );
                    ui.painter().rect_stroke(
                        badge_rect.shrink(3.8),
                        1.5,
                        Stroke::new(1.2_f32, Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                    if badge_resp.hovered() {
                        any_interactive_hovered = true;
                    }
                    if badge_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Start Screen & Recent Libraries")
                        .clicked()
                    {
                        self.workspace = if on_start && self.has_opened_workspace {
                            WorkspaceMode::Library
                        } else {
                            WorkspaceMode::Start
                        };
                    }
                    ui.label(
                        RichText::new("FerriShelves")
                            .size(13.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .font(FontId::monospace(10.5))
                            .color(palette.text_muted),
                    );

                    // 2. Signature Home Icon Square (solid blue on Start, dark pill in workspace)
                    let (home_rect, home_resp) =
                        ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
                    let home_resp = home_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if home_resp.hovered() {
                        any_interactive_hovered = true;
                    }
                    let home_bg = if on_start {
                        palette.accent
                    } else if home_resp.hovered() {
                        palette.bg_hover
                    } else {
                        palette.bg_elevated
                    };
                    let home_fg = if on_start {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    };
                    ui.painter().rect(
                        home_rect,
                        5.0,
                        home_bg,
                        Stroke::new(
                            1.0_f32,
                            if on_start {
                                palette.accent
                            } else {
                                palette.border_hairline
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    // Crisp house/home vector glyph
                    let hc = home_rect.center();
                    let hs = Stroke::new(1.5_f32, home_fg);
                    ui.painter().line_segment(
                        [pos2(hc.x - 5.5, hc.y - 0.5), pos2(hc.x, hc.y - 5.5)],
                        hs,
                    );
                    ui.painter().line_segment(
                        [pos2(hc.x, hc.y - 5.5), pos2(hc.x + 5.5, hc.y - 0.5)],
                        hs,
                    );
                    ui.painter().rect_stroke(
                        egui::Rect::from_min_max(
                            pos2(hc.x - 4.0, hc.y - 0.5),
                            pos2(hc.x + 4.0, hc.y + 5.0),
                        ),
                        1.0,
                        Stroke::new(1.3_f32, home_fg),
                        egui::StrokeKind::Inside,
                    );
                    if home_resp
                        .on_hover_text("Start Screen & Recent Libraries")
                        .clicked()
                    {
                        self.workspace = if on_start && self.has_opened_workspace {
                            WorkspaceMode::Library
                        } else {
                            WorkspaceMode::Start
                        };
                    }

                    ui.separator();

                    // 3. Active Library Tab Pill + "+" Open Library button (like SliceCraft "Plate 1 +")
                    let lib_short: String = if self.library_name.chars().count() > 18 {
                        let mut s: String = self.library_name.chars().take(17).collect();
                        s.push('…');
                        s
                    } else {
                        self.library_name.clone()
                    };
                    let lib_pill = ui
                        .add(
                            egui::Button::new(
                                RichText::new(&lib_short)
                                    .size(12.0)
                                    .color(if !on_start {
                                        palette.text_primary
                                    } else {
                                        palette.text_secondary
                                    }),
                            )
                            .fill(if !on_start {
                                palette.bg_elevated
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if !on_start {
                                    palette.border_hairline
                                } else {
                                    Color32::TRANSPARENT
                                },
                            ))
                            .corner_radius(RADIUS),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Switch to Active Library");
                    if lib_pill.hovered() {
                        any_interactive_hovered = true;
                    }
                    if lib_pill.clicked() {
                        self.workspace = WorkspaceMode::Library;
                        self.has_opened_workspace = true;
                    }

                    let plus_btn = ui
                        .add(
                            egui::Button::new(
                                RichText::new("+")
                                    .size(13.0)
                                    .strong()
                                    .color(palette.text_secondary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(4.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Open Calibre Library Folder (Ctrl+O)");
                    if plus_btn.hovered() {
                        any_interactive_hovered = true;
                    }
                    if plus_btn.clicked() {
                        self.open_library_picker();
                    }

                    // 4. Workspace Mode Pills (List / Grid / Shelf / Browser / Reader) when in workspace
                    if !on_start {
                        ui.separator();
                        for (vm, label) in [
                            (ViewMode::Table, "List"),
                            (ViewMode::CoverGrid, "Cover Grid"),
                            (ViewMode::Bookshelf, "Bookshelf"),
                            (ViewMode::SplitBrowser, "Browser"),
                        ] {
                            let active =
                                self.workspace == WorkspaceMode::Library && self.view_mode == vm;
                            let r = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .size(12.0)
                                            .strong()
                                            .color(if active {
                                                Color32::WHITE
                                            } else {
                                                palette.text_secondary
                                            }),
                                    )
                                    .fill(if active {
                                        palette.accent
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(RADIUS),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.hovered() {
                                any_interactive_hovered = true;
                            }
                            if r.clicked() {
                                self.workspace = WorkspaceMode::Library;
                                self.view_mode = vm;
                            }
                        }

                        let reader_active = self.workspace == WorkspaceMode::Reader;
                        let rdr_btn = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Reader")
                                        .size(12.0)
                                        .strong()
                                        .color(if reader_active {
                                            Color32::WHITE
                                        } else {
                                            palette.text_secondary
                                        }),
                                )
                                .fill(if reader_active {
                                    palette.accent
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Open Native Document Viewer (V)");
                        if rdr_btn.hovered() {
                            any_interactive_hovered = true;
                        }
                        if rdr_btn.clicked() {
                            if self.reader_state.is_some() {
                                self.workspace = WorkspaceMode::Reader;
                            } else if let Some(id) = self.primary_selected {
                                self.open_reader_for(id, None, 0);
                            }
                        }
                    }

                    // 5. Right-aligned controls + draggable / double-click-maximize middle region
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        // Close button (coral hover)
                        let (close_r, close_resp) =
                            ui.allocate_exact_size(vec2(28.0, 22.0), Sense::click());
                        let close_resp = close_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if close_resp.hovered() {
                            any_interactive_hovered = true;
                            ui.painter().rect_filled(close_r, 4.0, palette.coral);
                        }
                        let close_fg = if close_resp.hovered() {
                            Color32::WHITE
                        } else {
                            palette.text_secondary
                        };
                        paint_animated_icon(
                            ui,
                            close_resp.id.with("win_close_ic"),
                            egui::Rect::from_center_size(close_r.center(), vec2(12.0, 12.0)),
                            Icon::Close,
                            close_fg,
                            close_resp.hovered(),
                        );
                        if close_resp.on_hover_text("Close").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        // Maximize / Restore button
                        let (max_r, max_resp) =
                            ui.allocate_exact_size(vec2(28.0, 22.0), Sense::click());
                        let max_resp = max_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if max_resp.hovered() {
                            any_interactive_hovered = true;
                            ui.painter().rect_filled(max_r, 4.0, palette.bg_hover);
                        }
                        let max_fg = if max_resp.hovered() {
                            palette.text_primary
                        } else {
                            palette.text_secondary
                        };
                        paint_animated_icon(
                            ui,
                            max_resp.id.with(if is_maximized { "win_restore_ic" } else { "win_max_ic" }),
                            egui::Rect::from_center_size(max_r.center(), vec2(11.5, 11.5)),
                            if is_maximized {
                                Icon::Restore
                            } else {
                                Icon::Maximize
                            },
                            max_fg,
                            max_resp.hovered(),
                        );
                        if max_resp
                            .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
                            .clicked()
                        {
                            toggle_max = true;
                        }

                        // Minimize button
                        let (min_r, min_resp) =
                            ui.allocate_exact_size(vec2(28.0, 22.0), Sense::click());
                        let min_resp = min_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if min_resp.hovered() {
                            any_interactive_hovered = true;
                            ui.painter().rect_filled(min_r, 4.0, palette.bg_hover);
                        }
                        let min_fg = if min_resp.hovered() {
                            palette.text_primary
                        } else {
                            palette.text_secondary
                        };
                        paint_animated_icon(
                            ui,
                            min_resp.id.with("win_min_ic"),
                            egui::Rect::from_center_size(min_r.center(), vec2(11.5, 11.5)),
                            Icon::Minimize,
                            min_fg,
                            min_resp.hovered(),
                        );
                        if min_resp.on_hover_text("Minimize").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        ui.separator();

                        // Theme pill ("Solid Dark" / "Solid Light" with crisp vector sun/moon icon)
                        let theme_lbl = if self.prefs.dark_mode {
                            "Solid Dark"
                        } else {
                            "Solid Light"
                        };
                        let theme_ic = if self.prefs.dark_mode {
                            Icon::Moon
                        } else {
                            Icon::Sun
                        };
                        let (theme_r, theme_resp) =
                            ui.allocate_exact_size(vec2(88.0, 23.0), Sense::click());
                        let theme_resp = theme_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if theme_resp.hovered() {
                            any_interactive_hovered = true;
                        }
                        ui.painter().rect(
                            theme_r,
                            5.0,
                            if theme_resp.hovered() {
                                palette.bg_hover
                            } else {
                                palette.bg_elevated
                            },
                            Stroke::new(1.0_f32, palette.border_hairline),
                            egui::StrokeKind::Inside,
                        );
                        paint_animated_icon(
                            ui,
                            theme_resp.id.with(("theme_ic", self.prefs.dark_mode)),
                            egui::Rect::from_center_size(
                                pos2(theme_r.left() + 13.0, theme_r.center().y),
                                vec2(13.0, 13.0),
                            ),
                            theme_ic,
                            if theme_resp.hovered() {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            },
                            theme_resp.hovered(),
                        );
                        ui.painter().text(
                            pos2(theme_r.left() + 24.0, theme_r.center().y),
                            egui::Align2::LEFT_CENTER,
                            theme_lbl,
                            FontId::proportional(11.5),
                            palette.text_primary,
                        );
                        if theme_resp
                            .on_hover_text("Toggle Solid Dark / Solid Light Theme")
                            .clicked()
                        {
                            self.prefs.dark_mode = !self.prefs.dark_mode;
                        }

                        // "Keys?" shortcut button (matching SliceCraft!)
                        let keys_btn = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Keys?")
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                )
                                .fill(palette.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Keyboard Shortcuts (?)");
                        if keys_btn.hovered() {
                            any_interactive_hovered = true;
                        }
                        if keys_btn.clicked() {
                            self.dialog.active = ActiveDialog::ShortcutsHelp;
                        }

                        // Compact Studio Menu dropdown (keeps all Calibre menus 1 click away!)
                        let menu_resp = ui.menu_button(
                            RichText::new("Menu v")
                                .size(11.5)
                                .color(palette.text_secondary),
                            |ui| {
                                ui.menu_button("Library", |ui| {
                                    if ui.button("Start Screen & Recent Libraries").clicked() {
                                        self.workspace = WorkspaceMode::Start;
                                        }
                                    if ui.button("Open Library Folder… (Ctrl+O)").clicked() {
                                        self.open_library_picker();
                                        }
                                    if ui.button("New Library… (Ctrl+N)").clicked() {
                                        self.create_library_picker();
                                        }
                                    ui.separator();
                                    if ui.button("Add Books… (A)").clicked() {
                                        self.add_books_dialog();
                                        }
                                    if ui.button("Choose / Create Library…").clicked() {
                                        self.dialog.active = ActiveDialog::ChooseLibrary;
                                        }
                                    if ui
                                        .button("Rescan Library Folder… (Ctrl+Shift+R)")
                                        .clicked()
                                    {
                                        self.start_library_rescan(None);
                                        }
                                    if ui.button("Library Maintenance / Repair SQLite…").clicked() {
                                        self.start_integrity_check();
                                        }
                                    if ui.button("Custom Columns…").clicked() {
                                        self.dialog.active = ActiveDialog::CustomColumns;
                                        }
                                    if ui.button("Restore Deleted Books (Trash)…").clicked() {
                                        self.dialog.active = ActiveDialog::TrashRestore;
                                        }
                                    ui.separator();
                                    if ui.button("Create Catalog (CSV/BibTeX/HTML)…").clicked() {
                                        self.dialog.active = ActiveDialog::CreateCatalog;
                                        }
                                });
                                ui.menu_button("Edit", |ui| {
                                    if ui.button("Edit Metadata (E)").clicked() {
                                        if let Some(id) = self.primary_selected {
                                            if let Some(b) =
                                                self.books.iter().find(|x| x.id == id).cloned()
                                            {
                                                self.dialog.open_edit_metadata(&b);
                                            }
                                        }
                                        }
                                    if ui.button("Bulk Edit Selected Books").clicked() {
                                        self.dialog.active = ActiveDialog::BulkEditMetadata;
                                        }
                                    if ui.button("Edit Book / Tweak ePub (T)").clicked() {
                                        if let Some(id) = self.primary_selected {
                                            self.open_editor_for(id, EditorTab::Code);
                                        }
                                        }
                                    if ui.button("Edit Table of Contents (K)").clicked() {
                                        if let Some(id) = self.primary_selected {
                                            self.open_editor_for(id, EditorTab::Toc);
                                        }
                                        }
                                    if ui.button("Polish Book & Embed Metadata (P)").clicked() {
                                        if let Some(id) = self.primary_selected {
                                            self.dialog.active = ActiveDialog::PolishBook(id);
                                        }
                                        }
                                    ui.separator();
                                    if ui.button("Tag & Author Mapper…").clicked() {
                                        self.dialog.active = ActiveDialog::TagAuthorMapper;
                                        }
                                    if ui.button("Preferences (Ctrl+P)").clicked() {
                                        self.dialog.active = ActiveDialog::Preferences;
                                        }
                                });
                                ui.menu_button("Tools", |ui| {
                                    if ui.button("Full-Text Search (Ctrl+/)").clicked() {
                                        self.dialog.active = ActiveDialog::FullTextSearch;
                                        }
                                    if ui.button("Browse Annotations (B)").clicked() {
                                        self.dialog.active = ActiveDialog::BrowseAnnotations;
                                        }
                                    if ui.button("Browse Category Notes (Ctrl+Shift+N)").clicked()
                                    {
                                        self.dialog.active = ActiveDialog::BrowseNotes;
                                        }
                                    if ui.button("Virtual Libraries & Saved Searches").clicked() {
                                        self.dialog.active = ActiveDialog::VirtualLibraries;
                                        }
                                    if ui.button("Template Tester").clicked() {
                                        self.dialog.active = ActiveDialog::TemplateTester;
                                        }
                                    ui.separator();
                                    if ui.button("Fetch News / RSS (F)").clicked() {
                                        self.dialog.active = ActiveDialog::FetchNews;
                                        }
                                    if ui.button("Get Books Catalog (G)").clicked() {
                                        self.dialog.active = ActiveDialog::GetBooks;
                                        }
                                    if ui.button("Connect / Share (Content Server)").clicked() {
                                        self.dialog.active = ActiveDialog::ContentServer;
                                        }
                                });
                                ui.separator();
                                if ui.button("Background Jobs Log").clicked() {
                                    self.dialog.active = ActiveDialog::JobsLog;
                                }
                            },
                        );
                        if menu_resp.response.hovered() {
                            any_interactive_hovered = true;
                        }

                        // Inspector & Browser panel toggles (matching SliceCraft picture-6.png!)
                        if !on_start {
                            let insp_btn = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Inspector").size(11.5).color(
                                            if self.prefs.show_book_details {
                                                palette.text_primary
                                            } else {
                                                palette.text_muted
                                            },
                                        ),
                                    )
                                    .fill(if self.prefs.show_book_details {
                                        palette.bg_elevated
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if self.prefs.show_book_details {
                                            palette.border_strong
                                        } else {
                                            palette.border_hairline
                                        },
                                    ))
                                    .corner_radius(RADIUS),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Toggle Book Details Inspector");
                            if insp_btn.hovered() {
                                any_interactive_hovered = true;
                            }
                            if insp_btn.clicked() {
                                self.prefs.show_book_details = !self.prefs.show_book_details;
                            }

                            let br_btn = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Tags").size(11.5).color(
                                            if self.prefs.show_tag_browser {
                                                palette.text_primary
                                            } else {
                                                palette.text_muted
                                            },
                                        ),
                                    )
                                    .fill(if self.prefs.show_tag_browser {
                                        palette.bg_elevated
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if self.prefs.show_tag_browser {
                                            palette.border_strong
                                        } else {
                                            palette.border_hairline
                                        },
                                    ))
                                    .corner_radius(RADIUS),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Toggle Tag Browser Panel");
                            if br_btn.hovered() {
                                any_interactive_hovered = true;
                            }
                            if br_btn.clicked() {
                                self.prefs.show_tag_browser = !self.prefs.show_tag_browser;
                            }
                        }

                        // Remaining empty titlebar span: double-click maximizes/restores; real drag (>5px) moves window!
                        let drag_w = ui.available_width().max(24.0);
                        let (_, drag_resp) =
                            ui.allocate_exact_size(vec2(drag_w, 24.0), Sense::click_and_drag());
                        if drag_resp.double_clicked() {
                            toggle_max = true;
                        } else if drag_resp.dragged_by(egui::PointerButton::Primary) {
                            let moved_enough = ctx.input(|i| {
                                match (i.pointer.press_origin(), i.pointer.latest_pos()) {
                                    (Some(a), Some(b)) => a.distance(b) > 5.0,
                                    _ => false,
                                }
                            });
                            if moved_enough {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        }
                    });
                });
            });

        // Full-top-bar fallback: double-clicking ANY empty spot on the top bar maximizes/restores!
        if !toggle_max && !any_interactive_hovered {
            let dbl_in_bar = ctx.input(|i| {
                i.pointer.button_double_clicked(egui::PointerButton::Primary)
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| bar_resp.response.rect.contains(p))
            });
            if dbl_in_bar {
                toggle_max = true;
            }
        }

        if toggle_max {
            self.toggle_window_maximize(ctx);
        }
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui, palette: &ArtCraftPalette) {
        egui::Frame::NONE
            .fill(palette.bg_panel)
            .stroke(Stroke::new(1.0_f32, palette.border_hairline))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if studio_tool_button(
                        ui,
                        Icon::AddBook,
                        "Add",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Add e-books from disk (A)")
                    .clicked()
                    {
                        self.add_books_dialog();
                    }

                    if studio_tool_button(
                        ui,
                        Icon::EditMetadata,
                        "Edit",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Edit single or bulk metadata (E)")
                    .clicked()
                    {
                        if self.selected_ids.len() > 1 {
                            self.dialog.active = ActiveDialog::BulkEditMetadata;
                        } else if let Some(id) = self.primary_selected {
                            if let Some(b) = self.books.iter().find(|x| x.id == id).cloned() {
                                self.dialog.open_edit_metadata(&b);
                            }
                        }
                    }

                    if studio_tool_button(
                        ui,
                        Icon::Convert,
                        "Convert",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Convert between EPUB, PDF, HTML, MD, TXT, AZW3, MOBI (C)")
                    .clicked()
                    {
                        if let Some(id) = self.primary_selected {
                            self.open_convert_dialog_for(id);
                        }
                    }

                    if studio_tool_button(
                        ui,
                        Icon::ReadBook,
                        "View",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Open built-in Native Document Viewer (V)")
                    .clicked()
                    {
                        if let Some(id) = self.primary_selected {
                            self.open_reader_for(id, None, 0);
                        }
                    }

                    ui.separator();

                    if studio_tool_button(
                        ui,
                        Icon::SendDevice,
                        "Device",
                        false,
                        palette.emerald,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Send selected books to e-reader device (D)")
                    .clicked()
                    {
                        self.dialog.active = ActiveDialog::SendToDevice;
                    }

                    if studio_tool_button(
                        ui,
                        Icon::SaveDisk,
                        "Save",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Save to disk with Calibre template (S)")
                    .clicked()
                    {
                        self.dialog.active = ActiveDialog::SaveToDisk;
                    }

                    if studio_tool_button(
                        ui,
                        Icon::EditCode,
                        "Code",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Tweak ePub XHTML/CSS/OPF & ToC Editor (T)")
                    .clicked()
                    {
                        if let Some(id) = self.primary_selected {
                            self.open_editor_for(id, EditorTab::Code);
                        }
                    }

                    if studio_tool_button(
                        ui,
                        Icon::Polish,
                        "Polish",
                        false,
                        palette.violet,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Polish book, smarten punctuation & embed metadata (P)")
                    .clicked()
                    {
                        if let Some(id) = self.primary_selected {
                            self.dialog.active = ActiveDialog::PolishBook(id);
                        }
                    }

                    ui.separator();

                    if studio_tool_button(
                        ui,
                        Icon::News,
                        "News",
                        false,
                        palette.amber,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Fetch RSS News periodicals (F)")
                    .clicked()
                    {
                        self.dialog.active = ActiveDialog::FetchNews;
                    }

                    if studio_tool_button(
                        ui,
                        Icon::Store,
                        "Store",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .on_hover_text("Search open e-book catalogs (G)")
                    .clicked()
                    {
                        self.dialog.active = ActiveDialog::GetBooks;
                    }

                    if studio_tool_button(
                        ui,
                        Icon::Trash,
                        "",
                        false,
                        palette.coral,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.coral,
                        palette.text_secondary,
                    )
                    .on_hover_text("Remove selected book(s) to Trash (Del)")
                    .clicked()
                    {
                        self.remove_selected_books(None);
                    }

                    // Right-aligned primary SliceCraft CTA buttons ("Read Book" in electric blue + "Share" + Settings)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_tool_button(
                            ui,
                            Icon::Settings,
                            "",
                            false,
                            palette.accent,
                            palette.border_strong,
                            palette.bg_hover,
                            palette.text_primary,
                            palette.text_secondary,
                        )
                        .on_hover_text("Preferences (Ctrl+P)")
                        .clicked()
                        {
                            self.dialog.active = ActiveDialog::Preferences;
                        }

                        if ui
                            .add_sized(
                                vec2(96.0, 28.0),
                                egui::Button::new(
                                    RichText::new(if self.server.is_running() {
                                        "● Sharing"
                                    } else {
                                        "Share / OPDS"
                                    })
                                    .size(12.0)
                                    .color(if self.server.is_running() {
                                        palette.emerald
                                    } else {
                                        palette.text_primary
                                    }),
                                )
                                .fill(palette.bg_elevated)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if self.server.is_running() {
                                        palette.emerald
                                    } else {
                                        palette.border_strong
                                    },
                                ))
                                .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Connect / Share local HTTP & OPDS Content Server")
                            .clicked()
                        {
                            self.dialog.active = ActiveDialog::ContentServer;
                        }

                        if ui
                            .add_sized(
                                vec2(104.0, 28.0),
                                egui::Button::new(
                                    RichText::new("Read Book")
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(palette.accent)
                                .stroke(Stroke::new(1.0_f32, palette.accent))
                                .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Open selected book in Native Document Viewer (V)")
                            .clicked()
                        {
                            if let Some(id) = self.primary_selected {
                                self.open_reader_for(id, None, 0);
                            }
                        }
                    });
                });
            });
    }

    fn show_search_bar(&mut self, ui: &mut egui::Ui, palette: &ArtCraftPalette) {
        egui::Frame::NONE
            .fill(palette.bg_elevated)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Virtual Library pill selector
                    let vl_label = self
                        .active_vl
                        .as_deref()
                        .unwrap_or("VL: All Books");
                    egui::ComboBox::from_id_salt("vl_quick_combo")
                        .width(142.0)
                        .selected_text(
                            RichText::new(vl_label)
                                .font(FontId::monospace(10.5))
                                .color(if self.active_vl.is_some() {
                                    palette.violet
                                } else {
                                    palette.text_secondary
                                }),
                        )
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(self.active_vl.is_none(), "All Books")
                                .clicked()
                            {
                                self.active_vl = None;
                            }
                            for vl in &self.virtual_libraries {
                                if ui
                                    .selectable_label(
                                        self.active_vl.as_deref() == Some(vl.name.as_str()),
                                        &vl.name,
                                    )
                                    .clicked()
                                {
                                    self.active_vl = Some(vl.name.clone());
                                }
                            }
                        });

                    // Main Calibre Search Box
                    let right_controls_w = 276.0;
                    let search_w = (ui.available_width() - right_controls_w).max(160.0);
                    let (sr, s_ic_resp) = ui.allocate_exact_size(vec2(14.5, 14.5), Sense::hover());
                    let search_edit_resp = ui.add_sized(
                        vec2(search_w, 23.0),
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search library… (e.g. author:Soler rating:>=4 format:epub tag:Rust -marked:false)")
                            .font(FontId::proportional(12.0)),
                    );
                    paint_animated_icon(
                        ui,
                        s_ic_resp.id.with("search_ic"),
                        sr,
                        Icon::Search,
                        if search_edit_resp.has_focus() || s_ic_resp.hovered() {
                            palette.accent
                        } else {
                            palette.text_muted
                        },
                        s_ic_resp.hovered() || search_edit_resp.has_focus(),
                    );

                    if !self.search_query.is_empty() && ui.small_button("×").clicked() {
                        self.search_query.clear();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if studio_tool_button(
                            ui,
                            Icon::Random,
                            "",
                            false,
                            palette.accent,
                            palette.border_strong,
                            palette.bg_hover,
                            palette.text_primary,
                            palette.text_muted,
                        )
                        .on_hover_text("Pick a random book")
                        .clicked()
                            && !self.books.is_empty()
                        {
                            let idx = (Local::now().timestamp_subsec_nanos() as usize)
                                % self.books.len();
                            let bid = self.books[idx].id;
                            self.select_single(bid);
                        }

                        if studio_tool_button(
                            ui,
                            Icon::Fts,
                            "Full-Text",
                            false,
                            palette.accent,
                            palette.border_strong,
                            palette.bg_hover,
                            palette.text_primary,
                            palette.text_secondary,
                        )
                        .on_hover_text("Search full text across all books (Ctrl+/)")
                        .clicked()
                        {
                            self.dialog.active = ActiveDialog::FullTextSearch;
                        }

                        if ui
                            .selectable_label(
                                self.prefs.highlight_search_mode,
                                RichText::new("Highlight")
                                    .font(FontId::monospace(10.0))
                                    .color(if self.prefs.highlight_search_mode {
                                        palette.amber
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .on_hover_text("Highlight matching books instead of hiding non-matches")
                            .clicked()
                        {
                            self.prefs.highlight_search_mode = !self.prefs.highlight_search_mode;
                        }

                        if !self.search_query.trim().is_empty()
                            && ui
                                .small_button(RichText::new("Save Search").size(10.5))
                                .clicked()
                        {
                            let q = self.search_query.trim().to_owned();
                            self.saved_searches.push(SavedSearch {
                                name: q.chars().take(22).collect(),
                                query: q,
                            });
                            self.notify("Saved search expression.");
                        }
                    });
                });
            });
    }
}

/// Enable smooth 8-direction edge/corner resizing and a crisp 1px outer studio border
/// when running with OS decorations disabled (`with_decorations(false)`).
fn handle_frameless_window_resize(ctx: &Context, palette: &ArtCraftPalette) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }

    let screen = ctx.content_rect();
    // Crisp 1px outer hairline border separating the frameless studio window from the desktop
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("artcraft_frameless_border"),
    ))
    .rect_stroke(
        screen,
        0.0,
        Stroke::new(1.0_f32, palette.border_strong),
        egui::StrokeKind::Inside,
    );

    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    let edge = 5.0;
    let left = pos.x <= screen.left() + edge;
    let right = pos.x >= screen.right() - edge;
    let top = pos.y <= screen.top() + edge;
    let bottom = pos.y >= screen.bottom() - edge;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}
