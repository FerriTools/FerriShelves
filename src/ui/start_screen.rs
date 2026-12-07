use crate::icons::{paint_icon, Icon};
use crate::model::ViewMode;
use crate::recent::RecentLibrary;
use crate::theme::{ArtCraftPalette, RADIUS};
use egui::{pos2, vec2, Align2, Color32, Context, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use std::path::PathBuf;

#[derive(Default)]
pub struct StartScreenActions {
    pub back_to_library: bool,
    pub open_library_dialog: bool,
    pub create_library_dialog: bool,
    pub create_library_at_dir: Option<PathBuf>,
    pub repair_library_at_dir: Option<PathBuf>,
    pub open_recent_library: Option<PathBuf>,
    pub remove_recent_index: Option<usize>,
    pub open_sample_view: Option<ViewMode>,
    pub add_books: bool,
    pub rescan_folder: bool,
    pub open_maintenance: bool,
    pub open_server: bool,
    pub open_preferences: bool,
    pub toggle_theme: bool,
    pub open_shortcuts: bool,
    pub open_catalog: bool,
    pub dismiss_error: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_start_screen(
    ctx: &Context,
    palette: &ArtCraftPalette,
    active_library_name: &str,
    has_active_library: bool,
    recent_libraries: &[RecentLibrary],
    loading_status: Option<&str>,
    load_error: Option<&(PathBuf, String)>,
    total_book_count: usize,
) -> StartScreenActions {
    let mut actions = StartScreenActions::default();

    // SolidCraft / SliceCraft signature deep studio-blue left navigation rail (#154672)
    let rail_bg = if palette.is_dark {
        Color32::from_rgb(21, 70, 114) // #154672
    } else {
        Color32::from_rgb(26, 82, 134)
    };
    let rail_active = Color32::from_rgba_unmultiplied(255, 255, 255, 32);
    let rail_hover = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
    let rail_divider = Color32::from_rgba_unmultiplied(255, 255, 255, 34);
    let rail_text = Color32::from_rgb(240, 246, 255);
    let rail_muted = Color32::from_rgba_unmultiplied(216, 232, 250, 180);
    let rail_dim = Color32::from_rgba_unmultiplied(200, 220, 245, 110);

    egui::SidePanel::left("start_screen_rail")
        .resizable(false)
        .exact_width(214.0)
        .frame(
            egui::Frame::NONE
                .fill(rail_bg)
                .inner_margin(egui::Margin::symmetric(12, 14)),
        )
        .show(ctx, |ui| {
            // Top "< Back to <Library>" + [Esc] badge (matching SliceCraft picture-5.png)
            if has_active_library {
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 4.0, rail_hover);
                }
                let back_label = format!("<  Back to {}", truncate_chars(active_library_name, 13));
                ui.painter().text(
                    pos2(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    back_label,
                    FontId::proportional(13.0),
                    rail_text,
                );
                let esc_rect = Rect::from_center_size(
                    pos2(rect.right() - 20.0, rect.center().y),
                    vec2(28.0, 18.0),
                );
                ui.painter().rect_stroke(
                    esc_rect,
                    3.0,
                    Stroke::new(1.0_f32, rail_divider),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    esc_rect.center(),
                    Align2::CENTER_CENTER,
                    "Esc",
                    FontId::monospace(10.0),
                    rail_muted,
                );
                if resp.clicked() {
                    actions.back_to_library = true;
                }
                ui.add_space(12.0);
            }

            // Primary navigation group
            rail_item(
                ui,
                "Start",
                None,
                true,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            );
            if rail_item(
                ui,
                "New library",
                Some("Ctrl+N"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.create_library_dialog = true;
            }
            if rail_item(
                ui,
                "Open library…",
                Some("Ctrl+O"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_library_dialog = true;
            }
            if rail_item(
                ui,
                "Rescan folder",
                Some("Ctrl+Shift+R"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.rescan_folder = true;
            }

            ui.add_space(10.0);
            rail_separator(ui, rail_divider);
            ui.add_space(10.0);

            // Library operations group
            let book_badge = format!("{total_book_count}");
            let recent_badge = format!("{}", recent_libraries.len());
            if rail_item(
                ui,
                "Add books",
                Some("A"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.add_books = true;
            }
            if rail_item(
                ui,
                "Export catalog",
                Some(&book_badge),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_catalog = true;
            }
            if rail_item(
                ui,
                "Library maintenance",
                None,
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_maintenance = true;
            }
            if rail_item(
                ui,
                "Content server",
                Some(&recent_badge),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_server = true;
            }

            ui.add_space(10.0);
            rail_separator(ui, rail_divider);
            ui.add_space(10.0);

            // Preferences & shortcuts group (matching SliceCraft picture-5.png)
            if rail_item(
                ui,
                "Toggle theme",
                Some("T"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.toggle_theme = true;
            }
            if rail_item(
                ui,
                "Preferences",
                Some("Ctrl+P"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_preferences = true;
            }
            if rail_item(
                ui,
                "Keyboard shortcuts",
                Some("?"),
                false,
                true,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            ) {
                actions.open_shortcuts = true;
            }
            rail_item(
                ui,
                "About FerriShelves",
                Some("1.0.0"),
                false,
                false,
                rail_active,
                rail_hover,
                rail_text,
                rail_muted,
                rail_dim,
            );
        });

    // Main Start Content Canvas (#101319)
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(palette.bg_canvas)
                .inner_margin(egui::Margin::symmetric(34, 24)),
        )
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("start_screen_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let content_w = ui.available_width().min(1180.0);
                    ui.set_width(content_w);

                    // Title & Subtitle
                    ui.label(
                        RichText::new("Start")
                            .size(26.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Open a Calibre library, jump back to a recent location, or explore the studio sample.",
                        )
                        .size(13.5)
                        .color(palette.text_secondary),
                    );

                    // Inline loading or error feedback banner right on the Start screen
                    if let Some(status) = loading_status {
                        ui.add_space(14.0);
                        egui::Frame::NONE
                            .fill(palette.accent_soft)
                            .stroke(Stroke::new(1.0_f32, palette.accent))
                            .corner_radius(RADIUS)
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width((content_w - 28.0).max(320.0));
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(status)
                                            .size(13.0)
                                            .strong()
                                            .color(palette.text_primary),
                                    );
                                });
                            });
                    } else if let Some((failed_dir, err_msg)) = load_error {
                        ui.add_space(14.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(
                                palette.coral.r(),
                                palette.coral.g(),
                                palette.coral.b(),
                                24,
                            ))
                            .stroke(Stroke::new(1.0_f32, palette.coral))
                            .corner_radius(RADIUS)
                            .inner_margin(egui::Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width((content_w - 28.0).max(320.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("Could not open library: {err_msg}"))
                                            .size(12.5)
                                            .color(palette.text_primary),
                                    );
                                    ui.add_space(8.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Repair SQLite Library")
                                                    .size(12.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.accent)
                                            .corner_radius(4.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Create a safety backup of metadata.db and rebuild a clean SQLite database from your book folders & metadata.opf files")
                                        .clicked()
                                    {
                                        actions.repair_library_at_dir = Some(failed_dir.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Create Empty metadata.db")
                                                    .size(12.0),
                                            )
                                            .corner_radius(4.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        actions.create_library_at_dir = Some(failed_dir.clone());
                                    }
                                    if ui
                                        .small_button("Dismiss")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        actions.dismiss_error = true;
                                    }
                                });
                            });
                    }

                    ui.add_space(18.0);

                    // Section 1: "Libraries" 4 horizontal action cards (matching SliceCraft's "New" row)
                    ui.label(
                        RichText::new("Libraries")
                            .size(13.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);

                    let gap = 12.0;
                    let card_w = ((content_w - gap * 3.0) / 4.0).max(180.0);
                    let card_h = 72.0;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        if start_action_card(
                            ui,
                            palette,
                            vec2(card_w, card_h),
                            Icon::Folder,
                            "Open Library…",
                            "Open metadata.db (Ctrl+O)",
                            true,
                        ) {
                            actions.open_library_dialog = true;
                        }
                        if start_action_card(
                            ui,
                            palette,
                            vec2(card_w, card_h),
                            Icon::Library,
                            "New Library…",
                            "Create SQLite library (Ctrl+N)",
                            false,
                        ) {
                            actions.create_library_dialog = true;
                        }
                        if start_action_card(
                            ui,
                            palette,
                            vec2(card_w, card_h),
                            Icon::AddBook,
                            "Import Books…",
                            "EPUB, PDF, MOBI, CBZ, DOC & more",
                            false,
                        ) {
                            actions.add_books = true;
                        }
                        if start_action_card(
                            ui,
                            palette,
                            vec2(card_w, card_h),
                            Icon::Sparkles,
                            "Studio Sample",
                            "Explore built-in 16-book catalog",
                            false,
                        ) {
                            actions.open_sample_view = Some(ViewMode::CoverGrid);
                        }
                    });

                    ui.add_space(22.0);

                    // Section 2: "Recent" full-width container (matching SliceCraft picture-5.png)
                    ui.allocate_ui(vec2(content_w, 20.0), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Recent")
                                    .size(13.5)
                                    .strong()
                                    .color(palette.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} saved location(s)",
                                        recent_libraries.len()
                                    ))
                                    .font(FontId::monospace(11.0))
                                    .color(palette.text_muted),
                                );
                            });
                        });
                    });
                    ui.add_space(8.0);

                    egui::Frame::NONE
                        .fill(palette.bg_panel)
                        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                        .corner_radius(RADIUS)
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width((content_w - 20.0).max(320.0));

                            if recent_libraries.is_empty() {
                                // Compact SliceCraft-style horizontal empty banner + inline action buttons
                                ui.horizontal(|ui| {
                                    ui.add_space(4.0);
                                    let (ir, _) =
                                        ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                                    paint_icon(
                                        ui.painter(),
                                        ir.shrink(3.0),
                                        Icon::Folder,
                                        palette.accent,
                                    );
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new("No recent libraries yet")
                                                .size(13.5)
                                                .strong()
                                                .color(palette.text_primary),
                                        );
                                        ui.label(
                                            RichText::new(
                                                "Open an existing Calibre library folder above to start your history — or pick a starter view below.",
                                            )
                                            .size(12.0)
                                            .color(palette.text_secondary),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_sized(
                                                    vec2(126.0, 30.0),
                                                    egui::Button::new(
                                                        RichText::new("New Library…").size(12.5),
                                                    )
                                                    .corner_radius(RADIUS),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                actions.create_library_dialog = true;
                                            }
                                            let open_btn = egui::Button::new(
                                                RichText::new("Open Library…")
                                                    .size(12.5)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.accent)
                                            .corner_radius(RADIUS);
                                            if ui
                                                .add_sized(vec2(138.0, 30.0), open_btn)
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                actions.open_library_dialog = true;
                                            }
                                        },
                                    );
                                });
                            } else {
                                let row_w = ui.available_width();
                                let row_h = 44.0;
                                for (idx, entry) in recent_libraries.iter().enumerate() {
                                    let (rect, resp) =
                                        ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
                                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                                    let rm_rect = Rect::from_center_size(
                                        pos2(rect.right() - 16.0, rect.center().y),
                                        vec2(20.0, 20.0),
                                    );
                                    let rm_resp = ui
                                        .interact(
                                            rm_rect,
                                            ui.id().with(("rm_recent", idx)),
                                            Sense::click(),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);

                                    let hovered = resp.hovered() || rm_resp.hovered();
                                    if hovered {
                                        ui.painter().rect_filled(rect, 4.0, palette.bg_hover);
                                    }

                                    // Library icon badge
                                    let ic_box = Rect::from_center_size(
                                        pos2(rect.left() + 22.0, rect.center().y),
                                        vec2(26.0, 26.0),
                                    );
                                    ui.painter().rect(
                                        ic_box,
                                        4.0,
                                        palette.accent_soft,
                                        Stroke::new(1.0_f32, palette.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        ic_box.shrink(5.5),
                                        Icon::Library,
                                        palette.accent,
                                    );

                                    let name_x = rect.left() + 46.0;
                                    let path_x = rect.left() + (rect.width() * 0.27).clamp(180.0, 270.0);
                                    let badge_x = rect.right() - 38.0;
                                    let date_x = badge_x - 160.0;

                                    // Library Name
                                    let name_clip = Rect::from_min_max(
                                        pos2(name_x, rect.top()),
                                        pos2(path_x - 12.0, rect.bottom()),
                                    );
                                    ui.painter().with_clip_rect(name_clip).text(
                                        pos2(name_x, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &entry.name,
                                        FontId::proportional(13.5),
                                        palette.text_primary,
                                    );

                                    // Full Location Path (~/...)
                                    let path_clip = Rect::from_min_max(
                                        pos2(path_x, rect.top()),
                                        pos2((date_x - 16.0).max(path_x + 60.0), rect.bottom()),
                                    );
                                    ui.painter().with_clip_rect(path_clip).text(
                                        pos2(path_x, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        entry.display_path(),
                                        FontId::monospace(12.0),
                                        palette.text_secondary,
                                    );

                                    // Last opened date
                                    ui.painter().text(
                                        pos2(date_x, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        entry.display_date(),
                                        FontId::proportional(12.0),
                                        palette.text_muted,
                                    );

                                    // Book count badge with accent dot
                                    let count_txt = format!("{} books", entry.book_count);
                                    let count_galley = ui.painter().layout_no_wrap(
                                        count_txt,
                                        FontId::monospace(11.5),
                                        palette.accent,
                                    );
                                    let count_w = count_galley.size().x;
                                    ui.painter().galley(
                                        pos2(
                                            badge_x - count_w,
                                            rect.center().y - count_galley.size().y * 0.5,
                                        ),
                                        count_galley,
                                        palette.accent,
                                    );
                                    ui.painter().circle_filled(
                                        pos2(badge_x - count_w - 10.0, rect.center().y),
                                        3.2,
                                        palette.accent,
                                    );

                                    if hovered {
                                        ui.painter().text(
                                            rm_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "×",
                                            FontId::proportional(14.0),
                                            if rm_resp.hovered() {
                                                palette.coral
                                            } else {
                                                palette.text_muted
                                            },
                                        );
                                    }

                                    if idx + 1 < recent_libraries.len() {
                                        ui.painter().line_segment(
                                            [
                                                pos2(rect.left() + 8.0, rect.bottom()),
                                                pos2(rect.right() - 8.0, rect.bottom()),
                                            ],
                                            Stroke::new(1.0_f32, palette.border_hairline),
                                        );
                                    }

                                    if rm_resp
                                        .on_hover_text("Remove from recent list")
                                        .clicked()
                                    {
                                        actions.remove_recent_index = Some(idx);
                                    } else if resp.clicked() {
                                        actions.open_recent_library = Some(entry.path.clone());
                                    }
                                }
                            }
                        });

                    ui.add_space(24.0);

                    // Section 3: Visual Sample & Workspace Views (matching SliceCraft's bottom visual gallery!)
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Sample Workspaces & Views")
                                .size(13.5)
                                .strong()
                                .color(palette.text_primary),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Click any layout to explore the built-in studio library")
                                .size(12.0)
                                .color(palette.text_muted),
                        );
                    });
                    ui.add_space(10.0);

                    let preview_card_w = ((content_w - gap * 3.0) / 4.0).max(180.0);
                    let preview_card_h = 152.0;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (vm, title, subtitle) in [
                            (
                                ViewMode::CoverGrid,
                                "Cover Grid Studio",
                                "16 books · High-res cover wall",
                            ),
                            (
                                ViewMode::Table,
                                "Catalog List View",
                                "Sortable table · Instant search",
                            ),
                            (
                                ViewMode::Bookshelf,
                                "Logarithmic Bookshelf",
                                "Proportional spines · Calibre layout",
                            ),
                            (
                                ViewMode::SplitBrowser,
                                "Cover Browser Split",
                                "Carousel preview · Metadata table",
                            ),
                        ] {
                            if sample_preview_card(
                                ui,
                                palette,
                                vec2(preview_card_w, preview_card_h),
                                vm,
                                title,
                                subtitle,
                            ) {
                                actions.open_sample_view = Some(vm);
                            }
                        }
                    });
                });
        });

    actions
}

