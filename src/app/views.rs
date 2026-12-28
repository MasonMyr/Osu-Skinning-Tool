//! Online search, import from another skin, sounds and the skin check.
use super::{texture, App, Tab};
use crate::{archive, catalog::{self, MODES}, lang, online, report, skin::Skin, sound, theme};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};
use std::{collections::{BTreeSet, HashMap}, path::{Path, PathBuf}, sync::mpsc, time::SystemTime};

const SITE_MODES: [&str; 5] = ["", "standard", "taiko", "catch", "mania"];

pub struct Online {
    query: String,
    mode: usize,
    page: usize,
    rx: Option<mpsc::Receiver<online::Event>>,
    loading: bool,
    results: Vec<online::Found>,
    thumbs: HashMap<String, TextureHandle>,
    error: Option<String>,
    /// `.osk` files newer than this were downloaded during this search session.
    since: SystemTime,
    scanned: f64,
    downloads: Vec<PathBuf>,
}

impl Online {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut o = Online { query: String::new(), mode: 0, page: 1, rx: None, loading: false, results: Vec::new(), thumbs: HashMap::new(), error: None, since: SystemTime::now(), scanned: 0.0, downloads: Vec::new() };
        o.run(ctx);
        o
    }

    fn run(&mut self, ctx: &egui::Context) {
        self.rx = Some(online::search(ctx.clone(), self.query.trim().to_string(), SITE_MODES[self.mode], self.page));
        self.loading = true;
        self.results.clear();
        self.thumbs.clear();
        self.error = None;
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Some(event) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match event {
                online::Event::Results(found) => {
                    self.loading = false;
                    match found {
                        Ok(list) => self.results = list,
                        Err(e) => self.error = Some(e),
                    }
                }
                online::Event::Thumb(id, img) => {
                    let t = texture(ctx, &id, &img);
                    self.thumbs.insert(id, t);
                }
            }
        }
    }

    fn scan_downloads(&mut self, now: f64) {
        if now - self.scanned < 2.0 {
            return;
        }
        self.scanned = now;
        // Asks Windows, since people move this folder to other drives.
        let Some(dir) = dirs::download_dir() else { return };
        self.downloads = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= self.since))
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("osk")))
            .collect();
    }
}

fn skin_name(dir: &Path) -> String {
    dir.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Full-width row that reacts to the pointer.
fn row(ui: &mut egui::Ui, height: f32) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), theme::FAST);
    ui.painter().rect(rect, 8.0, theme::mix(theme::OBSIDIAN, theme::GRAPHITE, t), Stroke::new(1.0, theme::mix(theme::IRON, theme::PINK, t)), StrokeKind::Inside);
    (rect, resp.on_hover_cursor(egui::CursorIcon::PointingHand))
}

impl App {
    /// Unpacks an `.osk` into the Skins folder and opens it.
    pub(super) fn install(&mut self, osk: &Path) {
        if self.unsaved() > 0 {
            return self.say(Err(tr!("Save the changes in the open skin first", "Сначала сохраните изменения в открытом скине").into()));
        }
        match archive::import(osk, &self.skins_dir).and_then(Skin::open) {
            Ok(skin) => {
                let name = skin_name(&skin.dir);
                self.open(Ok(skin));
                self.say(Ok(trf!("Skin “{name}” installed to Skins", "Скин «{name}» установлен в Skins")));
            }
            Err(e) => self.say(Err(e)),
        }
    }

    pub(super) fn pick_osk(&self) -> Option<PathBuf> {
        rfd::FileDialog::new().add_filter(tr!("osu! skin", "Скин osu!"), &["osk", "zip"]).pick_file()
    }

    pub(super) fn export(&mut self) {
        let Some(skin) = &self.skin else { return };
        if self.unsaved() > 0 {
            return self.say(Err(tr!("Save your changes first", "Сначала сохраните изменения").into()));
        }
        let name = format!("{}.osk", skin_name(&skin.dir));
        if let Some(path) = rfd::FileDialog::new().set_file_name(&name).add_filter(tr!("osu! skin", "Скин osu!"), &["osk"]).save_file() {
            let result = archive::export(&skin.dir, &path);
            self.say(result.map(|()| trf!("Skin packed: {}", "Скин упакован: {}", path.display())));
        }
    }

