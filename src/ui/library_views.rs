use crate::ebook::hue_to_studio_pair;
use crate::icons::{paint_animated_icon, Icon};
use crate::model::{AppPreferences, Book, SortColumn, ViewMode};
use crate::theme::{ArtCraftPalette, RADIUS};
use crate::ui::covers::{paint_book_cover, CoverTextureCache};
use egui::{
    pos2, vec2, Align2, Color32, Context, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
};
use std::collections::HashSet;

#[derive(Default)]
pub struct LibraryViewActions {
    pub select_book: Option<(i64, bool)>, // (book_id, additive ctrl-click)
    pub open_reader: Option<i64>,
    pub open_edit_metadata: Option<i64>,
    pub open_convert: Option<i64>,
    pub open_editor: Option<i64>,
    pub open_toc_editor: Option<i64>,
    pub polish_book: Option<i64>,
    pub save_to_disk: Option<i64>,
    pub send_to_device: Option<i64>,
    pub toggle_mark: Option<i64>,
    pub delete_book: Option<i64>,
    pub open_folder: Option<i64>,
    pub find_similar: Option<(String, String)>, // ("author"|"series"|"publisher"|"tag", value)
    pub sort_by: Option<SortColumn>,
}

#[allow(clippy::too_many_arguments)]
pub fn show_library_workspace(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    view_mode: ViewMode,
    books: &[&Book],
    all_books: &[Book],
    highlighted_ids: &HashSet<i64>,
    selected_ids: &HashSet<i64>,
    primary_selected: Option<i64>,
    sort_col: SortColumn,
    sort_asc: bool,
    prefs: &mut AppPreferences,
    cover_cache: &mut CoverTextureCache,
) -> LibraryViewActions {
    let mut actions = LibraryViewActions::default();

    // If Quickview is active, reserve a crisp bottom drawer
    let total_h = ui.available_height();
    let main_h = if prefs.show_quickview {
        (total_h * 0.70).max(200.0)
    } else {
        total_h
    };

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), main_h),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| match view_mode {
            ViewMode::Table => show_table_view(
                ui,
                palette,
                books,
                highlighted_ids,
                selected_ids,
                primary_selected,
                sort_col,
                sort_asc,
                prefs,
                &mut actions,
            ),
            ViewMode::CoverGrid => show_cover_grid_view(
                ctx,
                ui,
                palette,
                books,
                selected_ids,
                primary_selected,
                prefs,
                cover_cache,
                &mut actions,
            ),
            ViewMode::Bookshelf => show_bookshelf_view(
                ui,
                palette,
                books,
                selected_ids,
                primary_selected,
                prefs,
                &mut actions,
            ),
            ViewMode::SplitBrowser => show_split_browser_view(
                ctx,
                ui,
                palette,
                books,
                highlighted_ids,
                selected_ids,
                primary_selected,
                sort_col,
                sort_asc,
                prefs,
                cover_cache,
                &mut actions,
            ),
        },
    );

    if prefs.show_quickview {
        ui.add_space(4.0);
        show_quickview_drawer(ui, palette, all_books, primary_selected, &mut actions);
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn show_table_view(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    books: &[&Book],
    highlighted_ids: &HashSet<i64>,
    selected_ids: &HashSet<i64>,
    primary_selected: Option<i64>,
    sort_col: SortColumn,
    sort_asc: bool,
    prefs: &AppPreferences,
    actions: &mut LibraryViewActions,
) {
    let avail_w = ui.available_width().max(520.0);
    let num_w = if prefs.show_row_numbers { 36.0 } else { 0.0 };
    let rating_w = 78.0;
    let formats_w = 98.0;
    let size_w = 66.0;
    let pages_w = 50.0;
    let date_w = 88.0;
    let fixed_w = num_w + rating_w + formats_w + size_w + pages_w + date_w;
    let flex_w = (avail_w - fixed_w - 10.0).max(280.0);

    let title_w = flex_w * 0.41;
    let author_w = flex_w * 0.24;
    let series_w = flex_w * 0.18;
    let tags_w = flex_w * 0.17;

    // Sticky Header Bar
    let (hdr_rect, _) = ui.allocate_exact_size(vec2(avail_w, 26.0), Sense::hover());
    ui.painter().rect_filled(hdr_rect, 0.0, palette.bg_elevated);
    ui.painter().line_segment(
        [
            pos2(hdr_rect.left(), hdr_rect.bottom()),
            pos2(hdr_rect.right(), hdr_rect.bottom()),
        ],
        Stroke::new(1.0_f32, palette.border_strong),
    );

    let mut x = hdr_rect.left() + 4.0;
    if prefs.show_row_numbers {
        header_cell(
            ui,
            palette,
            Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(num_w, 26.0)),
            "#",
            Some(SortColumn::Id),
            sort_col,
            sort_asc,
            actions,
        );
        x += num_w;
    }
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(title_w, 26.0)),
        "TITLE",
        Some(SortColumn::Title),
        sort_col,
        sort_asc,
        actions,
    );
    x += title_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(author_w, 26.0)),
        "AUTHORS",
        Some(SortColumn::Authors),
        sort_col,
        sort_asc,
        actions,
    );
    x += author_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(rating_w, 26.0)),
        "RATING",
        Some(SortColumn::Rating),
        sort_col,
        sort_asc,
        actions,
    );
    x += rating_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(series_w, 26.0)),
        "SERIES",
        Some(SortColumn::Series),
        sort_col,
        sort_asc,
        actions,
    );
    x += series_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(tags_w, 26.0)),
        "TAGS",
        None,
        sort_col,
        sort_asc,
        actions,
    );
    x += tags_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(formats_w, 26.0)),
        "FORMATS",
        None,
        sort_col,
        sort_asc,
        actions,
    );
    x += formats_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(size_w, 26.0)),
        "SIZE",
        Some(SortColumn::Size),
        sort_col,
        sort_asc,
        actions,
    );
    x += size_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(pages_w, 26.0)),
        "PAGES",
        Some(SortColumn::Pages),
        sort_col,
        sort_asc,
        actions,
    );
    x += pages_w;
    header_cell(
        ui,
        palette,
        Rect::from_min_size(pos2(x, hdr_rect.top()), vec2(date_w, 26.0)),
        "PUBLISHED",
        Some(SortColumn::Published),
        sort_col,
        sort_asc,
        actions,
    );

    if books.is_empty() {
        ui.add_space(48.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("No books match the current search or virtual library filter.")
                    .size(13.0)
                    .color(palette.text_muted),
            );
        });
        return;
    }

    let row_h = 30.0;
    ScrollArea::vertical()
        .id_salt("book_table_rows")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, books.len(), |ui, row_range| {
            for row_idx in row_range {
                let book = books[row_idx];
                let is_sel = selected_ids.contains(&book.id);
                let is_primary = primary_selected == Some(book.id);
                let is_hl = highlighted_ids.contains(&book.id);

                let (rect, resp) =
                    ui.allocate_exact_size(vec2(avail_w, row_h), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                if ui.is_rect_visible(rect) {
                    let bg = if is_sel {
                        palette.bg_selected
                    } else if is_hl {
                        Color32::from_rgba_unmultiplied(
                            palette.amber.r(),
                            palette.amber.g(),
                            palette.amber.b(),
                            24,
                        )
                    } else if resp.hovered() {
                        palette.bg_hover
                    } else if row_idx % 2 == 1 {
                        Color32::from_rgba_unmultiplied(255, 255, 255, if palette.is_dark { 4 } else { 0 })
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, 0.0, bg);

                    if is_primary {
                        ui.painter().rect_filled(
                            Rect::from_min_size(rect.min, vec2(2.5, rect.height())),
                            0.0,
                            palette.accent,
                        );
                    }

                    // Bottom hairline divider
                    ui.painter().line_segment(
                        [
                            pos2(rect.left(), rect.bottom()),
                            pos2(rect.right(), rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, palette.border_hairline),
                    );

                    let mut rx = rect.left() + 4.0;
                    let cy = rect.center().y;

                    // Row number + status dots
                    if prefs.show_row_numbers {
                        if book.marked {
                            ui.painter().circle_filled(pos2(rx + 4.0, cy), 2.8, palette.amber);
                        } else if book.on_device {
                            ui.painter()
                                .circle_filled(pos2(rx + 4.0, cy), 2.8, palette.emerald);
                        }
                        ui.painter().text(
                            pos2(rx + num_w - 8.0, cy),
                            Align2::RIGHT_CENTER,
                            format!("{}", row_idx + 1),
                            FontId::monospace(11.5),
                            palette.text_muted,
                        );
                        rx += num_w;
                    }

                    // Title
                    let title_clip =
                        Rect::from_min_size(pos2(rx, rect.top()), vec2(title_w - 8.0, row_h));
                    ui.painter().with_clip_rect(title_clip).text(
                        pos2(rx + 4.0, cy),
                        Align2::LEFT_CENTER,
                        &book.title,
                        FontId::proportional(13.0),
                        palette.text_primary,
                    );
                    rx += title_w;

                    // Authors
                    let auth_clip =
                        Rect::from_min_size(pos2(rx, rect.top()), vec2(author_w - 8.0, row_h));
                    ui.painter().with_clip_rect(auth_clip).text(
                        pos2(rx + 4.0, cy),
                        Align2::LEFT_CENTER,
                        book.authors_display(),
                        FontId::proportional(12.5),
                        palette.text_secondary,
                    );
                    rx += author_w;

                    // Rating stars (5 crisp animated stars)
                    let stars = book.stars();
                    for s in 0..5u8 {
                        let sr = Rect::from_center_size(
                            pos2(rx + 10.0 + s as f32 * 13.0, cy),
                            vec2(12.0, 12.0),
                        );
                        if s < stars {
                            paint_animated_icon(
                                ui,
                                resp.id.with(("row_star", book.id, s)),
                                sr,
                                Icon::StarFilled,
                                palette.amber,
                                resp.hovered(),
                            );
                        } else {
                            paint_animated_icon(
                                ui,
                                resp.id.with(("row_star", book.id, s)),
                                sr,
                                Icon::Star,
                                palette.text_muted,
                                false,
                            );
                        }
                    }
                    rx += rating_w;

                    // Series
                    let ser_clip =
                        Rect::from_min_size(pos2(rx, rect.top()), vec2(series_w - 8.0, row_h));
                    ui.painter().with_clip_rect(ser_clip).text(
                        pos2(rx + 4.0, cy),
                        Align2::LEFT_CENTER,
                        book.series_display(),
                        FontId::proportional(12.5),
                        palette.text_secondary,
                    );
                    rx += series_w;

                    // Tags
                    let tags_str = book.tags.join(", ");
                    let tags_clip =
                        Rect::from_min_size(pos2(rx, rect.top()), vec2(tags_w - 8.0, row_h));
                    ui.painter().with_clip_rect(tags_clip).text(
                        pos2(rx + 4.0, cy),
                        Align2::LEFT_CENTER,
                        tags_str,
                        FontId::proportional(12.0),
                        palette.text_muted,
                    );
                    rx += tags_w;

                    // Formats pills
                    let mut fx = rx + 2.0;
                    for fmt in book.formats.iter().take(2) {
                        let fc = format_badge_color(&fmt.format, palette);
                        let pill_w = (fmt.format.len() as f32 * 6.8 + 10.0).min(48.0);
                        let pr = Rect::from_center_size(
                            pos2(fx + pill_w * 0.5, cy),
                            vec2(pill_w, 17.0),
                        );
                        ui.painter().rect(
                            pr,
                            2.5,
                            Color32::from_rgba_unmultiplied(fc.r(), fc.g(), fc.b(), 26),
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(fc.r(), fc.g(), fc.b(), 90),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            pr.center(),
                            Align2::CENTER_CENTER,
                            &fmt.format,
                            FontId::monospace(10.2),
                            fc,
                        );
                        fx += pill_w + 4.0;
                    }
                    rx += formats_w;

                    // Size (tabular monospace)
                    ui.painter().text(
                        pos2(rx + size_w - 8.0, cy),
                        Align2::RIGHT_CENTER,
                        Book::format_size_human(book.primary_size_bytes()),
                        FontId::monospace(11.3),
                        palette.text_muted,
                    );
                    rx += size_w;

                    // Pages
                    ui.painter().text(
                        pos2(rx + pages_w - 8.0, cy),
                        Align2::RIGHT_CENTER,
                        format!("{}", book.pages),
                        FontId::monospace(11.3),
                        palette.text_muted,
                    );
                    rx += pages_w;

                    // Published date
                    ui.painter().text(
                        pos2(rx + date_w - 10.0, cy),
                        Align2::RIGHT_CENTER,
                        &book.pubdate,
                        FontId::monospace(11.3),
                        palette.text_muted,
                    );
                }

                if resp.clicked() {
                    let additive = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                    actions.select_book = Some((book.id, additive));
                }
                if resp.double_clicked() {
                    actions.open_reader = Some(book.id);
                }
                book_context_menu(&resp, book, actions);
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn header_cell(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    rect: Rect,
    label: &str,
    col: Option<SortColumn>,
    active_col: SortColumn,
    asc: bool,
    actions: &mut LibraryViewActions,
) {
    let resp = ui.interact(rect, ui.scope_id().with(("hdr", label)), Sense::click());
    let resp = if col.is_some() {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let is_active = col == Some(active_col);
    if resp.hovered() && col.is_some() {
        ui.painter().rect_filled(rect, 0.0, palette.bg_hover);
    }
    let arrow = if is_active {
        if asc {
            " ▲"
        } else {
            " ▼"
        }
    } else {
        ""
    };
    ui.painter().text(
        pos2(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        format!("{label}{arrow}"),
        FontId::monospace(10.6),
        if is_active {
            palette.accent
        } else {
            palette.text_muted
        },
    );
    if let Some(c) = col {
        if resp.clicked() {
            actions.sort_by = Some(c);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_cover_grid_view(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    books: &[&Book],
    selected_ids: &HashSet<i64>,
    primary_selected: Option<i64>,
    prefs: &mut AppPreferences,
    cover_cache: &mut CoverTextureCache,
    actions: &mut LibraryViewActions,
) {
    // Sub-bar for grid zoom & title toggle
    egui::Frame::NONE
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("COVER GRID")
                        .font(FontId::monospace(10.0))
                        .color(palette.text_muted),
                );
                ui.add_space(12.0);
                ui.label(RichText::new("Card Width").size(11.0).color(palette.text_secondary));
                ui.add(egui::Slider::new(&mut prefs.cover_grid_card_width, 110.0..=210.0).show_value(false));
                ui.checkbox(&mut prefs.cover_grid_show_title, "Show Titles");
            });
        });

    let avail_w = ui.available_width().max(240.0);
    let card_w = prefs.cover_grid_card_width;
    let cover_h = card_w / 0.75; // Exact Calibre 3:4 aspect ratio (1200x1600)
    let gap = 14.0;
    let cols = ((avail_w - 20.0) / (card_w + gap)).floor().max(1.0) as usize;
    let text_extra = if prefs.cover_grid_show_title { 44.0 } else { 18.0 };
    let card_h = cover_h + text_extra;
    let row_h = card_h + 12.0;
    let num_rows = books.len().div_ceil(cols);

    ScrollArea::vertical()
        .id_salt("cover_grid_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, num_rows, |ui, row_range| {
            for row_idx in row_range {
                let start = row_idx * cols;
                let end = (start + cols).min(books.len());
                let chunk = &books[start..end];
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    for book in chunk {
                        let is_sel = selected_ids.contains(&book.id)
                            || primary_selected == Some(book.id);
                        let (card_rect, resp) =
                            ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                        if ui.is_rect_visible(card_rect) {
                            let cov_rect =
                                Rect::from_min_size(card_rect.min, vec2(card_w, cover_h));
                            paint_book_cover(
                                ctx,
                                ui.painter(),
                                cov_rect,
                                book,
                                cover_cache,
                                palette,
                                is_sel || resp.hovered(),
                            );

                            // Format pill overlay top-right
                            if let Some(f) = book.formats.first() {
                                let fc = format_badge_color(&f.format, palette);
                                let badge = Rect::from_min_size(
                                    pos2(cov_rect.right() - 42.0, cov_rect.top() + 6.0),
                                    vec2(36.0, 15.0),
                                );
                                ui.painter().rect_filled(
                                    badge,
                                    2.0,
                                    Color32::from_rgba_unmultiplied(12, 13, 16, 210),
                                );
                                ui.painter().rect_stroke(
                                    badge,
                                    2.0,
                                    Stroke::new(1.0_f32, fc),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    badge.center(),
                                    Align2::CENTER_CENTER,
                                    &f.format,
                                    FontId::monospace(8.5),
                                    fc,
                                );
                            }

                            if prefs.cover_grid_show_title {
                                let clip = Rect::from_min_max(
                                    pos2(card_rect.left(), cov_rect.bottom() + 4.0),
                                    card_rect.max,
                                );
                                let cp = ui.painter().with_clip_rect(clip);
                                cp.text(
                                    pos2(card_rect.left() + 1.0, cov_rect.bottom() + 6.0),
                                    Align2::LEFT_TOP,
                                    &book.title,
                                    FontId::proportional(11.5),
                                    if is_sel {
                                        palette.accent
                                    } else {
                                        palette.text_primary
                                    },
                                );
                                cp.text(
                                    pos2(card_rect.left() + 1.0, cov_rect.bottom() + 22.0),
                                    Align2::LEFT_TOP,
                                    book.authors_display(),
                                    FontId::proportional(10.5),
                                    palette.text_muted,
                                );
                            }
                        }

                        if resp.clicked() {
                            let additive = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                            actions.select_book = Some((book.id, additive));
                        }
                        if resp.double_clicked() {
                            actions.open_reader = Some(book.id);
                        }
                        book_context_menu(&resp, book, actions);
                        ui.add_space(gap);
                    }
                });
                ui.add_space(12.0);
            }
        });
}

/// Calibre 9.14 Bookshelf View — vertical interactive spines standing on minimalist dark shelves.
fn show_bookshelf_view(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    books: &[&Book],
    selected_ids: &HashSet<i64>,
    primary_selected: Option<i64>,
    prefs: &mut AppPreferences,
    actions: &mut LibraryViewActions,
) {
    egui::Frame::NONE
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("BOOKSHELF SPINE VIEW")
                        .font(FontId::monospace(10.0))
                        .color(palette.text_muted),
                );
                ui.add_space(12.0);
                ui.label(RichText::new("Spine Scale").size(11.0).color(palette.text_secondary));
                // Matches Calibre 9.14 bookshelf_min_font_multiplier (0.75) .. bookshelf_max_font_multiplier (1.3)
                ui.add(egui::Slider::new(&mut prefs.bookshelf_font_scale, 0.75..=1.30));
            });
        });

    let shelf_w = (ui.available_width() - 32.0).max(300.0);
    let base_h = 228.0 * prefs.bookshelf_font_scale;

    ScrollArea::vertical()
        .id_salt("bookshelf_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(14.0);
            let mut idx = 0;
            while idx < books.len() {
                let mut row_books = Vec::new();
                let mut used_w = 0.0f32;
                while idx < books.len() {
                    let b = books[idx];
                    // Calibre 9.14 logarithmic spine width formula (bookshelf_view.py):
                    // base_log(f, b=2.0) = ln(1 + clamp(f, 0, 1) * b) / ln(b + 1)
                    let f_raw = if b.pages > 0 {
                        (b.pages as f32) / 1500.0
                    } else {
                        ((b.primary_size_bytes() / 1500) as f32) / 2000.0
                    };
                    let log_norm = (1.0 + f_raw.clamp(0.0, 1.0) * 2.0).ln() / 3.0_f32.ln();
                    let spine_w = (30.0 + log_norm * (62.0 - 30.0)) * prefs.bookshelf_font_scale;
                    if !row_books.is_empty() && used_w + spine_w + 6.0 > shelf_w {
                        break;
                    }
                    row_books.push((b, spine_w));
                    used_w += spine_w + 6.0;
                    idx += 1;
                }

                // Draw one shelf row
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let (shelf_rect, _) =
                        ui.allocate_exact_size(vec2(shelf_w, base_h + 18.0), Sense::hover());

                    // Minimalist ArtCraft studio shelf plank
                    let plank = Rect::from_min_size(
                        pos2(shelf_rect.left(), shelf_rect.bottom() - 10.0),
                        vec2(shelf_rect.width(), 8.0),
                    );
                    ui.painter().rect(
                        plank,
                        2.0,
                        palette.bg_elevated,
                        Stroke::new(1.0_f32, palette.border_strong),
                        egui::StrokeKind::Inside,
                    );

                    let mut sx = shelf_rect.left() + 8.0;
                    for (book, sw) in row_books {
                        let sh = base_h - ((book.id % 5) as f32 * 6.0);
                        let is_sel = selected_ids.contains(&book.id)
                            || primary_selected == Some(book.id);
                        let lift = if is_sel { 10.0 } else { 0.0 };
                        let spine_rect = Rect::from_min_size(
                            pos2(sx, plank.top() - sh - lift),
                            vec2(sw, sh),
                        );

                        let resp = ui
                            .interact(spine_rect, ui.scope_id().with(("spine", book.id)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);

                        let (base_rgb, acc_rgb) = hue_to_studio_pair(book.cover_hue);
                        let fill = Color32::from_rgb(base_rgb[0], base_rgb[1], base_rgb[2]);
                        let acc = Color32::from_rgb(acc_rgb[0], acc_rgb[1], acc_rgb[2]);

                        ui.painter().rect_filled(spine_rect, 2.0, fill);
                        // Spine accent bands top & bottom
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                pos2(spine_rect.left() + 2.0, spine_rect.top() + 14.0),
                                vec2(sw - 4.0, 3.0),
                            ),
                            0.0,
                            acc,
                        );
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                pos2(spine_rect.left() + 2.0, spine_rect.bottom() - 26.0),
                                vec2(sw - 4.0, 2.0),
                            ),
                            0.0,
                            Color32::from_white_alpha(55),
                        );

                        let border = if is_sel {
                            Stroke::new(1.5_f32, palette.accent)
                        } else if resp.hovered() {
                            Stroke::new(1.0_f32, Color32::from_white_alpha(120))
                        } else {
                            Stroke::new(1.0_f32, Color32::from_white_alpha(28))
                        };
                        ui.painter().rect_stroke(
                            spine_rect,
                            2.0,
                            border,
                            egui::StrokeKind::Inside,
                        );

                        // Stacked short title + initials along spine
                        let clip = ui.painter().with_clip_rect(spine_rect.shrink(3.0));
                        let words: Vec<&str> = book.title.split_whitespace().take(4).collect();
                        let mut ty = spine_rect.top() + 26.0;
                        for w in words {
                            clip.text(
                                pos2(spine_rect.center().x, ty),
                                Align2::CENTER_TOP,
                                w,
                                FontId::proportional((10.5 * prefs.bookshelf_font_scale).clamp(8.5, 13.0)),
                                Color32::from_rgb(236, 238, 242),
                            );
                            ty += 15.0 * prefs.bookshelf_font_scale;
                        }

                        // Author monogram at bottom of spine
                        let monogram: String = book
                            .authors_display()
                            .split_whitespace()
                            .filter_map(|w| w.chars().next())
                            .take(2)
                            .collect();
                        clip.text(
                            pos2(spine_rect.center().x, spine_rect.bottom() - 18.0),
                            Align2::CENTER_TOP,
                            monogram,
                            FontId::monospace(9.5),
                            acc,
                        );

                        if resp.clicked() {
                            let additive = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                            actions.select_book = Some((book.id, additive));
                        }
                        if resp.double_clicked() {
                            actions.open_reader = Some(book.id);
                        }
                        resp.on_hover_text(format!(
                            "{}\n{} · {} pages",
                            book.title,
                            book.authors_display(),
                            book.pages
                        ));
                        sx += sw + 6.0;
                    }
                });
                ui.add_space(18.0);
            }
        });
}

