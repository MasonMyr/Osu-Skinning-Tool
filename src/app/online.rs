//! Search for skins on the web, and .osk files in and out.
use super::{texture, App};
use crate::{online, skin::{self, archive, Skin}, theme};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::mpsc, time::SystemTime};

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

impl App {
    /// Unpacks an `.osk` into the Skins folder and opens it.
    pub(super) fn install(&mut self, osk: &Path) {
        if self.unsaved() > 0 {
            return self.say(Err(tr!("Save the changes in the open skin first", "Сначала сохраните изменения в открытом скине").into()));
        }
        match archive::import(osk, &self.skins_dir).and_then(Skin::open) {
            Ok(skin) => {
                let name = skin::name_of(&skin.dir);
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
        let name = format!("{}.osk", skin::name_of(&skin.dir));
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
            let field = theme::field(&mut o.query, tr!("name, player…", "название, игрок…")).desired_width(320.0);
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
                    ui.label(RichText::new(skin::name_of(file)).monospace());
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
                                p.add(egui::epaint::RectShape::filled(picture, corners, Color32::WHITE.gamma_multiply(age)).with_texture(tex.id(), theme::WHOLE));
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

}
