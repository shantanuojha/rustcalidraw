use egui::Pos2;

/// Thin raw pointer samples so strokes stay clean and responsive.
pub fn should_append_point(points: &[[f32; 2]], candidate: [f32; 2], min_dist: f32) -> bool {
    let Some(last) = points.last() else {
        return true;
    };
    let dx = candidate[0] - last[0];
    let dy = candidate[1] - last[1];
    dx * dx + dy * dy >= min_dist * min_dist
}

/// Applies two passes of Chaikin corner-cutting for smooth organic ink curves.
pub fn smooth_polyline(points: &[Pos2]) -> Vec<Pos2> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut current = points.to_vec();
    for _ in 0..2 {
        let mut next = Vec::with_capacity(current.len() * 2);
        next.push(current[0]);
        for seg in current.windows(2) {
            let p0 = seg[0];
            let p1 = seg[1];
            next.push(Pos2::new(
                p0.x * 0.75 + p1.x * 0.25,
                p0.y * 0.75 + p1.y * 0.25,
            ));
            next.push(Pos2::new(
                p0.x * 0.25 + p1.x * 0.75,
                p0.y * 0.25 + p1.y * 0.75,
            ));
        }
        if let Some(&last) = current.last() {
            next.push(last);
        }
        current = next;
    }
    current
}
