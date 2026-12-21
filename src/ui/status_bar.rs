use egui::{
    Area, Color32, Context, CornerRadius, Id, Margin, Order, Pos2, Rect, RichText, Stroke,
    StrokeKind, Ui, Vec2, Window,
};

use crate::engine::camera::Camera;
use crate::engine::interaction::{InteractionState, Tool};
use crate::engine::keyboard::{FocusZone, PickerLayer, PickerState, SHORTCUT_HELP_ROWS};
use crate::model::{History, Scene};
use crate::ui::theme::{draw_keycap_badge, ThemePalette};

#[allow(clippy::too_many_arguments)]
pub fn show_bottom_chrome(
    ctx: &Context,
    viewport: Rect,
    camera: &mut Camera,
    scene: &mut Scene,
    history: &mut History,
    state: &mut InteractionState,
    palette: &ThemePalette,
    show_help: &mut bool,
    status_toast: Option<&str>,
    picker: &PickerState,
    mcp_port: Option<u16>,
) -> bool {
    let mut copy_mcp_clicked = false;
    let actions_hl = picker.is_highlighted() && picker.layer == PickerLayer::Actions;

    // Bottom-Left Zoom + Undo/Redo pills
    Area::new(Id::new("bottom_left_controls"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(viewport.left() + 14.0, viewport.bottom() - 54.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Zoom pill
                palette.card_frame(Margin::symmetric(6, 5)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let out_r = small_btn(ui, "−", true, actions_hl, "W", palette, "Zoom out (Ctrl+W)");
                        if out_r.clicked() {
                            camera.zoom_at(1.0 / 1.15, viewport.center(), viewport);
                        }
                        let pct = format!("{}%", (camera.zoom * 100.0).round() as i32);
                        let reset_r = small_btn(ui, &pct, true, actions_hl, "R", palette, "Reset zoom 100% (Ctrl+R)");
                        if reset_r.clicked() {
                            camera.set_zoom(1.0);
                        }
                        let in_r = small_btn(ui, "+", true, actions_hl, "T", palette, "Zoom in (Ctrl+T)");
                        if in_r.clicked() {
                            camera.zoom_at(1.15, viewport.center(), viewport);
                        }
                        let has_content = scene.content_bounds().is_some();
                        let fit_r = small_btn(ui, "Fit", has_content, actions_hl, "F", palette, "Zoom to fit (Ctrl+F)");
                        if fit_r.clicked() {
                            if let Some(bounds) = scene.content_bounds() {
                                camera.fit_rect(bounds, viewport, 64.0);
                            }
                        }
                    });
                });

                ui.add_space(6.0);

                // Undo / Redo pill
                palette.card_frame(Margin::symmetric(6, 5)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let undo_r = small_btn(ui, "↩", history.can_undo(), actions_hl, "Z", palette, "Undo (Ctrl+Z)");
                        if undo_r.clicked() {
                            if let Some(prev) = history.undo(scene.elements.clone()) {
                                scene.elements = prev;
                                state.selected.clear();
                            }
                        }
                        let redo_r = small_btn(ui, "↪", history.can_redo(), actions_hl, "⇧Z", palette, "Redo (Ctrl+Shift+Z)");
                        if redo_r.clicked() {
                            if let Some(next) = history.redo(scene.elements.clone()) {
                                scene.elements = next;
                                state.selected.clear();
                            }
                        }
                    });
                });
            });
        });

    // Bottom-Center contextual tip or toast
    let hint_text: Option<String> = if let Some(msg) = status_toast {
        Some(msg.to_string())
    } else if state.is_quick_connecting() {
        Some("Click (or drop on) another box, circle, or object to link arrow  •  Esc / Right-click to cancel".to_string())
    } else if state.is_chaining_linear() {
        Some("Click next point to chain line (Shift: 15° snap)  •  Space / Enter / Right-click to finish".to_string())
    } else if state.tool == Tool::Eraser {
        let count = state.eraser_marked.len();
        if count > 0 {
            Some(format!(
                "Eraser Pickbox ({count} marked) — click or Blue/Green box to add  •  Space / Enter / Right-click to DELETE  •  Esc to cancel"
            ))
        } else {
            Some("Eraser Pickbox — click objects or Blue (L→R) / Green (R→L) box to mark  •  Space / Enter / Right-click to confirm  •  Esc to exit".to_string())
        }
    } else if picker.focus_zone == FocusZone::Sidebar {
        Some("Sidebar Left-Hand Mode: W A S D move • Q / E category • F search • Space drop • Esc canvas".to_string())
    } else {
        match state.tool {
            Tool::PlaceStencil(s) => Some(format!(
                "Left-click to stamp {}  •  Space / Enter / Right-click to finish",
                s.meta().name
            )),
            Tool::PlaceCustom(_) => Some("Left-click to stamp library item  •  Space / Enter / Right-click to finish".to_string()),
            Tool::Line | Tool::Arrow => {
                Some("Click start point → click end point → chains automatically  •  Space / Enter / Right-click to finish".to_string())
            }
            Tool::Rectangle | Tool::Diamond | Tool::Ellipse | Tool::Freedraw | Tool::Text => {
                Some("Two-click or drag to draw (stays active)  •  Space / Enter / Right-click to finish".to_string())
            }
            Tool::Select if state.selected.is_empty() && scene.elements.is_empty() => {
                Some("Space: Command Bar  •  Drag/2-click L→R Blue (Inside) / R→L Green (Touching)  •  Ctrl: Quick-Connect".to_string())
            }
            Tool::Select if state.selected.len() == 1 => {
                Some("Tab / double-click: edit text  •  Ctrl: quick-connect arrows  •  X: delete  •  Space: command bar".to_string())
            }
            _ => None,
        }
    };

    if let Some(hint) = hint_text {
        let est_w = (hint.len() as f32 * 6.5 + 32.0).min(viewport.width() - 360.0);
        if est_w > 120.0 {
            Area::new(Id::new("bottom_center_hint"))
                .order(Order::Foreground)
                .interactable(false)
                .fixed_pos(Pos2::new(
                    viewport.center().x - est_w * 0.5,
                    viewport.bottom() - 48.0,
                ))
                .show(ctx, |ui| {
                    palette.card_frame(Margin::symmetric(12, 6)).show(ui, |ui| {
                        ui.label(RichText::new(hint).size(11.5).color(palette.text_muted));
                    });
                });
        }
    }

    // Bottom-Right MCP Status Pill + Help button
    let right_w = if mcp_port.is_some() { 132.0 } else { 52.0 };
    Area::new(Id::new("bottom_right_help"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(viewport.right() - right_w, viewport.bottom() - 54.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if let Some(port) = mcp_port {
                    palette.card_frame(Margin::symmetric(8, 5)).show(ui, |ui| {
                        let resp = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("● MCP")
                                        .size(11.5)
                                        .strong()
                                        .color(Color32::from_rgb(34, 197, 94)),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(52.0, 28.0)),
                            )
                            .on_hover_text(format!(
                                "MCP AI Server listening on http://127.0.0.1:{port}/mcp — Click to copy MCP client config JSON"
                            ));
                        if resp.clicked() {
                            copy_mcp_clicked = true;
                        }
                    });
                }

                palette.card_frame(Margin::same(5)).show(ui, |ui| {
                    let help_r = small_btn(ui, "?", true, actions_hl, "⇧Q", palette, "Keyboard Shortcuts (Ctrl+Shift+Q)");
                    if help_r.clicked() {
                        *show_help = !*show_help;
                    }
                });
            });
        });

    if *show_help {
        Window::new("Rustcalidraw Shortcuts (Left-Hand Only)")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(show_help)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("All shortcuts stay on the left-hand side (Q–T, A–G, Z–B, Space, Tab, Ctrl, Shift) so your right hand stays on the mouse.")
                        .size(11.5)
                        .color(palette.text_muted),
                );
                ui.add_space(6.0);
                egui::Grid::new("shortcuts_grid")
                    .num_columns(2)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        for &(k, v) in SHORTCUT_HELP_ROWS {
                            ui.label(RichText::new(k).strong().monospace().color(palette.accent));
                            ui.label(RichText::new(v).color(palette.text_primary));
                            ui.end_row();
                        }
                    });
            });
    }

    copy_mcp_clicked
}

#[allow(clippy::too_many_arguments)]
fn small_btn(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    picker_hl: bool,
    keycap: &str,
    palette: &ThemePalette,
    tip: &str,
) -> egui::Response {
    let fg = if enabled {
        palette.text_primary
    } else {
        palette.text_muted
    };
    let resp = ui
        .add_enabled(
            enabled,
            egui::Button::new(RichText::new(label).size(13.0).color(fg))
                .fill(Color32::TRANSPARENT)
                .stroke(if picker_hl {
                    Stroke::new(1.0, palette.accent_stroke_subtle)
                } else {
                    Stroke::NONE
                })
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(28.0, 28.0)),
        )
        .on_hover_text(tip);

    if picker_hl {
        ui.painter().rect_stroke(
            resp.rect,
            CornerRadius::same(6),
            Stroke::new(1.0, palette.accent_stroke_subtle),
            StrokeKind::Inside,
        );
        draw_keycap_badge(
            ui.painter(),
            resp.rect.right_bottom() + Vec2::new(3.0, 3.0),
            keycap,
            true,
            enabled,
            palette,
        );
    }

    resp
}
