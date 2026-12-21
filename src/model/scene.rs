use std::collections::{HashMap, HashSet};

use egui::{Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::model::element::{new_id, new_seed, ColorRgba, Element, ElementId, ElementKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionMode {
    /// Left → Right drag/click: selects ONLY elements fully enclosed inside the Blue solid box.
    Window,
    /// Right → Left drag/click: selects EVERY element touching or crossing the Green dashed box.
    Crossing,
}

impl SelectionMode {
    pub fn from_drag(start_x: f32, current_x: f32) -> Self {
        if current_x < start_x {
            SelectionMode::Crossing
        } else {
            SelectionMode::Window
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GridStyle {
    #[default]
    Dots,
    Lines,
    Off,
}

impl GridStyle {
    pub fn cycle(self) -> Self {
        match self {
            GridStyle::Dots => GridStyle::Lines,
            GridStyle::Lines => GridStyle::Off,
            GridStyle::Off => GridStyle::Dots,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub elements: Vec<Element>,
    pub grid_size: f32,
    #[serde(default)]
    pub grid_style: GridStyle,
    pub snap_to_grid: bool,
    pub view_background: Option<ColorRgba>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            elements: Vec::new(),
            grid_size: 24.0,
            grid_style: GridStyle::Dots,
            snap_to_grid: false,
            view_background: None,
        }
    }
}

impl Scene {
    pub fn add(&mut self, element: Element) -> ElementId {
        let id = element.id.clone();
        self.elements.push(element);
        id
    }

    pub fn get(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    pub fn remove_ids(&mut self, ids: &HashSet<ElementId>) {
        self.elements.retain(|e| !ids.contains(&e.id));
        // Clean dangling arrow bindings
        for el in &mut self.elements {
            if let ElementKind::Arrow {
                start_binding,
                end_binding,
                ..
            } = &mut el.kind
            {
                if start_binding
                    .as_ref()
                    .is_some_and(|b| ids.contains(&b.element_id))
                {
                    *start_binding = None;
                }
                if end_binding
                    .as_ref()
                    .is_some_and(|b| ids.contains(&b.element_id))
                {
                    *end_binding = None;
                }
            }
        }
    }

    pub fn hit_test_topmost(&self, world_pt: Pos2, tolerance: f32) -> Option<ElementId> {
        for el in self.elements.iter().rev() {
            if el.hit_test(world_pt, tolerance) {
                return Some(el.id.clone());
            }
        }
        None
    }

    pub fn find_bindable_target(
        &self,
        world_pt: Pos2,
        margin: f32,
        exclude_id: Option<&str>,
    ) -> Option<ElementId> {
        for el in self.elements.iter().rev() {
            if exclude_id.is_some_and(|ex| ex == el.id) {
                continue;
            }
            if !el.is_bindable_target() {
                continue;
            }
            if el.aabb().expand(margin).contains(world_pt) {
                return Some(el.id.clone());
            }
        }
        None
    }

    pub fn elements_matching_rect(
        &self,
        marquee: Rect,
        mode: SelectionMode,
    ) -> HashSet<ElementId> {
        self.elements
            .iter()
            .filter(|e| match mode {
                SelectionMode::Window => e.is_enclosed_in(marquee),
                SelectionMode::Crossing => e.touches_rect(marquee),
            })
            .map(|e| e.id.clone())
            .collect()
    }

    /// Finds the nearest Line/Arrow endpoint within `max_dist` for AutoCAD-style OSNAP.
    pub fn find_nearest_endpoint(
        &self,
        world_pt: Pos2,
        max_dist: f32,
        exclude_id: Option<&str>,
    ) -> Option<Pos2> {
        let mut best: Option<(f32, Pos2)> = None;
        for el in &self.elements {
            if exclude_id.is_some_and(|ex| ex == el.id) {
                continue;
            }
            if !matches!(el.kind, ElementKind::Line { .. } | ElementKind::Arrow { .. }) {
                continue;
            }
            if let Some(pts) = el.points_world() {
                for p in [pts.first().copied(), pts.last().copied()].into_iter().flatten() {
                    let d = p.distance(world_pt);
                    if d <= max_dist && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, p));
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }

    /// Expand a selection to include all group siblings when selecting grouped elements.
    pub fn expand_group_selection(&self, base_id: &str) -> HashSet<ElementId> {
        let mut selected = HashSet::new();
        selected.insert(base_id.to_string());
        let Some(el) = self.get(base_id) else {
            return selected;
        };
        let Some(top_group) = el.group_ids.last() else {
            return selected;
        };
        for other in &self.elements {
            if other.group_ids.contains(top_group) {
                selected.insert(other.id.clone());
            }
        }
        selected
    }

    pub fn selection_bounds(&self, selected: &HashSet<ElementId>) -> Option<Rect> {
        let mut rect = Rect::NOTHING;
        let mut any = false;
        for el in &self.elements {
            if selected.contains(&el.id) {
                rect = rect.union(el.aabb());
                any = true;
            }
        }
        if any { Some(rect) } else { None }
    }

    pub fn content_bounds(&self) -> Option<Rect> {
        let mut rect = Rect::NOTHING;
        let mut any = false;
        for el in &self.elements {
            rect = rect.union(el.aabb());
            any = true;
        }
        if any { Some(rect) } else { None }
    }

    /// Updates endpoints of arrows bound to any moved/resized target element.
    pub fn update_bound_arrows(&mut self) {
        let snapshot: HashMap<ElementId, Element> = self
            .elements
            .iter()
            .filter(|e| e.is_bindable_target())
            .map(|e| (e.id.clone(), e.clone()))
            .collect();

        for el in &mut self.elements {
            let ElementKind::Arrow {
                points,
                start_binding,
                end_binding,
                ..
            } = &mut el.kind
            else {
                continue;
            };
            if points.len() < 2 {
                continue;
            }

            let mut world_pts: Vec<Pos2> = points
                .iter()
                .map(|p| Pos2::new(el.x + p[0], el.y + p[1]))
                .collect();

            let mut changed = false;

            let start_target = start_binding
                .as_ref()
                .and_then(|b| snapshot.get(&b.element_id).map(|t| (t, b.gap)));
            let end_target = end_binding
                .as_ref()
                .and_then(|b| snapshot.get(&b.element_id).map(|t| (t, b.gap)));

            if let Some((target, gap)) = start_target {
                let toward = if world_pts.len() == 2 {
                    end_target
                        .map(|(t, _)| t.center())
                        .unwrap_or(world_pts[1])
                } else {
                    world_pts[1]
                };
                let new_start = target.perimeter_point_toward(toward, gap);
                if new_start.distance(world_pts[0]) > 0.25 {
                    world_pts[0] = new_start;
                    changed = true;
                }
            }

            if let Some((target, gap)) = end_target {
                let last = world_pts.len() - 1;
                let toward = if world_pts.len() == 2 {
                    start_target
                        .map(|(t, _)| t.center())
                        .unwrap_or(world_pts[0])
                } else {
                    world_pts[last - 1]
                };
                let new_end = target.perimeter_point_toward(toward, gap);
                if new_end.distance(world_pts[last]) > 0.25 {
                    world_pts[last] = new_end;
                    changed = true;
                }
            }

            if changed {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for p in &world_pts {
                    min_x = min_x.min(p.x);
                    min_y = min_y.min(p.y);
                    max_x = max_x.max(p.x);
                    max_y = max_y.max(p.y);
                }
                el.x = min_x;
                el.y = min_y;
                el.width = (max_x - min_x).max(1.0);
                el.height = (max_y - min_y).max(1.0);
                *points = world_pts
                    .into_iter()
                    .map(|p| [p.x - min_x, p.y - min_y])
                    .collect();
                el.bump_version();
            }
        }
    }

    pub fn bring_to_front(&mut self, selected: &HashSet<ElementId>) {
        let mut rest = Vec::with_capacity(self.elements.len());
        let mut front = Vec::new();
        for el in self.elements.drain(..) {
            if selected.contains(&el.id) {
                front.push(el);
            } else {
                rest.push(el);
            }
        }
        rest.extend(front);
        self.elements = rest;
    }

    pub fn send_to_back(&mut self, selected: &HashSet<ElementId>) {
        let mut back = Vec::new();
        let mut rest = Vec::with_capacity(self.elements.len());
        for el in self.elements.drain(..) {
            if selected.contains(&el.id) {
                back.push(el);
            } else {
                rest.push(el);
            }
        }
        back.extend(rest);
        self.elements = back;
    }

    pub fn bring_forward(&mut self, selected: &HashSet<ElementId>) {
        if self.elements.len() < 2 {
            return;
        }
        for i in (0..self.elements.len() - 1).rev() {
            if selected.contains(&self.elements[i].id)
                && !selected.contains(&self.elements[i + 1].id)
            {
                self.elements.swap(i, i + 1);
            }
        }
    }

    pub fn send_backward(&mut self, selected: &HashSet<ElementId>) {
        if self.elements.len() < 2 {
            return;
        }
        for i in 1..self.elements.len() {
            if selected.contains(&self.elements[i].id)
                && !selected.contains(&self.elements[i - 1].id)
            {
                self.elements.swap(i, i - 1);
            }
        }
    }

    pub fn group_selection(&mut self, selected: &HashSet<ElementId>) {
        if selected.len() < 2 {
            return;
        }
        let gid = new_id();
        for el in &mut self.elements {
            if selected.contains(&el.id) {
                el.group_ids.push(gid.clone());
                el.bump_version();
            }
        }
    }

    pub fn ungroup_selection(&mut self, selected: &HashSet<ElementId>) {
        for el in &mut self.elements {
            if selected.contains(&el.id) {
                el.group_ids.pop();
                el.bump_version();
            }
        }
    }

    pub fn duplicate_elements(
        &mut self,
        source_elements: &[Element],
        offset: Vec2,
    ) -> HashSet<ElementId> {
        let mut id_map: HashMap<ElementId, ElementId> = HashMap::new();
        let mut group_map: HashMap<String, String> = HashMap::new();
        for el in source_elements {
            id_map.insert(el.id.clone(), new_id());
            for g in &el.group_ids {
                group_map.entry(g.clone()).or_insert_with(new_id);
            }
        }

        let mut new_ids = HashSet::new();
        for orig in source_elements {
            let mut copy = orig.clone();
            copy.id = id_map[&orig.id].clone();
            copy.seed = new_seed();
            copy.x += offset.x;
            copy.y += offset.y;
            copy.group_ids = orig
                .group_ids
                .iter()
                .map(|g| group_map[g].clone())
                .collect();
            if let ElementKind::Arrow {
                start_binding,
                end_binding,
                ..
            } = &mut copy.kind
            {
                if let Some(b) = start_binding {
                    if let Some(mapped) = id_map.get(&b.element_id) {
                        b.element_id = mapped.clone();
                    } else {
                        *start_binding = None;
                    }
                }
                if let Some(b) = end_binding {
                    if let Some(mapped) = id_map.get(&b.element_id) {
                        b.element_id = mapped.clone();
                    } else {
                        *end_binding = None;
                    }
                }
            }
            copy.bump_version();
            new_ids.insert(copy.id.clone());
            self.elements.push(copy);
        }
        new_ids
    }

    pub fn snap_value(&self, v: f32) -> f32 {
        if self.snap_to_grid && self.grid_size > 1.0 {
            (v / self.grid_size).round() * self.grid_size
        } else {
            v
        }
    }

    pub fn snap_pos(&self, p: Pos2) -> Pos2 {
        Pos2::new(self.snap_value(p.x), self.snap_value(p.y))
    }
}
