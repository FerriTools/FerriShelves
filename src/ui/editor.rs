use crate::db::strip_html_quick;
use crate::ebook::check_editor_files;
use crate::icons::{studio_tool_button, Icon};
use crate::model::{Book, Chapter};
use crate::theme::{ArtCraftPalette, RADIUS};
use egui::{vec2, FontId, RichText, ScrollArea, Stroke, Ui};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Code,
    Toc,
}

pub struct BookEditorState {
    pub book_id: i64,
    pub tab: EditorTab,
    pub files: BTreeMap<String, String>,
    pub active_file: String,
    pub diagnostics: Vec<String>,
    pub new_chapter_title: String,
    pub dirty: bool,
}

impl BookEditorState {
    pub fn new(book_id: i64, files: BTreeMap<String, String>, initial_tab: EditorTab) -> Self {
        let active_file = files
            .keys()
            .find(|k| k.ends_with(".xhtml"))
            .or_else(|| files.keys().next())
            .cloned()
            .unwrap_or_default();
        Self {
            book_id,
            tab: initial_tab,
            files,
            active_file,
            diagnostics: Vec::new(),
            new_chapter_title: String::new(),
            dirty: false,
        }
    }
}

pub enum EditorCommand {
    None,
    Close,
    SaveBackToBook,
}

