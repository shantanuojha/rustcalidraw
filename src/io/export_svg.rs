use std::fmt::Write;
use std::fs;
use std::path::Path;

use egui::Pos2;

use crate::engine::rough::build_element_geometry;
use crate::model::{ElementKind, Scene, TextAlign};
use crate::ui::theme::resolve_canvas_background;

pub fn scene_to_svg(scene: &Scene, dark_mode: bool) -> String {
    let padding = 36.0;
    let bounds = scene
        .content_bounds()
        .unwrap_or_else(|| egui::Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(640.0, 420.0)));
    let min_x = bounds.min.x - padding;
    let min_y = bounds.min.y - padding;
    let width = (bounds.width() + padding * 2.0).max(120.0);
    let height = (bounds.height() + padding * 2.0).max(120.0);

    let bg_hex = resolve_canvas_background(scene.view_background, dark_mode).to_hex();

    let mut out = String::with_capacity(4096);
    let _ = writeln!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{min_x:.1} {min_y:.1} {width:.1} {height:.1}" width="{width:.0}" height="{height:.0}">"##
    );
    let _ = writeln!(
        out,
        r##"  <rect x="{min_x:.1}" y="{min_y:.1}" width="{width:.1}" height="{height:.1}" fill="{bg_hex}" />"##
    );

    for el in &scene.elements {
        let geom = build_element_geometry(el);
        let stroke_hex = el.stroke_color.adapted_for_theme(dark_mode).to_hex();
        let fill_hex = el.background_color.adapted_for_theme(dark_mode).to_hex();
        let center = el.center();
        let deg = el.angle.to_degrees();

        if deg.abs() > 0.05 {
            let _ = writeln!(
                out,
                r##"  <g opacity="{:.2}" transform="rotate({deg:.2} {:.1} {:.1})">"##,
                el.opacity, center.x, center.y
            );
        } else {
            let _ = writeln!(out, r##"  <g opacity="{:.2}">"##, el.opacity);
        }

        if !el.background_color.is_transparent() {
            for poly in &geom.solid_fills {
                let pts = fmt_points(poly);
                let _ = writeln!(out, r##"    <polygon points="{pts}" fill="{fill_hex}" stroke="none" />"##);
            }
            let hw = (el.stroke_width * 0.65).max(1.0);
            for line in &geom.hachure_strokes {
                let pts = fmt_points(line);
                let _ = writeln!(
                    out,
                    r##"    <polyline points="{pts}" fill="none" stroke="{fill_hex}" stroke-width="{hw:.2}" stroke-linecap="round" stroke-linejoin="round" />"##
                );
            }
        }

        for poly in &geom.accent_fills {
            let pts = fmt_points(poly);
            let _ = writeln!(out, r##"    <polygon points="{pts}" fill="{stroke_hex}" stroke="none" />"##);
        }

        for line in &geom.outline_strokes {
            let pts = fmt_points(line);
            let _ = writeln!(
                out,
                r##"    <polyline points="{pts}" fill="none" stroke="{stroke_hex}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round" />"##,
                el.stroke_width
            );
        }

        if !el.label.is_empty() {
            let rect = el.local_rect();
            let (tx, ty, anchor) = match el.kind {
                ElementKind::Text => match el.text_align {
                    TextAlign::Left => (rect.left(), rect.top() + el.font_size, "start"),
                    TextAlign::Center => (rect.center().x, rect.top() + el.font_size, "middle"),
                    TextAlign::Right => (rect.right(), rect.top() + el.font_size, "end"),
                },
                ElementKind::Stencil { stencil } => {
                    let p = stencil.label_anchor_pos(rect);
                    (p.x, p.y, "middle")
                }
                _ => (center.x, center.y, "middle"),
            };

            let lines: Vec<&str> = el.label.split('\n').collect();
            let lh = el.font_size * 1.28;
            let start_y = match el.kind {
                ElementKind::Text => ty,
                _ => ty - ((lines.len() as f32 - 1.0) * lh) * 0.5 + el.font_size * 0.35,
            };
            let font_stack = el.font_family.svg_font_stack();
            for (idx, line) in lines.iter().enumerate() {
                let y = start_y + (idx as f32) * lh;
                let escaped = escape_xml(line);
                let _ = writeln!(
                    out,
                    r##"    <text x="{tx:.1}" y="{y:.1}" fill="{stroke_hex}" font-family="{font_stack}" font-size="{:.1}" text-anchor="{anchor}">{escaped}</text>"##,
                    el.font_size
                );
            }
        }

        let _ = writeln!(out, "  </g>");
    }

    let _ = writeln!(out, "</svg>");
    out
}

pub fn export_scene_to_svg_file(path: &Path, scene: &Scene, dark_mode: bool) -> Result<(), String> {
    let svg = scene_to_svg(scene, dark_mode);
    fs::write(path, svg).map_err(|e| e.to_string())
}

fn fmt_points(pts: &[Pos2]) -> String {
    let mut s = String::with_capacity(pts.len() * 12);
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        let _ = write!(s, "{:.1},{:.1}", p.x, p.y);
    }
    s
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
