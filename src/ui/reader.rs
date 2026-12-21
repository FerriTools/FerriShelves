use crate::icons::{studio_tool_button, Icon};
use crate::model::{Annotation, AnnotationType, AppPreferences, Book, ReaderTheme};
use crate::theme::{ArtCraftPalette, RADIUS};
use crate::viewer_engine::{
    list_cbz_pages, load_cbz_page_rgba, pdf_page_count, render_pdf_page_rgba,
};
use chrono::Local;
use egui::{
    vec2, Color32, ColorImage, Context, FontFamily, FontId, Key, RichText, ScrollArea, Stroke,
    TextureHandle, TextureOptions, Ui,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeDocMode {
    ReflowableText,
    VisualPdf,
    VisualComic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFitMode {
    FitWidth,
    FitPage,
    CustomZoom,
}

enum PageRenderJob {
    Pdf {
        path: PathBuf,
        page_idx: usize,
        dpi: u32,
        ctx: Context,
    },
    Cbz {
        path: PathBuf,
        page_idx: usize,
        entry: String,
        ctx: Context,
    },
}

struct RenderedPageMsg {
    key: (usize, u32),
    result: Result<(usize, usize, Vec<u8>), String>,
}

pub struct ReaderState {
    pub book_id: i64,
    pub mode: NativeDocMode,
    pub active_format: String,
    pub chapter_idx: usize,
    pub continuous_text: bool,
    pub show_toc: bool,
    pub show_typography: bool,
    pub search_query: String,
    pub draft_highlight: String,
    pub draft_note: String,
    pub draft_color: String,
    pub show_annotate_box: bool,

    // Native Visual PDF state (continuous multi-page scrollable)
    pub pdf_path: Option<PathBuf>,
    pub pdf_page_count: usize,
    pub pdf_page_idx: usize, // 0-based
    pub pdf_page_input: String,
    pub pdf_scroll_to_page: Option<usize>,
    pub pdf_page_aspect: f32, // height / width (default A4/Letter ~1.35)

    // Native Visual Comic (CBZ) state
    pub cbz_path: Option<PathBuf>,
    pub cbz_pages: Vec<String>,
    pub cbz_page_idx: usize, // 0-based
    pub cbz_scroll_to_page: Option<usize>,
    pub cbz_double_spread: bool,
    pub cbz_rtl: bool,

    // Shared visual page viewer state (PDF + CBZ) with 2-worker async pool
    pub fit_mode: PageFitMode,
    pub zoom: f32,
    page_textures: HashMap<(usize, u32), TextureHandle>,
    in_flight: HashSet<(usize, u32)>,
    job_tx: Sender<PageRenderJob>,
    page_rx: Receiver<RenderedPageMsg>,
    last_render_err: Option<String>,
}

impl ReaderState {
    pub fn new_for_book(book: &Book, preferred_format: Option<&str>, chapter_idx: usize) -> Self {
        let pdf_path = book
            .formats
            .iter()
            .find(|f| f.format.eq_ignore_ascii_case("PDF"))
            .and_then(|f| f.path.clone())
            .filter(|p| p.exists());

        let cbz_path = book
            .formats
            .iter()
            .find(|f| {
                f.format.eq_ignore_ascii_case("CBZ") || f.format.eq_ignore_ascii_case("ZIP")
            })
            .and_then(|f| f.path.clone())
            .filter(|p| p.exists());

        let cbz_pages = cbz_path
            .as_deref()
            .map(list_cbz_pages)
            .unwrap_or_default();

        let pdf_count = pdf_path
            .as_deref()
            .map(pdf_page_count)
            .unwrap_or(0);

        let pref_upper = preferred_format.map(|s| s.to_ascii_uppercase());
        let (mode, active_format) = if pref_upper.as_deref() == Some("PDF") && pdf_path.is_some() {
            (NativeDocMode::VisualPdf, "PDF".to_owned())
        } else if matches!(pref_upper.as_deref(), Some("CBZ") | Some("ZIP")) && !cbz_pages.is_empty()
        {
            (NativeDocMode::VisualComic, "CBZ".to_owned())
        } else if let Some(ref pf) = pref_upper {
            (NativeDocMode::ReflowableText, pf.clone())
        } else if !cbz_pages.is_empty()
            && book
                .formats
                .first()
                .is_some_and(|f| f.format.eq_ignore_ascii_case("CBZ"))
        {
            (NativeDocMode::VisualComic, "CBZ".to_owned())
        } else if pdf_path.is_some()
            && book
                .formats
                .first()
                .is_some_and(|f| f.format.eq_ignore_ascii_case("PDF"))
            && chapter_idx == 0
        {
            (NativeDocMode::VisualPdf, "PDF".to_owned())
        } else {
            let fmt = book
                .formats
                .first()
                .map(|f| f.format.clone())
                .unwrap_or_else(|| "EPUB".to_owned());
            (NativeDocMode::ReflowableText, fmt)
        };

        // 2-worker parallel page render pool so continuous PDF/CBZ scrolling stays instant
        let (job_tx, job_rx) = mpsc::channel::<PageRenderJob>();
        let (res_tx, page_rx) = mpsc::channel::<RenderedPageMsg>();
        let shared_rx = Arc::new(Mutex::new(job_rx));
        for _ in 0..2 {
            let rx = Arc::clone(&shared_rx);
            let tx = res_tx.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let Ok(guard) = rx.lock() else {
                        break;
                    };
                    guard.recv()
                };
                let Ok(job) = job else {
                    break;
                };
                match job {
                    PageRenderJob::Pdf {
                        path,
                        page_idx,
                        dpi,
                        ctx,
                    } => {
                        let res = render_pdf_page_rgba(&path, page_idx + 1, dpi);
                        let _ = tx.send(RenderedPageMsg {
                            key: (page_idx, dpi),
                            result: res,
                        });
                        ctx.request_repaint();
                    }
                    PageRenderJob::Cbz {
                        path,
                        page_idx,
                        entry,
                        ctx,
                    } => {
                        let res = load_cbz_page_rgba(&path, &entry);
                        let _ = tx.send(RenderedPageMsg {
                            key: (page_idx, 1000),
                            result: res,
                        });
                        ctx.request_repaint();
                    }
                }
            });
        }

        Self {
            book_id: book.id,
            mode,
            active_format,
            chapter_idx,
            continuous_text: true,
            show_toc: true,
            show_typography: false,
            search_query: String::new(),
            draft_highlight: String::new(),
            draft_note: String::new(),
            draft_color: "amber".to_owned(),
            show_annotate_box: false,
            pdf_path,
            pdf_page_count: pdf_count.max(1),
            pdf_page_idx: 0,
            pdf_page_input: "1".to_owned(),
            pdf_scroll_to_page: None,
            pdf_page_aspect: 1.35,
            cbz_path,
            cbz_pages,
            cbz_page_idx: 0,
            cbz_scroll_to_page: None,
            cbz_double_spread: false,
            cbz_rtl: false,
            fit_mode: PageFitMode::FitWidth,
            zoom: 1.0,
            page_textures: HashMap::new(),
            in_flight: HashSet::new(),
            job_tx,
            page_rx,
            last_render_err: None,
        }
    }

    fn poll_async_pages(&mut self, ctx: &Context) {
        let mut loaded = 0usize;
        while loaded < 4 {
            match self.page_rx.try_recv() {
                Ok(msg) => {
                    self.in_flight.remove(&msg.key);
                    match msg.result {
                        Ok((w, h, rgba)) => {
                            self.last_render_err = None;
                            if w > 0 && h > 0 && msg.key.1 < 900 {
                                self.pdf_page_aspect = (h as f32 / w as f32).clamp(0.6, 2.2);
                            }
                            if self.page_textures.len() > 32 {
                                self.page_textures.clear();
                            }
                            let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                            let tex = ctx.load_texture(
                                format!("doc_page_{}_{}_{}", self.book_id, msg.key.0, msg.key.1),
                                img,
                                TextureOptions::LINEAR,
                            );
                            self.page_textures.insert(msg.key, tex);
                        }
                        Err(e) => {
                            self.last_render_err = Some(e);
                        }
                    }
                    loaded += 1;
                }
                Err(_) => break,
            }
        }
    }

    fn request_pdf_page(&mut self, ctx: &Context, page_idx: usize, dpi: u32) {
        if page_idx >= self.pdf_page_count {
            return;
        }
        let key = (page_idx, dpi);
        if self.page_textures.contains_key(&key) || self.in_flight.contains(&key) {
            return;
        }
        let Some(path) = self.pdf_path.clone() else {
            return;
        };
        self.in_flight.insert(key);
        let _ = self.job_tx.send(PageRenderJob::Pdf {
            path,
            page_idx,
            dpi,
            ctx: ctx.clone(),
        });
    }

    fn request_cbz_page(&mut self, ctx: &Context, page_idx: usize) {
        if page_idx >= self.cbz_pages.len() {
            return;
        }
        let key = (page_idx, 1000);
        if self.page_textures.contains_key(&key) || self.in_flight.contains(&key) {
            return;
        }
        let Some(path) = self.cbz_path.clone() else {
            return;
        };
        let Some(entry) = self.cbz_pages.get(page_idx).cloned() else {
            return;
        };
        self.in_flight.insert(key);
        let _ = self.job_tx.send(PageRenderJob::Cbz {
            path,
            page_idx,
            entry,
            ctx: ctx.clone(),
        });
    }
}