/// Cover Browser Split View: Horizontal showcase strip on top + book table below.
#[allow(clippy::too_many_arguments)]
fn show_split_browser_view(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    books: &[&Book],
    highlighted_ids: &HashSet<i64>,
    selected_ids: &HashSet<i64>,
    primary_selected: Option<i64>,
    sort_col: SortColumn,
    sort_asc: bool,
    prefs: &AppPreferences,
    cover_cache: &mut CoverTextureCache,
    actions: &mut LibraryViewActions,
) {
    // Top horizontal cover carousel
    egui::Frame::NONE
        .fill(palette.bg_recessed)
        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ScrollArea::horizontal()
                .id_salt("split_cover_carousel")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for book in books {
                            let is_sel = primary_selected == Some(book.id)
                                || selected_ids.contains(&book.id);
                            let cw = if is_sel { 112.0 } else { 94.0 };
                            let ch = cw / 0.75;
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(cw, ch), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            paint_book_cover(
                                ctx,
                                ui.painter(),
                                rect,
                                book,
                                cover_cache,
                                palette,
                                is_sel || resp.hovered(),
                            );
                            if resp.clicked() {
                                actions.select_book = Some((book.id, false));
                            }
                            if resp.double_clicked() {
                                actions.open_reader = Some(book.id);
                            }
                            resp.on_hover_text(format!(
                                "{}\n{}",
                                book.title,
                                book.authors_display()
                            ));
                            ui.add_space(8.0);
                        }
                    });
                });
        });

    ui.add_space(4.0);
    show_table_view(
        ui,
        palette,
        books,
        highlighted_ids,
        selected_ids,
        primary_selected,
        sort_col,
        sort_asc,
        prefs,
        actions,
    );
}

