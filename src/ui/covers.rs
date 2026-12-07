use crate::ebook::hue_to_studio_pair;
use crate::model::{Book, CoverTemplate};
use crate::theme::ArtCraftPalette;
use egui::{
    pos2, vec2, Align2, Color32, ColorImage, Context, FontId, Painter, Rect, Shape, Stroke,
    TextureHandle, TextureOptions,
};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

struct CoverRequest {
    path: PathBuf,
    ctx: Context,
}

struct CoverDecoded {
    path: PathBuf,
    rgba: Option<(usize, usize, Vec<u8>)>,
}

/// 100% Non-blocking async Cover Texture Cache with a 4-worker thread pool AND
/// a fast local SSD thumbnail disk cache (`~/.cache/ferrishelves/thumbs/`).
/// Guarantees zero UI freezes even when the library lives on a remote OneDrive / cloud FUSE mount.
pub struct CoverTextureCache {
    textures: HashMap<PathBuf, Option<TextureHandle>>,
    in_flight: HashSet<PathBuf>,
    req_tx: Sender<CoverRequest>,
    res_rx: Receiver<CoverDecoded>,
    enqueued_this_frame: usize,
}

impl Default for CoverTextureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverTextureCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<CoverRequest>();
        let (res_tx, res_rx) = mpsc::channel::<CoverDecoded>();
        let shared_rx = Arc::new(Mutex::new(req_rx));
        let thumb_dir = local_thumb_cache_dir();

        // Spawn 4 parallel background workers so remote cloud covers fetch concurrently
        // without ever touching the UI thread.
        for _ in 0..4 {
            let rx = Arc::clone(&shared_rx);
            let tx = res_tx.clone();
            let cache_dir = thumb_dir.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let Ok(guard) = rx.lock() else {
                        break;
                    };
                    guard.recv()
                };
                let Ok(req) = job else {
                    break;
                };
                let decoded = load_or_cache_thumbnail(&req.path, cache_dir.as_deref());
                let _ = tx.send(CoverDecoded {
                    path: req.path,
                    rgba: decoded,
                });
                req.ctx.request_repaint();
            });
        }

        Self {
            textures: HashMap::new(),
            in_flight: HashSet::new(),
            req_tx,
            res_rx,
            enqueued_this_frame: 0,
        }
    }

    /// Upload ready decoded thumbnails to GPU textures (bounded per frame for silky 60fps).
    pub fn begin_frame(&mut self, ctx: &Context) {
        self.enqueued_this_frame = 0;
        let mut uploaded = 0usize;
        while uploaded < 8 {
            match self.res_rx.try_recv() {
                Ok(msg) => {
                    self.in_flight.remove(&msg.path);
                    let handle = msg.rgba.map(|(w, h, bytes)| {
                        let color_image = ColorImage::from_rgba_unmultiplied([w, h], &bytes);
                        ctx.load_texture(
                            format!("cover:{}", msg.path.display()),
                            color_image,
                            TextureOptions::LINEAR,
                        )
                    });
                    self.textures.insert(msg.path, handle);
                    uploaded += 1;
                }
                Err(_) => break,
            }
        }
        // Keep texture RAM bounded for huge 5,000+ book libraries
        if self.textures.len() > 600 {
            self.textures.clear();
        }
    }

    /// Never blocks the UI thread: returns cached GPU texture immediately, or enqueues a
    /// background fetch and returns `None` (so the crisp procedural cover renders instantaneously).
    pub fn get_or_load(&mut self, ctx: &Context, path: &PathBuf) -> Option<&TextureHandle> {
        if let Some(opt) = self.textures.get(path) {
            return opt.as_ref();
        }
        if !self.in_flight.contains(path) && self.enqueued_this_frame < 12 {
            self.in_flight.insert(path.clone());
            self.enqueued_this_frame += 1;
            let _ = self.req_tx.send(CoverRequest {
                path: path.clone(),
                ctx: ctx.clone(),
            });
        }
        None
    }
}

fn local_thumb_cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("ferrishelves").join("thumbs");
    if std::fs::create_dir_all(&dir).is_ok() {
        Some(dir)
    } else {
        None
    }
}

fn thumb_cache_key(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    format!("{:016x}.jpg", hasher.finish())
}

