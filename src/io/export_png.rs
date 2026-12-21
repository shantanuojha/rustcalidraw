use std::path::Path;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use egui::Pos2;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::engine::rough::build_element_geometry;
use crate::model::{rotate_point, ColorRgba, ElementKind, Scene, TextAlign};
use crate::ui::theme::resolve_canvas_background;

const HAND_FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/PatrickHand-Regular.ttf");

pub fn scene_to_png_bytes(scene: &Scene, dark_mode: bool, scale: f32) -> Result<Vec<u8>, String> {
    let padding = 36.0;
    let bounds = scene
        .content_bounds()
        .unwrap_or_else(|| egui::Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(640.0, 420.0)));
    let min_x = bounds.min.x - padding;
    let min_y = bounds.min.y - padding;
    let world_w = (bounds.width() + padding * 2.0).max(120.0);
    let world_h = (bounds.height() + padding * 2.0).max(120.0);

    let px_w = ((world_w * scale).ceil() as u32).clamp(64, 8192);
    let px_h = ((world_h * scale).ceil() as u32).clamp(64, 8192);

    let mut pixmap = Pixmap::new(px_w, px_h).ok_or("Failed to allocate PNG pixmap")?;

    let bg = resolve_canvas_background(scene.view_background, dark_mode);
    pixmap.fill(Color::from_rgba8(bg.r, bg.g, bg.b, bg.a));

    let font = FontRef::try_from_slice(HAND_FONT_BYTES).ok();

    for el in &scene.elements {
        let geom = build_element_geometry(el);
        let stroke_rgba = el.stroke_color.adapted_for_theme(dark_mode);
        let fill_rgba = el.background_color.adapted_for_theme(dark_mode);
        let center = el.center();
        let angle = el.angle;

        let map_pt = |p: Pos2| -> (f32, f32) {
            let w = if angle.abs() < 1e-4 {
                p
            } else {
                rotate_point(p, center, angle)
            };
            ((w.x - min_x) * scale, (w.y - min_y) * scale)
        };

        // Solid fills
        if !el.background_color.is_transparent() {
            let mut fill_paint = Paint::default();
            fill_paint.set_color(to_skia_color(fill_rgba, el.opacity));
            fill_paint.anti_alias = true;

            for poly in &geom.solid_fills {
                if let Some(path) = build_polygon_path(poly, &map_pt) {
                    pixmap.fill_path(&path, &fill_paint, FillRule::Winding, Transform::identity(), None);
                }
            }

            // Hachure strokes
            let mut h_stroke = Stroke::default();
            h_stroke.width = (el.stroke_width * 0.65 * scale).max(1.0);
            h_stroke.line_cap = LineCap::Round;
            h_stroke.line_join = LineJoin::Round;
            for line in &geom.hachure_strokes {
                if let Some(path) = build_polyline_path(line, &map_pt) {
                    pixmap.stroke_path(&path, &fill_paint, &h_stroke, Transform::identity(), None);
                }
            }
        }

        let mut stroke_paint = Paint::default();
        stroke_paint.set_color(to_skia_color(stroke_rgba, el.opacity));
        stroke_paint.anti_alias = true;

        for poly in &geom.accent_fills {
            if let Some(path) = build_polygon_path(poly, &map_pt) {
                pixmap.fill_path(&path, &stroke_paint, FillRule::Winding, Transform::identity(), None);
            }
        }

        let mut stroke = Stroke::default();
        stroke.width = (el.stroke_width * scale).max(1.2);
        stroke.line_cap = LineCap::Round;
        stroke.line_join = LineJoin::Round;

        for line in &geom.outline_strokes {
            if let Some(path) = build_polyline_path(line, &map_pt) {
                pixmap.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
            }
        }

        // Rasterize label / standalone text with ab_glyph
        if !el.label.is_empty() {
            if let Some(ref f) = font {
                let rect = el.local_rect();
                let anchor_world = match el.kind {
                    ElementKind::Text => match el.text_align {
                        TextAlign::Left => rect.left_top(),
                        TextAlign::Center => Pos2::new(rect.center().x, rect.top()),
                        TextAlign::Right => rect.right_top(),
                    },
                    ElementKind::Stencil { stencil } => el.local_to_world(stencil.label_anchor_pos(rect)),
                    _ => center,
                };
                let (ax, ay) = (
                    (anchor_world.x - min_x) * scale,
                    (anchor_world.y - min_y) * scale,
                );
                let align = match el.kind {
                    ElementKind::Text => el.text_align,
                    _ => TextAlign::Center,
                };
                let center_v = !matches!(el.kind, ElementKind::Text);
                draw_text_to_pixmap(
                    &mut pixmap,
                    f,
                    &el.label,
                    ax,
                    ay,
                    el.font_size * scale,
                    align,
                    center_v,
                    stroke_rgba,
                    el.opacity,
                );
            }
        }
    }

    pixmap.encode_png().map_err(|e| e.to_string())
}

