use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, Id, Key, Margin, Order, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::engine::camera::Camera;
use crate::engine::interaction::{spawn_library_payload, InteractionState, SidebarDragPayload, Tool};
use crate::engine::keyboard::{FocusZone, PickerState};
use crate::engine::renderer::draw_stencil_thumbnail;
use crate::model::{
    new_id, stencil_guide, CustomLibraryItem, ElementStyle, History, Scene, StencilCategory,
    StencilKind,
};
use crate::ui::theme::ThemePalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarFilter {
    All,
    Category(StencilCategory),
    MyLibrary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectedLibraryItem {
    Stencil(StencilKind),
    Custom(usize),
}

const FILTER_ORDER: &[SidebarFilter] = &[
    SidebarFilter::All,
    SidebarFilter::Category(StencilCategory::DataStorage),
    SidebarFilter::Category(StencilCategory::ComputeSystems),
    SidebarFilter::Category(StencilCategory::CloudNetwork),
    SidebarFilter::Category(StencilCategory::UsersActors),
    SidebarFilter::Category(StencilCategory::FlowchartNotes),
    SidebarFilter::MyLibrary,
];

pub struct LibrarySidebarState {
    pub open: bool,
    pub search: String,
    pub filter: SidebarFilter,
    pub new_item_name: String,
    pub inspected: Option<InspectedLibraryItem>,
    pub focused_index: usize,
    pub focus_search_requested: bool,
    pub last_cols: usize,
}

impl Default for LibrarySidebarState {
    fn default() -> Self {
        Self {
            open: true,
            search: String::new(),
            filter: SidebarFilter::All,
            new_item_name: String::new(),
            inspected: None,
            focused_index: 0,
            focus_search_requested: false,
            last_cols: 3,
        }
    }
}

pub struct SidebarResult {
    pub library_changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_library_sidebar(
    ctx: &Context,
    sidebar_state: &mut LibrarySidebarState,
    custom_library: &mut Vec<CustomLibraryItem>,
    scene: &mut Scene,
    history: &mut History,
    style: &ElementStyle,
    interaction: &mut InteractionState,
    picker: &mut PickerState,
    camera: &Camera,
    palette: &ThemePalette,
    dark_mode: bool,
) -> SidebarResult {
    let mut result = SidebarResult {
        library_changed: false,
    };

    if !sidebar_state.open {
        if picker.focus_zone == FocusZone::Sidebar {
            picker.focus_zone = FocusZone::Canvas;
        }
        return result;
    }

    // Guard stale custom index if items were removed
    if let Some(InspectedLibraryItem::Custom(idx)) = sidebar_state.inspected {
        if idx >= custom_library.len() {
            sidebar_state.inspected = None;
        }
    }

    let query = sidebar_state.search.trim().to_lowercase();
    let visible_items = collect_visible_items(sidebar_state.filter, &query, custom_library);
    if !visible_items.is_empty() && sidebar_state.focused_index >= visible_items.len() {
        sidebar_state.focused_index = visible_items.len() - 1;
    }

    let search_id = Id::new("library_sidebar_search_input");
    let search_focused = ctx.memory(|m| m.has_focus(search_id));

    // Full QWERTY-and-below keyboard navigation when Sidebar has focus
    if picker.focus_zone == FocusZone::Sidebar && !picker.is_highlighted() {
        if search_focused {
            let exit_search = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter));
            if exit_search {
                ctx.memory_mut(|m| m.surrender_focus(search_id));
            }
        } else if !ctx.wants_keyboard_input() {
            let cols = sidebar_state.last_cols.max(1);
            let mut drop_focused: Option<(InspectedLibraryItem, bool)> = None;
            let mut nav_changed = false;

            ctx.input(|i| {
                if i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt {
                    return;
                }
                if i.key_pressed(Key::Escape) {
                    picker.focus_zone = FocusZone::Canvas;
                    return;
                }
                if i.key_pressed(Key::F) {
                    sidebar_state.focus_search_requested = true;
                    return;
                }
                if i.key_pressed(Key::Q) {
                    let pos = FILTER_ORDER
                        .iter()
                        .position(|f| *f == sidebar_state.filter)
                        .unwrap_or(0);
                    let prev = (pos + FILTER_ORDER.len() - 1) % FILTER_ORDER.len();
                    sidebar_state.filter = FILTER_ORDER[prev];
                    sidebar_state.focused_index = 0;
                    nav_changed = true;
                    return;
                }
                if i.key_pressed(Key::E) {
                    let pos = FILTER_ORDER
                        .iter()
                        .position(|f| *f == sidebar_state.filter)
                        .unwrap_or(0);
                    let next = (pos + 1) % FILTER_ORDER.len();
                    sidebar_state.filter = FILTER_ORDER[next];
                    sidebar_state.focused_index = 0;
                    nav_changed = true;
                    return;
                }
                if visible_items.is_empty() {
                    return;
                }
                let max_idx = visible_items.len() - 1;
                if i.key_pressed(Key::D) || i.key_pressed(Key::ArrowRight) {
                    sidebar_state.focused_index = (sidebar_state.focused_index + 1).min(max_idx);
                    nav_changed = true;
                } else if i.key_pressed(Key::A) || i.key_pressed(Key::ArrowLeft) {
                    sidebar_state.focused_index = sidebar_state.focused_index.saturating_sub(1);
                    nav_changed = true;
                } else if i.key_pressed(Key::S) || i.key_pressed(Key::ArrowDown) {
                    sidebar_state.focused_index = (sidebar_state.focused_index + cols).min(max_idx);
                    nav_changed = true;
                } else if i.key_pressed(Key::W) || i.key_pressed(Key::ArrowUp) {
                    sidebar_state.focused_index = sidebar_state.focused_index.saturating_sub(cols);
                    nav_changed = true;
                } else if i.key_pressed(Key::Space) || i.key_pressed(Key::Enter) {
                    if let Some(&item) = visible_items.get(sidebar_state.focused_index) {
                        drop_focused = Some((item, i.modifiers.shift));
                    }
                }
            });

            if nav_changed {
                let updated = collect_visible_items(
                    sidebar_state.filter,
                    &sidebar_state.search.trim().to_lowercase(),
                    custom_library,
                );
                if let Some(&item) = updated.get(sidebar_state.focused_index) {
                    sidebar_state.inspected = Some(item);
                }
            } else if sidebar_state.inspected.is_none() {
                if let Some(&item) = visible_items.get(sidebar_state.focused_index) {
                    sidebar_state.inspected = Some(item);
                }
            }

            if let Some((item, keep_sidebar_focus)) = drop_focused {
                let payload = match item {
                    InspectedLibraryItem::Stencil(s) => SidebarDragPayload {
                        stencil: Some(s),
                        custom_idx: None,
                    },
                    InspectedLibraryItem::Custom(idx) => SidebarDragPayload {
                        stencil: None,
                        custom_idx: Some(idx),
                    },
                };
                spawn_library_payload(
                    payload,
                    camera.center,
                    scene,
                    history,
                    style,
                    interaction,
                    custom_library,
                );
                if !keep_sidebar_focus {
                    picker.focus_zone = FocusZone::Canvas;
                }
            }
        }
    }

    let sidebar_kb_active = picker.focus_zone == FocusZone::Sidebar;
    let kb_focused_item = if sidebar_kb_active {
        visible_items.get(sidebar_state.focused_index).copied()
    } else {
        None
    };

    egui::SidePanel::right("object_library_sidebar")
        .resizable(true)
        .default_width(304.0)
        .min_width(256.0)
        .max_width(440.0)
        .frame(
            egui::Frame::NONE
                .fill(palette.card_bg)
                .stroke(Stroke::new(
                    if sidebar_kb_active { 1.6 } else { 1.0 },
                    if sidebar_kb_active {
                        palette.accent
                    } else {
                        palette.card_border
                    },
                ))
                .inner_margin(Margin::same(12)),
        )
        .show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Object Library")
                        .size(16.0)
                        .strong()
                        .color(palette.text_primary),
                );
                if sidebar_kb_active {
                    egui::Frame::NONE
                        .fill(palette.accent)
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(5, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("KB")
                                    .size(9.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                        });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("✕").size(13.5).color(palette.text_muted),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Hide Library Sidebar (Ctrl+B)")
                        .clicked()
                    {
                        sidebar_state.open = false;
                        picker.focus_zone = FocusZone::Canvas;
                    }
                });
            });

            let subtitle = if sidebar_kb_active {
                "WASD move • Q/E cat • F search • Space drop • Esc canvas"
            } else {
                "Click for Chai-aur-Code note • Ctrl+Shift+B for left-hand KB"
            };
            ui.label(RichText::new(subtitle).size(10.8).color(palette.text_muted));
            ui.add_space(6.0);

            // Search input
            ui.horizontal(|ui| {
                let search_resp = ui.add(
                    TextEdit::singleline(&mut sidebar_state.search)
                        .id(search_id)
                        .desired_width(ui.available_width() - 28.0)
                        .hint_text("Search (F to focus, e.g. database)..."),
                );
                if sidebar_state.focus_search_requested {
                    search_resp.request_focus();
                    sidebar_state.focus_search_requested = false;
                }
                if !sidebar_state.search.is_empty() && ui.button("×").clicked() {
                    sidebar_state.search.clear();
                }
            });

            ui.add_space(6.0);

            // Category filter pills
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                filter_pill(ui, "All", SidebarFilter::All, &mut sidebar_state.filter, palette);
                filter_pill(
                    ui,
                    "Data / DB",
                    SidebarFilter::Category(StencilCategory::DataStorage),
                    &mut sidebar_state.filter,
                    palette,
                );
                filter_pill(
                    ui,
                    "Systems",
                    SidebarFilter::Category(StencilCategory::ComputeSystems),
                    &mut sidebar_state.filter,
                    palette,
                );
                filter_pill(
                    ui,
                    "Cloud",
                    SidebarFilter::Category(StencilCategory::CloudNetwork),
                    &mut sidebar_state.filter,
                    palette,
                );
                filter_pill(
                    ui,
                    "Users",
                    SidebarFilter::Category(StencilCategory::UsersActors),
                    &mut sidebar_state.filter,
                    palette,
                );
                filter_pill(
                    ui,
                    "Flowchart",
                    SidebarFilter::Category(StencilCategory::FlowchartNotes),
                    &mut sidebar_state.filter,
                    palette,
                );
                filter_pill(
                    ui,
                    &format!("My Library ({})", custom_library.len()),
                    SidebarFilter::MyLibrary,
                    &mut sidebar_state.filter,
                    palette,
                );
            });

            ui.add_space(6.0);

            // Save selection into My Library
            if !interaction.selected.is_empty() {
                egui::Frame::NONE
                    .fill(palette.hover_bg)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut sidebar_state.new_item_name)
                                    .desired_width(ui.available_width() - 72.0)
                                    .hint_text("Name selection..."),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ Save").size(12.0).color(Color32::WHITE),
                                    )
                                    .fill(palette.accent)
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                let selected_els: Vec<_> = scene
                                    .elements
                                    .iter()
                                    .filter(|e| interaction.selected.contains(&e.id))
                                    .cloned()
                                    .collect();
                                if !selected_els.is_empty() {
                                    let name = if sidebar_state.new_item_name.trim().is_empty() {
                                        format!("Custom Object {}", custom_library.len() + 1)
                                    } else {
                                        sidebar_state.new_item_name.trim().to_string()
                                    };
                                    custom_library.push(CustomLibraryItem {
                                        id: new_id(),
                                        name,
                                        elements: selected_els,
                                    });
                                    sidebar_state.new_item_name.clear();
                                    result.library_changed = true;
                                }
                            }
                        });
                    });
                ui.add_space(6.0);
            }

            ui.separator();

            let query = sidebar_state.search.trim().to_lowercase();
            let detail_reserve = if sidebar_state.inspected.is_some() {
                238.0
            } else {
                0.0
            };
            let list_max_h = (ui.available_height() - detail_reserve).max(120.0);

            egui::ScrollArea::vertical()
                .id_salt("library_items_scroll")
                .max_height(list_max_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Custom user library items
                    if matches!(sidebar_state.filter, SidebarFilter::All | SidebarFilter::MyLibrary)
                        && (!custom_library.is_empty()
                            || sidebar_state.filter == SidebarFilter::MyLibrary)
                    {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("My Library")
                                .size(12.0)
                                .strong()
                                .color(palette.text_muted),
                        );
                        if custom_library.is_empty() {
                            ui.label(
                                RichText::new("Select shapes on canvas and click '+ Save' above to build your reusable library.")
                                    .size(11.5)
                                    .color(palette.text_muted),
                            );
                        } else {
                            let mut remove_idx: Option<usize> = None;
                            for (idx, item) in custom_library.iter().enumerate() {
                                if !query.is_empty() && !item.name.to_lowercase().contains(&query) {
                                    continue;
                                }
                                let active = interaction.tool == Tool::PlaceCustom(idx);
                                let inspected =
                                    sidebar_state.inspected == Some(InspectedLibraryItem::Custom(idx));
                                ui.horizontal(|ui| {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width() - 28.0, 34.0),
                                        Sense::click_and_drag(),
                                    );
                                    let bg = if active || inspected {
                                        palette.active_bg
                                    } else if resp.hovered() {
                                        palette.hover_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(6),
                                        Stroke::new(
                                            if active || inspected { 1.5 } else { 1.0 },
                                            if active || inspected {
                                                palette.accent
                                            } else {
                                                palette.card_border
                                            },
                                        ),
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 10.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        format!("{} ({} objs)", item.name, item.elements.len()),
                                        FontId::proportional(12.0),
                                        palette.text_primary,
                                    );
                                    if resp.drag_started() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Custom(idx));
                                        interaction.sidebar_drag = Some(SidebarDragPayload {
                                            stencil: None,
                                            custom_idx: Some(idx),
                                        });
                                    } else if resp.double_clicked() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Custom(idx));
                                        spawn_library_payload(
                                            SidebarDragPayload {
                                                stencil: None,
                                                custom_idx: Some(idx),
                                            },
                                            camera.center,
                                            scene,
                                            history,
                                            style,
                                            interaction,
                                            custom_library,
                                        );
                                    } else if resp.clicked() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Custom(idx));
                                        interaction.tool = Tool::PlaceCustom(idx);
                                    }

                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new("🗑").size(12.0))
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                        )
                                        .on_hover_text("Remove from My Library")
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                });
                            }
                            if let Some(i) = remove_idx {
                                custom_library.remove(i);
                                result.library_changed = true;
                                if matches!(interaction.tool, Tool::PlaceCustom(_)) {
                                    interaction.tool = Tool::Select;
                                }
                                if matches!(
                                    sidebar_state.inspected,
                                    Some(InspectedLibraryItem::Custom(_))
                                ) {
                                    sidebar_state.inspected = None;
                                }
                            }
                        }
                        ui.add_space(6.0);
                    }

                    // Built-in Stencil Categories
                    for &cat in StencilCategory::ALL {
                        let include_cat = match sidebar_state.filter {
                            SidebarFilter::All => true,
                            SidebarFilter::Category(c) => c == cat,
                            SidebarFilter::MyLibrary => false,
                        };
                        if !include_cat {
                            continue;
                        }

                        let matching: Vec<StencilKind> = StencilKind::ALL
                            .iter()
                            .copied()
                            .filter(|s| {
                                let m = s.meta();
                                if m.category != cat {
                                    return false;
                                }
                                if query.is_empty() {
                                    return true;
                                }
                                m.name.to_lowercase().contains(&query)
                                    || m.keywords.iter().any(|k| k.contains(&query))
                            })
                            .collect();

                        if matching.is_empty() {
                            continue;
                        }

                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(cat.label())
                                .size(12.0)
                                .strong()
                                .color(palette.text_muted),
                        );
                        ui.add_space(3.0);

                        let cols = ((ui.available_width() / 86.0).floor() as usize).clamp(2, 4);
                        sidebar_state.last_cols = cols;
                        let card_w =
                            (ui.available_width() - (cols as f32 - 1.0) * 6.0) / (cols as f32);

                        for row in matching.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for &stencil in row {
                                    let meta = stencil.meta();
                                    let active = interaction.tool == Tool::PlaceStencil(stencil);
                                    let inspected = sidebar_state.inspected
                                        == Some(InspectedLibraryItem::Stencil(stencil));
                                    let kb_focused = kb_focused_item
                                        == Some(InspectedLibraryItem::Stencil(stencil));
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(card_w, 76.0),
                                        Sense::click_and_drag(),
                                    );

                                    let bg = if active || inspected || kb_focused {
                                        palette.active_bg
                                    } else if resp.hovered() {
                                        palette.hover_bg
                                    } else if dark_mode {
                                        Color32::from_rgb(26, 26, 32)
                                    } else {
                                        Color32::from_rgb(249, 249, 253)
                                    };
                                    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(8),
                                        Stroke::new(
                                            if kb_focused {
                                                2.2
                                            } else if active || inspected {
                                                1.6
                                            } else {
                                                1.0
                                            },
                                            if active || inspected || kb_focused {
                                                palette.accent
                                            } else {
                                                palette.card_border
                                            },
                                        ),
                                        StrokeKind::Inside,
                                    );

                                    let icon_rect = Rect::from_min_max(
                                        Pos2::new(rect.left() + 4.0, rect.top() + 3.0),
                                        Pos2::new(rect.right() - 4.0, rect.bottom() - 21.0),
                                    );
                                    draw_stencil_thumbnail(
                                        ui.painter(),
                                        icon_rect,
                                        stencil,
                                        dark_mode,
                                    );

                                    ui.painter().text(
                                        Pos2::new(rect.center().x, rect.bottom() - 10.5),
                                        Align2::CENTER_CENTER,
                                        meta.name,
                                        FontId::proportional(11.0),
                                        if active || inspected {
                                            palette.active_fg
                                        } else {
                                            palette.text_primary
                                        },
                                    );

                                    let resp = resp.on_hover_text(format!(
                                        "{} — Click for Chai-aur-Code note & place, or drag onto canvas",
                                        meta.name
                                    ));

                                    if resp.drag_started() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Stencil(stencil));
                                        interaction.sidebar_drag = Some(SidebarDragPayload {
                                            stencil: Some(stencil),
                                            custom_idx: None,
                                        });
                                    } else if resp.double_clicked() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Stencil(stencil));
                                        spawn_library_payload(
                                            SidebarDragPayload {
                                                stencil: Some(stencil),
                                                custom_idx: None,
                                            },
                                            camera.center,
                                            scene,
                                            history,
                                            style,
                                            interaction,
                                            custom_library,
                                        );
                                    } else if resp.clicked() {
                                        sidebar_state.inspected =
                                            Some(InspectedLibraryItem::Stencil(stencil));
                                        interaction.tool = Tool::PlaceStencil(stencil);
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                });

            // Pinned Chai aur Code Quick-Explainer Card at the bottom of the sidebar
            if let Some(inspected_item) = sidebar_state.inspected {
                ui.add_space(6.0);
                let mut close_card = false;
                let mut drop_now = false;

                let card_fill = if dark_mode {
                    Color32::from_rgb(16, 16, 22)
                } else {
                    Color32::from_rgb(248, 247, 255)
                };

                egui::Frame::NONE
                    .fill(card_fill)
                    .stroke(Stroke::new(1.25, palette.accent))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        match inspected_item {
                            InspectedLibraryItem::Stencil(stencil) => {
                                let meta = stencil.meta();
                                let guide = stencil_guide(stencil);

                                // Header row: thumbnail + title + category + close
                                ui.horizontal(|ui| {
                                    let (thumb_rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(34.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        thumb_rect,
                                        CornerRadius::same(6),
                                        palette.card_bg,
                                    );
                                    draw_stencil_thumbnail(
                                        ui.painter(),
                                        thumb_rect,
                                        stencil,
                                        dark_mode,
                                    );

                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(
                                            RichText::new(meta.name)
                                                .size(13.5)
                                                .strong()
                                                .color(palette.text_primary),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "Chai aur Code • {}",
                                                meta.category.label()
                                            ))
                                            .size(10.5)
                                            .color(palette.accent),
                                        );
                                    });

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::TOP),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("✕")
                                                            .size(12.0)
                                                            .color(palette.text_muted),
                                                    )
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                                )
                                                .on_hover_text("Close note")
                                                .clicked()
                                            {
                                                close_card = true;
                                            }
                                        },
                                    );
                                });

                                ui.add_space(5.0);

                                egui::ScrollArea::vertical()
                                    .id_salt("chai_note_scroll")
                                    .max_height(126.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(guide.explanation)
                                                .size(12.0)
                                                .color(palette.text_primary),
                                        );

                                        ui.add_space(5.0);

                                        // Real-world example pills
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                                            for &ex in guide.examples {
                                                egui::Frame::NONE
                                                    .fill(palette.active_bg)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .inner_margin(Margin::symmetric(6, 2))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new(ex)
                                                                .size(10.5)
                                                                .color(palette.active_fg),
                                                        );
                                                    });
                                            }
                                        });

                                        ui.add_space(5.0);

                                        // Chai Tip
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.label(
                                                RichText::new("Chai Tip:")
                                                    .size(11.0)
                                                    .strong()
                                                    .color(palette.accent),
                                            );
                                            ui.label(
                                                RichText::new(guide.chai_tip)
                                                    .size(11.0)
                                                    .italics()
                                                    .color(palette.text_muted),
                                            );
                                        });
                                    });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("+ Drop on Canvas")
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.accent)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        drop_now = true;
                                    }
                                    ui.label(
                                        RichText::new("or click canvas")
                                            .size(10.5)
                                            .color(palette.text_muted),
                                    );
                                });
                            }
                            InspectedLibraryItem::Custom(idx) => {
                                if let Some(item) = custom_library.get(idx) {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&item.name)
                                                .size(13.5)
                                                .strong()
                                                .color(palette.text_primary),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("✕")
                                                                .size(12.0)
                                                                .color(palette.text_muted),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE),
                                                    )
                                                    .clicked()
                                                {
                                                    close_card = true;
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Haanji! Yeh aapka khud ka reusable component hai ({} objects). Jab bhi architecture mein repeat karna ho, drag karo ya seedha canvas pe chipka do!",
                                            item.elements.len()
                                        ))
                                        .size(11.5)
                                        .color(palette.text_primary),
                                    );
                                    ui.add_space(6.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("+ Drop on Canvas")
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.accent)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        drop_now = true;
                                    }
                                }
                            }
                        }
                    });

                if drop_now {
                    let payload = match inspected_item {
                        InspectedLibraryItem::Stencil(s) => SidebarDragPayload {
                            stencil: Some(s),
                            custom_idx: None,
                        },
                        InspectedLibraryItem::Custom(idx) => SidebarDragPayload {
                            stencil: None,
                            custom_idx: Some(idx),
                        },
                    };
                    spawn_library_payload(
                        payload,
                        camera.center,
                        scene,
                        history,
                        style,
                        interaction,
                        custom_library,
                    );
                }
                if close_card {
                    sidebar_state.inspected = None;
                }
            }
        });

    // Floating ghost preview while dragging from sidebar onto canvas
    if let Some(payload) = &interaction.sidebar_drag {
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            Area::new(Id::new("sidebar_drag_ghost"))
                .order(Order::Tooltip)
                .interactable(false)
                .fixed_pos(pos - Vec2::new(44.0, 44.0))
                .show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(10),
                        palette.accent_fill_subtle,
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(10),
                        Stroke::new(1.5, palette.accent),
                        StrokeKind::Inside,
                    );
                    if let Some(stencil) = payload.stencil {
                        draw_stencil_thumbnail(ui.painter(), rect.shrink(6.0), stencil, dark_mode);
                    } else if let Some(idx) = payload.custom_idx {
                        if let Some(item) = custom_library.get(idx) {
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                &item.name,
                                FontId::proportional(12.0),
                                palette.text_primary,
                            );
                        }
                    }
                });
        }
    }

    result
}

