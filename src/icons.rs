use animateicons::egui::{compiled_icon as ai_compiled_icon, paint_compiled_icon};
use animateicons::{CompiledIcon, Icon as AnimIcon};
use egui::{pos2, vec2, Color32, Id, Painter, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::sync::Arc;

/// Animated vector icons powered by `animateicons::egui` (Lucide collection)
/// with hover-triggered playback and 0% idle CPU usage.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    AddBook,
    EditMetadata,
    Convert,
    ReadBook,
    SendDevice,
    SaveDisk,
    EditCode,
    Toc,
    Polish,
    Trash,
    Search,
    Table,
    Grid,
    Bookshelf,
    SplitBrowser,
    Quickview,
    Tag,
    Author,
    Series,
    Publisher,
    Language,
    Star,
    StarFilled,
    Bookmark,
    Library,
    Folder,
    Server,
    News,
    Store,
    Catalog,
    Settings,
    Sun,
    Moon,
    Sparkles,
    Random,
    Filter,
    Note,
    Refresh,
    Check,
    Close,
    Plus,
    Fts,
    Minimize,
    Maximize,
    Restore,
}

impl Icon {
    #[allow(dead_code)]
    pub const ALL: &[Icon] = &[
        Icon::AddBook,
        Icon::EditMetadata,
        Icon::Convert,
        Icon::ReadBook,
        Icon::SendDevice,
        Icon::SaveDisk,
        Icon::EditCode,
        Icon::Toc,
        Icon::Polish,
        Icon::Trash,
        Icon::Search,
        Icon::Table,
        Icon::Grid,
        Icon::Bookshelf,
        Icon::SplitBrowser,
        Icon::Quickview,
        Icon::Tag,
        Icon::Author,
        Icon::Series,
        Icon::Publisher,
        Icon::Language,
        Icon::Star,
        Icon::StarFilled,
        Icon::Bookmark,
        Icon::Library,
        Icon::Folder,
        Icon::Server,
        Icon::News,
        Icon::Store,
        Icon::Catalog,
        Icon::Settings,
        Icon::Sun,
        Icon::Moon,
        Icon::Sparkles,
        Icon::Random,
        Icon::Filter,
        Icon::Note,
        Icon::Refresh,
        Icon::Check,
        Icon::Close,
        Icon::Plus,
        Icon::Fts,
        Icon::Minimize,
        Icon::Maximize,
        Icon::Restore,
    ];

    pub const fn to_animateicon(self) -> AnimIcon {
        match self {
            Icon::AddBook => AnimIcon::LuFilePlus,
            Icon::EditMetadata => AnimIcon::LuSquarePen,
            Icon::Convert => AnimIcon::LuArrowLeftRight,
            Icon::ReadBook => AnimIcon::LuBookOpen,
            Icon::SendDevice => AnimIcon::LuTablet,
            Icon::SaveDisk => AnimIcon::LuSave,
            Icon::EditCode => AnimIcon::LuCodeXml,
            Icon::Toc => AnimIcon::LuList,
            Icon::Polish => AnimIcon::LuWandSparkles,
            Icon::Trash => AnimIcon::LuTrash2,
            Icon::Search => AnimIcon::LuSearch,
            Icon::Table => AnimIcon::LuTable,
            Icon::Grid => AnimIcon::LuLayoutGrid,
            Icon::Bookshelf => AnimIcon::LuArchive,
            Icon::SplitBrowser => AnimIcon::LuColumns2,
            Icon::Quickview => AnimIcon::LuEye,
            Icon::Tag => AnimIcon::LuTag,
            Icon::Author => AnimIcon::LuUser,
            Icon::Series => AnimIcon::LuLayers,
            Icon::Publisher => AnimIcon::LuBuilding2,
            Icon::Language => AnimIcon::LuGlobe,
            Icon::Star | Icon::StarFilled => AnimIcon::LuStar,
            Icon::Bookmark => AnimIcon::LuBookmark,
            Icon::Library => AnimIcon::LuBookOpenText,
            Icon::Folder => AnimIcon::LuFolderOpen,
            Icon::Server => AnimIcon::LuServer,
            Icon::News => AnimIcon::LuRss,
            Icon::Store => AnimIcon::LuShoppingBag,
            Icon::Catalog => AnimIcon::LuFileText,
            Icon::Settings => AnimIcon::LuSettings,
            Icon::Sun => AnimIcon::LuSun,
            Icon::Moon => AnimIcon::LuMoon,
            Icon::Sparkles => AnimIcon::LuSparkles,
            Icon::Random => AnimIcon::LuShuffle,
            Icon::Filter => AnimIcon::LuFilter,
            Icon::Note => AnimIcon::LuNotebookPen,
            Icon::Refresh => AnimIcon::LuRefreshCw,
            Icon::Check => AnimIcon::LuCheck,
            Icon::Close => AnimIcon::LuX,
            Icon::Plus => AnimIcon::LuPlus,
            Icon::Fts => AnimIcon::LuTextSearch,
            Icon::Minimize => AnimIcon::LuMinus,
            Icon::Maximize => AnimIcon::LuMaximize,
            Icon::Restore => AnimIcon::LuMinimize,
        }
    }

