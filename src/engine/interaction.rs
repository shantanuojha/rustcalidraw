use std::collections::{HashMap, HashSet};

use egui::{CursorIcon, Key, PointerButton, Pos2, Rect, Response, Ui, Vec2};

use crate::engine::camera::Camera;
use crate::engine::freedraw::should_append_point;
use crate::engine::renderer::{handle_screen_positions, hit_test_quick_connect_port, ResizeHandle};
use crate::model::{
    ArrowBinding, Arrowhead, CustomLibraryItem, Element, ElementId, ElementKind, ElementStyle,
    History, Scene, SelectionMode, StencilKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Hand,
    Select,
    Rectangle,
    Diamond,
    Ellipse,
    Arrow,
    Line,
    Freedraw,
    Text,
    Eraser,
    PlaceStencil(StencilKind),
    PlaceCustom(usize),
}

impl Tool {
    pub fn is_drawing_tool(self) -> bool {
        matches!(
            self,
            Tool::Rectangle
                | Tool::Diamond
                | Tool::Ellipse
                | Tool::Arrow
                | Tool::Line
                | Tool::Freedraw
                | Tool::Text
                | Tool::PlaceStencil(_)
                | Tool::PlaceCustom(_)
        )
    }
}

#[derive(Debug, Clone)]
pub enum DragMode {
    Idle,
    Panning {
        last_screen: Pos2,
    },
    /// AutoCAD-style directional selection box (Left→Right = Blue Window, Right→Left = Green Crossing).
    /// Supports both drag-and-release AND two-click ("two dots").
    Marquee {
        start_world: Pos2,
        current_world: Pos2,
        start_screen: Pos2,
        awaiting_second_click: bool,
        additive: bool,
        for_eraser: bool,
    },
    Moving {
        start_world: Pos2,
        orig_positions: HashMap<ElementId, (f32, f32)>,
        recorded_history: bool,
    },
    Resizing {
        handle: ResizeHandle,
        start_world: Pos2,
        orig_bounds: Rect,
        orig_rects: HashMap<ElementId, Rect>,
        recorded_history: bool,
    },
    Rotating {
        element_id: ElementId,
        center: Pos2,
        start_pointer_angle: f32,
        orig_angle: f32,
        recorded_history: bool,
    },
    /// Supports both drag-to-size AND AutoCAD two-click placement.
    CreatingShape {
        element_id: ElementId,
        start_world: Pos2,
        start_screen: Pos2,
        awaiting_second_click: bool,
    },
    /// AutoCAD-style chained line/arrow placement:
    /// Click 1 = Start, Click 2 = End + immediately starts next line from that endpoint!
    /// Space / Enter / Right-Click / Esc stops chaining cleanly.
    ChainingLinear {
        preview_id: ElementId,
        start_world: Pos2,
        start_screen: Pos2,
        is_arrow: bool,
        awaiting_end_click: bool,
    },
    QuickConnect {
        arrow_id: ElementId,
        source_id: ElementId,
        start_screen: Pos2,
        awaiting_click: bool,
    },
    DrawingFreehand {
        element_id: ElementId,
    },
}

#[derive(Debug, Clone)]
pub struct SidebarDragPayload {
    pub stencil: Option<StencilKind>,
    pub custom_idx: Option<usize>,
}

pub struct InteractionState {
    pub tool: Tool,
    pub selected: HashSet<ElementId>,
    pub drag_mode: DragMode,
    pub editing_text_id: Option<ElementId>,
    pub text_just_opened: bool,
    pub bind_highlight_id: Option<ElementId>,
    /// AutoCAD OSNAP endpoint indicator in world coordinates.
    pub osnap_point: Option<Pos2>,
    /// Elements marked for deletion in AutoCAD Pickbox `ERASE` mode (confirmed on Space/Enter/Right-Click).
    pub eraser_marked: HashSet<ElementId>,
    /// Live elements under an active Eraser Window/Crossing marquee before commit.
    pub eraser_preview: HashSet<ElementId>,
    /// Element currently hovered by the AutoCAD Eraser Pickbox.
    pub eraser_hover_id: Option<ElementId>,
    pub clipboard: Vec<Element>,
    pub sidebar_drag: Option<SidebarDragPayload>,
    pub last_click_time: f64,
    pub last_click_pos: Pos2,
}

impl Default for InteractionState {
    fn default() -> Self {
        Self {
            tool: Tool::Select,
            selected: HashSet::new(),
            drag_mode: DragMode::Idle,
            editing_text_id: None,
            text_just_opened: false,
            bind_highlight_id: None,
            osnap_point: None,
            eraser_marked: HashSet::new(),
            eraser_preview: HashSet::new(),
            eraser_hover_id: None,
            clipboard: Vec::new(),
            sidebar_drag: None,
            last_click_time: -10.0,
            last_click_pos: Pos2::ZERO,
        }
    }
}

impl InteractionState {
    pub fn is_quick_connecting(&self) -> bool {
        matches!(self.drag_mode, DragMode::QuickConnect { .. })
    }

    pub fn is_chaining_linear(&self) -> bool {
        matches!(self.drag_mode, DragMode::ChainingLinear { .. })
    }

    pub fn is_active_tool_busy(&self) -> bool {
        self.tool != Tool::Select || !matches!(self.drag_mode, DragMode::Idle)
    }

    pub fn marquee_selection(&self) -> Option<(Rect, SelectionMode)> {
        if let DragMode::Marquee {
            start_world,
            current_world,
            ..
        } = self.drag_mode
        {
            Some((
                Rect::from_two_pos(start_world, current_world),
                SelectionMode::from_drag(start_world.x, current_world.x),
            ))
        } else {
            None
        }
    }

    pub fn erasing_ids(&self) -> HashSet<ElementId> {
        let mut all = self.eraser_marked.clone();
        all.extend(self.eraser_preview.iter().cloned());
        if let Some(ref hid) = self.eraser_hover_id {
            all.insert(hid.clone());
        }
        all
    }

    pub fn start_text_edit(&mut self, id: ElementId) {
        self.editing_text_id = Some(id);
        self.text_just_opened = true;
        self.drag_mode = DragMode::Idle;
    }

    pub fn commit_text_edit(&mut self, scene: &mut Scene) {
        let Some(id) = self.editing_text_id.take() else {
            return;
        };
        if let Some(el) = scene.get(&id) {
            if matches!(el.kind, ElementKind::Text) && el.label.trim().is_empty() {
                let mut set = HashSet::new();
                set.insert(id.clone());
                scene.remove_ids(&set);
                self.selected.remove(&id);
            }
        }
    }

