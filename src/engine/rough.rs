use std::f32::consts::{PI, TAU};

use egui::{Pos2, Rect, Vec2};

use crate::model::{
    Arrowhead, EdgeStyle, Element, ElementKind, FillStyle, StencilKind, StencilPrim, StrokeStyle,
};

/// Deterministic fast PRNG seeded from an element's `seed` (xorshift32).
#[derive(Debug, Clone)]
pub struct RoughRng {
    state: u32,
}

impl RoughRng {
    pub fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Returns a float in `[0.0, 1.0)`.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    /// Returns a float in `[-1.0, 1.0]`.
    pub fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    pub fn jitter(&mut self, amount: f32) -> f32 {
        self.signed() * amount
    }
}

/// Vector paths in the element's unrotated local world coordinate space.
#[derive(Debug, Clone, Default)]
pub struct SketchGeometry {
    /// Solid fill polygons (only populated when `fill_style == FillStyle::Solid` & non-transparent).
    pub solid_fills: Vec<Vec<Pos2>>,
    /// Hachure / cross-hatch fill strokes.
    pub hachure_strokes: Vec<Vec<Pos2>>,
    /// Main sketchy outline strokes (respecting stroke_style dashed/dotted).
    pub outline_strokes: Vec<Vec<Pos2>>,
    /// Extra solid filled accents (e.g. filled triangle or dot arrowheads).
    pub accent_fills: Vec<Vec<Pos2>>,
}

pub fn build_element_geometry(el: &Element) -> SketchGeometry {
    let mut rng = RoughRng::new(el.seed);
    let mut geom = SketchGeometry::default();
    let rect = el.local_rect();
    let has_fill = !el.background_color.is_transparent();
    let roughness = el.roughness.clamp(0.0, 2.5);

    match &el.kind {
        ElementKind::Rectangle => {
            let poly = rect_polygon(rect, el.edges == EdgeStyle::Rounded);
            if has_fill {
                add_fill(&mut geom, &poly, el.fill_style, el.stroke_width, roughness, &mut rng);
            }
            add_closed_outline(&mut geom, &poly, roughness, el.stroke_style, el.stroke_width, &mut rng);
        }
        ElementKind::Diamond => {
            let poly = diamond_polygon(rect, el.edges == EdgeStyle::Rounded);
            if has_fill {
                add_fill(&mut geom, &poly, el.fill_style, el.stroke_width, roughness, &mut rng);
            }
            add_closed_outline(&mut geom, &poly, roughness, el.stroke_style, el.stroke_width, &mut rng);
        }
        ElementKind::Ellipse => {
            let poly = ellipse_polygon(rect.center(), rect.width() * 0.5, rect.height() * 0.5, 40);
            if has_fill {
                add_fill(&mut geom, &poly, el.fill_style, el.stroke_width, roughness, &mut rng);
            }
            add_rough_ellipse(
                &mut geom,
                rect.center(),
                rect.width() * 0.5,
                rect.height() * 0.5,
                roughness,
                el.stroke_style,
                el.stroke_width,
                &mut rng,
            );
        }
        ElementKind::Line { points } => {
            let world_pts: Vec<Pos2> = points
                .iter()
                .map(|p| Pos2::new(el.x + p[0], el.y + p[1]))
                .collect();
            add_rough_polyline(
                &mut geom,
                &world_pts,
                roughness,
                el.stroke_style,
                el.stroke_width,
                &mut rng,
            );
        }
        ElementKind::Arrow {
            points,
            start_arrowhead,
            end_arrowhead,
            ..
        } => {
            let world_pts: Vec<Pos2> = points
                .iter()
                .map(|p| Pos2::new(el.x + p[0], el.y + p[1]))
                .collect();
            add_rough_polyline(
                &mut geom,
                &world_pts,
                roughness,
                el.stroke_style,
                el.stroke_width,
                &mut rng,
            );
            if world_pts.len() >= 2 {
                add_arrowhead(
                    &mut geom,
                    world_pts[1],
                    world_pts[0],
                    *start_arrowhead,
                    el.stroke_width,
                    roughness,
                    &mut rng,
                );
                let n = world_pts.len();
                add_arrowhead(
                    &mut geom,
                    world_pts[n - 2],
                    world_pts[n - 1],
                    *end_arrowhead,
                    el.stroke_width,
                    roughness,
                    &mut rng,
                );
            }
        }
        ElementKind::Freedraw { points } => {
            let world_pts: Vec<Pos2> = points
                .iter()
                .map(|p| Pos2::new(el.x + p[0], el.y + p[1]))
                .collect();
            if world_pts.len() >= 2 {
                let smoothed = crate::engine::freedraw::smooth_polyline(&world_pts);
                geom.outline_strokes.push(smoothed);
            } else if world_pts.len() == 1 {
                let p = world_pts[0];
                geom.outline_strokes.push(vec![p, p + Vec2::new(0.5, 0.5)]);
            }
        }
        ElementKind::Text => {
            // Pure text has no stroke geometry
        }
        ElementKind::Stencil { stencil } => {
            build_stencil_geometry(
                &mut geom,
                *stencil,
                rect,
                has_fill,
                el.fill_style,
                el.stroke_style,
                el.stroke_width,
                roughness,
                &mut rng,
            );
        }
    }

    geom
}