    pub const fn is_filled(self) -> bool {
        matches!(self, Icon::StarFilled)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct IconAnimState {
    playing: bool,
    start_time: f64,
    was_hovered: bool,
}

/// Lazily compile and cache an `animateicons::CompiledIcon` using `animateicons::egui`.
pub fn compiled_icon(icon: AnimIcon) -> Option<Arc<CompiledIcon>> {
    ai_compiled_icon(icon)
}

fn paint_star_fill(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let outer = rect.width().min(rect.height()) * 0.42;
    let inner = outer * 0.44;
    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: c,
        uv: egui::epaint::WHITE_UV,
        color,
    });
    for i in 0..10u32 {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { outer } else { inner };
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(c.x + angle.cos() * rad, c.y + angle.sin() * rad),
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    for i in 0..10u32 {
        mesh.indices.push(0);
        mesh.indices.push(1 + i);
        mesh.indices.push(1 + (i + 1) % 10);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Render an `animateicons::egui` vector icon that plays once on hover transition
/// and stays completely idle (0% CPU / zero repaint requests) at rest.
pub fn paint_animated_icon(
    ui: &Ui,
    id: Id,
    rect: Rect,
    icon: Icon,
    color: Color32,
    hovered: bool,
) {
    let Some(compiled) = compiled_icon(icon.to_animateicon()) else {
        return;
    };

    let duration_scale = 1.0_f32;
    let total_dur = f64::from(compiled.total_duration * duration_scale).max(0.2);
    let now = ui.ctx().input(|i| i.time);

    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<IconAnimState>(id).unwrap_or_default());

    if hovered && !state.was_hovered {
        state.playing = true;
        state.start_time = now;
    }
    state.was_hovered = hovered;

    let (active, elapsed) = if state.playing {
        let t = now - state.start_time;
        if t < total_dur {
            ui.ctx().request_repaint();
            (true, t as f32)
        } else {
            state.playing = false;
            (false, 0.0)
        }
    } else {
        (false, 0.0)
    };

    ui.ctx().data_mut(|d| d.insert_temp(id, state));

    if icon.is_filled() {
        paint_star_fill(ui.painter(), rect, color);
    }

    paint_compiled_icon(
        ui.painter(),
        rect,
        &compiled,
        active,
        elapsed,
        duration_scale,
        color,
        1.0,
    );
}

/// Render an `animateicons::egui` vector icon at its resting frame (non-interactive surfaces).
#[allow(dead_code)]
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let Some(compiled) = compiled_icon(icon.to_animateicon()) else {
        return;
    };
    if icon.is_filled() {
        paint_star_fill(painter, rect, color);
    }
    paint_compiled_icon(painter, rect, &compiled, false, 0.0, 1.0, color, 1.0);
}

/// Draw a compact ArtCraft studio toolbar button with a hover-animated `animateicons` icon.
pub fn studio_tool_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    accent: Color32,
    border: Color32,
    bg_hover: Color32,
    text_color: Color32,
    muted_color: Color32,
) -> Response {
    let font = egui::FontId::proportional(12.2);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_color);
    let icon_sz = 15.5;
    let pad_x = 6.5;
    let gap = if label.is_empty() { 0.0 } else { 5.0 };
    let desired = vec2(pad_x * 2.0 + icon_sz + gap + galley.size().x, 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let resting_bg =
            Color32::from_rgba_unmultiplied(bg_hover.r(), bg_hover.g(), bg_hover.b(), 115);
        let resting_stroke = Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(border.r(), border.g(), border.b(), 110),
        );
        let bg = if active {
            accent
        } else if resp.hovered() {
            bg_hover
        } else {
            resting_bg
        };
        let stroke = if active {
            Stroke::new(1.0_f32, accent)
        } else if resp.hovered() {
            Stroke::new(1.0_f32, border)
        } else {
            resting_stroke
        };
        ui.painter()
            .rect(rect, 5.0, bg, stroke, egui::StrokeKind::Inside);

        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
            Vec2::splat(icon_sz),
        );
        let ic_col = if active {
            Color32::WHITE
        } else if resp.hovered() {
            text_color
        } else {
            muted_color
        };
        paint_animated_icon(
            ui,
            resp.id.with("anim_ic"),
            icon_rect,
            icon,
            ic_col,
            resp.hovered(),
        );

        if !label.is_empty() {
            let text_pos = pos2(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y * 0.5,
            );
            ui.painter().galley(
                text_pos,
                galley,
                if active { Color32::WHITE } else { text_color },
            );
        }
    }

    resp
}
