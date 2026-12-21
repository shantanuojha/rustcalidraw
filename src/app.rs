use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use egui::{CentralPanel, Frame, Key, Sense};

use crate::engine::camera::Camera;
use crate::engine::interaction::{handle_canvas_input, InteractionState};
use crate::engine::keyboard::{FocusZone, PickerCommand, PickerState};
use crate::engine::renderer::{render_canvas, RenderCache, RenderOverlayState};
use crate::io::{export_png, export_svg, project_json};
use crate::mcp::executor::McpContext;
use crate::mcp::ipc_server::McpIpcServer;
use crate::mcp::protocol::handle_mcp_request;
use crate::model::{CustomLibraryItem, ElementStyle, History, Scene};
use crate::ui::command_palette::{show_command_palette, CommandPaletteState, PaletteAction};
use crate::ui::inspector::show_style_inspector;
use crate::ui::library_sidebar::{show_library_sidebar, LibrarySidebarState};
use crate::ui::status_bar::show_bottom_chrome;
use crate::ui::text_overlay::show_inline_text_editor;
use crate::ui::theme::{apply_egui_theme, install_fonts, ThemePalette, ThemePreference};
use crate::ui::toolbar::show_top_chrome;

pub struct RustcalidrawApp {
    pub scene: Scene,
    pub history: History,
    pub camera: Camera,
    pub style: ElementStyle,
    pub interaction: InteractionState,
    pub picker: PickerState,
    pub command_palette: CommandPaletteState,
    pub last_viewport: egui::Rect,
    pub render_cache: RenderCache,
    pub sidebar: LibrarySidebarState,
    pub custom_library: Vec<CustomLibraryItem>,
    pub theme_preference: ThemePreference,
    pub scene_theme_override: Option<bool>,
    pub dark_mode: bool,
    pub ui_scale: f32,
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub mcp_server: Option<McpIpcServer>,
    pub applied_viewport_theme: Option<egui::SystemTheme>,
    pub menu_open: bool,
    pub show_help: bool,
    pub current_file: Option<PathBuf>,
    pub toast: Option<(String, f64)>,
}

impl RustcalidrawApp {
    pub fn new(cc: &eframe::CreationContext<'_>, port_override: Option<u16>) -> Self {
        install_fonts(&cc.egui_ctx);

        let settings = project_json::load_app_settings();
        let theme_preference = settings.theme;
        let ui_scale = settings.ui_scale.clamp(0.9, 2.0);
        let mcp_enabled = settings.mcp_enabled || port_override.is_some();
        let mcp_port = port_override.unwrap_or(settings.mcp_port);
        let dark_mode = theme_preference.resolve(cc.egui_ctx.system_theme());
        let vp_theme = viewport_theme_for(theme_preference, None);

        // High-DPI crispness: smooth feathered vector edges + comfortable 2K UI scale
        cc.egui_ctx.tessellation_options_mut(|opts| {
            opts.feathering = true;
            opts.feathering_size_in_pixels = 1.0;
            opts.round_line_segments_to_pixels = false;
            opts.round_text_to_pixels = true;
        });
        cc.egui_ctx.set_zoom_factor(ui_scale);

        apply_egui_theme(&cc.egui_ctx, dark_mode);
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::SetTheme(vp_theme));

        let custom_library = project_json::load_user_library().unwrap_or_default();
        let mcp_server = if mcp_enabled {
            let wake_ctx = cc.egui_ctx.clone();
            McpIpcServer::start(mcp_port, Arc::new(move || wake_ctx.request_repaint())).ok()
        } else {
            None
        };

