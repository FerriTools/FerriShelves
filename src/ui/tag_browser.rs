use crate::icons::{paint_animated_icon, Icon};
use crate::model::{Book, CustomColumn, SavedSearch, TriFilter, VirtualLibrary};
use crate::theme::{ArtCraftPalette, RADIUS};
use egui::{pos2, vec2, Color32, FontId, RichText, ScrollArea, Sense, Stroke, Ui};
use std::collections::BTreeMap;

/// Cached category & virtual-library counts rebuilt ONLY when `library_revision` changes,
/// preventing expensive per-frame scans across 4,000+ books.
#[derive(Default)]
pub struct TagBrowserCache {
    revision: u64,
    vl_count_len: usize,
    pub vl_counts: Vec<usize>,
    pub authors: BTreeMap<String, usize>,
    pub tags: BTreeMap<String, usize>,
    pub series: BTreeMap<String, usize>,
    pub formats: BTreeMap<String, usize>,
    pub publishers: BTreeMap<String, usize>,
    pub ratings: BTreeMap<String, usize>,
    pub languages: BTreeMap<String, usize>,
    pub identifiers: BTreeMap<String, usize>,
    pub marked_count: usize,
    pub custom_maps: Vec<(String, String, BTreeMap<String, usize>)>,
}

impl TagBrowserCache {
    pub fn ensure_fresh(
        &mut self,
        revision: u64,
        books: &[Book],
        custom_columns: &[CustomColumn],
        virtual_libraries: &[VirtualLibrary],
    ) {
        if self.revision == revision && self.vl_count_len == virtual_libraries.len() && revision > 0
        {
            return;
        }
        self.revision = revision;
        self.vl_count_len = virtual_libraries.len();
        self.authors.clear();
        self.tags.clear();
        self.series.clear();
        self.formats.clear();
        self.publishers.clear();
        self.ratings.clear();
        self.languages.clear();
        self.identifiers.clear();
        self.marked_count = 0;

        for b in books {
            for a in &b.authors {
                *self.authors.entry(a.clone()).or_default() += 1;
            }
            for t in &b.tags {
                *self.tags.entry(t.clone()).or_default() += 1;
            }
            if let Some(s) = &b.series {
                if !s.is_empty() {
                    *self.series.entry(s.clone()).or_default() += 1;
                }
            }
            for f in &b.formats {
                *self.formats.entry(f.format.clone()).or_default() += 1;
            }
            if !b.publisher.is_empty() {
                *self.publishers.entry(b.publisher.clone()).or_default() += 1;
            }
            if b.stars() > 0 {
                *self
                    .ratings
                    .entry(format!("{} Stars", b.stars()))
                    .or_default() += 1;
            }
            for l in &b.languages {
                *self.languages.entry(l.clone()).or_default() += 1;
            }
            for id_k in b.identifiers.keys() {
                *self.identifiers.entry(id_k.clone()).or_default() += 1;
            }
            if b.marked {
                self.marked_count += 1;
            }
        }

        self.vl_counts = virtual_libraries
            .iter()
            .map(|vl| {
                books
                    .iter()
                    .filter(|b| crate::search::matches_query(b, &vl.query, virtual_libraries))
                    .count()
            })
            .collect();

        self.custom_maps = custom_columns
            .iter()
            .map(|col| {
                let mut c_map: BTreeMap<String, usize> = BTreeMap::new();
                for b in books {
                    if let Some(v) = b.custom_values.get(&col.label) {
                        if !v.is_empty() {
                            *c_map.entry(v.clone()).or_default() += 1;
                        }
                    }
                }
                (col.name.clone(), format!("#{}", col.label), c_map)
            })
            .collect();
    }
}

pub struct TagBrowserActions {
    pub select_vl: Option<Option<String>>,
    pub apply_saved_search: Option<String>,
    pub toggle_filter: Option<(String, String)>,
    pub clear_filters: bool,
    pub toggle_match_all: bool,
    pub open_vl_manager: bool,
    pub open_choose_library: bool,
    pub open_rescan_library: bool,
    pub open_category_notes: Option<(String, String)>,
}

