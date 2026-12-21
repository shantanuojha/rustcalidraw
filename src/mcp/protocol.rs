use serde_json::{json, Value};

use crate::mcp::executor::{execute_tool, read_resource, McpContext, ToolOutput};
use crate::mcp::schema::{prompts_list_json, resources_list_json, tools_list_json};
use crate::mcp::{JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION};

/// Handles a single MCP JSON-RPC 2.0 request against `ctx`.
/// Returns `None` for JSON-RPC notifications (no `id` and method starts with `notifications/`).
pub fn handle_mcp_request(req: &JsonRpcRequest, ctx: &mut McpContext<'_>) -> Option<JsonRpcResponse> {
    // Notifications expect no response per JSON-RPC 2.0
    if req.id.is_none() && req.method.starts_with("notifications/") {
        return None;
    }

    let id = req.id.clone();

    let resp = match req.method.as_str() {
        "initialize" => {
            let client_ver = req
                .params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or(MCP_PROTOCOL_VERSION);
            let negotiated = if client_ver == "2025-03-26" || client_ver == "2024-11-05" {
                client_ver
            } else {
                MCP_PROTOCOL_VERSION
            };
            JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false },
                        "prompts": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": SERVER_NAME,
                        "version": SERVER_VERSION
                    }
                }),
            )
        }
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tools_list_json() })),
        "tools/call" => {
            let Some(tool_name) = req.params.get("name").and_then(|v| v.as_str()) else {
                return Some(JsonRpcResponse::err(id, -32602, "Missing params.name"));
            };
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            match execute_tool(tool_name, &args, ctx) {
                Ok(ToolOutput::Json(val)) => {
                    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string());
                    JsonRpcResponse::ok(
                        id,
                        json!({
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }),
                    )
                }
                Ok(ToolOutput::ImagePng { base64_png, summary }) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "content": [
                            { "type": "image", "data": base64_png, "mimeType": "image/png" },
                            { "type": "text", "text": summary }
                        ],
                        "isError": false
                    }),
                ),
                Err(err_msg) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": err_msg }],
                        "isError": true
                    }),
                ),
            }
        }
        "resources/list" => JsonRpcResponse::ok(id, json!({ "resources": resources_list_json() })),
        "resources/read" => {
            let Some(uri) = req.params.get("uri").and_then(|v| v.as_str()) else {
                return Some(JsonRpcResponse::err(id, -32602, "Missing params.uri"));
            };
            match read_resource(uri, ctx) {
                Ok((mime, text)) => JsonRpcResponse::ok(
                    id,
                    json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": mime,
                            "text": text
                        }]
                    }),
                ),
                Err(e) => JsonRpcResponse::err(id, -32602, e),
            }
        }
        "prompts/list" => JsonRpcResponse::ok(id, json!({ "prompts": prompts_list_json() })),
        "prompts/get" => {
            let Some(name) = req.params.get("name").and_then(|v| v.as_str()) else {
                return Some(JsonRpcResponse::err(id, -32602, "Missing params.name"));
            };
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match build_prompt_response(name, &args) {
                Ok(val) => JsonRpcResponse::ok(id, val),
                Err(e) => JsonRpcResponse::err(id, -32602, e),
            }
        }
        other => JsonRpcResponse::err(id, -32601, format!("Method not found: '{other}'")),
    };

    Some(resp)
}

fn build_prompt_response(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "design_system_architecture" => {
            let system = args
                .get("system")
                .and_then(|v| v.as_str())
                .unwrap_or("Web Application");
            Ok(json!({
                "description": format!("Design system architecture for {system}"),
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": format!(
                            "Design a clean, production-grade system architecture diagram for '{system}' in Rustcalidraw.\n\
                             1. Call `list_stencils` if you want to check available stencils (browser_window, cdn, firewall, load_balancer, api_gateway, microservice, cache, message_queue, event_stream, database, replicated_db, object_storage, etc.).\n\
                             2. Use `batch_create_diagram` with `layout: \"layered\"` and `fit_camera: true` to create all tiers and bound arrows cleanly in one step.\n\
                             3. Call `render_canvas_image` to visually verify your diagram and fix any cramped labels or overlaps with `update_element` / `move_elements`."
                        )
                    }
                }]
            }))
        }
        "create_flowchart" => {
            let process = args
                .get("process")
                .and_then(|v| v.as_str())
                .unwrap_or("User Workflow");
            Ok(json!({
                "description": format!("Create flowchart for {process}"),
                "messages": [{
                    "role": "user",
                    "content": {
                        "type": "text",
                        "text": format!(
                            "Create a clear flowchart for '{process}' in Rustcalidraw using `batch_create_diagram`:\n\
                             - Start & End nodes: stencil `terminator_pill`\n\
                             - Process steps: shape `rectangle`\n\
                             - Branches: shape `diamond`\n\
                             - Connect every step with labeled bound edges and verify with `render_canvas_image`."
                        )
                    }
                }]
            }))
        }
        "explain_diagram_chai_style" => Ok(json!({
            "description": "Explain the current Rustcalidraw diagram in Chai aur Code (Hitesh Choudhary) Hinglish style",
            "messages": [{
                "role": "user",
                "content": {
                    "type": "text",
                    "text": "Call `get_scene_state` to inspect all nodes, stencils, labels, and arrow connections on the active Rustcalidraw canvas, then explain the entire architecture end-to-end in Hitesh Choudhary ('Chai aur Code') friendly Hinglish teaching style, calling out bottlenecks and practical production tips."
                }
            }]
        })),
        other => Err(format!("Unknown prompt: '{other}'")),
    }
}
