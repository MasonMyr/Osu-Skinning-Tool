//! The list of elements. An animation is one line; its frames open under it.
use super::peek;
use crate::{app::{dialogs::digits, App, Tab}, lang, skin::{self, catalog::{self, Element, MODES}}, theme};
use egui::{vec2, Align2, Color32, FontId, Rect, RichText, Sense, StrokeKind, TextureHandle, Vec2};
use std::collections::{BTreeSet, HashMap};

const ROW: f32 = 40.0;
/// How far frames stand to the right of their animation.
const INDENT: f32 = 20.0;
/// Width of the arrow at the end of an animation's line.
const ARROW: f32 = 32.0;

/// An element with the frames the skin has for it.
struct Entry {
    mode: &'static str,
    group: String,
    name: String,
    frames: Vec<String>,
}

/// Frame 2 goes before frame 10.
fn by_number(name: &str) -> (&str, u64) {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    (base, name[base.len()..].parse().unwrap_or(0))
}

/// Everything the catalogue and the skin name, each animation once.
fn entries(elements: &[Element], stems: &BTreeSet<String>) -> Vec<Entry> {
    let mut files: Vec<&String> = stems.iter().collect();
    files.sort_by_key(|s| by_number(s));
    let listed = elements.iter().map(|e| (e.mode, e.group.as_str(), e.name.as_str()));
    let own = files.into_iter().map(|s| ("Interface", tr!("Other skin files", "Другие файлы скина"), s.as_str()));
    let mut all: Vec<Entry> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for (mode, group, file) in listed.chain(own) {
        let name = catalog::animation_of(file).map_or(file, |a| a.0);
        let at = *places.entry(name.to_lowercase()).or_insert_with(|| {
            all.push(Entry { mode, group: group.into(), name: name.into(), frames: Vec::new() });
            all.len() - 1
        });
        if file != name && stems.contains(file) && !all[at].frames.iter().any(|f| f == file) {
            all[at].frames.push(file.into());
        }
    }
    for e in &mut all {
        e.frames.sort_by(|a, b| by_number(a).cmp(&by_number(b)));
    }
    all
}

impl App {
    /// Small picture of an element for the list, loaded when first visible.
    pub(in crate::app) fn thumb(&mut self, ctx: &egui::Context, name: &str) -> Option<TextureHandle> {
        if let Some(t) = self.thumbs.get(name) {
            return t.0.clone();
        }
        let img = self.skin.as_ref()?.image(name).map(|i| i.0).or_else(|| skin::load_image(catalog::face_of(name)?.0).ok());
        let clear = img.as_ref().is_some_and(|i| i.pixels().all(|p| p[3] == 0));
        let t = img.map(|img| {
            let small = image::DynamicImage::ImageRgba8(img).thumbnail(64, 64).to_rgba8();
            crate::app::texture(ctx, name, &small)
        });
        self.thumbs.insert(name.to_string(), (t.clone(), clear));
        t
    }

