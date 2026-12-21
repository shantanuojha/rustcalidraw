use egui::{Align2, Area, Color32, Context, CornerRadius, FontId, Id, Margin, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::engine::interaction::{InteractionState, Tool};
use crate::engine::keyboard::{PickerLayer, PickerState};
use crate::model::{ColorRgba, GridStyle};
use crate::ui::theme::{
    draw_keycap_badge, resolve_canvas_background, ThemePalette, ThemePreference, CANVAS_BG_PRESETS,
};

#[derive(Debug, Default)]
pub struct ToolbarActions {
    pub new_scene: bool,
    pub open_file: bool,
    pub save_file: bool,
    pub save_as: bool,
    pub export_png: bool,
    pub export_svg: bool,
    pub set_grid_style: Option<GridStyle>,
    pub toggle_snap: bool,
    pub toggle_theme: bool,
    pub set_theme_preference: Option<ThemePreference>,
    pub set_ui_scale: Option<f32>,
    pub set_canvas_bg: Option<Option<ColorRgba>>,
    pub clear_canvas: bool,
    pub toggle_library: bool,
    pub toggle_help: bool,
    pub toggle_mcp: bool,
    pub copy_mcp_config: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_top_chrome(
    ctx: &Context,
    viewport: Rect,
    state: &mut InteractionState,
    palette: &ThemePalette,
    dark_mode: bool,
    theme_preference: ThemePreference,
    ui_scale: f32,
    view_background: Option<ColorRgba>,
    grid_style: GridStyle,
    snap_to_grid: bool,
    sidebar_open: bool,
    menu_open: &mut bool,
    file_label: &str,
    picker: &PickerState,
    mcp_port: Option<u16>,
) -> ToolbarActions {
    let mut actions = ToolbarActions::default();
    let actions_hl = picker.is_highlighted() && picker.layer == PickerLayer::Actions;
    let tools_hl = picker.is_highlighted() && picker.layer == PickerLayer::Tools;

    // 1. Top-Left Menu Button + Dropdown
    Area::new(Id::new("top_left_menu"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(viewport.left() + 14.0, viewport.top() + 14.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                palette.card_frame(Margin::same(5)).show(ui, |ui| {
                    let btn = icon_pill_button(ui, Vec2::new(38.0, 38.0), *menu_open, actions_hl, palette, "Menu (Ctrl+Space)");
                    draw_hamburger_icon(ui.painter(), btn.rect, if *menu_open { palette.active_fg } else { palette.text_primary });
                    if actions_hl {
                        draw_keycap_badge(ui.painter(), btn.rect.right_bottom() + Vec2::new(2.0, 2.0), "SPC", true, true, palette);
                    }
                    if btn.clicked() {
                        *menu_open = !*menu_open;
                    }
                });

                if !file_label.is_empty() {
                    palette.card_frame(Margin::symmetric(10, 8)).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(file_label)
                                .size(12.5)
                                .color(palette.text_muted),
                        );
                    });
                }
            });

            if *menu_open {
                ui.add_space(6.0);
                palette.card_frame(Margin::same(8)).show(ui, |ui| {
                    ui.set_width(226.0);
                    if menu_row(ui, "New Canvas", "Ctrl+Shift+D", palette) {
                        actions.new_scene = true;
                        *menu_open = false;
                    }
                    if menu_row(ui, "Open File...", "Ctrl+Shift+C", palette) {
                        actions.open_file = true;
                        *menu_open = false;
                    }
                    if menu_row(ui, "Save", "Ctrl+S", palette) {
                        actions.save_file = true;
                        *menu_open = false;
                    }
                    if menu_row(ui, "Save As...", "Ctrl+Shift+S", palette) {
                        actions.save_as = true;
                        *menu_open = false;
                    }
                    ui.separator();
                    if menu_row(ui, "Export PNG...", "Ctrl+E", palette) {
                        actions.export_png = true;
                        *menu_open = false;
                    }
                    if menu_row(ui, "Export SVG...", "Ctrl+Shift+E", palette) {
                        actions.export_svg = true;
                        *menu_open = false;
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Grid")
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("Ctrl+Shift+F")
                                    .size(10.5)
                                    .color(palette.text_muted),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    if let Some(gs) = grid_style_segmented_control(ui, grid_style, palette) {
                        actions.set_grid_style = Some(gs);
                    }
                    ui.add_space(4.0);
                    let snap_lbl = if snap_to_grid { "✓ Snap to Grid" } else { "  Snap to Grid" };
                    if menu_row(ui, snap_lbl, "Ctrl+Shift+R", palette) {
                        actions.toggle_snap = true;
                    }
                    ui.separator();

                    // Theme segmented control: [ Light | Dark | System ]
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Theme")
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("Ctrl+Q")
                                    .size(10.5)
                                    .color(palette.text_muted),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    if let Some(chosen) = theme_segmented_control(ui, theme_preference, palette) {
                        actions.set_theme_preference = Some(chosen);
                    }

                    ui.add_space(7.0);
                    ui.label(
                        egui::RichText::new("UI Scale (HiDPI / 2K)")
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                    ui.add_space(3.0);
                    if let Some(sc) = ui_scale_segmented_control(ui, ui_scale, palette) {
                        actions.set_ui_scale = Some(sc);
                    }

                    ui.add_space(7.0);
                    ui.label(
                        egui::RichText::new("Canvas background")
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        for preset in CANVAS_BG_PRESETS {
                            let active = view_background == preset.value;
                            let preview = resolve_canvas_background(preset.value, dark_mode)
                                .to_color32(1.0);
                            let tip = if dark_mode {
                                preset.dark_label
                            } else {
                                preset.light_label
                            };
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), preview);
                            let stroke = if active {
                                Stroke::new(2.0, palette.accent)
                            } else {
                                Stroke::new(1.0, palette.card_border)
                            };
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(6),
                                stroke,
                                StrokeKind::Inside,
                            );
                            if resp.on_hover_text(tip).clicked() {
                                actions.set_canvas_bg = Some(preset.value);
                            }
                        }
                    });

                    ui.add_space(2.0);
                    ui.separator();
                    let mcp_lbl = match mcp_port {
                        Some(p) => format!("● MCP Server (:{p})"),
                        None => "○ MCP Server (Off)".to_string(),
                    };
                    if menu_row(ui, &mcp_lbl, "AI", palette) {
                        actions.toggle_mcp = true;
                    }
                    if menu_row(ui, "Copy MCP Config JSON", "", palette) {
                        actions.copy_mcp_config = true;
                        *menu_open = false;
                    }
                    ui.separator();
                    if menu_row(ui, "Keyboard Shortcuts", "Ctrl+Shift+Q", palette) {
                        actions.toggle_help = true;
                        *menu_open = false;
                    }
                    if menu_row(ui, "Clear Canvas", "", palette) {
                        actions.clear_canvas = true;
                        *menu_open = false;
                    }
                });
            }
        });

    // 2. Top-Center Floating Excalidraw Toolbar (100% LEFT-HAND QWERTY row & below; AutoCAD continuous draw!)
    let tools: &[(Tool, &str, &str)] = &[
        (Tool::Hand, "Hand / Pan — W (or Middle-Mouse drag)", "W"),
        (Tool::Select, "Selection — V (or Right-click to exit tool)", "V"),
        (Tool::Rectangle, "Rectangle — R (Right-click to finish)", "R"),
        (Tool::Diamond, "Diamond — D (Right-click to finish)", "D"),
        (Tool::Ellipse, "Ellipse — C (Right-click to finish)", "C"),
        (Tool::Arrow, "Smart Arrow — A (Right-click to finish)", "A"),
        (Tool::Line, "Line — S (Right-click to finish)", "S"),
        (Tool::Freedraw, "Draw (Pencil) — F (Right-click to finish)", "F"),
        (Tool::Text, "Text — T (Right-click to finish)", "T"),
        (Tool::Eraser, "Eraser — E (Right-click to finish)", "E"),
    ];

    let bar_est_w = 486.0;
    let bar_x = (viewport.center().x - bar_est_w * 0.5).max(viewport.left() + 72.0);
    Area::new(Id::new("top_center_toolbar"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(bar_x, viewport.top() + 14.0))
        .show(ctx, |ui| {
            palette.card_frame(Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    for &(tool, tooltip, key_hint) in tools {
                        let active = state.tool == tool;
                        let resp = icon_pill_button(ui, Vec2::new(42.0, 38.0), active, tools_hl, palette, tooltip);
                        let fg = if active {
                            palette.active_fg
                        } else {
                            palette.text_primary
                        };
                        draw_tool_icon(ui.painter(), resp.rect, tool, fg);

                        draw_keycap_badge(
                            ui.painter(),
                            resp.rect.right_bottom() + Vec2::new(1.0, 1.0),
                            key_hint,
                            tools_hl,
                            true,
                            palette,
                        );

                        if resp.clicked() {
                            state.tool = tool;
                        }
                    }
                });
            });

            // Live Ctrl Picker banner directly below toolbar when highlighted
            if picker.is_highlighted() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let msg = match picker.layer {
                        PickerLayer::Actions => {
                            if picker.latched {
                                "Ctrl Picker Armed (Actions) — press highlighted key  •  Tab: Tools  •  Ctrl / Esc: Cancel"
                            } else {
                                "Ctrl Picker (Actions) — press highlighted key  •  Tab: Tools"
                            }
                        }
                        PickerLayer::Tools => {
                            if picker.latched {
                                "Ctrl Picker Armed (Tools) — press W V R D C A S F T E  •  Tab: Actions  •  Esc: Cancel"
                            } else {
                                "Ctrl Picker (Tools) — press W V R D C A S F T E  •  Tab: Actions"
                            }
                        }
                    };
                    egui::Frame::NONE
                        .fill(palette.accent)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).size(11.5).strong().color(Color32::WHITE));
                        });
                });
            }
        });

    // 3. Top-Right Quick Dark-Mode Toggle + Library Toggle Button
    Area::new(Id::new("top_right_library_btn"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(viewport.right() - 182.0, viewport.top() + 14.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Compact 1-click Sun / Moon quick toggle
                palette.card_frame(Margin::same(5)).show(ui, |ui| {
                    let tip = if dark_mode {
                        "Switch to Light Mode (Ctrl+Q)"
                    } else {
                        "Switch to Dark Mode (Ctrl+Q)"
                    };
                    let resp = icon_pill_button(ui, Vec2::new(38.0, 38.0), false, actions_hl, palette, tip);
                    let icon_col = if resp.hovered() {
                        palette.accent
                    } else {
                        palette.text_primary
                    };
                    if dark_mode {
                        draw_sun_icon(ui.painter(), resp.rect, icon_col);
                    } else {
                        draw_moon_icon(ui.painter(), resp.rect, icon_col);
                    }
                    if actions_hl {
                        draw_keycap_badge(ui.painter(), resp.rect.right_bottom() + Vec2::new(2.0, 2.0), "Q", true, true, palette);
                    }
                    if resp.clicked() {
                        actions.toggle_theme = true;
                    }
                });

                // Library toggle button
                palette.card_frame(Margin::same(5)).show(ui, |ui| {
                    let resp = icon_pill_button(
                        ui,
                        Vec2::new(104.0, 38.0),
                        sidebar_open,
                        actions_hl,
                        palette,
                        "Toggle Object Library Sidebar (Ctrl+B)",
                    );
                    let fg = if sidebar_open {
                        palette.active_fg
                    } else {
                        palette.text_primary
                    };
                    let icon_rect = Rect::from_min_size(
                        Pos2::new(resp.rect.left() + 10.0, resp.rect.top() + 9.0),
                        Vec2::new(20.0, 20.0),
                    );
                    draw_library_icon(ui.painter(), icon_rect, fg);
                    ui.painter().text(
                        Pos2::new(resp.rect.left() + 36.0, resp.rect.center().y),
                        Align2::LEFT_CENTER,
                        "Library",
                        FontId::proportional(13.5),
                        fg,
                    );
                    if actions_hl {
                        draw_keycap_badge(ui.painter(), resp.rect.right_bottom() + Vec2::new(2.0, 2.0), "B", true, true, palette);
                    }
                    if resp.clicked() {
                        actions.toggle_library = true;
                    }
                });
            });
        });

    actions
}