fn load_or_cache_thumbnail(path: &Path, cache_dir: Option<&Path>) -> Option<(usize, usize, Vec<u8>)> {
    // 1. Fast path: local SSD thumbnail cache (avoids touching slow OneDrive / remote FUSE mount!)
    let cached_path = cache_dir.map(|d| d.join(thumb_cache_key(path)));
    if let Some(ref cp) = cached_path {
        if let Ok(bytes) = std::fs::read(cp) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                return Some((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()));
            }
        }
    }

    // 2. Slow path (background thread only): fetch from original path, downscale to 260x348, save to local SSD cache
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let thumb = if img.width() > 260 || img.height() > 348 {
        img.thumbnail(260, 348)
    } else {
        img
    };

    if let Some(ref cp) = cached_path {
        let _ = thumb.to_rgb8().save(cp);
    }

    let rgba = thumb.to_rgba8();
    Some((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

/// Paint a crisp 3:4 ArtCraft book cover inside `rect`.
/// Uses the book's real cover image texture if cached/loaded, or renders a bespoke
/// editorial studio cover instantaneously while background workers fetch remote covers.
pub fn paint_book_cover(
    ctx: &Context,
    painter: &Painter,
    rect: Rect,
    book: &Book,
    cache: &mut CoverTextureCache,
    palette: &ArtCraftPalette,
    selected: bool,
) {
    // Try non-blocking cached cover texture first
    if let Some(path) = &book.cover_path {
        if let Some(tex) = cache.get_or_load(ctx, path) {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            let border = if selected {
                Stroke::new(1.5_f32, palette.accent)
            } else {
                Stroke::new(1.0_f32, palette.border_strong)
            };
            painter.rect_stroke(rect, 3.0, border, egui::StrokeKind::Inside);
            return;
        }
    }

    // Bespoke procedural ArtCraft editorial cover
    let (base_rgb, accent_rgb) = hue_to_studio_pair(book.cover_hue);
    let base = Color32::from_rgb(base_rgb[0], base_rgb[1], base_rgb[2]);
    let base_deep = Color32::from_rgb(
        (base_rgb[0] as f32 * 0.68) as u8,
        (base_rgb[1] as f32 * 0.68) as u8,
        (base_rgb[2] as f32 * 0.68) as u8,
    );
    let accent = Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
    let hairline = Color32::from_rgba_unmultiplied(255, 255, 255, 28);
    let text_light = Color32::from_rgb(240, 242, 246);
    let text_dim = Color32::from_rgba_unmultiplied(235, 238, 245, 165);

    painter.rect_filled(rect, 3.0, base);

    let lower = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
    painter.rect_filled(lower, 0.0, base_deep);

    let spine_w = (rect.width() * 0.055).clamp(4.0, 10.0);
    let spine_rect = Rect::from_min_max(rect.min, pos2(rect.left() + spine_w, rect.bottom()));
    painter.rect_filled(spine_rect, 0.0, Color32::from_black_alpha(55));
    painter.line_segment(
        [
            pos2(rect.left() + spine_w, rect.top()),
            pos2(rect.left() + spine_w, rect.bottom()),
        ],
        Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
    );

    let w = rect.width();
    let h = rect.height();

    match book.cover_template {
        CoverTemplate::SwissGrid => {
            for i in 1..4 {
                let x = rect.left() + w * (i as f32 / 4.0);
                painter.line_segment(
                    [pos2(x, rect.top()), pos2(x, rect.bottom())],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(12)),
                );
            }
            for j in 1..5 {
                let y = rect.top() + h * (j as f32 / 5.0);
                painter.line_segment(
                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(12)),
                );
            }
            let bar = Rect::from_min_max(
                pos2(rect.left() + spine_w + 8.0, rect.top() + h * 0.62),
                pos2(rect.right() - 8.0, rect.top() + h * 0.67),
            );
            painter.rect_filled(bar, 1.0, accent);
        }
        CoverTemplate::ArchitecturalBand => {
            let band = Rect::from_min_max(
                pos2(rect.left() + spine_w + 6.0, rect.top() + 8.0),
                pos2(rect.left() + spine_w + 11.0, rect.bottom() - 8.0),
            );
            painter.rect_filled(band, 1.0, accent);
            let hline_y = rect.top() + h * 0.72;
            painter.line_segment(
                [
                    pos2(rect.left() + spine_w + 16.0, hline_y),
                    pos2(rect.right() - 10.0, hline_y),
                ],
                Stroke::new(1.0_f32, hairline),
            );
        }
        CoverTemplate::ClassicFrame => {
            let inset = (w * 0.08).clamp(6.0, 14.0);
            let frame = Rect::from_min_max(
                pos2(rect.left() + spine_w + inset * 0.6, rect.top() + inset),
                pos2(rect.right() - inset, rect.bottom() - inset),
            );
            painter.rect_stroke(frame, 1.0, Stroke::new(1.0_f32, accent), egui::StrokeKind::Inside);
        }
        CoverTemplate::BrutalistMono => {
            let header = Rect::from_min_max(
                pos2(rect.left() + spine_w, rect.top()),
                pos2(rect.right(), rect.top() + h * 0.22),
            );
            painter.rect_filled(header, 0.0, Color32::from_rgb(15, 16, 20));
            painter.line_segment(
                [
                    pos2(rect.left() + spine_w, header.bottom()),
                    pos2(rect.right(), header.bottom()),
                ],
                Stroke::new(2.0_f32, accent),
            );
        }
        CoverTemplate::DiagonalSplit => {
            let tri = vec![
                pos2(rect.right(), rect.top() + h * 0.45),
                pos2(rect.right(), rect.bottom()),
                pos2(rect.left() + w * 0.25, rect.bottom()),
            ];
            painter.add(Shape::convex_polygon(
                tri,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64),
                Stroke::NONE,
            ));
        }
    }

    let pad_l = spine_w + (w * 0.10).clamp(8.0, 16.0);
    let pad_r = (w * 0.08).clamp(6.0, 14.0);
    let text_w = (w - pad_l - pad_r).max(20.0);

    let top_label = book
        .series
        .as_deref()
        .unwrap_or_else(|| book.formats.first().map(|f| f.format.as_str()).unwrap_or("BOOK"));
    let top_font = FontId::monospace((w * 0.068).clamp(7.5, 10.5));
    let clip_painter = painter.with_clip_rect(rect.shrink(2.0));
    clip_painter.text(
        pos2(rect.left() + pad_l, rect.top() + h * 0.10),
        Align2::LEFT_TOP,
        truncate_chars(&top_label.to_uppercase(), 20),
        top_font,
        accent,
    );

    let title_font_sz = (w * 0.115).clamp(10.0, 18.0);
    let title_galley = clip_painter.layout(
        book.title.clone(),
        FontId::proportional(title_font_sz),
        text_light,
        text_w,
    );
    clip_painter.galley(
        pos2(rect.left() + pad_l, rect.top() + h * 0.27),
        title_galley,
        text_light,
    );

    let author_font_sz = (w * 0.078).clamp(8.5, 12.0);
    let author_galley = clip_painter.layout(
        book.authors_display(),
        FontId::proportional(author_font_sz),
        text_dim,
        text_w,
    );
    clip_painter.galley(
        pos2(rect.left() + pad_l, rect.bottom() - h * 0.20),
        author_galley,
        text_dim,
    );

    let year: String = book.pubdate.chars().take(4).collect();
    let footer = if book.publisher.is_empty() {
        year
    } else {
        format!("{} · {}", truncate_chars(&book.publisher, 14), year)
    };
    clip_painter.text(
        pos2(rect.left() + pad_l, rect.bottom() - (h * 0.07).clamp(8.0, 14.0)),
        Align2::LEFT_BOTTOM,
        footer,
        FontId::monospace((w * 0.06).clamp(7.0, 9.5)),
        Color32::from_white_alpha(110),
    );

    let border = if selected {
        Stroke::new(1.5_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, Color32::from_white_alpha(30))
    };
    painter.rect_stroke(rect, 3.0, border, egui::StrokeKind::Inside);

    if book.read_progress > 0.01 {
        let bar_h = 2.5;
        let prog_rect = Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.bottom() - bar_h - 1.0),
            vec2((rect.width() - 2.0) * book.read_progress.clamp(0.0, 1.0), bar_h),
        );
        painter.rect_filled(prog_rect, 1.0, palette.accent);
    }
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
