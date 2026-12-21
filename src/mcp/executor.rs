use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use base64::Engine;
use egui::{Pos2, Rect, Vec2};
use serde_json::{json, Value};

use crate::engine::camera::Camera;
use crate::io::{export_png, export_svg, project_json};
use crate::mcp::layout::{compute_layout, LayoutMode, LayoutNodeInput};
use crate::model::{
    new_id, stencil_guide, ArrowBinding, Arrowhead, ColorRgba, CustomLibraryItem, EdgeStyle,
    Element, ElementId, ElementKind, ElementStyle, FillStyle, FontFamily, GridStyle, History,
    Scene, SelectionMode, StencilKind, StrokeStyle, TextAlign,
};
use crate::ui::theme::ThemePreference;

#[derive(Debug, Default)]
pub struct McpSideEffects {
    pub set_theme: Option<ThemePreference>,
    pub set_ui_scale: Option<f32>,
    pub set_sidebar_open: Option<bool>,
    pub library_changed: bool,
    pub loaded_dark_override: Option<Option<bool>>,
    pub toast: Option<String>,
    pub launch_gui_requested: bool,
}

pub struct McpContext<'a> {
    pub scene: &'a mut Scene,
    pub history: &'a mut History,
    pub camera: &'a mut Camera,
    pub style: &'a mut ElementStyle,
    pub selected: &'a mut HashSet<ElementId>,
    pub custom_library: &'a mut Vec<CustomLibraryItem>,
    pub viewport: Rect,
    pub dark_mode: bool,
    pub theme_preference: ThemePreference,
    pub ui_scale: f32,
    pub sidebar_open: bool,
    pub is_live_gui: bool,
    pub effects: McpSideEffects,
}

pub enum ToolOutput {
    Json(Value),
    ImagePng { base64_png: String, summary: String },
}

pub fn execute_tool(name: &str, args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    match name {
        "get_scene_state" => tool_get_scene_state(ctx),
        "render_canvas_image" => tool_render_canvas_image(args, ctx),
        "list_stencils" => tool_list_stencils(args, ctx),
        "add_shape" => tool_add_shape(args, ctx),
        "add_stencil" => tool_add_stencil(args, ctx),
        "add_text" => tool_add_text(args, ctx),
        "add_line" => tool_add_line(args, ctx),
        "connect_elements" => tool_connect_elements(args, ctx),
        "add_arrow" => tool_add_arrow(args, ctx),
        "add_freedraw" => tool_add_freedraw(args, ctx),
        "batch_create_diagram" => tool_batch_create_diagram(args, ctx),
        "update_element" => tool_update_element(args, ctx),
        "move_elements" => tool_move_elements(args, ctx),
        "select_elements" => tool_select_elements(args, ctx),
        "delete_elements" => tool_delete_elements(args, ctx),
        "duplicate_elements" => tool_duplicate_elements(args, ctx),
        "group_elements" => tool_group_elements(args, ctx),
        "reorder_layers" => tool_reorder_layers(args, ctx),
        "undo" => tool_undo(args, ctx),
        "redo" => tool_redo(args, ctx),
        "set_camera" => tool_set_camera(args, ctx),
        "set_appearance" => tool_set_appearance(args, ctx),
        "manage_library" => tool_manage_library(args, ctx),
        "clear_canvas" => tool_clear_canvas(ctx),
        "save_project" => tool_save_project(args, ctx),
        "load_project" => tool_load_project(args, ctx),
        "export_svg" => tool_export_svg(args, ctx),
        "export_png" => tool_export_png(args, ctx),
        "launch_gui" => {
            ctx.effects.launch_gui_requested = true;
            Ok(ToolOutput::Json(json!({
                "already_running_in_gui": ctx.is_live_gui,
                "status": if ctx.is_live_gui { "GUI is already active and connected" } else { "Launch requested" }
            })))
        }
        other => Err(format!("Unknown tool: '{other}'")),
    }
}

pub fn read_resource(uri: &str, ctx: &McpContext<'_>) -> Result<(String, String), String> {
    match uri {
        "rustcalidraw://scene/json" => {
            let text = project_json::serialize_scene_json(ctx.scene, ctx.dark_mode)?;
            Ok(("application/json".to_string(), text))
        }
        "rustcalidraw://scene/svg" => {
            let svg = export_svg::scene_to_svg(ctx.scene, ctx.dark_mode);
            Ok(("image/svg+xml".to_string(), svg))
        }
        "rustcalidraw://stencils/catalog" => {
            let catalog = build_stencils_catalog(None, None, ctx.custom_library);
            let text = serde_json::to_string_pretty(&catalog).map_err(|e| e.to_string())?;
            Ok(("application/json".to_string(), text))
        }
        _ => Err(format!("Unknown resource URI: '{uri}'")),
    }
}

fn summarize_element(el: &Element) -> Value {
    let kind_name = match &el.kind {
        ElementKind::Rectangle => "rectangle".to_string(),
        ElementKind::Diamond => "diamond".to_string(),
        ElementKind::Ellipse => "ellipse".to_string(),
        ElementKind::Line { .. } => "line".to_string(),
        ElementKind::Arrow { .. } => "arrow".to_string(),
        ElementKind::Freedraw { .. } => "freedraw".to_string(),
        ElementKind::Text => "text".to_string(),
        ElementKind::Stencil { stencil } => {
            serde_json::to_value(stencil)
                .ok()
                .and_then(|v| v.as_str().map(|s| format!("stencil:{s}")))
                .unwrap_or_else(|| "stencil".to_string())
        }
    };

    let mut obj = json!({
        "id": el.id,
        "kind": kind_name,
        "x": el.x,
        "y": el.y,
        "width": el.width,
        "height": el.height,
        "center": [el.center().x, el.center().y],
        "angle": el.angle,
        "label": el.label,
        "stroke_color": el.stroke_color.to_hex(),
        "background_color": el.background_color.to_hex(),
        "fill_style": el.fill_style,
        "stroke_width": el.stroke_width,
        "stroke_style": el.stroke_style,
        "roughness": el.roughness,
        "opacity": el.opacity,
        "group_ids": el.group_ids,
        "locked": el.locked,
    });

    if let ElementKind::Arrow {
        start_binding,
        end_binding,
        start_arrowhead,
        end_arrowhead,
        ..
    } = &el.kind
    {
        if let Some(map) = obj.as_object_mut() {
            map.insert(
                "start_binding".into(),
                json!(start_binding.as_ref().map(|b| &b.element_id)),
            );
            map.insert(
                "end_binding".into(),
                json!(end_binding.as_ref().map(|b| &b.element_id)),
            );
            map.insert("start_arrowhead".into(), json!(start_arrowhead));
            map.insert("end_arrowhead".into(), json!(end_arrowhead));
        }
    }
    if let Some(pts) = el.points_world() {
        if let Some(map) = obj.as_object_mut() {
            let arr: Vec<[f32; 2]> = pts.into_iter().map(|p| [p.x, p.y]).collect();
            map.insert("points".into(), json!(arr));
        }
    }
    obj
}