    /// Discards any uncommitted live preview (chained line tail, two-click shape preview,
    /// or quick-connect arrow) cleanly without deleting committed objects.
    pub fn cancel_uncommitted_preview(&mut self, scene: &mut Scene) {
        match std::mem::replace(&mut self.drag_mode, DragMode::Idle) {
            DragMode::ChainingLinear { preview_id, .. } => {
                let mut rm = HashSet::new();
                rm.insert(preview_id);
                scene.remove_ids(&rm);
            }
            DragMode::CreatingShape {
                element_id,
                awaiting_second_click: true,
                ..
            } => {
                let mut rm = HashSet::new();
                rm.insert(element_id);
                scene.remove_ids(&rm);
            }
            DragMode::QuickConnect { arrow_id, .. } => {
                let mut rm = HashSet::new();
                rm.insert(arrow_id);
                scene.remove_ids(&rm);
            }
            _ => {}
        }
        self.bind_highlight_id = None;
        self.osnap_point = None;
        self.eraser_preview.clear();
    }

    /// AutoCAD-style Confirm / Finish active tool (Space, Enter, Right-Click):
    /// - If in Eraser with marked objects, commits deletion!
    /// - If chaining lines/shapes, discards uncommitted rubber-band segment and exits to Select!
    /// - Otherwise unlocks the active tool back to Select.
    pub fn finish_active_tool(&mut self, scene: &mut Scene, history: &mut History, confirm_eraser: bool) {
        if self.editing_text_id.is_some() {
            self.commit_text_edit(scene);
        }

        // If mid-marquee inside Eraser, merge preview into marked before confirming
        if let DragMode::Marquee { for_eraser: true, .. } = self.drag_mode {
            if confirm_eraser {
                self.eraser_marked.extend(self.eraser_preview.drain());
            } else {
                self.eraser_preview.clear();
            }
            self.drag_mode = DragMode::Idle;
        }

        self.cancel_uncommitted_preview(scene);

        if self.tool == Tool::Eraser {
            if confirm_eraser && !self.eraser_marked.is_empty() {
                history.record(scene.elements.clone());
                let to_delete = std::mem::take(&mut self.eraser_marked);
                scene.remove_ids(&to_delete);
                for id in &to_delete {
                    self.selected.remove(id);
                }
            } else {
                self.eraser_marked.clear();
            }
            self.eraser_preview.clear();
            self.eraser_hover_id = None;
            self.tool = Tool::Select;
            return;
        }

        if self.tool != Tool::Select {
            self.tool = Tool::Select;
        } else {
            self.selected.clear();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle_canvas_input(
    ui: &mut Ui,
    response: &Response,
    viewport: Rect,
    camera: &mut Camera,
    scene: &mut Scene,
    history: &mut History,
    style: &mut ElementStyle,
    state: &mut InteractionState,
    custom_library: &[CustomLibraryItem],
    allow_canvas_shortcuts: bool,
    show_connect_ports: bool,
) -> bool {
    let mut started_quick_connect = false;
    let ctx = ui.ctx().clone();
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let pointer_on_canvas =
        pointer_pos.is_some_and(|p| ctx.layer_id_at(p) == Some(ui.layer_id()));
    let modifiers = ctx.input(|i| i.modifiers);

    // Clear stale hover states each frame
    state.eraser_hover_id = None;
    state.osnap_point = None;

    // 1. Scroll-wheel zoom & pan (only when pointer is actually over the canvas layer)
    if response.hovered() && pointer_on_canvas {
        let (scroll_delta, zoom_delta) = ctx.input(|i| (i.raw_scroll_delta, i.zoom_delta()));
        if zoom_delta != 1.0 {
            if let Some(pos) = pointer_pos {
                camera.zoom_at(zoom_delta, pos, viewport);
            }
        } else if scroll_delta != Vec2::ZERO {
            if modifiers.ctrl || modifiers.command {
                let factor = (1.0 + scroll_delta.y * 0.0025).clamp(0.75, 1.35);
                if let Some(pos) = pointer_pos {
                    camera.zoom_at(factor, pos, viewport);
                }
            } else if modifiers.shift {
                camera.pan_screen_delta(Vec2::new(scroll_delta.y, scroll_delta.x));
            } else {
                camera.pan_screen_delta(scroll_delta);
            }
        }
    }

    // 2. Handle active Drag-and-Drop from the Library Sidebar
    if state.sidebar_drag.is_some() {
        let released = ctx.input(|i| i.pointer.any_released());
        if released {
            if let (Some(payload), Some(screen_pos)) = (state.sidebar_drag.take(), pointer_pos) {
                if viewport.contains(screen_pos) {
                    let world = scene.snap_pos(camera.screen_to_world(screen_pos, viewport));
                    spawn_library_payload(payload, world, scene, history, style, state, custom_library);
                }
            }
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        return false;
    }

    // 3. AutoCAD Confirm / Finish via Space, Enter, or Esc while a tool / drag is active!
    if allow_canvas_shortcuts && !ctx.wants_keyboard_input() && state.editing_text_id.is_none() {
        let (space_pressed, enter_pressed, esc_pressed) = ctx.input(|i| {
            let no_mods = !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt;
            (
                no_mods && i.key_pressed(Key::Space),
                no_mods && i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
            )
        });

        if state.is_active_tool_busy() {
            if esc_pressed {
                state.finish_active_tool(scene, history, false);
                return false;
            }
            if space_pressed || enter_pressed {
                // In Select+Idle with 1 selected element, Enter edits label (handled below)
                if state.tool != Tool::Select || !matches!(state.drag_mode, DragMode::Idle) {
                    state.finish_active_tool(scene, history, true);
                    return false;
                }
            }
        }

        // Direct single-key left-hand canvas shortcuts
        handle_canvas_direct_shortcuts(&ctx, scene, history, state);
    }

    // 4. Pointer button states
    let middle_pressed =
        pointer_on_canvas && ctx.input(|i| i.pointer.button_pressed(PointerButton::Middle));
    let middle_down = ctx.input(|i| i.pointer.button_down(PointerButton::Middle));
    let primary_pressed = pointer_on_canvas
        && response.is_pointer_button_down_on()
        && ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
    let secondary_pressed =
        pointer_on_canvas && ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary));
    let primary_down = ctx.input(|i| i.pointer.button_down(PointerButton::Primary));
    let primary_released = ctx.input(|i| i.pointer.button_released(PointerButton::Primary));

    // AutoCAD-style Right-Click: confirm Eraser / stop chaining / unlock active tool → Select!
    if secondary_pressed && !state.is_quick_connecting() {
        state.finish_active_tool(scene, history, true);
        return false;
    }

    // Start pan via middle mouse or Hand tool
    if (middle_pressed && response.hovered()) || (primary_pressed && state.tool == Tool::Hand) {
        if let Some(pos) = pointer_pos {
            state.drag_mode = DragMode::Panning { last_screen: pos };
        }
    }

    // Update active drag mode
    match state.drag_mode.clone() {
        DragMode::Panning { last_screen } => {
            if let Some(pos) = pointer_pos {
                let delta = pos - last_screen;
                camera.pan_screen_delta(delta);
                state.drag_mode = DragMode::Panning { last_screen: pos };
            }
            if !middle_down && !primary_down {
                state.drag_mode = DragMode::Idle;
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            return false;
        }
        DragMode::Marquee {
            start_world,
            start_screen,
            awaiting_second_click,
            additive,
            for_eraser,
            ..
        } => {
            let mut latest_rect = Rect::from_two_pos(start_world, start_world);
            let mut latest_mode = SelectionMode::Window;

            if let Some(pos) = pointer_pos {
                let cur_world = camera.screen_to_world(pos, viewport);
                latest_rect = Rect::from_two_pos(start_world, cur_world);
                latest_mode = SelectionMode::from_drag(start_world.x, cur_world.x);
                let hits = scene.elements_matching_rect(latest_rect, latest_mode);

                if for_eraser {
                    state.eraser_preview = hits;
                } else if additive {
                    for id in hits {
                        state.selected.insert(id);
                    }
                } else {
                    state.selected = hits;
                }

                state.drag_mode = DragMode::Marquee {
                    start_world,
                    current_world: cur_world,
                    start_screen,
                    awaiting_second_click,
                    additive,
                    for_eraser,
                };
            }

            if !awaiting_second_click {
                if primary_released || !primary_down {
                    let dragged = pointer_pos.is_some_and(|p| p.distance(start_screen) > 6.0);
                    if dragged {
                        // Classic drag-select completed on mouse-up
                        if for_eraser {
                            let hits = scene.elements_matching_rect(latest_rect, latest_mode);
                            state.eraser_marked.extend(hits);
                            state.eraser_preview.clear();
                        }
                        state.drag_mode = DragMode::Idle;
                    } else {
                        // AutoCAD two-click ("two dots") selection box: wait for second click!
                        if let DragMode::Marquee {
                            start_world,
                            current_world,
                            start_screen,
                            additive,
                            for_eraser,
                            ..
                        } = state.drag_mode
                        {
                            state.drag_mode = DragMode::Marquee {
                                start_world,
                                current_world,
                                start_screen,
                                awaiting_second_click: true,
                                additive,
                                for_eraser,
                            };
                        }
                    }
                }
            } else if primary_pressed {
                // Second click commits the two-click Blue Window / Green Crossing box!
                let hits = scene.elements_matching_rect(latest_rect, latest_mode);
                if for_eraser {
                    state.eraser_marked.extend(hits);
                    state.eraser_preview.clear();
                } else if additive {
                    state.selected.extend(hits);
                } else {
                    state.selected = hits;
                }
                state.drag_mode = DragMode::Idle;
            }

            if for_eraser && pointer_on_canvas {
                ctx.set_cursor_icon(CursorIcon::None);
            } else {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            return false;
        }
        DragMode::Moving {
            start_world,
            orig_positions,
            mut recorded_history,
        } => {
            if let Some(pos) = pointer_pos {
                let cur = camera.screen_to_world(pos, viewport);
                let mut delta = cur - start_world;
                if delta.length() > 0.5 {
                    if !recorded_history {
                        history.record(scene.elements.clone());
                        recorded_history = true;
                    }
                    if scene.snap_to_grid && scene.grid_size > 1.0 {
                        delta.x = (delta.x / scene.grid_size).round() * scene.grid_size;
                        delta.y = (delta.y / scene.grid_size).round() * scene.grid_size;
                    }
                    for (id, (ox, oy)) in &orig_positions {
                        if let Some(el) = scene.get_mut(id) {
                            if !el.locked {
                                el.x = ox + delta.x;
                                el.y = oy + delta.y;
                                el.bump_version();
                            }
                        }
                    }
                    scene.update_bound_arrows();
                }
                state.drag_mode = DragMode::Moving {
                    start_world,
                    orig_positions,
                    recorded_history,
                };
            }
            if primary_released || !primary_down {
                state.drag_mode = DragMode::Idle;
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            return false;
        }
        DragMode::Resizing {
            handle,
            start_world,
            orig_bounds,
            orig_rects,
            mut recorded_history,
        } => {
            if let Some(pos) = pointer_pos {
                let cur = scene.snap_pos(camera.screen_to_world(pos, viewport));
                let delta = cur - start_world;
                if delta.length() > 0.5 {
                    if !recorded_history {
                        history.record(scene.elements.clone());
                        recorded_history = true;
                    }
                    let new_bounds =
                        compute_resized_bounds(orig_bounds, handle, delta, modifiers.shift);
                    let sx = new_bounds.width() / orig_bounds.width().max(1.0);
                    let sy = new_bounds.height() / orig_bounds.height().max(1.0);
                    for (id, orig_r) in &orig_rects {
                        if let Some(el) = scene.get_mut(id) {
                            if el.locked {
                                continue;
                            }
                            let rel_min = orig_r.min - orig_bounds.min;
                            let new_min = Pos2::new(
                                new_bounds.min.x + rel_min.x * sx,
                                new_bounds.min.y + rel_min.y * sy,
                            );
                            let new_size = Vec2::new(
                                (orig_r.width() * sx).max(8.0),
                                (orig_r.height() * sy).max(8.0),
                            );
                            el.set_rect(Rect::from_min_size(new_min, new_size));
                        }
                    }
                    scene.update_bound_arrows();
                }
                state.drag_mode = DragMode::Resizing {
                    handle,
                    start_world,
                    orig_bounds,
                    orig_rects,
                    recorded_history,
                };
            }
            if primary_released || !primary_down {
                state.drag_mode = DragMode::Idle;
            }
            return false;
        }
        DragMode::Rotating {
            element_id,
            center,
            start_pointer_angle,
            orig_angle,
            mut recorded_history,
        } => {
            if let Some(pos) = pointer_pos {
                let cur = camera.screen_to_world(pos, viewport);
                let cur_angle = (cur.y - center.y).atan2(cur.x - center.x);
                let mut angle = orig_angle + (cur_angle - start_pointer_angle);
                if modifiers.shift {
                    let step = 15.0_f32.to_radians();
                    angle = (angle / step).round() * step;
                }
                if !recorded_history {
                    history.record(scene.elements.clone());
                    recorded_history = true;
                }
                if let Some(el) = scene.get_mut(&element_id) {
                    el.angle = angle;
                    el.bump_version();
                }
                scene.update_bound_arrows();
                state.drag_mode = DragMode::Rotating {
                    element_id,
                    center,
                    start_pointer_angle,
                    orig_angle,
                    recorded_history,
                };
            }
            if primary_released || !primary_down {
                state.drag_mode = DragMode::Idle;
            }
            ctx.set_cursor_icon(CursorIcon::Alias);
            return false;
        }
        DragMode::CreatingShape {
            element_id,
            start_world,
            start_screen,
            awaiting_second_click,
        } => {
            if let Some(pos) = pointer_pos {
                let mut cur = scene.snap_pos(camera.screen_to_world(pos, viewport));
                if modifiers.shift {
                    let dx = cur.x - start_world.x;
                    let dy = cur.y - start_world.y;
                    let side = dx.abs().max(dy.abs());
                    cur.x = start_world.x + side * dx.signum();
                    cur.y = start_world.y + side * dy.signum();
                }
                let r = Rect::from_two_pos(start_world, cur);
                if let Some(el) = scene.get_mut(&element_id) {
                    el.x = r.min.x;
                    el.y = r.min.y;
                    el.width = r.width().max(2.0);
                    el.height = r.height().max(2.0);
                    el.bump_version();
                }
            }

            let commit_shape = |scene: &mut Scene,
                                state: &mut InteractionState,
                                element_id: String,
                                start_world: Pos2| {
                if let Some(el) = scene.get_mut(&element_id) {
                    if el.width < 8.0 && el.height < 8.0 {
                        let (dw, dh) = match el.kind {
                            ElementKind::Rectangle => (150.0, 96.0),
                            ElementKind::Diamond => (136.0, 108.0),
                            ElementKind::Ellipse => (136.0, 100.0),
                            _ => (140.0, 96.0),
                        };
                        el.x = start_world.x - dw * 0.5;
                        el.y = start_world.y - dh * 0.5;
                        el.width = dw;
                        el.height = dh;
                        el.bump_version();
                    }
                }
                state.selected.clear();
                state.selected.insert(element_id);
                state.drag_mode = DragMode::Idle;
            };

            if !awaiting_second_click {
                if primary_released || !primary_down {
                    let dragged = pointer_pos.is_some_and(|p| p.distance(start_screen) > 8.0);
                    if dragged {
                        commit_shape(scene, state, element_id, start_world);
                    } else {
                        // AutoCAD two-click shape: move mouse to size, click 2nd corner to commit!
                        state.drag_mode = DragMode::CreatingShape {
                            element_id,
                            start_world,
                            start_screen,
                            awaiting_second_click: true,
                        };
                    }
                }
            } else if primary_pressed {
                commit_shape(scene, state, element_id, start_world);
            }

            ctx.set_cursor_icon(CursorIcon::Crosshair);
            return false;
        }
        DragMode::ChainingLinear {
            preview_id,
            start_world,
            start_screen,
            is_arrow,
            awaiting_end_click,
        } => {
            let mut end_world = start_world;
            let mut target_id: Option<ElementId> = None;

            if let Some(pos) = pointer_pos {
                let raw = camera.screen_to_world(pos, viewport);
                let osnap = scene.find_nearest_endpoint(raw, 12.0 / camera.zoom, Some(&preview_id));
                state.osnap_point = osnap;

                let mut cur = osnap.unwrap_or_else(|| scene.snap_pos(raw));
                if modifiers.shift {
                    let d = cur - start_world;
                    let ang = d.y.atan2(d.x);
                    let step = 15.0_f32.to_radians();
                    let snapped = (ang / step).round() * step;
                    let len = d.length();
                    cur = start_world + Vec2::new(len * snapped.cos(), len * snapped.sin());
                }

                target_id = if is_arrow {
                    scene.find_bindable_target(cur, 14.0 / camera.zoom, Some(&preview_id))
                } else {
                    None
                };
                state.bind_highlight_id = target_id.clone();

                end_world = if let Some(tid) = &target_id {
                    scene
                        .get(tid)
                        .map(|t| t.perimeter_point_toward(start_world, 3.0))
                        .unwrap_or(cur)
                } else {
                    cur
                };

                if let Some(el) = scene.get_mut(&preview_id) {
                    el.x = start_world.x;
                    el.y = start_world.y;
                    match &mut el.kind {
                        ElementKind::Line { points } => {
                            *points = vec![
                                [0.0, 0.0],
                                [end_world.x - start_world.x, end_world.y - start_world.y],
                            ];
                        }
                        ElementKind::Arrow {
                            points,
                            end_binding,
                            ..
                        } => {
                            *points = vec![
                                [0.0, 0.0],
                                [end_world.x - start_world.x, end_world.y - start_world.y],
                            ];
                            *end_binding = target_id.clone().map(|tid| ArrowBinding {
                                element_id: tid,
                                gap: 3.0,
                            });
                        }
                        _ => {}
                    }
                    el.normalize_points_bounds();
                }
                scene.update_bound_arrows();
            }

            let should_commit = if !awaiting_end_click {
                if primary_released || !primary_down {
                    let dragged = pointer_pos.is_some_and(|p| p.distance(start_screen) > 8.0);
                    if dragged {
                        true
                    } else {
                        // First click released -> rubber-band follows cursor until second click!
                        state.drag_mode = DragMode::ChainingLinear {
                            preview_id: preview_id.clone(),
                            start_world,
                            start_screen,
                            is_arrow,
                            awaiting_end_click: true,
                        };
                        false
                    }
                } else {
                    false
                }
            } else {
                primary_pressed
            };

            if should_commit {
                let seg_len = start_world.distance(end_world);
                if seg_len >= 4.0 {
                    // Record undo snapshot of scene BEFORE this committed segment
                    let snapshot_before: Vec<Element> = scene
                        .elements
                        .iter()
                        .filter(|e| e.id != preview_id)
                        .cloned()
                        .collect();
                    history.record(snapshot_before);

                    state.selected.clear();
                    state.selected.insert(preview_id.clone());

                    // Immediately spawn the next chained segment starting at this segment's END point!
                    let next_start = end_world;
                    let next_start_binding = if is_arrow {
                        target_id.map(|tid| ArrowBinding {
                            element_id: tid,
                            gap: 3.0,
                        })
                    } else {
                        None
                    };
                    let next_kind = if is_arrow {
                        ElementKind::Arrow {
                            points: vec![[0.0, 0.0], [0.5, 0.0]],
                            start_arrowhead: style.start_arrowhead,
                            end_arrowhead: style.end_arrowhead,
                            start_binding: next_start_binding,
                            end_binding: None,
                        }
                    } else {
                        ElementKind::Line {
                            points: vec![[0.0, 0.0], [0.5, 0.0]],
                        }
                    };
                    let next_el = Element::new(next_kind, next_start.x, next_start.y, 1.0, 1.0, style);
                    let next_id = scene.add(next_el);
                    state.drag_mode = DragMode::ChainingLinear {
                        preview_id: next_id,
                        start_world: next_start,
                        start_screen: pointer_pos.unwrap_or(start_screen),
                        is_arrow,
                        awaiting_end_click: true,
                    };
                }
            }

            ctx.set_cursor_icon(CursorIcon::Crosshair);
            return false;
        }
        DragMode::QuickConnect {
            arrow_id,
            source_id,
            start_screen,
            awaiting_click,
        } => {
            let cancelled = ctx.input(|i| {
                i.key_pressed(Key::Escape) || i.pointer.button_pressed(PointerButton::Secondary)
            });
            if cancelled {
                let mut rm = HashSet::new();
                rm.insert(arrow_id);
                scene.remove_ids(&rm);
                state.bind_highlight_id = None;
                state.drag_mode = DragMode::Idle;
                return false;
            }

            let mut hovered_target: Option<ElementId> = None;
            if let Some(pos) = pointer_pos {
                let cur_world = camera.screen_to_world(pos, viewport);
                let target_id =
                    scene.find_bindable_target(cur_world, 18.0 / camera.zoom, Some(&source_id));
                hovered_target = target_id.clone();
                state.bind_highlight_id = target_id.clone();

                let source_el = scene.get(&source_id).cloned();
                let target_el = target_id.as_deref().and_then(|tid| scene.get(tid).cloned());

                if let Some(src) = source_el {
                    let (p_start, p_end) = if let Some(tgt) = target_el {
                        (
                            src.perimeter_point_toward(tgt.center(), 3.0),
                            tgt.perimeter_point_toward(src.center(), 3.0),
                        )
                    } else {
                        (src.perimeter_point_toward(cur_world, 3.0), cur_world)
                    };

                    if let Some(el) = scene.get_mut(&arrow_id) {
                        el.x = p_start.x;
                        el.y = p_start.y;
                        if let ElementKind::Arrow { points, .. } = &mut el.kind {
                            *points = vec![[0.0, 0.0], [p_end.x - p_start.x, p_end.y - p_start.y]];
                        }
                        el.normalize_points_bounds();
                    }
                }
            }

            let finish_link = |scene: &mut Scene,
                               state: &mut InteractionState,
                               arrow_id: &str,
                               target_id: Option<ElementId>| {
                if let Some(tid) = target_id {
                    if let Some(el) = scene.get_mut(arrow_id) {
                        if let ElementKind::Arrow { end_binding, .. } = &mut el.kind {
                            *end_binding = Some(ArrowBinding {
                                element_id: tid,
                                gap: 3.0,
                            });
                            el.bump_version();
                        }
                    }
                    scene.update_bound_arrows();
                    state.selected.clear();
                    state.selected.insert(arrow_id.to_string());
                } else {
                    let mut rm = HashSet::new();
                    rm.insert(arrow_id.to_string());
                    scene.remove_ids(&rm);
                    state.selected.clear();
                }
                state.bind_highlight_id = None;
                state.drag_mode = DragMode::Idle;
            };

            if !awaiting_click {
                if primary_released || !primary_down {
                    let dragged = pointer_pos.is_some_and(|p| p.distance(start_screen) > 8.0);
                    if dragged {
                        finish_link(scene, state, &arrow_id, hovered_target);
                    } else {
                        state.drag_mode = DragMode::QuickConnect {
                            arrow_id,
                            source_id,
                            start_screen,
                            awaiting_click: true,
                        };
                    }
                }
            } else if primary_pressed {
                finish_link(scene, state, &arrow_id, hovered_target);
            }

            ctx.set_cursor_icon(CursorIcon::Crosshair);
            return false;
        }
        DragMode::DrawingFreehand { element_id } => {
            if let Some(pos) = pointer_pos {
                let cur = camera.screen_to_world(pos, viewport);
                let min_step = (2.5 / camera.zoom).clamp(1.0, 5.0);
                if let Some(el) = scene.get_mut(&element_id) {
                    let rel = [cur.x - el.x, cur.y - el.y];
                    if let ElementKind::Freedraw { points } = &mut el.kind {
                        if should_append_point(points, rel, min_step) {
                            points.push(rel);
                            el.bump_version();
                        }
                    }
                }
            }
            if primary_released || !primary_down {
                if let Some(el) = scene.get_mut(&element_id) {
                    el.normalize_points_bounds();
                }
                state.drag_mode = DragMode::Idle;
            }
            ctx.set_cursor_icon(CursorIcon::Crosshair);
            return false;
        }
        DragMode::Idle => {}
    }

    // 5. Idle hover feedback (OSNAP endpoint indicator, Pickbox hover, cursor icon)
    if response.hovered() && pointer_on_canvas {
        if let Some(pos) = pointer_pos {
            let world = camera.screen_to_world(pos, viewport);
            if matches!(state.tool, Tool::Line | Tool::Arrow) {
                state.osnap_point = scene.find_nearest_endpoint(world, 12.0 / camera.zoom, None);
            } else if state.tool == Tool::Eraser {
                let pick_tol = 9.0 / camera.zoom;
                state.eraser_hover_id = scene.hit_test_topmost(world, pick_tol);
            }
        }

        let on_port = show_connect_ports
            && pointer_pos
                .is_some_and(|p| hit_test_quick_connect_port(scene, p, camera, viewport).is_some());
        let cursor = if on_port {
            CursorIcon::PointingHand
        } else if state.tool == Tool::Eraser {
            // Hide OS cursor so our crisp AutoCAD Pickbox square renders cleanly at pointer!
            CursorIcon::None
        } else if state.tool == Tool::Hand {
            CursorIcon::Grab
        } else if state.tool == Tool::Select {
            if let (Some(pos), Some(sel_bounds)) =
                (pointer_pos, scene.selection_bounds(&state.selected))
            {
                match hit_handle(pos, sel_bounds, state.selected.len() == 1, camera, viewport) {
                    Some(ResizeHandle::TopLeft | ResizeHandle::BottomRight) => CursorIcon::ResizeNwSe,
                    Some(ResizeHandle::TopRight | ResizeHandle::BottomLeft) => CursorIcon::ResizeNeSw,
                    Some(ResizeHandle::Top | ResizeHandle::Bottom) => CursorIcon::ResizeVertical,
                    Some(ResizeHandle::Left | ResizeHandle::Right) => CursorIcon::ResizeHorizontal,
                    Some(ResizeHandle::Rotate) => CursorIcon::Alias,
                    None => CursorIcon::Default,
                }
            } else {
                CursorIcon::Default
            }
        } else if state.tool == Tool::Text {
            CursorIcon::Text
        } else {
            CursorIcon::Crosshair
        };
        ctx.set_cursor_icon(cursor);
    }

    // 6. Primary pointer press on canvas while Idle
    if primary_pressed {
        let Some(screen_pos) = pointer_pos else {
            return false;
        };

        if state.editing_text_id.is_some() {
            state.commit_text_edit(scene);
        }

        // Draw.io-style quick-connect arrow ports (active when Ctrl is held/latched)
        if show_connect_ports {
            if let Some((source_id, _dir, port_screen)) =
                hit_test_quick_connect_port(scene, screen_pos, camera, viewport)
            {
                let port_world = camera.screen_to_world(port_screen, viewport);
                if let Some(src) = scene.get(&source_id).cloned() {
                    history.record(scene.elements.clone());
                    let start_world = src.perimeter_point_toward(port_world, 3.0);
                    let kind = ElementKind::Arrow {
                        points: vec![
                            [0.0, 0.0],
                            [port_world.x - start_world.x, port_world.y - start_world.y],
                        ],
                        start_arrowhead: Arrowhead::None,
                        end_arrowhead: Arrowhead::Arrow,
                        start_binding: Some(ArrowBinding {
                            element_id: source_id.clone(),
                            gap: 3.0,
                        }),
                        end_binding: None,
                    };
                    let mut arrow = Element::new(kind, start_world.x, start_world.y, 1.0, 1.0, style);
                    arrow.normalize_points_bounds();
                    let arrow_id = scene.add(arrow);
                    state.selected.clear();
                    state.drag_mode = DragMode::QuickConnect {
                        arrow_id,
                        source_id,
                        start_screen: screen_pos,
                        awaiting_click: false,
                    };
                    started_quick_connect = true;
                    return started_quick_connect;
                }
            }
        }

        let world_pos = camera.screen_to_world(screen_pos, viewport);
        let now = ctx.input(|i| i.time);
        let is_double_click =
            (now - state.last_click_time) < 0.38 && screen_pos.distance(state.last_click_pos) < 8.0;
        state.last_click_time = now;
        state.last_click_pos = screen_pos;

        let tol = 8.0 / camera.zoom;

        match state.tool {
            Tool::Hand => {}
            Tool::Select => {
                if is_double_click {
                    if let Some(hit_id) = scene.hit_test_topmost(world_pos, tol) {
                        if scene.get(&hit_id).is_some_and(|e| e.supports_label()) {
                            history.record(scene.elements.clone());
                            state.selected.clear();
                            state.selected.insert(hit_id.clone());
                            state.start_text_edit(hit_id);
                            return false;
                        }
                    } else {
                        spawn_text_at(world_pos, scene, history, style, state);
                        return false;
                    }
                }

                // Check resize / rotate handles first
                if let Some(sel_bounds) = scene.selection_bounds(&state.selected) {
                    if let Some(handle) =
                        hit_handle(screen_pos, sel_bounds, state.selected.len() == 1, camera, viewport)
                    {
                        if handle == ResizeHandle::Rotate && state.selected.len() == 1 {
                            let id = state.selected.iter().next().unwrap().clone();
                            if let Some(el) = scene.get(&id) {
                                let center = el.center();
                                let start_angle =
                                    (world_pos.y - center.y).atan2(world_pos.x - center.x);
                                state.drag_mode = DragMode::Rotating {
                                    element_id: id,
                                    center,
                                    start_pointer_angle: start_angle,
                                    orig_angle: el.angle,
                                    recorded_history: false,
                                };
                                return false;
                            }
                        } else {
                            let orig_rects: HashMap<ElementId, Rect> = state
                                .selected
                                .iter()
                                .filter_map(|id| scene.get(id).map(|e| (id.clone(), e.local_rect())))
                                .collect();
                            state.drag_mode = DragMode::Resizing {
                                handle,
                                start_world: world_pos,
                                orig_bounds: sel_bounds,
                                orig_rects,
                                recorded_history: false,
                            };
                            return false;
                        }
                    }
                }

                // Hit-test elements
                if let Some(hit_id) = scene.hit_test_topmost(world_pos, tol) {
                    let group_set = scene.expand_group_selection(&hit_id);
                    if modifiers.shift {
                        if state.selected.contains(&hit_id) {
                            for id in group_set {
                                state.selected.remove(&id);
                            }
                        } else {
                            state.selected.extend(group_set);
                        }
                    } else if !state.selected.contains(&hit_id) {
                        state.selected = group_set;
                    }
                    sync_style_from_selection(scene, &state.selected, style);

                    let orig_positions: HashMap<ElementId, (f32, f32)> = state
                        .selected
                        .iter()
                        .filter_map(|id| scene.get(id).map(|e| (id.clone(), (e.x, e.y))))
                        .collect();
                    state.drag_mode = DragMode::Moving {
                        start_world: world_pos,
                        orig_positions,
                        recorded_history: false,
                    };
                } else {
                    if !modifiers.shift {
                        state.selected.clear();
                    }
                    state.drag_mode = DragMode::Marquee {
                        start_world: world_pos,
                        current_world: world_pos,
                        start_screen: screen_pos,
                        awaiting_second_click: false,
                        additive: modifiers.shift,
                        for_eraser: false,
                    };
                }
            }
            Tool::Rectangle | Tool::Diamond | Tool::Ellipse => {
                history.record(scene.elements.clone());
                let start = scene.snap_pos(world_pos);
                let kind = match state.tool {
                    Tool::Rectangle => ElementKind::Rectangle,
                    Tool::Diamond => ElementKind::Diamond,
                    Tool::Ellipse => ElementKind::Ellipse,
                    _ => unreachable!(),
                };
                let el = Element::new(kind, start.x, start.y, 1.0, 1.0, style);
                let id = scene.add(el);
                state.selected.clear();
                state.drag_mode = DragMode::CreatingShape {
                    element_id: id,
                    start_world: start,
                    start_screen: screen_pos,
                    awaiting_second_click: false,
                };
            }
            Tool::Line | Tool::Arrow => {
                let is_arrow = state.tool == Tool::Arrow;
                let osnap = scene.find_nearest_endpoint(world_pos, 12.0 / camera.zoom, None);
                let raw_start = osnap.unwrap_or_else(|| scene.snap_pos(world_pos));
                let start_target = if is_arrow && osnap.is_none() {
                    scene.find_bindable_target(raw_start, 14.0 / camera.zoom, None)
                } else {
                    None
                };
                let start = if let Some(tid) = &start_target {
                    scene
                        .get(tid)
                        .map(|t| t.perimeter_point_toward(raw_start, 3.0))
                        .unwrap_or(raw_start)
                } else {
                    raw_start
                };
                let kind = if is_arrow {
                    ElementKind::Arrow {
                        points: vec![[0.0, 0.0], [0.5, 0.0]],
                        start_arrowhead: style.start_arrowhead,
                        end_arrowhead: style.end_arrowhead,
                        start_binding: start_target.map(|tid| ArrowBinding {
                            element_id: tid,
                            gap: 3.0,
                        }),
                        end_binding: None,
                    }
                } else {
                    ElementKind::Line {
                        points: vec![[0.0, 0.0], [0.5, 0.0]],
                    }
                };
                let el = Element::new(kind, start.x, start.y, 1.0, 1.0, style);
                let preview_id = scene.add(el);
                state.selected.clear();
                state.drag_mode = DragMode::ChainingLinear {
                    preview_id,
                    start_world: start,
                    start_screen: screen_pos,
                    is_arrow,
                    awaiting_end_click: false,
                };
            }
            Tool::Freedraw => {
                history.record(scene.elements.clone());
                let el = Element::new(
                    ElementKind::Freedraw {
                        points: vec![[0.0, 0.0]],
                    },
                    world_pos.x,
                    world_pos.y,
                    1.0,
                    1.0,
                    style,
                );
                let id = scene.add(el);
                state.selected.clear();
                state.drag_mode = DragMode::DrawingFreehand { element_id: id };
            }
            Tool::Text => {
                if let Some(hit_id) = scene.hit_test_topmost(world_pos, tol) {
                    if scene.get(&hit_id).is_some_and(|e| e.supports_label()) {
                        history.record(scene.elements.clone());
                        state.selected.clear();
                        state.selected.insert(hit_id.clone());
                        state.start_text_edit(hit_id);
                        return false;
                    }
                }
                spawn_text_at(world_pos, scene, history, style, state);
            }
            Tool::Eraser => {
                // AutoCAD Pickbox ERASE: click an element to toggle mark, or click empty space
                // to start a Blue Window (L→R) / Green Crossing (R→L) selection box!
                let pick_tol = 9.0 / camera.zoom;
                if let Some(hit) = scene.hit_test_topmost(world_pos, pick_tol) {
                    if state.eraser_marked.contains(&hit) {
                        state.eraser_marked.remove(&hit);
                    } else {
                        state.eraser_marked.insert(hit);
                    }
                } else {
                    state.drag_mode = DragMode::Marquee {
                        start_world: world_pos,
                        current_world: world_pos,
                        start_screen: screen_pos,
                        awaiting_second_click: false,
                        additive: true,
                        for_eraser: true,
                    };
                }
            }
            Tool::PlaceStencil(stencil) => {
                let world = scene.snap_pos(world_pos);
                spawn_library_payload(
                    SidebarDragPayload {
                        stencil: Some(stencil),
                        custom_idx: None,
                    },
                    world,
                    scene,
                    history,
                    style,
                    state,
                    custom_library,
                );
            }
            Tool::PlaceCustom(idx) => {
                let world = scene.snap_pos(world_pos);
                spawn_library_payload(
                    SidebarDragPayload {
                        stencil: None,
                        custom_idx: Some(idx),
                    },
                    world,
                    scene,
                    history,
                    style,
                    state,
                    custom_library,
                );
            }
        }
    }

    started_quick_connect
}

fn spawn_text_at(
    world_pos: Pos2,
    scene: &mut Scene,
    history: &mut History,
    style: &ElementStyle,
    state: &mut InteractionState,
) {
    history.record(scene.elements.clone());
    let mut el = Element::new(
        ElementKind::Text,
        world_pos.x,
        world_pos.y - style.font_size * 0.5,
        140.0,
        style.font_size * 1.4,
        style,
    );
    el.background_color = crate::model::ColorRgba::TRANSPARENT;
    let id = scene.add(el);
    state.selected.clear();
    state.selected.insert(id.clone());
    state.start_text_edit(id);
}

pub fn spawn_library_payload(
    payload: SidebarDragPayload,
    world_center: Pos2,
    scene: &mut Scene,
    history: &mut History,
    style: &ElementStyle,
    state: &mut InteractionState,
    custom_library: &[CustomLibraryItem],
) {
    if let Some(stencil) = payload.stencil {
        history.record(scene.elements.clone());
        let el = Element::from_stencil(stencil, world_center, style);
        let id = scene.add(el);
        state.selected.clear();
        state.selected.insert(id);
    } else if let Some(idx) = payload.custom_idx {
        if let Some(item) = custom_library.get(idx) {
            if item.elements.is_empty() {
                return;
            }
            history.record(scene.elements.clone());
            let mut bounds = Rect::NOTHING;
            for el in &item.elements {
                bounds = bounds.union(el.aabb());
            }
            let offset = world_center - bounds.center();
            let new_ids = scene.duplicate_elements(&item.elements, offset);
            state.selected = new_ids;
        }
    }
}

fn hit_handle(
    screen_pos: Pos2,
    sel_bounds_world: Rect,
    allow_rotate: bool,
    camera: &Camera,
    viewport: Rect,
) -> Option<ResizeHandle> {
    let handles = handle_screen_positions(sel_bounds_world, camera, viewport);
    for (h, pos) in handles {
        if h == ResizeHandle::Rotate && !allow_rotate {
            continue;
        }
        if pos.distance(screen_pos) <= 9.0 {
            return Some(h);
        }
    }
    None
}

fn compute_resized_bounds(
    orig: Rect,
    handle: ResizeHandle,
    delta: Vec2,
    preserve_aspect: bool,
) -> Rect {
    let mut min_x = orig.min.x;
    let mut min_y = orig.min.y;
    let mut max_x = orig.max.x;
    let mut max_y = orig.max.y;

    match handle {
        ResizeHandle::TopLeft => {
            min_x += delta.x;
            min_y += delta.y;
        }
        ResizeHandle::Top => {
            min_y += delta.y;
        }
        ResizeHandle::TopRight => {
            max_x += delta.x;
            min_y += delta.y;
        }
        ResizeHandle::Right => {
            max_x += delta.x;
        }
        ResizeHandle::BottomRight => {
            max_x += delta.x;
            max_y += delta.y;
        }
        ResizeHandle::Bottom => {
            max_y += delta.y;
        }
        ResizeHandle::BottomLeft => {
            min_x += delta.x;
            max_y += delta.y;
        }
        ResizeHandle::Left => {
            min_x += delta.x;
        }
        ResizeHandle::Rotate => {}
    }

    if max_x - min_x < 12.0 {
        if matches!(
            handle,
            ResizeHandle::Left | ResizeHandle::TopLeft | ResizeHandle::BottomLeft
        ) {
            min_x = max_x - 12.0;
        } else {
            max_x = min_x + 12.0;
        }
    }
    if max_y - min_y < 12.0 {
        if matches!(
            handle,
            ResizeHandle::Top | ResizeHandle::TopLeft | ResizeHandle::TopRight
        ) {
            min_y = max_y - 12.0;
        } else {
            max_y = min_y + 12.0;
        }
    }

    let mut out = Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y));
    if preserve_aspect
        && matches!(
            handle,
            ResizeHandle::TopLeft
                | ResizeHandle::TopRight
                | ResizeHandle::BottomLeft
                | ResizeHandle::BottomRight
        )
    {
        let aspect = orig.width() / orig.height().max(1.0);
        let new_h = (out.width() / aspect).max(12.0);
        if matches!(handle, ResizeHandle::TopLeft | ResizeHandle::TopRight) {
            out.min.y = out.max.y - new_h;
        } else {
            out.max.y = out.min.y + new_h;
        }
    }
    out
}

fn sync_style_from_selection(
    scene: &Scene,
    selected: &HashSet<ElementId>,
    style: &mut ElementStyle,
) {
    if selected.len() == 1 {
        if let Some(id) = selected.iter().next() {
            if let Some(el) = scene.get(id) {
                style.stroke_color = el.stroke_color;
                style.background_color = el.background_color;
                style.fill_style = el.fill_style;
                style.stroke_width = el.stroke_width;
                style.stroke_style = el.stroke_style;
                style.roughness = el.roughness;
                style.edges = el.edges;
                style.opacity = el.opacity;
                style.font_family = el.font_family;
                style.font_size = el.font_size;
                style.text_align = el.text_align;
            }
        }
    }
}

fn handle_canvas_direct_shortcuts(
    ctx: &egui::Context,
    scene: &mut Scene,
    history: &mut History,
    state: &mut InteractionState,
) {
    ctx.input(|i| {
        if i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt {
            return;
        }
        let shift = i.modifiers.shift;

        // Switching tools cancels any uncommitted preview cleanly
        let switch_tool = |state: &mut InteractionState, scene: &mut Scene, next: Tool| {
            state.cancel_uncommitted_preview(scene);
            if next != Tool::Eraser {
                state.eraser_marked.clear();
            }
            state.tool = next;
        };

        // Direct single-key tool shortcuts (strictly LEFT-HAND QWERTY row & below!)
        if i.key_pressed(Key::W) {
            switch_tool(state, scene, Tool::Hand);
        } else if i.key_pressed(Key::V) {
            switch_tool(state, scene, Tool::Select);
        } else if i.key_pressed(Key::R) {
            switch_tool(state, scene, Tool::Rectangle);
        } else if i.key_pressed(Key::D) {
            switch_tool(state, scene, Tool::Diamond);
        } else if i.key_pressed(Key::C) {
            switch_tool(state, scene, Tool::Ellipse);
        } else if i.key_pressed(Key::A) {
            switch_tool(state, scene, Tool::Arrow);
        } else if i.key_pressed(Key::S) {
            switch_tool(state, scene, Tool::Line);
        } else if i.key_pressed(Key::F) {
            switch_tool(state, scene, Tool::Freedraw);
        } else if i.key_pressed(Key::T) {
            switch_tool(state, scene, Tool::Text);
        } else if i.key_pressed(Key::E) {
            switch_tool(state, scene, Tool::Eraser);
        } else if i.key_pressed(Key::G) && !state.selected.is_empty() {
            history.record(scene.elements.clone());
            if shift {
                scene.send_backward(&state.selected);
            } else {
                scene.bring_forward(&state.selected);
            }
        } else if i.key_pressed(Key::Escape) {
            state.finish_active_tool(scene, history, false);
        } else if (i.key_pressed(Key::X)
            || i.key_pressed(Key::Delete)
            || i.key_pressed(Key::Backspace))
            && !state.selected.is_empty()
        {
            history.record(scene.elements.clone());
            let ids = state.selected.clone();
            scene.remove_ids(&ids);
            state.selected.clear();
        } else if (i.key_pressed(Key::Tab) || i.key_pressed(Key::Enter))
            && state.selected.len() == 1
            && state.tool == Tool::Select
        {
            let id = state.selected.iter().next().unwrap().clone();
            if scene.get(&id).is_some_and(|e| e.supports_label()) {
                history.record(scene.elements.clone());
                state.start_text_edit(id);
            }
        } else if !state.selected.is_empty() && state.tool == Tool::Select {
            let step = if shift { 10.0 } else { 1.0 };
            let mut nudge = Vec2::ZERO;
            if i.key_pressed(Key::ArrowLeft) {
                nudge.x -= step;
            }
            if i.key_pressed(Key::ArrowRight) {
                nudge.x += step;
            }
            if i.key_pressed(Key::ArrowUp) {
                nudge.y -= step;
            }
            if i.key_pressed(Key::ArrowDown) {
                nudge.y += step;
            }
            if nudge != Vec2::ZERO {
                history.record(scene.elements.clone());
                for id in &state.selected {
                    if let Some(el) = scene.get_mut(id) {
                        if !el.locked {
                            el.translate(nudge);
                        }
                    }
                }
                scene.update_bound_arrows();
            }
        }
    });
}
