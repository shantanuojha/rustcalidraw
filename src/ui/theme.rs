use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Frame, Margin, Shadow, Stroke, Visuals};
use serde::{Deserialize, Serialize};

use crate::model::ColorRgba;

const HAND_DRAWN_FONT: &[u8] = include_bytes!("../../assets/fonts/PatrickHand-Regular.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemePreference {
    pub fn resolve(self, system_theme: Option<egui::Theme>) -> bool {
        match self {
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
            ThemePreference::System => matches!(system_theme, Some(egui::Theme::Dark)),
        }
    }
}

pub struct CanvasBgPreset {
    pub value: Option<ColorRgba>,
    pub light_label: &'static str,
    pub dark_label: &'static str,
}

pub const CANVAS_BG_PRESETS: &[CanvasBgPreset] = &[
    CanvasBgPreset {
        value: None,
        light_label: "Default White",
        dark_label: "Obsidian (Default)",
    },
    CanvasBgPreset {
        value: Some(ColorRgba::rgb(241, 243, 245)),
        light_label: "Off-White",
        dark_label: "Charcoal",
    },
    CanvasBgPreset {
        value: Some(ColorRgba::rgb(231, 245, 255)),
        light_label: "Cool Tint",
        dark_label: "Midnight",
    },
    CanvasBgPreset {
        value: Some(ColorRgba::rgb(255, 249, 219)),
        light_label: "Warm Cream",
        dark_label: "Warm Espresso",
    },
    CanvasBgPreset {
        value: Some(ColorRgba::rgb(243, 240, 255)),
        light_label: "Soft Lavender",
        dark_label: "Deep Slate",
    },
];

pub fn resolve_canvas_background(view_background: Option<ColorRgba>, dark_mode: bool) -> ColorRgba {
    view_background
        .map(|c| c.adapted_for_theme(dark_mode))
        .unwrap_or(if dark_mode {
            // Just above pure black (#0a0a0c) for a deep, crisp dark canvas
            ColorRgba::rgb(10, 10, 12)
        } else {
            ColorRgba::WHITE
        })
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub card_bg: Color32,
    pub card_border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub hover_bg: Color32,
    pub active_bg: Color32,
    pub active_fg: Color32,
    pub accent: Color32,
    pub accent_fill_subtle: Color32,
    pub accent_stroke_subtle: Color32,
    pub handle_fill: Color32,
    pub input_bg: Color32,
    pub transparent_swatch_bg: Color32,
    pub transparent_swatch_slash: Color32,
    pub divider: Color32,
    pub shadow_color: Color32,
}

impl ThemePalette {
    pub fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                card_bg: Color32::from_rgb(20, 20, 24),
                card_border: Color32::from_rgb(38, 38, 46),
                text_primary: Color32::from_rgb(236, 237, 245),
                text_muted: Color32::from_rgb(142, 145, 162),
                hover_bg: Color32::from_rgb(31, 31, 39),
                active_bg: Color32::from_rgb(56, 54, 98),
                active_fg: Color32::from_rgb(230, 229, 255),
                accent: Color32::from_rgb(138, 134, 245),
                accent_fill_subtle: Color32::from_rgba_unmultiplied(138, 134, 245, 38),
                accent_stroke_subtle: Color32::from_rgba_unmultiplied(138, 134, 245, 150),
                handle_fill: Color32::from_rgb(16, 16, 20),
                input_bg: Color32::from_rgb(14, 14, 18),
                transparent_swatch_bg: Color32::from_rgb(30, 30, 38),
                transparent_swatch_slash: Color32::from_rgb(235, 95, 95),
                divider: Color32::from_rgb(40, 40, 48),
                shadow_color: Color32::from_rgba_unmultiplied(0, 0, 0, 160),
            }
        } else {
            Self {
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(228, 228, 236),
                text_primary: Color32::from_rgb(27, 27, 31),
                text_muted: Color32::from_rgb(107, 110, 124),
                hover_bg: Color32::from_rgb(241, 240, 255),
                active_bg: Color32::from_rgb(224, 223, 255),
                active_fg: Color32::from_rgb(62, 56, 176),
                accent: Color32::from_rgb(105, 101, 219),
                accent_fill_subtle: Color32::from_rgba_unmultiplied(105, 101, 219, 30),
                accent_stroke_subtle: Color32::from_rgba_unmultiplied(105, 101, 219, 130),
                handle_fill: Color32::WHITE,
                input_bg: Color32::from_rgb(246, 246, 250),
                transparent_swatch_bg: Color32::WHITE,
                transparent_swatch_slash: Color32::from_rgb(220, 70, 70),
                divider: Color32::from_rgb(232, 232, 240),
                shadow_color: Color32::from_rgba_unmultiplied(15, 23, 42, 28),
            }
        }
    }

    pub fn card_frame(&self, padding: Margin) -> Frame {
        Frame::NONE
            .fill(self.card_bg)
            .stroke(Stroke::new(1.0, self.card_border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(padding)
            .shadow(Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: self.shadow_color,
            })
    }
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "PatrickHand".to_owned(),
        FontData::from_static(HAND_DRAWN_FONT).into(),
    );
    fonts
        .families
        .entry(FontFamily::Name("HandDrawn".into()))
        .or_default()
        .insert(0, "PatrickHand".to_owned());
    // Fallback to proportional if a glyph is missing
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional).cloned() {
        fonts
            .families
            .entry(FontFamily::Name("HandDrawn".into()))
            .or_default()
            .extend(prop);
    }
    ctx.set_fonts(fonts);
}