fn tool_get_scene_state(ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    let elements: Vec<Value> = ctx.scene.elements.iter().map(summarize_element).collect();
    let selected: Vec<&String> = ctx.selected.iter().collect();
    Ok(ToolOutput::Json(json!({
        "mode": if ctx.is_live_gui { "live_gui" } else { "headless" },
        "element_count": elements.len(),
        "elements": elements,
        "selected_ids": selected,
        "camera": {
            "center": [ctx.camera.center.x, ctx.camera.center.y],
            "zoom": ctx.camera.zoom,
        },
        "appearance": {
            "dark_mode": ctx.dark_mode,
            "theme_preference": ctx.theme_preference,
            "grid_style": ctx.scene.grid_style,
            "grid_size": ctx.scene.grid_size,
            "snap_to_grid": ctx.scene.snap_to_grid,
            "view_background": ctx.scene.view_background.map(|c| c.to_hex()),
            "ui_scale": ctx.ui_scale,
            "sidebar_open": ctx.sidebar_open,
        },
        "history": {
            "can_undo": ctx.history.can_undo(),
            "can_redo": ctx.history.can_redo(),
        }
    })))
}

fn tool_render_canvas_image(args: &Value, ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    let scale = args
        .get("scale")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.5)
        .clamp(0.5, 3.0) as f32;
    let dark = args
        .get("dark_mode")
        .and_then(|v| v.as_bool())
        .unwrap_or(ctx.dark_mode);
    let png_bytes = export_png::scene_to_png_bytes(ctx.scene, dark, scale)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    let summary = format!(
        "Rendered canvas PNG ({} elements, scale={:.1}x, dark_mode={}, {} bytes)",
        ctx.scene.elements.len(),
        scale,
        dark,
        png_bytes.len()
    );
    Ok(ToolOutput::ImagePng {
        base64_png: b64,
        summary,
    })
}

fn build_stencils_catalog(
    category_filter: Option<&str>,
    query_filter: Option<&str>,
    custom_library: &[CustomLibraryItem],
) -> Value {
    let cat_q = category_filter.map(|s| s.trim().to_lowercase());
    let text_q = query_filter.map(|s| s.trim().to_lowercase());

    let mut stencils = Vec::new();
    for &s in StencilKind::ALL {
        let meta = s.meta();
        let guide = stencil_guide(s);
        let id = serde_json::to_value(s)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default();

        if let Some(ref cq) = cat_q {
            if !meta.category.label().to_lowercase().contains(cq) {
                continue;
            }
        }
        if let Some(ref tq) = text_q {
            let hit = id.contains(tq)
                || meta.name.to_lowercase().contains(tq)
                || meta.keywords.iter().any(|k| k.contains(tq));
            if !hit {
                continue;
            }
        }
        stencils.push(json!({
            "stencil": id,
            "name": meta.name,
            "category": meta.category.label(),
            "default_size": [meta.default_width, meta.default_height],
            "keywords": meta.keywords,
            "examples": guide.examples,
            "explanation": guide.explanation,
            "chai_tip": guide.chai_tip,
        }));
    }

    let custom: Vec<Value> = custom_library
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.name,
                "element_count": c.elements.len(),
            })
        })
        .collect();

    json!({
        "builtin_count": stencils.len(),
        "stencils": stencils,
        "custom_library": custom,
    })
}

fn tool_list_stencils(args: &Value, ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    let cat = args.get("category").and_then(|v| v.as_str());
    let q = args.get("query").and_then(|v| v.as_str());
    Ok(ToolOutput::Json(build_stencils_catalog(
        cat,
        q,
        ctx.custom_library,
    )))
}

fn apply_style_overrides(el: &mut Element, args: &Value) {
    if let Some(c) = args
        .get("stroke_color")
        .and_then(|v| v.as_str())
        .and_then(ColorRgba::from_hex)
    {
        el.stroke_color = c;
    }
    if let Some(c) = args
        .get("background_color")
        .and_then(|v| v.as_str())
        .and_then(ColorRgba::from_hex)
    {
        el.background_color = c;
    }
    if let Some(fs) = args.get("fill_style").and_then(|v| v.as_str()) {
        el.fill_style = match fs {
            "solid" => FillStyle::Solid,
            "cross-hatch" => FillStyle::CrossHatch,
            _ => FillStyle::Hachure,
        };
    }
    if let Some(w) = args.get("stroke_width").and_then(|v| v.as_f64()) {
        el.stroke_width = (w as f32).clamp(0.5, 24.0);
    }
    if let Some(ss) = args.get("stroke_style").and_then(|v| v.as_str()) {
        el.stroke_style = match ss {
            "dashed" => StrokeStyle::Dashed,
            "dotted" => StrokeStyle::Dotted,
            _ => StrokeStyle::Solid,
        };
    }
    if let Some(r) = args.get("roughness").and_then(|v| v.as_f64()) {
        el.roughness = (r as f32).clamp(0.0, 2.5);
    }
    if let Some(e) = args.get("edges").and_then(|v| v.as_str()) {
        el.edges = match e {
            "sharp" => EdgeStyle::Sharp,
            _ => EdgeStyle::Rounded,
        };
    }
    if let Some(op) = args.get("opacity").and_then(|v| v.as_f64()) {
        el.opacity = (op as f32).clamp(0.05, 1.0);
    }
    if let Some(ff) = args.get("font_family").and_then(|v| v.as_str()) {
        el.font_family = match ff {
            "normal" => FontFamily::Normal,
            "code" => FontFamily::Code,
            _ => FontFamily::HandDrawn,
        };
    }
    if let Some(fs) = args.get("font_size").and_then(|v| v.as_f64()) {
        el.font_size = (fs as f32).clamp(8.0, 120.0);
    }
    if let Some(al) = args.get("text_align").and_then(|v| v.as_str()) {
        el.text_align = match al {
            "left" => TextAlign::Left,
            "right" => TextAlign::Right,
            _ => TextAlign::Center,
        };
    }
}

