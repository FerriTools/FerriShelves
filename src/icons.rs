use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

/// Crisp 1.5px stroke minimalist vector icons (Lucide/ArtCraft studio style)
/// rendered natively via egui::Painter for zero-latency HiDPI sharpness.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let r = s * 0.42;
    let stroke = Stroke::new((s * 0.095).clamp(1.2, 1.8), color);

    let pt = |nx: f32, ny: f32| -> Pos2 { pos2(c.x + nx * r, c.y + ny * r) };

    match icon {
        Icon::AddBook => {
            // Book outline + plus badge
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.8, -0.9), pt(0.55, 0.9)),
                2.0,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.45, -0.9), pt(-0.45, 0.9)], stroke);
            // Plus sign bottom-right
            painter.line_segment([pt(0.45, 0.45), pt(1.0, 0.45)], stroke);
            painter.line_segment([pt(0.725, 0.175), pt(0.725, 0.725)], stroke);
        }
        Icon::EditMetadata => {
            // Slanted pencil / nib
            painter.line_segment([pt(-0.75, 0.75), pt(0.45, -0.45)], stroke);
            painter.line_segment([pt(-0.4, 0.85), pt(0.8, -0.35)], stroke);
            painter.line_segment([pt(0.45, -0.45), pt(0.8, -0.35)], stroke);
            painter.line_segment([pt(-0.75, 0.75), pt(-0.85, 0.9)], stroke);
            painter.line_segment([pt(-0.85, 0.9), pt(-0.4, 0.85)], stroke);
            painter.line_segment([pt(-0.8, -0.55), pt(0.0, -0.55)], stroke);
            painter.line_segment([pt(-0.8, -0.15), pt(-0.2, -0.15)], stroke);
        }
        Icon::Convert => {
            // Dual opposing cycle arrows
            painter.line_segment([pt(-0.8, -0.35), pt(0.75, -0.35)], stroke);
            painter.line_segment([pt(0.4, -0.7), pt(0.75, -0.35)], stroke);
            painter.line_segment([pt(0.4, 0.0), pt(0.75, -0.35)], stroke);
            painter.line_segment([pt(0.8, 0.35), pt(-0.75, 0.35)], stroke);
            painter.line_segment([pt(-0.4, 0.0), pt(-0.75, 0.35)], stroke);
            painter.line_segment([pt(-0.4, 0.7), pt(-0.75, 0.35)], stroke);
        }
        Icon::ReadBook => {
            // Open book spreads
            painter.line_segment([pt(0.0, -0.55), pt(0.0, 0.75)], stroke);
            painter.line_segment([pt(0.0, -0.55), pt(-0.85, -0.75)], stroke);
            painter.line_segment([pt(-0.85, -0.75), pt(-0.85, 0.55)], stroke);
            painter.line_segment([pt(-0.85, 0.55), pt(0.0, 0.75)], stroke);
            painter.line_segment([pt(0.0, -0.55), pt(0.85, -0.75)], stroke);
            painter.line_segment([pt(0.85, -0.75), pt(0.85, 0.55)], stroke);
            painter.line_segment([pt(0.85, 0.55), pt(0.0, 0.75)], stroke);
        }
        Icon::SendDevice => {
            // Tablet/e-reader + arrow in
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.65, -0.9), pt(0.65, 0.9)),
                2.0,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.2, 0.62), pt(0.2, 0.62)], stroke);
            painter.line_segment([pt(0.0, -0.45), pt(0.0, 0.25)], stroke);
            painter.line_segment([pt(-0.28, -0.02), pt(0.0, 0.25)], stroke);
            painter.line_segment([pt(0.28, -0.02), pt(0.0, 0.25)], stroke);
        }
        Icon::SaveDisk => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.8, -0.8), pt(0.8, 0.8)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.45, -0.8), pt(0.35, -0.25)),
                0.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.5, 0.15), pt(0.5, 0.8)),
                0.5,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Icon::EditCode => {
            // < / >
            painter.line_segment([pt(-0.4, -0.5), pt(-0.85, 0.0)], stroke);
            painter.line_segment([pt(-0.85, 0.0), pt(-0.4, 0.5)], stroke);
            painter.line_segment([pt(0.4, -0.5), pt(0.85, 0.0)], stroke);
            painter.line_segment([pt(0.85, 0.0), pt(0.4, 0.5)], stroke);
            painter.line_segment([pt(0.15, -0.65), pt(-0.15, 0.65)], stroke);
        }
        Icon::Toc => {
            for y in [-0.55, 0.0, 0.55] {
                painter.circle_filled(pt(-0.7, y), (s * 0.07).max(1.2), color);
                painter.line_segment([pt(-0.35, y), pt(0.8, y)], stroke);
            }
        }
        Icon::Polish | Icon::Sparkles => {
            // Four-point studio sparkle
            painter.line_segment([pt(0.0, -0.85), pt(0.0, 0.85)], stroke);
            painter.line_segment([pt(-0.85, 0.0), pt(0.85, 0.0)], stroke);
            painter.line_segment([pt(-0.42, -0.42), pt(0.42, 0.42)], stroke);
            painter.line_segment([pt(0.42, -0.42), pt(-0.42, 0.42)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([pt(-0.8, -0.55), pt(0.8, -0.55)], stroke);
            painter.line_segment([pt(-0.3, -0.82), pt(0.3, -0.82)], stroke);
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.58, -0.55), pt(0.58, 0.82)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.2, -0.25), pt(-0.2, 0.52)], stroke);
            painter.line_segment([pt(0.2, -0.25), pt(0.2, 0.52)], stroke);
        }
        Icon::Search | Icon::Fts => {
            painter.circle_stroke(pt(-0.18, -0.18), r * 0.56, stroke);
            painter.line_segment([pt(0.25, 0.25), pt(0.82, 0.82)], stroke);
            if icon == Icon::Fts {
                painter.line_segment([pt(-0.42, -0.18), pt(0.06, -0.18)], stroke);
            }
        }
        Icon::Table => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.82, -0.75), pt(0.82, 0.75)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.82, -0.25), pt(0.82, -0.25)], stroke);
            painter.line_segment([pt(-0.82, 0.25), pt(0.82, 0.25)], stroke);
            painter.line_segment([pt(-0.2, -0.75), pt(-0.2, 0.75)], stroke);
        }
        Icon::Grid => {
            let gap = 0.14;
            for (x0, x1) in [(-0.82, -gap), (gap, 0.82)] {
                for (y0, y1) in [(-0.82, -gap), (gap, 0.82)] {
                    painter.rect_stroke(
                        Rect::from_min_max(pt(x0, y0), pt(x1, y1)),
                        1.0,
                        stroke,
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        Icon::Bookshelf => {
            painter.line_segment([pt(-0.88, 0.75), pt(0.88, 0.75)], stroke);
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.78, -0.65), pt(-0.35, 0.75)),
                0.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.25, -0.82), pt(0.18, 0.75)),
                0.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(0.3, -0.55), pt(0.72, 0.75)], stroke);
            painter.line_segment([pt(0.58, -0.62), pt(0.86, 0.25)], stroke);
        }
        Icon::SplitBrowser => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.82, -0.75), pt(0.82, 0.75)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.82, 0.05), pt(0.82, 0.05)], stroke);
            painter.line_segment([pt(-0.28, -0.75), pt(-0.28, 0.05)], stroke);
            painter.line_segment([pt(0.28, -0.75), pt(0.28, 0.05)], stroke);
        }
        Icon::Quickview => {
            painter.circle_stroke(pt(0.0, 0.0), r * 0.35, stroke);
            painter.line_segment([pt(-0.85, 0.0), pt(-0.35, -0.52)], stroke);
            painter.line_segment([pt(-0.35, -0.52), pt(0.35, -0.52)], stroke);
            painter.line_segment([pt(0.35, -0.52), pt(0.85, 0.0)], stroke);
            painter.line_segment([pt(-0.85, 0.0), pt(-0.35, 0.52)], stroke);
            painter.line_segment([pt(-0.35, 0.52), pt(0.35, 0.52)], stroke);
            painter.line_segment([pt(0.35, 0.52), pt(0.85, 0.0)], stroke);
        }
        Icon::Tag => {
            let pts = vec![
                pt(-0.78, -0.78),
                pt(0.05, -0.78),
                pt(0.82, 0.0),
                pt(0.0, 0.82),
                pt(-0.78, 0.05),
                pt(-0.78, -0.78),
            ];
            painter.add(egui::Shape::line(pts, stroke));
            painter.circle_filled(pt(-0.35, -0.35), (s * 0.07).max(1.2), color);
        }
        Icon::Author => {
            painter.circle_stroke(pt(0.0, -0.38), r * 0.36, stroke);
            painter.line_segment([pt(-0.68, 0.78), pt(-0.5, 0.25)], stroke);
            painter.line_segment([pt(-0.5, 0.25), pt(0.5, 0.25)], stroke);
            painter.line_segment([pt(0.5, 0.25), pt(0.68, 0.78)], stroke);
        }
        Icon::Series | Icon::Library => {
            for dy in [-0.55, 0.0, 0.55] {
                painter.line_segment([pt(-0.8, dy), pt(0.8, dy)], stroke);
            }
            painter.line_segment([pt(-0.8, -0.55), pt(-0.8, 0.55)], stroke);
            painter.line_segment([pt(0.8, -0.55), pt(0.8, 0.55)], stroke);
        }
        Icon::Publisher => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.65, -0.8), pt(0.65, 0.8)),
                1.0,
                stroke,
                egui::StrokeKind::Middle,
            );
            for y in [-0.4, 0.0, 0.4] {
                painter.line_segment([pt(-0.3, y), pt(-0.08, y)], stroke);
                painter.line_segment([pt(0.08, y), pt(0.3, y)], stroke);
            }
        }
        Icon::Language => {
            painter.circle_stroke(c, r * 0.78, stroke);
            painter.line_segment([pt(-0.78, 0.0), pt(0.78, 0.0)], stroke);
            painter.line_segment([pt(0.0, -0.78), pt(0.0, 0.78)], stroke);
        }
        Icon::Star | Icon::StarFilled => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { r * 0.92 } else { r * 0.42 };
                pts.push(pos2(c.x + angle.cos() * rad, c.y + angle.sin() * rad));
            }
            if icon == Icon::StarFilled {
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                pts.push(pts[0]);
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        Icon::Bookmark => {
            let pts = vec![
                pt(-0.55, -0.82),
                pt(0.55, -0.82),
                pt(0.55, 0.82),
                pt(0.0, 0.38),
                pt(-0.55, 0.82),
                pt(-0.55, -0.82),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Folder => {
            let pts = vec![
                pt(-0.82, -0.65),
                pt(-0.18, -0.65),
                pt(0.0, -0.4),
                pt(0.82, -0.4),
                pt(0.82, 0.72),
                pt(-0.82, 0.72),
                pt(-0.82, -0.65),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Server => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.8, -0.75), pt(0.8, -0.1)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.8, 0.1), pt(0.8, 0.75)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(pt(-0.48, -0.42), 1.5, color);
            painter.circle_filled(pt(-0.48, 0.42), 1.5, color);
        }
        Icon::News => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.8, -0.75), pt(0.8, 0.75)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.55, -0.45), pt(0.0, 0.05)),
                0.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(0.2, -0.35), pt(0.55, -0.35)], stroke);
            painter.line_segment([pt(0.2, 0.0), pt(0.55, 0.0)], stroke);
            painter.line_segment([pt(-0.55, 0.38), pt(0.55, 0.38)], stroke);
        }
        Icon::Store => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.75, -0.2), pt(0.75, 0.8)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(-0.42, -0.2), pt(-0.42, -0.65)], stroke);
            painter.line_segment([pt(-0.42, -0.65), pt(0.42, -0.65)], stroke);
            painter.line_segment([pt(0.42, -0.65), pt(0.42, -0.2)], stroke);
        }
        Icon::Catalog | Icon::Note => {
            painter.rect_stroke(
                Rect::from_min_max(pt(-0.68, -0.82), pt(0.68, 0.82)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            for y in [-0.35, 0.05, 0.45] {
                painter.line_segment([pt(-0.38, y), pt(0.38, y)], stroke);
            }
        }
        Icon::Settings => {
            painter.circle_stroke(c, r * 0.45, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = pos2(c.x + a.cos() * r * 0.56, c.y + a.sin() * r * 0.56);
                let p1 = pos2(c.x + a.cos() * r * 0.86, c.y + a.sin() * r * 0.86);
                painter.line_segment([p0, p1], stroke);
            }
        }
        Icon::Sun => {
            painter.circle_stroke(c, r * 0.38, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * r * 0.58, c.y + a.sin() * r * 0.58),
                        pos2(c.x + a.cos() * r * 0.86, c.y + a.sin() * r * 0.86),
                    ],
                    stroke,
                );
            }
        }
        Icon::Moon => {
            painter.circle_stroke(c, r * 0.72, stroke);
            painter.circle_filled(pt(0.32, -0.25), r * 0.48, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
        }
        Icon::Random => {
            painter.line_segment([pt(-0.78, -0.42), pt(0.78, 0.42)], stroke);
            painter.line_segment([pt(-0.78, 0.42), pt(0.78, -0.42)], stroke);
            painter.line_segment([pt(0.45, -0.68), pt(0.78, -0.42)], stroke);
            painter.line_segment([pt(0.45, 0.68), pt(0.78, 0.42)], stroke);
        }
        Icon::Filter => {
            let pts = vec![
                pt(-0.82, -0.68),
                pt(0.82, -0.68),
                pt(0.2, 0.05),
                pt(0.2, 0.78),
                pt(-0.2, 0.58),
                pt(-0.2, 0.05),
                pt(-0.82, -0.68),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Refresh => {
            painter.circle_stroke(c, r * 0.65, stroke);
            painter.line_segment([pt(0.35, -0.78), pt(0.68, -0.45)], stroke);
            painter.line_segment([pt(0.68, -0.45), pt(0.28, -0.28)], stroke);
        }
        Icon::Check => {
            painter.line_segment([pt(-0.68, 0.05), pt(-0.18, 0.55)], stroke);
            painter.line_segment([pt(-0.18, 0.55), pt(0.75, -0.52)], stroke);
        }
        Icon::Close => {
            painter.line_segment([pt(-0.58, -0.58), pt(0.58, 0.58)], stroke);
            painter.line_segment([pt(0.58, -0.58), pt(-0.58, 0.58)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.68, 0.0), pt(0.68, 0.0)], stroke);
            painter.line_segment([pt(0.0, -0.68), pt(0.0, 0.68)], stroke);
        }
    }
}

/// Draw a compact ArtCraft studio toolbar button (icon + crisp label, 3px corner radius, hairline border).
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
    let icon_sz = 15.0;
    let pad_x = if label.is_empty() { 6.5 } else { 6.5 };
    let gap = if label.is_empty() { 0.0 } else { 5.0 };
    let desired = vec2(pad_x * 2.0 + icon_sz + gap + galley.size().x, 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let resting_bg = Color32::from_rgba_unmultiplied(bg_hover.r(), bg_hover.g(), bg_hover.b(), 115);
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
        p.rect(rect, 5.0, bg, stroke, egui::StrokeKind::Inside);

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
        paint_icon(p, icon_rect, icon, ic_col);

        if !label.is_empty() {
            let text_pos = pos2(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y * 0.5,
            );
            p.galley(
                text_pos,
                galley,
                if active { Color32::WHITE } else { text_color },
            );
        }
    }

    resp
}
