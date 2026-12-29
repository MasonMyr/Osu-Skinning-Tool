//! The card that appears next to a line of the list: what the element is and how it looks in game.
use crate::{app::App, preview, skin::{catalog, describe}, theme};
use egui::{pos2, Color32, Rect, RichText};

/// Seconds the pointer has to rest on a line, so a passing pointer shows nothing.
const DELAY: f64 = 0.3;
const PICTURE: egui::Vec2 = egui::Vec2 { x: 320.0, y: 180.0 };

/// The line under the pointer in this frame.
pub struct Line {
    pub name: String,
    pub rect: Rect,
    /// The skin has the element.
    pub present: bool,
    /// The status of the line and its colour.
    pub note: (&'static str, Color32),
    pub dirty: bool,
}

#[derive(Default)]
pub struct Peek {
    pub line: Option<Line>,
    /// A clicked line: no card until the pointer leaves it, it would cover the editor.
    pub clicked: Option<String>,
    /// Which element is being looked at and since when.
    since: Option<(String, f64)>,
}

impl App {
    /// Shown after the panels, once the line under the pointer is known.
    pub(in crate::app) fn peek(&mut self, ctx: &egui::Context) {
        let line = self.peek.line.take();
        let dialog = self.text.is_some() || self.digits.is_some() || self.leave.is_some() || self.ini_help;
        let (Some(line), Some(skin), false) = (line, &self.skin, dialog) else {
            self.peek = Default::default();
            return;
        };
        if self.peek.clicked.as_ref() == Some(&line.name) {
            return;
        }
        self.peek.clicked = None;
        if self.peek.since.as_ref().is_none_or(|s| s.0 != line.name) {
            self.peek.since = Some((line.name.clone(), self.now));
        }
        let waited = self.now - self.peek.since.as_ref().map_or(self.now, |s| s.1);
        if waited < DELAY {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(DELAY - waited));
            return;
        }
        let ini = self.ini.as_deref().unwrap_or(&self.ini_view);
        let mode = self.listed(&line.name).map_or("Interface", |e| e.mode);
        // A single frame of an animation is shown as it is; a digit is not a frame.
        let whole = catalog::animation_of(&line.name).is_none_or(|a| a.0 == line.name);
        let (name, cache) = (&line.name, &mut self.cache);
        let at = pos2(line.rect.right() + 24.0, line.rect.top());
        egui::Area::new(egui::Id::unique("peek")).order(egui::Order::Tooltip).fixed_pos(at).interactable(false).constrain(true).show(ctx, |ui| {
            theme::card().fill(theme::GRAPHITE).show(ui, |ui| {
                ui.set_width(PICTURE.x);
                ui.label(RichText::new(name).monospace().color(Color32::WHITE));
                ui.colored_label(theme::PEARL, describe::about(name));
                let (area, _) = ui.allocate_exact_size(PICTURE, egui::Sense::hover());
                let camera = whole.then(|| preview::camera(ui.painter(), skin, cache, ini, name, mode)).flatten();
                let drawn = preview::peek(ui.painter(), area, skin, cache, ini, (name, camera), waited - DELAY);
                if !drawn {
                    ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, tr!("No picture", "Нет картинки"), egui::FontId::proportional(14.0), theme::FOG);
                }
                // Unsaved work comes first: the picture above is still the old one. What the skin
                // lacks has one line that says both things.
                match (line.dirty, line.present, drawn) {
                    (true, ..) => ui.colored_label(theme::PINK, tr!("Not saved: the card shows the saved picture", "Не сохранено: на карточке сохранённая картинка")),
                    (false, true, _) => ui.colored_label(line.note.1, line.note.0),
                    (false, false, true) => ui.colored_label(theme::GOLD, tr!("Not in your skin: showing the standard picture", "Нет в вашем скине: показана стандартная картинка")),
                    (false, false, false) => ui.colored_label(theme::GOLD, tr!("Not in your skin, and OST has no standard picture of it", "Нет в вашем скине, и стандартной картинки у OST нет")),
                };
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}