fn parse_arrowhead(v: Option<&Value>, default: Arrowhead) -> Arrowhead {
    match v.and_then(|x| x.as_str()) {
        Some("none") => Arrowhead::None,
        Some("arrow") => Arrowhead::Arrow,
        Some("triangle") => Arrowhead::Triangle,
        Some("bar") => Arrowhead::Bar,
        Some("dot") => Arrowhead::Dot,
        _ => default,
    }
}

fn parse_points(v: Option<&Value>) -> Result<Vec<[f32; 2]>, String> {
    let arr = v
        .and_then(|p| p.as_array())
        .ok_or("Missing required array 'points'")?;
    if arr.len() < 2 {
        return Err("'points' must contain at least 2 [x, y] pairs".to_string());
    }
    let mut out = Vec::with_capacity(arr.len());
    for pair in arr {
        let p = pair
            .as_array()
            .ok_or("Each point must be an [x, y] array")?;
        let x = p.first().and_then(|n| n.as_f64()).ok_or("Invalid point x")? as f32;
        let y = p.get(1).and_then(|n| n.as_f64()).ok_or("Invalid point y")? as f32;
        out.push([x, y]);
    }
    Ok(out)
}

fn tool_add_shape(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let shape = args
        .get("shape")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'shape' (rectangle|diamond|ellipse)")?;
    let x = args.get("x").and_then(|v| v.as_f64()).ok_or("Missing 'x'")? as f32;
    let y = args.get("y").and_then(|v| v.as_f64()).ok_or("Missing 'y'")? as f32;
    let width = args.get("width").and_then(|v| v.as_f64()).unwrap_or(150.0) as f32;
    let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(96.0) as f32;

    let kind = match shape {
        "rectangle" => ElementKind::Rectangle,
        "diamond" => ElementKind::Diamond,
        "ellipse" => ElementKind::Ellipse,
        _ => return Err(format!("Unsupported shape '{shape}'")),
    };

    ctx.history.record(ctx.scene.elements.clone());
    let mut el = Element::new(kind, x, y, width.max(8.0), height.max(8.0), ctx.style);
    if let Some(lbl) = args.get("label").and_then(|v| v.as_str()) {
        el.label = lbl.to_string();
    }
    if let Some(ang) = args.get("angle").and_then(|v| v.as_f64()) {
        el.angle = ang as f32;
    }
    apply_style_overrides(&mut el, args);
    el.bump_version();
    let summary = summarize_element(&el);
    let id = ctx.scene.add(el);
    ctx.selected.clear();
    ctx.selected.insert(id.clone());
    ctx.effects.toast = Some(format!("AI added {shape}"));
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_add_stencil(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let stencil_val = args.get("stencil").ok_or("Missing 'stencil'")?;
    let stencil: StencilKind = serde_json::from_value(stencil_val.clone())
        .map_err(|_| format!("Unknown stencil: {stencil_val}"))?;
    let cx = args.get("x").and_then(|v| v.as_f64()).ok_or("Missing 'x'")? as f32;
    let cy = args.get("y").and_then(|v| v.as_f64()).ok_or("Missing 'y'")? as f32;

    ctx.history.record(ctx.scene.elements.clone());
    let mut el = Element::from_stencil(stencil, Pos2::new(cx, cy), ctx.style);
    if let Some(w) = args.get("width").and_then(|v| v.as_f64()) {
        let nw = (w as f32).max(20.0);
        el.x = cx - nw * 0.5;
        el.width = nw;
    }
    if let Some(h) = args.get("height").and_then(|v| v.as_f64()) {
        let nh = (h as f32).max(20.0);
        el.y = cy - nh * 0.5;
        el.height = nh;
    }
    if let Some(lbl) = args.get("label").and_then(|v| v.as_str()) {
        el.label = lbl.to_string();
    }
    apply_style_overrides(&mut el, args);
    el.bump_version();
    let summary = summarize_element(&el);
    let id = ctx.scene.add(el);
    ctx.selected.clear();
    ctx.selected.insert(id.clone());
    ctx.effects.toast = Some(format!("AI placed {}", stencil.meta().name));
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_add_text(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let text = args
        .get("text")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'text'")?;
    let x = args.get("x").and_then(|v| v.as_f64()).ok_or("Missing 'x'")? as f32;
    let y = args.get("y").and_then(|v| v.as_f64()).ok_or("Missing 'y'")? as f32;

    ctx.history.record(ctx.scene.elements.clone());
    let mut el = Element::new(ElementKind::Text, x, y, 140.0, 28.0, ctx.style);
    el.background_color = ColorRgba::TRANSPARENT;
    el.label = text.to_string();
    apply_style_overrides(&mut el, args);
    let lines = text.split('\n').count().max(1);
    let longest = text.split('\n').map(|l| l.chars().count()).max().unwrap_or(1).max(1);
    el.width = ((longest as f32) * el.font_size * 0.56 + 16.0).max(32.0);
    el.height = ((lines as f32) * el.font_size * 1.28 + 8.0).max(el.font_size * 1.3);
    el.bump_version();
    let summary = summarize_element(&el);
    let id = ctx.scene.add(el);
    ctx.effects.toast = Some("AI added text".to_string());
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_add_line(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let pts = parse_points(args.get("points"))?;
    let p0 = pts[0];
    let rel: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] - p0[0], p[1] - p0[1]]).collect();

    ctx.history.record(ctx.scene.elements.clone());
    let mut el = Element::new(ElementKind::Line { points: rel }, p0[0], p0[1], 1.0, 1.0, ctx.style);
    apply_style_overrides(&mut el, args);
    el.normalize_points_bounds();
    let summary = summarize_element(&el);
    let id = ctx.scene.add(el);
    ctx.effects.toast = Some("AI drew line".to_string());
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn create_bound_arrow(
    scene: &mut Scene,
    style: &ElementStyle,
    from_id: &str,
    to_id: &str,
    args: &Value,
) -> Result<ElementId, String> {
    let src = scene
        .get(from_id)
        .cloned()
        .ok_or_else(|| format!("Source element '{from_id}' not found"))?;
    let dst = scene
        .get(to_id)
        .cloned()
        .ok_or_else(|| format!("Target element '{to_id}' not found"))?;

    let gap = args.get("gap").and_then(|v| v.as_f64()).unwrap_or(3.0) as f32;
    let start_ah = parse_arrowhead(args.get("start_arrowhead"), Arrowhead::None);
    let end_ah = parse_arrowhead(args.get("end_arrowhead"), Arrowhead::Arrow);

    let p0 = src.perimeter_point_toward(dst.center(), gap);
    let p1 = dst.perimeter_point_toward(src.center(), gap);

    let kind = ElementKind::Arrow {
        points: vec![[0.0, 0.0], [p1.x - p0.x, p1.y - p0.y]],
        start_arrowhead: start_ah,
        end_arrowhead: end_ah,
        start_binding: Some(ArrowBinding {
            element_id: from_id.to_string(),
            gap,
        }),
        end_binding: Some(ArrowBinding {
            element_id: to_id.to_string(),
            gap,
        }),
    };
    let mut el = Element::new(kind, p0.x, p0.y, 1.0, 1.0, style);
    apply_style_overrides(&mut el, args);
    el.normalize_points_bounds();
    let id = scene.add(el);
    scene.update_bound_arrows();
    Ok(id)
}

fn tool_connect_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let from_id = args
        .get("from_id")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'from_id'")?;
    let to_id = args
        .get("to_id")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'to_id'")?;

    ctx.history.record(ctx.scene.elements.clone());
    let id = create_bound_arrow(ctx.scene, ctx.style, from_id, to_id, args)?;
    let summary = ctx.scene.get(&id).map(summarize_element);
    ctx.effects.toast = Some("AI connected elements".to_string());
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_add_arrow(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let pts = parse_points(args.get("points"))?;
    let p0 = pts[0];
    let rel: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] - p0[0], p[1] - p0[1]]).collect();
    let start_ah = parse_arrowhead(args.get("start_arrowhead"), Arrowhead::None);
    let end_ah = parse_arrowhead(args.get("end_arrowhead"), Arrowhead::Arrow);
    let start_binding = args
        .get("start_element_id")
        .and_then(|v| v.as_str())
        .map(|id| ArrowBinding {
            element_id: id.to_string(),
            gap: 3.0,
        });
    let end_binding = args
        .get("end_element_id")
        .and_then(|v| v.as_str())
        .map(|id| ArrowBinding {
            element_id: id.to_string(),
            gap: 3.0,
        });

    ctx.history.record(ctx.scene.elements.clone());
    let kind = ElementKind::Arrow {
        points: rel,
        start_arrowhead: start_ah,
        end_arrowhead: end_ah,
        start_binding,
        end_binding,
    };
    let mut el = Element::new(kind, p0[0], p0[1], 1.0, 1.0, ctx.style);
    apply_style_overrides(&mut el, args);
    el.normalize_points_bounds();
    let id = ctx.scene.add(el);
    ctx.scene.update_bound_arrows();
    let summary = ctx.scene.get(&id).map(summarize_element);
    ctx.effects.toast = Some("AI drew arrow".to_string());
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_add_freedraw(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let pts = parse_points(args.get("points"))?;
    let p0 = pts[0];
    let rel: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] - p0[0], p[1] - p0[1]]).collect();

    ctx.history.record(ctx.scene.elements.clone());
    let mut el = Element::new(
        ElementKind::Freedraw { points: rel },
        p0[0],
        p0[1],
        1.0,
        1.0,
        ctx.style,
    );
    apply_style_overrides(&mut el, args);
    el.normalize_points_bounds();
    let summary = summarize_element(&el);
    let id = ctx.scene.add(el);
    ctx.effects.toast = Some("AI drew freehand stroke".to_string());
    Ok(ToolOutput::Json(json!({ "id": id, "element": summary })))
}

