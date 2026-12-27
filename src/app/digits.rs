//! A whole set of skin digits drawn from one font: circle numbers, score, combo, leaderboard.
use super::{text::{font_picker, read_font, render, FONTS}, texture, App};
use crate::{compose::Layer, skin::{self, Skin}, theme};
use ab_glyph::{Font, FontVec, PxScale};
use egui::{pos2, vec2, RichText, TextureHandle};
use image::{imageops, RgbaImage};
use std::{collections::BTreeSet, path::PathBuf};

const DIGITS: &str = "0123456789";
/// Characters of the score fonts and the file names the game gives them.
const SIGNS: [(char, &str); 4] = [('.', "dot"), (',', "comma"), ('%', "percent"), ('x', "x")];

/// One set of files that may be drawn.
struct Set {
    label: String,
    prefix: String,
    signs: bool,
    /// The skin.ini key that pulls the digits together, and its value.
    overlap: Option<(&'static str, f32)>,
    /// Height of the present digits, kept so the layout does not jump.
    height: f32,
    on: bool,
}

struct Style {
    colour: [u8; 3],
    outline: f32,
    outline_colour: [u8; 3],
    same_width: bool,
}

pub struct DigitsDialog {
    sets: Vec<Set>,
    font: PathBuf,
    style: Style,
    /// Times the present height.
    size: f32,
    reset_overlap: bool,
    preview: Option<Result<TextureHandle, String>>,
}

/// Is this element one of the digits this tool can draw?
pub fn is_digit(stem: &str) -> bool {
    let tail = stem.rsplit_once('-').filter(|(base, _)| matches!(base.rsplit('/').next(), Some("default" | "score" | "combo" | "scoreentry")));
    tail.is_some_and(|(_, t)| (t.len() == 1 && DIGITS.contains(t)) || SIGNS.iter().any(|s| s.1 == t))
}

/// Lowest and highest inked rows of some characters around the baseline, for a font 1000 px high.
fn ink(font: &FontVec, chars: &str) -> (f32, f32) {
    let glyph = |c: char| font.outline_glyph(font.glyph_id(c).with_scale(PxScale::from(1000.0)));
    chars.chars().filter_map(glyph).map(|g| g.px_bounds()).fold((f32::MAX, f32::MIN), |(top, bottom), b| (top.min(b.min.y), bottom.max(b.max.y)))
}

/// Draws the characters at @2x so that a digit with its outline is `height` SD pixels high.
/// All share one baseline; a comma may hang lower, which only makes its picture taller.
fn draw(font: &FontVec, chars: &str, height: f32, style: &Style) -> Result<Vec<RgbaImage>, String> {
    let (top, bottom) = ink(font, DIGITS);
    if bottom <= top {
        return Err(tr!("The font has no digits", "В шрифте нет цифр").into());
    }
    let outline = style.outline * 2.0;
    let tall = (height * 2.0).round().max(4.0);
    let px = (tall - 2.0 * outline).max(4.0) * 1000.0 / (bottom - top);
    let gap = (px * 0.03).ceil() as u32;
    let cut = |c: char| {
        // Columns that hold ink; rows are counted from the top of the digits.
        let (img, baseline) = render(font, &c.to_string(), px, style.colour, outline, style.outline_colour);
        let filled = |x: &u32| (0..img.height()).any(|y| img.get_pixel(*x, y)[3] > 0);
        let left = (0..img.width()).find(filled).unwrap_or(0);
        let right = (0..img.width()).rev().find(filled).map_or(left + 1, |x| x + 1);
        let first = (baseline + top * px / 1000.0 - outline).round() as i64;
        let last = (0..img.height()).rev().find(|y| (0..img.width()).any(|x| img.get_pixel(x, *y)[3] > 0)).map_or(0, |y| y as i64 + 1);
        (img, left, right, first, last)
    };
    let cuts: Vec<_> = chars.chars().map(|c| (c, cut(c))).collect();
    let widest = cuts.iter().filter(|(c, _)| c.is_ascii_digit()).map(|(_, (_, l, r, ..))| r - l).max().unwrap_or(1);
    let even = |v: u32| v + v % 2;
    Ok(cuts
        .iter()
        .map(|(c, (img, left, right, first, last))| {
            let ink = right - left;
            let w = even(if c.is_ascii_digit() && style.same_width { widest } else { ink } + 2 * gap);
            // A soft edge may spill over by a row; only a real tail, as in a comma, needs more room.
            let tail = last - first > tall as i64 + 2 && !c.is_ascii_digit();
            let h = even(if tail { (last - first) as u32 } else { tall as u32 });
            let mut out = RgbaImage::new(w, h);
            imageops::replace(&mut out, img, (w - ink) as i64 / 2 - *left as i64, -first);
            out
        })
        .collect())
}

/// Characters of a set and their file names.
fn files_of(set: &Set) -> Vec<(char, String)> {
    let digits = DIGITS.chars().map(|c| (c, format!("{}-{c}", set.prefix)));
    let signs = SIGNS.iter().filter(|_| set.signs).map(|(c, name)| (*c, format!("{}-{name}", set.prefix)));
    digits.chain(signs).collect()
}

fn write(skin: &Skin, font: &FontVec, sets: &[&Set], size: f32, style: &Style) -> Result<usize, String> {
    let mut made = 0;
    for set in sets {
        let (chars, names): (String, Vec<String>) = files_of(set).into_iter().unzip();
        for (img, name) in draw(font, &chars, set.height * size, style)?.iter().zip(names) {
            let layer = Layer { w: img.width() / 2, h: img.height() / 2, scale: 0.5, ..Default::default() };
            skin.save(&name, img, layer)?;
            made += 1;
        }
    }
    Ok(made)
}

impl App {
    pub(super) fn open_digits(&mut self) {
        let Some(skin) = &self.skin else { return };
        let ini = self.settings();
        // A prefix may name a folder, but never one outside the skin.
        let prefix = |key: &str, default: &str| skin::ini_get(ini, "Fonts", key).map(|v| v.replace('\\', "/")).filter(|v| !v.is_empty() && skin::inside(v)).unwrap_or(default.into());
        let overlap = |key: &'static str| skin::ini_get(ini, "Fonts", key).and_then(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).map(|v| (key, v));
        let (circle, score, combo) = (prefix("HitCirclePrefix", "default"), prefix("ScorePrefix", "score"), prefix("ComboPrefix", "score"));
        let set = |label: &str, prefix: String, signs: bool, overlap, on: bool| {
            let zero = format!("{prefix}-0");
            let shown = skin.image(&zero).filter(|i| i.0.height() > 2).or_else(|| skin.original(&zero));
            let height = shown.map_or(46.0, |(img, factor)| (img.height() as f32 / factor).min(512.0));
            Set { label: label.into(), prefix, signs, overlap, height, on }
        };
        let chosen = self.selected.as_deref().and_then(|s| s.rsplit_once('-')).map(|s| s.0.to_string());
        let mut sets = vec![set(tr!("Numbers on circles", "Номера на кругах"), circle, false, overlap("HitCircleOverlap"), true)];
        let shared = combo == score;
        sets.push(set(if shared { tr!("Score and combo", "Счёт и комбо") } else { tr!("Score", "Счёт") }, score, true, overlap("ScoreOverlap"), true));
        if !shared {
            sets.push(set(tr!("Combo", "Комбо"), combo, true, overlap("ComboOverlap"), true));
        }
        sets.push(set(tr!("Leaderboard", "Таблица рекордов"), "scoreentry".into(), true, None, false));
        // Opened from one set: start with just that one.
        if chosen.as_ref().is_some_and(|c| sets.iter().any(|s| s.prefix == *c)) {
            sets.iter_mut().for_each(|s| s.on = Some(&s.prefix) == chosen.as_ref());
        }
        let style = Style { colour: [255; 3], outline: 0.0, outline_colour: [0; 3], same_width: true };
        self.digits = Some(DigitsDialog { sets, font: FONTS[0].1.into(), style, size: 1.0, reset_overlap: true, preview: None });
    }