pub fn apply_egui_theme(ctx: &Context, dark_mode: bool) {
    ctx.set_theme(if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    let palette = ThemePalette::for_mode(dark_mode);
    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.window_fill = palette.card_bg;
    visuals.panel_fill = palette.card_bg;
    visuals.extreme_bg_color = palette.input_bg;
    visuals.faint_bg_color = if dark_mode {
        Color32::from_rgb(24, 24, 30)
    } else {
        Color32::from_rgb(248, 248, 252)
    };
    visuals.window_stroke = Stroke::new(1.0, palette.card_border);
    visuals.window_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: palette.shadow_color,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 3],
        blur: 12,
        spread: 0,
        color: palette.shadow_color,
    };

    visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.divider);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);

    let inactive_fill = if dark_mode {
        Color32::from_rgb(28, 28, 34)
    } else {
        Color32::from_rgb(245, 245, 250)
    };
    visuals.widgets.inactive.bg_fill = inactive_fill;
    visuals.widgets.inactive.weak_bg_fill = inactive_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);

    visuals.widgets.hovered.bg_fill = palette.hover_bg;
    visuals.widgets.hovered.weak_bg_fill = palette.hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);

    visuals.widgets.active.bg_fill = palette.active_bg;
    visuals.widgets.active.weak_bg_fill = palette.active_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.active_fg);

    visuals.widgets.open.bg_fill = palette.active_bg;
    visuals.widgets.open.weak_bg_fill = palette.active_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, palette.active_fg);

    visuals.selection.bg_fill = palette.active_bg;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    ctx.set_visuals(visuals);
}

/// Draws a crisp keycap shortcut pill on a button. When `highlighted` is true (Ctrl Picker active),
/// it illuminates with solid accent fill + bold white letter so the user immediately sees
/// which next key press triggers the button.
pub fn draw_keycap_badge(
    painter: &egui::Painter,
    anchor_bottom_right: egui::Pos2,
    key_label: &str,
    highlighted: bool,
    enabled: bool,
    palette: &ThemePalette,
) {
    if key_label.is_empty() {
        return;
    }
    if highlighted {
        let w = (key_label.chars().count() as f32 * 6.5 + 8.0).max(16.0);
        let h = 15.0;
        let rect = egui::Rect::from_min_size(
            egui::Pos2::new(anchor_bottom_right.x - w, anchor_bottom_right.y - h),
            egui::Vec2::new(w, h),
        );
        let bg = if enabled {
            palette.accent
        } else {
            palette.card_border
        };
        let fg = if enabled {
            Color32::WHITE
        } else {
            palette.text_muted
        };
        painter.rect_filled(rect, CornerRadius::same(4), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 110)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            key_label,
            egui::FontId::monospace(9.5),
            fg,
        );
    } else {
        painter.text(
            egui::Pos2::new(anchor_bottom_right.x - 2.0, anchor_bottom_right.y - 1.0),
            egui::Align2::RIGHT_BOTTOM,
            key_label,
            egui::FontId::proportional(9.5),
            palette.text_muted,
        );
    }
}
