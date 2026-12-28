//! The "new skin" popup: name, how much to put in it and for which modes.
use super::App;
use crate::{catalog::Template, skin::Skin, theme};
use egui::{vec2, RichText};

const MODES: [&str; 4] = ["osu!", "taiko", "catch", "mania"];

pub struct NewSkin {
    template: Template,
    error: Option<String>,
}

impl App {
    pub(super) fn open_new_skin(&mut self) {
        // The last choice is kept for the next skin.
        self.creating = Some(NewSkin { template: self.template, error: None });
    }

    pub(super) fn new_skin_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.creating.take() else { return };
        let (mut create, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("new-skin")).frame(theme::card()).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.label(RichText::new(tr!("New skin", "Новый скин")).heading());
            let field = ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text(tr!("Skin name", "Название скина")).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY));
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            ui.label(RichText::new(tr!("Set", "Набор")).family(theme::bold()));
            let mut set = usize::from(!d.template.full);
            theme::tabs(ui, "set", &tr!(["Full", "Minimal"], ["Полный", "Минимальный"]), &mut set);
            d.template.full = set == 0;
            let about = if d.template.full {
                tr!("Every element of the chosen modes and the whole interface", "Все элементы выбранных режимов и весь интерфейс")
            } else {
                tr!("Only what the chosen modes look broken without. No flashes, popups, tails or cursor centre", "Только то, без чего выбранные режимы выглядят сломанными. Без вспышек, всплывашек, хвостов и центра курсора")
            };
            // Room for two lines (and their rounding) either way, so the dialog does not jump.
            ui.scope(|ui| {
                ui.set_min_height(2.0 * ui.text_style_height(&egui::TextStyle::Body) + 2.0);
                ui.colored_label(theme::FOG, about);
            });

            ui.label(RichText::new(tr!("Modes", "Режимы")).family(theme::bold()));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(20.0, 8.0);
                for (label, on) in MODES.into_iter().zip(&mut d.template.modes) {
                    ui.checkbox(on, label);
                }
            });
            let ready = !self.new_name.trim().is_empty() && d.template.modes.contains(&true);
            if let Some(e) = &d.error {
                ui.colored_label(theme::GOLD, e);
            }
            ui.horizontal(|ui| {
                create = ui.add_enabled_ui(ready, |ui| theme::primary(ui, tr!("Create", "Создать"))).inner.clicked() || (enter && ready);
                cancel = theme::ghost(ui, tr!("Cancel", "Отмена")).clicked();
            });
        });
        self.template = d.template;
        if create {
            match Skin::create(&self.skins_dir, &self.new_name, d.template) {
                Ok(skin) => {
                    self.new_name.clear();
                    self.open(Ok(skin));
                    return;
                }
                // Stay open, so the name can be fixed.
                Err(e) => d.error = Some(e),
            }
        }
        if !cancel && !modal.should_close() {
            self.creating = Some(d);
        }
    }
}
