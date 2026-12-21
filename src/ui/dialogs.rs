use crate::db::{
    make_author_sort, make_title_sort, sanitize_filename, LibraryRepairMode,
    LibraryRescanReport, RepairProgress,
};
use crate::ebook::{
    apply_mapper_rules, eval_template, export_catalog, fetch_news_book, generate_cover_png,
    polish_book, save_book_to_disk, search_open_book_catalog,
};
use crate::model::{
    Annotation, AppPreferences, BackgroundJob, Book, BookFormat, CatalogItemResult, CategoryNote,
    Chapter, ConversionOptions, CoverTemplate, CustomColumn, FtsHit, MapperRule, NewsFeed,
    SavedSearch, TrashEntry, VirtualLibrary, CONVERT_OUTPUT_FORMATS,
};
use crate::search::run_full_text_search;
use crate::server::ContentServer;
use crate::theme::{ArtCraftPalette, RADIUS};
use chrono::Local;
use egui::{vec2, Context, FontId, RichText, ScrollArea, Stroke};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveDialog {
    None,
    EditMetadata(i64),
    BulkEditMetadata,
    ConvertBook(i64),
    FullTextSearch,
    BrowseAnnotations,
    BrowseNotes,
    PolishBook(i64),
    CreateCatalog,
    SaveToDisk,
    SendToDevice,
    FetchNews,
    GetBooks,
    ContentServer,
    ChooseLibrary,
    RescanLibrary,
    LibraryMaintenance,
    CustomColumns,
    TrashRestore,
    TagAuthorMapper,
    VirtualLibraries,
    TemplateTester,
    Preferences,
    ShortcutsHelp,
    JobsLog,
}

#[derive(Default)]
pub struct MetadataDraft {
    pub title: String,
    pub authors: String,
    pub series: String,
    pub series_index: f64,
    pub rating_stars: u8,
    pub tags: String,
    pub publisher: String,
    pub pubdate: String,
    pub languages: String,
    pub isbn: String,
    pub comments: String,
    pub cover_hue: u16,
    pub cover_template: Option<CoverTemplate>,
    pub custom_values: BTreeMap<String, String>,
}

#[derive(Default)]
pub struct BulkDraft {
    pub add_tags: String,
    pub remove_tags: String,
    pub publisher: String,
    pub series: String,
    pub set_rating: bool,
    pub rating_stars: u8,
    pub language: String,
}

pub struct DialogState {
    pub active: ActiveDialog,
    pub meta_draft: MetadataDraft,
    pub bulk_draft: BulkDraft,
    pub convert_opts: ConversionOptions,
    pub convert_tab: usize,
    pub fts_query: String,
    pub fts_hits: Vec<FtsHit>,
    pub polish_smarten: bool,
    pub polish_jacket: bool,
    pub polish_embed: bool,
    pub catalog_format: String,
    pub store_query: String,
    pub store_results: Vec<CatalogItemResult>,
    pub maintenance_report: Vec<String>,
    pub new_col_label: String,
    pub new_col_name: String,
    pub new_col_type: String,
    pub new_vl_name: String,
    pub new_vl_query: String,
    pub new_ss_name: String,
    pub new_ss_query: String,
    pub template_expr: String,
    pub mapper_rules: Vec<MapperRule>,
    pub new_rule_field: String,
    pub new_rule_pattern: String,
    pub new_rule_action: String,
    pub new_rule_replacement: String,
    pub new_feed_title: String,
    pub new_feed_url: String,
    pub new_feed_category: String,
    pub note_category: String,
    pub note_item: String,
    pub note_text: String,
    pub rescan_report: Option<LibraryRescanReport>,
    pub rescan_in_progress: bool,
    pub rescan_progress: Option<RepairProgress>,
    pub rescan_filter: String,
    pub repair_in_progress: bool,
    pub repair_progress: Option<RepairProgress>,
    pub integrity_in_progress: bool,
}

impl Default for DialogState {
    fn default() -> Self {
        Self {
            active: ActiveDialog::None,
            meta_draft: MetadataDraft::default(),
            bulk_draft: BulkDraft::default(),
            convert_opts: ConversionOptions::default(),
            convert_tab: 0,
            fts_query: String::new(),
            fts_hits: Vec::new(),
            polish_smarten: true,
            polish_jacket: true,
            polish_embed: true,
            catalog_format: "CSV".to_owned(),
            store_query: String::new(),
            store_results: search_open_book_catalog(""),
            maintenance_report: Vec::new(),
            new_col_label: String::new(),
            new_col_name: String::new(),
            new_col_type: "text".to_owned(),
            new_vl_name: String::new(),
            new_vl_query: String::new(),
            new_ss_name: String::new(),
            new_ss_query: String::new(),
            template_expr: "{author_sort}/{series}/{series_index:02d} - {title}".to_owned(),
            mapper_rules: vec![MapperRule {
                field: "tags".to_owned(),
                pattern: "Sci-Fi".to_owned(),
                action: "replace".to_owned(),
                replacement: "Science Fiction".to_owned(),
            }],
            new_rule_field: "tags".to_owned(),
            new_rule_pattern: String::new(),
            new_rule_action: "replace".to_owned(),
            new_rule_replacement: String::new(),
            new_feed_title: String::new(),
            new_feed_url: String::new(),
            new_feed_category: "Technology".to_owned(),
            note_category: "authors".to_owned(),
            note_item: String::new(),
            note_text: String::new(),
            rescan_report: None,
            rescan_in_progress: false,
            rescan_progress: None,
            rescan_filter: String::new(),
            repair_in_progress: false,
            repair_progress: None,
            integrity_in_progress: false,
        }
    }
}

impl DialogState {
    pub fn open_edit_metadata(&mut self, book: &Book) {
        self.meta_draft = MetadataDraft {
            title: book.title.clone(),
            authors: book.authors.join(" & "),
            series: book.series.clone().unwrap_or_default(),
            series_index: book.series_index,
            rating_stars: book.stars(),
            tags: book.tags.join(", "),
            publisher: book.publisher.clone(),
            pubdate: book.pubdate.clone(),
            languages: book.languages.join(", "),
            isbn: book.identifiers.get("isbn").cloned().unwrap_or_default(),
            comments: book.comments.clone(),
            cover_hue: book.cover_hue,
            cover_template: Some(book.cover_template),
            custom_values: book.custom_values.clone(),
        };
        self.active = ActiveDialog::EditMetadata(book.id);
    }

    pub fn open_convert_for(&mut self, book: &Book) {
        let primary_fmt = book
            .formats
            .first()
            .map(|f| f.format.to_ascii_uppercase())
            .unwrap_or_else(|| "EPUB".to_owned());
        self.convert_opts.input_format = primary_fmt.clone();
        self.convert_opts.output_format = if primary_fmt == "EPUB" {
            "PDF".to_owned()
        } else {
            "EPUB".to_owned()
        };
        self.active = ActiveDialog::ConvertBook(book.id);
    }
}

pub enum DialogOutcome {
    None,
    Toast(String),
    OpenBookInReader(i64, usize),
    ConvertBookNow(i64, ConversionOptions),
    SwitchLibrary(PathBuf),
    CreateLibrary(PathBuf),
    PersistBook(i64),
    RestoreTrash(usize),
    AddCatalogBook(Book),
    StartRescan(Option<PathBuf>),
    CommitRescanImport,
    CancelRescan,
    StartRepair(Option<PathBuf>, LibraryRepairMode),
    CancelRepair,
    RunIntegrityCheck,
}

