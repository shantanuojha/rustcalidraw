use egui::{Area, Color32, Context, CornerRadius, Id, Margin, Order, Pos2, RichText, Sense, Slider, Stroke, StrokeKind, Ui, Vec2};

use crate::engine::interaction::{InteractionState, Tool};
use crate::model::{
    Arrowhead, ColorRgba, EdgeStyle, ElementKind, ElementStyle, FillStyle, FontFamily, History,
    Scene, StrokeStyle, TextAlign,
};
use crate::ui::theme::ThemePalette;

const STROKE_SWATCHES: &[ColorRgba] = &[
    ColorRgba::BLACK,
    ColorRgba::RED,
    ColorRgba::GREEN,
    ColorRgba::BLUE,
    ColorRgba::ORANGE,
    ColorRgba::PURPLE,
];

const FILL_SWATCHES: &[ColorRgba] = &[
    ColorRgba::TRANSPARENT,
    ColorRgba::FILL_RED,
    ColorRgba::FILL_GREEN,
    ColorRgba::FILL_BLUE,
    ColorRgba::FILL_YELLOW,
    ColorRgba::FILL_PURPLE,
    ColorRgba::FILL_GRAY,
];

#[allow(clippy::too_many_arguments)]
pub fn show_style_inspector(
    ctx: &Context,
    viewport: egui::Rect,
    scene: &mut Scene,
    history: &mut History,
    style: &mut ElementStyle,
    state: &mut InteractionState,
    palette: &ThemePalette,
    dark_mode: bool,
) {
    let has_selection = !state.selected.is_empty();
    if !has_selection && !state.tool.is_drawing_tool() {
        return;
    }

    let show_text_controls = state.tool == Tool::Text
        || state
            .selected
            .iter()
            .filter_map(|id| scene.get(id))
            .any(|e| e.supports_label());

    let show_arrow_controls = state.tool == Tool::Arrow
        || state
            .selected
            .iter()
            .filter_map(|id| scene.get(id))
            .any(|e| matches!(e.kind, ElementKind::Arrow { .. }));

    Area::new(Id::new("left_style_inspector"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(viewport.left() + 14.0, viewport.top() + 72.0))
        .show(ctx, |ui| {
            palette.card_frame(Margin::same(11)).show(ui, |ui| {
                ui.set_width(198.0);
                egui::ScrollArea::vertical()
                    .max_height((viewport.height() - 155.0).max(200.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;

                        // Stroke color
                        section_label(ui, "Stroke", palette);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                            for &c in STROKE_SWATCHES {
                                if color_swatch(ui, c, style.stroke_color == c, palette, dark_mode) {
                                    style.stroke_color = c;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.stroke_color = c;
                                    });
                                }
                            }
                            let mut c32 = style.stroke_color.adapted_for_theme(dark_mode).to_color32(1.0);
                            if ui.color_edit_button_srgba(&mut c32).changed() {
                                let nc = ColorRgba::rgba(c32.r(), c32.g(), c32.b(), 255)
                                    .unadapt_from_theme(dark_mode);
                                style.stroke_color = nc;
                                apply_to_selected(scene, history, &state.selected, |el| {
                                    el.stroke_color = nc;
                                });
                            }
                        });

                        // Background color
                        section_label(ui, "Background", palette);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                            for &c in FILL_SWATCHES {
                                if color_swatch(ui, c, style.background_color == c, palette, dark_mode) {
                                    style.background_color = c;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.background_color = c;
                                    });
                                }
                            }
                            let mut c32 = if style.background_color.is_transparent() {
                                palette.transparent_swatch_bg
                            } else {
                                style.background_color.adapted_for_theme(dark_mode).to_color32(1.0)
                            };
                            if ui.color_edit_button_srgba(&mut c32).changed() {
                                let nc = ColorRgba::rgba(c32.r(), c32.g(), c32.b(), 255)
                                    .unadapt_from_theme(dark_mode);
                                style.background_color = nc;
                                apply_to_selected(scene, history, &state.selected, |el| {
                                    el.background_color = nc;
                                });
                            }
                        });

                        // Fill style
                        section_label(ui, "Fill", palette);
                        ui.horizontal(|ui| {
                            for (fs, lbl) in [
                                (FillStyle::Hachure, "Hachure"),
                                (FillStyle::CrossHatch, "Cross"),
                                (FillStyle::Solid, "Solid"),
                            ] {
                                if choice_chip(ui, lbl, style.fill_style == fs, palette) {
                                    style.fill_style = fs;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.fill_style = fs;
                                    });
                                }
                            }
                        });

                        // Stroke width
                        section_label(ui, "Stroke width", palette);
                        ui.horizontal(|ui| {
                            for (w, lbl) in [(1.5, "Thin"), (2.5, "Bold"), (4.5, "Extra")] {
                                let active = (style.stroke_width - w).abs() < 0.4;
                                if choice_chip(ui, lbl, active, palette) {
                                    style.stroke_width = w;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.stroke_width = w;
                                    });
                                }
                            }
                        });

                        // Stroke style
                        section_label(ui, "Stroke style", palette);
                        ui.horizontal(|ui| {
                            for (ss, lbl) in [
                                (StrokeStyle::Solid, "Solid"),
                                (StrokeStyle::Dashed, "Dashed"),
                                (StrokeStyle::Dotted, "Dotted"),
                            ] {
                                if choice_chip(ui, lbl, style.stroke_style == ss, palette) {
                                    style.stroke_style = ss;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.stroke_style = ss;
                                    });
                                }
                            }
                        });

                        // Sloppiness / Roughness
                        section_label(ui, "Sloppiness", palette);
                        ui.horizontal(|ui| {
                            for (r, lbl) in [(0.0, "Clean"), (1.0, "Artist"), (2.0, "Sketch")] {
                                let active = (style.roughness - r).abs() < 0.25;
                                if choice_chip(ui, lbl, active, palette) {
                                    style.roughness = r;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.roughness = r;
                                    });
                                }
                            }
                        });

                        // Edges
                        section_label(ui, "Edges", palette);
                        ui.horizontal(|ui| {
                            for (e, lbl) in [(EdgeStyle::Sharp, "Sharp"), (EdgeStyle::Rounded, "Round")] {
                                if choice_chip(ui, lbl, style.edges == e, palette) {
                                    style.edges = e;
                                    apply_to_selected(scene, history, &state.selected, |el| {
                                        el.edges = e;
                                    });
                                }
                            }
                        });

                        // Arrowheads
                        if show_arrow_controls {
                            section_label(ui, "End Arrowhead", palette);
                            ui.horizontal_wrapped(|ui| {
                                for (ah, lbl) in [
                                    (Arrowhead::None, "None"),
                                    (Arrowhead::Arrow, "→"),
                                    (Arrowhead::Triangle, "▶"),
                                    (Arrowhead::Bar, "|"),
                                    (Arrowhead::Dot, "●"),
                                ] {
                                    if choice_chip(ui, lbl, style.end_arrowhead == ah, palette) {
                                        style.end_arrowhead = ah;
                                        apply_to_selected(scene, history, &state.selected, |el| {
                                            if let ElementKind::Arrow { end_arrowhead, .. } = &mut el.kind {
                                                *end_arrowhead = ah;
                                            }
                                        });
                                    }
                                }
                            });
                        }

                        // Typography
                        if show_text_controls {
                            section_label(ui, "Font family", palette);
                            ui.horizontal(|ui| {
                                for (ff, lbl) in [
                                    (FontFamily::HandDrawn, "Hand"),
                                    (FontFamily::Normal, "Normal"),
                                    (FontFamily::Code, "Code"),
                                ] {
                                    if choice_chip(ui, lbl, style.font_family == ff, palette) {
                                        style.font_family = ff;
                                        apply_to_selected(scene, history, &state.selected, |el| {
                                            el.font_family = ff;
                                        });
                                    }
                                }
                            });

                            section_label(ui, "Font size", palette);
                            ui.horizontal(|ui| {
                                for (sz, lbl) in [(14.0, "S"), (20.0, "M"), (28.0, "L"), (38.0, "XL")] {
                                    let active = (style.font_size - sz).abs() < 2.0;
                                    if choice_chip(ui, lbl, active, palette) {
                                        style.font_size = sz;
                                        apply_to_selected(scene, history, &state.selected, |el| {
                                            el.font_size = sz;
                                        });
                                    }
                                }
                            });

                            section_label(ui, "Text align", palette);
                            ui.horizontal(|ui| {
                                for (al, lbl) in [
                                    (TextAlign::Left, "Left"),
                                    (TextAlign::Center, "Center"),
                                    (TextAlign::Right, "Right"),
                                ] {
                                    if choice_chip(ui, lbl, style.text_align == al, palette) {
                                        style.text_align = al;
                                        apply_to_selected(scene, history, &state.selected, |el| {
                                            el.text_align = al;
                                        });
                                    }
                                }
                            });
                        }

                        // Opacity
                        section_label(ui, "Opacity", palette);
                        let mut pct = (style.opacity * 100.0).round() as i32;
                        let slider = ui.add(Slider::new(&mut pct, 10..=100).suffix("%"));
                        if slider.changed() {
                            let op = (pct as f32) / 100.0;
                            style.opacity = op;
                            for id in &state.selected {
                                if let Some(el) = scene.get_mut(id) {
                                    el.opacity = op;
                                    el.bump_version();
                                }
                            }
                        }

                        // Layers & Selection Actions
                        if has_selection {
                            ui.separator();
                            section_label(ui, "Layers", palette);
                            ui.horizontal(|ui| {
                                if choice_chip(ui, "Back", false, palette) {
                                    history.record(scene.elements.clone());
                                    scene.send_to_back(&state.selected);
                                }
                                if choice_chip(ui, "Down", false, palette) {
                                    history.record(scene.elements.clone());
                                    scene.send_backward(&state.selected);
                                }
                                if choice_chip(ui, "Up", false, palette) {
                                    history.record(scene.elements.clone());
                                    scene.bring_forward(&state.selected);
                                }
                                if choice_chip(ui, "Front", false, palette) {
                                    history.record(scene.elements.clone());
                                    scene.bring_to_front(&state.selected);
                                }
                            });

                            section_label(ui, "Actions", palette);
                            ui.horizontal_wrapped(|ui| {
                                if choice_chip(ui, "Duplicate", false, palette) {
                                    history.record(scene.elements.clone());
                                    let src: Vec<_> = scene
                                        .elements
                                        .iter()
                                        .filter(|e| state.selected.contains(&e.id))
                                        .cloned()
                                        .collect();
                                    state.selected = scene.duplicate_elements(&src, Vec2::splat(24.0));
                                }
                                if state.selected.len() > 1 && choice_chip(ui, "Group", false, palette) {
                                    history.record(scene.elements.clone());
                                    scene.group_selection(&state.selected);
                                }
                                if choice_chip(ui, "Delete", false, palette) {
                                    history.record(scene.elements.clone());
                                    let rm = state.selected.clone();
                                    scene.remove_ids(&rm);
                                    state.selected.clear();
                                }
                            });
                        }
                    });
            });
        });
}