impl Default for TagBrowserActions {
    fn default() -> Self {
        Self {
            select_vl: None,
            apply_saved_search: None,
            toggle_filter: None,
            clear_filters: false,
            toggle_match_all: false,
            open_vl_manager: false,
            open_category_notes: None,
            open_choose_library: false,
            open_rescan_library: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_tag_browser(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    library_name: &str,
    books: &[Book],
    custom_columns: &[CustomColumn],
    virtual_libraries: &[VirtualLibrary],
    active_vl: Option<&str>,
    saved_searches: &[SavedSearch],
    tag_filters: &BTreeMap<(String, String), TriFilter>,
    filter_text: &mut String,
    match_all: bool,
    show_counts: bool,
    library_revision: u64,
    cache: &mut TagBrowserCache,
) -> TagBrowserActions {
    cache.ensure_fresh(library_revision, books, custom_columns, virtual_libraries);
    let mut actions = TagBrowserActions::default();

    ui.spacing_mut().item_spacing = vec2(4.0, 3.0);

    // Library Switcher Card
    egui::Frame::NONE
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_hairline))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (ir, ir_resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                paint_animated_icon(
                    ui,
                    ir_resp.id.with("lib_hdr_ic"),
                    ir,
                    Icon::Library,
                    palette.accent,
                    ir_resp.hovered(),
                );
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(library_name)
                            .size(13.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("{} books indexed", books.len()))
                            .font(FontId::monospace(11.0))
                            .color(palette.text_muted),
                    );
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .small_button(RichText::new("Switch Library").size(11.0))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Choose or create a Calibre SQLite library")
                    .clicked()
                {
                    actions.open_choose_library = true;
                }
                if ui
                    .small_button(
                        RichText::new("Rescan Folder")
                            .size(11.0)
                            .color(palette.accent),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Rescan library folder for unindexed books (Ctrl+Shift+R)")
                    .clicked()
                {
                    actions.open_rescan_library = true;
                }
            });
        });

    ui.add_space(6.0);

    // Filter input inside Tag Browser
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2(ui.available_width() - 26.0, 22.0),
            egui::TextEdit::singleline(filter_text)
                .hint_text("Filter categories…")
                .font(FontId::proportional(11.5)),
        );
        if !filter_text.is_empty() && ui.small_button("×").clicked() {
            filter_text.clear();
        }
    });

    // Active filter chips bar
    if !tag_filters.is_empty() {
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            let mode_lbl = if match_all { "Match: ALL" } else { "Match: ANY" };
            if ui
                .small_button(RichText::new(mode_lbl).font(FontId::monospace(10.0)))
                .clicked()
            {
                actions.toggle_match_all = true;
            }
            if ui
                .small_button(
                    RichText::new(format!("Clear ({})", tag_filters.len()))
                        .size(10.0)
                        .color(palette.coral),
                )
                .clicked()
            {
                actions.clear_filters = true;
            }
        });
    }

    ui.add_space(4.0);

    ScrollArea::vertical()
        .id_salt("tag_browser_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // 1. Virtual Libraries
            section_header(ui, palette, "VIRTUAL LIBRARIES", Some("+"), || {
                actions.open_vl_manager = true;
            });
            let all_active = active_vl.is_none();
            if vl_row(ui, palette, "All Books", books.len(), all_active) {
                actions.select_vl = Some(None);
            }
            for (vi, vl) in virtual_libraries.iter().enumerate() {
                let is_sel = active_vl == Some(vl.name.as_str());
                let count = cache.vl_counts.get(vi).copied().unwrap_or(0);
                if vl_row(ui, palette, &vl.name, count, is_sel) {
                    actions.select_vl = Some(Some(vl.name.clone()));
                }
            }

            ui.add_space(8.0);

            // 2. Saved Searches
            section_header(ui, palette, "SAVED SEARCHES", None, || {});
            for ss in saved_searches {
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, 3.0, palette.bg_hover);
                }
                let ic_r = egui::Rect::from_center_size(
                    pos2(rect.left() + 10.0, rect.center().y),
                    vec2(12.5, 12.5),
                );
                paint_animated_icon(
                    ui,
                    resp.id.with("saved_search_ic"),
                    ic_r,
                    Icon::Bookmark,
                    palette.amber,
                    resp.hovered(),
                );
                ui.painter().text(
                    pos2(rect.left() + 23.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &ss.name,
                    FontId::proportional(12.5),
                    palette.text_secondary,
                );
                if resp.on_hover_text(&ss.query).clicked() {
                    actions.apply_saved_search = Some(ss.query.clone());
                }
            }

            ui.add_space(8.0);
            section_header(ui, palette, "TAG BROWSER", None, || {});

            let needle = filter_text.trim().to_ascii_lowercase();

            category_group(
                ui,
                palette,
                "Authors",
                "authors",
                Icon::Author,
                &cache.authors,
                &needle,
                tag_filters,
                show_counts,
                true,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Tags",
                "tags",
                Icon::Tag,
                &cache.tags,
                &needle,
                tag_filters,
                show_counts,
                true,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Series",
                "series",
                Icon::Series,
                &cache.series,
                &needle,
                tag_filters,
                show_counts,
                true,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Formats",
                "formats",
                Icon::Catalog,
                &cache.formats,
                &needle,
                tag_filters,
                show_counts,
                true,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Publishers",
                "publishers",
                Icon::Publisher,
                &cache.publishers,
                &needle,
                tag_filters,
                show_counts,
                false,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Ratings",
                "ratings",
                Icon::Star,
                &cache.ratings,
                &needle,
                tag_filters,
                show_counts,
                false,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Languages",
                "languages",
                Icon::Language,
                &cache.languages,
                &needle,
                tag_filters,
                show_counts,
                false,
                &mut actions,
            );
            category_group(
                ui,
                palette,
                "Identifiers",
                "identifiers",
                Icon::Filter,
                &cache.identifiers,
                &needle,
                tag_filters,
                show_counts,
                false,
                &mut actions,
            );

            // Marked quick row
            if cache.marked_count > 0 {
                let mut m_map = BTreeMap::new();
                m_map.insert("Marked".to_owned(), cache.marked_count);
                category_group(
                    ui,
                    palette,
                    "Marked Books",
                    "marked",
                    Icon::Bookmark,
                    &m_map,
                    &needle,
                    tag_filters,
                    show_counts,
                    false,
                    &mut actions,
                );
            }

            // Custom columns in Tag Browser
            for (name, cat_key, c_map) in &cache.custom_maps {
                category_group(
                    ui,
                    palette,
                    name,
                    cat_key,
                    Icon::Sparkles,
                    c_map,
                    &needle,
                    tag_filters,
                    show_counts,
                    false,
                    &mut actions,
                );
            }
        });

    actions
}

