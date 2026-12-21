use egui::{Pos2, Rect, Vec2};

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// World coordinate currently mapped to the center of the canvas viewport.
    pub center: Pos2,
    /// Scale factor (1.0 = 100%, 0.1 = 10%, 5.0 = 500%).
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Pos2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub const MIN_ZOOM: f32 = 0.1;
    pub const MAX_ZOOM: f32 = 5.0;

    pub fn world_to_screen(&self, world: Pos2, viewport: Rect) -> Pos2 {
        let vp_center = viewport.center();
        Pos2::new(
            vp_center.x + (world.x - self.center.x) * self.zoom,
            vp_center.y + (world.y - self.center.y) * self.zoom,
        )
    }

    pub fn screen_to_world(&self, screen: Pos2, viewport: Rect) -> Pos2 {
        let vp_center = viewport.center();
        Pos2::new(
            self.center.x + (screen.x - vp_center.x) / self.zoom,
            self.center.y + (screen.y - vp_center.y) / self.zoom,
        )
    }

    pub fn world_rect_to_screen(&self, world_rect: Rect, viewport: Rect) -> Rect {
        Rect::from_min_max(
            self.world_to_screen(world_rect.min, viewport),
            self.world_to_screen(world_rect.max, viewport),
        )
    }

    pub fn pan_screen_delta(&mut self, screen_delta: Vec2) {
        self.center -= screen_delta / self.zoom;
    }

    /// Zooms while keeping the world point under `cursor_screen` fixed on screen.
    pub fn zoom_at(&mut self, factor: f32, cursor_screen: Pos2, viewport: Rect) {
        let before = self.screen_to_world(cursor_screen, viewport);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let after = self.screen_to_world(cursor_screen, viewport);
        self.center += before - after;
    }

    pub fn set_zoom(&mut self, new_zoom: f32) {
        self.zoom = new_zoom.clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
    }

    pub fn reset(&mut self) {
        self.center = Pos2::ZERO;
        self.zoom = 1.0;
    }

    pub fn fit_rect(&mut self, content: Rect, viewport: Rect, padding: f32) {
        let avail_w = (viewport.width() - padding * 2.0).max(64.0);
        let avail_h = (viewport.height() - padding * 2.0).max(64.0);
        let cw = content.width().max(20.0);
        let ch = content.height().max(20.0);
        let scale = (avail_w / cw).min(avail_h / ch).clamp(Self::MIN_ZOOM, 2.0);
        self.center = content.center();
        self.zoom = scale;
    }
}