/// Calibre Quickview (Q): shows related books by the selected book's author, series, or publisher.
fn show_quickview_drawer(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    all_books: &[Book],
    primary_selected: Option<i64>,
    actions: &mut LibraryViewActions,
) {
    let selected = primary_selected.and_then(|id| all_books.iter().find(|b| b.id == id));
    egui::Frame::NONE
        .fill(palette.bg_panel)
        .stroke(Stroke::new(1.0_f32, palette.border_strong))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("QUICKVIEW")
                        .font(FontId::monospace(10.0))
                        .color(palette.accent),
                );
                if let Some(b) = selected {
                    ui.label(
                        RichText::new(format!(
                            "Related by author ({}) or series ({})",
                            b.authors_display(),
                            b.series.as_deref().unwrap_or("—")
                        ))
                        .size(11.0)
                        .color(palette.text_secondary),
                    );
                }
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("quickview_list")
                .max_height(130.0)
                .show(ui, |ui| {
                    let Some(sel) = selected else {
                        ui.label(
                            RichText::new("Select a book to inspect related volumes.")
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                        return;
                    };
                    let related: Vec<&Book> = all_books
                        .iter()
                        .filter(|b| {
                            b.authors.iter().any(|a| sel.authors.contains(a))
                                || (sel.series.is_some() && b.series == sel.series)
                                || (!sel.publisher.is_empty() && b.publisher == sel.publisher)
                        })
                        .collect();
                    for rb in related {
                        ui.horizontal(|ui| {
                            let is_cur = rb.id == sel.id;
                            let lbl = format!(
                                "{} — {} {}",
                                rb.title,
                                rb.authors_display(),
                                rb.series_display()
                            );
                            if ui
                                .selectable_label(is_cur, RichText::new(lbl).size(11.5))
                                .clicked()
                            {
                                actions.select_book = Some((rb.id, false));
                            }
                        });
                    }
                });
        });
}

