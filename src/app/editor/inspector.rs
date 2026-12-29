//! The right column: what can be done with the element, and how its picture is placed.
use crate::{app::{dialogs::digits, disk, pick_images, App, Base}, skin::{self, catalog, compose}, theme};
use egui::{Color32, RichText};

impl App {
    pub(in crate::app) fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, size, blank, absent, .. }) = self.base.clone() else {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("How it works", "Как это работает")).heading());
                for (n, step) in tr!(["Pick an element on the left", "Add your image", "Position it and save"], ["Выберите элемент слева", "Вставьте свою картинку", "Подвиньте и сохраните"]).iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", n + 1)).monospace().color(theme::PINK));
                        ui.colored_label(theme::ASH, *step);
                    });
                }
            });
            return;
        };
        ui.label(RichText::new(&name).family(theme::bold()).size(20.0).color(Color32::WHITE));
        ui.colored_label(theme::FOG, format!("{}×{} px (SD)", size.0, size.1));
        if self.skin.as_ref().is_some_and(|s| !s.frames(&name).is_empty()) {
            ui.colored_label(theme::GOLD, tr!("The skin has animation frames: the game shows them instead of this file. Pick them in the strip above the canvas.", "В скине есть кадры анимации: игра покажет их, а не этот файл. Выберите кадр в ленте над холстом."));
        }
        let has_layer = self.edits.contains_key(&name);
        let ctx = ui.ctx().clone();
        theme::section(ui, tr!("Image", "Картинка"), |ui| {
            let pick = if has_layer { theme::ghost(ui, tr!("Replace image…", "Заменить картинку…")) } else { theme::primary(ui, tr!("Add image…", "Вставить картинку…")) };
            if pick.clicked()
                && let Some(path) = pick_images().pick_file()
            {
                self.place_image(&ctx, path);
            }
            if !has_layer && !blank && !absent && theme::ghost(ui, tr!("Edit current", "Править текущую")).on_hover_text(tr!("Recolour, crop or move the current image", "Перекрасить, обрезать или сдвинуть картинку, которая есть сейчас")).clicked() {
                self.edit_current(&ctx);
            }
            if theme::ghost(ui, tr!("Add text…", "Добавить текст…")).clicked() {
                self.open_text();
            }
            if digits::is_digit(&name) && theme::ghost(ui, tr!("All digits from a font…", "Все цифры из шрифта…")).clicked() {
                self.open_digits();
            }
        });
        theme::section(ui, tr!("Another program", "Другая программа"), |ui| self.external_buttons(ui, &name, size));
        if theme::section(ui, tr!("In the skin", "В скине"), |ui| self.presence(ui, &name, blank, absent)) {
            return;
        }
        if let Some(edit) = self.edits.get_mut(&name) {
            let before = edit.clone();
            let l = &mut edit.layer;
            let mut changed = false;
            theme::section(ui, tr!("Position", "Положение"), |ui| {
                ui.horizontal(|ui| {
                    for (label, value) in [("X", &mut l.x), ("Y", &mut l.y)] {
                        ui.colored_label(theme::ASH, label);
                        changed |= ui.add(egui::DragValue::new(value).speed(0.5).range(-4096.0..=4096.0).max_decimals(1)).changed();
                    }
                });
                ui.colored_label(theme::ASH, tr!("Scale", "Масштаб"));
                changed |= ui.add(egui::Slider::new(&mut l.scale, 0.01..=16.0).logarithmic(true).clamping(egui::SliderClamping::Edits).max_decimals(3)).changed();
                ui.colored_label(theme::ASH, tr!("Width (stretch)", "Ширина (растянуть)"));
                changed |= ui.add(egui::Slider::new(&mut l.stretch, 0.1..=10.0).logarithmic(true).clamping(egui::SliderClamping::Edits).max_decimals(2)).changed();
                ui.colored_label(theme::ASH, tr!("Rotation", "Поворот"));
                changed |= ui.add(egui::Slider::new(&mut l.angle, -180.0..=180.0).suffix("°").max_decimals(0)).changed();
                ui.horizontal_wrapped(|ui| {
                    for (label, cover) in [(tr!("Fit", "Вписать"), false), (tr!("Fill", "Заполнить"), true)] {
                        if theme::ghost(ui, label).clicked() {
                            (l.x, l.y, l.scale) = (0.0, 0.0, l.fit_scale(edit.src.dimensions(), cover));
                            changed = true;
                        }
                    }
                    if theme::ghost(ui, tr!("Centre", "По центру")).clicked() {
                        (l.x, l.y) = (0.0, 0.0);
                        changed = true;
                    }
                });
            });
            theme::section(ui, tr!("Crop", "Обрезка"), |ui| {
                for (i, label) in tr!(["Left", "Top", "Right", "Bottom"], ["Слева", "Сверху", "Справа", "Снизу"]).into_iter().enumerate() {
                    // Opposite sides together never remove the whole picture.
                    let limit: f32 = 0.95 - l.crop[(i + 2) % 4];
                    ui.colored_label(theme::ASH, label);
                    changed |= ui.add(theme::percent(&mut l.crop[i], 0.0..=limit.max(0.0))).changed();
                }
            });
            theme::section(ui, tr!("Colour", "Цвет"), |ui| {
                for (i, (label, range)) in [(tr!("Hue", "Оттенок"), -180.0..=180.0), (tr!("Saturation", "Насыщенность"), 0.0..=2.0), (tr!("Brightness", "Яркость"), 0.0..=2.0)].into_iter().enumerate() {
                    ui.colored_label(theme::ASH, label);
                    changed |= ui.add(egui::Slider::new(&mut l.colour[i], range).max_decimals(2)).changed();
                }
                if l.colour != compose::PLAIN && theme::ghost(ui, tr!("Reset colour", "Сбросить цвет")).clicked() {
                    l.colour = compose::PLAIN;
                    changed = true;
                }
            });
            theme::section(ui, tr!("Canvas", "Холст"), |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::DragValue::new(&mut l.w).range(1..=skin::LARGEST / 2).clamp_existing_to_range(false)).changed();
                    ui.colored_label(theme::FOG, "×");
                    changed |= ui.add(egui::DragValue::new(&mut l.h).range(1..=skin::LARGEST / 2).clamp_existing_to_range(false)).changed();
                });
                changed |= ui.checkbox(&mut l.keep_base, tr!("Keep original underneath", "Оставить оригинал снизу")).changed();
            });
            if changed {
                edit.dirty = true;
                self.pending.get_or_insert((name.clone(), Some(before)));
            }
        }
        theme::section(ui, tr!("View", "Вид"), |ui| {
            ui.checkbox(&mut self.show_guides, tr!("Guides", "Направляющие"));
            ui.checkbox(&mut self.snap, tr!("Snapping (hold Alt to skip)", "Прилипание (Alt — без него)"));
            ui.colored_label(theme::ASH, tr!("Original opacity", "Прозрачность оригинала"));
            ui.add(egui::Slider::new(&mut self.ghost, 0.0..=1.0).show_value(false));
        });
    }

    /// Whether the skin has the element at all. Returns true when its files changed.
    fn presence(&mut self, ui: &mut egui::Ui, name: &str, blank: bool, absent: bool) -> bool {
        let edited = self.skin.as_ref().is_some_and(|s| s.is_edited(name));
        if absent {
            ui.colored_label(theme::GOLD, tr!("Not in the skin. The game shows its default.", "Нет в скине. Игра покажет стандартный."));
            let known = catalog::TEMPLATE.iter().map(|t| catalog::stem_of(t.0)).any(|stem| stem == name || catalog::frame_parent(stem) == Some(name));
            if (known || edited) && theme::ghost(ui, tr!("Bring back", "Вернуть в скин")).clicked() {
                self.bring_back(name);
                return true;
            }
        }
        if blank {
            ui.colored_label(theme::GOLD, tr!("The element is blank: invisible in game.", "Элемент пустой: в игре его не видно."));
        }
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if !blank && name != "menu-background" && theme::ghost(ui, tr!("Make blank", "Сделать пустым")).on_hover_text(tr!("Write a transparent picture, so nothing is shown in game. Undo with Ctrl+Z", "Записать прозрачную картинку, чтобы в игре ничего не было видно. Отмена: Ctrl+Z")).clicked() {
                let result = self.on_disk(name, self.family(name), |skin| skin.blank(name));
                self.say(result.map(|()| trf!("{name}: now blank", "{name}: теперь пустой")));
                changed = true;
            }
            if !absent && theme::ghost(ui, tr!("Delete", "Удалить")).on_hover_text(tr!("Remove the files from the skin, so the game shows its default. Undo with Ctrl+Z", "Убрать файлы из скина, и игра покажет стандартный элемент. Отмена: Ctrl+Z")).clicked() {
                self.delete(name);
                changed = true;
            }
            if !absent && edited && theme::ghost(ui, tr!("Restore original", "Вернуть как было")).on_hover_text(tr!("Bring back the files from before the first save", "Восстановить файлы, бывшие до первого сохранения")).clicked() {
                let result = self.take_out(name, |skin| skin.restore_original(name));
                self.say(result.map(|()| trf!("{name}: restored", "{name}: восстановлено")));
                changed = true;
            }
        });
        changed
    }

    /// Save and undo stay in place while the inspector scrolls.
    pub(in crate::app) fn actions(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, .. }) = self.base.clone() else { return };
        ui.horizontal_wrapped(|ui| {
            let dirty = self.edits.get(&name).is_some_and(|e| e.dirty);
            if ui.add_enabled_ui(dirty, |ui| theme::primary(ui, tr!("Save", "Сохранить"))).inner.on_hover_text("Ctrl+S").clicked() {
                self.save_current();
            }
            if ui.add_enabled_ui(!self.undo.is_empty() || self.pending.is_some(), |ui| theme::ghost(ui, tr!("Undo", "Отменить"))).inner.on_hover_text(tr!("Ctrl+Z, again with Ctrl+Y", "Ctrl+Z, вернуть: Ctrl+Y")).clicked() {
                self.undo_step();
            }
            if dirty && theme::ghost(ui, tr!("Discard edits", "Убрать правки")).clicked() {
                let old = self.edits.remove(&name);
                self.pending = None;
                self.push_undo(disk::Step::edit(name.clone(), old));
                self.base = None;
            }
        });
    }
}