fn icon_pill_button(
    ui: &mut Ui,
    size: Vec2,
    active: bool,
    picker_glow: bool,
    palette: &ThemePalette,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if active {
        palette.active_bg
    } else if resp.hovered() {
        palette.hover_bg
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    if picker_glow {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.1, palette.accent_stroke_subtle),
            StrokeKind::Inside,
        );
    }
    resp.on_hover_text(tooltip)
}

fn menu_row(ui: &mut Ui, label: &str, shortcut: &str, palette: &ThemePalette) -> bool {
    let desired = Vec2::new(ui.available_width(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
    }
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        palette.text_primary,
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(11.0),
            palette.text_muted,
        );
    }
    resp.clicked()
}

fn grid_style_segmented_control(
    ui: &mut Ui,
    current: GridStyle,
    palette: &ThemePalette,
) -> Option<GridStyle> {
    let mut chosen = None;
    let total_w = ui.available_width();
    let seg_w = ((total_w - 6.0) / 3.0).max(54.0);
    egui::Frame::NONE
        .fill(palette.input_bg)
        .stroke(Stroke::new(1.0, palette.card_border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (gs, label) in [
                    (GridStyle::Dots, "Dots"),
                    (GridStyle::Lines, "Grid"),
                    (GridStyle::Off, "Off"),
                ] {
                    let active = current == gs;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(seg_w, 24.0), Sense::click());
                    let bg = if active {
                        palette.active_bg
                    } else if resp.hovered() {
                        palette.hover_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                    if active {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(5),
                            Stroke::new(1.0, palette.accent),
                            StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(11.5),
                        if active {
                            palette.active_fg
                        } else {
                            palette.text_primary
                        },
                    );
                    if resp.clicked() {
                        chosen = Some(gs);
                    }
                }
            });
        });
    chosen
}