fn tool_batch_create_diagram(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let nodes_arr = args
        .get("nodes")
        .and_then(|v| v.as_array())
        .ok_or("Missing required array 'nodes'")?;
    let edges_arr = args
        .get("edges")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let clear_first = args
        .get("clear_first")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let layout_mode = LayoutMode::parse(args.get("layout").and_then(|v| v.as_str()));
    let origin = Pos2::new(
        args.get("origin_x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        args.get("origin_y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
    );
    let spacing_x = args
        .get("spacing_x")
        .and_then(|v| v.as_f64())
        .unwrap_or(240.0) as f32;
    let spacing_y = args
        .get("spacing_y")
        .and_then(|v| v.as_f64())
        .unwrap_or(180.0) as f32;
    let fit_camera = args
        .get("fit_camera")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    // Prepare layout inputs
    let mut layout_nodes = Vec::with_capacity(nodes_arr.len());
    for nd in nodes_arr {
        let ref_id = nd
            .get("ref_id")
            .and_then(|v| v.as_str())
            .ok_or("Each node requires a string 'ref_id'")?
            .to_string();
        let manual_pos = match (
            nd.get("x").and_then(|v| v.as_f64()),
            nd.get("y").and_then(|v| v.as_f64()),
        ) {
            (Some(x), Some(y)) => Some(Pos2::new(x as f32, y as f32)),
            _ => None,
        };
        layout_nodes.push(LayoutNodeInput { ref_id, manual_pos });
    }

    let edge_pairs: Vec<(String, String)> = edges_arr
        .iter()
        .filter_map(|e| {
            let f = e.get("from")?.as_str()?.to_string();
            let t = e.get("to")?.as_str()?.to_string();
            Some((f, t))
        })
        .collect();

    let positions = compute_layout(
        &layout_nodes,
        &edge_pairs,
        layout_mode,
        origin,
        spacing_x,
        spacing_y,
    );

    // Single atomic undo snapshot for the entire diagram
    ctx.history.record(ctx.scene.elements.clone());
    if clear_first {
        ctx.scene.elements.clear();
        ctx.selected.clear();
    }

    let mut ref_to_id: HashMap<String, ElementId> = HashMap::new();
    let mut created_nodes = 0usize;

    for nd in nodes_arr {
        let ref_id = nd.get("ref_id").and_then(|v| v.as_str()).unwrap();
        let center = positions.get(ref_id).copied().unwrap_or(origin);

        let mut el = if let Some(sv) = nd.get("stencil") {
            let stencil: StencilKind = serde_json::from_value(sv.clone())
                .map_err(|_| format!("Unknown stencil '{sv}' on node '{ref_id}'"))?;
            let mut e = Element::from_stencil(stencil, center, ctx.style);
            if let Some(w) = nd.get("width").and_then(|v| v.as_f64()) {
                let nw = (w as f32).max(20.0);
                e.x = center.x - nw * 0.5;
                e.width = nw;
            }
            if let Some(h) = nd.get("height").and_then(|v| v.as_f64()) {
                let nh = (h as f32).max(20.0);
                e.y = center.y - nh * 0.5;
                e.height = nh;
            }
            e
        } else {
            let shape_str = nd.get("shape").and_then(|v| v.as_str()).unwrap_or("rectangle");
            let w = nd.get("width").and_then(|v| v.as_f64()).unwrap_or(150.0) as f32;
            let h = nd.get("height").and_then(|v| v.as_f64()).unwrap_or(90.0) as f32;
            let kind = match shape_str {
                "diamond" => ElementKind::Diamond,
                "ellipse" => ElementKind::Ellipse,
                "text" => ElementKind::Text,
                _ => ElementKind::Rectangle,
            };
            Element::new(kind, center.x - w * 0.5, center.y - h * 0.5, w, h, ctx.style)
        };

        if let Some(lbl) = nd.get("label").and_then(|v| v.as_str()) {
            el.label = lbl.to_string();
        }
        apply_style_overrides(&mut el, nd);
        el.bump_version();
        let id = ctx.scene.add(el);
        ref_to_id.insert(ref_id.to_string(), id);
        created_nodes += 1;
    }

    let mut created_edges = Vec::new();
    for edge in &edges_arr {
        let Some(from_ref) = edge.get("from").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(to_ref) = edge.get("to").and_then(|v| v.as_str()) else {
            continue;
        };
        let from_id = ref_to_id
            .get(from_ref)
            .map(String::as_str)
            .unwrap_or(from_ref);
        let to_id = ref_to_id.get(to_ref).map(String::as_str).unwrap_or(to_ref);

        if let Ok(arrow_id) = create_bound_arrow(ctx.scene, ctx.style, from_id, to_id, edge) {
            // Optional midpoint text annotation near arrow
            if let Some(edge_lbl) = edge.get("label").and_then(|v| v.as_str()) {
                if !edge_lbl.trim().is_empty() {
                    if let Some(pts) = ctx.scene.get(&arrow_id).and_then(|a| a.points_world()) {
                        if pts.len() >= 2 {
                            let mid = Pos2::new(
                                (pts[0].x + pts[1].x) * 0.5,
                                (pts[0].y + pts[1].y) * 0.5 - 16.0,
                            );
                            let mut lbl_el = Element::new(
                                ElementKind::Text,
                                mid.x - 40.0,
                                mid.y - 10.0,
                                80.0,
                                20.0,
                                ctx.style,
                            );
                            lbl_el.background_color = ColorRgba::TRANSPARENT;
                            lbl_el.font_size = 13.5;
                            lbl_el.label = edge_lbl.to_string();
                            lbl_el.bump_version();
                            ctx.scene.add(lbl_el);
                        }
                    }
                }
            }
            created_edges.push(arrow_id);
        }
    }

    ctx.scene.update_bound_arrows();
    if fit_camera {
        if let Some(bounds) = ctx.scene.content_bounds() {
            ctx.camera.fit_rect(bounds, ctx.viewport, 72.0);
        }
    }

    ctx.effects.toast = Some(format!(
        "AI built diagram ({created_nodes} nodes, {} links)",
        created_edges.len()
    ));

    Ok(ToolOutput::Json(json!({
        "created_nodes": created_nodes,
        "created_edges": created_edges.len(),
        "node_ids": ref_to_id,
        "edge_ids": created_edges,
    })))
}

fn tool_update_element(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let ids = extract_id_list(args, ctx.selected)?;
    ctx.history.record(ctx.scene.elements.clone());

    let mut updated = Vec::new();
    for id in &ids {
        if let Some(el) = ctx.scene.get_mut(id) {
            if let Some(x) = args.get("x").and_then(|v| v.as_f64()) {
                el.x = x as f32;
            }
            if let Some(y) = args.get("y").and_then(|v| v.as_f64()) {
                el.y = y as f32;
            }
            if let Some(w) = args.get("width").and_then(|v| v.as_f64()) {
                let new_r = Rect::from_min_size(Pos2::new(el.x, el.y), Vec2::new((w as f32).max(4.0), el.height));
                el.set_rect(new_r);
            }
            if let Some(h) = args.get("height").and_then(|v| v.as_f64()) {
                let new_r = Rect::from_min_size(Pos2::new(el.x, el.y), Vec2::new(el.width, (h as f32).max(4.0)));
                el.set_rect(new_r);
            }
            if let Some(ang) = args.get("angle").and_then(|v| v.as_f64()) {
                el.angle = ang as f32;
            }
            if let Some(lbl) = args.get("label").and_then(|v| v.as_str()) {
                el.label = lbl.to_string();
            }
            if let Some(lk) = args.get("locked").and_then(|v| v.as_bool()) {
                el.locked = lk;
            }
            apply_style_overrides(el, args);
            el.bump_version();
            updated.push(id.clone());
        }
    }
    ctx.scene.update_bound_arrows();
    ctx.effects.toast = Some(format!("AI updated {} element(s)", updated.len()));
    Ok(ToolOutput::Json(json!({ "updated_ids": updated })))
}

fn tool_move_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let ids = extract_id_list(args, ctx.selected)?;
    let dx = args.get("dx").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let dy = args.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let align = args.get("align").and_then(|v| v.as_str());
    let distribute = args.get("distribute").and_then(|v| v.as_str());

    ctx.history.record(ctx.scene.elements.clone());

    if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
        for id in &ids {
            if let Some(el) = ctx.scene.get_mut(id) {
                el.translate(Vec2::new(dx, dy));
            }
        }
    }

    if let Some(al) = align {
        let rects: Vec<(String, Rect)> = ids
            .iter()
            .filter_map(|id| ctx.scene.get(id).map(|e| (id.clone(), e.local_rect())))
            .collect();
        if rects.len() >= 2 {
            let mut union = Rect::NOTHING;
            for (_, r) in &rects {
                union = union.union(*r);
            }
            for (id, r) in rects {
                if let Some(el) = ctx.scene.get_mut(&id) {
                    let delta = match al {
                        "left" => Vec2::new(union.min.x - r.min.x, 0.0),
                        "right" => Vec2::new(union.max.x - r.max.x, 0.0),
                        "center" => Vec2::new(union.center().x - r.center().x, 0.0),
                        "top" => Vec2::new(0.0, union.min.y - r.min.y),
                        "bottom" => Vec2::new(0.0, union.max.y - r.max.y),
                        "middle" => Vec2::new(0.0, union.center().y - r.center().y),
                        _ => Vec2::ZERO,
                    };
                    el.translate(delta);
                }
            }
        }
    }

    if let Some(dist) = distribute {
        let mut items: Vec<(String, Pos2)> = ids
            .iter()
            .filter_map(|id| ctx.scene.get(id).map(|e| (id.clone(), e.center())))
            .collect();
        if items.len() >= 3 {
            match dist {
                "horizontal" => {
                    items.sort_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap_or(std::cmp::Ordering::Equal));
                    let x0 = items.first().unwrap().1.x;
                    let x1 = items.last().unwrap().1.x;
                    let step = (x1 - x0) / ((items.len() - 1) as f32);
                    for (idx, (id, c)) in items.into_iter().enumerate() {
                        let target_x = x0 + idx as f32 * step;
                        if let Some(el) = ctx.scene.get_mut(&id) {
                            el.translate(Vec2::new(target_x - c.x, 0.0));
                        }
                    }
                }
                "vertical" => {
                    items.sort_by(|a, b| a.1.y.partial_cmp(&b.1.y).unwrap_or(std::cmp::Ordering::Equal));
                    let y0 = items.first().unwrap().1.y;
                    let y1 = items.last().unwrap().1.y;
                    let step = (y1 - y0) / ((items.len() - 1) as f32);
                    for (idx, (id, c)) in items.into_iter().enumerate() {
                        let target_y = y0 + idx as f32 * step;
                        if let Some(el) = ctx.scene.get_mut(&id) {
                            el.translate(Vec2::new(0.0, target_y - c.y));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    ctx.scene.update_bound_arrows();
    Ok(ToolOutput::Json(json!({ "moved_ids": ids })))
}

fn parse_pos_pair(v: Option<&Value>) -> Option<Pos2> {
    let arr = v?.as_array()?;
    let x = arr.first()?.as_f64()? as f32;
    let y = arr.get(1)?.as_f64()? as f32;
    Some(Pos2::new(x, y))
}

fn tool_select_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("ids");
    match mode {
        "all" => {
            *ctx.selected = ctx.scene.elements.iter().map(|e| e.id.clone()).collect();
        }
        "none" => {
            ctx.selected.clear();
        }
        "rect" => {
            let start = parse_pos_pair(args.get("start")).ok_or("Missing 'start' [x, y]")?;
            let end = parse_pos_pair(args.get("end")).ok_or("Missing 'end' [x, y]")?;
            let sel_mode = SelectionMode::from_drag(start.x, end.x);
            let rect = Rect::from_two_pos(start, end);
            *ctx.selected = ctx.scene.elements_matching_rect(rect, sel_mode);
            let sel_vec: Vec<&String> = ctx.selected.iter().collect();
            return Ok(ToolOutput::Json(json!({
                "selection_mode": format!("{:?}", sel_mode),
                "selected_ids": sel_vec
            })));
        }
        _ => {
            let ids = args
                .get("ids")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(String::from))
                        .collect::<HashSet<_>>()
                })
                .unwrap_or_default();
            *ctx.selected = ids;
        }
    }
    let sel_vec: Vec<&String> = ctx.selected.iter().collect();
    Ok(ToolOutput::Json(json!({ "selected_ids": sel_vec })))
}

