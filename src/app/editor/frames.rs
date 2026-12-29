//! Frames of an animated element: play, pick, add, remove.
use crate::{app::{pick_images, App, Tab}, preview, skin::{self, catalog}, theme};
use egui::{vec2, Color32, Rect, RichText, Sense, Stroke, StrokeKind};
use std::path::{Path, PathBuf};

enum Do {
    Add,
    Duplicate,
    Remove,
    RemoveLast,
    RemoveAll,
    Restore(String),
    /// Trade places with this frame.
    Move(String),
}

/// `run2.png` goes before `run10.png`, as an animation exported from any tool expects.
fn frame_order(path: &Path) -> (String, u64) {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches("@2x").to_lowercase();
    let name = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    (name.trim_end_matches(['-', '_', ' ']).to_string(), stem[name.len()..].parse().unwrap_or(0))
}

/// Sorts the picked files; when both sizes of a frame are there, only the @2x one is needed.
fn one_size(files: &mut Vec<PathBuf>) {
    let hd = |f: &PathBuf| f.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("@2x"));
    files.sort_by_key(|f| (frame_order(f), !hd(f)));
    let plain = |f: &PathBuf| f.with_file_name(f.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches("@2x"));
    files.dedup_by_key(|f| plain(f));
}

impl App {
    /// Shown above the canvas for elements the game can animate.
    pub(in crate::app) fn frame_strip(&mut self, ui: &mut egui::Ui, name: &str, size: (u32, u32)) {
        let Some((base, sep)) = catalog::animation_of(name) else { return };
        let Some(skin) = &self.skin else { return };
        let frames = skin.animation(base, sep);
        // The first missing number: a frame removed here can still be brought back.
        let next = format!("{base}{sep}{}", frames.len());
        let removed = skin.is_edited(&next) && skin.original(&next).is_some();
        let fps = preview::frame_rate(self.settings(), frames.len());
        let has_static = skin.has(base);
        let (mut action, mut pick) = (None, None);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("Animation", "Анимация")).family(theme::bold()));
            let summary = if frames.is_empty() { tr!("no frames yet", "кадров пока нет").to_string() } else { trf!("{} frames · {:.0} per second", "кадров: {} · {:.0} в секунду", frames.len(), fps) };
            ui.colored_label(theme::FOG, summary);
        });
        ui.horizontal(|ui| {
            // The animation itself, playing.
            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().rect_filled(rect, 8.0, theme::VOID);
            if !frames.is_empty() {
                let now = (self.now * fps) as usize % frames.len();
                if let Some(tex) = self.thumb(ui.ctx(), &frames[now]) {
                    theme::picture(ui.painter(), rect.shrink(4.0), &tex, f32::MAX, Color32::WHITE);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(1.0 / fps.min(60.0)));
            }
            egui::ScrollArea::horizontal().id_salt("frames").show(ui, |ui| {
                let still = has_static.then(|| (base.to_string(), tr!("still", "статика").to_string()));
                let numbered = frames.iter().enumerate().map(|(i, f)| (f.clone(), i.to_string()));
                for (frame, label) in still.into_iter().chain(numbered) {
                    let (rect, resp) = ui.allocate_exact_size(vec2(56.0, 64.0), Sense::click());
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let selected = frame == name;
                    let line = if selected { theme::PINK } else if resp.hovered() { theme::SLATE } else { theme::IRON };
                    ui.painter().rect(rect, 8.0, theme::VOID, Stroke::new(1.0, line), StrokeKind::Inside);
                    if let Some(tex) = self.thumb(ui.ctx(), &frame) {
                        theme::picture(ui.painter(), Rect::from_min_size(rect.min + vec2(12.0, 8.0), vec2(32.0, 32.0)), &tex, f32::MAX, Color32::WHITE);
                    }
                    ui.painter().text(rect.center_bottom() - vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, &label, egui::FontId::monospace(11.0), theme::ASH);
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &frame));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&frame).clicked() {
                        pick = Some(frame);
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(i) = frames.iter().position(|f| f == name) {
                if i > 0 && theme::ghost(ui, tr!("← Earlier", "← Раньше")).clicked() {
                    action = Some(Do::Move(frames[i - 1].clone()));
                }
                if i + 1 < frames.len() && theme::ghost(ui, tr!("Later →", "Позже →")).clicked() {
                    action = Some(Do::Move(frames[i + 1].clone()));
                }
                if frames.len() > 1 {
                    ui.separator();
                }
            }
            if theme::ghost(ui, tr!("Add frames…", "Добавить кадры…")).on_hover_text(tr!("Pick several files at once, they are added in number order", "Можно выбрать сразу несколько файлов, они добавятся по порядку номеров")).clicked() {
                action = Some(Do::Add);
            }
            if theme::ghost(ui, tr!("Duplicate as frame", "Копия в новый кадр")).on_hover_text(tr!("The saved picture shown now becomes one more frame", "Сохранённая картинка, открытая сейчас, станет ещё одним кадром")).clicked() {
                action = Some(Do::Duplicate);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if frames.iter().any(|f| f == name) && theme::ghost(ui, tr!("Remove this", "Убрать этот")).on_hover_text(tr!("Remove the selected frame, the later ones move up. Undo with Ctrl+Z", "Убрать выбранный кадр, следующие сдвинутся на его место. Отмена: Ctrl+Z")).clicked() {
                action = Some(Do::Remove);
            }
            if !frames.is_empty() && theme::ghost(ui, tr!("Remove last", "Убрать последний")).clicked() {
                action = Some(Do::RemoveLast);
            }
            if frames.len() > 1 && theme::ghost(ui, tr!("Remove all", "Убрать все")).clicked() {
                action = Some(Do::RemoveAll);
            }
            if removed && theme::ghost(ui, tr!("Bring back removed", "Вернуть убранный")).clicked() {
                action = Some(Do::Restore(next.clone()));
            }
        });
        if let Some(frame) = pick {
            self.selected = Some(frame);
            self.tab = Tab::Editor;
        }
        let base = base.to_string();
        match action {
            Some(Do::Add) => {
                if let Some(mut files) = pick_images().pick_files() {
                    one_size(&mut files);
                    self.add_frames(&base, sep, size, &files);
                }
            }
            Some(Do::Duplicate) => {
                let current = self.skin.as_ref().and_then(|s| s.image(name).map(|i| i.0).or_else(|| s.original(name).map(|i| i.0)));
                match current {
                    Some(img) => self.append(&base, sep, size, &[img]),
                    None => self.say(Err(tr!("This element has no image yet", "У этого элемента ещё нет картинки").into())),
                }
            }
            Some(Do::Remove) => {
                let result = self.take_out(name, |skin| skin.delete(name));
                // The next frame has this number now; after the last one, step back.
                if result.is_ok() && !self.present(name) {
                    self.selected = Some(if frames.len() > 1 { frames[frames.len() - 2].clone() } else { base });
                }
                self.say(result.map(|()| trf!("Frame removed: {name}. Undo with Ctrl+Z", "Кадр убран: {name}. Отмена: Ctrl+Z")));
            }
            Some(Do::RemoveLast) => self.remove_frames(&base, &frames[frames.len() - 1..]),
            Some(Do::RemoveAll) => self.remove_frames(&base, &frames),
            Some(Do::Restore(frame)) => {
                let result = self.on_disk(&frame, self.family(&frame), |skin| skin.revert(&frame));
                self.say(result.map(|()| trf!("{frame}: restored", "{frame}: восстановлен")));
            }
            Some(Do::Move(other)) => {
                // Unsaved placement follows its picture.
                let (mine, theirs) = (self.edits.get(name).cloned(), self.edits.get(&other).cloned());
                match self.on_disk(name, self.family(name), |skin| skin.swap(name, &other)) {
                    Ok(()) => {
                        self.edits.retain(|s, _| s != name && *s != other);
                        self.edits.extend(mine.map(|e| (other.clone(), e)));
                        self.edits.extend(theirs.map(|e| (name.to_string(), e)));
                        self.selected = Some(other);
                    }
                    Err(e) => self.say(Err(e)),
                }
            }
            None => {}
        }
    }

    fn add_frames(&mut self, base: &str, sep: &str, size: (u32, u32), files: &[PathBuf]) {
        let images: Result<Vec<_>, String> = files.iter().map(|f| std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| skin::load_image(&b)).map_err(|e| format!("{}: {e}", f.display()))).collect();
        match images {
            Ok(images) => self.append(base, sep, size, &images),
            Err(e) => self.say(Err(e)),
        }
    }

    fn append(&mut self, base: &str, sep: &str, size: (u32, u32), images: &[image::RgbaImage]) {
        let mut stems = self.family(base);
        let count = stems.len();
        stems.extend((0..count + images.len()).map(|i| format!("{base}{sep}{i}")));
        match self.on_disk(base, stems, |skin| skin.add_frames(base, sep, images, size)) {
            Ok(first) => {
                self.say(Ok(trf!("Frames added: {}", "Добавлено кадров: {}", images.len())));
                self.selected = Some(first);
            }
            Err(e) => self.say(Err(e)),
        }
    }

    fn remove_frames(&mut self, base: &str, frames: &[String]) {
        // From the end, so nothing has to move.
        let result = self.on_disk(base, self.family(base), |skin| frames.iter().rev().try_for_each(|f| skin.delete(f)));
        if result.is_ok() && self.selected.as_ref().is_some_and(|s| frames.contains(s)) {
            self.selected = Some(base.to_string());
        }
        self.say(result.map(|()| trf!("Frames removed: {}", "Убрано кадров: {}", frames.len())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_sort_by_number() {
        let mut files: Vec<PathBuf> = ["run10.png", "run2.png", "run2@2x.png", "run-1.png", "run1.png"].map(PathBuf::from).into();
        one_size(&mut files);
        assert_eq!(files, ["run-1.png", "run1.png", "run2@2x.png", "run10.png"].map(PathBuf::from));
    }
}