#[allow(clippy::too_many_arguments)]
fn rail_item(
    ui: &mut Ui,
    label: &str,
    shortcut: Option<&str>,
    active: bool,
    enabled: bool,
    bg_active: Color32,
    bg_hover: Color32,
    fg_text: Color32,
    fg_muted: Color32,
    fg_dim: Color32,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    if active {
        ui.painter().rect_filled(rect, 4.0, bg_active);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, bg_hover);
    }
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        if !enabled { fg_dim } else { fg_text },
    );
    if let Some(sc) = shortcut {
        ui.painter().text(
            pos2(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            sc,
            FontId::monospace(10.5),
            if !enabled { fg_dim } else { fg_muted },
        );
    }
    enabled && resp.clicked()
}

fn rail_separator(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.left() + 4.0, rect.center().y),
            pos2(rect.right() - 4.0, rect.center().y),
        ],
        Stroke::new(1.0_f32, color),
    );
}

fn start_action_card(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    size: egui::Vec2,
    icon: Icon,
    title: &str,
    subtitle: &str,
    primary: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if primary {
        if resp.hovered() {
            Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                62,
            )
        } else {
            Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                42,
            )
        }
    } else if resp.hovered() {
        palette.bg_hover
    } else {
        palette.bg_panel
    };
    let stroke = if primary || resp.hovered() {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, palette.border_hairline)
    };
    ui.painter().rect(rect, 5.0, bg, stroke, egui::StrokeKind::Inside);

    let ic_rect = Rect::from_center_size(
        pos2(rect.left() + 26.0, rect.center().y),
        vec2(20.0, 20.0),
    );
    paint_icon(
        ui.painter(),
        ic_rect,
        icon,
        if primary { palette.accent } else { palette.text_secondary },
    );

    let text_x = rect.left() + 46.0;
    let clip = Rect::from_min_max(
        pos2(text_x, rect.top() + 8.0),
        pos2(rect.right() - 10.0, rect.bottom() - 8.0),
    );
    let cp = ui.painter().with_clip_rect(clip);
    cp.text(
        pos2(text_x, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.5),
        if primary { palette.accent } else { palette.text_primary },
    );
    cp.text(
        pos2(text_x, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.0),
        palette.text_secondary,
    );

    resp.clicked()
}

