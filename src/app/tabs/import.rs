//! Taking elements and sounds from another skin.
use crate::{app::{texture, App}, skin::{self, archive, catalog::{self, MODES}, Skin}, theme};
use egui::{vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind};
use std::{collections::BTreeSet, path::Path};

/// Full-width row that reacts to the pointer.
fn row(ui: &mut egui::Ui, height: f32) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), theme::FAST);
    ui.painter().rect(rect, 8.0, theme::mix(theme::OBSIDIAN, theme::GRAPHITE, t), Stroke::new(1.0, theme::mix(theme::IRON, theme::PINK, t)), StrokeKind::Inside);
    (rect, resp.on_hover_cursor(egui::CursorIcon::PointingHand))
}

impl App {
    pub(in crate::app) fn import_view(&mut self, ui: &mut egui::Ui) {
        let Some(current) = self.skin.as_ref().map(|s| s.dir.clone()) else { return };
        if self.source.is_none() {
            return self.choose_source(ui, &current);
        }
        let source = Skin { dir: self.source.as_ref().unwrap().dir.clone() };
        let (mut change, mut apply, mut sounds) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(trf!("From skin “{}”", "Из скина «{}»", skin::name_of(&source.dir))).heading());
            change = theme::ghost(ui, tr!("Another skin", "Другой скин")).clicked();
            sounds = theme::ghost(ui, tr!("Copy all sounds", "Перенести все звуки")).clicked();
            let picked = self.picked.len();
            apply = ui.add_enabled_ui(picked > 0, |ui| theme::primary(ui, &trf!("Copy selected · {picked}", "Перенести выбранные · {picked}"))).inner.clicked();
        });
        ui.horizontal_wrapped(|ui| {
            theme::tabs(ui, "import-modes", &[tr!("all", "все"), "osu!", "taiko", "catch", "mania", tr!("menu", "меню")], &mut self.import_mode);
            ui.add(theme::field(&mut self.import_filter, tr!("search", "поиск")).desired_width(220.0));
        });
        let filter = self.import_filter.to_lowercase();
        let units = std::mem::take(&mut self.source_units);
        let shown: Vec<&String> = units.iter().filter(|(s, mode)| s.to_lowercase().contains(&filter) && (self.import_mode == 0 || MODES[self.import_mode - 1] == *mode)).map(|u| &u.0).collect();
        ui.horizontal(|ui| {
            if theme::ghost(ui, tr!("Select all shown", "Выбрать все показанные")).clicked() {
                self.picked.extend(shown.iter().map(|s| s.to_string()));
            }
            if !self.picked.is_empty() && theme::ghost(ui, tr!("Clear selection", "Снять выбор")).clicked() {
                self.picked.clear();
            }
            ui.colored_label(theme::FOG, tr!("A dot means you already have this element and it will be replaced.", "Точка — такой элемент у вас уже есть и будет заменён."));
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let columns = ((ui.available_width() / 132.0) as usize).max(1);
            for line in shown.chunks(columns) {
                ui.horizontal(|ui| {
                    for &name in line {
                        let (rect, resp) = ui.allocate_exact_size(vec2(120.0, 116.0), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let selected = self.picked.contains(name);
                        let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), theme::FAST);
                        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), selected, theme::FAST);
                        let tex = self.source_thumbs.entry(name.clone()).or_insert_with(|| {
                            let img = source.image(name).or_else(|| source.image(source.frames(name).first()?)).map(|i| i.0)?;
                            Some(texture(ui.ctx(), name, &image::DynamicImage::ImageRgba8(img).thumbnail(160, 160).to_rgba8()))
                        });
                        let p = ui.painter();
                        p.rect(rect, 8.0, theme::mix(theme::VOID, theme::GRAPHITE, t.max(on)), Stroke::new(1.0 + on, theme::mix(theme::IRON, theme::PINK, on.max(t * 0.5))), StrokeKind::Inside);
                        if let Some(tex) = tex {
                            theme::picture(p, Rect::from_center_size(rect.center() - vec2(0.0, 12.0), vec2(72.0, 72.0)), tex, 1.0, Color32::WHITE);
                        }
                        p.with_clip_rect(rect.shrink(4.0)).text(rect.center_bottom() - vec2(0.0, 14.0), Align2::CENTER_CENTER, name, FontId::monospace(11.0), theme::PEARL);
                        if self.present(name) {
                            p.circle_filled(rect.right_top() + vec2(-10.0, 10.0), 3.0, theme::MINT);
                        }
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, selected, name));
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name).clicked() && !self.picked.remove(name) {
                            self.picked.insert(name.clone());
                        }
                    }
                });
            }
        });
        self.source_units = units;
        if change {
            self.source = None;
        }
        if apply {
            let picked = std::mem::take(&mut self.picked);
            let stems = picked.iter().flat_map(|name| self.family(name).into_iter().chain(source.frames(name))).collect();
            let result = self.on_disk("", stems, |skin| picked.iter().try_for_each(|name| skin.import_element(&source, name)));
            self.say(result.map(|()| trf!("Elements copied: {}. Undo with Ctrl+Z", "Перенесено элементов: {}. Отмена: Ctrl+Z", picked.len())));
        }
        if sounds {
            let names = source.sounds();
            let result = self.on_sounds(&names, |skin| names.iter().try_for_each(|name| source.sound(name).map_or(Ok(()), |p| skin.replace_sound(name, &p))));
            self.say(result.map(|()| tr!("Sounds copied. Undo with Ctrl+Z", "Звуки перенесены. Отмена: Ctrl+Z").to_string()));
        }
    }

    /// What another skin offers, with the mode of each. Frames travel with their element, so only the
    /// element itself is listed. Too slow to repeat every frame.
    fn units(&self, source: &Skin) -> Vec<(String, &'static str)> {
        let stems = source.stems();
        let names: BTreeSet<String> = stems
            .iter()
            .map(|s| match catalog::frame_parent(s) {
                Some(parent) if stems.contains(parent) || catalog::animation_of(s).is_some() => parent.to_string(),
                _ => s.clone(),
            })
            .collect();
        let mode = |s: &str| self.listed(s).map_or("Interface", |e| e.mode);
        names.into_iter().map(|s| { let m = mode(&s); (s, m) }).collect()
    }

    fn choose_source(&mut self, ui: &mut egui::Ui, current: &Path) {
        ui.label(RichText::new(tr!("Where to take elements from", "Откуда взять элементы")).heading());
        let mut source = None;
        ui.horizontal(|ui| {
            if theme::ghost(ui, tr!("Open folder…", "Открыть папку…")).clicked() {
                source = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder();
            }
            if theme::ghost(ui, tr!("From an .osk file…", "Из файла .osk…")).on_hover_text(tr!("The file is unpacked into the Skins folder", "Файл распакуется в папку Skins")).clicked()
                && let Some(osk) = self.pick_osk()
            {
                match archive::import(&osk, &self.skins_dir) {
                    Ok(dir) => source = Some(dir),
                    Err(e) => self.say(Err(e)),
                }
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let dirs = std::fs::read_dir(&self.skins_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p != current);
            for dir in dirs {
                let (rect, resp) = row(ui, 48.0);
                ui.painter().text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, skin::name_of(&dir), FontId::new(15.0, theme::bold()), Color32::WHITE);
                if resp.clicked() {
                    source = Some(dir);
                }
            }
        });
        if let Some(dir) = source {
            if dir == current {
                return self.say(Err(tr!("That is the skin already open", "Это уже открытый скин").into()));
            }
            self.source = Skin::open(dir).ok();
            self.source_units = self.source.as_ref().map(|s| self.units(s)).unwrap_or_default();
            self.picked.clear();
            self.source_thumbs.clear();
        }
    }
}