pub fn show_editor_workspace(
    ui: &mut Ui,
    palette: &ArtCraftPalette,
    state: &mut BookEditorState,
    book: &mut Book,
) -> EditorCommand {
    let mut cmd = EditorCommand::None;

    // Top Studio Editor Bar
    egui::Frame::NONE
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_strong))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if studio_tool_button(
                    ui,
                    Icon::Close,
                    "Back to Library (Esc)",
                    false,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    cmd = EditorCommand::Close;
                }
                ui.separator();
                if studio_tool_button(
                    ui,
                    Icon::EditCode,
                    "Code Editor (Tweak ePub)",
                    state.tab == EditorTab::Code,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    state.tab = EditorTab::Code;
                }
                if studio_tool_button(
                    ui,
                    Icon::Toc,
                    "Visual ToC Editor",
                    state.tab == EditorTab::Toc,
                    palette.accent,
                    palette.border_strong,
                    palette.bg_hover,
                    palette.text_primary,
                    palette.text_secondary,
                )
                .clicked()
                {
                    state.tab = EditorTab::Toc;
                }

                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "{}{}",
                        book.title,
                        if state.dirty { " • modified" } else { "" }
                    ))
                    .size(12.0)
                    .strong(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if studio_tool_button(
                        ui,
                        Icon::SaveDisk,
                        "Save Book",
                        true,
                        palette.emerald,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .clicked()
                    {
                        cmd = EditorCommand::SaveBackToBook;
                    }
                    if studio_tool_button(
                        ui,
                        Icon::Check,
                        "Check Book",
                        false,
                        palette.accent,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .clicked()
                    {
                        state.diagnostics = check_editor_files(&state.files);
                    }
                    if studio_tool_button(
                        ui,
                        Icon::Sparkles,
                        "Beautify",
                        false,
                        palette.violet,
                        palette.border_strong,
                        palette.bg_hover,
                        palette.text_primary,
                        palette.text_secondary,
                    )
                    .clicked()
                    {
                        if let Some(txt) = state.files.get_mut(&state.active_file) {
                            *txt = txt.replace("><", ">\n<");
                            state.dirty = true;
                        }
                    }
                });
            });
        });

    let avail_h = ui.available_height();

    match state.tab {
        EditorTab::Code => {
            ui.horizontal_top(|ui| {
                // Left: File Tree
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(220.0);
                            ui.set_min_height((avail_h - 22.0).max(160.0));
                            ui.label(
                                RichText::new("PACKAGE FILES")
                                    .font(FontId::monospace(10.0))
                                    .color(palette.text_muted),
                            );
                            ui.add_space(4.0);
                            ScrollArea::vertical()
                                .id_salt("editor_files_tree")
                                .max_height(avail_h * 0.65)
                                .show(ui, |ui| {
                                    let keys: Vec<String> = state.files.keys().cloned().collect();
                                    for k in keys {
                                        let is_cur = k == state.active_file;
                                        if ui
                                            .selectable_label(
                                                is_cur,
                                                RichText::new(&k)
                                                    .font(FontId::monospace(10.5))
                                                    .color(if is_cur {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    }),
                                            )
                                            .clicked()
                                        {
                                            state.active_file = k;
                                        }
                                    }
                                });

                            ui.add_space(8.0);
                            ui.separator();
                            ui.label(
                                RichText::new("CHECK BOOK LOG")
                                    .font(FontId::monospace(10.0))
                                    .color(palette.text_muted),
                            );
                            ScrollArea::vertical()
                                .id_salt("editor_diag_log")
                                .show(ui, |ui| {
                                    if state.diagnostics.is_empty() {
                                        ui.label(
                                            RichText::new("Click 'Check Book' to validate XML/XHTML.")
                                                .size(10.5)
                                                .color(palette.text_muted),
                                        );
                                    }
                                    for d in &state.diagnostics {
                                        ui.label(
                                            RichText::new(d)
                                                .font(FontId::monospace(10.0))
                                                .color(if d.contains("issue") {
                                                    palette.coral
                                                } else {
                                                    palette.emerald
                                                }),
                                        );
                                    }
                                });
                        });
                    });

                // Center: Monospace Code Editor
                let rem_w = ui.available_width();
                let code_w = (rem_w * 0.58).max(280.0);
                let prev_w = (rem_w - code_w - 14.0).max(200.0);

                egui::Frame::NONE
                    .fill(palette.bg_recessed)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(code_w);
                            ui.set_min_height((avail_h - 22.0).max(160.0));
                            let lines = state
                                .files
                                .get(&state.active_file)
                                .map(|s| s.lines().count())
                                .unwrap_or(0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&state.active_file)
                                        .font(FontId::monospace(10.5))
                                        .color(palette.accent),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{lines} lines"))
                                                .font(FontId::monospace(10.0))
                                                .color(palette.text_muted),
                                        );
                                    },
                                );
                            });
                            ui.separator();
                            ScrollArea::vertical()
                                .id_salt(("code_edit_scroll", &state.active_file))
                                .show(ui, |ui| {
                                    if let Some(buf) = state.files.get_mut(&state.active_file) {
                                        let resp = ui.add_sized(
                                            vec2(code_w - 20.0, (avail_h - 70.0).max(240.0)),
                                            egui::TextEdit::multiline(buf)
                                                .font(FontId::monospace(11.5))
                                                .code_editor(),
                                        );
                                        if resp.changed() {
                                            state.dirty = true;
                                        }
                                    }
                                });
                        });
                    });

                // Right: Live Rendered Preview
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(prev_w);
                            ui.set_min_height((avail_h - 22.0).max(160.0));
                            ui.label(
                                RichText::new("LIVE PREVIEW")
                                    .font(FontId::monospace(10.0))
                                    .color(palette.text_muted),
                            );
                            ui.separator();
                            ScrollArea::vertical()
                                .id_salt("editor_preview_scroll")
                                .show(ui, |ui| {
                                    if let Some(src) = state.files.get(&state.active_file) {
                                        let rendered = strip_html_quick(src);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(rendered)
                                                    .size(13.0)
                                                    .color(palette.text_primary),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                        });
                    });
            });
        }

        EditorTab::Toc => {
            egui::Frame::NONE
                .fill(palette.bg_canvas)
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("VISUAL TABLE OF CONTENTS EDITOR (K)")
                            .font(FontId::monospace(11.0))
                            .color(palette.accent),
                    );
                    ui.label(
                        RichText::new(
                            "Rename, reorder, add, or remove chapters in this book's navigation spine.",
                        )
                        .size(12.0)
                        .color(palette.text_secondary),
                    );
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.add_sized(
                            vec2(260.0, 24.0),
                            egui::TextEdit::singleline(&mut state.new_chapter_title)
                                .hint_text("New chapter heading…"),
                        );
                        if ui.button("+ Add Chapter").clicked()
                            && !state.new_chapter_title.trim().is_empty()
                        {
                            let idx = book.chapters.len() + 1;
                            book.chapters.push(Chapter {
                                title: state.new_chapter_title.trim().to_owned(),
                                href: format!("Text/chapter_{idx:02}.xhtml"),
                                content: format!(
                                    "{}\n\nNew section authored in FerriShelves ToC Editor.",
                                    state.new_chapter_title.trim()
                                ),
                            });
                            state.new_chapter_title.clear();
                            state.dirty = true;
                        }
                    });

                    ui.add_space(10.0);
                    let mut move_up = None;
                    let mut move_down = None;
                    let mut remove_idx = None;
                    let total = book.chapters.len();

                    ScrollArea::vertical().id_salt("toc_editor_list").show(ui, |ui| {
                        for (i, ch) in book.chapters.iter_mut().enumerate() {
                            egui::Frame::NONE
                                .fill(palette.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, palette.border_hairline))
                                .corner_radius(RADIUS)
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{:02}", i + 1))
                                                .font(FontId::monospace(11.0))
                                                .color(palette.text_muted),
                                        );
                                        if ui
                                            .add_sized(
                                                vec2(320.0, 22.0),
                                                egui::TextEdit::singleline(&mut ch.title),
                                            )
                                            .changed()
                                        {
                                            state.dirty = true;
                                        }
                                        ui.label(
                                            RichText::new(&ch.href)
                                                .font(FontId::monospace(10.0))
                                                .color(palette.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Delete").clicked() {
                                                    remove_idx = Some(i);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        i + 1 < total,
                                                        egui::Button::new("↓").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    move_down = Some(i);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        i > 0,
                                                        egui::Button::new("↑").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    move_up = Some(i);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });

                    if let Some(i) = move_up {
                        book.chapters.swap(i - 1, i);
                        state.dirty = true;
                    }
                    if let Some(i) = move_down {
                        book.chapters.swap(i, i + 1);
                        state.dirty = true;
                    }
                    if let Some(i) = remove_idx {
                        book.chapters.remove(i);
                        state.dirty = true;
                    }
                });
        }
    }

    cmd
}
