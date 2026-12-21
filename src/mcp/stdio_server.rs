use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use egui::{Pos2, Rect, Vec2};
use serde_json::json;

use crate::engine::camera::Camera;
use crate::io::project_json;
use crate::mcp::executor::McpContext;
use crate::mcp::ipc_server::{check_live_gui_health, send_to_live_gui};
use crate::mcp::protocol::handle_mcp_request;
use crate::mcp::{JsonRpcRequest, JsonRpcResponse};
use crate::model::{CustomLibraryItem, ElementId, ElementStyle, History, Scene};
use crate::ui::theme::ThemePreference;

struct HeadlessHost {
    scene: Scene,
    history: History,
    camera: Camera,
    style: ElementStyle,
    selected: HashSet<ElementId>,
    custom_library: Vec<CustomLibraryItem>,
    theme_preference: ThemePreference,
    dark_mode: bool,
    ui_scale: f32,
}

impl HeadlessHost {
    fn new() -> Self {
        let settings = project_json::load_app_settings();
        let dark_mode = settings.theme.resolve(None);
        Self {
            scene: Scene::default(),
            history: History::default(),
            camera: Camera::default(),
            style: ElementStyle::default(),
            selected: HashSet::new(),
            custom_library: project_json::load_user_library().unwrap_or_default(),
            theme_preference: settings.theme,
            dark_mode,
            ui_scale: settings.ui_scale,
        }
    }

    fn handle_local(&mut self, req: &JsonRpcRequest) -> (Option<JsonRpcResponse>, bool) {
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));
        let mut ctx = McpContext {
            scene: &mut self.scene,
            history: &mut self.history,
            camera: &mut self.camera,
            style: &mut self.style,
            selected: &mut self.selected,
            custom_library: &mut self.custom_library,
            viewport,
            dark_mode: self.dark_mode,
            theme_preference: self.theme_preference,
            ui_scale: self.ui_scale,
            sidebar_open: true,
            is_live_gui: false,
            effects: Default::default(),
        };

        let resp = handle_mcp_request(req, &mut ctx);
        let effects = ctx.effects;
        if let Some(pref) = effects.set_theme {
            self.theme_preference = pref;
            self.dark_mode = pref.resolve(None);
        }
        if let Some(sc) = effects.set_ui_scale {
            self.ui_scale = sc;
        }
        if let Some(Some(dm)) = effects.loaded_dark_override {
            self.dark_mode = dm;
        }
        if effects.library_changed {
            let _ = project_json::save_user_library(&self.custom_library);
        }

        (resp, effects.launch_gui_requested)
    }
}

/// Runs the MCP JSON-RPC 2.0 server over stdio.
/// Automatically proxies to a running Rustcalidraw GUI on `127.0.0.1:port` when available,
/// and seamlessly falls back to the built-in headless engine otherwise.
pub fn run_stdio_server(port: u16) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut headless = HeadlessHost::new();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(err) => {
                let err_resp = JsonRpcResponse::err(None, -32700, format!("Parse error: {err}"));
                writeln!(out, "{}", serde_json::to_string(&err_resp).unwrap_or_default())?;
                out.flush()?;
                continue;
            }
        };

        // Always try forwarding to the live GUI first (except initialize/tools/list which also work identically via GUI or local)
        let response_opt = match send_to_live_gui(port, &req) {
            Ok(resp) => resp,
            Err(_) => {
                let (mut local_resp, wants_gui) = headless.handle_local(&req);
                if wants_gui {
                    let launched = try_launch_gui_and_sync(port, &headless);
                    let id = req.id.clone();
                    local_resp = Some(JsonRpcResponse::ok(
                        id,
                        json!({
                            "content": [{
                                "type": "text",
                                "text": serde_json::to_string_pretty(&launched).unwrap_or_default()
                            }],
                            "isError": false
                        }),
                    ));
                }
                local_resp
            }
        };

        if let Some(resp) = response_opt {
            writeln!(out, "{}", serde_json::to_string(&resp).unwrap_or_default())?;
            out.flush()?;
        }
    }

    Ok(())
}

fn try_launch_gui_and_sync(port: u16, headless: &HeadlessHost) -> serde_json::Value {
    let Ok(exe) = std::env::current_exe() else {
        return json!({ "launched": false, "error": "Could not determine executable path" });
    };

    let spawn_res = Command::new(exe)
        .arg("--mcp-port")
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    if let Err(e) = spawn_res {
        return json!({ "launched": false, "error": format!("Failed to spawn GUI: {e}") });
    }

    // Wait up to 4 seconds for the GUI's MCP IPC endpoint to come online
    let mut connected = false;
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(100));
        if check_live_gui_health(port) {
            connected = true;
            break;
        }
    }

    // Sync any elements already drawn headlessly into the freshly opened GUI
    if connected && !headless.scene.elements.is_empty() {
        if let Ok(scene_json) =
            project_json::serialize_scene_json(&headless.scene, headless.dark_mode)
        {
            let sync_req = JsonRpcRequest {
                jsonrpc: "2.0".to_string(),
                id: Some(json!("sync-headless")),
                method: "tools/call".to_string(),
                params: json!({
                    "name": "load_project",
                    "arguments": { "json": scene_json }
                }),
            };
            let _ = send_to_live_gui(port, &sync_req);
        }
    }

    json!({
        "launched": true,
        "connected": connected,
        "port": port,
        "synced_elements": headless.scene.elements.len(),
    })
}
