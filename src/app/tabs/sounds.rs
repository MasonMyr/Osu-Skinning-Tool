//! Sounds of the skin: play, replace, mute.
use crate::{app::App, lang, sound, theme};
use egui::{vec2, RichText};
use std::path::Path;

impl App {
    pub(in crate::app) fn sounds_view(&mut self, ui: &mut egui::Ui) {
        let Some(skin) = &self.skin else { return };
        let mut groups: Vec<(&str, Vec<String>)> = sound::KNOWN.iter().map(|(g, names)| (*g, names.split(' ').map(String::from).collect())).collect();
        let other: Vec<String> = skin.sounds().into_iter().filter(|s| !groups.iter().any(|g| g.1.iter().any(|n| n.eq_ignore_ascii_case(s)))).collect();
        if !other.is_empty() {
            groups.push((tr!("Other skin files", "Другие файлы скина"), other));
        }
        ui.label(RichText::new(tr!("Sounds", "Звуки")).heading());
        ui.colored_label(theme::FOG, tr!("wav, mp3 or ogg. Where the skin has no sound, the game uses the default.", "wav, mp3 или ogg. Где в скине звука нет, игра берёт стандартный."));
        let (mut play, mut stop, mut replace, mut silence, mut revert) = (None, false, None, None, None);
        let playing = self.player.playing().map(Path::to_path_buf);
        if playing.is_some() {
            // The button changes back when the sound ends.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (group, names) in &groups {
                ui.add_space(8.0);
                ui.label(RichText::new(lang::group(group)).small().color(theme::FOG));
                for name in names {
                    ui.horizontal(|ui| {
                        let file = skin.sound(name);
                        let muted = file.as_ref().is_some_and(|f| *self.muted.entry(name.clone()).or_insert_with(|| sound::silent(f)));
                        // Both labels take the same room, so the row does not move.
                        ui.allocate_ui_with_layout(vec2(88.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(88.0);
                            if file.is_some() && file == playing {
                                stop = theme::primary(ui, tr!("Stop", "Стоп")).clicked() || stop;
                            } else if ui.add_enabled_ui(file.is_some() && !muted, |ui| theme::ghost(ui, tr!("Play", "Играть"))).inner.clicked() {
                                play = file.clone();
                            }
                        });
                        let (note, color) = match &file {
                            _ if muted => (tr!("muted", "без звука"), theme::GOLD),
                            _ if skin.sound_edited(name) => (tr!("changed", "изменён"), theme::PINK),
                            Some(_) => (tr!("in skin", "в скине"), theme::MINT),
                            None => (tr!("default", "стандартный"), theme::FOG),
                        };
                        ui.allocate_ui_with_layout(vec2(280.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(280.0);
                            ui.label(RichText::new(name).monospace());
                        });
                        ui.allocate_ui_with_layout(vec2(100.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_width(100.0);
                            ui.colored_label(color, note);
                        });
                        if theme::ghost(ui, tr!("Replace…", "Заменить…")).clicked() {
                            replace = Some(name.clone());
                        }
                        if ui.add_enabled_ui(!muted, |ui| theme::ghost(ui, tr!("Mute", "Заглушить"))).inner.clicked() {
                            silence = Some(name.clone());
                        }
                        if skin.sound_edited(name) && theme::ghost(ui, tr!("Restore", "Вернуть")).clicked() {
                            revert = Some(name.clone());
                        }
                    });
                }
            }
        });
        if stop || replace.is_some() || silence.is_some() || revert.is_some() {
            self.player.stop();
        }
        let result = if let Some(path) = play {
            self.player.play(&path).err().map(Err)
        } else if let Some(name) = replace {
            let file = rfd::FileDialog::new().add_filter(tr!("Sound", "Звук"), &sound::EXTENSIONS).pick_file();
            file.map(|f| self.on_sounds(std::slice::from_ref(&name), |skin| skin.replace_sound(&name, &f)).map(|()| trf!("{name}: replaced", "{name}: заменён")))
        } else if let Some(name) = silence {
            Some(self.on_sounds(std::slice::from_ref(&name), |skin| skin.silence_sound(&name)).map(|()| trf!("{name}: now muted", "{name}: теперь без звука")))
        } else {
            revert.map(|name: String| self.on_sounds(std::slice::from_ref(&name), |skin| skin.revert_sound(&name)).map(|()| trf!("{name}: restored", "{name}: восстановлен")))
        };
        if let Some(result) = result {
            self.say(result);
        }
    }
}