fn filter_pill(
    ui: &mut Ui,
    label: &str,
    target: SidebarFilter,
    current: &mut SidebarFilter,
    palette: &ThemePalette,
) {
    let active = *current == target;
    let btn = egui::Button::new(
        RichText::new(label)
            .size(11.0)
            .color(if active {
                palette.active_fg
            } else {
                palette.text_muted
            }),
    )
    .fill(if active {
        palette.active_bg
    } else {
        Color32::TRANSPARENT
    })
    .stroke(Stroke::new(
        1.0,
        if active {
            palette.accent
        } else {
            palette.card_border
        },
    ))
    .corner_radius(CornerRadius::same(12));
    if ui.add(btn).clicked() {
        *current = target;
    }
}

fn collect_visible_items(
    filter: SidebarFilter,
    query: &str,
    custom_library: &[CustomLibraryItem],
) -> Vec<InspectedLibraryItem> {
    let mut out = Vec::new();
    if matches!(filter, SidebarFilter::All | SidebarFilter::MyLibrary) {
        for (idx, item) in custom_library.iter().enumerate() {
            if query.is_empty() || item.name.to_lowercase().contains(query) {
                out.push(InspectedLibraryItem::Custom(idx));
            }
        }
    }
    for &cat in StencilCategory::ALL {
        let include = match filter {
            SidebarFilter::All => true,
            SidebarFilter::Category(c) => c == cat,
            SidebarFilter::MyLibrary => false,
        };
        if !include {
            continue;
        }
        for &s in StencilKind::ALL {
            let m = s.meta();
            if m.category != cat {
                continue;
            }
            if query.is_empty()
                || m.name.to_lowercase().contains(query)
                || m.keywords.iter().any(|k| k.contains(query))
            {
                out.push(InspectedLibraryItem::Stencil(s));
            }
        }
    }
    out
}
