use crate::icons::{paint_animated_icon, studio_tool_button, Icon};
use crate::model::{Annotation, Book, CustomColumn};
use crate::theme::{ArtCraftPalette, RADIUS};
use crate::ui::covers::{paint_book_cover, CoverTextureCache};
use crate::ui::library_views::format_badge_color;
use egui::{vec2, Color32, Context, FontId, RichText, ScrollArea, Sense, Stroke, Ui};

#[derive(Default)]
pub struct BookDetailsActions {
    pub open_reader: Option<i64>,
    pub open_reader_format: Option<(i64, String)>,
    pub open_edit_metadata: Option<i64>,
    pub open_convert: Option<i64>,
    pub open_editor: Option<i64>,
    pub save_to_disk: Option<i64>,
    pub set_stars: Option<(i64, u8)>,
    pub toggle_mark: Option<i64>,
    pub toggle_device: Option<i64>,
    pub cycle_cover_style: Option<i64>,
    pub import_cover: Option<i64>,
    pub filter_by_query: Option<String>,
    pub open_annotations: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_book_details(
    ctx: &Context,
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    book: Option<&Book>,
    custom_columns: &[CustomColumn],
    annotations: &[Annotation],
    cover_cache: &mut CoverTextureCache,
) -> BookDetailsActions {
    let mut actions = BookDetailsActions::default();

    let Some(book) = book else {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                RichText::new("INSPECTOR")
                    .font(FontId::monospace(10.0))
                    .color(palette.text_muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Select a book to inspect metadata, formats, and annotations.")
                    .size(11.5)
                    .color(palette.text_muted),
            );
        });
        return actions;
    };

    ScrollArea::vertical()
        .id_salt("book_details_inspector")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);

            // Header bar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("BOOK INSPECTOR")
                        .font(FontId::monospace(10.5))
                        .color(palette.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("ID #{:04}", book.id))
                            .font(FontId::monospace(11.0))
                            .color(palette.text_muted),
                    );
                });
            });

            // Cover Preview (3:4 aspect ratio, centered)
            ui.vertical_centered(|ui| {
                let cov_w = (ui.available_width() - 36.0).clamp(140.0, 192.0);
                let cov_h = cov_w / 0.75;
                let (rect, resp) = ui.allocate_exact_size(vec2(cov_w, cov_h), Sense::click());
                paint_book_cover(
                    ctx,
                    ui.painter(),
                    rect,
                    book,
                    cover_cache,
                    palette,
                    resp.hovered(),
                );
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Click to open in Native Reader · Right-click for cover options");
                if resp.clicked() {
                    actions.open_reader = Some(book.id);
                }
                resp.context_menu(|ui| {
                    if ui.button("Cycle Cover Art Style").clicked() {
                        actions.cycle_cover_style = Some(book.id);
                    }
                    if ui.button("Import Cover Image…").clicked() {
                        actions.import_cover = Some(book.id);
                    }
                });
            });

            ui.add_space(4.0);

            // Title & Authors
            ui.label(
                RichText::new(&book.title)
                    .size(16.0)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.horizontal_wrapped(|ui| {
                for (idx, author) in book.authors.iter().enumerate() {
                    if idx > 0 {
                        ui.label(RichText::new("&").size(12.5).color(palette.text_muted));
                    }
                    if ui
                        .link(RichText::new(author).size(13.0).color(palette.accent))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        actions.filter_by_query = Some(format!("author:\"{author}\""));
                    }
                }
            });

            // Interactive 5-star rating with live hover preview + Mark / Device toggles
            ui.horizontal(|ui| {
                let stars = book.stars();
                let mut star_resps = Vec::with_capacity(5);
                for s in 1..=5u8 {
                    let (r, resp) = ui.allocate_exact_size(vec2(18.5, 18.5), Sense::click());
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!("Set rating to {s}/5 stars"));
                    star_resps.push((s, r, resp));
                }
                let hovered_star = star_resps
                    .iter()
                    .find(|(_, _, resp)| resp.hovered())
                    .map(|(s, _, _)| *s);
                let display_stars = hovered_star.unwrap_or(stars);
                for (s, r, resp) in star_resps {
                    let filled = s <= display_stars;
                    if resp.hovered() {
                        ui.painter().rect_filled(r.expand(1.0), 3.0, palette.bg_hover);
                    }
                    paint_animated_icon(
                        ui,
                        resp.id.with(("star_ic", s)),
                        r,
                        if filled { Icon::StarFilled } else { Icon::Star },
                        if filled {
                            palette.amber
                        } else {
                            palette.text_muted
                        },
                        resp.hovered(),
                    );
                    if resp.clicked() {
                        let next = if s == stars { 0 } else { s };
                        actions.set_stars = Some((book.id, next));
                    }
                }
                ui.add_space(6.0);
                if ui
                    .selectable_label(
                        book.marked,
                        RichText::new(if book.marked { "● Marked" } else { "○ Mark" })
                            .font(FontId::monospace(11.0))
                            .color(if book.marked {
                                palette.amber
                            } else {
                                palette.text_muted
                            }),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    actions.toggle_mark = Some(book.id);
                }
                if ui
                    .selectable_label(
                        book.on_device,
                        RichText::new(if book.on_device { "● Device" } else { "○ Device" })
                            .font(FontId::monospace(11.0))
                            .color(if book.on_device {
                                palette.emerald
                            } else {
                                palette.text_muted
                            }),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    actions.toggle_device = Some(book.id);
                }
            });

            // Primary studio quick actions
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if studio_tool_button(
                    ui,
                    Icon::ReadBook,
                    "Read",
                    true,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    actions.open_reader = Some(book.id);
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
                .clicked()
                {
                    actions.open_edit_metadata = Some(book.id);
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
                .clicked()
                {
                    actions.open_convert = Some(book.id);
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
                .clicked()
                {
                    actions.open_editor = Some(book.id);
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
                .clicked()
                {
                    actions.save_to_disk = Some(book.id);
                }
            });

            ui.separator();

            // Formats section
            ui.label(
                RichText::new("FORMATS (CLICK TO OPEN)")
                    .font(FontId::monospace(10.5))
                    .color(palette.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                for fmt in &book.formats {
                    let fc = format_badge_color(&fmt.format, palette);
                    let btn = egui::Button::new(
                        RichText::new(format!(
                            "{} · {}",
                            fmt.format,
                            Book::format_size_human(fmt.size_bytes)
                        ))
                        .font(FontId::monospace(11.0))
                        .color(fc),
                    )
                    .fill(Color32::from_rgba_unmultiplied(fc.r(), fc.g(), fc.b(), 26))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(fc.r(), fc.g(), fc.b(), 100),
                    ))
                    .corner_radius(RADIUS);
                    if ui
                        .add(btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!("Click to open {} in Native In-App Viewer", fmt.format))
                        .clicked()
                    {
                        actions.open_reader_format = Some((book.id, fmt.format.clone()));
                    }
                }
                if ui
                    .small_button(RichText::new("+ Convert").font(FontId::monospace(11.0)))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    actions.open_convert = Some(book.id);
                }
            });

            ui.add_space(4.0);

            // Structured Metadata Table (ArtCraft key-value grid)
            egui::Frame::NONE
                .fill(palette.bg_recessed)
                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                .corner_radius(RADIUS)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    egui::Grid::new("book_meta_kv")
                        .num_columns(2)
                        .spacing(vec2(10.0, 4.0))
                        .show(ui, |ui| {
                            if let Some(ser) = &book.series {
                                kv_row_link(
                                    ui,
                                    palette,
                                    "Series",
                                    &book.series_display(),
                                    &format!("series:\"{ser}\""),
                                    &mut actions,
                                );
                            }
                            if !book.publisher.is_empty() {
                                kv_row_link(
                                    ui,
                                    palette,
                                    "Publisher",
                                    &book.publisher,
                                    &format!("publisher:\"{}\"", book.publisher),
                                    &mut actions,
                                );
                            }
                            kv_row(ui, palette, "Published", &book.pubdate);
                            kv_row(ui, palette, "Added", &book.timestamp);
                            kv_row(ui, palette, "Pages", &format!("{} pp", book.pages));
                            kv_row(
                                ui,
                                palette,
                                "Languages",
                                &book.languages.join(", ").to_uppercase(),
                            );
                            for (k, v) in &book.identifiers {
                                kv_row(ui, palette, &k.to_uppercase(), v);
                            }
                            for col in custom_columns {
                                if let Some(v) = book.custom_values.get(&col.label) {
                                    kv_row(ui, palette, &col.name, v);
                                }
                            }
                            if book.read_progress > 0.01 {
                                kv_row(
                                    ui,
                                    palette,
                                    "Progress",
                                    &format!("{:.0}%", book.read_progress * 100.0),
                                );
                            }
                        });
                });

            // Tags section
            if !book.tags.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("TAGS")
                        .font(FontId::monospace(10.5))
                        .color(palette.text_muted),
                );
                ui.horizontal_wrapped(|ui| {
                    for tag in &book.tags {
                        let btn = egui::Button::new(
                            RichText::new(tag)
                                .size(12.0)
                                .color(palette.text_secondary),
                        )
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                        .corner_radius(RADIUS);
                        if ui
                            .add(btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!("Filter library by tag '{tag}'"))
                            .clicked()
                        {
                            actions.filter_by_query = Some(format!("tag:\"{tag}\""));
                        }
                    }
                });
            }

            // Synopsis / Comments
            if !book.comments.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("SYNOPSIS")
                        .font(FontId::monospace(10.5))
                        .color(palette.text_muted),
                );
                ui.label(
                    RichText::new(&book.comments)
                        .size(12.8)
                        .color(palette.text_secondary),
                );
            }

            // Book Annotations summary
            let book_anns: Vec<&Annotation> = annotations
                .iter()
                .filter(|a| a.book_id == book.id)
                .collect();
            if !book_anns.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("ANNOTATIONS ({})", book_anns.len()))
                            .font(FontId::monospace(9.5))
                            .color(palette.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Browse All").clicked() {
                            actions.open_annotations = true;
                        }
                    });
                });
                for ann in book_anns.iter().take(4) {
                    egui::Frame::NONE
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                        .corner_radius(RADIUS)
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} · {}", ann.annot_type.label(), ann.chapter))
                                    .font(FontId::monospace(9.5))
                                    .color(palette.amber),
                            );
                            ui.label(
                                RichText::new(&ann.highlighted_text)
                                    .size(11.0)
                                    .italics()
                                    .color(palette.text_secondary),
                            );
                            if !ann.notes.is_empty() {
                                ui.label(
                                    RichText::new(&ann.notes)
                                        .size(11.0)
                                        .color(palette.text_primary),
                                );
                            }
                        });
                }
            }
        });

    actions
}

fn kv_row(ui: &mut Ui, palette: &ArtCraftPalette, k: &str, v: &str) {
    ui.label(
        RichText::new(k)
            .font(FontId::monospace(11.0))
            .color(palette.text_muted),
    );
    ui.label(
        RichText::new(v)
            .font(FontId::monospace(11.5))
            .color(palette.text_primary),
    );
    ui.end_row();
}

fn kv_row_link(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    k: &str,
    v: &str,
    query: &str,
    actions: &mut BookDetailsActions,
) {
    ui.label(
        RichText::new(k)
            .font(FontId::monospace(11.0))
            .color(palette.text_muted),
    );
    if ui
        .link(RichText::new(v).font(FontId::monospace(11.5)).color(palette.accent))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        actions.filter_by_query = Some(query.to_owned());
    }
    ui.end_row();
}