#[allow(clippy::too_many_arguments)]
pub fn build_stencil_geometry(
    geom: &mut SketchGeometry,
    stencil: StencilKind,
    rect: Rect,
    has_fill: bool,
    fill_style: FillStyle,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    roughness: f32,
    rng: &mut RoughRng,
) {
    let to_world = |nx: f32, ny: f32| -> Pos2 {
        Pos2::new(
            rect.min.x + nx * rect.width(),
            rect.min.y + ny * rect.height(),
        )
    };

    for prim in stencil.primitives() {
        match prim {
            StencilPrim::Rect {
                x,
                y,
                w,
                h,
                rounded,
                filled,
            } => {
                let r = Rect::from_min_size(
                    to_world(x, y),
                    Vec2::new(w * rect.width(), h * rect.height()),
                );
                let poly = rect_polygon(r, rounded);
                if filled && has_fill {
                    add_fill(geom, &poly, fill_style, stroke_width, roughness, rng);
                }
                add_closed_outline(geom, &poly, roughness, stroke_style, stroke_width, rng);
            }
            StencilPrim::Ellipse {
                cx,
                cy,
                rx,
                ry,
                filled,
            } => {
                let c = to_world(cx, cy);
                let wrx = rx * rect.width();
                let wry = ry * rect.height();
                if filled && has_fill {
                    let poly = ellipse_polygon(c, wrx, wry, 32);
                    add_fill(geom, &poly, fill_style, stroke_width, roughness, rng);
                }
                add_rough_ellipse(geom, c, wrx, wry, roughness, stroke_style, stroke_width, rng);
            }
            StencilPrim::Line { x1, y1, x2, y2 } => {
                add_rough_segment(
                    geom,
                    to_world(x1, y1),
                    to_world(x2, y2),
                    roughness,
                    stroke_style,
                    stroke_width,
                    rng,
                );
            }
            StencilPrim::Polygon { pts, filled } => {
                let world_pts: Vec<Pos2> = pts.iter().map(|p| to_world(p[0], p[1])).collect();
                if filled && has_fill {
                    add_fill(geom, &world_pts, fill_style, stroke_width, roughness, rng);
                }
                add_closed_outline(geom, &world_pts, roughness, stroke_style, stroke_width, rng);
            }
            StencilPrim::Polyline { pts } => {
                let world_pts: Vec<Pos2> = pts.iter().map(|p| to_world(p[0], p[1])).collect();
                add_rough_polyline(geom, &world_pts, roughness, stroke_style, stroke_width, rng);
            }
            StencilPrim::Arc {
                cx,
                cy,
                rx,
                ry,
                start_deg,
                end_deg,
            } => {
                let c = to_world(cx, cy);
                let wrx = rx * rect.width();
                let wry = ry * rect.height();
                let steps = 16;
                let s_rad = start_deg.to_radians();
                let e_rad = end_deg.to_radians();
                let mut pts = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let t = (i as f32) / (steps as f32);
                    let a = s_rad + (e_rad - s_rad) * t;
                    pts.push(Pos2::new(c.x + wrx * a.cos(), c.y + wry * a.sin()));
                }
                add_rough_curve_polyline(geom, &pts, roughness, stroke_style, stroke_width, rng);
            }
        }
    }
}