pub enum ReaderCommand {
    None,
    CloseReader,
    AddAnnotation(Annotation),
    UpdateProgress(i64, f32),
}

/// Renders the Native Document Viewer workspace with continuous multi-chapter EPUB/Text scrolling,
/// continuous multi-page visual PDF scrolling, and native CBZ comic viewing.
pub fn show_reader_panels(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    state: &mut ReaderState,
    book: &Book,
    annotations: &[Annotation],
    prefs: &mut AppPreferences,
) -> ReaderCommand {
    let mut cmd = ReaderCommand::None;
    state.poll_async_pages(ctx);
    if !state.in_flight.is_empty() {
        ctx.set_cursor_icon(egui::CursorIcon::Progress);
    }

    let ch_count = book.chapters.len().max(1);
    state.chapter_idx = state.chapter_idx.min(ch_count - 1);

    // Keyboard page/chapter navigation when not typing in an input
    if !ctx.egui_wants_keyboard_input() {
        let prev_k = ctx.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp));
        let next_k = ctx.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::PageDown));
        match state.mode {
            NativeDocMode::VisualPdf => {
                if prev_k && state.pdf_page_idx > 0 {
                    state.pdf_page_idx -= 1;
                    state.pdf_page_input = (state.pdf_page_idx + 1).to_string();
                    state.pdf_scroll_to_page = Some(state.pdf_page_idx);
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.pdf_page_idx + 1) as f32 / state.pdf_page_count.max(1) as f32,
                    );
                } else if next_k && state.pdf_page_idx + 1 < state.pdf_page_count {
                    state.pdf_page_idx += 1;
                    state.pdf_page_input = (state.pdf_page_idx + 1).to_string();
                    state.pdf_scroll_to_page = Some(state.pdf_page_idx);
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.pdf_page_idx + 1) as f32 / state.pdf_page_count.max(1) as f32,
                    );
                }
            }
            NativeDocMode::VisualComic => {
                let total = state.cbz_pages.len().max(1);
                let step = if state.cbz_double_spread { 2 } else { 1 };
                let go_back = if state.cbz_rtl { next_k } else { prev_k };
                let go_fwd = if state.cbz_rtl { prev_k } else { next_k };
                if go_back && state.cbz_page_idx > 0 {
                    state.cbz_page_idx = state.cbz_page_idx.saturating_sub(step);
                    state.cbz_scroll_to_page = Some(state.cbz_page_idx);
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.cbz_page_idx + 1) as f32 / total as f32,
                    );
                } else if go_fwd && state.cbz_page_idx + step < total {
                    state.cbz_page_idx += step;
                    state.cbz_scroll_to_page = Some(state.cbz_page_idx);
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.cbz_page_idx + 1) as f32 / total as f32,
                    );
                }
            }
            NativeDocMode::ReflowableText => {
                if prev_k && state.chapter_idx > 0 {
                    state.chapter_idx -= 1;
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.chapter_idx + 1) as f32 / ch_count as f32,
                    );
                } else if next_k && state.chapter_idx + 1 < ch_count {
                    state.chapter_idx += 1;
                    cmd = ReaderCommand::UpdateProgress(
                        book.id,
                        (state.chapter_idx + 1) as f32 / ch_count as f32,
                    );
                }
            }
        }
    }

    let (page_bg, page_fg, page_muted, page_border) = match prefs.reader_theme {
        ReaderTheme::Obsidian => (
            Color32::from_rgb(15, 16, 20),
            Color32::from_rgb(228, 231, 238),
            Color32::from_rgb(126, 132, 146),
            palette.border_hairline,
        ),
        ReaderTheme::WarmSepia => (
            Color32::from_rgb(244, 236, 220),
            Color32::from_rgb(56, 44, 30),
            Color32::from_rgb(130, 110, 86),
            Color32::from_rgba_unmultiplied(80, 60, 35, 36),
        ),
        ReaderTheme::CrispPaper => (
            Color32::from_rgb(250, 250, 252),
            Color32::from_rgb(24, 26, 32),
            Color32::from_rgb(112, 118, 130),
            Color32::from_rgba_unmultiplied(15, 20, 30, 28),
        ),
        ReaderTheme::MidnightSlate => (
            Color32::from_rgb(18, 24, 34),
            Color32::from_rgb(212, 224, 242),
            Color32::from_rgb(118, 138, 168),
            Color32::from_rgba_unmultiplied(120, 165, 240, 32),
        ),
    };

    // 1. TOP READER TOOLBAR PANEL
    egui::Panel::top("reader_top_toolbar")
        .frame(
            egui::Frame::NONE
                .fill(palette.bg_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border_strong))
                .inner_margin(egui::Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if studio_tool_button(
                    ui,
                    Icon::Close,
                    "Library (Esc)",
                    false,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    cmd = ReaderCommand::CloseReader;
                }
                ui.separator();
                if studio_tool_button(
                    ui,
                    Icon::Toc,
                    "Sidebar",
                    state.show_toc,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    state.show_toc = !state.show_toc;
                }

                if state.pdf_path.is_some() {
                    if ui
                        .selectable_label(
                            state.mode == NativeDocMode::VisualPdf,
                            RichText::new("PDF Pages")
                                .font(FontId::monospace(10.5))
                                .color(if state.mode == NativeDocMode::VisualPdf {
                                    palette.coral
                                } else {
                                    palette.text_secondary
                                }),
                        )
                        .clicked()
                    {
                        state.mode = NativeDocMode::VisualPdf;
                        state.active_format = "PDF".to_owned();
                    }
                }
                if !state.cbz_pages.is_empty() {
                    if ui
                        .selectable_label(
                            state.mode == NativeDocMode::VisualComic,
                            RichText::new("Comic Pages")
                                .font(FontId::monospace(10.5))
                                .color(if state.mode == NativeDocMode::VisualComic {
                                    palette.violet
                                } else {
                                    palette.text_secondary
                                }),
                        )
                        .clicked()
                    {
                        state.mode = NativeDocMode::VisualComic;
                        state.active_format = "CBZ".to_owned();
                    }
                }
                if ui
                    .selectable_label(
                        state.mode == NativeDocMode::ReflowableText,
                        RichText::new("Text Reader")
                            .font(FontId::monospace(10.5))
                            .color(if state.mode == NativeDocMode::ReflowableText {
                                palette.accent
                            } else {
                                palette.text_secondary
                            }),
                    )
                    .clicked()
                {
                    state.mode = NativeDocMode::ReflowableText;
                }

                ui.separator();

                // Always-visible quick section stepper in Text mode
                if state.mode == NativeDocMode::ReflowableText && ch_count > 1 {
                    if ui
                        .add_enabled(state.chapter_idx > 0, egui::Button::new("<").small())
                        .on_hover_text("Previous section")
                        .clicked()
                    {
                        state.chapter_idx = state.chapter_idx.saturating_sub(1);
                    }
                    ui.label(
                        RichText::new(format!("{}/{}", state.chapter_idx + 1, ch_count))
                            .font(FontId::monospace(10.0))
                            .color(palette.accent),
                    );
                    if ui
                        .add_enabled(state.chapter_idx + 1 < ch_count, egui::Button::new(">").small())
                        .on_hover_text("Next section")
                        .clicked()
                    {
                        state.chapter_idx += 1;
                    }
                    ui.add_space(4.0);
                }

                ui.label(
                    RichText::new(format!(
                        "{} [{}]",
                        book.title,
                        state.active_format.to_uppercase()
                    ))
                    .size(12.0)
                    .strong()
                    .color(palette.text_primary),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.mode == NativeDocMode::ReflowableText {
                        if studio_tool_button(
                            ui,
                            Icon::Settings,
                            "Typography",
                            state.show_typography,
                            palette.accent,
                            palette.border_strong,
                            palette.bg_hover,
                            palette.text_primary,
                            palette.text_secondary,
                        )
                        .clicked()
                        {
                            state.show_typography = !state.show_typography;
                        }
                        if ui
                            .selectable_label(
                                state.continuous_text,
                                RichText::new("Continuous").font(FontId::monospace(10.0)),
                            )
                            .on_hover_text("Scroll continuously across chapters instead of stopping at section 1")
                            .clicked()
                        {
                            state.continuous_text = !state.continuous_text;
                        }
                    } else {
                        if ui.small_button("+").on_hover_text("Zoom in").clicked() {
                            state.fit_mode = PageFitMode::CustomZoom;
                            state.zoom = (state.zoom + 0.15).min(2.5);
                        }
                        ui.label(
                            RichText::new(format!("{:.0}%", state.zoom * 100.0))
                                .font(FontId::monospace(10.0))
                                .color(palette.text_secondary),
                        );
                        if ui.small_button("−").on_hover_text("Zoom out").clicked() {
                            state.fit_mode = PageFitMode::CustomZoom;
                            state.zoom = (state.zoom - 0.15).max(0.5);
                        }
                        if ui
                            .selectable_label(state.fit_mode == PageFitMode::FitPage, "Fit Page")
                            .clicked()
                        {
                            state.fit_mode = PageFitMode::FitPage;
                            state.zoom = 1.0;
                        }
                        if ui
                            .selectable_label(state.fit_mode == PageFitMode::FitWidth, "Fit Width")
                            .clicked()
                        {
                            state.fit_mode = PageFitMode::FitWidth;
                            state.zoom = 1.0;
                        }
                        if state.mode == NativeDocMode::VisualComic {
                            ui.checkbox(&mut state.cbz_double_spread, "2-Page");
                            ui.checkbox(&mut state.cbz_rtl, "RTL");
                        }
                    }

                    if studio_tool_button(
                        ui,
                        Icon::Note,
                        "Annotate",
                        state.show_annotate_box,
                        palette.amber,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .clicked()
                    {
                        state.show_annotate_box = !state.show_annotate_box;
                    }
                    if studio_tool_button(
                        ui,
                        Icon::Bookmark,
                        "Bookmark",
                        false,
                        palette.amber,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .clicked()
                    {
                        let (loc_label, frac) = match state.mode {
                            NativeDocMode::VisualPdf => (
                                format!("PDF Page {}", state.pdf_page_idx + 1),
                                (state.pdf_page_idx + 1) as f32
                                    / state.pdf_page_count.max(1) as f32,
                            ),
                            NativeDocMode::VisualComic => (
                                format!("Comic Page {}", state.cbz_page_idx + 1),
                                (state.cbz_page_idx + 1) as f32
                                    / state.cbz_pages.len().max(1) as f32,
                            ),
                            NativeDocMode::ReflowableText => (
                                book.chapters
                                    .get(state.chapter_idx)
                                    .map(|c| c.title.clone())
                                    .unwrap_or_else(|| "Chapter".to_owned()),
                                (state.chapter_idx + 1) as f32 / ch_count as f32,
                            ),
                        };
                        cmd = ReaderCommand::AddAnnotation(Annotation {
                            id: format!("bm-{}", uuid::Uuid::new_v4()),
                            book_id: book.id,
                            format: state.active_format.clone(),
                            annot_type: AnnotationType::Bookmark,
                            chapter: loc_label.clone(),
                            highlighted_text: format!("Bookmark at {loc_label}"),
                            notes: String::new(),
                            color: "amber".to_owned(),
                            timestamp: Local::now().format("%Y-%m-%d").to_string(),
                            pos_frac: frac,
                        });
                    }
                    if state.mode == NativeDocMode::ReflowableText {
                        ui.add_sized(
                            vec2(148.0, 22.0),
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text("Find in document…"),
                        );
                    }
                });
            });

            // Optional Typography Ribbon
            if state.show_typography && state.mode == NativeDocMode::ReflowableText {
                ui.add_space(5.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("THEME:")
                            .font(FontId::monospace(10.0))
                            .color(palette.text_muted),
                    );
                    for t in [
                        ReaderTheme::Obsidian,
                        ReaderTheme::WarmSepia,
                        ReaderTheme::CrispPaper,
                        ReaderTheme::MidnightSlate,
                    ] {
                        if ui.selectable_label(prefs.reader_theme == t, t.label()).clicked() {
                            prefs.reader_theme = t;
                        }
                    }
                    ui.separator();
                    ui.label(
                        RichText::new("SIZE")
                            .font(FontId::monospace(10.0))
                            .color(palette.text_muted),
                    );
                    ui.add(egui::Slider::new(&mut prefs.reader_font_size, 12.0..=26.0).suffix("px"));
                    ui.label(
                        RichText::new("MARGIN")
                            .font(FontId::monospace(10.0))
                            .color(palette.text_muted),
                    );
                    ui.add(egui::Slider::new(&mut prefs.reader_margin_px, 16.0..=120.0).suffix("px"));
                    ui.checkbox(&mut prefs.reader_serif, "Monospace / Proof");
                });
            }

            // Optional Annotate Bar
            if state.show_annotate_box {
                ui.add_space(5.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("NEW HIGHLIGHT / NOTE")
                            .font(FontId::monospace(10.0))
                            .color(palette.amber),
                    );
                    ui.add_sized(
                        vec2(260.0, 22.0),
                        egui::TextEdit::singleline(&mut state.draft_highlight)
                            .hint_text("Quoted passage or page note…"),
                    );
                    ui.add_sized(
                        vec2(220.0, 22.0),
                        egui::TextEdit::singleline(&mut state.draft_note)
                            .hint_text("Margin commentary…"),
                    );
                    if ui.button("Save Annotation").clicked()
                        && !state.draft_highlight.trim().is_empty()
                    {
                        let loc = match state.mode {
                            NativeDocMode::VisualPdf => {
                                format!("PDF Page {}", state.pdf_page_idx + 1)
                            }
                            NativeDocMode::VisualComic => {
                                format!("Comic Page {}", state.cbz_page_idx + 1)
                            }
                            NativeDocMode::ReflowableText => book
                                .chapters
                                .get(state.chapter_idx)
                                .map(|c| c.title.clone())
                                .unwrap_or_default(),
                        };
                        cmd = ReaderCommand::AddAnnotation(Annotation {
                            id: format!("hl-{}", uuid::Uuid::new_v4()),
                            book_id: book.id,
                            format: state.active_format.clone(),
                            annot_type: AnnotationType::Highlight,
                            chapter: loc,
                            highlighted_text: state.draft_highlight.trim().to_owned(),
                            notes: state.draft_note.trim().to_owned(),
                            color: state.draft_color.clone(),
                            timestamp: Local::now().format("%Y-%m-%d").to_string(),
                            pos_frac: 0.5,
                        });
                        state.draft_highlight.clear();
                        state.draft_note.clear();
                        state.show_annotate_box = false;
                    }
                });
            }
        });

    // 2. LEFT RESIZABLE SIDEBAR (TABLE OF CONTENTS / PAGES + BOOKMARKS)
    if state.show_toc {
        egui::Panel::left("reader_toc_sidebar")
            .resizable(true)
            .default_size(250.0)
            .min_size(190.0)
            .max_size(400.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                let avail_h = ui.available_height();
                let toc_h = (avail_h * 0.64).max(160.0);

                match state.mode {
                    NativeDocMode::VisualPdf => {
                        ui.label(
                            RichText::new(format!("PDF PAGES ({})", state.pdf_page_count))
                                .font(FontId::monospace(10.0))
                                .color(palette.coral),
                        );
                        ui.add_space(6.0);
                        ScrollArea::vertical()
                            .id_salt("pdf_pages_sidebar")
                            .auto_shrink([false, false])
                            .max_height(toc_h)
                            .show_rows(ui, 22.0, state.pdf_page_count, |ui, range| {
                                for p in range {
                                    let sel = p == state.pdf_page_idx;
                                    if ui
                                        .add_sized(
                                            vec2(ui.available_width(), 20.0),
                                            egui::Button::selectable(
                                                sel,
                                                RichText::new(format!("Page {:03}", p + 1))
                                                    .font(FontId::monospace(11.0))
                                                    .color(if sel {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    }),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        state.pdf_page_idx = p;
                                        state.pdf_page_input = (p + 1).to_string();
                                        state.pdf_scroll_to_page = Some(p);
                                        cmd = ReaderCommand::UpdateProgress(
                                            book.id,
                                            (p + 1) as f32 / state.pdf_page_count.max(1) as f32,
                                        );
                                    }
                                }
                            });
                    }
                    NativeDocMode::VisualComic => {
                        ui.label(
                            RichText::new(format!("COMIC PAGES ({})", state.cbz_pages.len()))
                                .font(FontId::monospace(10.0))
                                .color(palette.violet),
                        );
                        ui.add_space(6.0);
                        ScrollArea::vertical()
                            .id_salt("cbz_pages_sidebar")
                            .auto_shrink([false, false])
                            .max_height(toc_h)
                            .show_rows(ui, 22.0, state.cbz_pages.len(), |ui, range| {
                                for i in range {
                                    let name = &state.cbz_pages[i];
                                    let sel = i == state.cbz_page_idx;
                                    let short = name.rsplit('/').next().unwrap_or(name);
                                    if ui
                                        .add_sized(
                                            vec2(ui.available_width(), 20.0),
                                            egui::Button::selectable(
                                                sel,
                                                RichText::new(format!("{:03} · {short}", i + 1))
                                                    .font(FontId::monospace(10.5))
                                                    .color(if sel {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    }),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        state.cbz_page_idx = i;
                                        state.cbz_scroll_to_page = Some(i);
                                        cmd = ReaderCommand::UpdateProgress(
                                            book.id,
                                            (i + 1) as f32 / state.cbz_pages.len().max(1) as f32,
                                        );
                                    }
                                }
                            });
                    }
                    NativeDocMode::ReflowableText => {
                        ui.label(
                            RichText::new(format!("TABLE OF CONTENTS ({})", book.chapters.len()))
                                .font(FontId::monospace(10.0))
                                .color(palette.text_muted),
                        );
                        ui.add_space(6.0);
                        ScrollArea::vertical()
                            .id_salt("reader_toc_scroll")
                            .auto_shrink([false, false])
                            .max_height(toc_h)
                            .show(ui, |ui| {
                                ui.with_layout(
                                    egui::Layout::top_down_justified(egui::Align::LEFT),
                                    |ui| {
                                        for (i, ch) in book.chapters.iter().enumerate() {
                                            let sel = i == state.chapter_idx;
                                            if ui
                                                .selectable_label(
                                                    sel,
                                                    RichText::new(format!(
                                                        "{:02}. {}",
                                                        i + 1,
                                                        ch.title
                                                    ))
                                                    .size(11.5)
                                                    .color(if sel {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    }),
                                                )
                                                .clicked()
                                            {
                                                state.chapter_idx = i;
                                                cmd = ReaderCommand::UpdateProgress(
                                                    book.id,
                                                    (i + 1) as f32 / ch_count as f32,
                                                );
                                            }
                                        }
                                    },
                                );
                            });
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.label(
                    RichText::new("BOOKMARKS & HIGHLIGHTS")
                        .font(FontId::monospace(10.0))
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);
                let my_anns: Vec<&Annotation> = annotations
                    .iter()
                    .filter(|a| a.book_id == book.id)
                    .collect();
                ScrollArea::vertical()
                    .id_salt("reader_anns_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if my_anns.is_empty() {
                            ui.label(
                                RichText::new("No highlights yet.")
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                        }
                        for ann in my_anns {
                            ui.label(
                                RichText::new(format!("• {}", ann.highlighted_text))
                                    .size(11.0)
                                    .color(palette.amber),
                            );
                            if !ann.notes.is_empty() {
                                ui.label(
                                    RichText::new(&ann.notes)
                                        .size(10.5)
                                        .color(palette.text_muted),
                                );
                            }
                            ui.add_space(4.0);
                        }
                    });
            });
    }

    // 3. CENTRAL DOCUMENT READING PANEL
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(if state.mode == NativeDocMode::ReflowableText {
                    page_bg
                } else {
                    palette.bg_canvas
                })
                .stroke(Stroke::new(1.0_f32, page_border)),
        )
        .show(ui, |ui| match state.mode {
            NativeDocMode::VisualPdf => {
                show_visual_pdf_canvas(ctx, ui, palette, state, book.id, &mut cmd);
            }
            NativeDocMode::VisualComic => {
                show_visual_comic_canvas(ctx, ui, palette, state, book.id, &mut cmd);
            }
            NativeDocMode::ReflowableText => {
                // Determine chapter window to render:
                // In Continuous mode (default), render a smooth multi-chapter stream starting at
                // `state.chapter_idx` (up to ~140 KB or 18 chapters per view) so scrolling down
                // flows naturally past cover/title pages right into Chapters 1, 2, 3...
                let start_idx = state.chapter_idx;
                let end_idx = if state.continuous_text {
                    let mut chars_budget = 0usize;
                    let mut last = start_idx;
                    while last < book.chapters.len() {
                        chars_budget += book.chapters[last].content.len();
                        last += 1;
                        if (last - start_idx) >= 18 || chars_budget >= 140_000 {
                            break;
                        }
                    }
                    last.max(start_idx + 1).min(book.chapters.len())
                } else {
                    (start_idx + 1).min(book.chapters.len())
                };

                ScrollArea::vertical()
                    .id_salt(("reader_body", book.id, state.chapter_idx, state.continuous_text))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        let side_pad = prefs.reader_margin_px.clamp(24.0, 120.0);
                        let col_w = (avail_w - side_pad * 2.0).clamp(320.0, 760.0);
                        let left_offset = ((avail_w - col_w) * 0.5).max(16.0);

                        ui.add_space(24.0);
                        ui.horizontal(|ui| {
                            ui.add_space(left_offset);
                            ui.allocate_ui_with_layout(
                                vec2(col_w, ui.available_height()),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_width(col_w);

                                    let fam = if prefs.reader_serif {
                                        FontFamily::Monospace
                                    } else {
                                        FontFamily::Proportional
                                    };
                                    let needle = state.search_query.trim().to_ascii_lowercase();

                                    for ch_i in start_idx..end_idx {
                                        let chapter = &book.chapters[ch_i];
                                        let words = chapter.content.split_whitespace().count();
                                        let est_mins = (words / 220).max(1);

                                        if ch_i > start_idx {
                                            ui.add_space(28.0);
                                            ui.separator();
                                            ui.add_space(18.0);
                                        }

                                        ui.label(
                                            RichText::new(format!(
                                                "SECTION {} OF {} · ~{} MIN READ · {} WORDS · NATIVE VIEWER",
                                                ch_i + 1,
                                                ch_count,
                                                est_mins,
                                                words
                                            ))
                                            .font(FontId::monospace(10.0))
                                            .color(page_muted),
                                        );
                                        ui.add_space(10.0);

                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&chapter.title)
                                                    .size(prefs.reader_font_size + 7.5)
                                                    .strong()
                                                    .color(page_fg),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(12.0);

                                        for para in chapter.content.split("\n\n") {
                                            let trimmed = para.trim();
                                            if trimmed.is_empty() {
                                                continue;
                                            }
                                            let (is_subhead, display_txt) =
                                                if let Some(rest) = trimmed.strip_prefix("## ") {
                                                    (true, rest.trim())
                                                } else if let Some(rest) =
                                                    trimmed.strip_prefix("# ")
                                                {
                                                    (true, rest.trim())
                                                } else {
                                                    (false, trimmed)
                                                };

                                            let hit = !needle.is_empty()
                                                && display_txt
                                                    .to_ascii_lowercase()
                                                    .contains(&needle);
                                            let frame = if hit {
                                                egui::Frame::NONE
                                                    .fill(Color32::from_rgba_unmultiplied(
                                                        235, 173, 62, 36,
                                                    ))
                                                    .corner_radius(RADIUS)
                                                    .inner_margin(egui::Margin::same(6))
                                            } else {
                                                egui::Frame::NONE
                                            };

                                            if is_subhead {
                                                ui.add_space(8.0);
                                            }
                                            frame.show(ui, |ui| {
                                                let rt = if is_subhead {
                                                    RichText::new(display_txt)
                                                        .font(FontId::new(
                                                            prefs.reader_font_size + 3.5,
                                                            fam.clone(),
                                                        ))
                                                        .strong()
                                                        .color(page_fg)
                                                } else {
                                                    RichText::new(display_txt)
                                                        .font(FontId::new(
                                                            prefs.reader_font_size,
                                                            fam.clone(),
                                                        ))
                                                        .color(page_fg)
                                                };
                                                ui.add(egui::Label::new(rt).wrap());
                                            });
                                            ui.add_space(if is_subhead {
                                                8.0
                                            } else {
                                                prefs.reader_font_size * 0.72
                                            });
                                        }
                                    }

                                    ui.add_space(28.0);
                                    ui.separator();
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                state.chapter_idx > 0,
                                                egui::Button::new("< Previous Section"),
                                            )
                                            .clicked()
                                        {
                                            state.chapter_idx =
                                                state.chapter_idx.saturating_sub(1);
                                            cmd = ReaderCommand::UpdateProgress(
                                                book.id,
                                                (state.chapter_idx + 1) as f32 / ch_count as f32,
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let next_target = if state.continuous_text {
                                                    end_idx
                                                } else {
                                                    state.chapter_idx + 1
                                                };
                                                if ui
                                                    .add_enabled(
                                                        next_target < ch_count,
                                                        egui::Button::new(if state.continuous_text {
                                                            "Continue to Next Chapters >"
                                                        } else {
                                                            "Next Section >"
                                                        }),
                                                    )
                                                    .clicked()
                                                {
                                                    state.chapter_idx = next_target;
                                                    cmd = ReaderCommand::UpdateProgress(
                                                        book.id,
                                                        (state.chapter_idx + 1) as f32
                                                            / ch_count as f32,
                                                    );
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(36.0);
                                },
                            );
                        });
                    });
            }
        });

    cmd
}