fn tool_delete_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let mut to_remove: HashSet<ElementId> = HashSet::new();
    if let Some(arr) = args.get("ids").and_then(|v| v.as_array()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                to_remove.insert(s.to_string());
            }
        }
    }
    if args
        .get("delete_selected")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        to_remove.extend(ctx.selected.iter().cloned());
    }
    if let (Some(start), Some(end)) = (
        parse_pos_pair(args.get("start")),
        parse_pos_pair(args.get("end")),
    ) {
        let mode = SelectionMode::from_drag(start.x, end.x);
        let rect = Rect::from_two_pos(start, end);
        to_remove.extend(ctx.scene.elements_matching_rect(rect, mode));
    }

    if !to_remove.is_empty() {
        ctx.history.record(ctx.scene.elements.clone());
        ctx.scene.remove_ids(&to_remove);
        for id in &to_remove {
            ctx.selected.remove(id);
        }
        ctx.effects.toast = Some(format!("AI deleted {} element(s)", to_remove.len()));
    }
    Ok(ToolOutput::Json(json!({ "deleted_count": to_remove.len() })))
}

fn tool_duplicate_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let ids = extract_id_list(args, ctx.selected)?;
    let dx = args.get("dx").and_then(|v| v.as_f64()).unwrap_or(32.0) as f32;
    let dy = args.get("dy").and_then(|v| v.as_f64()).unwrap_or(32.0) as f32;
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let src: Vec<Element> = ctx
        .scene
        .elements
        .iter()
        .filter(|e| id_set.contains(e.id.as_str()))
        .cloned()
        .collect();
    if src.is_empty() {
        return Err("No matching elements to duplicate".to_string());
    }
    ctx.history.record(ctx.scene.elements.clone());
    let new_ids = ctx.scene.duplicate_elements(&src, Vec2::new(dx, dy));
    *ctx.selected = new_ids.clone();
    Ok(ToolOutput::Json(json!({ "new_ids": new_ids.into_iter().collect::<Vec<_>>() })))
}

