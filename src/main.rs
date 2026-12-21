mod db;
mod ebook;
mod icons;
mod model;
mod recent;
mod search;
mod server;
mod theme;
mod ui;
mod viewer_engine;

use std::path::PathBuf;
use std::sync::Arc;
use ui::FerriShelvesApp;

fn parse_cli_args() -> (Option<PathBuf>, Option<PathBuf>, bool, bool) {
    let mut args = std::env::args().skip(1);
    let mut screenshot_path = None;
    let mut library_path = None;
    let mut start_in_reader = false;
    let mut force_start_screen = false;

    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            if let Some(p) = args.next() {
                screenshot_path = Some(PathBuf::from(p));
            }
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot_path = Some(PathBuf::from(rest));
        } else if arg == "--library" {
            if let Some(p) = args.next() {
                library_path = Some(PathBuf::from(p));
            }
        } else if let Some(rest) = arg.strip_prefix("--library=") {
            library_path = Some(PathBuf::from(rest));
        } else if arg == "--open-reader" {
            start_in_reader = true;
        } else if arg == "--start-screen" {
            force_start_screen = true;
        }
    }
    (library_path, screenshot_path, start_in_reader, force_start_screen)
}

/// Generate a crisp 128x128 geometric FerriShelves studio icon (RGBA).
fn create_ferrishelves_icon() -> egui::IconData {
    let size: u32 = 128;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let set_px = |buf: &mut [u8], x: u32, y: u32, col: [u8; 4]| {
        if x < size && y < size {
            let idx = ((y * size + x) * 4) as usize;
            buf[idx..idx + 4].copy_from_slice(&col);
        }
    };

    let bg = [18, 20, 26, 255];
    let cobalt = [79, 139, 255, 255];
    let cobalt_deep = [42, 86, 178, 255];
    let white = [242, 245, 250, 255];
    let amber = [235, 173, 62, 255];

    // Rounded-square studio badge (radius 18)
    let r = 18.0_f32;
    let max = (size - 1) as f32;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;
            let dx = if fx < r {
                r - fx
            } else if fx > max - r {
                fx - (max - r)
            } else {
                0.0
            };
            let dy = if fy < r {
                r - fy
            } else if fy > max - r {
                fy - (max - r)
            } else {
                0.0
            };
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r {
                let border = dist >= r - 3.0 || x < 4 || x >= size - 4 || y < 4 || y >= size - 4;
                set_px(&mut rgba, x, y, if border { cobalt } else { bg });
            }
        }
    }

    // Cobalt book cover slab + architectural spine
    for y in 26..102 {
        for x in 28..100 {
            if x < 42 {
                set_px(&mut rgba, x, y, cobalt_deep);
            } else if x < 45 {
                set_px(&mut rgba, x, y, white);
            } else {
                set_px(&mut rgba, x, y, cobalt);
            }
        }
    }

    // Minimalist white page lines on cover
    for y in [42..47, 54..58, 64..68] {
        for py in y {
            for px in 54..90 {
                set_px(&mut rgba, px, py, white);
            }
        }
    }
    // Warm ArtCraft amber bookmark ribbon at bottom-right
    for y in 78..94 {
        for x in 54..74 {
            set_px(&mut rgba, x, y, amber);
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// On Linux/Wayland (KDE Plasma / GNOME), compositors resolve window icons by matching
/// `xdg_toplevel.app_id` against `$XDG_DATA_HOME/applications/<app_id>.desktop`.
/// Registering our icon and desktop entry at interactive startup ensures the taskbar and titlebar
/// show FerriShelves's real geometric icon instead of the generic Wayland placeholder.
#[cfg(target_os = "linux")]
fn ensure_linux_wayland_icon(icon: &egui::IconData) {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let Some(base) = data_home else {
        return;
    };

    let icon_dir = base.join("icons/hicolor/128x128/apps");
    let icon_path = icon_dir.join("ferrishelves.png");
    if std::fs::create_dir_all(&icon_dir).is_ok() {
        let _ = image::save_buffer(
            &icon_path,
            &icon.rgba,
            icon.width,
            icon.height,
            image::ColorType::Rgba8,
        );
    }

    let app_dir = base.join("applications");
    let desktop_path = app_dir.join("ferrishelves.desktop");
    if std::fs::create_dir_all(&app_dir).is_ok() {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "ferrishelves".to_owned());
        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=FerriShelves\n\
             Comment=Modern Native Rust E-Book Library Studio\n\
             Exec=\"{exe}\"\n\
             Icon={}\n\
             Categories=Office;Viewer;\n\
             StartupWMClass=ferrishelves\n\
             NoDisplay=true\n",
            icon_path.display()
        );
        let _ = std::fs::write(&desktop_path, content);
    }
}