/// True continuous multi-page vertical scrollable Native PDF Viewer!
fn show_visual_pdf_canvas(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    state: &mut ReaderState,
    book_id: i64,
    cmd: &mut ReaderCommand,
) {
    let dpi = if state.zoom > 1.35 { 180 } else { 132 };

    egui::Frame::NONE
        .fill(palette.bg_canvas)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(state.pdf_page_idx > 0, egui::Button::new("< Prev Page"))
                    .clicked()
                {
                    state.pdf_page_idx -= 1;
                    state.pdf_page_input = (state.pdf_page_idx + 1).to_string();
                    state.pdf_scroll_to_page = Some(state.pdf_page_idx);
                    *cmd = ReaderCommand::UpdateProgress(
                        book_id,
                        (state.pdf_page_idx + 1) as f32 / state.pdf_page_count.max(1) as f32,
                    );
                }
                ui.label(RichText::new("Page").size(11.5).color(palette.text_muted));
                let r = ui.add_sized(
                    vec2(48.0, 22.0),
                    egui::TextEdit::singleline(&mut state.pdf_page_input)
                        .font(FontId::monospace(11.0)),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if let Ok(p) = state.pdf_page_input.trim().parse::<usize>() {
                        if p >= 1 && p <= state.pdf_page_count {
                            state.pdf_page_idx = p - 1;
                            state.pdf_scroll_to_page = Some(state.pdf_page_idx);
                            *cmd = ReaderCommand::UpdateProgress(
                                book_id,
                                p as f32 / state.pdf_page_count.max(1) as f32,
                            );
                        }
                    }
                }
                ui.label(
                    RichText::new(format!("/ {}", state.pdf_page_count))
                        .font(FontId::monospace(11.0))
                        .color(palette.text_secondary),
                );
                if ui
                    .add_enabled(
                        state.pdf_page_idx + 1 < state.pdf_page_count,
                        egui::Button::new("Next Page >"),
                    )
                    .clicked()
                {
                    state.pdf_page_idx += 1;
                    state.pdf_page_input = (state.pdf_page_idx + 1).to_string();
                    state.pdf_scroll_to_page = Some(state.pdf_page_idx);
                    *cmd = ReaderCommand::UpdateProgress(
                        book_id,
                        (state.pdf_page_idx + 1) as f32 / state.pdf_page_count.max(1) as f32,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("NATIVE CONTINUOUS PDF VIEWER · SCROLL OR ←/→")
                            .font(FontId::monospace(9.5))
                            .color(palette.text_muted),
                    );
                });
            });

            ui.separator();

            let view_w = (ui.available_width() - 28.0).max(240.0);
            let view_h = (ui.available_height() - 16.0).max(260.0);

            // Compute consistent page box dimensions so virtualized continuous scrolling is rock-steady
            let (slot_w, slot_img_h) = match state.fit_mode {
                PageFitMode::FitWidth => {
                    let w = view_w.min(920.0);
                    (w, w * state.pdf_page_aspect)
                }
                PageFitMode::FitPage => {
                    let h = (view_h - 36.0).max(240.0);
                    let w = (h / state.pdf_page_aspect).min(view_w);
                    (w, w * state.pdf_page_aspect)
                }
                PageFitMode::CustomZoom => {
                    let w = (680.0 * state.zoom).clamp(280.0, 1800.0);
                    (w, w * state.pdf_page_aspect)
                }
            };
            let row_h = slot_img_h + 26.0;

            let mut scroll = ScrollArea::both()
                .id_salt(("pdf_continuous_canvas", book_id))
                .auto_shrink([false, false]);
            if let Some(target_pg) = state.pdf_scroll_to_page.take() {
                scroll = scroll.vertical_scroll_offset(target_pg as f32 * row_h);
            }

            let mut first_visible = None;
            scroll.show_rows(ui, row_h, state.pdf_page_count, |ui, range| {
                for p_idx in range.clone() {
                    if first_visible.is_none() {
                        first_visible = Some(p_idx);
                    }
                    state.request_pdf_page(ctx, p_idx, dpi);
                    let key = (p_idx, dpi);

                    ui.vertical_centered(|ui| {
                        let page_frame = egui::Frame::NONE
                            .fill(palette.bg_panel)
                            .stroke(Stroke::new(1.0_f32, palette.border_strong))
                            .corner_radius(RADIUS);
                        page_frame.show(ui, |ui| {
                            if let Some(tex) = state.page_textures.get(&key) {
                                let raw = tex.resolution_vec2();
                                let disp = compute_fit_size(
                                    raw,
                                    slot_w,
                                    slot_img_h,
                                    PageFitMode::FitPage,
                                    1.0,
                                );
                                ui.image((tex.id(), disp));
                            } else {
                                ui.allocate_ui_with_layout(
                                    vec2(slot_w, slot_img_h),
                                    egui::Layout::centered_and_justified(
                                        egui::Direction::TopDown,
                                    ),
                                    |ui| {
                                        if let Some(err) = &state.last_render_err {
                                            ui.label(RichText::new(err).color(palette.coral));
                                        } else {
                                            ui.spinner();
                                        }
                                    },
                                );
                            }
                        });
                        ui.label(
                            RichText::new(format!("Page {} / {}", p_idx + 1, state.pdf_page_count))
                                .font(FontId::monospace(9.5))
                                .color(palette.text_muted),
                        );
                        ui.add_space(8.0);
                    });
                }

                // Prefetch next page right below viewport so scrolling stays instant
                if range.end < state.pdf_page_count {
                    state.request_pdf_page(ctx, range.end, dpi);
                }
            });

            if let Some(vis) = first_visible {
                if vis != state.pdf_page_idx {
                    state.pdf_page_idx = vis;
                    state.pdf_page_input = (vis + 1).to_string();
                }
            }
        });
}