fn tool_group_elements(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let action = args
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'action' (group|ungroup)")?;
    let ids: HashSet<ElementId> = extract_id_list(args, ctx.selected)?.into_iter().collect();
    ctx.history.record(ctx.scene.elements.clone());
    match action {
        "group" => ctx.scene.group_selection(&ids),
        "ungroup" => ctx.scene.ungroup_selection(&ids),
        _ => return Err(format!("Unsupported group action '{action}'")),
    }
    Ok(ToolOutput::Json(json!({ "action": action, "count": ids.len() })))
}

fn tool_reorder_layers(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let op = args
        .get("operation")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'operation'")?;
    let ids: HashSet<ElementId> = extract_id_list(args, ctx.selected)?.into_iter().collect();
    ctx.history.record(ctx.scene.elements.clone());
    match op {
        "bring_to_front" => ctx.scene.bring_to_front(&ids),
        "send_to_back" => ctx.scene.send_to_back(&ids),
        "bring_forward" => ctx.scene.bring_forward(&ids),
        "send_backward" => ctx.scene.send_backward(&ids),
        _ => return Err(format!("Unknown layer operation '{op}'")),
    }
    Ok(ToolOutput::Json(json!({ "operation": op, "count": ids.len() })))
}

fn tool_undo(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let steps = args.get("steps").and_then(|v| v.as_u64()).unwrap_or(1).min(50) as usize;
    let mut done = 0usize;
    for _ in 0..steps {
        if let Some(prev) = ctx.history.undo(ctx.scene.elements.clone()) {
            ctx.scene.elements = prev;
            ctx.selected.clear();
            done += 1;
        } else {
            break;
        }
    }
    Ok(ToolOutput::Json(json!({ "undone_steps": done })))
}