fn theme_segmented_control(
    ui: &mut Ui,
    current: ThemePreference,
    palette: &ThemePalette,
) -> Option<ThemePreference> {
    let mut chosen = None;
    let total_w = ui.available_width();
    let seg_w = ((total_w - 6.0) / 3.0).max(54.0);
    egui::Frame::NONE
        .fill(palette.input_bg)
        .stroke(Stroke::new(1.0, palette.card_border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (pref, label) in [
                    (ThemePreference::Light, "Light"),
                    (ThemePreference::Dark, "Dark"),
                    (ThemePreference::System, "System"),
                ] {
                    let active = current == pref;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(seg_w, 25.0), Sense::click());
                    let bg = if active {
                        palette.active_bg
                    } else if resp.hovered() {
                        palette.hover_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                    if active {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(5),
                            Stroke::new(1.0, palette.accent),
                            StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(12.0),
                        if active {
                            palette.active_fg
                        } else {
                            palette.text_primary
                        },
                    );
                    if resp.clicked() {
                        chosen = Some(pref);
                    }
                }
            });
        });
    chosen
}

fn draw_sun_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.6, color);
    painter.circle_stroke(c, 4.0, s);
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let (sin, cos) = angle.sin_cos();
        let a = Pos2::new(c.x + cos * 6.4, c.y + sin * 6.4);
        let b = Pos2::new(c.x + cos * 8.6, c.y + sin * 8.6);
        painter.line_segment([a, b], s);
    }
}

