use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{
    new_id, new_seed, ArrowBinding, Arrowhead, ColorRgba, CustomLibraryItem, EdgeStyle, Element,
    ElementKind, FillStyle, FontFamily, GridStyle, Scene, StencilKind, StrokeStyle, TextAlign,
};
use crate::ui::theme::ThemePreference;

#[derive(Debug, Serialize, Deserialize)]
struct ExcalidrawDocument {
    #[serde(rename = "type")]
    doc_type: String,
    version: u32,
    source: String,
    elements: Vec<serde_json::Value>,
    #[serde(rename = "appState", default)]
    app_state: ExcalidrawAppState,
    #[serde(default)]
    files: serde_json::Value,
    /// Lossless Rustcalidraw native snapshot when saved from Rustcalidraw.
    #[serde(rename = "rustcalidrawScene", default, skip_serializing_if = "Option::is_none")]
    rustcalidraw_scene: Option<Scene>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ExcalidrawAppState {
    #[serde(rename = "gridSize", default)]
    grid_size: Option<f32>,
    #[serde(rename = "viewBackgroundColor", default)]
    view_background_color: Option<String>,
    #[serde(default)]
    theme: Option<String>,
}

pub fn serialize_scene_json(scene: &Scene, dark_mode: bool) -> Result<String, String> {
    let elements: Vec<serde_json::Value> = scene
        .elements
        .iter()
        .map(element_to_excalidraw_value)
        .collect();

    let doc = ExcalidrawDocument {
        doc_type: "excalidraw".to_string(),
        version: 2,
        source: "https://rustcalidraw.local".to_string(),
        elements,
        app_state: ExcalidrawAppState {
            grid_size: if scene.grid_style != GridStyle::Off { Some(scene.grid_size) } else { None },
            view_background_color: scene.view_background.map(|c| c.to_hex()),
            theme: Some(if dark_mode { "dark" } else { "light" }.to_string()),
        },
        files: serde_json::json!({}),
        rustcalidraw_scene: Some(scene.clone()),
    };

    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

pub fn deserialize_scene_json(json_str: &str) -> Result<(Scene, Option<bool>), String> {
    let doc: ExcalidrawDocument = serde_json::from_str(json_str).map_err(|e| e.to_string())?;
    let dark_mode = doc
        .app_state
        .theme
        .as_deref()
        .map(|t| t.eq_ignore_ascii_case("dark"));

    if let Some(native_scene) = doc.rustcalidraw_scene {
        return Ok((native_scene, dark_mode));
    }

    // Fallback importer for external .excalidraw v2 files
    let mut scene = Scene::default();
    if let Some(gs) = doc.app_state.grid_size {
        scene.grid_size = gs.max(4.0);
        scene.grid_style = GridStyle::Dots;
    }
    if let Some(bg) = doc.app_state.view_background_color.as_deref() {
        scene.view_background = ColorRgba::from_hex(bg);
    }

    for val in &doc.elements {
        if val.get("isDeleted").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        if let Some(el) = excalidraw_value_to_element(val) {
            scene.elements.push(el);
        }
    }

    Ok((scene, dark_mode))
}

pub fn save_scene_to_file(path: &Path, scene: &Scene, dark_mode: bool) -> Result<(), String> {
    let data = serialize_scene_json(scene, dark_mode)?;
    fs::write(path, data).map_err(|e| e.to_string())
}

pub fn load_scene_from_file(path: &Path) -> Result<(Scene, Option<bool>), String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    deserialize_scene_json(&data)
}

fn element_to_excalidraw_value(el: &Element) -> serde_json::Value {
    let type_str = match el.kind {
        ElementKind::Rectangle | ElementKind::Stencil { .. } => "rectangle",
        ElementKind::Diamond => "diamond",
        ElementKind::Ellipse => "ellipse",
        ElementKind::Line { .. } => "line",
        ElementKind::Arrow { .. } => "arrow",
        ElementKind::Freedraw { .. } => "freedraw",
        ElementKind::Text => "text",
    };

    let fill_style = match el.fill_style {
        FillStyle::Hachure => "hachure",
        FillStyle::CrossHatch => "cross-hatch",
        FillStyle::Solid => "solid",
    };
    let stroke_style = match el.stroke_style {
        StrokeStyle::Solid => "solid",
        StrokeStyle::Dashed => "dashed",
        StrokeStyle::Dotted => "dotted",
    };

    let mut map = serde_json::Map::new();
    map.insert("id".into(), serde_json::json!(el.id));
    map.insert("type".into(), serde_json::json!(type_str));
    map.insert("x".into(), serde_json::json!(el.x));
    map.insert("y".into(), serde_json::json!(el.y));
    map.insert("width".into(), serde_json::json!(el.width));
    map.insert("height".into(), serde_json::json!(el.height));
    map.insert("angle".into(), serde_json::json!(el.angle));
    map.insert("strokeColor".into(), serde_json::json!(el.stroke_color.to_hex()));
    map.insert("backgroundColor".into(), serde_json::json!(el.background_color.to_hex()));
    map.insert("fillStyle".into(), serde_json::json!(fill_style));
    map.insert("strokeWidth".into(), serde_json::json!(el.stroke_width));
    map.insert("strokeStyle".into(), serde_json::json!(stroke_style));
    map.insert("roughness".into(), serde_json::json!(el.roughness));
    map.insert("opacity".into(), serde_json::json!((el.opacity * 100.0).round() as i32));
    map.insert("groupIds".into(), serde_json::json!(el.group_ids));
    map.insert("seed".into(), serde_json::json!(el.seed));
    map.insert("version".into(), serde_json::json!(el.version));
    map.insert("versionNonce".into(), serde_json::json!(el.version_nonce));
    map.insert("isDeleted".into(), serde_json::json!(false));
    map.insert("locked".into(), serde_json::json!(el.locked));
    if el.edges == EdgeStyle::Rounded {
        map.insert("roundness".into(), serde_json::json!({ "type": 3 }));
    } else {
        map.insert("roundness".into(), serde_json::Value::Null);
    }

    if !el.label.is_empty() {
        map.insert("text".into(), serde_json::json!(el.label));
        map.insert("fontSize".into(), serde_json::json!(el.font_size));
        map.insert(
            "fontFamily".into(),
            serde_json::json!(match el.font_family {
                FontFamily::HandDrawn => 1,
                FontFamily::Normal => 2,
                FontFamily::Code => 3,
            }),
        );
        map.insert("textAlign".into(), serde_json::json!(el.text_align));
    }

    match &el.kind {
        ElementKind::Line { points } | ElementKind::Freedraw { points } => {
            map.insert("points".into(), serde_json::json!(points));
        }
        ElementKind::Arrow {
            points,
            start_arrowhead,
            end_arrowhead,
            start_binding,
            end_binding,
        } => {
            map.insert("points".into(), serde_json::json!(points));
            map.insert("startArrowhead".into(), serde_json::json!(arrowhead_to_str(*start_arrowhead)));
            map.insert("endArrowhead".into(), serde_json::json!(arrowhead_to_str(*end_arrowhead)));
            if let Some(b) = start_binding {
                map.insert("startBinding".into(), serde_json::json!({ "elementId": b.element_id, "gap": b.gap }));
            }
            if let Some(b) = end_binding {
                map.insert("endBinding".into(), serde_json::json!({ "elementId": b.element_id, "gap": b.gap }));
            }
        }
        ElementKind::Stencil { stencil } => {
            map.insert(
                "customData".into(),
                serde_json::json!({ "rustcalidrawStencil": stencil }),
            );
        }
        _ => {}
    }

    serde_json::Value::Object(map)
}

fn excalidraw_value_to_element(v: &serde_json::Value) -> Option<Element> {
    let t = v.get("type")?.as_str()?;
    let id = v
        .get("id")
        .and_then(|s| s.as_str())
        .map(String::from)
        .unwrap_or_else(new_id);
    let x = v.get("x").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
    let y = v.get("y").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
    let width = v.get("width").and_then(|n| n.as_f64()).unwrap_or(100.0) as f32;
    let height = v.get("height").and_then(|n| n.as_f64()).unwrap_or(60.0) as f32;
    let angle = v.get("angle").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;

    let stroke_color = v
        .get("strokeColor")
        .and_then(|s| s.as_str())
        .and_then(ColorRgba::from_hex)
        .unwrap_or(ColorRgba::BLACK);
    let background_color = v
        .get("backgroundColor")
        .and_then(|s| s.as_str())
        .and_then(ColorRgba::from_hex)
        .unwrap_or(ColorRgba::TRANSPARENT);
    let fill_style = match v.get("fillStyle").and_then(|s| s.as_str()).unwrap_or("hachure") {
        "solid" => FillStyle::Solid,
        "cross-hatch" => FillStyle::CrossHatch,
        _ => FillStyle::Hachure,
    };
    let stroke_width = v.get("strokeWidth").and_then(|n| n.as_f64()).unwrap_or(2.0) as f32;
    let stroke_style = match v.get("strokeStyle").and_then(|s| s.as_str()).unwrap_or("solid") {
        "dashed" => StrokeStyle::Dashed,
        "dotted" => StrokeStyle::Dotted,
        _ => StrokeStyle::Solid,
    };
    let roughness = v.get("roughness").and_then(|n| n.as_f64()).unwrap_or(1.0) as f32;
    let opacity = (v.get("opacity").and_then(|n| n.as_f64()).unwrap_or(100.0) as f32 / 100.0).clamp(0.05, 1.0);
    let edges = if v.get("roundness").is_some_and(|r| !r.is_null()) {
        EdgeStyle::Rounded
    } else {
        EdgeStyle::Sharp
    };
    let seed = v.get("seed").and_then(|n| n.as_u64()).map(|n| n as u32).unwrap_or_else(new_seed);
    let label = v.get("text").and_then(|s| s.as_str()).unwrap_or("").to_string();
    let font_size = v.get("fontSize").and_then(|n| n.as_f64()).unwrap_or(20.0) as f32;
    let font_family = match v.get("fontFamily").and_then(|n| n.as_i64()).unwrap_or(1) {
        2 => FontFamily::Normal,
        3 => FontFamily::Code,
        _ => FontFamily::HandDrawn,
    };

    let custom_stencil: Option<StencilKind> = v
        .get("customData")
        .and_then(|cd| cd.get("rustcalidrawStencil"))
        .and_then(|s| serde_json::from_value(s.clone()).ok());

    let parse_points = || -> Vec<[f32; 2]> {
        v.get("points")
            .and_then(|p| p.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|pair| {
                        let a = pair.as_array()?;
                        Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
                    })
                    .collect()
            })
            .unwrap_or_else(|| vec![[0.0, 0.0], [width, height]])
    };

    let kind = if let Some(stencil) = custom_stencil {
        ElementKind::Stencil { stencil }
    } else {
        match t {
            "rectangle" => ElementKind::Rectangle,
            "diamond" => ElementKind::Diamond,
            "ellipse" => ElementKind::Ellipse,
            "line" => ElementKind::Line { points: parse_points() },
            "freedraw" => ElementKind::Freedraw { points: parse_points() },
            "arrow" => ElementKind::Arrow {
                points: parse_points(),
                start_arrowhead: str_to_arrowhead(v.get("startArrowhead").and_then(|s| s.as_str())),
                end_arrowhead: str_to_arrowhead(v.get("endArrowhead").and_then(|s| s.as_str()).or(Some("arrow"))),
                start_binding: parse_binding(v.get("startBinding")),
                end_binding: parse_binding(v.get("endBinding")),
            },
            "text" => ElementKind::Text,
            _ => return None,
        }
    };

    let mut el = Element {
        id,
        kind,
        x,
        y,
        width: width.max(1.0),
        height: height.max(1.0),
        angle,
        stroke_color,
        background_color,
        fill_style,
        stroke_width,
        stroke_style,
        roughness,
        edges,
        opacity,
        label,
        font_family,
        font_size,
        text_align: TextAlign::Center,
        group_ids: Vec::new(),
        locked: v.get("locked").and_then(|b| b.as_bool()).unwrap_or(false),
        seed,
        version: 1,
        version_nonce: seed as u64,
    };
    el.bump_version();
    Some(el)
}