fn section_label(ui: &mut Ui, text: &str, palette: &ThemePalette) {
    ui.label(RichText::new(text).size(11.0).color(palette.text_muted));
}

fn color_swatch(
    ui: &mut Ui,
    color: ColorRgba,
    selected: bool,
    palette: &ThemePalette,
    dark_mode: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if color.is_transparent() {
        // Theme-friendly transparent base + diagonal slash
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), palette.transparent_swatch_bg);
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_top()],
            Stroke::new(1.5, palette.transparent_swatch_slash),
        );
    } else {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(5),
            color.adapted_for_theme(dark_mode).to_color32(1.0),
        );
    }
    let border = if selected {
        Stroke::new(2.0, palette.accent)
    } else {
        Stroke::new(1.0, palette.card_border)
    };
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(5), border, StrokeKind::Inside);
    resp.clicked()
}

fn choice_chip(ui: &mut Ui, label: &str, active: bool, palette: &ThemePalette) -> bool {
    let bg = if active {
        palette.active_bg
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        palette.active_fg
    } else {
        palette.text_primary
    };
    let btn = egui::Button::new(RichText::new(label).size(11.5).color(fg))
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            if active { palette.accent } else { palette.card_border },
        ))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(34.0, 24.0));
    ui.add(btn).clicked()
}

fn apply_to_selected<F: Fn(&mut crate::model::Element)>(
    scene: &mut Scene,
    history: &mut History,
    selected: &std::collections::HashSet<String>,
    f: F,
) {
    if selected.is_empty() {
        return;
    }
    history.record(scene.elements.clone());
    for id in selected {
        if let Some(el) = scene.get_mut(id) {
            f(el);
            el.bump_version();
        }
    }
}
