use egui::{Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::stencil::StencilKind;

pub type ElementId = String;

pub fn new_id() -> ElementId {
    Uuid::new_v4().to_string()
}

pub fn new_seed() -> u32 {
    let bytes = *Uuid::new_v4().as_bytes();
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) | 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    pub const BLACK: Self = Self { r: 30, g: 30, b: 30, a: 255 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255, a: 255 };
    pub const RED: Self = Self { r: 224, g: 49, b: 49, a: 255 };
    pub const GREEN: Self = Self { r: 47, g: 158, b: 68, a: 255 };
    pub const BLUE: Self = Self { r: 25, g: 113, b: 194, a: 255 };
    pub const ORANGE: Self = Self { r: 240, g: 140, b: 0, a: 255 };
    pub const PURPLE: Self = Self { r: 103, g: 65, b: 217, a: 255 };

    pub const FILL_RED: Self = Self { r: 255, g: 201, b: 201, a: 255 };
    pub const FILL_GREEN: Self = Self { r: 178, g: 242, b: 187, a: 255 };
    pub const FILL_BLUE: Self = Self { r: 165, g: 216, b: 255, a: 255 };
    pub const FILL_YELLOW: Self = Self { r: 255, g: 236, b: 153, a: 255 };
    pub const FILL_PURPLE: Self = Self { r: 208, g: 191, b: 255, a: 255 };
    pub const FILL_GRAY: Self = Self { r: 233, g: 236, b: 239, a: 255 };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn is_transparent(self) -> bool {
        self.a == 0
    }

    pub fn to_color32(self, opacity: f32) -> Color32 {
        let alpha = ((self.a as f32) * opacity.clamp(0.0, 1.0)).round() as u8;
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, alpha)
    }

    /// Excalidraw perceptual dark-mode color filter (`invert(93%)` + `hue-rotate(180deg)` in HSL).
    /// Canonical light-mode colors remain untouched in the scene model so switching themes is lossless.
    pub fn adapted_for_theme(self, dark_mode: bool) -> Self {
        if !dark_mode || self.a == 0 {
            return self;
        }
        const INV: f32 = 0.93;
        let invert = |u: u8| -> f32 {
            let c = u as f32 / 255.0;
            c * (1.0 - INV) + (1.0 - c) * INV
        };
        let ir = invert(self.r);
        let ig = invert(self.g);
        let ib = invert(self.b);

        let (h, s, l) = rgb_to_hsl(ir, ig, ib);
        let (r, g, b) = hsl_to_rgb((h + 180.0) % 360.0, s, l);

        Self::rgba(
            (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (b.clamp(0.0, 1.0) * 255.0).round() as u8,
            self.a,
        )
    }

    /// Approximate inverse of `adapted_for_theme` so colors picked via the custom color picker
    /// in dark mode map back to canonical light-mode storage cleanly.
    pub fn unadapt_from_theme(self, dark_mode: bool) -> Self {
        if !dark_mode || self.a == 0 {
            return self;
        }
        const INV: f32 = 0.93;
        let (h, s, l) = rgb_to_hsl(
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
        );
        let (ir, ig, ib) = hsl_to_rgb((h + 180.0) % 360.0, s, l);
        let uninvert = |c: f32| -> u8 {
            let orig = ((INV - c) / (2.0 * INV - 1.0)).clamp(0.0, 1.0);
            (orig * 255.0).round() as u8
        };
        Self::rgba(uninvert(ir), uninvert(ig), uninvert(ib), self.a)
    }

    /// Relative luminance (Rec. 709) in `[0.0, 1.0]`.
    #[cfg(test)]
    pub fn relative_luminance(self) -> f32 {
        0.2126 * (self.r as f32 / 255.0)
            + 0.7152 * (self.g as f32 / 255.0)
            + 0.0722 * (self.b as f32 / 255.0)
    }

    pub fn to_hex(self) -> String {
        if self.a == 0 {
            "transparent".to_string()
        } else if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("transparent") || s.is_empty() {
            return Some(Self::TRANSPARENT);
        }
        let hex = s.strip_prefix('#')?;
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(Self::rgb(r, g, b))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FillStyle {
    Hachure,
    CrossHatch,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeStyle {
    Sharp,
    Rounded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontFamily {
    HandDrawn,
    Normal,
    Code,
}

impl FontFamily {
    pub fn egui_family(self) -> egui::FontFamily {
        match self {
            FontFamily::HandDrawn => egui::FontFamily::Name("HandDrawn".into()),
            FontFamily::Normal => egui::FontFamily::Proportional,
            FontFamily::Code => egui::FontFamily::Monospace,
        }
    }

    pub fn svg_font_stack(self) -> &'static str {
        match self {
            FontFamily::HandDrawn => "'Patrick Hand', 'Virgil', 'Segoe Print', cursive, sans-serif",
            FontFamily::Normal => "'Inter', 'Segoe UI', Helvetica, Arial, sans-serif",
            FontFamily::Code => "'Cascadia Code', 'JetBrains Mono', Consolas, monospace",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrowhead {
    None,
    Arrow,
    Triangle,
    Bar,
    Dot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArrowBinding {
    pub element_id: ElementId,
    pub gap: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ElementKind {
    Rectangle,
    Diamond,
    Ellipse,
    Line {
        points: Vec<[f32; 2]>,
    },
    Arrow {
        points: Vec<[f32; 2]>,
        start_arrowhead: Arrowhead,
        end_arrowhead: Arrowhead,
        start_binding: Option<ArrowBinding>,
        end_binding: Option<ArrowBinding>,
    },
    Freedraw {
        points: Vec<[f32; 2]>,
    },
    Text,
    Stencil {
        stencil: StencilKind,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementStyle {
    pub stroke_color: ColorRgba,
    pub background_color: ColorRgba,
    pub fill_style: FillStyle,
    pub stroke_width: f32,
    pub stroke_style: StrokeStyle,
    pub roughness: f32,
    pub edges: EdgeStyle,
    pub opacity: f32,
    pub font_family: FontFamily,
    pub font_size: f32,
    pub text_align: TextAlign,
    pub start_arrowhead: Arrowhead,
    pub end_arrowhead: Arrowhead,
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            stroke_color: ColorRgba::BLACK,
            background_color: ColorRgba::TRANSPARENT,
            fill_style: FillStyle::Hachure,
            stroke_width: 2.0,
            stroke_style: StrokeStyle::Solid,
            roughness: 0.0,
            edges: EdgeStyle::Rounded,
            opacity: 1.0,
            font_family: FontFamily::HandDrawn,
            font_size: 20.0,
            text_align: TextAlign::Center,
            start_arrowhead: Arrowhead::None,
            end_arrowhead: Arrowhead::Arrow,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: ElementId,
    pub kind: ElementKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub angle: f32,
    pub stroke_color: ColorRgba,
    pub background_color: ColorRgba,
    pub fill_style: FillStyle,
    pub stroke_width: f32,
    pub stroke_style: StrokeStyle,
    pub roughness: f32,
    pub edges: EdgeStyle,
    pub opacity: f32,
    pub label: String,
    pub font_family: FontFamily,
    pub font_size: f32,
    pub text_align: TextAlign,
    pub group_ids: Vec<String>,
    pub locked: bool,
    pub seed: u32,
    pub version: u64,
    pub version_nonce: u64,
}

impl Element {
    pub fn new(kind: ElementKind, x: f32, y: f32, width: f32, height: f32, style: &ElementStyle) -> Self {
        let seed = new_seed();
        Self {
            id: new_id(),
            kind,
            x,
            y,
            width,
            height,
            angle: 0.0,
            stroke_color: style.stroke_color,
            background_color: style.background_color,
            fill_style: style.fill_style,
            stroke_width: style.stroke_width,
            stroke_style: style.stroke_style,
            roughness: style.roughness,
            edges: style.edges,
            opacity: style.opacity,
            label: String::new(),
            font_family: style.font_family,
            font_size: style.font_size,
            text_align: style.text_align,
            group_ids: Vec::new(),
            locked: false,
            seed,
            version: 1,
            version_nonce: seed as u64,
        }
    }

    pub fn from_stencil(stencil: StencilKind, center: Pos2, style: &ElementStyle) -> Self {
        let meta = stencil.meta();
        let mut el = Self::new(
            ElementKind::Stencil { stencil },
            center.x - meta.default_width * 0.5,
            center.y - meta.default_height * 0.5,
            meta.default_width,
            meta.default_height,
            style,
        );
        el.label = meta.default_label.to_string();
        if let Some(fill) = meta.default_fill {
            el.background_color = fill;
        }
        el.font_size = 16.0;
        el.text_align = TextAlign::Center;
        el.bump_version();
        el
    }

    pub fn bump_version(&mut self) {
        self.version = self.version.wrapping_add(1);
        self.version_nonce = self
            .version_nonce
            .wrapping_mul(6364136223846793005)
            .wrapping_add(self.version.wrapping_mul(1442695040888963407) ^ (self.seed as u64));
    }

    pub fn is_bindable_target(&self) -> bool {
        matches!(
            self.kind,
            ElementKind::Rectangle
                | ElementKind::Diamond
                | ElementKind::Ellipse
                | ElementKind::Stencil { .. }
        )
    }

    pub fn supports_label(&self) -> bool {
        matches!(
            self.kind,
            ElementKind::Rectangle
                | ElementKind::Diamond
                | ElementKind::Ellipse
                | ElementKind::Text
                | ElementKind::Stencil { .. }
        )
    }

    pub fn points_world(&self) -> Option<Vec<Pos2>> {
        match &self.kind {
            ElementKind::Line { points }
            | ElementKind::Arrow { points, .. }
            | ElementKind::Freedraw { points } => Some(
                points
                    .iter()
                    .map(|p| Pos2::new(self.x + p[0], self.y + p[1]))
                    .collect(),
            ),
            _ => None,
        }
    }

    /// Recomputes `x, y, width, height` from relative points for linear / freedraw elements
    /// while keeping all world coordinates unchanged.
    pub fn normalize_points_bounds(&mut self) {
        let pts_opt = match &self.kind {
            ElementKind::Line { points }
            | ElementKind::Arrow { points, .. }
            | ElementKind::Freedraw { points } => Some(points.clone()),
            _ => None,
        };
        let Some(pts) = pts_opt else { return };
        if pts.is_empty() {
            return;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for p in &pts {
            min_x = min_x.min(p[0]);
            min_y = min_y.min(p[1]);
            max_x = max_x.max(p[0]);
            max_y = max_y.max(p[1]);
        }
        self.x += min_x;
        self.y += min_y;
        self.width = (max_x - min_x).max(1.0);
        self.height = (max_y - min_y).max(1.0);

        let shifted: Vec<[f32; 2]> = pts.into_iter().map(|p| [p[0] - min_x, p[1] - min_y]).collect();
        match &mut self.kind {
            ElementKind::Line { points }
            | ElementKind::Arrow { points, .. }
            | ElementKind::Freedraw { points } => {
                *points = shifted;
            }
            _ => {}
        }
        self.bump_version();
    }

    /// Axis-aligned local rect in world coordinates (ignoring rotation).
    pub fn local_rect(&self) -> Rect {
        let min_x = self.x.min(self.x + self.width);
        let min_y = self.y.min(self.y + self.height);
        let max_x = self.x.max(self.x + self.width);
        let max_y = self.y.max(self.y + self.height);
        Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y))
    }

    pub fn center(&self) -> Pos2 {
        self.local_rect().center()
    }

    /// World-space AABB taking rotation into account.
    pub fn aabb(&self) -> Rect {
        let r = self.local_rect();
        if self.angle.abs() < 1e-4 {
            return r;
        }
        let c = r.center();
        let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        let mut out = Rect::NOTHING;
        for corner in corners {
            out.extend_with(rotate_point(corner, c, self.angle));
        }
        out
    }

    /// Transform a world point into the element's unrotated local frame.
    pub fn world_to_local(&self, pt: Pos2) -> Pos2 {
        if self.angle.abs() < 1e-4 {
            pt
        } else {
            rotate_point(pt, self.center(), -self.angle)
        }
    }

    /// Transform an unrotated local point into world space.
    pub fn local_to_world(&self, pt: Pos2) -> Pos2 {
        if self.angle.abs() < 1e-4 {
            pt
        } else {
            rotate_point(pt, self.center(), self.angle)
        }
    }

    pub fn translate(&mut self, delta: Vec2) {
        self.x += delta.x;
        self.y += delta.y;
        self.bump_version();
    }

    /// Resize element to match a new unrotated rect, scaling polyline/freedraw points proportionally.
    pub fn set_rect(&mut self, new_rect: Rect) {
        let old = self.local_rect();
        let old_w = old.width().max(1.0);
        let old_h = old.height().max(1.0);
        let new_w = new_rect.width().max(4.0);
        let new_h = new_rect.height().max(4.0);
        let sx = new_w / old_w;
        let sy = new_h / old_h;

        match &mut self.kind {
            ElementKind::Line { points }
            | ElementKind::Arrow { points, .. }
            | ElementKind::Freedraw { points } => {
                for p in points.iter_mut() {
                    p[0] *= sx;
                    p[1] *= sy;
                }
            }
            _ => {}
        }

        self.x = new_rect.min.x;
        self.y = new_rect.min.y;
        self.width = new_w;
        self.height = new_h;
        self.bump_version();
    }

    /// Accurate hit-test in world coordinates with a screen-adjusted tolerance.
    pub fn hit_test(&self, world_pt: Pos2, tolerance: f32) -> bool {
        let local = self.world_to_local(world_pt);
        let rect = self.local_rect();
        let has_fill = !self.background_color.is_transparent() || !self.label.trim().is_empty();

        match &self.kind {
            ElementKind::Rectangle | ElementKind::Stencil { .. } => {
                let outer = rect.expand(tolerance);
                if !outer.contains(local) {
                    return false;
                }
                if has_fill || matches!(self.kind, ElementKind::Stencil { .. }) {
                    true
                } else {
                    let inner = rect.shrink(tolerance.min(rect.width() * 0.45).min(rect.height() * 0.45));
                    !inner.contains(local)
                }
            }
            ElementKind::Text => rect.expand(tolerance.max(4.0)).contains(local),
            ElementKind::Ellipse => {
                let rx = (rect.width() * 0.5).max(1.0);
                let ry = (rect.height() * 0.5).max(1.0);
                let dx = (local.x - rect.center().x) / (rx + tolerance);
                let dy = (local.y - rect.center().y) / (ry + tolerance);
                let d_outer = dx * dx + dy * dy;
                if d_outer > 1.0 {
                    return false;
                }
                if has_fill {
                    true
                } else {
                    let irx = (rx - tolerance).max(1.0);
                    let iry = (ry - tolerance).max(1.0);
                    let idx = (local.x - rect.center().x) / irx;
                    let idy = (local.y - rect.center().y) / iry;
                    idx * idx + idy * idy >= 1.0
                }
            }
            ElementKind::Diamond => {
                let rx = (rect.width() * 0.5).max(1.0);
                let ry = (rect.height() * 0.5).max(1.0);
                let d = (local.x - rect.center().x).abs() / (rx + tolerance)
                    + (local.y - rect.center().y).abs() / (ry + tolerance);
                if d > 1.0 {
                    return false;
                }
                if has_fill {
                    true
                } else {
                    let irx = (rx - tolerance).max(1.0);
                    let iry = (ry - tolerance).max(1.0);
                    let id = (local.x - rect.center().x).abs() / irx
                        + (local.y - rect.center().y).abs() / iry;
                    id >= 1.0
                }
            }
            ElementKind::Line { points }
            | ElementKind::Arrow { points, .. }
            | ElementKind::Freedraw { points } => {
                if points.is_empty() {
                    return false;
                }
                let hit_tol = tolerance.max(self.stroke_width * 0.75 + 4.0);
                if points.len() == 1 {
                    let p = Pos2::new(self.x + points[0][0], self.y + points[0][1]);
                    return p.distance(local) <= hit_tol;
                }
                for seg in points.windows(2) {
                    let a = Pos2::new(self.x + seg[0][0], self.y + seg[0][1]);
                    let b = Pos2::new(self.x + seg[1][0], self.y + seg[1][1]);
                    if point_to_segment_distance(local, a, b) <= hit_tol {
                        return true;
                    }
                }
                false
            }
        }
    }

    /// Computes a clean perimeter snap point facing `towards_world`, offset outward by `gap`.
    pub fn perimeter_point_toward(&self, towards_world: Pos2, gap: f32) -> Pos2 {
        let local_target = self.world_to_local(towards_world);
        let rect = self.local_rect();
        let c = rect.center();
        let dir = local_target - c;
        if dir.length_sq() < 1e-4 {
            return self.local_to_world(Pos2::new(rect.right() + gap, c.y));
        }

        let rx = (rect.width() * 0.5).max(1.0);
        let ry = (rect.height() * 0.5).max(1.0);

        let local_anchor = match self.kind {
            ElementKind::Ellipse => {
                let angle = dir.y.atan2(dir.x);
                Pos2::new(
                    c.x + (rx + gap) * angle.cos(),
                    c.y + (ry + gap) * angle.sin(),
                )
            }
            ElementKind::Diamond => {
                let denom = (dir.x.abs() / (rx + gap)) + (dir.y.abs() / (ry + gap));
                let t = if denom > 1e-5 { 1.0 / denom } else { 1.0 };
                c + dir * t
            }
            _ => {
                let tx = if dir.x.abs() > 1e-5 {
                    (rx + gap) / dir.x.abs()
                } else {
                    f32::INFINITY
                };
                let ty = if dir.y.abs() > 1e-5 {
                    (ry + gap) / dir.y.abs()
                } else {
                    f32::INFINITY
                };
                let t = tx.min(ty);
                c + dir * t
            }
        };

        self.local_to_world(local_anchor)
    }

    /// True iff this element is completely enclosed inside `rect` (AutoCAD Left → Right Window rule).
    pub fn is_enclosed_in(&self, rect: Rect) -> bool {
        if let Some(pts) = self.points_world() {
            if pts.is_empty() {
                return false;
            }
            return pts.iter().all(|&p| rect.contains(p));
        }
        rect.contains_rect(self.aabb())
    }

    /// True iff this element touches, crosses, or lies inside `rect` (AutoCAD Right → Left Crossing rule).
    pub fn touches_rect(&self, rect: Rect) -> bool {
        if !rect.intersects(self.aabb()) {
            return false;
        }
        if let Some(pts) = self.points_world() {
            if pts.is_empty() {
                return false;
            }
            if pts.len() == 1 {
                return rect.contains(pts[0]);
            }
            return pts
                .windows(2)
                .any(|seg| segment_intersects_rect(seg[0], seg[1], rect));
        }
        if matches!(self.kind, ElementKind::Diamond) && self.angle.abs() < 1e-4 {
            let r = self.local_rect();
            let c = r.center();
            let verts = [
                Pos2::new(c.x, r.top()),
                Pos2::new(r.right(), c.y),
                Pos2::new(c.x, r.bottom()),
                Pos2::new(r.left(), c.y),
            ];
            if rect.contains(c) || self.hit_test(rect.center(), 0.5) {
                return true;
            }
            for i in 0..4 {
                if segment_intersects_rect(verts[i], verts[(i + 1) % 4], rect) {
                    return true;
                }
            }
            return false;
        }
        true
    }
}

/// Exact Liang–Barsky segment vs axis-aligned rectangle intersection test.
pub fn segment_intersects_rect(a: Pos2, b: Pos2, rect: Rect) -> bool {
    if rect.contains(a) || rect.contains(b) {
        return true;
    }
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    let clip = |p: f32, q: f32, t0: &mut f32, t1: &mut f32| -> bool {
        if p.abs() < 1e-6 {
            return q >= 0.0;
        }
        let r = q / p;
        if p < 0.0 {
            if r > *t1 {
                return false;
            }
            if r > *t0 {
                *t0 = r;
            }
        } else {
            if r < *t0 {
                return false;
            }
            if r < *t1 {
                *t1 = r;
            }
        }
        true
    };

    clip(-dx, a.x - rect.min.x, &mut t0, &mut t1)
        && clip(dx, rect.max.x - a.x, &mut t0, &mut t1)
        && clip(-dy, a.y - rect.min.y, &mut t0, &mut t1)
        && clip(dy, rect.max.y - a.y, &mut t0, &mut t1)
        && t0 <= t1
}

pub fn rotate_point(pt: Pos2, center: Pos2, angle: f32) -> Pos2 {
    let (s, c) = angle.sin_cos();
    let dx = pt.x - center.x;
    let dy = pt.y - center.y;
    Pos2::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c)
}

pub fn point_to_segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l.clamp(0.0, 1.0));
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s < 1e-6 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hk = h.rem_euclid(360.0) / 360.0;
    let hue_to_rgb = |mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (
        hue_to_rgb(hk + 1.0 / 3.0),
        hue_to_rgb(hk),
        hue_to_rgb(hk - 1.0 / 3.0),
    )
}
