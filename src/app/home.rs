//! The start screen: the list of skins and ways to get one.
use super::{online::Online, App};
use crate::{lang, settings, skin::{self, Skin}, theme};
use egui::{vec2, Align2, Color32, FontId, RichText, Sense, Stroke, StrokeKind};
use std::path::PathBuf;

impl App {
    pub(super) fn home(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(concat!("OST ", env!("CARGO_PKG_VERSION"))).monospace().color(theme::FOG));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let chosen = lang::current();
                egui::ComboBox::from_id_salt("language").selected_text(lang::all()[chosen].name.as_str()).show_ui(ui, |ui| {
                    for (i, language) in lang::all().iter().enumerate() {
                        if ui.selectable_label(i == chosen, &language.name).clicked() {
                            lang::set(i);
                            theme::fonts(ui.ctx());
                        }
                    }
                });
                self.updates.show(ui);
            });
        });
        self.new_skin_dialog(&ui.ctx().clone());
        ui.vertical_centered(|ui| {
            ui.set_max_width(720.0);
            ui.add_space((ui.available_height() * 0.1).min(72.0));
            ui.label(RichText::new(tr!("Your own skin for osu!")).family(theme::bold()).size(40.0).color(Color32::WHITE));
            ui.label(RichText::new(tr!("Open a skin or create a new one with the default elements")).size(16.0).color(theme::ASH));
            ui.add_space(24.0);
            if theme::primary(ui, tr!("Create skin")).clicked() {
                self.open_new_skin();
            }
            ui.add_space(4.0);
            if theme::ghost(ui, tr!("Find skins online")).clicked() {
                self.online = Some(Online::new(ui.ctx()));
                self.view = self.now;
            }
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr!("Your skins")).heading());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::ghost(ui, tr!("Install .osk file…")).clicked()
                        && let Some(osk) = self.pick_osk()
                    {
                        self.install(&osk);
                    }
                    if theme::ghost(ui, tr!("Open a skin elsewhere…")).on_hover_text(tr!("Edit one skin folder that is not in the list")).clicked()
                        && let Some(dir) = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder()
                    {
                        self.open(Skin::open(dir));
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.colored_label(theme::FOG, trf!("List is read from {folder}", folder = self.skins_dir.display()));
                if ui.link(tr!("Change folder")).on_hover_text(tr!("Choose where your osu! Skins folder is")).clicked()
                    && let Some(dir) = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder()
                {
                    settings::save("skins", &dir.to_string_lossy());
                    self.skins_dir = dir;
                }
            });
            let dirs: Vec<PathBuf> = std::fs::read_dir(&self.skins_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            if dirs.is_empty() {
                ui.colored_label(theme::FOG, trf!("No skins in {folder} yet", folder = self.skins_dir.display()));
            }
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                for dir in dirs {
                    let name = skin::name_of(&dir);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), theme::FAST);
                    let p = ui.painter();
                    p.rect(rect, 8.0, theme::mix(theme::OBSIDIAN, theme::GRAPHITE, t), Stroke::new(1.0, theme::mix(theme::IRON, theme::PINK, t)), StrokeKind::Inside);
                    p.text(rect.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, &name, FontId::new(15.0, theme::bold()), Color32::WHITE);
                    p.text(rect.right_center() - vec2(20.0, 0.0), Align2::RIGHT_CENTER, tr!("open →"), FontId::monospace(12.0), theme::mix(theme::FOG, theme::PINK, t));
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.open(Skin::open(dir));
                    }
                }
            });
        });
    }
}