#[allow(clippy::too_many_arguments)]
pub fn show_active_dialog(
    ctx: &Context,
    palette: &ArtCraftPalette,
    state: &mut DialogState,
    books: &mut Vec<Book>,
    selected_ids: &[i64],
    primary_selected: Option<i64>,
    library_path: Option<&PathBuf>,
    custom_columns: &mut Vec<CustomColumn>,
    virtual_libraries: &mut Vec<VirtualLibrary>,
    saved_searches: &mut Vec<SavedSearch>,
    annotations: &mut Vec<Annotation>,
    category_notes: &mut Vec<CategoryNote>,
    news_feeds: &mut Vec<NewsFeed>,
    trash: &mut Vec<TrashEntry>,
    jobs: &mut Vec<BackgroundJob>,
    prefs: &mut AppPreferences,
    server: &mut ContentServer,
) -> DialogOutcome {
    let mut outcome = DialogOutcome::None;
    if state.active == ActiveDialog::None {
        return outcome;
    }

    let mut open = true;
    let active_clone = state.active.clone();

    match active_clone {
        ActiveDialog::None => {}

        ActiveDialog::EditMetadata(book_id) => {
            egui::Window::new("Edit Metadata & Cover Studio (E)")
                .open(&mut open)
                .default_size(vec2(660.0, 520.0))
                .resizable(true)
                .show(ctx, |ui| {
                    ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
                        egui::Grid::new("edit_meta_grid")
                            .num_columns(2)
                            .spacing(vec2(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.label("Title");
                                ui.add_sized(
                                    vec2(460.0, 22.0),
                                    egui::TextEdit::singleline(&mut state.meta_draft.title),
                                );
                                ui.end_row();

                                ui.label("Authors (& separated)");
                                ui.add_sized(
                                    vec2(460.0, 22.0),
                                    egui::TextEdit::singleline(&mut state.meta_draft.authors),
                                );
                                ui.end_row();

                                ui.label("Series / Index");
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        vec2(320.0, 22.0),
                                        egui::TextEdit::singleline(&mut state.meta_draft.series),
                                    );
                                    ui.add(
                                        egui::DragValue::new(&mut state.meta_draft.series_index)
                                            .speed(0.5)
                                            .prefix("#"),
                                    );
                                });
                                ui.end_row();

                                ui.label("Rating (0–5 stars)");
                                ui.horizontal(|ui| {
                                    for s in 0..=5u8 {
                                        let lbl = if s == 0 {
                                            "None".to_owned()
                                        } else {
                                            "★".repeat(s as usize)
                                        };
                                        if ui
                                            .selectable_label(state.meta_draft.rating_stars == s, lbl)
                                            .clicked()
                                        {
                                            state.meta_draft.rating_stars = s;
                                        }
                                    }
                                });
                                ui.end_row();

                                ui.label("Tags (comma separated)");
                                ui.add_sized(
                                    vec2(460.0, 22.0),
                                    egui::TextEdit::singleline(&mut state.meta_draft.tags),
                                );
                                ui.end_row();

                                ui.label("Publisher");
                                ui.add_sized(
                                    vec2(460.0, 22.0),
                                    egui::TextEdit::singleline(&mut state.meta_draft.publisher),
                                );
                                ui.end_row();

                                ui.label("Published / Languages");
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        vec2(140.0, 22.0),
                                        egui::TextEdit::singleline(&mut state.meta_draft.pubdate),
                                    );
                                    ui.label("Lang:");
                                    ui.add_sized(
                                        vec2(140.0, 22.0),
                                        egui::TextEdit::singleline(&mut state.meta_draft.languages),
                                    );
                                });
                                ui.end_row();

                                ui.label("ISBN");
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        vec2(260.0, 22.0),
                                        egui::TextEdit::singleline(&mut state.meta_draft.isbn),
                                    );
                                    if ui
                                        .button("Download Metadata")
                                        .on_hover_text("Auto-normalize metadata & identifiers")
                                        .clicked()
                                    {
                                        if state.meta_draft.publisher.is_empty() {
                                            state.meta_draft.publisher = "Independent Edition".to_owned();
                                        }
                                        if state.meta_draft.isbn.is_empty() {
                                            state.meta_draft.isbn = format!("978-0-00-{:06}-0", book_id);
                                        }
                                    }
                                });
                                ui.end_row();

                                ui.label("Cover Style & Hue");
                                ui.horizontal(|ui| {
                                    let mut tpl = state
                                        .meta_draft
                                        .cover_template
                                        .unwrap_or(CoverTemplate::SwissGrid);
                                    egui::ComboBox::from_id_salt("cov_tpl_cb")
                                        .selected_text(tpl.name())
                                        .show_ui(ui, |ui| {
                                            for t in CoverTemplate::ALL {
                                                ui.selectable_value(&mut tpl, *t, t.name());
                                            }
                                        });
                                    state.meta_draft.cover_template = Some(tpl);
                                    ui.add(
                                        egui::Slider::new(&mut state.meta_draft.cover_hue, 0..=359)
                                            .prefix("Hue "),
                                    );
                                });
                                ui.end_row();

                                for col in custom_columns.iter() {
                                    ui.label(format!("#{}", col.name));
                                    let entry = state
                                        .meta_draft
                                        .custom_values
                                        .entry(col.label.clone())
                                        .or_default();
                                    ui.add_sized(
                                        vec2(460.0, 22.0),
                                        egui::TextEdit::singleline(entry),
                                    );
                                    ui.end_row();
                                }

                                ui.label("Comments / Synopsis");
                                ui.add_sized(
                                    vec2(460.0, 96.0),
                                    egui::TextEdit::multiline(&mut state.meta_draft.comments),
                                );
                                ui.end_row();
                            });
                    });

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Generate 1200×1600 Cover PNG…").clicked() {
                            if let Some(book) = books.iter_mut().find(|b| b.id == book_id) {
                                book.cover_hue = state.meta_draft.cover_hue;
                                if let Some(t) = state.meta_draft.cover_template {
                                    book.cover_template = t;
                                }
                                if let Some(dest) = rfd::FileDialog::new()
                                    .set_file_name("cover.png")
                                    .save_file()
                                {
                                    match generate_cover_png(book, 1200, 1600, &dest) {
                                        Ok(()) => {
                                            book.cover_path = Some(dest.clone());
                                            book.has_cover = true;
                                            outcome = DialogOutcome::Toast(format!(
                                                "Generated 1200×1600 cover at {}",
                                                dest.display()
                                            ));
                                        }
                                        Err(e) => outcome = DialogOutcome::Toast(e),
                                    }
                                }
                            }
                        }
                        if ui.button("Import Cover Image…").clicked() {
                            if let Some(file) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                                .pick_file()
                            {
                                if let Some(book) = books.iter_mut().find(|b| b.id == book_id) {
                                    book.cover_path = Some(file);
                                    book.has_cover = true;
                                }
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Save Metadata").clicked() {
                                if let Some(book) = books.iter_mut().find(|b| b.id == book_id) {
                                    book.title = state.meta_draft.title.trim().to_owned();
                                    book.title_sort = make_title_sort(&book.title);
                                    book.authors = state
                                        .meta_draft
                                        .authors
                                        .split('&')
                                        .map(|s| s.trim().to_owned())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if book.authors.is_empty() {
                                        book.authors.push("Unknown".to_owned());
                                    }
                                    book.author_sort = make_author_sort(&book.authors[0]);
                                    book.series = if state.meta_draft.series.trim().is_empty() {
                                        None
                                    } else {
                                        Some(state.meta_draft.series.trim().to_owned())
                                    };
                                    book.series_index = state.meta_draft.series_index;
                                    book.set_stars(state.meta_draft.rating_stars);
                                    book.tags = state
                                        .meta_draft
                                        .tags
                                        .split(',')
                                        .map(|s| s.trim().to_owned())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    book.publisher = state.meta_draft.publisher.trim().to_owned();
                                    book.pubdate = state.meta_draft.pubdate.trim().to_owned();
                                    book.languages = state
                                        .meta_draft
                                        .languages
                                        .split(',')
                                        .map(|s| s.trim().to_owned())
                                        .filter(|s| !s.is_empty())
                                        .collect();
                                    if !state.meta_draft.isbn.trim().is_empty() {
                                        book.identifiers
                                            .insert("isbn".to_owned(), state.meta_draft.isbn.trim().to_owned());
                                    }
                                    book.comments = state.meta_draft.comments.clone();
                                    book.cover_hue = state.meta_draft.cover_hue;
                                    if let Some(t) = state.meta_draft.cover_template {
                                        book.cover_template = t;
                                    }
                                    book.custom_values = state.meta_draft.custom_values.clone();
                                    book.last_modified = Local::now().format("%Y-%m-%d").to_string();
                                }
                                outcome = DialogOutcome::PersistBook(book_id);
                                state.active = ActiveDialog::None;
                            }
                            if ui.button("Cancel").clicked() {
                                state.active = ActiveDialog::None;
                            }
                        });
                    });
                });
        }

        ActiveDialog::BulkEditMetadata => {
            egui::Window::new(format!("Bulk Edit Metadata ({} books)", selected_ids.len()))
                .open(&mut open)
                .default_size(vec2(520.0, 320.0))
                .show(ctx, |ui| {
                    egui::Grid::new("bulk_meta_grid")
                        .num_columns(2)
                        .spacing(vec2(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.label("Add Tags (comma)");
                            ui.text_edit_singleline(&mut state.bulk_draft.add_tags);
                            ui.end_row();
                            ui.label("Remove Tags (comma)");
                            ui.text_edit_singleline(&mut state.bulk_draft.remove_tags);
                            ui.end_row();
                            ui.label("Set Publisher");
                            ui.text_edit_singleline(&mut state.bulk_draft.publisher);
                            ui.end_row();
                            ui.label("Set Series");
                            ui.text_edit_singleline(&mut state.bulk_draft.series);
                            ui.end_row();
                            ui.label("Set Language");
                            ui.text_edit_singleline(&mut state.bulk_draft.language);
                            ui.end_row();
                            ui.checkbox(&mut state.bulk_draft.set_rating, "Apply Rating");
                            ui.add(egui::Slider::new(&mut state.bulk_draft.rating_stars, 0..=5).suffix(" ★"));
                            ui.end_row();
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Apply to Selected Books").clicked() {
                            let add_t: Vec<String> = state
                                .bulk_draft
                                .add_tags
                                .split(',')
                                .map(|s| s.trim().to_owned())
                                .filter(|s| !s.is_empty())
                                .collect();
                            let rem_t: Vec<String> = state
                                .bulk_draft
                                .remove_tags
                                .split(',')
                                .map(|s| s.trim().to_ascii_lowercase())
                                .filter(|s| !s.is_empty())
                                .collect();

                            let mut count = 0usize;
                            for b in books.iter_mut() {
                                if !selected_ids.contains(&b.id) {
                                    continue;
                                }
                                count += 1;
                                for t in &add_t {
                                    if !b.tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                                        b.tags.push(t.clone());
                                    }
                                }
                                b.tags.retain(|x| !rem_t.contains(&x.to_ascii_lowercase()));
                                if !state.bulk_draft.publisher.trim().is_empty() {
                                    b.publisher = state.bulk_draft.publisher.trim().to_owned();
                                }
                                if !state.bulk_draft.series.trim().is_empty() {
                                    b.series = Some(state.bulk_draft.series.trim().to_owned());
                                }
                                if !state.bulk_draft.language.trim().is_empty() {
                                    b.languages = vec![state.bulk_draft.language.trim().to_owned()];
                                }
                                if state.bulk_draft.set_rating {
                                    b.set_stars(state.bulk_draft.rating_stars);
                                }
                            }
                            outcome = DialogOutcome::Toast(format!(
                                "Updated metadata across {count} books."
                            ));
                            state.active = ActiveDialog::None;
                        }
                    });
                });
        }

        ActiveDialog::ConvertBook(book_id) => {
            let book_title = books
                .iter()
                .find(|b| b.id == book_id)
                .map(|b| b.title.clone())
                .unwrap_or_else(|| "Selected Book".to_owned());

            egui::Window::new(format!("Convert Books (C) — {book_title}"))
                .open(&mut open)
                .default_size(vec2(640.0, 440.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Output Format:");
                        egui::ComboBox::from_id_salt("conv_out_fmt")
                            .selected_text(&state.convert_opts.output_format)
                            .show_ui(ui, |ui| {
                                for fmt in CONVERT_OUTPUT_FORMATS {
                                    ui.selectable_value(
                                        &mut state.convert_opts.output_format,
                                        (*fmt).to_owned(),
                                        *fmt,
                                    );
                                }
                            });
                        ui.add_space(16.0);
                        ui.label("Device Profile:");
                        egui::ComboBox::from_id_salt("conv_profile")
                            .selected_text(&state.convert_opts.output_profile)
                            .show_ui(ui, |ui| {
                                for p in [
                                    "Generic e-ink HD",
                                    "Kindle Paperwhite / Scribe",
                                    "Kobo Libra / Clara",
                                    "Tablet / High-DPI",
                                ] {
                                    ui.selectable_value(
                                        &mut state.convert_opts.output_profile,
                                        p.to_owned(),
                                        p,
                                    );
                                }
                            });
                    });

                    ui.separator();
                    ui.horizontal(|ui| {
                        for (i, lbl) in [
                            "Look & Feel",
                            "Heuristic",
                            "Page Setup",
                            "Structure",
                            "Table of Contents",
                        ]
                        .iter()
                        .enumerate()
                        {
                            if ui.selectable_label(state.convert_tab == i, *lbl).clicked() {
                                state.convert_tab = i;
                            }
                        }
                    });
                    ui.separator();

                    egui::Frame::NONE
                        .fill(palette.bg_recessed)
                        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                        .corner_radius(RADIUS)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_height(240.0);
                            match state.convert_tab {
                                0 => {
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.base_font_size,
                                            8.0..=20.0,
                                        )
                                        .text("Base Font Size (pt)"),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.line_height,
                                            1.0..=2.2,
                                        )
                                        .text("Line Height"),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.indent_size,
                                            0.0..=3.0,
                                        )
                                        .text("Paragraph Indent (em)"),
                                    );
                                    ui.checkbox(
                                        &mut state.convert_opts.remove_paragraph_spacing,
                                        "Remove spacing between paragraphs",
                                    );
                                    ui.checkbox(
                                        &mut state.convert_opts.smart_punctuation,
                                        "Smarten punctuation (em-dashes & ellipses)",
                                    );
                                    ui.checkbox(
                                        &mut state.convert_opts.embed_all_fonts,
                                        "Embed font family declarations",
                                    );
                                }
                                1 => {
                                    ui.checkbox(
                                        &mut state.convert_opts.heuristic_processing,
                                        "Enable heuristic processing (unwrap lines, normalize spacing)",
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Heuristics clean up broken line-wraps and multi-blank lines from OCR or plain-text sources.",
                                        )
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                    );
                                }
                                2 => {
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.margin_top,
                                            0.0..=96.0,
                                        )
                                        .text("Top Margin (pt)"),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.margin_bottom,
                                            0.0..=96.0,
                                        )
                                        .text("Bottom Margin (pt)"),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.margin_left,
                                            0.0..=96.0,
                                        )
                                        .text("Left Margin (pt)"),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.margin_right,
                                            0.0..=96.0,
                                        )
                                        .text("Right Margin (pt)"),
                                    );
                                    ui.checkbox(
                                        &mut state.convert_opts.preserve_cover_aspect,
                                        "Preserve 3:4 cover aspect ratio",
                                    );
                                }
                                3 => {
                                    ui.checkbox(
                                        &mut state.convert_opts.insert_metadata_jacket,
                                        "Insert metadata jacket page at start of book",
                                    );
                                    ui.label("Detect chapters XPath:");
                                    ui.text_edit_singleline(&mut state.convert_opts.chapter_xpath);
                                    ui.label("Insert page breaks before XPath:");
                                    ui.text_edit_singleline(
                                        &mut state.convert_opts.page_breaks_before,
                                    );
                                }
                                _ => {
                                    ui.checkbox(
                                        &mut state.convert_opts.generate_toc,
                                        "Force use of auto-generated Table of Contents",
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut state.convert_opts.toc_max_links,
                                            10..=200,
                                        )
                                        .text("Max ToC links"),
                                    );
                                }
                            }
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Run Conversion").clicked() {
                                outcome = DialogOutcome::ConvertBookNow(
                                    book_id,
                                    state.convert_opts.clone(),
                                );
                                state.active = ActiveDialog::None;
                            }
                            if ui.button("Cancel").clicked() {
                                state.active = ActiveDialog::None;
                            }
                        });
                    });
                });
        }

        ActiveDialog::FullTextSearch => {
            egui::Window::new("Full-Text Search Across Library (Ctrl+/)")
                .open(&mut open)
                .default_size(vec2(680.0, 440.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let resp = ui.add_sized(
                            vec2(520.0, 24.0),
                            egui::TextEdit::singleline(&mut state.fts_query)
                                .hint_text("Search inside every book's full text (e.g. hairline, silicon, tide)…"),
                        );
                        if resp.changed() || ui.button("Search").clicked() {
                            state.fts_hits = run_full_text_search(books, &state.fts_query);
                        }
                    });
                    ui.label(
                        RichText::new(format!("{} matching passages found", state.fts_hits.len()))
                            .font(FontId::monospace(10.5))
                            .color(palette.text_muted),
                    );
                    ui.separator();
                    ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        for hit in &state.fts_hits {
                            egui::Frame::NONE
                                .fill(palette.bg_recessed)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .corner_radius(RADIUS)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&hit.book_title)
                                                .strong()
                                                .color(palette.accent),
                                        );
                                        ui.label(
                                            RichText::new(format!("— {} ({})", hit.authors, hit.chapter_title))
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Open in Reader").clicked() {
                                                    outcome = DialogOutcome::OpenBookInReader(
                                                        hit.book_id,
                                                        hit.chapter_idx,
                                                    );
                                                    state.active = ActiveDialog::None;
                                                }
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&hit.snippet)
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                    });
                });
        }

        ActiveDialog::BrowseAnnotations => {
            egui::Window::new("Browse Annotations & Bookmarks (B)")
                .open(&mut open)
                .default_size(vec2(660.0, 420.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} total annotations", annotations.len()))
                                .font(FontId::monospace(10.5))
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Export Markdown…").clicked() {
                                if let Some(dest) = rfd::FileDialog::new()
                                    .set_file_name("annotations.md")
                                    .save_file()
                                {
                                    let mut md = String::from("# FerriShelves Annotations\n\n");
                                    for a in annotations.iter() {
                                        let bt = books
                                            .iter()
                                            .find(|b| b.id == a.book_id)
                                            .map(|b| b.title.as_str())
                                            .unwrap_or("Book");
                                        md.push_str(&format!(
                                            "## {bt} — {}\n> {}\n\n{}\n\n",
                                            a.chapter, a.highlighted_text, a.notes
                                        ));
                                    }
                                    let _ = std::fs::write(&dest, md);
                                    outcome = DialogOutcome::Toast(format!(
                                        "Exported annotations to {}",
                                        dest.display()
                                    ));
                                }
                            }
                        });
                    });
                    ui.separator();
                    let mut remove_idx = None;
                    ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        for (i, ann) in annotations.iter().enumerate() {
                            let title = books
                                .iter()
                                .find(|b| b.id == ann.book_id)
                                .map(|b| b.title.as_str())
                                .unwrap_or("Unknown Book");
                            egui::Frame::NONE
                                .fill(palette.bg_recessed)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .corner_radius(RADIUS)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("[{}] {}", ann.annot_type.label(), title))
                                                .strong()
                                                .color(palette.amber),
                                        );
                                        ui.label(
                                            RichText::new(format!("{} · {}", ann.chapter, ann.timestamp))
                                                .font(FontId::monospace(10.0))
                                                .color(palette.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Delete").clicked() {
                                                    remove_idx = Some(i);
                                                }
                                            },
                                        );
                                    });
                                    ui.label(RichText::new(&ann.highlighted_text).italics());
                                    if !ann.notes.is_empty() {
                                        ui.label(
                                            RichText::new(&ann.notes)
                                                .color(palette.text_secondary),
                                        );
                                    }
                                });
                            ui.add_space(4.0);
                        }
                    });
                    if let Some(i) = remove_idx {
                        annotations.remove(i);
                    }
                });
        }

        ActiveDialog::BrowseNotes => {
            egui::Window::new("Category Notes (Ctrl+Shift+N)")
                .open(&mut open)
                .default_size(vec2(580.0, 400.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("note_cat")
                            .selected_text(&state.note_category)
                            .show_ui(ui, |ui| {
                                for c in ["authors", "tags", "series", "publishers"] {
                                    ui.selectable_value(&mut state.note_category, c.to_owned(), c);
                                }
                            });
                        ui.add_sized(
                            vec2(180.0, 22.0),
                            egui::TextEdit::singleline(&mut state.note_item)
                                .hint_text("Author / Tag / Series name"),
                        );
                    });
                    ui.add_sized(
                        vec2(540.0, 64.0),
                        egui::TextEdit::multiline(&mut state.note_text)
                            .hint_text("Write biography, bibliography, or reading notes…"),
                    );
                    if ui.button("Save Note").clicked() && !state.note_item.trim().is_empty() {
                        category_notes.retain(|n| {
                            !(n.category == state.note_category
                                && n.item.eq_ignore_ascii_case(state.note_item.trim()))
                        });
                        category_notes.push(CategoryNote {
                            category: state.note_category.clone(),
                            item: state.note_item.trim().to_owned(),
                            note: state.note_text.trim().to_owned(),
                        });
                        state.note_item.clear();
                        state.note_text.clear();
                    }
                    ui.separator();
                    ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                        for n in category_notes.iter() {
                            ui.label(
                                RichText::new(format!("[{}] {}", n.category.to_uppercase(), n.item))
                                    .strong()
                                    .color(palette.accent),
                            );
                            ui.label(&n.note);
                            ui.add_space(6.0);
                        }
                    });
                });
        }

        ActiveDialog::PolishBook(book_id) => {
            egui::Window::new("Polish Books & Embed Metadata (P)")
                .open(&mut open)
                .default_size(vec2(460.0, 230.0))
                .show(ctx, |ui| {
                    ui.checkbox(&mut state.polish_smarten, "Smarten punctuation (em-dashes, quotes, ellipses)");
                    ui.checkbox(&mut state.polish_jacket, "Add / replace book metadata jacket");
                    ui.checkbox(&mut state.polish_embed, "Embed updated OPF metadata & cover into EPUB files");
                    ui.separator();
                    if ui.button("Polish Book").clicked() {
                        if let Some(book) = books.iter_mut().find(|b| b.id == book_id) {
                            let msg = polish_book(
                                book,
                                state.polish_smarten,
                                state.polish_jacket,
                                state.polish_embed,
                            );
                            outcome = DialogOutcome::Toast(msg);
                        }
                        state.active = ActiveDialog::None;
                    }
                });
        }

        ActiveDialog::CreateCatalog => {
            egui::Window::new("Create Library Catalog")
                .open(&mut open)
                .default_size(vec2(460.0, 220.0))
                .show(ctx, |ui| {
                    ui.label("Export your entire library catalog for archiving, citations, or web publishing.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("Catalog Format:");
                        for fmt in ["CSV", "JSON", "BIBTEX", "XML", "HTML"] {
                            ui.selectable_value(&mut state.catalog_format, fmt.to_owned(), fmt);
                        }
                    });
                    ui.separator();
                    if ui.button("Generate & Save Catalog…").clicked() {
                        let ext = match state.catalog_format.as_str() {
                            "BIBTEX" => "bib",
                            other => &other.to_ascii_lowercase(),
                        };
                        if let Some(dest) = rfd::FileDialog::new()
                            .set_file_name(format!("ferrishelves_catalog.{ext}"))
                            .save_file()
                        {
                            match export_catalog(books, &state.catalog_format, &dest) {
                                Ok(n) => {
                                    outcome = DialogOutcome::Toast(format!(
                                        "Exported {n} books to {}",
                                        dest.display()
                                    ));
                                    state.active = ActiveDialog::None;
                                }
                                Err(e) => outcome = DialogOutcome::Toast(e),
                            }
                        }
                    }
                });
        }

        ActiveDialog::SaveToDisk | ActiveDialog::SendToDevice => {
            let is_device = active_clone == ActiveDialog::SendToDevice;
            let title = if is_device {
                "Send to Device (D)"
            } else {
                "Save to Disk (S)"
            };
            egui::Window::new(title)
                .open(&mut open)
                .default_size(vec2(540.0, 250.0))
                .show(ctx, |ui| {
                    ui.label("Calibre Export Template:");
                    ui.add_sized(
                        vec2(500.0, 22.0),
                        egui::TextEdit::singleline(&mut prefs.save_template)
                            .font(FontId::monospace(11.0)),
                    );
                    if let Some(b) = primary_selected.and_then(|id| books.iter().find(|x| x.id == id)) {
                        ui.label(
                            RichText::new(format!("Preview: {}", eval_template(&prefs.save_template, b)))
                                .font(FontId::monospace(10.5))
                                .color(palette.accent),
                        );
                    }
                    if is_device {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Mounted Device / Folder:");
                            ui.add_sized(
                                vec2(260.0, 22.0),
                                egui::TextEdit::singleline(&mut prefs.device_folder)
                                    .hint_text("/media/e-reader/Books"),
                            );
                            if ui.button("Browse…").clicked() {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    prefs.device_folder = dir.display().to_string();
                                }
                            }
                        });
                    }
                    ui.separator();
                    let btn_lbl = if is_device {
                        "Send Selected Books to Device"
                    } else {
                        "Choose Folder & Export…"
                    };
                    if ui.button(btn_lbl).clicked() {
                        let dest_opt = if is_device && !prefs.device_folder.trim().is_empty() {
                            Some(PathBuf::from(prefs.device_folder.trim()))
                        } else {
                            rfd::FileDialog::new().pick_folder()
                        };
                        if let Some(dest) = dest_opt {
                            let target_ids: Vec<i64> = if selected_ids.is_empty() {
                                primary_selected.into_iter().collect()
                            } else {
                                selected_ids.to_vec()
                            };
                            let mut ok_count = 0usize;
                            for b in books.iter_mut() {
                                if target_ids.contains(&b.id)
                                    && save_book_to_disk(b, &dest, &prefs.save_template).is_ok()
                                {
                                    if is_device {
                                        b.on_device = true;
                                    }
                                    ok_count += 1;
                                }
                            }
                            outcome = DialogOutcome::Toast(format!(
                                "{} {ok_count} book(s) to {}",
                                if is_device { "Sent" } else { "Saved" },
                                dest.display()
                            ));
                            state.active = ActiveDialog::None;
                        }
                    }
                });
        }

        ActiveDialog::FetchNews => {
            egui::Window::new("Fetch News & RSS Periodicals (F)")
                .open(&mut open)
                .default_size(vec2(620.0, 390.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            vec2(160.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_feed_title)
                                .hint_text("Feed title"),
                        );
                        ui.add_sized(
                            vec2(240.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_feed_url)
                                .hint_text("https://example.com/rss.xml"),
                        );
                        if ui.button("+ Add Feed").clicked()
                            && !state.new_feed_title.trim().is_empty()
                        {
                            news_feeds.push(NewsFeed {
                                id: format!("feed-{}", news_feeds.len() + 1),
                                title: state.new_feed_title.trim().to_owned(),
                                url: state.new_feed_url.trim().to_owned(),
                                category: state.new_feed_category.clone(),
                                schedule: "Manual".to_owned(),
                                last_fetched: "Never".to_owned(),
                                enabled: true,
                            });
                            state.new_feed_title.clear();
                            state.new_feed_url.clear();
                        }
                    });
                    ui.separator();
                    let mut download_idx = None;
                    ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                        for (i, f) in news_feeds.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut f.enabled, "");
                                ui.label(RichText::new(&f.title).strong());
                                ui.label(
                                    RichText::new(format!("[{}] {}", f.category, f.schedule))
                                        .font(FontId::monospace(10.0))
                                        .color(palette.text_muted),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Download Now").clicked() {
                                            download_idx = Some(i);
                                        }
                                    },
                                );
                            });
                        }
                    });
                    if let Some(i) = download_idx {
                        let next_id = books.iter().map(|b| b.id).max().unwrap_or(0) + 1;
                        news_feeds[i].last_fetched = Local::now().format("%Y-%m-%d").to_string();
                        let new_book = fetch_news_book(&news_feeds[i], next_id);
                        outcome = DialogOutcome::AddCatalogBook(new_book);
                    }
                });
        }

        ActiveDialog::GetBooks => {
            egui::Window::new("Get Books — Open Catalog Search (G)")
                .open(&mut open)
                .default_size(vec2(660.0, 420.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add_sized(
                            vec2(480.0, 24.0),
                            egui::TextEdit::singleline(&mut state.store_query)
                                .hint_text("Search Standard Ebooks, Project Gutenberg, Open Library…"),
                        );
                        if r.changed() || ui.button("Search").clicked() {
                            state.store_results = search_open_book_catalog(&state.store_query);
                        }
                    });
                    ui.separator();
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for item in &state.store_results {
                            egui::Frame::NONE
                                .fill(palette.bg_recessed)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .corner_radius(RADIUS)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&item.title).strong());
                                        ui.label(
                                            RichText::new(format!("by {} ({})", item.author, item.year))
                                                .color(palette.text_secondary),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("+ Add to Library").clicked() {
                                                    let next_id = books.iter().map(|b| b.id).max().unwrap_or(0) + 1;
                                                    let today = Local::now().format("%Y-%m-%d").to_string();
                                                    let book = Book {
                                                        id: next_id,
                                                        title: item.title.clone(),
                                                        title_sort: make_title_sort(&item.title),
                                                        authors: vec![item.author.clone()],
                                                        author_sort: make_author_sort(&item.author),
                                                        series: None,
                                                        series_index: 1.0,
                                                        rating: 8,
                                                        tags: vec!["Catalog".to_owned(), item.source.clone()],
                                                        publisher: item.source.clone(),
                                                        pubdate: item.year.clone(),
                                                        timestamp: today.clone(),
                                                        last_modified: today,
                                                        languages: vec!["eng".to_owned()],
                                                        comments: item.description.clone(),
                                                        identifiers: BTreeMap::from([("isbn".to_owned(), item.isbn.clone())]),
                                                        formats: vec![BookFormat {
                                                            format: item.format.clone(),
                                                            size_bytes: 520_000,
                                                            filename: format!("{}.{}", sanitize_filename(&item.title), item.format.to_ascii_lowercase()),
                                                            path: None,
                                                        }],
                                                        custom_values: BTreeMap::from([("status".to_owned(), "To Read".to_owned())]),
                                                        has_cover: true,
                                                        cover_path: None,
                                                        cover_hue: ((next_id * 47) % 360) as u16,
                                                        cover_template: CoverTemplate::ClassicFrame,
                                                        marked: false,
                                                        on_device: false,
                                                        pages: 260,
                                                        uuid: uuid::Uuid::new_v4().to_string(),
                                                        rel_path: format!("{}/{}", sanitize_filename(&item.author), sanitize_filename(&item.title)),
                                                        read_progress: 0.0,
                                                        chapters: vec![Chapter {
                                                            title: item.title.clone(),
                                                            href: "Text/chapter_01.xhtml".to_owned(),
                                                            content: format!("{}\nBy {}\n\n{}", item.title, item.author, item.description),
                                                        }],
                                                    };
                                                    outcome = DialogOutcome::AddCatalogBook(book);
                                                }
                                                ui.label(
                                                    RichText::new(format!("{} · {}", item.source, item.format))
                                                        .font(FontId::monospace(10.0))
                                                        .color(palette.accent),
                                                );
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&item.description)
                                            .size(11.0)
                                            .color(palette.text_muted),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                    });
                });
        }

        ActiveDialog::ContentServer => {
            egui::Window::new("Connect / Share — Content Server & OPDS")
                .open(&mut open)
                .default_size(vec2(480.0, 230.0))
                .show(ctx, |ui| {
                    let running = server.is_running();
                    ui.horizontal(|ui| {
                        ui.label("Status:");
                        ui.label(
                            RichText::new(if running { "● RUNNING" } else { "○ STOPPED" })
                                .font(FontId::monospace(11.0))
                                .color(if running {
                                    palette.emerald
                                } else {
                                    palette.text_muted
                                }),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Port:");
                        ui.add_enabled(
                            !running,
                            egui::DragValue::new(&mut prefs.server_port).range(1024..=65535),
                        );
                    });
                    if running {
                        ui.label(
                            RichText::new(format!(
                                "Web Library: http://127.0.0.1:{}\nOPDS Catalog: http://127.0.0.1:{}/opds\nRequests served: {}",
                                server.port(),
                                server.port(),
                                server.requests_served()
                            ))
                            .font(FontId::monospace(11.0))
                            .color(palette.accent),
                        );
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if !running {
                            if ui.button("Start Content Server").clicked() {
                                match server.start(prefs.server_port, books) {
                                    Ok(()) => {
                                        outcome = DialogOutcome::Toast(format!(
                                            "Content Server started on http://127.0.0.1:{}",
                                            prefs.server_port
                                        ));
                                    }
                                    Err(e) => outcome = DialogOutcome::Toast(e),
                                }
                            }
                        } else if ui.button("Stop Content Server").clicked() {
                            server.stop();
                            outcome = DialogOutcome::Toast("Content Server stopped.".to_owned());
                        }
                    });
                });
        }

        ActiveDialog::ChooseLibrary => {
            egui::Window::new("Choose / Create Calibre Library")
                .open(&mut open)
                .default_size(vec2(500.0, 220.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(match library_path {
                            Some(p) => format!("Current SQLite Library: {}", p.display()),
                            None => "Current Library: Studio Workspace (in-memory demo)".to_owned(),
                        })
                        .font(FontId::monospace(10.5))
                        .color(palette.accent),
                    );
                    ui.add_space(10.0);
                    ui.label("FerriShelves reads and writes native Calibre metadata.db SQLite libraries directly.");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Open Existing Calibre Library Folder…").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                outcome = DialogOutcome::SwitchLibrary(dir);
                                state.active = ActiveDialog::None;
                            }
                        }
                        if ui.button("Create New Calibre Library Folder…").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                outcome = DialogOutcome::CreateLibrary(dir);
                                state.active = ActiveDialog::None;
                            }
                        }
                    });
                });
        }

        ActiveDialog::RescanLibrary => {
            egui::Window::new("Rescan Library Folder — Detect Unindexed Books (Ctrl+Shift+R)")
                .open(&mut open)
                .default_size(vec2(740.0, 500.0))
                .resizable(true)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let cur_dir_str = state
                            .rescan_report
                            .as_ref()
                            .map(|r| r.root_dir.display().to_string())
                            .or_else(|| library_path.map(|p| p.display().to_string()))
                            .unwrap_or_else(|| {
                                "No library folder opened yet — choose a folder to scan".to_owned()
                            });
                        ui.label(
                            RichText::new(format!("Folder: {cur_dir_str}"))
                                .font(FontId::monospace(10.5))
                                .color(palette.text_secondary),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !state.rescan_in_progress && library_path.is_some(),
                                egui::Button::new("Rescan Active Library Folder"),
                            )
                            .clicked()
                        {
                            outcome = DialogOutcome::StartRescan(None);
                        }
                        if ui
                            .add_enabled(
                                !state.rescan_in_progress,
                                egui::Button::new("Choose Folder to Scan…"),
                            )
                            .clicked()
                        {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                outcome = DialogOutcome::StartRescan(Some(dir));
                            }
                        }
                        if state.rescan_in_progress {
                            ui.spinner();
                            let txt = state
                                .rescan_progress
                                .as_ref()
                                .map(|p| format!("{}: {}", p.phase, p.detail))
                                .unwrap_or_else(|| {
                                    "Scanning folders & reading metadata.opf files…".to_owned()
                                });
                            ui.label(
                                RichText::new(txt)
                                    .font(FontId::monospace(10.5))
                                    .color(palette.amber),
                            );
                            if ui
                                .small_button("Cancel")
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                outcome = DialogOutcome::CancelRescan;
                            }
                        }
                    });
                    if state.rescan_in_progress {
                        if let Some(p) = &state.rescan_progress {
                            ui.add_space(4.0);
                            if p.total > 0 {
                                let frac = (p.done as f32 / p.total as f32).clamp(0.0, 1.0);
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .show_percentage()
                                        .animate(true)
                                        .text(format!(
                                            "{} / {}  (OPF read: {})",
                                            p.done, p.total, p.opf_read
                                        )),
                                );
                            } else {
                                ui.add(
                                    egui::ProgressBar::new(0.0)
                                        .animate(true)
                                        .text(format!(
                                            "Dirs: {}  |  Book folders found: {}",
                                            p.done, p.books_found
                                        )),
                                );
                            }
                        }
                    }

                    ui.separator();

                    if let Some(rep) = &mut state.rescan_report {
                        let sel_books = rep.orphan_books.iter().filter(|c| c.selected).count();
                        let sel_extras = rep.extra_formats.iter().filter(|e| e.selected).count();

                        // Tabular scan summary bar
                        egui::Frame::NONE
                            .fill(palette.bg_recessed)
                            .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                            .corner_radius(RADIUS)
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "DIRS: {}   FILES: {}   UNINDEXED BOOKS: {}   EXTRA FORMATS: {}",
                                            rep.scanned_dirs,
                                            rep.scanned_files,
                                            rep.orphan_books.len(),
                                            rep.extra_formats.len()
                                        ))
                                        .font(FontId::monospace(10.5))
                                        .color(palette.accent),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Select None").clicked() {
                                                for c in &mut rep.orphan_books {
                                                    c.selected = false;
                                                }
                                                for e in &mut rep.extra_formats {
                                                    e.selected = false;
                                                }
                                            }
                                            if ui.small_button("Select All").clicked() {
                                                for c in &mut rep.orphan_books {
                                                    c.selected = true;
                                                }
                                                for e in &mut rep.extra_formats {
                                                    e.selected = true;
                                                }
                                            }
                                        },
                                    );
                                });
                            });

                        ui.add_space(6.0);

                        if rep.orphan_books.is_empty() && rep.extra_formats.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(
                                        "Library folder is 100% synchronized — no unindexed books or folders found.",
                                    )
                                    .size(12.5)
                                    .color(palette.emerald),
                                );
                            });
                        } else {
                            // Filter bar inside Rescan modal
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    vec2((ui.available_width() - 32.0).max(200.0), 22.0),
                                    egui::TextEdit::singleline(&mut state.rescan_filter)
                                        .hint_text("Filter detected books by title, author, format, or path…"),
                                );
                                if !state.rescan_filter.is_empty() && ui.small_button("×").clicked() {
                                    state.rescan_filter.clear();
                                }
                            });
                            ui.add_space(4.0);

                            let needle = state.rescan_filter.trim().to_ascii_lowercase();
                            let filtered_book_indices: Vec<usize> = rep
                                .orphan_books
                                .iter()
                                .enumerate()
                                .filter(|(_, c)| {
                                    needle.is_empty()
                                        || c.book.title.to_ascii_lowercase().contains(&needle)
                                        || c.book
                                            .authors_display()
                                            .to_ascii_lowercase()
                                            .contains(&needle)
                                        || c.rel_dir.to_ascii_lowercase().contains(&needle)
                                        || c.book.formats.iter().any(|f| {
                                            f.format.to_ascii_lowercase().contains(&needle)
                                        })
                                })
                                .map(|(i, _)| i)
                                .collect();

                            let extra_count = rep.extra_formats.len();
                            let total_rows = filtered_book_indices.len() + extra_count;
                            let row_h = 46.0;
                            let full_w = (ui.available_width() - 12.0).max(320.0);

                            ScrollArea::vertical()
                                .id_salt("rescan_results_scroll")
                                .auto_shrink([false, false])
                                .max_height(310.0)
                                .show_rows(ui, row_h, total_rows, |ui, row_range| {
                                    for r in row_range {
                                        if r < filtered_book_indices.len() {
                                            let cand = &mut rep.orphan_books[filtered_book_indices[r]];
                                            let (card_rect, resp) = ui.allocate_exact_size(
                                                vec2(full_w, row_h - 4.0),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                            if resp.clicked() {
                                                cand.selected = !cand.selected;
                                            }
                                            if ui.is_rect_visible(card_rect) {
                                                let fill = if resp.hovered() {
                                                    palette.bg_hover
                                                } else {
                                                    palette.bg_recessed
                                                };
                                                let stroke = if cand.selected {
                                                    Stroke::new(1.0_f32, palette.border_strong)
                                                } else {
                                                    Stroke::new(1.0_f32, palette.border_hairline)
                                                };
                                                ui.painter().rect(
                                                    card_rect,
                                                    3.0,
                                                    fill,
                                                    stroke,
                                                    egui::StrokeKind::Inside,
                                                );

                                                // Crisp checkbox on left
                                                let cb_rect = egui::Rect::from_center_size(
                                                    egui::pos2(card_rect.left() + 18.0, card_rect.center().y),
                                                    vec2(14.0, 14.0),
                                                );
                                                ui.painter().rect(
                                                    cb_rect,
                                                    2.0,
                                                    if cand.selected {
                                                        palette.accent
                                                    } else {
                                                        palette.bg_panel
                                                    },
                                                    Stroke::new(
                                                        1.0_f32,
                                                        if cand.selected {
                                                            palette.accent
                                                        } else {
                                                            palette.border_strong
                                                        },
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                                if cand.selected {
                                                    let s = Stroke::new(1.5_f32, egui::Color32::WHITE);
                                                    let c = cb_rect.center();
                                                    ui.painter().line_segment(
                                                        [egui::pos2(c.x - 3.5, c.y), egui::pos2(c.x - 1.0, c.y + 3.0)],
                                                        s,
                                                    );
                                                    ui.painter().line_segment(
                                                        [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.0, c.y - 3.0)],
                                                        s,
                                                    );
                                                }

                                                // Right-aligned badges area (OPF / COVER / Size)
                                                let right_pad = 10.0;
                                                let size_txt = Book::format_size_human(cand.total_size_bytes);
                                                let mut rx = card_rect.right() - right_pad;
                                                ui.painter().text(
                                                    egui::pos2(rx, card_rect.top() + 13.0),
                                                    egui::Align2::RIGHT_CENTER,
                                                    &size_txt,
                                                    FontId::monospace(10.0),
                                                    palette.text_muted,
                                                );

                                                if cand.has_cover {
                                                    ui.painter().text(
                                                        egui::pos2(rx, card_rect.bottom() - 12.0),
                                                        egui::Align2::RIGHT_CENTER,
                                                        "COVER",
                                                        FontId::monospace(9.0),
                                                        palette.accent,
                                                    );
                                                    rx -= 36.0;
                                                }
                                                if cand.has_opf {
                                                    ui.painter().text(
                                                        egui::pos2(rx, card_rect.bottom() - 12.0),
                                                        egui::Align2::RIGHT_CENTER,
                                                        "OPF",
                                                        FontId::monospace(9.0),
                                                        palette.emerald,
                                                    );
                                                }

                                                // Clipped left text block (full remaining width, zero jagged edges)
                                                let text_left = card_rect.left() + 34.0;
                                                let text_right = (card_rect.right() - 88.0).max(text_left + 80.0);
                                                let text_clip = egui::Rect::from_min_max(
                                                    egui::pos2(text_left, card_rect.top() + 2.0),
                                                    egui::pos2(text_right, card_rect.bottom() - 2.0),
                                                );
                                                let cp = ui.painter().with_clip_rect(text_clip);

                                                let title_line = format!(
                                                    "{} — {}",
                                                    cand.book.title,
                                                    cand.book.authors_display()
                                                );
                                                cp.text(
                                                    egui::pos2(text_left, card_rect.top() + 13.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    title_line,
                                                    FontId::proportional(11.8),
                                                    palette.text_primary,
                                                );

                                                let fmts = cand
                                                    .book
                                                    .formats
                                                    .iter()
                                                    .map(|f| f.format.as_str())
                                                    .collect::<Vec<_>>()
                                                    .join(", ");
                                                cp.text(
                                                    egui::pos2(text_left, card_rect.bottom() - 12.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!("[{fmts}]  {}", cand.rel_dir),
                                                    FontId::monospace(9.8),
                                                    palette.text_muted,
                                                );
                                            }
                                        } else {
                                            let extra = &mut rep.extra_formats[r - filtered_book_indices.len()];
                                            let (card_rect, resp) = ui.allocate_exact_size(
                                                vec2(full_w, row_h - 4.0),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                            if resp.clicked() {
                                                extra.selected = !extra.selected;
                                            }
                                            if ui.is_rect_visible(card_rect) {
                                                ui.painter().rect(
                                                    card_rect,
                                                    3.0,
                                                    palette.bg_recessed,
                                                    Stroke::new(1.0_f32, palette.amber),
                                                    egui::StrokeKind::Inside,
                                                );
                                                ui.painter().text(
                                                    egui::pos2(card_rect.left() + 12.0, card_rect.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!(
                                                        "{} +EXTRA FORMAT [{}]: {} ({})",
                                                        if extra.selected { "[✓]" } else { "[ ]" },
                                                        extra.format.format,
                                                        extra.existing_book_title,
                                                        Book::format_size_human(extra.format.size_bytes)
                                                    ),
                                                    FontId::monospace(10.5),
                                                    palette.amber,
                                                );
                                            }
                                        }
                                        ui.add_space(4.0);
                                    }
                                });
                        }

                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let total_sel = sel_books + sel_extras;
                                    if ui
                                        .add_enabled(
                                            total_sel > 0 && !state.rescan_in_progress,
                                            egui::Button::new(format!(
                                                "Import Selected ({total_sel}) into Library & DB"
                                            )),
                                        )
                                        .clicked()
                                    {
                                        outcome = DialogOutcome::CommitRescanImport;
                                    }
                                    if ui.button("Close").clicked() {
                                        state.active = ActiveDialog::None;
                                    }
                                },
                            );
                        });
                    } else if !state.rescan_in_progress {
                        ui.add_space(28.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(
                                    "Scans every subfolder inside your library directory to detect copied or merged books that are missing from metadata.db, recovering their metadata.opf and covers automatically.",
                                )
                                .size(12.0)
                                .color(palette.text_secondary),
                            );
                        });
                    }
                });
        }

        ActiveDialog::LibraryMaintenance => {
            egui::Window::new("Library Maintenance — Check & Repair SQLite Database")
                .open(&mut open)
                .default_size(vec2(660.0, 400.0))
                .resizable(true)
                .show(ctx, |ui| {
                    let target_lbl = library_path
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "No active folder library — use 'Repair Another Folder…' below".to_owned());
                    ui.label(
                        RichText::new(format!("Active Library: {target_lbl}"))
                            .font(FontId::monospace(10.5))
                            .color(palette.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Repair always creates a timestamped backup (metadata.db.bak-…) before rebuilding a clean SQLite database.",
                        )
                        .size(11.5)
                        .color(palette.text_muted),
                    );
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        let busy = state.repair_in_progress;
                        if ui
                            .add_enabled(
                                !busy && library_path.is_some(),
                                egui::Button::new(
                                    RichText::new("Repair SQLite (Safe)")
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(palette.accent)
                                .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Back up metadata.db and repair/compact SQLite, automatically falling back to full OPF rebuild if corrupted")
                            .clicked()
                        {
                            outcome = DialogOutcome::StartRepair(
                                None,
                                LibraryRepairMode::SafeRepairOrRebuild,
                            );
                        }
                        if ui
                            .add_enabled(
                                !busy && library_path.is_some(),
                                egui::Button::new("Rebuild from metadata.opf")
                                    .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Recreate a brand-new metadata.db from all metadata.opf files and book folders (Calibre Restore Database)")
                            .clicked()
                        {
                            outcome = DialogOutcome::StartRepair(
                                None,
                                LibraryRepairMode::FullRebuildFromOpf,
                            );
                        }
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new("Repair Another Folder…")
                                    .corner_radius(RADIUS),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Pick any broken Calibre library folder on disk to back up and repair")
                            .clicked()
                        {
                            if let Some(dir) = rfd::FileDialog::new()
                                .set_title("Choose Broken Calibre Library Folder to Repair")
                                .pick_folder()
                            {
                                outcome = DialogOutcome::StartRepair(
                                    Some(dir),
                                    LibraryRepairMode::SafeRepairOrRebuild,
                                );
                            }
                        }
                        if ui
                            .add_enabled(
                                !busy && !state.integrity_in_progress,
                                egui::Button::new("Run Integrity Check"),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Stage metadata.db locally (safe for OneDrive/rclone) and inspect tables + PRAGMA integrity_check(50)")
                            .clicked()
                        {
                            outcome = DialogOutcome::RunIntegrityCheck;
                        }
                        if ui
                            .add_enabled(!busy, egui::Button::new("Rescan Folder…"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            state.active = ActiveDialog::RescanLibrary;
                            if library_path.is_some() {
                                outcome = DialogOutcome::StartRescan(None);
                            }
                        }
                    });

                    if state.integrity_in_progress {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(
                                    "Diagnosing metadata.db locally (safe for OneDrive/rclone)…",
                                )
                                .font(FontId::monospace(11.0))
                                .color(palette.amber),
                            );
                        });
                    }

                    if state.repair_in_progress {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            let phase_txt = state
                                .repair_progress
                                .as_ref()
                                .map(|p| format!("{} — {}", p.phase, p.detail))
                                .unwrap_or_else(|| {
                                    "Staging metadata.db locally & repairing SQLite database…"
                                        .to_owned()
                                });
                            ui.label(
                                RichText::new(phase_txt)
                                    .font(FontId::monospace(10.8))
                                    .color(palette.amber),
                            );
                            if ui
                                .button(RichText::new("Cancel").color(palette.coral))
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                outcome = DialogOutcome::CancelRepair;
                            }
                        });
                        if let Some(p) = &state.repair_progress {
                            ui.add_space(4.0);
                            if p.total > 0 {
                                let frac = (p.done as f32 / p.total as f32).clamp(0.0, 1.0);
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .show_percentage()
                                        .animate(true)
                                        .text(format!(
                                            "{} / {}  (books: {}, OPF: {})",
                                            p.done, p.total, p.books_found, p.opf_read
                                        )),
                                );
                            } else {
                                ui.add(
                                    egui::ProgressBar::new(0.0)
                                        .animate(true)
                                        .text(format!(
                                            "{}  (books found: {}, OPF: {})",
                                            p.phase, p.books_found, p.opf_read
                                        )),
                                );
                            }
                        }
                    }

                    ui.separator();
                    ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for line in &state.maintenance_report {
                            let trimmed = line.trim_start();
                            let color = if trimmed.starts_with('✓') {
                                palette.emerald
                            } else if trimmed.starts_with('✗') {
                                palette.coral
                            } else if trimmed.starts_with('⚠') {
                                palette.amber
                            } else if trimmed.starts_with("PRAGMA integrity_check")
                                || trimmed.starts_with("Table readability")
                                || trimmed.starts_with("Loaded workspace")
                                || trimmed.starts_with("Diagnostics before")
                                || trimmed.starts_with("Warnings:")
                            {
                                palette.accent
                            } else {
                                palette.text_primary
                            };
                            ui.label(
                                RichText::new(line)
                                    .font(FontId::monospace(10.8))
                                    .color(color),
                            );
                        }
                    });
                });
        }

        ActiveDialog::CustomColumns => {
            egui::Window::new("Custom Columns Manager")
                .open(&mut open)
                .default_size(vec2(520.0, 320.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            vec2(110.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_col_label)
                                .hint_text("lookup_key"),
                        );
                        ui.add_sized(
                            vec2(160.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_col_name)
                                .hint_text("Column Heading"),
                        );
                        egui::ComboBox::from_id_salt("cc_dtype")
                            .selected_text(&state.new_col_type)
                            .show_ui(ui, |ui| {
                                for dt in ["text", "int", "float", "bool", "rating", "datetime"] {
                                    ui.selectable_value(&mut state.new_col_type, dt.to_owned(), dt);
                                }
                            });
                        if ui.button("+ Add").clicked()
                            && !state.new_col_label.trim().is_empty()
                            && !state.new_col_name.trim().is_empty()
                        {
                            let next_id = custom_columns.iter().map(|c| c.id).max().unwrap_or(0) + 1;
                            custom_columns.push(CustomColumn {
                                id: next_id,
                                label: state
                                    .new_col_label
                                    .trim()
                                    .to_ascii_lowercase()
                                    .replace(' ', "_"),
                                name: state.new_col_name.trim().to_owned(),
                                datatype: state.new_col_type.clone(),
                                is_multiple: false,
                            });
                            state.new_col_label.clear();
                            state.new_col_name.clear();
                        }
                    });
                    ui.separator();
                    let mut del_idx = None;
                    for (i, c) in custom_columns.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("#{} — {} ({})", c.label, c.name, c.datatype))
                                    .font(FontId::monospace(11.0)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Remove").clicked() {
                                    del_idx = Some(i);
                                }
                            });
                        });
                    }
                    if let Some(i) = del_idx {
                        custom_columns.remove(i);
                    }
                });
        }

        ActiveDialog::TrashRestore => {
            egui::Window::new("Recycle Bin — Restore Deleted Books")
                .open(&mut open)
                .default_size(vec2(520.0, 300.0))
                .show(ctx, |ui| {
                    if trash.is_empty() {
                        ui.label(
                            RichText::new("No recently deleted books in Trash.")
                                .color(palette.text_muted),
                        );
                    }
                    let mut restore_idx = None;
                    for (i, entry) in trash.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{} — {} (deleted {})",
                                entry.book.title,
                                entry.book.authors_display(),
                                entry.deleted_at
                            ));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Restore").clicked() {
                                    restore_idx = Some(i);
                                }
                            });
                        });
                    }
                    if let Some(i) = restore_idx {
                        outcome = DialogOutcome::RestoreTrash(i);
                    }
                });
        }

        ActiveDialog::TagAuthorMapper => {
            egui::Window::new("Tag & Author Mapper Rules")
                .open(&mut open)
                .default_size(vec2(600.0, 340.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("mr_field")
                            .selected_text(&state.new_rule_field)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut state.new_rule_field, "tags".to_owned(), "tags");
                                ui.selectable_value(&mut state.new_rule_field, "authors".to_owned(), "authors");
                            });
                        ui.add_sized(
                            vec2(120.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_rule_pattern)
                                .hint_text("Match or *"),
                        );
                        egui::ComboBox::from_id_salt("mr_act")
                            .selected_text(&state.new_rule_action)
                            .show_ui(ui, |ui| {
                                for a in ["replace", "remove", "lowercase", "uppercase", "split"] {
                                    ui.selectable_value(&mut state.new_rule_action, a.to_owned(), a);
                                }
                            });
                        ui.add_sized(
                            vec2(120.0, 22.0),
                            egui::TextEdit::singleline(&mut state.new_rule_replacement)
                                .hint_text("Replacement"),
                        );
                        if ui.button("+ Add").clicked() && !state.new_rule_pattern.trim().is_empty() {
                            state.mapper_rules.push(MapperRule {
                                field: state.new_rule_field.clone(),
                                pattern: state.new_rule_pattern.trim().to_owned(),
                                action: state.new_rule_action.clone(),
                                replacement: state.new_rule_replacement.trim().to_owned(),
                            });
                            state.new_rule_pattern.clear();
                            state.new_rule_replacement.clear();
                        }
                    });
                    ui.separator();
                    for r in &state.mapper_rules {
                        ui.label(
                            RichText::new(format!(
                                "[{}] '{}' -> {} '{}'",
                                r.field, r.pattern, r.action, r.replacement
                            ))
                            .font(FontId::monospace(11.0)),
                        );
                    }
                    ui.separator();
                    if ui.button("Run Mapper Rules Across Library").clicked() {
                        let changed = apply_mapper_rules(books, &state.mapper_rules);
                        outcome = DialogOutcome::Toast(format!(
                            "Applied mapper rules: {changed} updates made."
                        ));
                    }
                });
        }

        ActiveDialog::VirtualLibraries => {
            egui::Window::new("Virtual Libraries & Saved Searches")
                .open(&mut open)
                .default_size(vec2(560.0, 380.0))
                .show(ctx, |ui| {
                    ui.label(RichText::new("NEW VIRTUAL LIBRARY").font(FontId::monospace(10.0)).color(palette.accent));
                    ui.horizontal(|ui| {
                        ui.add_sized(vec2(150.0, 22.0), egui::TextEdit::singleline(&mut state.new_vl_name).hint_text("Name"));
                        ui.add_sized(vec2(280.0, 22.0), egui::TextEdit::singleline(&mut state.new_vl_query).hint_text("Search expression e.g. rating:>=4"));
                        if ui.button("+ Add VL").clicked() && !state.new_vl_name.trim().is_empty() {
                            virtual_libraries.push(VirtualLibrary {
                                name: state.new_vl_name.trim().to_owned(),
                                query: state.new_vl_query.trim().to_owned(),
                            });
                            state.new_vl_name.clear();
                            state.new_vl_query.clear();
                        }
                    });
                    ui.add_space(6.0);
                    for vl in virtual_libraries.iter() {
                        ui.label(RichText::new(format!("{}  =>  {}", vl.name, vl.query)).font(FontId::monospace(10.5)));
                    }
                    ui.separator();
                    ui.label(RichText::new("NEW SAVED SEARCH").font(FontId::monospace(10.0)).color(palette.amber));
                    ui.horizontal(|ui| {
                        ui.add_sized(vec2(150.0, 22.0), egui::TextEdit::singleline(&mut state.new_ss_name).hint_text("Name"));
                        ui.add_sized(vec2(280.0, 22.0), egui::TextEdit::singleline(&mut state.new_ss_query).hint_text("Query"));
                        if ui.button("+ Save").clicked() && !state.new_ss_name.trim().is_empty() {
                            saved_searches.push(SavedSearch {
                                name: state.new_ss_name.trim().to_owned(),
                                query: state.new_ss_query.trim().to_owned(),
                            });
                            state.new_ss_name.clear();
                            state.new_ss_query.clear();
                        }
                    });
                    for ss in saved_searches.iter() {
                        ui.label(RichText::new(format!("{}  =>  {}", ss.name, ss.query)).font(FontId::monospace(10.5)));
                    }
                });
        }

        ActiveDialog::TemplateTester => {
            egui::Window::new("Calibre Template Tester")
                .open(&mut open)
                .default_size(vec2(540.0, 220.0))
                .show(ctx, |ui| {
                    ui.label("Variables: {title}, {authors}, {author_sort}, {series}, {series_index:02d}, {publisher}, {pubdate}, {rating}, {tags}, {formats}, {isbn}, {pages}, {#custom}");
                    ui.add_sized(
                        vec2(500.0, 48.0),
                        egui::TextEdit::multiline(&mut state.template_expr)
                            .font(FontId::monospace(11.5)),
                    );
                    if let Some(book) = primary_selected.and_then(|id| books.iter().find(|b| b.id == id)) {
                        let out = eval_template(&state.template_expr, book);
                        ui.separator();
                        ui.label(
                            RichText::new(format!("Result: {out}"))
                                .font(FontId::monospace(12.0))
                                .color(palette.emerald),
                        );
                    }
                });
        }

        ActiveDialog::Preferences => {
            egui::Window::new("Preferences — FerriShelves (Ctrl+P)")
                .open(&mut open)
                .default_size(vec2(520.0, 360.0))
                .show(ctx, |ui| {
                    ui.label(RichText::new("APPEARANCE & LAYOUT").font(FontId::monospace(10.0)).color(palette.accent));
                    ui.checkbox(&mut prefs.dark_mode, "ArtCraft Dark Studio Theme (uncheck for Light Mode)");
                    ui.checkbox(&mut prefs.show_row_numbers, "Show row numbers in book list");
                    ui.checkbox(&mut prefs.tag_browser_show_counts, "Show item counts in Tag Browser");
                    ui.checkbox(&mut prefs.cover_grid_show_title, "Show book titles beneath Cover Grid cards");
                    ui.checkbox(&mut prefs.highlight_search_mode, "Highlight search matches instead of hiding non-matches");
                    ui.separator();
                    ui.label(RichText::new("BEHAVIOR & EXPORT").font(FontId::monospace(10.0)).color(palette.accent));
                    ui.horizontal(|ui| {
                        ui.label("Default Conversion Output:");
                        egui::ComboBox::from_id_salt("pref_def_out")
                            .selected_text(&prefs.default_output_format)
                            .show_ui(ui, |ui| {
                                for f in CONVERT_OUTPUT_FORMATS {
                                    ui.selectable_value(&mut prefs.default_output_format, (*f).to_owned(), *f);
                                }
                            });
                    });
                    ui.label("Save to Disk Path Template:");
                    ui.text_edit_singleline(&mut prefs.save_template);
                });
        }

        ActiveDialog::ShortcutsHelp => {
            egui::Window::new("Keyboard Shortcuts (Calibre Standard)")
                .open(&mut open)
                .default_size(vec2(480.0, 380.0))
                .show(ctx, |ui| {
                    egui::Grid::new("shortcuts_tbl").num_columns(2).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
                        for (k, desc) in [
                            ("A", "Add books from disk"),
                            ("E", "Edit metadata (single or bulk)"),
                            ("C", "Convert books"),
                            ("V", "View / Read selected book"),
                            ("T", "Edit book (Tweak ePub code editor)"),
                            ("K", "Edit Table of Contents"),
                            ("P", "Polish book / Embed metadata"),
                            ("S", "Save to disk"),
                            ("D", "Send to device"),
                            ("O", "Open book folder"),
                            ("Q", "Toggle Quickview related drawer"),
                            ("B", "Browse all annotations & bookmarks"),
                            ("F", "Fetch news / RSS feeds"),
                            ("G", "Get books / Open catalog search"),
                            ("Del", "Remove selected book(s) to Trash"),
                            ("Ctrl+M", "Mark / unmark selected book(s)"),
                            ("Ctrl+/", "Full-Text Search across library"),
                            ("Ctrl+Shift+R", "Rescan library folder for unindexed books"),
                            ("Ctrl+Shift+N", "Browse Category Notes"),
                            ("Ctrl+P", "Preferences"),
                            ("F3 / N", "Move to next search match"),
                            ("Esc", "Return from Reader / Editor to Library"),
                        ] {
                            ui.label(RichText::new(k).font(FontId::monospace(11.0)).color(palette.accent));
                            ui.label(desc);
                            ui.end_row();
                        }
                    });
                });
        }

        ActiveDialog::JobsLog => {
            egui::Window::new("Background Jobs & Conversion Log")
                .open(&mut open)
                .default_size(vec2(540.0, 300.0))
                .show(ctx, |ui| {
                    if jobs.is_empty() {
                        ui.label(RichText::new("No jobs have run in this session yet.").color(palette.text_muted));
                    }
                    ScrollArea::vertical().show(ui, |ui| {
                        for job in jobs.iter().rev() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("#{} {}", job.id, job.title))
                                        .strong()
                                        .color(if job.completed { palette.emerald } else { palette.amber }),
                                );
                                ui.label(RichText::new(&job.status).font(FontId::monospace(10.5)));
                            });
                            ui.label(RichText::new(&job.log).size(11.0).color(palette.text_secondary));
                            ui.separator();
                        }
                    });
                });
        }
    }

    if !open {
        state.active = ActiveDialog::None;
    }

    outcome
}