fn arrowhead_to_str(a: Arrowhead) -> Option<&'static str> {
    match a {
        Arrowhead::None => None,
        Arrowhead::Arrow => Some("arrow"),
        Arrowhead::Triangle => Some("triangle"),
        Arrowhead::Bar => Some("bar"),
        Arrowhead::Dot => Some("dot"),
    }
}

fn str_to_arrowhead(s: Option<&str>) -> Arrowhead {
    match s {
        Some("arrow") => Arrowhead::Arrow,
        Some("triangle") => Arrowhead::Triangle,
        Some("bar") => Arrowhead::Bar,
        Some("dot") => Arrowhead::Dot,
        _ => Arrowhead::None,
    }
}

fn parse_binding(v: Option<&serde_json::Value>) -> Option<ArrowBinding> {
    let obj = v?.as_object()?;
    let element_id = obj.get("elementId")?.as_str()?.to_string();
    let gap = obj.get("gap").and_then(|g| g.as_f64()).unwrap_or(6.0) as f32;
    Some(ArrowBinding { element_id, gap })
}

fn library_file_path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("com", "rustcalidraw", "rustcalidraw")?;
    Some(dirs.data_local_dir().join("library.json"))
}

fn settings_file_path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("com", "rustcalidraw", "rustcalidraw")?;
    Some(dirs.data_local_dir().join("settings.json"))
}

fn default_ui_scale() -> f32 {
    1.20
}

fn default_mcp_enabled() -> bool {
    true
}

fn default_mcp_port() -> u16 {
    crate::mcp::DEFAULT_MCP_PORT
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default = "default_mcp_enabled")]
    pub mcp_enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub mcp_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            ui_scale: default_ui_scale(),
            mcp_enabled: default_mcp_enabled(),
            mcp_port: default_mcp_port(),
        }
    }
}

pub fn load_app_settings() -> AppSettings {
    let Some(path) = settings_file_path() else {
        return AppSettings::default();
    };
    if !path.exists() {
        return AppSettings::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_app_settings(settings: &AppSettings) -> Result<(), String> {
    let Some(path) = settings_file_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}

pub fn load_user_library() -> Result<Vec<CustomLibraryItem>, String> {
    let Some(path) = library_file_path() else {
        return Ok(Vec::new());
    };
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn save_user_library(items: &[CustomLibraryItem]) -> Result<(), String> {
    let Some(path) = library_file_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}