    pub(super) fn digits_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.digits.take() else { return };
        if d.preview.is_none() {
            let row = read_font(&d.font).and_then(|font| draw(&font, "0123456789.,%x", 48.0 * d.size, &d.style));
            d.preview = Some(row.map(|row| {
                let width = row.iter().map(|i| i.width()).sum();
                let mut all = RgbaImage::new(width, row.iter().map(|i| i.height()).max().unwrap_or(1));
                let mut x = 0;
                for img in &row {
                    imageops::replace(&mut all, img, x, 0);
                    x += img.width() as i64;
                }
                texture(ctx, "digits-preview", &all)
            }));
        }
        let (mut create, mut cancel, mut changed) = (false, false, false);
        let modal = egui::Modal::new(egui::Id::unique("digits")).frame(theme::card()).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new(tr!("Digits from a font", "Цифры из шрифта")).heading());
            let (area, _) = ui.allocate_exact_size(vec2(520.0, 104.0), egui::Sense::hover());
            ui.painter().rect_filled(area, 8.0, theme::GRAPHITE);
            match &d.preview {
                Some(Ok(tex)) => {
                    let [w, h] = tex.resolution();
                    let full = vec2(w as f32, h as f32) / 2.0;
                    let shown = full * ((area.width() - 24.0) / full.x).min((area.height() - 24.0) / full.y).min(1.0);
                    ui.painter().image(tex.id(), egui::Rect::from_center_size(area.center(), shown), egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
                Some(Err(e)) => {
                    ui.colored_label(theme::GOLD, e);
                }
                None => {}
            }
            changed |= font_picker(ui, &mut d.font);
            egui::Grid::new("digit-options").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
                ui.label(tr!("Colour", "Цвет"));
                changed |= ui.color_edit_button_srgb(&mut d.style.colour).changed();
                ui.end_row();
                ui.label(tr!("Outline", "Обводка"));
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::Slider::new(&mut d.style.outline, 0.0..=8.0).max_decimals(1)).changed();
                    changed |= ui.color_edit_button_srgb(&mut d.style.outline_colour).changed();
                });
                ui.end_row();
                ui.label(tr!("Size", "Размер"));
                changed |= ui.add(egui::Slider::new(&mut d.size, 0.5..=2.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).on_hover_text(tr!("100% keeps the height of the digits the skin has now", "100% сохраняет высоту цифр, которые сейчас в скине")).changed();
                ui.end_row();
            });
            changed |= ui.checkbox(&mut d.style.same_width, tr!("Equal width, so the score does not jitter", "Одинаковая ширина, чтобы счёт не дрожал")).changed();
            ui.label(RichText::new(tr!("What to draw", "Что нарисовать")).family(theme::bold()));
            for set in &mut d.sets {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut set.on, &set.label);
                    ui.label(RichText::new(format!("{}-0…9", set.prefix)).monospace().color(theme::FOG));
                });
            }
            let pulled = self.ini.is_ok() && d.sets.iter().any(|s| s.on && s.overlap.is_some_and(|o| o.1 > 0.0));
            if pulled {
                ui.checkbox(&mut d.reset_overlap, tr!("Set the digit overlap in skin.ini to 0", "Обнулить наложение цифр в skin.ini")).on_hover_text(tr!("It was tuned for the old digits and would push the new ones into each other", "Оно подобрано под старые цифры, новые налезут друг на друга"));
            }
            ui.horizontal(|ui| {
                let ready = matches!(d.preview, Some(Ok(_))) && d.sets.iter().any(|s| s.on);
                let count = d.sets.iter().filter(|s| s.on).map(|s| files_of(s).len()).sum::<usize>();
                create = ui.add_enabled_ui(ready, |ui| theme::primary(ui, &trf!("Create · {count}", "Создать · {count}"))).inner.clicked();
                cancel = theme::ghost(ui, tr!("Cancel", "Отмена")).clicked();
            });
        });
        if changed {
            d.preview = None;
            ctx.request_repaint();
        } else if create {
            match self.create_digits(&d) {
                Ok(message) => return self.say(Ok(message)),
                Err(e) => self.say(Err(e)),
            }
        }
        if !cancel && !modal.should_close() {
            self.digits = Some(d);
        }
    }

    fn create_digits(&mut self, d: &DigitsDialog) -> Result<String, String> {
        let font = read_font(&d.font)?;
        let sets: Vec<&Set> = d.sets.iter().filter(|s| s.on).collect();
        let stems: BTreeSet<String> = sets.iter().flat_map(|s| files_of(s)).map(|f| f.1).collect();
        let made = self.on_disk("", stems, |skin| write(skin, &font, &sets, d.size, &d.style))?;
        let mut message = trf!("Digits drawn: {made}. Undo with Ctrl+Z", "Нарисовано цифр и знаков: {made}. Отмена: Ctrl+Z");
        if let (true, Ok(ini)) = (d.reset_overlap, &mut self.ini) {
            let keys: Vec<&'static str> = sets.iter().filter_map(|s| s.overlap).filter(|o| o.1 > 0.0).map(|o| o.0).collect();
            let old: Vec<(&'static str, String)> = keys.iter().map(|k| (*k, skin::ini_get(ini, "Fonts", k).unwrap_or("0").to_string())).collect();
            for key in &keys {
                *ini = skin::ini_set(ini, "Fonts", key, "0");
            }
            // The same Ctrl+Z returns the overlap.
            if let Some(step) = self.undo.last_mut() {
                step.fonts = old;
            }
            if !keys.is_empty() {
                self.ini_dirty = true;
                message += tr!(". skin.ini changed: press Save all", ". skin.ini изменён: нажмите «Сохранить всё»");
            }
        }
        Ok(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(outline: f32, same_width: bool) -> Style {
        Style { colour: [255; 3], outline, outline_colour: [0; 3], same_width }
    }

    #[test]
    fn digits_share_height_and_baseline() {
        let font = read_font(std::path::Path::new(FONTS[1].1)).unwrap();
        for outline in [0.0, 3.0] {
            let all = draw(&font, "0123456789.,%x", 40.0, &style(outline, true)).unwrap();
            assert!(all[..10].iter().all(|i| i.dimensions() == all[0].dimensions()) && all[0].height() == 80);
            // The zero fills its picture from top to bottom, give or take a row of soft edge.
            let row = |y: u32| (0..all[0].width()).any(|x| all[0].get_pixel(x, y)[3] > 0);
            assert!((0..3).any(row) && (77..80).any(row));
            // A dot sits on the baseline: empty on top, ink at the bottom.
            let inked = |i: &RgbaImage, from: u32, to: u32| (from..to).any(|y| (0..i.width()).any(|x| i.get_pixel(x, y)[3] > 0));
            assert!(!inked(&all[10], 0, 40) && inked(&all[10], 60, 80));
            assert!(all[11].height() >= 80 && all[10].width() < all[0].width());
        }
        let free = draw(&font, "018", 40.0, &style(0.0, false)).unwrap();
        assert!(free[1].width() < free[0].width());
    }

    #[test]
    fn writes_both_sizes_and_undoes() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-digits-{}", std::process::id()));
        std::fs::create_dir_all(root.join("fonts")).unwrap();
        std::fs::write(root.join("skin.ini"), "[Fonts]\r\nScorePrefix: fonts\\num\r\nComboPrefix: ..\\..\\evil\r\nScoreOverlap: 8\r\n").unwrap();
        RgbaImage::new(20, 60).save(root.join("fonts/num-0.png")).unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.open(Skin::open(&root));
        app.open_digits();
        let d = app.digits.take().unwrap();
        assert!(d.sets.iter().all(|s| !s.prefix.contains("..")), "a prefix cannot leave the skin");
        app.create_digits(&d).unwrap();
        let size = |f: &str| image::image_dimensions(root.join(f)).unwrap();
        assert_eq!((size("fonts/num-7.png").1, size("fonts/num-7@2x.png").1), (60, 120));
        assert!(root.join("fonts/num-percent.png").is_file() && root.join("default-3@2x.png").is_file());
        assert_eq!(skin::ini_get(app.ini.as_ref().unwrap(), "Fonts", "ScoreOverlap"), Some("0"));
        app.undo_step();
        assert!(!root.join("fonts/num-7.png").exists() && !root.join("default-3.png").exists());
        assert_eq!(size("fonts/num-0.png"), (20, 60));
        assert!(is_digit("default-3") && is_digit("score-comma") && is_digit("fonts/score-x") && !is_digit("hit100-3") && !is_digit("score-pp"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
