//! Small and scaled screens: the window fits the monitor, and an interface that has no room is
//! shrunk as a whole instead of losing controls off the edge.
use super::App;
use egui::{vec2, Vec2, ViewportCommand};

/// The layout needs this many points.
const ROOM: Vec2 = vec2(1180.0, 640.0);
/// A monitor smaller than this cannot take the opening size (1360×840) with its title and taskbar.
const OPENING: Vec2 = vec2(1360.0, 900.0);

/// How much to shrink for a window of `size` points at normal zoom.
fn fit(size: Vec2) -> f32 {
    (size.x / ROOM.x).min(size.y / ROOM.y).min(1.0)
}

impl App {
    pub(super) fn fit_window(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        // Sizes in points shrink as the zoom grows; times the zoom they stay put.
        let wanted = fit(ctx.content_rect().size() * zoom);
        if self.fitted.is_none() && ctx.input(|i| i.viewport().monitor_size).is_some_and(|m| (m * zoom).x < OPENING.x || (m * zoom).y < OPENING.y) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        // Set only when the window asks for something else, so Ctrl + and - keep working.
        if (wanted - self.fitted.unwrap_or(1.0)).abs() > 0.005 {
            ctx.set_zoom_factor(wanted);
        }
        if self.fitted.is_none_or(|f| (wanted - f).abs() > 0.005) {
            self.fitted = Some(wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_screens_shrink_the_interface() {
        assert_eq!((fit(vec2(1360.0, 840.0)), fit(ROOM), fit(vec2(3000.0, 2000.0))), (1.0, 1.0, 1.0));
        // 1366×768 at 150% and 200% scaling, less the taskbar and the title.
        for size in [vec2(910.0, 455.0), vec2(683.0, 340.0)] {
            let k = fit(size);
            assert!(k < 1.0 && ROOM.x * k <= size.x + 0.1 && ROOM.y * k <= size.y + 0.1, "{size:?}: {k}");
        }
    }
}