fn main() -> eframe::Result<()> {
    let (library_path, screenshot_path, start_in_reader, force_start_screen) = parse_cli_args();
    let is_screenshot = screenshot_path.is_some();
    let start_on_welcome =
        force_start_screen || (!is_screenshot && library_path.is_none() && !start_in_reader);

    let icon = create_ferrishelves_icon();
    #[cfg(target_os = "linux")]
    if !is_screenshot {
        ensure_linux_wayland_icon(&icon);
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FerriShelves — E-Book Library")
        .with_app_id("ferrishelves")
        .with_icon(Arc::new(icon))
        .with_decorations(false)
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([920.0, 580.0]);

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg(target_os = "macos")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = if is_screenshot {
        Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }))
    } else {
        None
    };

    #[cfg(not(target_os = "macos"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder,
        ..Default::default()
    };

    eframe::run_native(
        "FerriShelves",
        options,
        Box::new(move |cc| {
            Ok(Box::new(FerriShelvesApp::new(
                cc,
                library_path,
                screenshot_path,
                start_in_reader,
                start_on_welcome,
            )))
        }),
    )
}

#[cfg(test)]
mod tests {
    use crate::db::{
        create_calibre_library, default_starter_library, open_calibre_library,
        persist_book_to_sqlite,
    };
    use crate::ebook::{convert_book, eval_template, export_catalog, import_book_file};
    use crate::model::ConversionOptions;
    use crate::search::{matches_query, run_full_text_search};
    use crate::viewer_engine::{pdf_page_count, render_pdf_page_rgba};

    #[test]
    fn search_query_supports_calibre_prefixes_and_booleans() {
        let snap = default_starter_library();
        let vls = &snap.virtual_libraries;

        let rust_books: Vec<_> = snap
            .books
            .iter()
            .filter(|b| matches_query(b, "tag:Rust AND rating:>=4", vls))
            .collect();
        assert_eq!(rust_books.len(), 2);

        let excluded: Vec<_> = snap
            .books
            .iter()
            .filter(|b| matches_query(b, "author:Soler -title:Observatory", vls))
            .collect();
        assert_eq!(excluded.len(), 1);
        assert!(excluded[0].title.contains("Cartography"));
    }

    #[test]
    fn full_text_search_finds_chapter_passages() {
        let snap = default_starter_library();
        let hits = run_full_text_search(&snap.books, "hairline 1px borders");
        assert!(!hits.is_empty());
    }