fn show_visual_comic_canvas(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    state: &mut ReaderState,
    book_id: i64,
    cmd: &mut ReaderCommand,
) {
    let total = state.cbz_pages.len().max(1);
    state.cbz_page_idx = state.cbz_page_idx.min(total - 1);
    let step = if state.cbz_double_spread { 2 } else { 1 };

    egui::Frame::NONE
        .fill(palette.bg_canvas)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(state.cbz_page_idx > 0, egui::Button::new("< Prev"))
                    .clicked()
                {
                    state.cbz_page_idx = state.cbz_page_idx.saturating_sub(step);
                    state.cbz_scroll_to_page = Some(state.cbz_page_idx);
                    *cmd = ReaderCommand::UpdateProgress(
                        book_id,
                        (state.cbz_page_idx + 1) as f32 / total as f32,
                    );
                }
                ui.label(
                    RichText::new(format!("Page {} / {total}", state.cbz_page_idx + 1))
                        .font(FontId::monospace(11.0))
                        .color(palette.text_secondary),
                );
                if ui
                    .add_enabled(
                        state.cbz_page_idx + step < total,
                        egui::Button::new("Next >"),
                    )
                    .clicked()
                {
                    state.cbz_page_idx += step;
                    state.cbz_scroll_to_page = Some(state.cbz_page_idx);
                    *cmd = ReaderCommand::UpdateProgress(
                        book_id,
                        (state.cbz_page_idx + 1) as f32 / total as f32,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("NATIVE CONTINUOUS COMIC / CBZ VIEWER")
                            .font(FontId::monospace(9.5))
                            .color(palette.violet),
                    );
                });
            });

            ui.separator();

            let view_w = (ui.available_width() - 28.0).max(240.0);
            let view_h = (ui.available_height() - 16.0).max(260.0);

            if state.cbz_double_spread {
                let key1 = (state.cbz_page_idx, 1000);
                state.request_cbz_page(ctx, state.cbz_page_idx);
                let key2 = if state.cbz_page_idx + 1 < total {
                    state.request_cbz_page(ctx, state.cbz_page_idx + 1);
                    Some((state.cbz_page_idx + 1, 1000))
                } else {
                    None
                };

                ScrollArea::both()
                    .id_salt(("cbz_spread", book_id, state.cbz_page_idx))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(tex1) = state.page_textures.get(&key1) {
                                if let Some(tex2) = key2.and_then(|k| state.page_textures.get(&k)) {
                                    let half_w = view_w * 0.49;
                                    let d1 = compute_fit_size(
                                        tex1.resolution_vec2(),
                                        half_w,
                                        view_h,
                                        state.fit_mode,
                                        state.zoom,
                                    );
                                    let d2 = compute_fit_size(
                                        tex2.resolution_vec2(),
                                        half_w,
                                        view_h,
                                        state.fit_mode,
                                        state.zoom,
                                    );
                                    ui.horizontal(|ui| {
                                        if state.cbz_rtl {
                                            ui.image((tex2.id(), d2));
                                            ui.image((tex1.id(), d1));
                                        } else {
                                            ui.image((tex1.id(), d1));
                                            ui.image((tex2.id(), d2));
                                        }
                                    });
                                } else {
                                    let disp = compute_fit_size(
                                        tex1.resolution_vec2(),
                                        view_w,
                                        view_h,
                                        state.fit_mode,
                                        state.zoom,
                                    );
                                    ui.image((tex1.id(), disp));
                                }
                            } else {
                                ui.add_space(60.0);
                                ui.spinner();
                            }
                        });
                    });
            } else {
                // Continuous vertical comic scroll
                let slot_w = view_w.min(900.0);
                let slot_h = (slot_w * 1.4).max(320.0);
                let row_h = slot_h + 24.0;
                let mut scroll = ScrollArea::both()
                    .id_salt(("cbz_continuous", book_id))
                    .auto_shrink([false, false]);
                if let Some(tp) = state.cbz_scroll_to_page.take() {
                    scroll = scroll.vertical_scroll_offset(tp as f32 * row_h);
                }
                let mut first_vis = None;
                scroll.show_rows(ui, row_h, total, |ui, range| {
                    for p in range.clone() {
                        if first_vis.is_none() {
                            first_vis = Some(p);
                        }
                        state.request_cbz_page(ctx, p);
                        let key = (p, 1000);
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = state.page_textures.get(&key) {
                                let disp = compute_fit_size(
                                    tex.resolution_vec2(),
                                    slot_w,
                                    slot_h,
                                    PageFitMode::FitPage,
                                    1.0,
                                );
                                ui.image((tex.id(), disp));
                            } else {
                                ui.allocate_ui_with_layout(
                                    vec2(slot_w, slot_h),
                                    egui::Layout::centered_and_justified(
                                        egui::Direction::TopDown,
                                    ),
                                    |ui| {
                                        ui.spinner();
                                    },
                                );
                            }
                            ui.label(
                                RichText::new(format!("Page {} / {total}", p + 1))
                                    .font(FontId::monospace(9.5))
                                    .color(palette.text_muted),
                            );
                            ui.add_space(6.0);
                        });
                    }
                    if range.end < total {
                        state.request_cbz_page(ctx, range.end);
                    }
                });
                if let Some(v) = first_vis {
                    state.cbz_page_idx = v;
                }
            }
        });
}

fn compute_fit_size(
    raw: egui::Vec2,
    avail_w: f32,
    avail_h: f32,
    fit: PageFitMode,
    zoom: f32,
) -> egui::Vec2 {
    if raw.x <= 1.0 || raw.y <= 1.0 {
        return vec2(400.0, 560.0);
    }
    match fit {
        PageFitMode::FitWidth => {
            let scale = (avail_w / raw.x).clamp(0.15, 3.0);
            raw * scale
        }
        PageFitMode::FitPage => {
            let scale = (avail_w / raw.x).min(avail_h / raw.y).clamp(0.15, 3.0);
            raw * scale
        }
        PageFitMode::CustomZoom => raw * zoom.clamp(0.4, 3.0),
    }
}