fn draw_moon_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.6, color);
    // Crescent moon drawn as an outer arc + inner cutout arc
    let mut pts = Vec::with_capacity(28);
    let r_out = 7.2;
    let start_out = -0.35 * std::f32::consts::PI;
    let end_out = 1.15 * std::f32::consts::PI;
    for i in 0..=14 {
        let t = i as f32 / 14.0;
        let a = start_out + (end_out - start_out) * t;
        pts.push(Pos2::new(c.x + a.cos() * r_out, c.y + a.sin() * r_out));
    }
    let inner_c = Pos2::new(c.x + 3.4, c.y - 2.6);
    let r_in = 5.8;
    let start_in = 0.92 * std::f32::consts::PI;
    let end_in = -0.25 * std::f32::consts::PI;
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        let a = start_in + (end_in - start_in) * t;
        pts.push(Pos2::new(
            inner_c.x + a.cos() * r_in,
            inner_c.y + a.sin() * r_in,
        ));
    }
    if let Some(&first) = pts.first() {
        pts.push(first);
    }
    painter.add(egui::Shape::line(pts, s));
}

fn draw_hamburger_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.8, color);
    for dy in [-5.0, 0.0, 5.0] {
        painter.line_segment([Pos2::new(c.x - 7.0, c.y + dy), Pos2::new(c.x + 7.0, c.y + dy)], s);
    }
}