/// Visual miniature preview card matching SliceCraft's sample cards along the bottom of Start.
fn sample_preview_card(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    size: egui::Vec2,
    mode: ViewMode,
    title: &str,
    subtitle: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.hovered() {
        palette.bg_hover
    } else {
        palette.bg_panel
    };
    let stroke = if resp.hovered() {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, palette.border_hairline)
    };
    ui.painter().rect(rect, 5.0, bg, stroke, egui::StrokeKind::Inside);

    // Upper schematic preview stage
    let stage = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top() + 8.0),
        pos2(rect.right() - 8.0, rect.bottom() - 48.0),
    );
    ui.painter().rect_filled(stage, 4.0, palette.bg_recessed);

    // Subtle studio architectural grid lines inside preview stage
    let grid_col = Color32::from_rgba_unmultiplied(
        palette.border_strong.r(),
        palette.border_strong.g(),
        palette.border_strong.b(),
        45,
    );
    let step = 18.0;
    let mut gx = stage.left() + step;
    while gx < stage.right() {
        ui.painter().line_segment(
            [pos2(gx, stage.top()), pos2(gx, stage.bottom())],
            Stroke::new(1.0_f32, grid_col),
        );
        gx += step;
    }
    let mut gy = stage.top() + step;
    while gy < stage.bottom() {
        ui.painter().line_segment(
            [pos2(stage.left(), gy), pos2(stage.right(), gy)],
            Stroke::new(1.0_f32, grid_col),
        );
        gy += step;
    }

    let p = ui.painter().with_clip_rect(stage.shrink(6.0));
    match mode {
        ViewMode::CoverGrid => {
            let cols = [
                Color32::from_rgb(47, 124, 246),
                Color32::from_rgb(44, 194, 123),
                Color32::from_rgb(235, 173, 62),
                Color32::from_rgb(156, 122, 255),
            ];
            let cw = 32.0;
            let ch = 44.0;
            let total_w = cw * 4.0 + 10.0 * 3.0;
            let sx = stage.center().x - total_w * 0.5;
            let sy = stage.center().y - ch * 0.5;
            for (i, c) in cols.iter().enumerate() {
                let r = Rect::from_min_size(pos2(sx + i as f32 * (cw + 10.0), sy), vec2(cw, ch));
                p.rect_filled(r, 3.0, palette.bg_elevated);
                p.rect_stroke(r, 3.0, Stroke::new(1.0_f32, *c), egui::StrokeKind::Inside);
                p.rect_filled(
                    Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 6.0), vec2(cw - 8.0, 4.0)),
                    1.0,
                    *c,
                );
                p.rect_filled(
                    Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 14.0), vec2(cw - 12.0, 2.5)),
                    1.0,
                    palette.text_muted,
                );
            }
        }
        ViewMode::Table => {
            let start_y = stage.top() + 12.0;
            for i in 0..4 {
                let y = start_y + i as f32 * 16.0;
                let row_r = Rect::from_min_max(
                    pos2(stage.left() + 14.0, y),
                    pos2(stage.right() - 14.0, y + 11.0),
                );
                p.rect_filled(
                    row_r,
                    2.0,
                    if i == 0 {
                        palette.accent_soft
                    } else {
                        palette.bg_elevated
                    },
                );
                p.rect_filled(
                    Rect::from_min_size(pos2(row_r.left() + 6.0, y + 3.5), vec2(68.0, 4.0)),
                    1.0,
                    if i == 0 {
                        palette.accent
                    } else {
                        palette.text_secondary
                    },
                );
                p.rect_filled(
                    Rect::from_min_size(pos2(row_r.right() - 34.0, y + 3.0), vec2(26.0, 5.0)),
                    2.0,
                    palette.accent,
                );
            }
        }
        ViewMode::Bookshelf => {
            let shelf_y = stage.bottom() - 14.0;
            p.line_segment(
                [pos2(stage.left() + 14.0, shelf_y), pos2(stage.right() - 14.0, shelf_y)],
                Stroke::new(2.0_f32, palette.border_strong),
            );
            let spines = [
                (14.0, 48.0, Color32::from_rgb(47, 124, 246)),
                (18.0, 56.0, Color32::from_rgb(56, 134, 186)),
                (12.0, 44.0, Color32::from_rgb(235, 173, 62)),
                (20.0, 58.0, Color32::from_rgb(44, 194, 123)),
                (15.0, 50.0, Color32::from_rgb(156, 122, 255)),
                (16.0, 52.0, Color32::from_rgb(235, 92, 92)),
            ];
            let mut x = stage.center().x - 58.0;
            for (w, h, c) in spines {
                let r = Rect::from_min_size(pos2(x, shelf_y - h), vec2(w, h));
                p.rect_filled(r, 2.0, c);
                x += w + 4.0;
            }
        }
        ViewMode::SplitBrowser => {
            let cx = stage.center().x;
            let cy = stage.center().y - 6.0;
            let side_w = 24.0;
            let side_h = 34.0;
            for dx in [-44.0_f32, 44.0_f32] {
                let r = Rect::from_center_size(pos2(cx + dx, cy), vec2(side_w, side_h));
                p.rect_filled(r, 3.0, palette.bg_elevated);
                p.rect_stroke(r, 3.0, Stroke::new(1.0_f32, palette.border_strong), egui::StrokeKind::Inside);
            }
            let main_r = Rect::from_center_size(pos2(cx, cy), vec2(34.0, 46.0));
            p.rect_filled(main_r, 3.0, palette.accent_soft);
            p.rect_stroke(main_r, 3.0, Stroke::new(1.5_f32, palette.accent), egui::StrokeKind::Inside);
            p.line_segment(
                [pos2(stage.left() + 18.0, stage.bottom() - 14.0), pos2(stage.right() - 18.0, stage.bottom() - 14.0)],
                Stroke::new(1.0_f32, palette.border_strong),
            );
        }
    }

    // Card footer title & subtitle
    let clip = Rect::from_min_max(
        pos2(rect.left() + 12.0, rect.bottom() - 44.0),
        pos2(rect.right() - 10.0, rect.bottom() - 6.0),
    );
    let cp = ui.painter().with_clip_rect(clip);
    cp.text(
        pos2(rect.left() + 12.0, rect.bottom() - 32.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        palette.text_primary,
    );
    cp.text(
        pos2(rect.left() + 12.0, rect.bottom() - 16.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.0),
        palette.text_muted,
    );

    resp.clicked()
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