fn tool_redo(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let steps = args.get("steps").and_then(|v| v.as_u64()).unwrap_or(1).min(50) as usize;
    let mut done = 0usize;
    for _ in 0..steps {
        if let Some(next) = ctx.history.redo(ctx.scene.elements.clone()) {
            ctx.scene.elements = next;
            ctx.selected.clear();
            done += 1;
        } else {
            break;
        }
    }
    Ok(ToolOutput::Json(json!({ "redone_steps": done })))
}

fn tool_set_camera(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("set");
    match action {
        "reset" => ctx.camera.reset(),
        "fit" => {
            if let Some(bounds) = ctx.scene.content_bounds() {
                ctx.camera.fit_rect(bounds, ctx.viewport, 64.0);
            }
        }
        _ => {
            if let Some(cx) = args.get("center_x").and_then(|v| v.as_f64()) {
                ctx.camera.center.x = cx as f32;
            }
            if let Some(cy) = args.get("center_y").and_then(|v| v.as_f64()) {
                ctx.camera.center.y = cy as f32;
            }
            if let Some(z) = args.get("zoom").and_then(|v| v.as_f64()) {
                ctx.camera.set_zoom(z as f32);
            }
        }
    }
    Ok(ToolOutput::Json(json!({
        "center": [ctx.camera.center.x, ctx.camera.center.y],
        "zoom": ctx.camera.zoom,
    })))
}