fn draw_library_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = Stroke::new(1.4, color);
    let r = rect.shrink(1.5);
    let mid_x = r.center().x;
    let mid_y = r.center().y;
    let cell = Vec2::new(r.width() * 0.42, r.height() * 0.42);
    for (cx, cy) in [
        (r.left() + cell.x * 0.5, r.top() + cell.y * 0.5),
        (r.right() - cell.x * 0.5, r.top() + cell.y * 0.5),
        (r.left() + cell.x * 0.5, r.bottom() - cell.y * 0.5),
        (r.right() - cell.x * 0.5, r.bottom() - cell.y * 0.5),
    ] {
        let cr = Rect::from_center_size(Pos2::new(cx, cy), cell);
        painter.rect_stroke(cr, 1.5, s, StrokeKind::Inside);
    }
    let _ = (mid_x, mid_y);
}

fn ui_scale_segmented_control(
    ui: &mut Ui,
    current: f32,
    palette: &ThemePalette,
) -> Option<f32> {
    let mut chosen = None;
    let total_w = ui.available_width();
    let seg_w = ((total_w - 8.0) / 4.0).max(42.0);
    egui::Frame::NONE
        .fill(palette.input_bg)
        .stroke(Stroke::new(1.0, palette.card_border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (scale, label) in [(1.0_f32, "100%"), (1.20, "120%"), (1.35, "135%"), (1.50, "150%")] {
                    let active = (current - scale).abs() < 0.04;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(seg_w, 24.0), Sense::click());
                    let bg = if active {
                        palette.active_bg
                    } else if resp.hovered() {
                        palette.hover_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                    if active {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(5),
                            Stroke::new(1.0, palette.accent),
                            StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(11.0),
                        if active {
                            palette.active_fg
                        } else {
                            palette.text_primary
                        },
                    );
                    if resp.clicked() {
                        chosen = Some(scale);
                    }
                }
            });
        });
    chosen
}