    #[test]
    fn sqlite_metadata_db_roundtrip_is_calibre_compatible() {
        let dir = std::env::temp_dir().join(format!("bookcraft_test_{}", uuid::Uuid::new_v4()));
        create_calibre_library(&dir).expect("create metadata.db");
        let snap = default_starter_library();
        let sample = &snap.books[0];
        persist_book_to_sqlite(&dir, sample).expect("persist book");

        let loaded = open_calibre_library(&dir).expect("reopen metadata.db");
        assert_eq!(loaded.books.len(), 1);
        assert_eq!(loaded.books[0].title, sample.title);
        assert_eq!(loaded.books[0].rating, sample.rating);
        assert_eq!(loaded.books[0].authors, sample.authors);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_to_epub_conversion_and_native_pdf_viewer_work_without_crashing() {
        let dir = std::env::temp_dir().join(format!("bookcraft_pdf_{}", uuid::Uuid::new_v4()));
        let mut snap = default_starter_library();
        let book = &mut snap.books[0];

        // 1. Produce a real PDF on disk
        let mut pdf_opts = ConversionOptions::default();
        pdf_opts.output_format = "PDF".to_owned();
        let pdf_fmt = convert_book(book, &pdf_opts, &dir).expect("generate sample pdf");
        let pdf_path = pdf_fmt.path.clone().expect("pdf path");
        assert!(pdf_page_count(&pdf_path) >= 1);

        // 2. Render PDF page 1 natively to RGBA when poppler-utils (`pdftoppm`) is installed;
        //    on runners without poppler-utils (e.g. Windows/macOS CI), verify graceful fallback.
        match render_pdf_page_rgba(&pdf_path, 1, 96) {
            Ok((w, h, rgba)) => {
                assert!(w > 100 && h > 100 && rgba.len() == w * h * 4);
            }
            Err(e) => {
                assert!(
                    std::process::Command::new("pdftoppm").arg("-v").output().is_err(),
                    "pdftoppm is installed yet render_pdf_page_rgba failed: {e}"
                );
                assert!(
                    e.contains("PDF renderer unavailable"),
                    "unexpected PDF renderer fallback error: {e}"
                );
            }
        }

        // 3. Import that real PDF fresh & convert PDF -> EPUB
        let mut imported_pdf = import_book_file(&pdf_path, 99, None).expect("import pdf");
        let mut epub_opts = ConversionOptions::default();
        epub_opts.output_format = "EPUB".to_owned();
        let epub_fmt = convert_book(&mut imported_pdf, &epub_opts, &dir).expect("convert pdf to epub");
        assert!(epub_fmt.size_bytes > 500);
        assert!(epub_fmt.path.as_ref().unwrap().exists());

        // 4. Verify CSV catalog & template evaluation
        let csv_path = dir.join("catalog.csv");
        let exported = export_catalog(&snap.books, "CSV", &csv_path).expect("export csv");
        assert_eq!(exported, snap.books.len());
        let tpl = eval_template("{author_sort}/{series_index:02d} - {title}", &snap.books[0]);
        assert!(tpl.contains("01 - Grid Systems"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn calibre_sorting_rules_handle_prefixes_suffixes_copywords_and_articles() {
        use crate::db::{make_author_sort, make_title_sort};
        assert_eq!(make_author_sort("Dr. Aris Thorne"), "Thorne, Aris");
        assert_eq!(make_author_sort("John Smith Jr."), "Smith, John Jr.");
        assert_eq!(make_author_sort("Nordic Press"), "Nordic Press");
        assert_eq!(make_author_sort("Soler, Mateo"), "Soler, Mateo");
        assert_eq!(
            make_title_sort("The Clockwork Observatory"),
            "Clockwork Observatory, The"
        );
        assert_eq!(make_title_sort("El Aleph"), "Aleph, El");
    }

    #[test]
    fn rescan_detects_and_imports_orphan_calibre_folders_with_opf() {
        use crate::db::scan_library_directory_for_orphans;

        let dir = std::env::temp_dir().join(format!("bookcraft_rescan_{}", uuid::Uuid::new_v4()));
        create_calibre_library(&dir).expect("create metadata.db");

        // 1. Persist 1 existing book + create its folder on disk
        let snap = default_starter_library();
        let existing = &snap.books[0];
        persist_book_to_sqlite(&dir, existing).expect("persist existing");
        let existing_dir = dir.join(&existing.rel_path);
        std::fs::create_dir_all(&existing_dir).unwrap();
        // Add an unregistered extra TXT format inside the existing book's folder
        std::fs::write(existing_dir.join("notes_edition.txt"), "Extra format text").unwrap();

        // 2. Simulate merging an old Calibre library folder with metadata.opf + cover.jpg + epub
        let orphan1_dir = dir.join("Isaac Asimov/Foundation (42)");
        std::fs::create_dir_all(&orphan1_dir).unwrap();
        std::fs::write(orphan1_dir.join("Foundation - Isaac Asimov.epub"), b"dummy epub").unwrap();
        std::fs::write(orphan1_dir.join("cover.jpg"), b"fakejpg").unwrap();
        std::fs::write(
            orphan1_dir.join("metadata.opf"),
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
    <dc:title>Foundation</dc:title>
    <dc:creator>Isaac Asimov</dc:creator>
    <dc:publisher>Gnome Press</dc:publisher>
    <dc:subject>Sci-Fi</dc:subject>
    <meta name="calibre:series" content="Foundation Saga"/>
    <meta name="calibre:series_index" content="1.0"/>
    <meta name="calibre:rating" content="10"/>
  </metadata>
</package>"#,
        )
        .unwrap();

        // 3. Simulate a second unindexed folder without metadata.opf
        let orphan2_dir = dir.join("Ursula K. Le Guin/Earthsea (88)");
        std::fs::create_dir_all(&orphan2_dir).unwrap();
        std::fs::write(orphan2_dir.join("Earthsea.pdf"), b"%PDF-1.4\n").unwrap();

        // 4. Run rescan against the loaded library
        let loaded_before = open_calibre_library(&dir).expect("load before");
        assert_eq!(loaded_before.books.len(), 1);

        let report = scan_library_directory_for_orphans(&dir, &loaded_before.books, 2);
        assert_eq!(report.orphan_books.len(), 2);
        assert_eq!(report.extra_formats.len(), 1);
        assert_eq!(report.extra_formats[0].format.format, "TXT");

        let found_foundation = report
            .orphan_books
            .iter()
            .find(|c| c.book.title == "Foundation")
            .expect("Foundation recovered from metadata.opf");
        assert!(found_foundation.has_opf);
        assert!(found_foundation.has_cover);
        assert_eq!(found_foundation.book.authors, vec!["Isaac Asimov"]);
        assert_eq!(
            found_foundation.book.series.as_deref(),
            Some("Foundation Saga")
        );
        assert_eq!(found_foundation.book.rating, 10);

        let found_earthsea = report
            .orphan_books
            .iter()
            .find(|c| c.book.title == "Earthsea")
            .expect("Earthsea inferred from folder name");
        assert_eq!(found_earthsea.book.authors, vec!["Ursula K. Le Guin"]);

        // 5. Persist both discovered books into metadata.db and verify reload
        for cand in &report.orphan_books {
            persist_book_to_sqlite(&dir, &cand.book).expect("persist orphan");
        }
        let loaded_after = open_calibre_library(&dir).expect("load after");
        assert_eq!(loaded_after.books.len(), 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn epub_multi_chapter_doc_and_sidecar_extractors_avoid_binary_output() {
        use crate::ebook::{parse_epub_public, write_epub};
        use crate::viewer_engine::{extract_doc_chapters, extract_legacy_ebook_chapters};

        let dir = std::env::temp_dir().join(format!("bookcraft_fmt_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Multi-chapter EPUB roundtrip returns ALL 3 chapters
        let snap = default_starter_library();
        let epub_path = dir.join("multi.epub");
        write_epub(&snap.books[0], &ConversionOptions::default(), &epub_path).unwrap();
        let chapters = parse_epub_public(&epub_path).expect("parse multi-chapter epub");
        assert!(chapters.len() >= 3);

        // 2. RTF-as-DOC extracts clean text with zero RTF control binary noise
        let rtf_doc = dir.join("legacy_rtf.doc");
        std::fs::write(
            &rtf_doc,
            r"{\rtf1\ansi\deff0 {\fonttbl {\f0 Times New Roman;}} First clean paragraph here.\par Second paragraph in legacy doc.}",
        )
        .unwrap();
        let rtf_chs = extract_doc_chapters(&rtf_doc, "Legacy RTF");
        assert!(!rtf_chs.is_empty());
        assert!(rtf_chs[0].content.contains("First clean paragraph"));
        assert!(!rtf_chs[0].content.contains(r"\rtf1"));

        // 3. Companion .mbp sidecar next to an EPUB automatically opens the real multi-chapter book
        let mbp_path = dir.join("multi.mbp");
        std::fs::write(&mbp_path, b"\x00\x01BPK\x00binarysidecar").unwrap();
        let mbp_chs = extract_legacy_ebook_chapters(&mbp_path, "Companion");
        assert!(mbp_chs.len() >= 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_libraries_roundtrip_deduplicates_and_formats_paths() {
        use crate::recent::{
            load_recent_libraries_from, save_recent_libraries_to, upsert_recent_library,
            RecentLibrary,
        };
        use std::path::PathBuf;

        let dir = std::env::temp_dir().join(format!("bookcraft_recent_{}", uuid::Uuid::new_v4()));
        let file = dir.join("recent_libraries.json");

        let mut list: Vec<RecentLibrary> = Vec::new();
        upsert_recent_library(
            &mut list,
            "ebooks".to_owned(),
            PathBuf::from("/tmp/calibre_one"),
            4047,
        );
        upsert_recent_library(
            &mut list,
            "archive".to_owned(),
            PathBuf::from("/tmp/calibre_two"),
            120,
        );
        // Re-opening first library moves it to the top without duplicating
        upsert_recent_library(
            &mut list,
            "ebooks".to_owned(),
            PathBuf::from("/tmp/calibre_one"),
            4050,
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "ebooks");
        assert_eq!(list[0].book_count, 4050);
        assert_eq!(list[0].display_date(), "Today");

        save_recent_libraries_to(&file, &list);
        let reloaded = load_recent_libraries_from(&file);
        assert_eq!(reloaded.len(), 2);
        assert_eq!(reloaded[0].path, PathBuf::from("/tmp/calibre_one"));
        assert_eq!(reloaded[1].path, PathBuf::from("/tmp/calibre_two"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_calibre_library_resolves_parent_folder_and_metadata_db_file() {
        let parent = std::env::temp_dir().join(format!("bookcraft_parent_{}", uuid::Uuid::new_v4()));
        let child = parent.join("My Calibre Library");
        create_calibre_library(&child).expect("create child library");
        let snap = default_starter_library();
        persist_book_to_sqlite(&child, &snap.books[0]).expect("persist book");

        // 1. Opening parent folder auto-detects single child Calibre library
        let from_parent = open_calibre_library(&parent).expect("open from parent");
        assert_eq!(from_parent.books.len(), 1);
        assert_eq!(from_parent.name, "My Calibre Library");

        // 2. Opening metadata.db file directly also works
        let from_file = open_calibre_library(&child.join("metadata.db")).expect("open from file");
        assert_eq!(from_file.books.len(), 1);

        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn sqlite_decompiled_aggregates_match_calibre_native_plugin() {
        use crate::db::register_calibre_sqlite_functions;
        let conn = rusqlite::Connection::open_in_memory().expect("in-memory sqlite");
        register_calibre_sqlite_functions(&conn);
        conn.execute_batch(
            "CREATE TABLE items (ord INTEGER, val TEXT);
             INSERT INTO items VALUES (20, 'Second'), (10, 'First'), (30, 'Third');
             CREATE TABLE ids (k TEXT, v TEXT);
             INSERT INTO ids VALUES ('isbn', '9780140449136'), ('doi', '10.1000/xyz');",
        )
        .unwrap();

        let comma: String = conn
            .query_row("SELECT sortconcat(ord, val) FROM items", [], |r| r.get(0))
            .unwrap();
        let bar: String = conn
            .query_row("SELECT sortconcat_bar(ord, val) FROM items", [], |r| r.get(0))
            .unwrap();
        let amper: String = conn
            .query_row("SELECT sortconcat_amper(ord, val) FROM items", [], |r| r.get(0))
            .unwrap();
        let idents: String = conn
            .query_row("SELECT identifiers_concat(k, v) FROM ids", [], |r| r.get(0))
            .unwrap();

        assert_eq!(comma, "First,Second,Third");
        assert_eq!(bar, "First|Second|Third");
        assert_eq!(amper, "First&Second&Third");
        assert_eq!(idents, "isbn:9780140449136,doi:10.1000/xyz");
    }

    #[test]
    fn repair_calibre_library_recovers_corrupted_sqlite_from_opf_and_creates_backup() {
        use crate::db::{repair_calibre_library, LibraryRepairMode};

        let dir = std::env::temp_dir().join(format!("ferrishelves_repair_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Write a corrupted metadata.db (garbage bytes) + stale WAL sidecar
        std::fs::write(dir.join("metadata.db"), b"NOT_A_VALID_SQLITE_DATABASE_CORRUPTED!!!").unwrap();
        std::fs::write(dir.join("metadata.db-wal"), b"stale_wal_lock").unwrap();

        // 2. Place a real book folder with metadata.opf + EPUB file
        let book_dir = dir.join("Frank Herbert").join("Dune (1)");
        std::fs::create_dir_all(&book_dir).unwrap();
        std::fs::write(book_dir.join("Dune - Frank Herbert.epub"), b"PK\x03\x04fakeepub").unwrap();
        std::fs::write(
            book_dir.join("metadata.opf"),
            r#"<?xml version='1.0' encoding='utf-8'?>
<package xmlns="http://www.idpf.org/2007/opf">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Dune</dc:title>
    <dc:creator>Frank Herbert</dc:creator>
    <dc:publisher>Chilton Books</dc:publisher>
    <meta name="calibre:series" content="Dune Chronicles"/>
    <meta name="calibre:series_index" content="1"/>
    <meta name="calibre:rating" content="10"/>
  </metadata>
</package>"#,
        )
        .unwrap();

        // 3. Run SafeRepairOrRebuild: should back up corrupted DB and rebuild cleanly from OPF
        let rep = repair_calibre_library(&dir, LibraryRepairMode::SafeRepairOrRebuild)
            .expect("repair corrupted library");
        assert!(rep.backup_path.as_ref().is_some_and(|p| p.exists()));
        assert!(!dir.join("metadata.db-wal").exists());
        assert_eq!(rep.integrity_after.to_lowercase(), "ok");
        assert_eq!(rep.books_recovered, 1);
        assert_eq!(rep.opf_files_used, 1);
        assert_eq!(rep.snapshot.books[0].title, "Dune");
        assert_eq!(rep.snapshot.books[0].authors, vec!["Frank Herbert"]);
        assert_eq!(rep.snapshot.books[0].series.as_deref(), Some("Dune Chronicles"));
        assert_eq!(rep.snapshot.books[0].rating, 10);

        // 4. Confirm the repaired metadata.db opens cleanly with open_calibre_library
        let reopened = open_calibre_library(&dir).expect("reopen repaired metadata.db");
        assert_eq!(reopened.books.len(), 1);
        assert_eq!(reopened.books[0].title, "Dune");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persist_and_reload_preserves_languages_sort_and_leaves_no_temp_sidecars() {
        let dir = std::env::temp_dir().join(format!(
            "ferrishelves_lang_atomic_{}",
            uuid::Uuid::new_v4()
        ));
        create_calibre_library(&dir).expect("create metadata.db");

        let mut snap = default_starter_library();
        let mut book = snap.books.remove(0);
        book.authors = vec!["Dr. Aris Thorne".to_owned()];
        book.languages = vec!["spa".to_owned(), "eng".to_owned()];
        book.series = Some("The Meridian".to_owned());
        persist_book_to_sqlite(&dir, &book).expect("persist book atomically");

        let loaded = open_calibre_library(&dir).expect("reload metadata.db");
        assert_eq!(loaded.books.len(), 1);
        assert_eq!(loaded.books[0].languages, vec!["spa", "eng"]);

        let conn = rusqlite::Connection::open(dir.join("metadata.db")).expect("open sqlite");
        let uv: i64 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert!(uv >= 25, "expected Calibre user_version >= 25, got {uv}");
        let author_sort: String = conn
            .query_row(
                "SELECT sort FROM authors WHERE name = 'Dr. Aris Thorne'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(author_sort, "Thorne, Aris");
        let series_sort: String = conn
            .query_row(
                "SELECT sort FROM series WHERE name = 'The Meridian'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(series_sort, "Meridian, The");
        drop(conn);

        // Verify no leftover temp or WAL/SHM/journal sidecar files remain
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(
                !name.contains("ferrishelves-tmp")
                    && !name.contains("ferrishelves-old")
                    && !name.ends_with("-wal")
                    && !name.ends_with("-shm")
                    && !name.ends_with("-journal"),
                "unexpected leftover file: {name}"
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn diagnose_and_safe_repair_corrupted_index_salvages_tables_without_opf_rebuild() {
        use crate::db::{
            diagnose_calibre_database, repair_calibre_library, CorruptionKind, LibraryRepairMode,
        };

        let dir = std::env::temp_dir().join(format!(
            "ferrishelves_idx_corrupt_{}",
            uuid::Uuid::new_v4()
        ));
        create_calibre_library(&dir).expect("create metadata.db");

        let snap = default_starter_library();
        let mut b0 = snap.books[0].clone();
        b0.title = "MARKER_INDEX_CORRUPT_TARGET_001".to_owned();
        b0.languages = vec!["cat".to_owned(), "spa".to_owned()];
        let b1 = snap.books[1].clone();
        let b2 = snap.books[2].clone();
        crate::db::persist_books_batch_to_sqlite(&dir, &[b0, b1, b2]).expect("persist batch");

        // Add a Calibre virtual_libraries preference and a dedicated secondary index
        let db_path = dir.join("metadata.db");
        let (page_size, rootpage) = {
            let conn = rusqlite::Connection::open(&db_path).expect("open db");
            conn.execute(
                "INSERT INTO preferences (key, val) VALUES ('virtual_libraries', ?1)",
                [r#"{"Favorites":"rating:>=4"}"#],
            )
            .unwrap();
            conn.execute_batch("CREATE INDEX idx_books_title_test ON books(title);")
                .unwrap();
            let ps: i64 = conn
                .query_row("PRAGMA page_size;", [], |r| r.get(0))
                .unwrap();
            let rp: i64 = conn
                .query_row(
                    "SELECT rootpage FROM sqlite_master WHERE type='index' AND name='idx_books_title_test'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            (ps as usize, rp as usize)
        };

        // Deterministically flip 1 byte of the marker inside ONLY the index page
        let mut bytes = std::fs::read(&db_path).expect("read db bytes");
        let start = (rootpage - 1) * page_size;
        let end = (start + page_size).min(bytes.len());
        let needle = b"MARKER_INDEX_CORRUPT_TARGET_001";
        let rel_pos = bytes[start..end]
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("marker inside index page");
        bytes[start + rel_pos] = b'X';
        std::fs::write(&db_path, &bytes).expect("write corrupted index");

        // Diagnose should detect the corruption while confirming the books table is still readable
        let diag = diagnose_calibre_database(&dir);
        assert!(!diag.integrity_ok, "expected integrity_check to detect corrupted index");
        assert!(
            matches!(
                diag.corruption_kind,
                CorruptionKind::IndexOrCollationOnly | CorruptionKind::BTreeOrTableCorruption
            ),
            "unexpected corruption kind: {:?}",
            diag.corruption_kind
        );
        let books_tbl = diag
            .table_counts
            .iter()
            .find(|(t, _)| t == "books")
            .expect("books table count present");
        assert_eq!(books_tbl.1.as_ref().copied().ok(), Some(3));

        // SafeRepairOrRebuild should fix via fast SQLite repair WITHOUT scanning OPFs
        let rep = repair_calibre_library(&dir, LibraryRepairMode::SafeRepairOrRebuild)
            .expect("safe repair corrupted index");
        assert_eq!(rep.integrity_after, "ok");
        assert_eq!(rep.books_recovered, 3);
        assert_eq!(
            rep.opf_files_used, 0,
            "expected fast SQLite repair without OPF rebuild"
        );
        assert!(rep.backup_path.as_ref().is_some_and(|p| p.exists()));

        let recovered_b0 = rep
            .snapshot
            .books
            .iter()
            .find(|b| b.title == "MARKER_INDEX_CORRUPT_TARGET_001")
            .expect("marker book recovered");
        assert_eq!(recovered_b0.languages, vec!["cat", "spa"]);
        assert!(
            rep.snapshot
                .virtual_libraries
                .iter()
                .any(|vl| vl.name == "Favorites"),
            "virtual_libraries preference should be preserved"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parallel_opf_rebuild_preserves_ids_uuids_cover_flag_and_supports_cancel() {
        use crate::db::{
            repair_calibre_library_with_progress, LibraryRepairMode, RepairProgress,
        };
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};

        let dir = std::env::temp_dir().join(format!(
            "ferrishelves_parallel_opf_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        // Create 20 book folders with metadata.opf (including calibre id & uuid).
        // Half have cover.jpg and half do NOT.
        let mut expected_pairs = Vec::new();
        for i in 1..=20_i64 {
            let calibre_id = 100 + i;
            let book_uuid = format!("00000000-0000-4000-8000-{calibre_id:012}");
            let bdir = dir.join(format!("Author {i}")).join(format!("Book {i} ({calibre_id})"));
            std::fs::create_dir_all(&bdir).unwrap();
            std::fs::write(bdir.join(format!("Book_{i}.epub")), b"dummy").unwrap();
            if i % 2 == 0 {
                std::fs::write(bdir.join("cover.jpg"), b"fakejpg").unwrap();
            }
            let opf = format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
    <dc:identifier opf:scheme="calibre">{calibre_id}</dc:identifier>
    <dc:identifier opf:scheme="uuid">{book_uuid}</dc:identifier>
    <dc:title>Book {i}</dc:title>
    <dc:creator>Author {i}</dc:creator>
    <dc:language>spa</dc:language>
  </metadata>
</package>"#
            );
            std::fs::write(bdir.join("metadata.opf"), opf).unwrap();
            expected_pairs.push((calibre_id, book_uuid, i % 2 == 0));
        }

        // 1. Run parallel FullRebuildFromOpf with progress reporting
        let progress_events: Arc<Mutex<Vec<RepairProgress>>> = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&progress_events);
        let on_progress = move |p: RepairProgress| {
            events_cb.lock().unwrap().push(p);
        };

        let rep = repair_calibre_library_with_progress(
            &dir,
            LibraryRepairMode::FullRebuildFromOpf,
            None,
            Some(&on_progress),
        )
        .expect("parallel OPF rebuild");

        assert_eq!(rep.integrity_after, "ok");
        assert_eq!(rep.books_recovered, 20);
        assert_eq!(rep.opf_files_used, 20);
        assert!(
            !progress_events.lock().unwrap().is_empty(),
            "expected live progress callbacks during rebuild"
        );

        for (cid, uuid, expect_cover) in expected_pairs {
            let b = rep
                .snapshot
                .books
                .iter()
                .find(|x| x.id == cid)
                .expect("preserved calibre id");
            assert_eq!(b.uuid, uuid);
            assert_eq!(b.languages, vec!["spa"]);
            assert_eq!(b.has_cover, expect_cover);
        }

        // 2. Verify pre-set cancel token aborts cleanly without damaging existing metadata.db
        let cancel = Arc::new(AtomicBool::new(true));
        let err = repair_calibre_library_with_progress(
            &dir,
            LibraryRepairMode::FullRebuildFromOpf,
            Some(&cancel),
            None,
        )
        .err()
        .expect("expected cancellation error");
        assert!(
            err.to_ascii_lowercase().contains("cancelled"),
            "unexpected cancel error: {err}"
        );

        let still_ok = open_calibre_library(&dir).expect("existing DB untouched after cancel");
        assert_eq!(still_ok.books.len(), 20);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_animateicons_compile_and_evaluate_cleanly() {
        use crate::icons::{compiled_icon, Icon};

        let mut strokes = Vec::new();
        for &icon in Icon::ALL {
            let compiled = compiled_icon(icon.to_animateicon())
                .unwrap_or_else(|| panic!("animateicon failed to compile for {icon:?}"));
            strokes.clear();
            compiled.evaluate_into(false, 0.0, 1.0, &mut strokes);
            assert!(
                !strokes.is_empty(),
                "expected non-empty resting strokes for {icon:?}"
            );
            strokes.clear();
            compiled.evaluate_into(true, compiled.total_duration * 0.5, 1.0, &mut strokes);
            assert!(
                !strokes.is_empty(),
                "expected non-empty animated strokes for {icon:?}"
            );
        }
    }
}
