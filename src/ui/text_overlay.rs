use egui::{Area, Color32, Context, FontId, Frame, Id, Key, Order, Pos2, Rect, Stroke, TextEdit};

use crate::engine::camera::Camera;
use crate::engine::interaction::InteractionState;
use crate::model::{ElementKind, Scene};
use crate::ui::theme::ThemePalette;

pub fn show_inline_text_editor(
    ctx: &Context,
    viewport: Rect,
    camera: &Camera,
    scene: &mut Scene,
    state: &mut InteractionState,
    dark_mode: bool,
) {
    let Some(edit_id) = state.editing_text_id.clone() else {
        return;
    };

    let Some(el) = scene.get_mut(&edit_id) else {
        state.editing_text_id = None;
        return;
    };

    let font_px = (el.font_size * camera.zoom).clamp(10.0, 140.0);
    let font_id = FontId::new(font_px, el.font_family.egui_family());
    let text_color = el.stroke_color.adapted_for_theme(dark_mode).to_color32(el.opacity);
    let rect = el.local_rect();

    let anchor_world = match el.kind {
        ElementKind::Text => rect.left_top(),
        ElementKind::Stencil { stencil } => stencil.label_anchor_pos(rect),
        _ => el.center(),
    };
    let screen_anchor = camera.world_to_screen(anchor_world, viewport);

    let est_lines = el.label.split('\n').count().max(1);
    let max_chars = el
        .label
        .split('\n')
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(6)
        .max(8);

    let box_w = ((max_chars as f32) * font_px * 0.62 + 36.0).clamp(120.0, 520.0);
    let box_h = ((est_lines as f32) * font_px * 1.35 + 16.0).clamp(font_px * 1.5, 320.0);

    let area_pos = match el.kind {
        ElementKind::Text => Pos2::new(screen_anchor.x - 4.0, screen_anchor.y - 4.0),
        _ => Pos2::new(screen_anchor.x - box_w * 0.5, screen_anchor.y - box_h * 0.5),
    };

    let mut should_commit = false;
    let palette = ThemePalette::for_mode(dark_mode);
    let bg_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(16, 16, 20, 240)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 235)
    };

    Area::new(Id::new("inline_canvas_text_editor"))
        .order(Order::Foreground)
        .fixed_pos(area_pos)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(bg_fill)
                .stroke(Stroke::new(1.25, palette.accent))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    let output = TextEdit::multiline(&mut el.label)
                        .id(Id::new("inline_text_edit_widget"))
                        .font(font_id.clone())
                        .text_color(text_color)
                        .frame(false)
                        .desired_width(box_w)
                        .desired_rows(est_lines.min(12))
                        .hint_text("Type text...")
                        .show(ui);

                    let opened_this_frame = state.text_just_opened;
                    if state.text_just_opened {
                        output.response.request_focus();
                        state.text_just_opened = false;
                    }

                    if output.response.changed() {
                        if matches!(el.kind, ElementKind::Text) {
                            let new_lines = el.label.split('\n').count().max(1);
                            let longest = el
                                .label
                                .split('\n')
                                .map(|l| l.chars().count())
                                .max()
                                .unwrap_or(1)
                                .max(1);
                            el.width = ((longest as f32) * el.font_size * 0.56 + 16.0).max(32.0);
                            el.height = ((new_lines as f32) * el.font_size * 1.28 + 8.0).max(el.font_size * 1.3);
                        }
                        el.bump_version();
                    }

                    let escape_or_ctrl_enter = ui.input(|i| {
                        i.key_pressed(Key::Escape)
                            || (i.key_pressed(Key::Enter) && (i.modifiers.ctrl || i.modifiers.command))
                    });
                    if escape_or_ctrl_enter {
                        should_commit = true;
                    }
                    // Clicking outside loses focus after initial frame
                    if output.response.lost_focus() && !opened_this_frame {
                        should_commit = true;
                    }
                });
        });

    if should_commit {
        state.commit_text_edit(scene);
    }
}