fn book_context_menu(resp: &egui::Response, book: &Book, actions: &mut LibraryViewActions) {
    resp.context_menu(|ui| {
        if ui.button("Read Book (V)").clicked() {
            actions.open_reader = Some(book.id);
        }
        if ui.button("Edit Metadata (E)").clicked() {
            actions.open_edit_metadata = Some(book.id);
        }
        if ui.button("Convert Book (C)").clicked() {
            actions.open_convert = Some(book.id);
        }
        if ui.button("Edit Book / Tweak ePub (T)").clicked() {
            actions.open_editor = Some(book.id);
        }
        if ui.button("Edit Table of Contents (K)").clicked() {
            actions.open_toc_editor = Some(book.id);
        }
        if ui.button("Polish Book (P)").clicked() {
            actions.polish_book = Some(book.id);
        }
        ui.separator();
        if ui.button("Save to Disk (S)").clicked() {
            actions.save_to_disk = Some(book.id);
        }
        if ui.button("Send to Device (D)").clicked() {
            actions.send_to_device = Some(book.id);
        }
        if ui.button("Open Book Folder (O)").clicked() {
            actions.open_folder = Some(book.id);
        }
        ui.separator();
        if ui
            .button(if book.marked {
                "Unmark Book (Ctrl+M)"
            } else {
                "Mark Book (Ctrl+M)"
            })
            .clicked()
        {
            actions.toggle_mark = Some(book.id);
        }
        ui.menu_button("Similar Books…", |ui| {
            if let Some(a) = book.authors.first() {
                if ui.button(format!("By Author: {a}")).clicked() {
                    actions.find_similar = Some(("author".to_owned(), a.clone()));
                }
            }
            if let Some(s) = &book.series {
                if ui.button(format!("In Series: {s}")).clicked() {
                    actions.find_similar = Some(("series".to_owned(), s.clone()));
                }
            }
            if !book.publisher.is_empty() && ui.button(format!("Publisher: {}", book.publisher)).clicked() {
                actions.find_similar = Some(("publisher".to_owned(), book.publisher.clone()));
                }
            if let Some(t) = book.tags.first() {
                if ui.button(format!("With Tag: {t}")).clicked() {
                    actions.find_similar = Some(("tag".to_owned(), t.clone()));
                }
            }
        });
        ui.separator();
        if ui
            .button(RichText::new("Remove Book (Del)").color(Color32::from_rgb(235, 92, 92)))
            .clicked()
        {
            actions.delete_book = Some(book.id);
        }
    });
}

pub fn format_badge_color(fmt: &str, palette: &ArtCraftPalette) -> Color32 {
    match fmt.to_ascii_uppercase().as_str() {
        "EPUB" | "KEPUB" => palette.accent,
        "PDF" => palette.coral,
        "AZW3" | "MOBI" | "KFX" => palette.amber,
        "CBZ" | "CBR" => palette.violet,
        "MD" | "HTML" | "TXT" => palette.emerald,
        _ => palette.text_secondary,
    }
}