    pub(super) fn online_view(&mut self, ui: &mut egui::Ui) {
        let Some(mut o) = self.online.take() else { return };
        let ctx = ui.ctx().clone();
        o.receive(&ctx);
        o.scan_downloads(self.now);
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
        let (mut back, mut install, mut search) = (false, None, false);
        ui.horizontal(|ui| {
            back = theme::ghost(ui, tr!("← Back", "← Назад")).clicked();
            let field = egui::TextEdit::singleline(&mut o.query).hint_text(tr!("name, player…", "название, игрок…")).margin(egui::Margin::symmetric(12, 8)).desired_width(320.0);
            let enter = ui.add(field).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if theme::primary(ui, tr!("Search", "Найти")).clicked() || enter {
                (o.page, search) = (1, true);
            }
            let before = o.mode;
            theme::tabs(ui, "site-modes", &[tr!("all", "все"), "osu!", "taiko", "catch", "mania"], &mut o.mode);
            if before != o.mode {
                (o.page, search) = (1, true);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(theme::FOG, tr!("Catalogue:", "Каталог:"));
            ui.hyperlink_to("osuskins.net", online::SITE);
            ui.colored_label(theme::FOG, tr!("· downloads happen in your browser (the site forbids automatic ones); the skin then appears here to install.", "· скачивание идёт в браузере (сайт запрещает автоматическое), затем скин появится здесь для установки."));
        });
        if o.mode >= 2 {
            ui.colored_label(theme::GOLD, trf!("The site only has osu!standard screenshots, so these pictures do not show the {} look. After installing, check it on the Preview tab.", "На сайте есть только скриншоты обычного osu!, поэтому картинки не показывают вид в {}. После установки проверьте его на вкладке «Просмотр».", SITE_MODES[o.mode]));
        }
        for file in &o.downloads {
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(skin_name(file)).monospace());
                    if theme::primary(ui, tr!("Install", "Установить")).clicked() {
                        install = Some(file.clone());
                    }
                });
            });
        }
        if let Some(e) = &o.error {
            ui.colored_label(theme::GOLD, trf!("Could not load the list: {e}", "Не удалось получить список: {e}"));
        }
        if o.loading {
            ui.spinner();
        } else if o.results.is_empty() && o.error.is_none() {
            ui.colored_label(theme::ASH, tr!("Nothing found.", "Ничего не найдено."));
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let columns = ((ui.available_width() / 290.0) as usize).max(1);
            let width = (ui.available_width() - 12.0 * (columns - 1) as f32) / columns as f32 - 4.0;
            // Whole pixels, so every frame is equally sharp.
            let shot = vec2(width, width * 9.0 / 16.0).floor();
            for line in o.results.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for found in line {
                        let (rect, resp) = ui.allocate_exact_size(shot + vec2(0.0, 56.0), Sense::click());
                        let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), theme::FAST);
                        let p = ui.painter().with_clip_rect(rect.expand(1.0));
                        p.rect_filled(rect, 8.0, theme::mix(theme::OBSIDIAN, theme::GRAPHITE, t));
                        let picture = Rect::from_min_size(rect.min, shot).shrink(1.0);
                        match o.thumbs.get(&found.id) {
                            Some(tex) => {
                                let age = ui.ctx().animate_bool_with_time(resp.id.with("shown"), true, theme::SLOW);
                                let corners = egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 };
                                p.add(egui::epaint::RectShape::filled(picture, corners, Color32::WHITE.gamma_multiply(age)).with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
                            }
                            None => {
                                ui.ctx().animate_bool_with_time(resp.id.with("shown"), false, theme::SLOW);
                            }
                        }
                        // The frame goes over the picture.
                        p.rect_stroke(rect, 8.0, Stroke::new(1.0, theme::mix(theme::IRON, theme::PINK, t)), StrokeKind::Inside);
                        let text = p.with_clip_rect(rect.shrink(8.0));
                        text.text(pos2(rect.left() + 12.0, picture.bottom() + 16.0), Align2::LEFT_CENTER, &found.name, FontId::new(14.0, theme::bold()), Color32::WHITE);
                        text.text(pos2(rect.left() + 12.0, picture.bottom() + 38.0), Align2::LEFT_CENTER, format!("↓ {}", found.downloads), FontId::monospace(12.0), theme::FOG);
                        text.text(pos2(rect.right() - 12.0, picture.bottom() + 38.0), Align2::RIGHT_CENTER, tr!("get in browser →", "скачать в браузере →"), FontId::monospace(12.0), theme::mix(theme::FOG, theme::PINK, t));
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &found.name));
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(found.page()));
                        }
                    }
                });
                ui.add_space(4.0);
            }
            if !o.loading {
                ui.horizontal(|ui| {
                    if o.page > 1 && theme::ghost(ui, tr!("← Previous", "← Предыдущая")).clicked() {
                        (o.page, search) = (o.page - 1, true);
                    }
                    ui.colored_label(theme::FOG, trf!("page {}", "стр. {}", o.page));
                    if !o.results.is_empty() && theme::ghost(ui, tr!("Next →", "Следующая →")).clicked() {
                        (o.page, search) = (o.page + 1, true);
                    }
                });
            }
        });
        if search {
            o.run(&ctx);
        }
        if !back {
            self.online = Some(o);
        }
        if let Some(file) = install {
            self.install(&file);
        }
    }

    pub(super) fn import_view(&mut self, ui: &mut egui::Ui) {
        let Some(current) = self.skin.as_ref().map(|s| s.dir.clone()) else { return };
        if self.source.is_none() {
            return self.choose_source(ui, &current);
        }
        let source = Skin { dir: self.source.as_ref().unwrap().dir.clone() };
        let (mut change, mut apply, mut sounds) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(trf!("From skin “{}”", "Из скина «{}»", skin_name(&source.dir))).heading());
            change = theme::ghost(ui, tr!("Another skin", "Другой скин")).clicked();
            sounds = theme::ghost(ui, tr!("Copy all sounds", "Перенести все звуки")).clicked();
            let picked = self.picked.len();
            apply = ui.add_enabled_ui(picked > 0, |ui| theme::primary(ui, &trf!("Copy selected · {picked}", "Перенести выбранные · {picked}"))).inner.clicked();
        });
        ui.horizontal_wrapped(|ui| {
            theme::tabs(ui, "import-modes", &[tr!("all", "все"), "osu!", "taiko", "catch", "mania", tr!("menu", "меню")], &mut self.import_mode);
            ui.add(egui::TextEdit::singleline(&mut self.import_filter).hint_text(tr!("search", "поиск")).margin(egui::Margin::symmetric(12, 8)).desired_width(220.0));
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
                            let [w, h] = tex.resolution();
                            let size = vec2(w as f32, h as f32) * (72.0 / w.max(h).max(1) as f32).min(1.0);
                            p.image(tex.id(), Rect::from_center_size(rect.center() - vec2(0.0, 12.0), size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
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
        let mode = |s: &str| self.elements.iter().find(|e| e.name.eq_ignore_ascii_case(s) || catalog::frame_parent(&e.name) == Some(s)).map_or("Interface", |e| e.mode);
        names.into_iter().map(|s| { let m = mode(&s); (s, m) }).collect()
    }

    fn choose_source(&mut self, ui: &mut egui::Ui, current: &Path) {
        ui.label(RichText::new(tr!("Where to take elements from", "Откуда взять элементы")).heading());
        let mut source = None;
        ui.horizontal(|ui| {
            if theme::ghost(ui, tr!("Open folder…", "Открыть папку…")).clicked() {
                source = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder();
            }
            if theme::ghost(ui, tr!("From an .osk file…", "Из файла .osk…")).on_hover_text(tr!("The file is unpacked into the Skins folder", "Файл распакуется в папку Skins")).clicked() {
                if let Some(osk) = self.pick_osk() {
                    match archive::import(&osk, &self.skins_dir) {
                        Ok(dir) => source = Some(dir),
                        Err(e) => self.say(Err(e)),
                    }
                }
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let dirs = std::fs::read_dir(&self.skins_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && p != current);
            for dir in dirs {
                let (rect, resp) = row(ui, 48.0);
                ui.painter().text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, skin_name(&dir), FontId::new(15.0, theme::bold()), Color32::WHITE);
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

    pub(super) fn sounds_view(&mut self, ui: &mut egui::Ui) {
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
            file.map(|f| self.on_sounds(&[name.clone()], |skin| skin.replace_sound(&name, &f)).map(|()| trf!("{name}: replaced", "{name}: заменён")))
        } else if let Some(name) = silence {
            Some(self.on_sounds(&[name.clone()], |skin| skin.silence_sound(&name)).map(|()| trf!("{name}: now muted", "{name}: теперь без звука")))
        } else {
            revert.map(|name: String| self.on_sounds(&[name.clone()], |skin| skin.revert_sound(&name)).map(|()| trf!("{name}: restored", "{name}: восстановлен")))
        };
        if let Some(result) = result {
            self.say(result);
        }
    }

    pub(super) fn check_view(&mut self, ui: &mut egui::Ui) {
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
            if let Some(e) = self.elements.iter().find(|e| e.name == name) {
                self.mode = MODES.iter().position(|m| *m == e.mode).unwrap_or(0);
            }
            self.filter.clear();
            self.selected = Some(name);
            self.tab = Tab::Editor;
            self.view = self.now;
        }
    }
}
