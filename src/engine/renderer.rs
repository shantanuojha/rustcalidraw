use std::collections::{HashMap, HashSet};

use egui::epaint::PathShape;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::engine::camera::Camera;
use crate::engine::rough::{build_element_geometry, build_stencil_geometry, RoughRng, SketchGeometry};
use crate::model::{
    rotate_point, ColorRgba, Element, ElementId, ElementKind, FillStyle, GridStyle, Scene,
    SelectionMode, StencilKind, StrokeStyle, TextAlign,
};
use crate::ui::theme::{resolve_canvas_background, ThemePalette};

#[derive(Default)]
pub struct RenderCache {
    entries: HashMap<ElementId, (u64, SketchGeometry)>,
}

impl RenderCache {
    pub fn get_or_build(&mut self, el: &Element) -> &SketchGeometry {
        let needs_rebuild = self
            .entries
            .get(&el.id)
            .is_none_or(|(nonce, _)| *nonce != el.version_nonce);
        if needs_rebuild {
            let geom = build_element_geometry(el);
            self.entries.insert(el.id.clone(), (el.version_nonce, geom));
        }
        &self.entries[&el.id].1
    }

    pub fn prune(&mut self, scene: &Scene) {
        if self.entries.len() > scene.elements.len() + 64 {
            let valid: HashSet<&str> = scene.elements.iter().map(|e| e.id.as_str()).collect();
            self.entries.retain(|k, _| valid.contains(k.as_str()));
        }
    }
}

pub struct RenderOverlayState<'a> {
    pub selected: &'a HashSet<ElementId>,
    pub editing_text_id: Option<&'a str>,
    pub erasing_ids: &'a HashSet<ElementId>,
    pub bind_highlight_id: Option<&'a str>,
    pub marquee_selection: Option<(Rect, SelectionMode)>,
    pub osnap_world: Option<Pos2>,
    pub show_eraser_pickbox: bool,
    pub eraser_hovering_target: bool,
    pub show_connect_ports: bool,
    pub pointer_screen: Option<Pos2>,
    pub dark_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectPortDir {
    Top,
    Right,
    Bottom,
    Left,
}

impl ConnectPortDir {
    pub fn unit_vec(self) -> Vec2 {
        match self {
            ConnectPortDir::Top => Vec2::new(0.0, -1.0),
            ConnectPortDir::Right => Vec2::new(1.0, 0.0),
            ConnectPortDir::Bottom => Vec2::new(0.0, 1.0),
            ConnectPortDir::Left => Vec2::new(-1.0, 0.0),
        }
    }
}

/// Returns the 4 Draw.io-style quick-connect arrow port positions in screen space around a shape.
pub fn quick_connect_ports(el: &Element, camera: &Camera, viewport: Rect) -> [(ConnectPortDir, Pos2); 4] {
    let sr = camera.world_rect_to_screen(el.aabb(), viewport);
    let offset = 18.0;
    [
        (ConnectPortDir::Top, Pos2::new(sr.center().x, sr.top() - offset)),
        (ConnectPortDir::Right, Pos2::new(sr.right() + offset, sr.center().y)),
        (ConnectPortDir::Bottom, Pos2::new(sr.center().x, sr.bottom() + offset)),
        (ConnectPortDir::Left, Pos2::new(sr.left() - offset, sr.center().y)),
    ]
}