pub fn export_scene_to_png_file(
    path: &Path,
    scene: &Scene,
    dark_mode: bool,
    scale: f32,
) -> Result<(), String> {
    let bytes = scene_to_png_bytes(scene, dark_mode, scale)?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn to_skia_color(c: ColorRgba, opacity: f32) -> Color {
    let a = ((c.a as f32) * opacity.clamp(0.0, 1.0)).round() as u8;
    Color::from_rgba8(c.r, c.g, c.b, a)
}

fn build_polygon_path<F: Fn(Pos2) -> (f32, f32)>(pts: &[Pos2], map: &F) -> Option<tiny_skia::Path> {
    if pts.len() < 3 {
        return None;
    }
    let mut pb = PathBuilder::new();
    let (x0, y0) = map(pts[0]);
    pb.move_to(x0, y0);
    for &p in &pts[1..] {
        let (x, y) = map(p);
        pb.line_to(x, y);
    }
    pb.close();
    pb.finish()
}

fn build_polyline_path<F: Fn(Pos2) -> (f32, f32)>(pts: &[Pos2], map: &F) -> Option<tiny_skia::Path> {
    if pts.len() < 2 {
        return None;
    }
    let mut pb = PathBuilder::new();
    let (x0, y0) = map(pts[0]);
    pb.move_to(x0, y0);
    for &p in &pts[1..] {
        let (x, y) = map(p);
        pb.line_to(x, y);
    }
    pb.finish()
}

#[allow(clippy::too_many_arguments)]
fn draw_text_to_pixmap(
    pixmap: &mut Pixmap,
    font: &FontRef<'_>,
    text: &str,
    anchor_x: f32,
    anchor_y: f32,
    font_px: f32,
    align: TextAlign,
    center_vertical: bool,
    color: ColorRgba,
    opacity: f32,
) {
    let scale = PxScale::from(font_px.max(8.0));
    let scaled = font.as_scaled(scale);
    let line_height = font_px * 1.28;
    let lines: Vec<&str> = text.split('\n').collect();
    let total_h = lines.len() as f32 * line_height;
    let start_y = if center_vertical {
        anchor_y - total_h * 0.5 + scaled.ascent()
    } else {
        anchor_y + scaled.ascent()
    };

    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();
    let base_alpha = (color.a as f32 / 255.0) * opacity.clamp(0.0, 1.0);

    for (line_idx, line) in lines.iter().enumerate() {
        // Measure line width
        let mut line_w = 0.0;
        let mut prev_gid = None;
        for ch in line.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(pg) = prev_gid {
                line_w += scaled.kern(pg, gid);
            }
            line_w += scaled.h_advance(gid);
            prev_gid = Some(gid);
        }

        let mut pen_x = match align {
            TextAlign::Left => anchor_x,
            TextAlign::Center => anchor_x - line_w * 0.5,
            TextAlign::Right => anchor_x - line_w,
        };
        let baseline_y = start_y + line_idx as f32 * line_height;
        prev_gid = None;

        for ch in line.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(pg) = prev_gid {
                pen_x += scaled.kern(pg, gid);
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bb = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = bb.min.x as i32 + gx as i32;
                    let py = bb.min.y as i32 + gy as i32;
                    if px >= 0 && py >= 0 && px < pw && py < ph {
                        let a = (cov * base_alpha).clamp(0.0, 1.0);
                        if a <= 0.004 {
                            return;
                        }
                        let idx = ((py * pw + px) * 4) as usize;
                        // Premultiplied alpha blend over pixmap RGBA
                        let inv_a = 1.0 - a;
                        data[idx] = (color.r as f32 * a + data[idx] as f32 * inv_a).round() as u8;
                        data[idx + 1] =
                            (color.g as f32 * a + data[idx + 1] as f32 * inv_a).round() as u8;
                        data[idx + 2] =
                            (color.b as f32 * a + data[idx + 2] as f32 * inv_a).round() as u8;
                        data[idx + 3] =
                            (255.0 * a + data[idx + 3] as f32 * inv_a).round().min(255.0) as u8;
                    }
                });
            }
            pen_x += scaled.h_advance(gid);
            prev_gid = Some(gid);
        }
    }
}
