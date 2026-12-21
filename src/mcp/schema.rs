use serde_json::{json, Value};

use crate::model::StencilKind;

fn stencil_enum_values() -> Vec<Value> {
    StencilKind::ALL
        .iter()
        .filter_map(|s| serde_json::to_value(s).ok())
        .collect()
}

fn style_props() -> Value {
    json!({
        "stroke_color": { "type": "string", "description": "Hex color e.g. '#1e1e1e', '#1971c2', '#e03131'" },
        "background_color": { "type": "string", "description": "Hex fill color or 'transparent'" },
        "fill_style": { "type": "string", "enum": ["solid", "hachure", "cross-hatch"] },
        "stroke_width": { "type": "number", "description": "Stroke width in px (default 2.0)" },
        "stroke_style": { "type": "string", "enum": ["solid", "dashed", "dotted"] },
        "roughness": { "type": "number", "description": "0.0 Clean (default), 1.0 Artist, 2.0 Sketch" },
        "edges": { "type": "string", "enum": ["sharp", "rounded"] },
        "opacity": { "type": "number", "description": "0.0 to 1.0" },
        "font_family": { "type": "string", "enum": ["hand-drawn", "normal", "code"] },
        "font_size": { "type": "number" },
        "text_align": { "type": "string", "enum": ["left", "center", "right"] }
    })
}

fn merge_props(mut base: Value, extra: Value) -> Value {
    if let (Some(bm), Some(em)) = (base.as_object_mut(), extra.as_object()) {
        for (k, v) in em {
            bm.insert(k.clone(), v.clone());
        }
    }
    base
}