/// Hit-tests the 4 quick-connect arrow ports around all visible bindable elements (topmost first).
pub fn hit_test_quick_connect_port(
    scene: &Scene,
    screen_pos: Pos2,
    camera: &Camera,
    viewport: Rect,
) -> Option<(ElementId, ConnectPortDir, Pos2)> {
    for el in scene.elements.iter().rev() {
        if !el.is_bindable_target() {
            continue;
        }
        let sr = camera.world_rect_to_screen(el.aabb(), viewport).expand(36.0);
        if !sr.intersects(viewport) {
            continue;
        }
        for (dir, pos) in quick_connect_ports(el, camera, viewport) {
            if pos.distance(screen_pos) <= 13.0 {
                return Some((el.id.clone(), dir, pos));
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    Rotate,
}

pub fn handle_screen_positions(selection_world: Rect, camera: &Camera, viewport: Rect) -> Vec<(ResizeHandle, Pos2)> {
    let r = camera.world_rect_to_screen(selection_world, viewport).expand(6.0);
    let mut out = vec![
        (ResizeHandle::TopLeft, r.left_top()),
        (ResizeHandle::Top, Pos2::new(r.center().x, r.top())),
        (ResizeHandle::TopRight, r.right_top()),
        (ResizeHandle::Right, Pos2::new(r.right(), r.center().y)),
        (ResizeHandle::BottomRight, r.right_bottom()),
        (ResizeHandle::Bottom, Pos2::new(r.center().x, r.bottom())),
        (ResizeHandle::BottomLeft, r.left_bottom()),
        (ResizeHandle::Left, Pos2::new(r.left(), r.center().y)),
        (ResizeHandle::Rotate, Pos2::new(r.center().x, r.top() - 24.0)),
    ];
    // For tiny shapes, keep handles clean
    let _ = &mut out;
    out
}

pub fn render_canvas(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    scene: &Scene,
    cache: &mut RenderCache,
    overlay: &RenderOverlayState<'_>,
) {
    let palette = ThemePalette::for_mode(overlay.dark_mode);

    // 1. Canvas background
    let bg = resolve_canvas_background(scene.view_background, overlay.dark_mode).to_color32(1.0);
    painter.rect_filled(viewport, 0.0, bg);

    // 2. Canvas Background Pattern (Dots / Grid / Off)
    match scene.grid_style {
        GridStyle::Dots => draw_dot_grid(painter, viewport, camera, scene.grid_size, overlay.dark_mode),
        GridStyle::Lines => draw_line_grid(painter, viewport, camera, scene.grid_size, overlay.dark_mode),
        GridStyle::Off => {}
    }

    // 3. Elements
    for el in &scene.elements {
        let world_aabb = el.aabb();
        let screen_aabb = camera.world_rect_to_screen(world_aabb, viewport).expand(60.0);
        if !screen_aabb.intersects(viewport) {
            continue;
        }
        let geom = cache.get_or_build(el);
        let is_erasing = overlay.erasing_ids.contains(&el.id);
        let hide_text = overlay.editing_text_id == Some(el.id.as_str());
        draw_element(
            painter,
            viewport,
            camera,
            el,
            geom,
            overlay.dark_mode,
            is_erasing,
            hide_text,
        );
    }

    // 4. Smart arrow binding target highlight
    if let Some(target_id) = overlay.bind_highlight_id {
        if let Some(target) = scene.get(target_id) {
            let sr = camera.world_rect_to_screen(target.aabb(), viewport).expand(8.0);
            painter.rect_stroke(
                sr,
                8.0,
                Stroke::new(2.5, palette.accent),
                StrokeKind::Outside,
            );
            painter.rect_filled(sr, 8.0, palette.accent_fill_subtle);
        }
    }

    // 5. Selection bounding box & resize/rotate handles
    if !overlay.selected.is_empty() {
        draw_selection_gizmo(painter, viewport, camera, scene, overlay.selected, &palette);
    }

    // 5b. Draw.io-style quick-connect arrows around boxes/circles/stencils when Ctrl is active
    if overlay.show_connect_ports {
        draw_quick_connect_ports(
            painter,
            viewport,
            camera,
            scene,
            overlay.pointer_screen,
            &palette,
        );
    }

    // 6. AutoCAD Directional Selection Box (Left→Right = Blue Solid Window, Right→Left = Green Dashed Crossing)
    if let Some((marquee_world, mode)) = overlay.marquee_selection {
        draw_directional_marquee(painter, viewport, camera, marquee_world, mode);
    }

    // 7. AutoCAD Endpoint OSNAP green square indicator
    if let Some(snap_world) = overlay.osnap_world {
        let sp = camera.world_to_screen(snap_world, viewport);
        let snap_rect = Rect::from_center_size(sp, Vec2::splat(10.0));
        painter.rect_stroke(
            snap_rect,
            1.0,
            Stroke::new(1.8, Color32::from_rgb(34, 197, 94)),
            StrokeKind::Middle,
        );
    }

    // 8. AutoCAD Eraser Pickbox square cursor (`□`)
    if overlay.show_eraser_pickbox {
        if let Some(pos) = overlay.pointer_screen {
            if viewport.contains(pos) {
                draw_autocad_pickbox(
                    painter,
                    pos,
                    overlay.eraser_hovering_target,
                    overlay.dark_mode,
                );
            }
        }
    }

    cache.prune(scene);
}

/// Draws crisp, properly circular anti-aliased dots using egui's feathered circle renderer.
fn draw_dot_grid(painter: &Painter, viewport: Rect, camera: &Camera, grid_size: f32, dark_mode: bool) {
    let mut step = grid_size.max(16.0);
    while step * camera.zoom < 22.0 {
        step *= 2.0;
    }

    let world_min = camera.screen_to_world(viewport.min, viewport);
    let world_max = camera.screen_to_world(viewport.max, viewport);

    let start_x = (world_min.x / step).floor() as i32;
    let end_x = (world_max.x / step).ceil() as i32;
    let start_y = (world_min.y / step).floor() as i32;
    let end_y = (world_max.y / step).ceil() as i32;

    let count_x = (end_x - start_x).clamp(0, 120);
    let count_y = (end_y - start_y).clamp(0, 90);
    let total_dots = (count_x as usize + 1) * (count_y as usize + 1);
    if total_dots == 0 || total_dots > 9_000 {
        return;
    }

    let dot_color = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        Color32::from_rgba_unmultiplied(115, 120, 140, 70)
    };
    let radius = (1.25 * camera.zoom.sqrt()).clamp(1.0, 1.75);

    let xs: Vec<f32> = (start_x..=(start_x + count_x))
        .map(|ix| camera.world_to_screen(Pos2::new(ix as f32 * step, 0.0), viewport).x)
        .collect();

    let mut shapes = Vec::with_capacity(total_dots);
    for iy in start_y..=(start_y + count_y) {
        let sy = camera.world_to_screen(Pos2::new(0.0, iy as f32 * step), viewport).y;
        for &sx in &xs {
            shapes.push(Shape::circle_filled(Pos2::new(sx, sy), radius, dot_color));
        }
    }
    painter.extend(shapes);
}

fn draw_line_grid(painter: &Painter, viewport: Rect, camera: &Camera, grid_size: f32, dark_mode: bool) {
    let mut step = grid_size.max(12.0);
    while step * camera.zoom < 18.0 {
        step *= 2.0;
    }

    let world_min = camera.screen_to_world(viewport.min, viewport);
    let world_max = camera.screen_to_world(viewport.max, viewport);

    let start_x = (world_min.x / step).floor() as i32;
    let end_x = (world_max.x / step).ceil() as i32;
    let start_y = (world_min.y / step).floor() as i32;
    let end_y = (world_max.y / step).ceil() as i32;

    let major_color = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else {
        Color32::from_rgba_unmultiplied(140, 145, 165, 58)
    };
    let minor_color = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 11)
    } else {
        Color32::from_rgba_unmultiplied(175, 180, 198, 40)
    };

    let count_x = (end_x - start_x).clamp(0, 200);
    let count_y = (end_y - start_y).clamp(0, 200);
    for ix in start_x..=(start_x + count_x) {
        let sx = camera.world_to_screen(Pos2::new(ix as f32 * step, 0.0), viewport).x;
        let stroke = if ix.rem_euclid(5) == 0 {
            Stroke::new(1.0, major_color)
        } else {
            Stroke::new(0.75, minor_color)
        };
        painter.line_segment(
            [Pos2::new(sx, viewport.top()), Pos2::new(sx, viewport.bottom())],
            stroke,
        );
    }
    for iy in start_y..=(start_y + count_y) {
        let sy = camera.world_to_screen(Pos2::new(0.0, iy as f32 * step), viewport).y;
        let stroke = if iy.rem_euclid(5) == 0 {
            Stroke::new(1.0, major_color)
        } else {
            Stroke::new(0.75, minor_color)
        };
        painter.line_segment(
            [Pos2::new(viewport.left(), sy), Pos2::new(viewport.right(), sy)],
            stroke,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_element(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    el: &Element,
    geom: &SketchGeometry,
    dark_mode: bool,
    is_erasing: bool,
    hide_text: bool,
) {
    let opacity = if is_erasing { el.opacity * 0.35 } else { el.opacity };
    let stroke_col = if is_erasing {
        Color32::from_rgba_unmultiplied(239, 68, 68, (220.0 * el.opacity) as u8)
    } else {
        el.stroke_color.adapted_for_theme(dark_mode).to_color32(opacity)
    };
    let fill_col = el
        .background_color
        .adapted_for_theme(dark_mode)
        .to_color32(opacity);
    let center = el.center();
    let angle = el.angle;

    let map_pt = |p: Pos2| -> Pos2 {
        let w = if angle.abs() < 1e-4 {
            p
        } else {
            rotate_point(p, center, angle)
        };
        camera.world_to_screen(w, viewport)
    };

    // Solid fills
    if !el.background_color.is_transparent() {
        for poly in &geom.solid_fills {
            if poly.len() >= 3 {
                let pts: Vec<Pos2> = poly.iter().map(|&p| map_pt(p)).collect();
                paint_filled_polygon(painter, &pts, fill_col);
            }
        }
        // Hachure / Cross-hatch fill strokes
        let h_width = (el.stroke_width * 0.65 * camera.zoom).max(0.9);
        for line in &geom.hachure_strokes {
            if line.len() >= 2 {
                let pts: Vec<Pos2> = line.iter().map(|&p| map_pt(p)).collect();
                painter.add(Shape::line(pts, Stroke::new(h_width, fill_col)));
            }
        }
    }

    // Accent solid fills (e.g., filled arrowheads)
    for poly in &geom.accent_fills {
        if poly.len() >= 3 {
            let pts: Vec<Pos2> = poly.iter().map(|&p| map_pt(p)).collect();
            paint_filled_polygon(painter, &pts, stroke_col);
        }
    }

    // Outline strokes
    let s_width = (el.stroke_width * camera.zoom).max(1.0);
    for line in &geom.outline_strokes {
        if line.len() >= 2 {
            let pts: Vec<Pos2> = line.iter().map(|&p| map_pt(p)).collect();
            painter.add(Shape::line(pts, Stroke::new(s_width, stroke_col)));
        }
    }

    // Text / Bound label
    if !hide_text && !el.label.is_empty() {
        draw_element_text(painter, viewport, camera, el, stroke_col);
    }
}

fn draw_element_text(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    el: &Element,
    color: Color32,
) {
    let font_px = (el.font_size * camera.zoom).clamp(6.0, 220.0);
    let font_id = FontId::new(font_px, el.font_family.egui_family());
    let rect = el.local_rect();

    let (anchor_world, align) = match el.kind {
        ElementKind::Text => match el.text_align {
            TextAlign::Left => (rect.left_top(), Align2::LEFT_TOP),
            TextAlign::Center => (Pos2::new(rect.center().x, rect.top()), Align2::CENTER_TOP),
            TextAlign::Right => (rect.right_top(), Align2::RIGHT_TOP),
        },
        ElementKind::Stencil { stencil } => {
            let p = stencil.label_anchor_pos(rect);
            (el.local_to_world(p), Align2::CENTER_CENTER)
        }
        _ => (el.center(), Align2::CENTER_CENTER),
    };

    let screen_pos = camera.world_to_screen(anchor_world, viewport);
    let lines: Vec<&str> = el.label.split('\n').collect();
    let line_height = font_px * 1.28;
    let total_h = line_height * (lines.len() as f32);

    let start_y = match align {
        Align2::CENTER_CENTER => screen_pos.y - total_h * 0.5 + line_height * 0.5,
        _ => screen_pos.y,
    };

    let line_align = match el.kind {
        ElementKind::Text => match el.text_align {
            TextAlign::Left => Align2::LEFT_TOP,
            TextAlign::Center => Align2::CENTER_TOP,
            TextAlign::Right => Align2::RIGHT_TOP,
        },
        _ => Align2::CENTER_CENTER,
    };

    for (idx, line) in lines.iter().enumerate() {
        let pos = Pos2::new(screen_pos.x, start_y + idx as f32 * line_height);
        painter.text(pos, line_align, *line, font_id.clone(), color);
    }
}

fn draw_selection_gizmo(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    scene: &Scene,
    selected: &HashSet<ElementId>,
    palette: &ThemePalette,
) {
    let Some(world_bounds) = scene.selection_bounds(selected) else {
        return;
    };
    let accent = palette.accent;
    let handle_fill = palette.handle_fill;

    // Individual subtle outlines for multi-selection
    if selected.len() > 1 {
        for id in selected {
            if let Some(el) = scene.get(id) {
                let sr = camera.world_rect_to_screen(el.aabb(), viewport).expand(3.0);
                painter.rect_stroke(
                    sr,
                    2.0,
                    Stroke::new(1.0, palette.accent_stroke_subtle),
                    StrokeKind::Outside,
                );
            }
        }
    }

    let box_rect = camera.world_rect_to_screen(world_bounds, viewport).expand(6.0);
    painter.rect_stroke(box_rect, 2.0, Stroke::new(1.25, accent), StrokeKind::Outside);

    let handles = handle_screen_positions(world_bounds, camera, viewport);
    // Rotation stem
    if selected.len() == 1 {
        let top_mid = Pos2::new(box_rect.center().x, box_rect.top());
        let rot_pos = Pos2::new(box_rect.center().x, box_rect.top() - 24.0);
        painter.line_segment([top_mid, rot_pos], Stroke::new(1.25, accent));
        painter.circle(rot_pos, 5.0, handle_fill, Stroke::new(1.5, accent));
    }

    for (kind, pos) in handles {
        if kind == ResizeHandle::Rotate {
            continue;
        }
        let hr = Rect::from_center_size(pos, Vec2::splat(8.0));
        painter.rect_filled(hr, 2.0, handle_fill);
        painter.rect_stroke(hr, 2.0, Stroke::new(1.5, accent), StrokeKind::Inside);
    }
}

fn draw_quick_connect_ports(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    scene: &Scene,
    pointer_screen: Option<Pos2>,
    palette: &ThemePalette,
) {
    let mut drawn = 0usize;
    for el in scene.elements.iter().rev() {
        if !el.is_bindable_target() {
            continue;
        }
        let sr = camera.world_rect_to_screen(el.aabb(), viewport);
        if sr.width() < 16.0 && sr.height() < 16.0 {
            continue;
        }
        if !sr.expand(32.0).intersects(viewport) {
            continue;
        }
        drawn += 1;
        if drawn > 48 {
            break;
        }

        for (dir, pos) in quick_connect_ports(el, camera, viewport) {
            let hovered = pointer_screen.is_some_and(|p| p.distance(pos) <= 13.0);
            let r = if hovered { 11.0 } else { 9.5 };
            let fill = if hovered {
                palette.accent
            } else {
                palette.active_bg
            };
            let arrow_col = if hovered {
                Color32::WHITE
            } else {
                palette.accent
            };

            painter.circle_filled(pos, r, fill);
            painter.circle_stroke(pos, r, Stroke::new(1.4, palette.accent));

            // Pointing triangle arrow facing outward
            let u = dir.unit_vec();
            let perp = Vec2::new(-u.y, u.x);
            let tip = pos + u * 4.6;
            let back = pos - u * 3.0;
            let tri = vec![tip, back + perp * 4.0, back - perp * 4.0];
            paint_filled_polygon(painter, &tri, arrow_col);
        }
    }
}

fn draw_directional_marquee(
    painter: &Painter,
    viewport: Rect,
    camera: &Camera,
    marquee_world: Rect,
    mode: SelectionMode,
) {
    let sr = camera.world_rect_to_screen(marquee_world, viewport);
    match mode {
        SelectionMode::Window => {
            // AutoCAD Left → Right: Translucent Blue + Solid border (enclosed only)
            let blue = Color32::from_rgb(59, 130, 246);
            painter.rect_filled(sr, 1.0, Color32::from_rgba_unmultiplied(59, 130, 246, 36));
            painter.rect_stroke(sr, 1.0, Stroke::new(1.4, blue), StrokeKind::Inside);
            if sr.width() > 36.0 && sr.height() > 18.0 {
                painter.text(
                    Pos2::new(sr.left() + 6.0, sr.top() + 4.0),
                    Align2::LEFT_TOP,
                    "Window (Inside)",
                    FontId::proportional(10.0),
                    blue,
                );
            }
        }
        SelectionMode::Crossing => {
            // AutoCAD Right → Left: Translucent Green + Dashed border (touching anything)
            let green = Color32::from_rgb(34, 197, 94);
            painter.rect_filled(sr, 1.0, Color32::from_rgba_unmultiplied(34, 197, 94, 38));
            draw_dashed_rect(painter, sr, Stroke::new(1.5, green), 6.0, 4.0);
            if sr.width() > 42.0 && sr.height() > 18.0 {
                painter.text(
                    Pos2::new(sr.left() + 6.0, sr.top() + 4.0),
                    Align2::LEFT_TOP,
                    "Crossing (Touching)",
                    FontId::proportional(10.0),
                    green,
                );
            }
        }
    }
}

fn draw_dashed_rect(painter: &Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in edges {
        let total = a.distance(b);
        if total < 1.0 {
            continue;
        }
        let dir = (b - a) / total;
        let mut t = 0.0;
        while t < total {
            let end = (t + dash).min(total);
            painter.line_segment([a + dir * t, a + dir * end], stroke);
            t += dash + gap;
        }
    }
}

fn draw_autocad_pickbox(painter: &Painter, center: Pos2, hovering_target: bool, dark_mode: bool) {
    let box_rect = Rect::from_center_size(center, Vec2::splat(14.0));
    let halo = if dark_mode {
        Color32::from_rgba_unmultiplied(0, 0, 0, 175)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
    };
    let fg = if hovering_target {
        Color32::from_rgb(239, 68, 68)
    } else if dark_mode {
        Color32::from_rgb(240, 242, 248)
    } else {
        Color32::from_rgb(24, 24, 30)
    };

    painter.rect_stroke(box_rect.expand(1.0), 0.5, Stroke::new(1.2, halo), StrokeKind::Middle);
    painter.rect_stroke(box_rect, 0.5, Stroke::new(1.7, fg), StrokeKind::Middle);
    if hovering_target {
        painter.rect_filled(
            box_rect.shrink(1.5),
            0.0,
            Color32::from_rgba_unmultiplied(239, 68, 68, 45),
        );
    }
}

/// Renders a crisp miniature hand-drawn thumbnail of a built-in stencil for the Library Sidebar.
pub fn draw_stencil_thumbnail(
    painter: &Painter,
    rect: Rect,
    stencil: StencilKind,
    dark_mode: bool,
) {
    let meta = stencil.meta();
    let aspect = meta.default_width / meta.default_height.max(1.0);
    let inner = rect.shrink(6.0);
    let (w, h) = if inner.width() / inner.height().max(1.0) > aspect {
        (inner.height() * aspect, inner.height())
    } else {
        (inner.width(), inner.width() / aspect)
    };
    let target = Rect::from_center_size(inner.center(), Vec2::new(w, h));

    let mut geom = SketchGeometry::default();
    let mut rng = RoughRng::new((stencil as u32 + 1) * 7919);
    let fill_rgba = meta.default_fill.unwrap_or(ColorRgba::TRANSPARENT);
    build_stencil_geometry(
        &mut geom,
        stencil,
        target,
        !fill_rgba.is_transparent(),
        FillStyle::Solid,
        StrokeStyle::Solid,
        1.4,
        0.55,
        &mut rng,
    );

    let stroke_col = ColorRgba::BLACK.adapted_for_theme(dark_mode).to_color32(1.0);
    let fill_col = fill_rgba.adapted_for_theme(dark_mode).to_color32(0.92);

    for poly in &geom.solid_fills {
        if poly.len() >= 3 {
            paint_filled_polygon(painter, poly, fill_col);
        }
    }
    for line in &geom.outline_strokes {
        if line.len() >= 2 {
            painter.add(Shape::line(line.clone(), Stroke::new(1.35, stroke_col)));
        }
    }
}

/// Fills arbitrary simple polygons (including concave shapes like Cloud and Callout)
/// using ear-clipping triangulation into an `egui::Mesh`.
pub fn paint_filled_polygon(painter: &Painter, pts: &[Pos2], color: Color32) {
    if pts.len() < 3 || color == Color32::TRANSPARENT {
        return;
    }
    if pts.len() == 3 {
        painter.add(Shape::Path(PathShape::convex_polygon(
            pts.to_vec(),
            color,
            Stroke::NONE,
        )));
        return;
    }

    let indices = triangulate_polygon(pts);
    if indices.is_empty() {
        painter.add(Shape::Path(PathShape::convex_polygon(
            pts.to_vec(),
            color,
            Stroke::NONE,
        )));
        return;
    }

    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(pts.len());
    for &p in pts {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    mesh.indices = indices;
    painter.add(Shape::mesh(mesh));
}

pub fn triangulate_polygon(pts: &[Pos2]) -> Vec<u32> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }

    // Signed area (in y-down screen space, positive = clockwise)
    let mut area2 = 0.0_f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area2 += a.x * b.y - b.x * a.y;
    }
    let ccw_sign = if area2 >= 0.0 { 1.0 } else { -1.0 };

    let mut remaining: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity((n - 2) * 3);
    let mut guard = 0;

    while remaining.len() > 3 && guard < n * n {
        guard += 1;
        let m = remaining.len();
        let mut ear_found = false;

        for i in 0..m {
            let prev = remaining[(i + m - 1) % m];
            let curr = remaining[i];
            let next = remaining[(i + 1) % m];

            let a = pts[prev];
            let b = pts[curr];
            let c = pts[next];

            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross * ccw_sign <= 1e-4 {
                continue;
            }

            let mut contains_other = false;
            for &idx in &remaining {
                if idx == prev || idx == curr || idx == next {
                    continue;
                }
                if point_in_triangle(pts[idx], a, b, c) {
                    contains_other = true;
                    break;
                }
            }
            if !contains_other {
                out.push(prev as u32);
                out.push(curr as u32);
                out.push(next as u32);
                remaining.remove(i);
                ear_found = true;
                break;
            }
        }

        if !ear_found {
            break;
        }
    }

    if remaining.len() == 3 {
        out.push(remaining[0] as u32);
        out.push(remaining[1] as u32);
        out.push(remaining[2] as u32);
    }
    out
}

fn point_in_triangle(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let cross = |u: Pos2, v: Pos2, w: Pos2| (v.x - u.x) * (w.y - u.y) - (v.y - u.y) * (w.x - u.x);
    let c1 = cross(a, b, p);
    let c2 = cross(b, c, p);
    let c3 = cross(c, a, p);
    let has_neg = (c1 < 0.0) || (c2 < 0.0) || (c3 < 0.0);
    let has_pos = (c1 > 0.0) || (c2 > 0.0) || (c3 > 0.0);
    !(has_neg && has_pos)
}
