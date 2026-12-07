use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Shadow, Stroke, Style, TextStyle, Visuals,
};

/// ArtCraft brutalist-studio palette supporting Dark (default) and Light themes.
#[derive(Debug, Clone, Copy)]
pub struct ArtCraftPalette {
    pub is_dark: bool,
    /// Deep canvas / central workspace background
    pub bg_canvas: Color32,
    /// Primary panel surface (left tag browser, right inspector)
    pub bg_panel: Color32,
    /// Elevated chrome (top bar, toolbar, card surfaces, active headers)
    pub bg_elevated: Color32,
    /// Recessed input / table alternating row / code surface
    pub bg_recessed: Color32,
    /// Hover surface fill
    pub bg_hover: Color32,
    /// Active selection row / chip fill
    pub bg_selected: Color32,
    /// Subtle hairline border (1px)
    pub border_hairline: Color32,
    /// Stronger structural divider / active outline
    pub border_strong: Color32,
    /// Primary high-contrast text
    pub text_primary: Color32,
    /// Secondary descriptive text
    pub text_secondary: Color32,
    /// Dim / tabular metadata / shortcut hint text
    pub text_muted: Color32,
    /// Precision primary accent (ArtCraft studio cobalt)
    pub accent: Color32,
    /// Translucent accent fill for pills and badges
    pub accent_soft: Color32,
    /// Warm studio amber (ratings, marks, bookmarks)
    pub amber: Color32,
    /// Studio emerald (device connected, formats, success)
    pub emerald: Color32,
    /// Studio coral (delete, warnings, exclude filter)
    pub coral: Color32,
    /// Studio violet (virtual libraries, AI/tools)
    pub violet: Color32,
}

impl ArtCraftPalette {
    /// Solid Dark slate-navy studio palette matching SolidCraft / SliceCraft.
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: Color32::from_rgb(16, 19, 25),       // #101319 deep studio slate
            bg_panel: Color32::from_rgb(22, 26, 34),        // #161A22 docked sidebar / header
            bg_elevated: Color32::from_rgb(28, 33, 44),     // #1C212C cards & toolbar pills
            bg_recessed: Color32::from_rgb(19, 23, 31),     // #13171F top chrome / recessed inputs
            bg_hover: Color32::from_rgb(37, 44, 58),        // #252C3A hover fill
            bg_selected: Color32::from_rgba_unmultiplied(47, 124, 246, 42),
            border_hairline: Color32::from_rgb(42, 50, 66), // #2A3242 crisp slate divider
            border_strong: Color32::from_rgb(58, 70, 92),   // #3A465C elevated card stroke
            text_primary: Color32::from_rgb(236, 240, 247), // #ECF0F7
            text_secondary: Color32::from_rgb(156, 167, 186),
            text_muted: Color32::from_rgb(104, 116, 138),
            accent: Color32::from_rgb(47, 124, 246),        // #2F7CF6 SolidCraft electric blue
            accent_soft: Color32::from_rgba_unmultiplied(47, 124, 246, 34),
            amber: Color32::from_rgb(235, 173, 62),         // #EBAD3E
            emerald: Color32::from_rgb(44, 194, 123),       // #2CC27B
            coral: Color32::from_rgb(235, 92, 92),          // #EB5C5C
            violet: Color32::from_rgb(156, 122, 255),       // #9C7AFF
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: Color32::from_rgb(244, 246, 250),
            bg_panel: Color32::from_rgb(236, 239, 245),
            bg_elevated: Color32::from_rgb(255, 255, 255),
            bg_recessed: Color32::from_rgb(227, 231, 240),
            bg_hover: Color32::from_rgb(220, 226, 237),
            bg_selected: Color32::from_rgba_unmultiplied(45, 108, 223, 30),
            border_hairline: Color32::from_rgb(206, 213, 226),
            border_strong: Color32::from_rgb(176, 186, 204),
            text_primary: Color32::from_rgb(20, 24, 34),
            text_secondary: Color32::from_rgb(76, 86, 106),
            text_muted: Color32::from_rgb(122, 132, 152),
            accent: Color32::from_rgb(38, 107, 224),
            accent_soft: Color32::from_rgba_unmultiplied(38, 107, 224, 24),
            amber: Color32::from_rgb(196, 130, 18),
            emerald: Color32::from_rgb(24, 148, 96),
            coral: Color32::from_rgb(206, 56, 56),
            violet: Color32::from_rgb(112, 74, 218),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Crisp 5px studio corner radius matching SolidCraft / SliceCraft UI geometry.
pub const RADIUS: CornerRadius = CornerRadius::same(5);

/// Load clean system fonts (Inter / Noto Sans for UI, JetBrains Mono / Fira Code for tabular code)
/// with seamless fallback to egui built-in fonts.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let sans_candidates = [
        "/usr/share/fonts/inter/Inter-Regular.ttf",
        "/usr/share/fonts/TTF/Inter-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ];

    for path in sans_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("artcraft_sans".to_owned(), FontData::from_owned(bytes).into());
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "artcraft_sans".to_owned());
            }
            break;
        }
    }

    let mono_candidates = [
        "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/TTF/FiraCode-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
    ];

    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("artcraft_mono".to_owned(), FontData::from_owned(bytes).into());
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "artcraft_mono".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}

/// Apply ArtCraft studio visuals and compact spacing to the egui Context.
pub fn apply_artcraft_theme(ctx: &Context, dark: bool) -> ArtCraftPalette {
    let p = ArtCraftPalette::for_mode(dark);

    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.dark_mode = dark;
    visuals.override_text_color = Some(p.text_primary);
    visuals.panel_fill = p.bg_panel;
    visuals.window_fill = p.bg_elevated;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.window_corner_radius = RADIUS;
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 110 } else { 32 }),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.menu_corner_radius = RADIUS;
    visuals.extreme_bg_color = p.bg_recessed;
    visuals.faint_bg_color = if dark {
        Color32::from_rgb(17, 18, 22)
    } else {
        Color32::from_rgb(240, 242, 246)
    };
    visuals.code_bg_color = p.bg_recessed;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.amber;
    visuals.error_fg_color = p.coral;

    visuals.selection.bg_fill = p.bg_selected;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    // Tight ArtCraft widget geometry (3px corners, hairline strokes)
    visuals.widgets.noninteractive.bg_fill = p.bg_panel;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = RADIUS;

    visuals.widgets.inactive.bg_fill = p.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = p.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_hairline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = RADIUS;

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.hovered.corner_radius = RADIUS;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.active.corner_radius = RADIUS;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.bg_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.open.corner_radius = RADIUS;

    visuals.striped = false;
    visuals.slider_trailing_fill = true;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let mut style = Style {
        visuals,
        ..(*ctx.style()).clone()
    };

    style.spacing.item_spacing = egui::vec2(6.0, 4.5);
    style.spacing.button_padding = egui::vec2(8.0, 4.5);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.indent = 14.0;
    style.spacing.interact_size = egui::vec2(34.0, 26.0);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 2.0;

    style.text_styles = [
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(17.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into();

    ctx.set_style(style);
    p
}
