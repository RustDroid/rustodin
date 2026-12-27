//! Keeps the first window inside small screens.
//!
//! Windows opens each window a little further down and to the right than the
//! last one. On a common notebook that leaves the Start button under the
//! taskbar.

use eframe::egui::{Context, Pos2, Rect, Vec2, ViewportCommand, vec2};

/// Height of the taskbar of Windows.
const TASKBAR: f32 = 48.0;

/// Moves and shrinks the window if part of it cannot be seen. Returns whether
/// the size of the screen was already known.
pub(crate) fn fit_window(ctx: &Context) -> bool {
    let known = ctx.input(|input| {
        let view = input.viewport();
        Some((view.monitor_size?, view.outer_rect?, view.inner_rect?))
    });
    let Some((monitor, outer, inner)) = known else {
        return false;
    };
    let room = monitor - vec2(0.0, TASKBAR / ctx.zoom_factor());
    if let Some((position, size)) = fit(room, outer, inner.size()) {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
    }
    true
}

/// New position of the window and size of its contents, when it does not fit.
fn fit(room: Vec2, outer: Rect, inner: Vec2) -> Option<(Pos2, Vec2)> {
    let screen = Rect::from_min_size(Pos2::ZERO, room);
    // One that starts elsewhere is on another monitor, of unknown position.
    if screen.contains_rect(outer) || !screen.contains(outer.min) {
        return None;
    }
    let border = outer.size() - inner;
    let size = inner.min(room - border);
    Some((((room - border - size) * 0.5).to_pos2(), size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    const BORDER: Vec2 = vec2(16.0, 39.0);

    fn window(at: Pos2, inner: Vec2) -> (Rect, Vec2) {
        (Rect::from_min_size(at, inner + BORDER), inner)
    }

    #[test]
    fn a_window_that_fits_is_left_alone() {
        let (outer, inner) = window(pos2(52.0, 52.0), vec2(1180.0, 780.0));
        assert_eq!(fit(vec2(1920.0, 1032.0), outer, inner), None);
    }

    #[test]
    fn the_whole_window_is_seen_on_a_notebook() {
        let room = vec2(1366.0, 720.0);
        let (outer, inner) = window(pos2(78.0, 78.0), vec2(1180.0, 768.0));
        let (position, size) = fit(room, outer, inner).unwrap();
        assert_eq!(size, vec2(1180.0, 681.0));
        assert_eq!(position, pos2(85.0, 0.0));
        let placed = Rect::from_min_size(position, size + BORDER);
        assert!(Rect::from_min_size(Pos2::ZERO, room).contains_rect(placed));
    }

    #[test]
    fn a_window_on_another_monitor_stays_there() {
        let (outer, inner) = window(pos2(2000.0, 78.0), vec2(1180.0, 768.0));
        assert_eq!(fit(vec2(1366.0, 720.0), outer, inner), None);
    }
}