fn rect_polygon(rect: Rect, rounded: bool) -> Vec<Pos2> {
    if !rounded {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let r = (rect.width().min(rect.height()) * 0.18).min(22.0).max(2.0);
    let mut pts = Vec::with_capacity(24);
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -PI * 0.5, 0.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0, PI * 0.5),
        (Pos2::new(rect.left() + r, rect.bottom() - r), PI * 0.5, PI),
        (Pos2::new(rect.left() + r, rect.top() + r), PI, PI * 1.5),
    ];
    let arc_steps = 5;
    for (center, a0, a1) in corners {
        for i in 0..=arc_steps {
            let t = (i as f32) / (arc_steps as f32);
            let a = a0 + (a1 - a0) * t;
            pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
    }
    pts
}

fn diamond_polygon(rect: Rect, rounded: bool) -> Vec<Pos2> {
    let c = rect.center();
    let top = Pos2::new(c.x, rect.top());
    let right = Pos2::new(rect.right(), c.y);
    let bottom = Pos2::new(c.x, rect.bottom());
    let left = Pos2::new(rect.left(), c.y);
    let raw = [top, right, bottom, left];
    if !rounded {
        return raw.to_vec();
    }
    let mut pts = Vec::with_capacity(20);
    for i in 0..4 {
        let prev = raw[(i + 3) % 4];
        let curr = raw[i];
        let next = raw[(i + 1) % 4];
        let p0 = curr + (prev - curr) * 0.14;
        let p2 = curr + (next - curr) * 0.14;
        for step in 0..=4 {
            let t = (step as f32) / 4.0;
            let inv = 1.0 - t;
            let q = Pos2::new(
                inv * inv * p0.x + 2.0 * inv * t * curr.x + t * t * p2.x,
                inv * inv * p0.y + 2.0 * inv * t * curr.y + t * t * p2.y,
            );
            pts.push(q);
        }
    }
    pts
}

fn ellipse_polygon(center: Pos2, rx: f32, ry: f32, steps: usize) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity(steps);
    for i in 0..steps {
        let a = TAU * (i as f32) / (steps as f32);
        pts.push(Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin()));
    }
    pts
}

fn add_fill(
    geom: &mut SketchGeometry,
    poly: &[Pos2],
    fill_style: FillStyle,
    stroke_width: f32,
    roughness: f32,
    rng: &mut RoughRng,
) {
    if poly.len() < 3 {
        return;
    }
    match fill_style {
        FillStyle::Solid => {
            geom.solid_fills.push(poly.to_vec());
        }
        FillStyle::Hachure => {
            let gap = (stroke_width * 3.6).clamp(5.5, 14.0);
            add_hachure_pass(geom, poly, -41.0_f32.to_radians(), gap, roughness, rng);
        }
        FillStyle::CrossHatch => {
            let gap = (stroke_width * 4.2).clamp(6.5, 16.0);
            add_hachure_pass(geom, poly, -41.0_f32.to_radians(), gap, roughness, rng);
            add_hachure_pass(geom, poly, 49.0_f32.to_radians(), gap, roughness, rng);
        }
    }
}

/// Generates clipped diagonal scanline hachure strokes for any closed polygon.
fn add_hachure_pass(
    geom: &mut SketchGeometry,
    poly: &[Pos2],
    angle: f32,
    gap: f32,
    roughness: f32,
    rng: &mut RoughRng,
) {
    let (s, c) = angle.sin_cos();
    let rot = |p: Pos2| Pos2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let inv_rot = |p: Pos2| Pos2::new(p.x * c + p.y * s, -p.x * s + p.y * c);

    let rpoly: Vec<Pos2> = poly.iter().map(|&p| rot(p)).collect();
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &rpoly {
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }

    let mut y = min_y + gap * 0.5;
    let mut xs = Vec::with_capacity(8);
    let mut safety = 0;
    while y < max_y && safety < 240 {
        safety += 1;
        xs.clear();
        let n = rpoly.len();
        for i in 0..n {
            let a = rpoly[i];
            let b = rpoly[(i + 1) % n];
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push(a.x + t * (b.x - a.x));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            if (pair[1] - pair[0]).abs() < 1.5 {
                continue;
            }
            let p0 = inv_rot(Pos2::new(pair[0], y));
            let p1 = inv_rot(Pos2::new(pair[1], y));
            let stroke = rough_single_stroke(p0, p1, roughness * 0.75, rng);
            geom.hachure_strokes.push(stroke);
        }
        y += gap;
    }
}