pub fn tools_list_json() -> Value {
    let stencils = stencil_enum_values();
    let sp = style_props();

    let batch_node_props = merge_props(
        json!({
            "ref_id": { "type": "string", "description": "Local reference ID used by edges" },
            "stencil": { "type": "string", "enum": stencils, "description": "Built-in stencil name (e.g. database, server, cache, load_balancer)" },
            "shape": { "type": "string", "enum": ["rectangle", "diamond", "ellipse", "text"], "description": "Shape kind if not a stencil" },
            "label": { "type": "string" },
            "x": { "type": "number", "description": "Optional manual center X" },
            "y": { "type": "number", "description": "Optional manual center Y" },
            "width": { "type": "number" },
            "height": { "type": "number" }
        }),
        sp.clone(),
    );
    let batch_edge_props = merge_props(
        json!({
            "from": { "type": "string", "description": "Source node ref_id or existing element_id" },
            "to": { "type": "string", "description": "Target node ref_id or existing element_id" },
            "start_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"] },
            "end_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"] },
            "label": { "type": "string", "description": "Optional midpoint text annotation placed near the arrow" }
        }),
        sp.clone(),
    );

    Value::Array(vec![
        json!({
            "name": "get_scene_state",
            "description": "Inspect the full Rustcalidraw canvas: all elements (ids, kinds, stencils, labels, bounds, styles, arrow bindings, groups), selection, camera, theme, grid_style, and undo/redo counts.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "render_canvas_image",
            "description": "Render the current canvas to a PNG image and return it as an MCP image content block so you can visually inspect your diagram and fix overlaps or spacing.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scale": { "type": "number", "description": "Pixel scale (default 1.5, max 3.0)" },
                    "dark_mode": { "type": "boolean", "description": "Optional override; defaults to current app theme" }
                }
            }
        }),
        json!({
            "name": "list_stencils",
            "description": "List all 30 built-in sidebar diagram objects (Database, Cache, Server, Load Balancer, API Gateway, Cloud, VPC, etc.) with default sizes, Chai-aur-Code notes, and custom My Library items.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "category": { "type": "string", "description": "Optional filter: data, compute, cloud, users, flowchart" },
                    "query": { "type": "string", "description": "Optional keyword filter e.g. 'db', 'redis', 'aws'" }
                }
            }
        }),
        json!({
            "name": "add_shape",
            "description": "Create a rectangle, diamond, or ellipse on the canvas with optional label and styling.",
            "inputSchema": {
                "type": "object",
                "required": ["shape", "x", "y"],
                "properties": merge_props(json!({
                    "shape": { "type": "string", "enum": ["rectangle", "diamond", "ellipse"] },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number", "default": 150.0 },
                    "height": { "type": "number", "default": 96.0 },
                    "angle": { "type": "number", "description": "Rotation in radians" },
                    "label": { "type": "string", "description": "Centered text inside the shape" }
                }), sp.clone())
            }
        }),
        json!({
            "name": "add_stencil",
            "description": "Place any of the 30 built-in architecture/flowchart objects (database, cache, server, load_balancer, api_gateway, cloud, vpc_frame, user_person, sticky_note, etc.) centered at (x, y).",
            "inputSchema": {
                "type": "object",
                "required": ["stencil", "x", "y"],
                "properties": merge_props(json!({
                    "stencil": { "type": "string", "enum": stencils },
                    "x": { "type": "number", "description": "Center X coordinate" },
                    "y": { "type": "number", "description": "Center Y coordinate" },
                    "width": { "type": "number", "description": "Optional width override" },
                    "height": { "type": "number", "description": "Optional height override" },
                    "label": { "type": "string", "description": "Optional custom label (defaults to stencil name)" }
                }), sp.clone())
            }
        }),
        json!({
            "name": "add_text",
            "description": "Place standalone multiline text on the canvas at (x, y).",
            "inputSchema": {
                "type": "object",
                "required": ["text", "x", "y"],
                "properties": merge_props(json!({
                    "text": { "type": "string" },
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                }), sp.clone())
            }
        }),
        json!({
            "name": "add_line",
            "description": "Draw a 2-point or multi-point polyline through world coordinates `points: [[x, y], ...]`.",
            "inputSchema": {
                "type": "object",
                "required": ["points"],
                "properties": merge_props(json!({
                    "points": {
                        "type": "array",
                        "minItems": 2,
                        "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                    }
                }), sp.clone())
            }
        }),
        json!({
            "name": "connect_elements",
            "description": "Draw.io-style smart link: connect two shapes/stencils (`from_id` -> `to_id`) with a permanently bound Arrow that dynamically stays anchored even when either object moves.",
            "inputSchema": {
                "type": "object",
                "required": ["from_id", "to_id"],
                "properties": merge_props(json!({
                    "from_id": { "type": "string" },
                    "to_id": { "type": "string" },
                    "start_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"], "default": "none" },
                    "end_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"], "default": "arrow" },
                    "gap": { "type": "number", "default": 3.0 }
                }), sp.clone())
            }
        }),
        json!({
            "name": "add_arrow",
            "description": "Create a freeform or optionally bound arrow using world points and arrowheads.",
            "inputSchema": {
                "type": "object",
                "required": ["points"],
                "properties": merge_props(json!({
                    "points": {
                        "type": "array",
                        "minItems": 2,
                        "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                    },
                    "start_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"], "default": "none" },
                    "end_arrowhead": { "type": "string", "enum": ["none", "arrow", "triangle", "bar", "dot"], "default": "arrow" },
                    "start_element_id": { "type": "string" },
                    "end_element_id": { "type": "string" }
                }), sp.clone())
            }
        }),
        json!({
            "name": "add_freedraw",
            "description": "Create a smooth Chaikin-smoothed freehand ink stroke from world points.",
            "inputSchema": {
                "type": "object",
                "required": ["points"],
                "properties": merge_props(json!({
                    "points": {
                        "type": "array",
                        "minItems": 2,
                        "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                    }
                }), sp.clone())
            }
        }),
        json!({
            "name": "batch_create_diagram",
            "description": "One-shot AI diagram builder: declaratively create multiple shapes/stencils/texts and permanently bound connecting arrows in ONE undoable step with automatic non-overlapping layout ('layered', 'horizontal', 'vertical', 'grid', or 'manual') and optional camera fit.",
            "inputSchema": {
                "type": "object",
                "required": ["nodes"],
                "properties": {
                    "clear_first": { "type": "boolean", "default": false, "description": "Clear existing canvas before creating" },
                    "layout": { "type": "string", "enum": ["layered", "horizontal", "vertical", "grid", "manual"], "default": "layered" },
                    "origin_x": { "type": "number", "default": 0.0 },
                    "origin_y": { "type": "number", "default": 0.0 },
                    "spacing_x": { "type": "number", "default": 240.0 },
                    "spacing_y": { "type": "number", "default": 180.0 },
                    "fit_camera": { "type": "boolean", "default": true },
                    "nodes": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["ref_id"],
                            "properties": batch_node_props
                        }
                    },
                    "edges": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["from", "to"],
                            "properties": batch_edge_props
                        }
                    }
                }
            }
        }),
        json!({
            "name": "update_element",
            "description": "Update properties (position, size, rotation, label, colors, styles, locked) of one or more elements by ID. Automatically updates bound arrows.",
            "inputSchema": {
                "type": "object",
                "required": ["ids"],
                "properties": merge_props(json!({
                    "ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "angle": { "type": "number" },
                    "label": { "type": "string" },
                    "locked": { "type": "boolean" }
                }), sp)
            }
        }),
        json!({
            "name": "move_elements",
            "description": "Translate elements by (dx, dy) and/or align/distribute multiple elements cleanly. Automatically updates bound arrows.",
            "inputSchema": {
                "type": "object",
                "required": ["ids"],
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                    "dx": { "type": "number", "default": 0.0 },
                    "dy": { "type": "number", "default": 0.0 },
                    "align": { "type": "string", "enum": ["left", "center", "right", "top", "middle", "bottom"] },
                    "distribute": { "type": "string", "enum": ["horizontal", "vertical"] }
                }
            }
        }),
        json!({
            "name": "select_elements",
            "description": "Select elements by explicit IDs, 'all', 'none', or an AutoCAD directional box (start->end: Left->Right Window enclosed, Right->Left Crossing touching).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["ids", "all", "none", "rect"], "default": "ids" },
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "start": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                    "end": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                }
            }
        }),
        json!({
            "name": "delete_elements",
            "description": "Delete elements by IDs, current selection, or an AutoCAD directional selection box (records undo history).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "delete_selected": { "type": "boolean", "default": false },
                    "start": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                    "end": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                }
            }
        }),
        json!({
            "name": "duplicate_elements",
            "description": "Duplicate specified (or currently selected) elements with an optional offset while preserving internal arrow links and groups.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "dx": { "type": "number", "default": 32.0 },
                    "dy": { "type": "number", "default": 32.0 }
                }
            }
        }),
        json!({
            "name": "group_elements",
            "description": "Group or ungroup specified (or currently selected) element IDs.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["group", "ungroup"] },
                    "ids": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "reorder_layers",
            "description": "Change Z-order of specified (or currently selected) elements.",
            "inputSchema": {
                "type": "object",
                "required": ["operation"],
                "properties": {
                    "operation": { "type": "string", "enum": ["bring_to_front", "send_to_back", "bring_forward", "send_backward"] },
                    "ids": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "undo",
            "description": "Undo the last N canvas actions.",
            "inputSchema": {
                "type": "object",
                "properties": { "steps": { "type": "integer", "minimum": 1, "default": 1 } }
            }
        }),
        json!({
            "name": "redo",
            "description": "Redo the last N undone canvas actions.",
            "inputSchema": {
                "type": "object",
                "properties": { "steps": { "type": "integer", "minimum": 1, "default": 1 } }
            }
        }),
        json!({
            "name": "set_camera",
            "description": "Control the viewport camera: pan to center [x, y], set zoom (0.1..5.0), reset (100%), or fit all elements in view.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["set", "reset", "fit"], "default": "set" },
                    "center_x": { "type": "number" },
                    "center_y": { "type": "number" },
                    "zoom": { "type": "number" }
                }
            }
        }),
        json!({
            "name": "set_appearance",
            "description": "Change theme (light/dark/system), grid_style (dots/lines/off), snap_to_grid, grid_size, view_background hex (or 'default'), ui_scale, or sidebar_open.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "theme": { "type": "string", "enum": ["light", "dark", "system"] },
                    "grid_style": { "type": "string", "enum": ["dots", "lines", "off"] },
                    "snap_to_grid": { "type": "boolean" },
                    "grid_size": { "type": "number" },
                    "view_background": { "type": "string", "description": "Hex color or 'default'" },
                    "ui_scale": { "type": "number", "description": "0.9 to 2.0" },
                    "sidebar_open": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "manage_library",
            "description": "Manage the custom 'My Library' stencils: list, save elements as reusable item, place a saved item at (x, y), or delete a custom item.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "save", "place", "delete"] },
                    "name": { "type": "string" },
                    "ids": { "type": "array", "items": { "type": "string" } },
                    "item_id": { "type": "string" },
                    "x": { "type": "number", "default": 0.0 },
                    "y": { "type": "number", "default": 0.0 }
                }
            }
        }),
        json!({
            "name": "clear_canvas",
            "description": "Clear all elements from the canvas (records an undo snapshot first).",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "save_project",
            "description": "Save the current canvas as .excalidraw-compatible JSON to a file path (or return the JSON string if no path is provided).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Optional absolute file path to write" }
                }
            }
        }),
        json!({
            "name": "load_project",
            "description": "Load a .excalidraw / .rustcalidraw JSON file from disk (or directly from a raw JSON string).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path to load" },
                    "json": { "type": "string", "description": "Raw .excalidraw JSON content" }
                }
            }
        }),
        json!({
            "name": "export_svg",
            "description": "Export the current diagram as clean vector SVG (writes to `path` if given, otherwise returns the SVG text).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "dark_mode": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "export_png",
            "description": "Export the current diagram as a crisp HD PNG file to `path`.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "scale": { "type": "number", "default": 2.0 },
                    "dark_mode": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "launch_gui",
            "description": "Launch the native Rustcalidraw desktop GUI window if it is not already running so subsequent MCP calls draw live on screen.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
    ])
}