fn section_header(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    title: &str,
    action_btn: Option<&str>,
    mut on_click: impl FnMut(),
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .font(FontId::monospace(10.5))
                .color(palette.text_muted),
        );
        if let Some(lbl) = action_btn {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(RichText::new(lbl).size(11.0))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    on_click();
                }
            });
        }
    });
    ui.add_space(2.0);
}

fn vl_row(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    label: &str,
    count: usize,
    selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            palette.accent_soft
        } else if resp.hovered() {
            palette.bg_hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 3.0, bg);
        if selected {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, vec2(2.5, rect.height())),
                1.0,
                palette.accent,
            );
        }
        ui.painter().text(
            pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            if selected {
                palette.text_primary
            } else {
                palette.text_secondary
            },
        );
        ui.painter().text(
            pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{count}"),
            FontId::monospace(11.0),
            if selected {
                palette.accent
            } else {
                palette.text_muted
            },
        );
    }
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn category_group(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    title: &str,
    cat_key: &str,
    icon: Icon,
    items: &BTreeMap<String, usize>,
    needle: &str,
    tag_filters: &BTreeMap<(String, String), TriFilter>,
    show_counts: bool,
    default_open: bool,
    actions: &mut TagBrowserActions,
) {
    let filtered: Vec<(&String, &usize)> = items
        .iter()
        .filter(|(k, _)| needle.is_empty() || k.to_ascii_lowercase().contains(needle))
        .collect();

    if filtered.is_empty() && !needle.is_empty() {
        return;
    }

    let header_text = format!("{title} ({})", filtered.len());
    egui::CollapsingHeader::new(
        RichText::new(header_text)
            .size(12.5)
            .color(palette.text_primary),
    )
    .id_salt(("tb_cat", cat_key))
    .default_open(default_open || !needle.is_empty())
    .show(ui, |ui| {
        for (name, count) in filtered {
            let key = (cat_key.to_owned(), name.clone());
            let state = tag_filters.get(&key).copied();
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if ui.is_rect_visible(rect) {
                let bg = match state {
                    Some(TriFilter::Include) => palette.accent_soft,
                    Some(TriFilter::Exclude) => Color32::from_rgba_unmultiplied(
                        palette.coral.r(),
                        palette.coral.g(),
                        palette.coral.b(),
                        32,
                    ),
                    None if resp.hovered() => palette.bg_hover,
                    None => Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(rect, 3.0, bg);

                let ic_r = egui::Rect::from_center_size(
                    pos2(rect.left() + 9.0, rect.center().y),
                    vec2(11.5, 11.5),
                );
                let (ic_col, prefix) = match state {
                    Some(TriFilter::Include) => (palette.accent, "+ "),
                    Some(TriFilter::Exclude) => (palette.coral, "− "),
                    None => (palette.text_muted, ""),
                };
                paint_animated_icon(
                    ui,
                    resp.id.with("cat_ic"),
                    ic_r,
                    icon,
                    ic_col,
                    resp.hovered(),
                );

                let label = format!("{prefix}{name}");
                ui.painter().text(
                    pos2(rect.left() + 22.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.5),
                    match state {
                        Some(TriFilter::Include) => palette.accent,
                        Some(TriFilter::Exclude) => palette.coral,
                        None => palette.text_secondary,
                    },
                );
                if show_counts {
                    ui.painter().text(
                        pos2(rect.right() - 6.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{count}"),
                        FontId::monospace(11.0),
                        palette.text_muted,
                    );
                }
            }
            if resp.clicked() {
                actions.toggle_filter = Some(key.clone());
            }
            resp.context_menu(|ui| {
                if ui.button("Filter Include / Exclude").clicked() {
                    actions.toggle_filter = Some(key.clone());
                }
                if ui.button("Edit Category Note…").clicked() {
                    actions.open_category_notes = Some(key.clone());
                }
            });
        }
    });
}