fn add_closed_outline(
    geom: &mut SketchGeometry,
    poly: &[Pos2],
    roughness: f32,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    rng: &mut RoughRng,
) {
    if poly.len() < 2 {
        return;
    }
    if poly.len() <= 8 {
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            add_rough_segment(geom, a, b, roughness, stroke_style, stroke_width, rng);
        }
    } else {
        // Single smooth closed loop (no gapped double strokes)
        let jitter = if roughness > 0.05 { roughness * 0.65 } else { 0.0 };
        let mut loop_pts = Vec::with_capacity(poly.len() + 1);
        for &p in poly {
            if jitter > 0.0 {
                loop_pts.push(Pos2::new(
                    p.x + rng.jitter(jitter),
                    p.y + rng.jitter(jitter),
                ));
            } else {
                loop_pts.push(p);
            }
        }
        if let Some(&first) = loop_pts.first() {
            loop_pts.push(first);
        }
        push_styled_polyline(geom, &loop_pts, stroke_style, stroke_width);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_rough_ellipse(
    geom: &mut SketchGeometry,
    center: Pos2,
    rx: f32,
    ry: f32,
    roughness: f32,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    rng: &mut RoughRng,
) {
    let steps = 64;
    let mut pts = Vec::with_capacity(steps + 1);
    let wobble = if roughness > 0.05 { roughness * 0.55 } else { 0.0 };
    for i in 0..=steps {
        let a = TAU * (i as f32) / (steps as f32);
        let mut p = Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin());
        if wobble > 0.0 && i > 0 && i < steps {
            p.x += rng.jitter(wobble);
            p.y += rng.jitter(wobble);
        }
        pts.push(p);
    }
    push_styled_polyline(geom, &pts, stroke_style, stroke_width);
}

fn add_rough_polyline(
    geom: &mut SketchGeometry,
    pts: &[Pos2],
    roughness: f32,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    rng: &mut RoughRng,
) {
    if pts.len() < 2 {
        return;
    }
    for seg in pts.windows(2) {
        add_rough_segment(geom, seg[0], seg[1], roughness, stroke_style, stroke_width, rng);
    }
}

fn add_rough_curve_polyline(
    geom: &mut SketchGeometry,
    pts: &[Pos2],
    roughness: f32,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    rng: &mut RoughRng,
) {
    if pts.len() < 2 {
        return;
    }
    if roughness <= 0.05 {
        push_styled_polyline(geom, pts, stroke_style, stroke_width);
        return;
    }
    let jitter = roughness * 0.55;
    let last_idx = pts.len() - 1;
    let jpts: Vec<Pos2> = pts
        .iter()
        .enumerate()
        .map(|(idx, &p)| {
            if idx == 0 || idx == last_idx {
                p
            } else {
                Pos2::new(p.x + rng.jitter(jitter), p.y + rng.jitter(jitter))
            }
        })
        .collect();
    push_styled_polyline(geom, &jpts, stroke_style, stroke_width);
}

fn add_rough_segment(
    geom: &mut SketchGeometry,
    a: Pos2,
    b: Pos2,
    roughness: f32,
    stroke_style: StrokeStyle,
    stroke_width: f32,
    rng: &mut RoughRng,
) {
    if a.distance(b) < 0.25 {
        return;
    }
    if roughness <= 0.05 {
        push_styled_polyline(geom, &[a, b], stroke_style, stroke_width);
        return;
    }
    // Single clean organic curve with exact endpoints (no hollow split double-line gap)
    let stroke = rough_single_stroke(a, b, roughness, rng);
    push_styled_polyline(geom, &stroke, stroke_style, stroke_width);
}

/// Generates a single smooth gently-bowed curve between exact endpoints `a` and `b`.
fn rough_single_stroke(a: Pos2, b: Pos2, roughness: f32, rng: &mut RoughRng) -> Vec<Pos2> {
    let len = a.distance(b);
    if len < 0.5 || roughness <= 0.05 {
        return vec![a, b];
    }
    let diverge = 0.28 + rng.next_f32() * 0.14;
    let mid_disp = (roughness * (len * 0.012).min(2.6)).min(3.5);

    let p0 = a;
    let p3 = b;
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let p1 = Pos2::new(
        a.x + dx * diverge + rng.jitter(mid_disp),
        a.y + dy * diverge + rng.jitter(mid_disp),
    );
    let p2 = Pos2::new(
        a.x + dx * (1.0 - diverge) + rng.jitter(mid_disp),
        a.y + dy * (1.0 - diverge) + rng.jitter(mid_disp),
    );

    let samples = ((len / 14.0).ceil() as usize).clamp(6, 24);
    let mut out = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let t = (i as f32) / (samples as f32);
        let inv = 1.0 - t;
        let x = inv * inv * inv * p0.x
            + 3.0 * inv * inv * t * p1.x
            + 3.0 * inv * t * t * p2.x
            + t * t * t * p3.x;
        let y = inv * inv * inv * p0.y
            + 3.0 * inv * inv * t * p1.y
            + 3.0 * inv * t * t * p2.y
            + t * t * t * p3.y;
        out.push(Pos2::new(x, y));
    }
    out
}