    pub(in crate::app) fn element_list(&mut self, ui: &mut egui::Ui) {
        let before = self.mode;
        theme::tabs(ui, "modes", &["osu!", "taiko", "catch", "mania", tr!("menu", "меню")], &mut self.mode);
        if before != self.mode {
            self.view = self.now;
        }
        ui.add(theme::field(&mut self.filter, tr!("Search: hit100, cursor…", "Поиск: hit100, cursor…")).desired_width(f32::INFINITY));
        let filter = self.filter.to_lowercase();
        let mode = MODES[self.mode];
        // Search looks through every mode.
        let mut rows = entries(&self.elements, &self.stems);
        rows.retain(|r| !filter.is_empty() || r.mode == mode);
        // A skin made for other modes has nothing here: say so instead of listing defaults.
        let nothing = mode != "Interface" && filter.is_empty() && !rows.iter().any(|r| self.in_skin(r) && !catalog::is_shared(&r.name));
        if nothing {
            rows.retain(|r| self.in_skin(r));
        }
        let found = |name: &str| name.to_lowercase().contains(&filter);
        rows.retain_mut(|r| {
            let whole = found(&r.name);
            r.frames.retain(|f| whole || found(f));
            whole || !r.frames.is_empty()
        });
        rows.sort_by(|a, b| a.group.cmp(&b.group));
        egui::ScrollArea::vertical().id_salt(mode).auto_shrink(false).show(ui, |ui| {
            if nothing {
                ui.add_space(12.0);
                ui.colored_label(theme::ASH, trf!("This skin has no {mode} elements. The game shows its own", "В скине нет элементов {mode}. Игра покажет свои"));
                if theme::ghost(ui, tr!("Add the default ones", "Добавить стандартные")).clicked() {
                    self.add_mode(mode);
                }
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            if rows.is_empty() && !nothing {
                ui.colored_label(theme::FOG, tr!("Nothing found", "Ничего не найдено"));
            }
            let mut group = "";
            for entry in &rows {
                if entry.group != group {
                    group = &entry.group;
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang::group(group)).small().color(theme::FOG));
                        if digits::is_digit(&entry.name) && ui.link(RichText::new(tr!("draw from a font", "нарисовать из шрифта")).small()).clicked() {
                            self.selected = Some(entry.name.clone());
                            self.open_digits();
                        }
                    });
                }
                // A search for one frame shows it at once.
                let open = !entry.frames.is_empty() && (self.unfolded.contains(&entry.name) || !found(&entry.name));
                self.element_row(ui, entry, open);
                if open {
                    for frame in &entry.frames {
                        self.frame_row(ui, frame);
                    }
                }
            }
        });
    }

    fn in_skin(&self, entry: &Entry) -> bool {
        !entry.frames.is_empty() || self.present(&entry.name)
    }

    fn select(&mut self, name: &str) {
        self.selected = Some(name.to_string());
        self.tab = Tab::Editor;
        self.view = self.now;
    }

    /// The line of an element. An animation has an arrow; a click on its name opens it too, and
    /// one more click closes it.
    fn element_row(&mut self, ui: &mut egui::Ui, entry: &Entry, open: bool) {
        let Entry { name, frames, .. } = entry;
        let within = |s: &String| s == name || !open && frames.contains(s);
        let selected = self.selected.as_ref().is_some_and(within);
        let dirty = std::iter::once(name).chain(frames).any(|n| self.edits.get(n).is_some_and(|e| e.dirty));
        let present = self.in_skin(entry);
        let room = if frames.is_empty() { 0.0 } else { ARROW };
        let Some((rect, resp)) = self.line(ui, name, if frames.is_empty() { std::slice::from_ref(name) } else { frames }, Look { indent: 0.0, room, selected, dirty, present }) else { return };
        if resp.clicked() {
            // A click on the name of the open and selected animation closes it.
            if !frames.is_empty() && !(self.unfolded.remove(name) && selected) {
                self.unfolded.insert(name.clone());
            }
            self.peek.clicked = Some(name.clone());
            self.select(name);
        }
        if frames.is_empty() {
            return;
        }
        let area = Rect::from_min_max(rect.right_top() - vec2(ARROW, 0.0), rect.max);
        let arrow = ui.interact(area, resp.id.with("arrow"), Sense::click());
        let turn = ui.ctx().animate_bool_with_time(arrow.id.with("open"), open, theme::FAST);
        theme::arrow(ui.painter(), area.center(), turn, if arrow.hovered() || arrow.has_focus() { theme::PINK } else { theme::ASH });
        arrow.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, trf!("Frames of {name}", "Кадры {name}")));
        let hint = trf!("Frames: {}", "Кадров: {}", frames.len());
        if arrow.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint).clicked() && !self.unfolded.remove(name) {
            self.unfolded.insert(name.clone());
        }
    }

    fn frame_row(&mut self, ui: &mut egui::Ui, frame: &String) {
        let selected = self.selected.as_ref() == Some(frame);
        let dirty = self.edits.get(frame).is_some_and(|e| e.dirty);
        if self.line(ui, frame, std::slice::from_ref(frame), Look { indent: INDENT, room: 0.0, selected, dirty, present: true }).is_some_and(|(_, resp)| resp.clicked()) {
            self.peek.clicked = Some(frame.clone());
            self.select(frame);
        }
    }

    /// Draws one line with the first of `files` that has anything to see; nothing when it is scrolled out of view.
    fn line(&mut self, ui: &mut egui::Ui, name: &str, files: &[String], look: Look) -> Option<(Rect, egui::Response)> {
        let Look { indent, room, selected, dirty, present } = look;
        let (mut rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        rect.min.x += indent;
        let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), theme::FAST);
        let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), selected, theme::SLOW);
        // A first frame is often empty, because the animation fades in.
        let (mut thumb, mut blank) = (None, present);
        for file in files {
            thumb = self.thumb(ui.ctx(), file);
            blank = present && self.thumbs.get(file).is_some_and(|t| t.1);
            if !blank {
                break;
            }
        }
        let p = ui.painter();
        p.rect_filled(rect, 8.0, theme::mix(theme::VOID, theme::GRAPHITE, hover.max(on)));
        // A bar of no height would still leave a dot when the interface is shrunk.
        if on > 0.0 {
            p.rect_filled(Rect::from_center_size(rect.left_center() + vec2(2.0, 0.0), vec2(3.0, 24.0 * on)), 2.0, theme::PINK);
        }
        let slot = Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), Vec2::splat(32.0));
        match thumb {
            Some(tex) => {
                let grown = Rect::from_center_size(slot.center(), slot.size() * (1.0 + 0.12 * hover));
                theme::picture(p, grown, &tex, f32::MAX, Color32::WHITE.gamma_multiply(if present { 1.0 } else { 0.25 }));
            }
            None => {
                p.rect_stroke(slot.shrink(4.0), 4.0, (1.0, theme::SLATE), StrokeKind::Inside);
            }
        }
        let text = theme::mix(if present { theme::ASH } else { theme::FOG }, Color32::WHITE, hover.max(on));
        let clip = Rect::from_min_max(rect.min + vec2(24.0, 0.0), rect.max - vec2(24.0 + room, 0.0));
        p.with_clip_rect(clip.intersect(p.clip_rect())).text(rect.left_center() + vec2(52.0, 0.0), Align2::LEFT_CENTER, name, FontId::monospace(13.0), text);
        let mark = rect.right_center() - vec2(12.0 + room, 0.0);
        let note = if dirty {
            p.circle_filled(mark, 4.0, theme::PINK);
            (tr!("Not saved", "Не сохранено"), theme::PINK)
        } else if blank {
            p.circle_filled(mark, 3.0, theme::RED);
            (tr!("Turned off: fully transparent, invisible in game", "Выключен: полностью прозрачный, в игре его не видно"), theme::RED)
        } else if present {
            p.circle_filled(mark, 3.0, theme::MINT);
            (tr!("In the skin", "Есть в скине"), theme::MINT)
        } else {
            theme::trash(p, mark, theme::FOG);
            (tr!("Not in the skin: the game shows its default", "Нет в скине: игра покажет стандартный"), theme::FOG)
        };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
        if resp.hovered() {
            self.peek.line = Some(peek::Line { name: name.to_string(), rect, present, note, dirty });
        }
        Some((rect, resp.on_hover_cursor(egui::CursorIcon::PointingHand)))
    }
}

