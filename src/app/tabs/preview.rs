//! The skin in play: scene, clock and beatmap background.
use crate::{app::{pick_images, texture, App}, preview, skin, theme};

impl App {
    pub(in crate::app) fn preview_tab(&mut self, ui: &mut egui::Ui, dt: f64) {
        ui.horizontal_wrapped(|ui| {
            theme::tabs(ui, "scenes", &preview::scenes(), &mut self.scene);
            if theme::ghost(ui, if self.playing { tr!("Stop", "Стоп") } else { tr!("Play", "Играть") }).clicked() {
                self.playing = !self.playing;
            }
            if theme::ghost(ui, tr!("Background…", "Фон карты…")).on_hover_text(tr!("Check how the skin reads over a beatmap picture. You can also drop one here", "Проверить, как скин читается на картинке карты. Её можно и перетащить сюда")).clicked()
                && let Some(path) = pick_images().pick_file()
            {
                self.load_backdrop(ui.ctx(), &path);
            }
            if self.backdrop.is_some() {
                ui.colored_label(theme::ASH, tr!("Dim", "Затемнение"));
                ui.add(theme::percent(&mut self.dim, 0.0..=1.0));
                if theme::ghost(ui, tr!("Remove", "Убрать")).clicked() {
                    self.backdrop = None;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.colored_label(theme::FOG, tr!("Close to the game, not identical.", "Близко к игре, но не один в один."));
            ui.hyperlink_to(tr!("What differs", "Что отличается"), concat!(env!("CARGO_PKG_REPOSITORY"), "/blob/main/docs/preview-differences.md"));
            ui.hyperlink_to(tr!("Report a mismatch", "Сообщить о расхождении"), concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new?template=preview-mismatch.yml"));
        });
        if self.playing {
            self.clock += dt.min(0.1);
            ui.ctx().request_repaint();
        }
        if let Some(skin) = &self.skin {
            // Not `settings()`: that would borrow the whole app next to the cache.
            let ini = self.ini.as_deref().unwrap_or(&self.ini_view);
            let view = preview::View { scene: self.scene, keys: &mut self.mania_keys, time: self.clock, backdrop: self.backdrop.as_ref().map(|b| (b, self.dim)) };
            preview::show(ui, skin, &mut self.cache, ini, view);
        }
    }

    pub(in crate::app) fn load_backdrop(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| skin::load_image(&b)) {
            Ok(img) => self.backdrop = Some(texture(ctx, "backdrop", &img)),
            Err(e) => self.say(Err(trf!("Could not open {}: {e}", "Не удалось открыть {}: {e}", path.display()))),
        }
    }
}