pub fn resources_list_json() -> Value {
    json!([
        {
            "uri": "rustcalidraw://scene/json",
            "name": "Current Scene (.excalidraw JSON)",
            "description": "Live .excalidraw v2 JSON representation of the active Rustcalidraw canvas.",
            "mimeType": "application/json"
        },
        {
            "uri": "rustcalidraw://scene/svg",
            "name": "Current Scene (SVG)",
            "description": "Live vector SVG export of the active Rustcalidraw canvas.",
            "mimeType": "image/svg+xml"
        },
        {
            "uri": "rustcalidraw://stencils/catalog",
            "name": "Object Stencil Catalog",
            "description": "All 30 built-in stencils (with Chai-aur-Code descriptions & examples) plus custom My Library items.",
            "mimeType": "application/json"
        }
    ])
}

pub fn prompts_list_json() -> Value {
    json!([
        {
            "name": "design_system_architecture",
            "description": "Design a clean tiered system architecture diagram in Rustcalidraw using built-in stencils, bound arrows, layered auto-layout, and visual PNG self-inspection.",
            "arguments": [
                { "name": "system", "description": "System to architect (e.g. 'URL Shortener', 'E-commerce Platform', 'Real-time Chat')", "required": true }
            ]
        },
        {
            "name": "create_flowchart",
            "description": "Create a clean flowchart with Start/End pills, Process boxes, Decision diamonds, and bound arrows.",
            "arguments": [
                { "name": "process", "description": "Workflow or algorithm to diagram", "required": true }
            ]
        },
        {
            "name": "explain_diagram_chai_style",
            "description": "Read the current Rustcalidraw canvas and explain the architecture in Hitesh Choudhary ('Chai aur Code') Hinglish style.",
            "arguments": []
        }
    ])
}