        Self {
            scene: Scene::default(),
            history: History::default(),
            camera: Camera::default(),
            style: ElementStyle::default(),
            interaction: InteractionState::default(),
            picker: PickerState::default(),
            command_palette: CommandPaletteState::default(),
            last_viewport: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1200.0, 800.0)),
            render_cache: RenderCache::default(),
            sidebar: LibrarySidebarState::default(),
            custom_library,
            theme_preference,
            scene_theme_override: None,
            dark_mode,
            ui_scale,
            mcp_enabled,
            mcp_port,
            mcp_server,
            applied_viewport_theme: Some(vp_theme),
            menu_open: false,
            show_help: false,
            current_file: None,
            toast: None,
        }
    }

    fn persist_settings(&self) {
        let _ = project_json::save_app_settings(&project_json::AppSettings {
            theme: self.theme_preference,
            ui_scale: self.ui_scale,
            mcp_enabled: self.mcp_enabled,
            mcp_port: self.mcp_port,
        });
    }

    fn toggle_mcp_server(&mut self, ctx: &egui::Context) {
        self.mcp_enabled = !self.mcp_enabled;
        if self.mcp_enabled {
            let wake_ctx = ctx.clone();
            match McpIpcServer::start(self.mcp_port, Arc::new(move || wake_ctx.request_repaint())) {
                Ok(srv) => {
                    self.mcp_server = Some(srv);
                    self.set_toast(ctx, format!("MCP Server listening on 127.0.0.1:{}", self.mcp_port));
                }
                Err(err) => {
                    self.mcp_server = None;
                    self.mcp_enabled = false;
                    self.set_toast(ctx, format!("MCP bind failed: {err}"));
                }
            }
        } else {
            self.mcp_server = None;
            self.set_toast(ctx, "MCP Server stopped");
        }
        self.persist_settings();
    }

    fn copy_mcp_config(&mut self, ctx: &egui::Context) {
        let port = self.mcp_server.as_ref().map(|s| s.port).unwrap_or(self.mcp_port);
        let cfg = crate::mcp::build_mcp_client_config_json(port);
        ctx.copy_text(cfg);
        self.set_toast(ctx, format!("Copied MCP config JSON (127.0.0.1:{port})"));
    }

    fn drain_mcp_requests(&mut self, ctx: &egui::Context) {
        let pending: Vec<_> = match self.mcp_server.as_ref() {
            Some(srv) => srv.rx.try_iter().collect(),
            None => return,
        };
        if pending.is_empty() {
            return;
        }

        for call in pending {
            let effects = {
                let mut mcp_ctx = McpContext {
                    scene: &mut self.scene,
                    history: &mut self.history,
                    camera: &mut self.camera,
                    style: &mut self.style,
                    selected: &mut self.interaction.selected,
                    custom_library: &mut self.custom_library,
                    viewport: self.last_viewport,
                    dark_mode: self.dark_mode,
                    theme_preference: self.theme_preference,
                    ui_scale: self.ui_scale,
                    sidebar_open: self.sidebar.open,
                    is_live_gui: true,
                    effects: Default::default(),
                };
                let resp = handle_mcp_request(&call.request, &mut mcp_ctx);
                let _ = call.reply_tx.send(resp);
                mcp_ctx.effects
            };

            if let Some(pref) = effects.set_theme {
                self.set_theme_preference(ctx, pref);
            }
            if let Some(scale) = effects.set_ui_scale {
                self.set_ui_scale(ctx, scale);
            }
            if let Some(open) = effects.set_sidebar_open {
                self.sidebar.open = open;
            }
            if let Some(loaded_dm) = effects.loaded_dark_override {
                self.scene_theme_override = loaded_dm;
                self.sync_theme(ctx);
            }
            if effects.library_changed {
                let _ = project_json::save_user_library(&self.custom_library);
            }
            if let Some(msg) = effects.toast {
                self.set_toast(ctx, msg);
            }
        }
        ctx.request_repaint();
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let resolved_dark = self
            .scene_theme_override
            .unwrap_or_else(|| self.theme_preference.resolve(ctx.system_theme()));
        let desired_vp = viewport_theme_for(self.theme_preference, self.scene_theme_override);

        if resolved_dark != self.dark_mode || self.applied_viewport_theme != Some(desired_vp) {
            self.dark_mode = resolved_dark;
            self.applied_viewport_theme = Some(desired_vp);
            apply_egui_theme(ctx, self.dark_mode);
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(desired_vp));
        }
    }

    fn set_theme_preference(&mut self, ctx: &egui::Context, pref: ThemePreference) {
        self.scene_theme_override = None;
        self.theme_preference = pref;
        self.persist_settings();
        self.sync_theme(ctx);
    }

    fn set_ui_scale(&mut self, ctx: &egui::Context, scale: f32) {
        let clamped = scale.clamp(0.9, 2.0);
        self.ui_scale = clamped;
        ctx.set_zoom_factor(clamped);
        self.persist_settings();
    }

    fn toggle_dark_mode(&mut self, ctx: &egui::Context) {
        let next = if self.dark_mode {
            ThemePreference::Light
        } else {
            ThemePreference::Dark
        };
        self.set_theme_preference(ctx, next);
    }

    fn set_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.toast = Some((msg.into(), now + 3.2));
    }

    fn do_open(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Excalidraw / Rustcalidraw", &["excalidraw", "rustcalidraw", "json"])
            .pick_file()
        {
            match project_json::load_scene_from_file(&path) {
                Ok((loaded_scene, loaded_dark)) => {
                    self.history.clear();
                    self.scene = loaded_scene;
                    self.interaction.selected.clear();
                    self.interaction.editing_text_id = None;
                    if let Some(dm) = loaded_dark {
                        self.scene_theme_override = Some(dm);
                        self.sync_theme(ctx);
                    }
                    self.current_file = Some(path.clone());
                    self.set_toast(ctx, format!("Opened {}", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(err) => {
                    self.set_toast(ctx, format!("Open failed: {err}"));
                }
            }
        }
    }

    fn do_save(&mut self, ctx: &egui::Context, force_dialog: bool) {
        let target = if force_dialog || self.current_file.is_none() {
            rfd::FileDialog::new()
                .set_file_name("diagram.excalidraw")
                .add_filter("Excalidraw JSON", &["excalidraw", "json"])
                .save_file()
        } else {
            self.current_file.clone()
        };

        if let Some(path) = target {
            match project_json::save_scene_to_file(&path, &self.scene, self.dark_mode) {
                Ok(()) => {
                    self.current_file = Some(path.clone());
                    self.set_toast(ctx, format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(err) => {
                    self.set_toast(ctx, format!("Save failed: {err}"));
                }
            }
        }
    }

    fn do_export_svg(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("diagram.svg")
            .add_filter("SVG Vector Image", &["svg"])
            .save_file()
        {
            match export_svg::export_scene_to_svg_file(&path, &self.scene, self.dark_mode) {
                Ok(()) => self.set_toast(ctx, "Exported SVG!"),
                Err(err) => self.set_toast(ctx, format!("SVG export failed: {err}")),
            }
        }
    }

    fn do_export_png(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("diagram.png")
            .add_filter("PNG Image", &["png"])
            .save_file()
        {
            match export_png::export_scene_to_png_file(&path, &self.scene, self.dark_mode, 2.0) {
                Ok(()) => self.set_toast(ctx, "Exported PNG (2x HD)!"),
                Err(err) => self.set_toast(ctx, format!("PNG export failed: {err}")),
            }
        }
    }
    fn execute_picker_command(&mut self, ctx: &egui::Context, cmd: PickerCommand) {
        let vp = self.last_viewport;
        match cmd {
            PickerCommand::SelectTool(tool) => {
                self.interaction.cancel_uncommitted_preview(&mut self.scene);
                if tool != crate::engine::interaction::Tool::Eraser {
                    self.interaction.eraser_marked.clear();
                }
                self.interaction.tool = tool;
                self.picker.focus_zone = FocusZone::Canvas;
            }
            PickerCommand::Undo => {
                if let Some(prev) = self.history.undo(self.scene.elements.clone()) {
                    self.scene.elements = prev;
                    self.interaction.selected.clear();
                }
            }
            PickerCommand::Redo => {
                if let Some(next) = self.history.redo(self.scene.elements.clone()) {
                    self.scene.elements = next;
                    self.interaction.selected.clear();
                }
            }
            PickerCommand::Copy => {
                if !self.interaction.selected.is_empty() {
                    self.interaction.clipboard = self
                        .scene
                        .elements
                        .iter()
                        .filter(|e| self.interaction.selected.contains(&e.id))
                        .cloned()
                        .collect();
                }
            }
            PickerCommand::Cut => {
                if !self.interaction.selected.is_empty() {
                    self.interaction.clipboard = self
                        .scene
                        .elements
                        .iter()
                        .filter(|e| self.interaction.selected.contains(&e.id))
                        .cloned()
                        .collect();
                    self.history.record(self.scene.elements.clone());
                    let rm = self.interaction.selected.clone();
                    self.scene.remove_ids(&rm);
                    self.interaction.selected.clear();
                }
            }
            PickerCommand::Paste => {
                if !self.interaction.clipboard.is_empty() {
                    self.history.record(self.scene.elements.clone());
                    self.interaction.selected = self
                        .scene
                        .duplicate_elements(&self.interaction.clipboard, egui::Vec2::splat(24.0));
                }
            }
            PickerCommand::Duplicate => {
                if !self.interaction.selected.is_empty() {
                    self.history.record(self.scene.elements.clone());
                    let src: Vec<_> = self
                        .scene
                        .elements
                        .iter()
                        .filter(|e| self.interaction.selected.contains(&e.id))
                        .cloned()
                        .collect();
                    self.interaction.selected =
                        self.scene.duplicate_elements(&src, egui::Vec2::splat(24.0));
                }
            }
            PickerCommand::SelectAll => {
                self.interaction.selected = self
                    .scene
                    .elements
                    .iter()
                    .map(|e| e.id.clone())
                    .collect();
            }
            PickerCommand::Group => {
                if self.interaction.selected.len() > 1 {
                    self.history.record(self.scene.elements.clone());
                    self.scene.group_selection(&self.interaction.selected);
                }
            }
            PickerCommand::Ungroup => {
                if !self.interaction.selected.is_empty() {
                    self.history.record(self.scene.elements.clone());
                    self.scene.ungroup_selection(&self.interaction.selected);
                }
            }
            PickerCommand::DeleteSelection => {
                if !self.interaction.selected.is_empty() {
                    self.history.record(self.scene.elements.clone());
                    let rm = self.interaction.selected.clone();
                    self.scene.remove_ids(&rm);
                    self.interaction.selected.clear();
                }
            }
            PickerCommand::ZoomIn => {
                self.camera.zoom_at(1.15, vp.center(), vp);
            }
            PickerCommand::ZoomOut => {
                self.camera.zoom_at(1.0 / 1.15, vp.center(), vp);
            }
            PickerCommand::ZoomReset => {
                self.camera.set_zoom(1.0);
            }
            PickerCommand::ZoomFit => {
                if let Some(bounds) = self.scene.content_bounds() {
                    self.camera.fit_rect(bounds, vp, 64.0);
                }
            }
            PickerCommand::ToggleGrid => {
                self.scene.grid_style = self.scene.grid_style.cycle();
            }
            PickerCommand::ToggleSnap => {
                self.scene.snap_to_grid = !self.scene.snap_to_grid;
            }
            PickerCommand::ToggleLibrary => {
                self.sidebar.open = !self.sidebar.open;
                self.picker.focus_zone = if self.sidebar.open {
                    FocusZone::Sidebar
                } else {
                    FocusZone::Canvas
                };
            }
            PickerCommand::ToggleFocusZone => {
                if !self.sidebar.open {
                    self.sidebar.open = true;
                    self.picker.focus_zone = FocusZone::Sidebar;
                } else {
                    self.picker.focus_zone = match self.picker.focus_zone {
                        FocusZone::Canvas => FocusZone::Sidebar,
                        FocusZone::Sidebar => FocusZone::Canvas,
                    };
                }
            }
            PickerCommand::ToggleTheme => {
                self.toggle_dark_mode(ctx);
            }
            PickerCommand::ToggleMenu => {
                self.menu_open = !self.menu_open;
            }
            PickerCommand::ToggleHelp => {
                self.show_help = !self.show_help;
            }
            PickerCommand::NewCanvas => {
                self.history.record(self.scene.elements.clone());
                self.scene = Scene::default();
                self.scene_theme_override = None;
                self.sync_theme(ctx);
                self.interaction.selected.clear();
                self.current_file = None;
                self.camera.reset();
            }
            PickerCommand::OpenFile => {
                self.do_open(ctx);
            }
            PickerCommand::Save => {
                self.do_save(ctx, false);
            }
            PickerCommand::SaveAs => {
                self.do_save(ctx, true);
            }
            PickerCommand::ExportPng => {
                self.do_export_png(ctx);
            }
            PickerCommand::ExportSvg => {
                self.do_export_svg(ctx);
            }
        }
    }
}

impl eframe::App for RustcalidrawApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Re-apply theme whenever OS theme or preference changes
        self.sync_theme(ctx);

        // Process any incoming live MCP AI requests right away
        self.drain_mcp_requests(ctx);

        // Poll Ctrl Picker (hold-chord or tap-to-latch) strictly on left-hand QWERTY row & below
        let editing_text = self.interaction.editing_text_id.is_some() || self.command_palette.open;
        if let Some(cmd) = self.picker.poll(ctx, editing_text) {
            self.execute_picker_command(ctx, cmd);
        }

        // AutoCAD-style Spacebar Command Palette launcher (only when idle in Select & not typing;
        // when a drawing/chaining/eraser tool is active, Space confirms/unlocks that tool first!)
        if !ctx.wants_keyboard_input()
            && !editing_text
            && self.picker.focus_zone == FocusZone::Canvas
            && !self.picker.is_highlighted()
            && !self.interaction.is_active_tool_busy()
        {
            let open_cmd = ctx.input(|i| {
                !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt && i.key_pressed(Key::Space)
            });
            if open_cmd {
                self.command_palette.open_palette();
            }
        }

        // Secondary Alt+Shift+D dark mode toggle (home row key)
        if !ctx.wants_keyboard_input() && !editing_text {
            let toggle_dark_k = ctx.input(|i| {
                let ctrl = i.modifiers.ctrl || i.modifiers.command;
                i.modifiers.alt && i.modifiers.shift && !ctrl && i.key_pressed(Key::D)
            });
            if toggle_dark_k {
                self.toggle_dark_mode(ctx);
            }
        }

        let palette = ThemePalette::for_mode(self.dark_mode);

        // Right Object Library Sidebar
        let sidebar_res = show_library_sidebar(
            ctx,
            &mut self.sidebar,
            &mut self.custom_library,
            &mut self.scene,
            &mut self.history,
            &self.style,
            &mut self.interaction,
            &mut self.picker,
            &self.camera,
            &palette,
            self.dark_mode,
        );
        if sidebar_res.library_changed {
            let _ = project_json::save_user_library(&self.custom_library);
            self.set_toast(ctx, "Updated My Library");
        }

        // Main Infinite Canvas Central Panel
        let mut canvas_viewport = egui::Rect::NOTHING;
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let viewport = ui.max_rect();
                canvas_viewport = viewport;
                self.last_viewport = viewport;
                let response = ui.allocate_rect(viewport, Sense::click_and_drag());

                if response.clicked() || response.drag_started() {
                    self.picker.focus_zone = FocusZone::Canvas;
                }

                let allow_canvas_shortcuts = self.picker.focus_zone == FocusZone::Canvas
                    && !self.picker.is_highlighted()
                    && !self.command_palette.open;
                let show_connect_ports = self.picker.is_highlighted()
                    && !self.interaction.is_quick_connecting()
                    && !self.command_palette.open;

                let started_qc = handle_canvas_input(
                    ui,
                    &response,
                    viewport,
                    &mut self.camera,
                    &mut self.scene,
                    &mut self.history,
                    &mut self.style,
                    &mut self.interaction,
                    &self.custom_library,
                    allow_canvas_shortcuts,
                    show_connect_ports,
                );
                if started_qc {
                    self.picker.disarm();
                }

                let erasing = self.interaction.erasing_ids();
                let marquee = self.interaction.marquee_selection();
                let pointer_screen = ctx.input(|i| i.pointer.hover_pos());
                let pointer_over_canvas =
                    pointer_screen.is_some_and(|p| ctx.layer_id_at(p) == Some(ui.layer_id()));
                let overlay = RenderOverlayState {
                    selected: &self.interaction.selected,
                    editing_text_id: self.interaction.editing_text_id.as_deref(),
                    erasing_ids: &erasing,
                    bind_highlight_id: self.interaction.bind_highlight_id.as_deref(),
                    marquee_selection: marquee,
                    osnap_world: self.interaction.osnap_point,
                    show_eraser_pickbox: self.interaction.tool
                        == crate::engine::interaction::Tool::Eraser
                        && pointer_over_canvas
                        && !self.command_palette.open,
                    eraser_hovering_target: self.interaction.eraser_hover_id.is_some(),
                    show_connect_ports: self.picker.is_highlighted()
                        && !self.interaction.is_quick_connecting()
                        && !self.command_palette.open,
                    pointer_screen,
                    dark_mode: self.dark_mode,
                };

                render_canvas(
                    &ui.painter_at(viewport),
                    viewport,
                    &self.camera,
                    &self.scene,
                    &mut self.render_cache,
                    &overlay,
                );
            });

        // Inline on-canvas text editor
        show_inline_text_editor(
            ctx,
            canvas_viewport,
            &self.camera,
            &mut self.scene,
            &mut self.interaction,
            self.dark_mode,
        );

        // AutoCAD-style Spacebar Command Palette
        if let Some((title, action)) =
            show_command_palette(ctx, canvas_viewport, &mut self.command_palette, &palette)
        {
            match action {
                PaletteAction::Tool(tool) => {
                    self.interaction.cancel_uncommitted_preview(&mut self.scene);
                    if tool != crate::engine::interaction::Tool::Eraser {
                        self.interaction.eraser_marked.clear();
                    }
                    self.interaction.tool = tool;
                    self.picker.focus_zone = FocusZone::Canvas;
                    self.set_toast(ctx, format!("{} active — Space / Enter / Right-click to finish", title));
                }
                PaletteAction::Command(cmd) => {
                    self.execute_picker_command(ctx, cmd);
                }
                PaletteAction::SetGrid(gs) => {
                    self.scene.grid_style = gs;
                }
                PaletteAction::ClearCanvas => {
                    if !self.scene.elements.is_empty() {
                        self.history.record(self.scene.elements.clone());
                        self.scene.elements.clear();
                        self.interaction.selected.clear();
                        self.interaction.editing_text_id = None;
                    }
                }
            }
        }

        // Top Floating Excalidraw Chrome (Menu, Toolbar, Library button)
        let file_label = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let display_theme_pref = match self.scene_theme_override {
            Some(true) => ThemePreference::Dark,
            Some(false) => ThemePreference::Light,
            None => self.theme_preference,
        };

        let mcp_listening_port = self.mcp_server.as_ref().map(|s| s.port);
        let prev_tool = self.interaction.tool;
        let actions = show_top_chrome(
            ctx,
            canvas_viewport,
            &mut self.interaction,
            &palette,
            self.dark_mode,
            display_theme_pref,
            self.ui_scale,
            self.scene.view_background,
            self.scene.grid_style,
            self.scene.snap_to_grid,
            self.sidebar.open,
            &mut self.menu_open,
            &file_label,
            &self.picker,
            mcp_listening_port,
        );
        if self.interaction.tool != prev_tool {
            self.interaction.cancel_uncommitted_preview(&mut self.scene);
            if self.interaction.tool != crate::engine::interaction::Tool::Eraser {
                self.interaction.eraser_marked.clear();
            }
        }

        if actions.new_scene {
            self.history.record(self.scene.elements.clone());
            self.scene = Scene::default();
            self.scene_theme_override = None;
            self.sync_theme(ctx);
            self.interaction.selected.clear();
            self.current_file = None;
            self.camera.reset();
        }
        if actions.open_file {
            self.do_open(ctx);
        }
        if actions.save_file {
            self.do_save(ctx, false);
        }
        if actions.save_as {
            self.do_save(ctx, true);
        }
        if actions.export_svg {
            self.do_export_svg(ctx);
        }
        if actions.export_png {
            self.do_export_png(ctx);
        }
        if let Some(gs) = actions.set_grid_style {
            self.scene.grid_style = gs;
        }
        if actions.toggle_snap {
            self.scene.snap_to_grid = !self.scene.snap_to_grid;
        }
        if actions.toggle_theme {
            self.toggle_dark_mode(ctx);
        }
        if let Some(pref) = actions.set_theme_preference {
            self.set_theme_preference(ctx, pref);
        }
        if let Some(scale) = actions.set_ui_scale {
            self.set_ui_scale(ctx, scale);
        }
        if let Some(bg) = actions.set_canvas_bg {
            self.scene.view_background = bg;
        }
        if actions.clear_canvas {
            if !self.scene.elements.is_empty() {
                self.history.record(self.scene.elements.clone());
                self.scene.elements.clear();
                self.interaction.selected.clear();
                self.interaction.editing_text_id = None;
            }
        }
        if actions.toggle_library {
            self.sidebar.open = !self.sidebar.open;
        }
        if actions.toggle_help {
            self.show_help = !self.show_help;
        }
        if actions.toggle_mcp {
            self.toggle_mcp_server(ctx);
        }
        if actions.copy_mcp_config {
            self.copy_mcp_config(ctx);
        }

        // Refresh palette if theme toggled this frame
        let palette = ThemePalette::for_mode(self.dark_mode);

        // Left Floating Style Inspector
        show_style_inspector(
            ctx,
            canvas_viewport,
            &mut self.scene,
            &mut self.history,
            &mut self.style,
            &mut self.interaction,
            &palette,
            self.dark_mode,
        );

        // Expire toast if needed
        let now = ctx.input(|i| i.time);
        if self.toast.as_ref().is_some_and(|(_, exp)| now > *exp) {
            self.toast = None;
        }
        let toast_msg = self.toast.as_ref().map(|(m, _)| m.as_str());

        // Bottom Zoom, Undo/Redo, Hints, MCP Status & Shortcuts Modal
        let bottom_copy_mcp = show_bottom_chrome(
            ctx,
            canvas_viewport,
            &mut self.camera,
            &mut self.scene,
            &mut self.history,
            &mut self.interaction,
            &palette,
            &mut self.show_help,
            toast_msg,
            &self.picker,
            self.mcp_server.as_ref().map(|s| s.port),
        );
        if bottom_copy_mcp {
            self.copy_mcp_config(ctx);
        }
    }
}

fn viewport_theme_for(
    pref: ThemePreference,
    scene_override: Option<bool>,
) -> egui::SystemTheme {
    if let Some(dm) = scene_override {
        return if dm {
            egui::SystemTheme::Dark
        } else {
            egui::SystemTheme::Light
        };
    }
    match pref {
        ThemePreference::Light => egui::SystemTheme::Light,
        ThemePreference::Dark => egui::SystemTheme::Dark,
        ThemePreference::System => egui::SystemTheme::SystemDefault,
    }
}
