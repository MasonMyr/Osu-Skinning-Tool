//! News about a newer release on the start screen: looked for at start and on request.
use crate::{theme, update};
use std::sync::mpsc;

pub struct Updates {
    rx: Option<mpsc::Receiver<update::Answer>>,
    answer: Option<update::Answer>,
    /// The user pressed the button, so every answer is worth showing.
    asked: bool,
}

impl Updates {
    pub fn new(ctx: &egui::Context) -> Self {
        Updates { rx: Some(update::check(ctx.clone())), answer: None, asked: false }
    }

    /// The button and what is known. At start only a newer version is mentioned.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(answer) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (self.rx, self.answer) = (None, Some(answer));
        }
        let button = ui.add_enabled_ui(self.rx.is_none(), |ui| theme::ghost(ui, tr!("Check for updates", "Проверить обновления"))).inner;
        if button.clicked() {
            (self.rx, self.answer, self.asked) = (Some(update::check(ui.ctx().clone())), None, true);
        }
        match &self.answer {
            Some(Ok(Some(version))) => {
                ui.hyperlink_to(trf!("Version {version} is available: download", "Доступна версия {version}: скачать"), update::PAGE);
            }
            Some(Ok(None)) if self.asked => {
                ui.colored_label(theme::MINT, tr!("You have the latest version", "У вас последняя версия"));
            }
            Some(Err(e)) if self.asked => {
                ui.colored_label(theme::GOLD, trf!("Could not check: {e}", "Не удалось проверить: {e}"));
            }
            None if self.asked => {
                ui.spinner();
            }
            _ => {}
        }
    }
}