/// How a line of the list looks.
struct Look {
    indent: f32,
    /// Kept free at the right end for the arrow.
    room: f32,
    selected: bool,
    /// Has changes that are not saved.
    dirty: bool,
    present: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_animation_is_one_entry_in_its_own_mode() {
        let stems: BTreeSet<String> = ["hit100", "hit100-0", "hit100-2", "hit100-10", "sliderb0", "mania-note1L-1", "default-1", "my-logo"].map(String::from).into();
        let all = entries(&catalog::elements(), &stems);
        let of = |name: &str| all.iter().filter(|e| e.name == name).map(|e| (e.mode, e.frames.join(" "))).collect::<Vec<_>>();
        assert_eq!(of("hit100"), [("osu!", "hit100-0 hit100-2 hit100-10".into())]);
        assert_eq!(of("sliderb"), [("osu!", "sliderb0".into())]);
        // Standard frames the skin lacks are not listed one by one.
        assert_eq!(of("mania-note1L"), [("osu!mania", "mania-note1L-1".into())]);
        assert!(all.iter().all(|e| e.name != "mania-note1L-0" && e.name != "hit100-2"));
        // Digits are separate elements, not frames.
        assert_eq!((of("default-1").len(), of("my-logo")), (1, vec![("Interface", String::new())]));
    }
}