fn draw_tool_icon(painter: &egui::Painter, rect: Rect, tool: Tool, color: Color32) {
    let c = Pos2::new(rect.center().x - 2.0, rect.center().y - 1.5);
    let s = Stroke::new(1.75, color);

    match tool {
        Tool::Hand => {
            // Crisp open-hand outline (palm + spaced fingers + thumb)
            let palm = Rect::from_center_size(Pos2::new(c.x + 0.5, c.y + 3.0), Vec2::new(10.5, 8.5));
            painter.rect_stroke(palm, 3.5, s, StrokeKind::Inside);
            for (dx, top_y) in [(-3.5, -5.5), (-0.8, -7.5), (1.9, -7.0), (4.5, -4.8)] {
                painter.line_segment(
                    [Pos2::new(c.x + dx, palm.top() + 0.5), Pos2::new(c.x + dx, c.y + top_y)],
                    s,
                );
            }
            // Thumb
            painter.line_segment(
                [Pos2::new(palm.left() + 0.5, c.y + 3.5), Pos2::new(c.x - 7.5, c.y + 0.5)],
                s,
            );
        }
        Tool::Select => {
            let pts = vec![
                Pos2::new(c.x - 5.5, c.y - 7.5),
                Pos2::new(c.x - 5.5, c.y + 6.5),
                Pos2::new(c.x - 1.2, c.y + 2.8),
                Pos2::new(c.x + 2.4, c.y + 8.0),
                Pos2::new(c.x + 4.4, c.y + 6.6),
                Pos2::new(c.x + 1.0, c.y + 1.6),
                Pos2::new(c.x + 6.5, c.y + 1.1),
                Pos2::new(c.x - 5.5, c.y - 7.5),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Tool::Rectangle => {
            let r = Rect::from_center_size(c, Vec2::new(15.5, 12.0));
            painter.rect_stroke(r, 2.5, s, StrokeKind::Inside);
        }
        Tool::Diamond => {
            let pts = vec![
                Pos2::new(c.x, c.y - 8.2),
                Pos2::new(c.x + 8.2, c.y),
                Pos2::new(c.x, c.y + 8.2),
                Pos2::new(c.x - 8.2, c.y),
                Pos2::new(c.x, c.y - 8.2),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Tool::Ellipse => {
            painter.circle_stroke(c, 7.6, s);
        }
        Tool::Arrow => {
            let a = Pos2::new(c.x - 7.5, c.y + 5.5);
            let b = Pos2::new(c.x + 7.5, c.y - 5.5);
            painter.line_segment([a, b], s);
            painter.line_segment([b, Pos2::new(b.x - 6.5, b.y - 0.5)], s);
            painter.line_segment([b, Pos2::new(b.x - 2.2, b.y + 6.0)], s);
        }
        Tool::Line => {
            painter.line_segment(
                [Pos2::new(c.x - 7.5, c.y + 6.0), Pos2::new(c.x + 7.5, c.y - 6.0)],
                s,
            );
        }
        Tool::Freedraw => {
            // Crisp angled pencil icon
            let pts = vec![
                Pos2::new(c.x - 7.0, c.y + 7.0),
                Pos2::new(c.x - 5.5, c.y + 2.0),
                Pos2::new(c.x + 3.5, c.y - 7.0),
                Pos2::new(c.x + 7.0, c.y - 3.5),
                Pos2::new(c.x - 2.0, c.y + 5.5),
                Pos2::new(c.x - 7.0, c.y + 7.0),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment(
                [Pos2::new(c.x + 1.0, c.y - 4.5), Pos2::new(c.x + 4.5, c.y - 1.0)],
                s,
            );
        }
        Tool::Text => {
            painter.text(c, Align2::CENTER_CENTER, "A", FontId::proportional(17.5), color);
        }
        Tool::Eraser => {
            let pts = vec![
                Pos2::new(c.x - 1.5, c.y - 6.8),
                Pos2::new(c.x + 7.8, c.y - 1.0),
                Pos2::new(c.x + 2.5, c.y + 6.8),
                Pos2::new(c.x - 6.8, c.y + 6.8),
                Pos2::new(c.x - 8.0, c.y + 2.4),
                Pos2::new(c.x - 1.5, c.y - 6.8),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([Pos2::new(c.x - 4.2, c.y - 1.0), Pos2::new(c.x + 4.5, c.y + 3.5)], s);
        }
        Tool::PlaceStencil(_) | Tool::PlaceCustom(_) => {}
    }
}