fn push_styled_polyline(
    geom: &mut SketchGeometry,
    pts: &[Pos2],
    style: StrokeStyle,
    stroke_width: f32,
) {
    match style {
        StrokeStyle::Solid => geom.outline_strokes.push(pts.to_vec()),
        StrokeStyle::Dashed => {
            let dash = (stroke_width * 4.5).max(8.0);
            let gap = (stroke_width * 3.0).max(6.0);
            geom.outline_strokes.extend(dash_polyline(pts, dash, gap));
        }
        StrokeStyle::Dotted => {
            let dash = (stroke_width * 1.1).max(2.0);
            let gap = (stroke_width * 2.8).max(5.5);
            geom.outline_strokes.extend(dash_polyline(pts, dash, gap));
        }
    }
}

fn dash_polyline(pts: &[Pos2], dash_len: f32, gap_len: f32) -> Vec<Vec<Pos2>> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current: Vec<Pos2> = Vec::new();
    let mut drawing = true;
    let mut remaining = dash_len;

    for seg in pts.windows(2) {
        let mut a = seg[0];
        let b = seg[1];
        let mut seg_len = a.distance(b);
        if seg_len < 1e-4 {
            continue;
        }
        let dir = (b - a) / seg_len;
        while seg_len > 1e-4 {
            if drawing && current.is_empty() {
                current.push(a);
            }
            if seg_len >= remaining {
                let next = a + dir * remaining;
                if drawing {
                    current.push(next);
                    if current.len() >= 2 {
                        out.push(std::mem::take(&mut current));
                    }
                }
                a = next;
                seg_len -= remaining;
                drawing = !drawing;
                remaining = if drawing { dash_len } else { gap_len };
            } else {
                if drawing {
                    current.push(b);
                }
                remaining -= seg_len;
                seg_len = 0.0;
            }
        }
    }
    if current.len() >= 2 {
        out.push(current);
    }
    out
}

fn add_arrowhead(
    geom: &mut SketchGeometry,
    from: Pos2,
    tip: Pos2,
    kind: Arrowhead,
    stroke_width: f32,
    roughness: f32,
    rng: &mut RoughRng,
) {
    if kind == Arrowhead::None {
        return;
    }
    let dir = tip - from;
    let len = dir.length();
    if len < 1.0 {
        return;
    }
    let u = dir / len;
    let perp = Vec2::new(-u.y, u.x);
    let size = (12.0 + stroke_width * 2.5).min(len * 0.65).max(8.0);

    match kind {
        Arrowhead::None => {}
        Arrowhead::Arrow => {
            let left = tip - u * size + perp * (size * 0.48);
            let right = tip - u * size - perp * (size * 0.48);
            add_rough_segment(geom, tip, left, roughness * 0.7, StrokeStyle::Solid, stroke_width, rng);
            add_rough_segment(geom, tip, right, roughness * 0.7, StrokeStyle::Solid, stroke_width, rng);
        }
        Arrowhead::Triangle => {
            let left = tip - u * size + perp * (size * 0.45);
            let right = tip - u * size - perp * (size * 0.45);
            let tri = vec![tip, left, right];
            geom.accent_fills.push(tri.clone());
            add_closed_outline(geom, &tri, roughness * 0.6, StrokeStyle::Solid, stroke_width, rng);
        }
        Arrowhead::Bar => {
            let a = tip + perp * (size * 0.55);
            let b = tip - perp * (size * 0.55);
            add_rough_segment(geom, a, b, roughness * 0.6, StrokeStyle::Solid, stroke_width, rng);
        }
        Arrowhead::Dot => {
            let r = (size * 0.32).max(3.5);
            let poly = ellipse_polygon(tip, r, r, 16);
            geom.accent_fills.push(poly);
        }
    }
}
