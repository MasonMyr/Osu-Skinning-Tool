//! The skin check and what to do about its findings.
use crate::{app::{App, Tab}, skin::{catalog::{self, MODES}, report}, theme};
use egui::RichText;

impl App {
    pub(in crate::app) fn check_view(&mut self, ui: &mut egui::Ui) {
        let Some(skin) = &self.skin else { return };
        let (groups, missing) = self.report.get_or_insert_with(|| (report::check(skin), skin.missing_sizes().len()));
        let (mut again, mut open, mut make) = (false, None, false);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("Skin check", "Проверка скина")).heading());
            again = theme::ghost(ui, tr!("Check again", "Проверить заново")).clicked();
        });
        if *missing > 0 {
            make = theme::primary(ui, &trf!("Create missing sizes · {}", "Создать недостающие размеры · {}", missing)).clicked();
            ui.colored_label(theme::FOG, tr!("@2x from normal files and normal files from @2x. Enlarging keeps edges clean but cannot add detail, so draw important elements at @2x size.", "@2x из обычных файлов и обычные из @2x. При увеличении края остаются чистыми, но новых деталей не появится, поэтому важные элементы лучше рисовать сразу в размере @2x."));
        }
        if groups.is_empty() {
            ui.colored_label(theme::MINT, tr!("No problems found.", "Замечаний нет."));
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for group in groups.iter() {
                egui::CollapsingHeader::new(RichText::new(format!("{} · {}", group.title, group.items.len())).family(theme::bold())).id_salt(&group.title).show(ui, |ui| {
                    ui.colored_label(theme::FOG, group.hint);
                    for (name, note) in &group.items {
                        ui.horizontal(|ui| {
                            if ui.link(RichText::new(name).monospace()).clicked() {
                                open = Some(name.clone());
                            }
                            ui.colored_label(theme::ASH, note);
                        });
                    }
                });
            }
        });
        if again {
            self.report = None;
        }
        if make {
            let stems = self.skin.as_ref().unwrap().missing_sizes().into_iter().map(|m| m.0).collect();
            let result = self.on_disk("", stems, |skin| Ok(skin.make_sizes()));
            self.say(result.and_then(|(made, bad)| match bad {
                0 => Ok(trf!("Files created: {}", "Создано файлов: {}", made)),
                _ => Err(trf!("Files created: {}, unreadable pictures skipped: {}", "Создано файлов: {}, нечитаемых картинок пропущено: {}", made, bad)),
            }));
        }
        if let Some(name) = open {
            if let Some(e) = self.listed(&name) {
                self.mode = MODES.iter().position(|m| *m == e.mode).unwrap_or(0);
            }
            self.filter.clear();
            // A frame is inside its animation in the list.
            if let Some((base, _)) = catalog::animation_of(&name) {
                self.unfolded.insert(base.to_string());
            }
            self.selected = Some(name);
            self.tab = Tab::Editor;
            self.view = self.now;
        }
    }
}
