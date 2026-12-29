//! The "Open in osu!" button: saves what is not saved and hands the skin to the running game.
use super::App;
use crate::{osu::{self, Game}, theme};
use egui::RichText;
use std::{sync::mpsc, time::Duration};

/// How often to look whether the game runs, in seconds.
const LOOK: f64 = 1.0;

pub struct OpenInGame {
    game: Game,
    looked: f64,
    /// Answer of the hand-over in progress.
    rx: Option<mpsc::Receiver<Result<(), String>>>,
}

impl OpenInGame {
    pub fn new() -> Self {
        OpenInGame { game: Game::Missing, looked: f64::MIN, rx: None }
    }

    /// The game is writing the files of the skin right now.
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
}

impl App {
    /// Reads the answer of a hand-over and keeps the window closed to input until it comes: the
    /// game is writing over the files of the skin, so nothing else may. Returns whether it is busy.
    pub(super) fn poll_in_game(&mut self, ctx: &egui::Context) -> bool {
        if let Some(result) = self.in_game.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.in_game.rx = None;
            // The game wrote the same pictures again; that is no edit by another program.
            self.rewatch_all();
            self.say(result.map(|()| tr!("osu! has turned the skin on", "osu! включила скин").to_string()));
        }
        if !self.in_game.busy() {
            return false;
        }
        egui::Modal::new(egui::Id::unique("handing-over")).frame(theme::card()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr!("osu! is taking the skin…", "osu! принимает скин…")));
            });
        });
        ctx.request_repaint_after(Duration::from_millis(100));
        true
    }

    pub(super) fn open_in_game_button(&mut self, ui: &mut egui::Ui) {
        if self.now - self.in_game.looked >= LOOK {
            self.in_game.looked = self.now;
            self.in_game.game = osu::game();
        }
        // Only a window in use has to notice the game starting.
        if ui.input(|i| i.focused) {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(LOOK));
        }
        let hint = match self.in_game.game {
            Game::Missing => tr!("osu! is not running (only osu!stable can be updated this way)", "osu! не запущена (так обновить можно только osu!stable)"),
            Game::Busy => osu::busy(),
            Game::Ready => tr!("Saves your changes and hands the skin to osu!, which turns it on and reloads it", "Сохранит правки и передаст скин в osu!: игра сама включит и перечитает его"),
        };
        let ready = self.in_game.game == Game::Ready && !self.in_game.busy();
        let button = ui.add_enabled_ui(ready, |ui| theme::ghost(ui, tr!("Open in osu!", "Открыть в osu!"))).inner.on_hover_text(hint).on_disabled_hover_text(hint);
        if button.clicked() {
            // Refused before anything is written.
            if let Some(Err(e)) = self.skin.as_ref().map(|s| osu::accepts(&s.dir)) {
                return self.say(Err(e));
            }
            if self.unsaved() > 0 {
                self.save_all();
            }
            // Something could not be saved, and the reason is on the screen.
            if self.unsaved() == 0 && let Some(skin) = &self.skin {
                self.in_game.rx = Some(osu::open_skin(ui.ctx().clone(), skin.dir.clone()));
            }
        }
    }
}