fn tool_set_appearance(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    if let Some(th) = args.get("theme").and_then(|v| v.as_str()) {
        ctx.effects.set_theme = Some(match th {
            "light" => ThemePreference::Light,
            "dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        });
    }
    if let Some(gs) = args.get("grid_style").and_then(|v| v.as_str()) {
        ctx.scene.grid_style = match gs {
            "lines" | "grid" => GridStyle::Lines,
            "off" | "none" => GridStyle::Off,
            _ => GridStyle::Dots,
        };
    }
    if let Some(snap) = args.get("snap_to_grid").and_then(|v| v.as_bool()) {
        ctx.scene.snap_to_grid = snap;
    }
    if let Some(sz) = args.get("grid_size").and_then(|v| v.as_f64()) {
        ctx.scene.grid_size = (sz as f32).clamp(8.0, 128.0);
    }
    if let Some(bg) = args.get("view_background").and_then(|v| v.as_str()) {
        if bg.eq_ignore_ascii_case("default") || bg.is_empty() {
            ctx.scene.view_background = None;
        } else {
            ctx.scene.view_background = ColorRgba::from_hex(bg);
        }
    }
    if let Some(sc) = args.get("ui_scale").and_then(|v| v.as_f64()) {
        ctx.effects.set_ui_scale = Some((sc as f32).clamp(0.9, 2.0));
    }
    if let Some(sb) = args.get("sidebar_open").and_then(|v| v.as_bool()) {
        ctx.effects.set_sidebar_open = Some(sb);
    }
    Ok(ToolOutput::Json(json!({
        "grid_style": ctx.scene.grid_style,
        "snap_to_grid": ctx.scene.snap_to_grid,
        "grid_size": ctx.scene.grid_size,
    })))
}

fn tool_manage_library(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let action = args
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("Missing 'action' (list|save|place|delete)")?;

    match action {
        "list" => {
            let items: Vec<Value> = ctx
                .custom_library
                .iter()
                .map(|c| json!({ "id": c.id, "name": c.name, "element_count": c.elements.len() }))
                .collect();
            Ok(ToolOutput::Json(json!({ "items": items })))
        }
        "save" => {
            let ids: HashSet<ElementId> =
                extract_id_list(args, ctx.selected)?.into_iter().collect();
            let els: Vec<Element> = ctx
                .scene
                .elements
                .iter()
                .filter(|e| ids.contains(&e.id))
                .cloned()
                .collect();
            if els.is_empty() {
                return Err("No elements selected or provided to save".to_string());
            }
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Custom Object")
                .to_string();
            let item_id = new_id();
            ctx.custom_library.push(CustomLibraryItem {
                id: item_id.clone(),
                name: name.clone(),
                elements: els,
            });
            ctx.effects.library_changed = true;
            Ok(ToolOutput::Json(json!({ "id": item_id, "name": name })))
        }
        "place" => {
            let item_id = args.get("item_id").and_then(|v| v.as_str());
            let name = args.get("name").and_then(|v| v.as_str());
            let item = ctx
                .custom_library
                .iter()
                .find(|c| {
                    item_id.is_some_and(|id| c.id == id)
                        || name.is_some_and(|n| c.name.eq_ignore_ascii_case(n))
                })
                .cloned()
                .ok_or("Matching custom library item not found")?;
            let cx = args.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let cy = args.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let mut bounds = Rect::NOTHING;
            for el in &item.elements {
                bounds = bounds.union(el.aabb());
            }
            let offset = Pos2::new(cx, cy) - bounds.center();
            ctx.history.record(ctx.scene.elements.clone());
            let new_ids = ctx.scene.duplicate_elements(&item.elements, offset);
            *ctx.selected = new_ids.clone();
            Ok(ToolOutput::Json(json!({ "placed_ids": new_ids.into_iter().collect::<Vec<_>>() })))
        }
        "delete" => {
            let item_id = args
                .get("item_id")
                .and_then(|v| v.as_str())
                .ok_or("Missing 'item_id'")?;
            let before = ctx.custom_library.len();
            ctx.custom_library.retain(|c| c.id != item_id);
            let removed = ctx.custom_library.len() < before;
            if removed {
                ctx.effects.library_changed = true;
            }
            Ok(ToolOutput::Json(json!({ "removed": removed })))
        }
        _ => Err(format!("Unknown manage_library action '{action}'")),
    }
}

fn tool_clear_canvas(ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let count = ctx.scene.elements.len();
    if count > 0 {
        ctx.history.record(ctx.scene.elements.clone());
        ctx.scene.elements.clear();
        ctx.selected.clear();
        ctx.effects.toast = Some("AI cleared canvas".to_string());
    }
    Ok(ToolOutput::Json(json!({ "cleared_elements": count })))
}

fn tool_save_project(args: &Value, ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    if let Some(path_str) = args.get("path").and_then(|v| v.as_str()) {
        let path = PathBuf::from(path_str);
        project_json::save_scene_to_file(&path, ctx.scene, ctx.dark_mode)?;
        Ok(ToolOutput::Json(json!({ "saved_path": path_str, "element_count": ctx.scene.elements.len() })))
    } else {
        let data = project_json::serialize_scene_json(ctx.scene, ctx.dark_mode)?;
        Ok(ToolOutput::Json(json!({ "json": data })))
    }
}

fn tool_load_project(args: &Value, ctx: &mut McpContext<'_>) -> Result<ToolOutput, String> {
    let (loaded_scene, loaded_dark) = if let Some(path_str) = args.get("path").and_then(|v| v.as_str()) {
        project_json::load_scene_from_file(&PathBuf::from(path_str))?
    } else if let Some(raw_json) = args.get("json").and_then(|v| v.as_str()) {
        project_json::deserialize_scene_json(raw_json)?
    } else {
        return Err("Provide either 'path' or 'json'".to_string());
    };

    ctx.history.record(ctx.scene.elements.clone());
    *ctx.scene = loaded_scene;
    ctx.selected.clear();
    ctx.effects.loaded_dark_override = Some(loaded_dark);
    ctx.effects.toast = Some(format!("AI loaded project ({} elements)", ctx.scene.elements.len()));
    Ok(ToolOutput::Json(json!({ "element_count": ctx.scene.elements.len() })))
}

fn tool_export_svg(args: &Value, ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    let dark = args
        .get("dark_mode")
        .and_then(|v| v.as_bool())
        .unwrap_or(ctx.dark_mode);
    if let Some(path_str) = args.get("path").and_then(|v| v.as_str()) {
        export_svg::export_scene_to_svg_file(&PathBuf::from(path_str), ctx.scene, dark)?;
        Ok(ToolOutput::Json(json!({ "exported_path": path_str })))
    } else {
        let svg = export_svg::scene_to_svg(ctx.scene, dark);
        Ok(ToolOutput::Json(json!({ "svg": svg })))
    }
}

fn tool_export_png(args: &Value, ctx: &McpContext<'_>) -> Result<ToolOutput, String> {
    let path_str = args
        .get("path")
        .and_then(|v| v.as_str())
        .ok_or("Missing required 'path'")?;
    let scale = args
        .get("scale")
        .and_then(|v| v.as_f64())
        .unwrap_or(2.0)
        .clamp(0.5, 4.0) as f32;
    let dark = args
        .get("dark_mode")
        .and_then(|v| v.as_bool())
        .unwrap_or(ctx.dark_mode);
    export_png::export_scene_to_png_file(&PathBuf::from(path_str), ctx.scene, dark, scale)?;
    Ok(ToolOutput::Json(json!({ "exported_path": path_str, "scale": scale, "dark_mode": dark })))
}

fn extract_id_list(
    args: &Value,
    selected: &HashSet<ElementId>,
) -> Result<Vec<ElementId>, String> {
    if let Some(arr) = args.get("ids").and_then(|v| v.as_array()) {
        let ids: Vec<ElementId> = arr
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        if !ids.is_empty() {
            return Ok(ids);
        }
    }
    if !selected.is_empty() {
        return Ok(selected.iter().cloned().collect());
    }
    Err("No element IDs provided and nothing is currently selected".to_string())
}
