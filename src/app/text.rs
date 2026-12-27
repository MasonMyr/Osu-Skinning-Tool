//! Writing text onto an element: a small dialog with a live preview, baked into the picture.
use super::{texture, App};
use crate::{compose, skin, theme};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use egui::{vec2, RichText, TextureHandle};
use image::{Rgba, RgbaImage};
use std::path::{Path, PathBuf};

pub const FONTS: [(&str, &str); 6] = [
    ("Segoe UI", "C:/Windows/Fonts/segoeuib.ttf"),
    ("Arial", "C:/Windows/Fonts/arialbd.ttf"),
    ("Impact", "C:/Windows/Fonts/impact.ttf"),
    ("Consolas", "C:/Windows/Fonts/consolab.ttf"),
    ("Georgia", "C:/Windows/Fonts/georgiab.ttf"),
    ("Comic Sans", "C:/Windows/Fonts/comicbd.ttf"),
];

pub struct TextDialog {
    text: String,
    font: PathBuf,
    /// All lengths are in SD pixels; the picture is made at twice that.
    size: f32,
    colour: [u8; 3],
    outline: f32,
    outline_colour: [u8; 3],
    x: f32,
    y: f32,
    over: bool,
    /// Result and its texture, remade after any change.
    preview: Option<Result<(RgbaImage, TextureHandle), String>>,
}

pub fn read_font(path: &Path) -> Result<FontVec, String> {
    std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| FontVec::try_from_vec(b).map_err(|e| e.to_string())).map_err(|e| trf!("Could not read the font: {e}", "Не удалось прочитать шрифт: {e}"))
}

/// Known fonts and any font file. Returns whether the choice changed.
pub fn font_picker(ui: &mut egui::Ui, font: &mut PathBuf) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let shown = FONTS.iter().find(|f| *font == Path::new(f.1)).map_or_else(|| font.file_name().unwrap_or_default().to_string_lossy().into_owned(), |f| f.0.to_string());
        egui::ComboBox::from_id_salt("font").selected_text(shown).show_ui(ui, |ui| {
            for (label, path) in FONTS {
                changed |= ui.selectable_value(font, path.into(), label).changed();
            }
        });
        if theme::ghost(ui, tr!("Font file…", "Файл шрифта…")).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter(tr!("Fonts", "Шрифты"), &["ttf", "otf"]).pick_file() {
                *font = path;
                changed = true;
            }
        }
    });
    changed
}

/// Lines of `text`, centred, in a picture just big enough for them and the outline.
/// Also returns the row of the first baseline.
pub fn render(font: &FontVec, text: &str, px: f32, colour: [u8; 3], outline: f32, outline_colour: [u8; 3]) -> (RgbaImage, f32) {
    let font = font.as_scaled(PxScale::from(px));
    let width = |line: &str| {
        let mut last = None;
        line.chars().fold(0.0, |w, c| {
            let id = font.glyph_id(c);
            let kern = last.replace(id).map_or(0.0, |l| font.kern(l, id));
            w + kern + font.h_advance(id)
        })
    };
    let line_height = font.height() + font.line_gap();
    let radius = outline.ceil() as i64;
    // Room for the outline and for glyphs that lean past their advance.
    let pad = radius as f32 + (px * 0.15).ceil() + 1.0;
    let widest = text.lines().map(width).fold(0.0, f32::max);
    let w = ((widest + 2.0 * pad).ceil() as u32).clamp(1, 4096);
    let h = ((line_height * text.lines().count() as f32 + 2.0 * pad).ceil() as u32).clamp(1, 4096);
    let mut cover = vec![0.0f32; (w * h) as usize];
    for (row, line) in text.lines().enumerate() {
        let (mut pen, mut last) = (pad + (widest - width(line)) / 2.0, None);
        let baseline = pad + font.ascent() + line_height * row as f32;
        for c in line.chars() {
            let id = font.glyph_id(c);
            pen += last.replace(id).map_or(0.0, |l| font.kern(l, id));
            if let Some(glyph) = font.outline_glyph(id.with_scale_and_position(PxScale::from(px), ab_glyph::point(pen, baseline))) {
                let at = glyph.px_bounds().min;
                glyph.draw(|x, y, a| {
                    let (x, y) = (at.x as i64 + x as i64, at.y as i64 + y as i64);
                    if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 {
                        let i = (y * w as i64 + x) as usize;
                        cover[i] = (cover[i] + a).min(1.0);
                    }
                });
            }
            pen += font.h_advance(id);
        }
    }
    // The outline: a disc stamped on every pixel at the edge of a letter. Inner pixels are covered anyway.
    let mut halo = vec![0.0f32; cover.len()];
    let (iw, ih) = (w as i64, h as i64);
    let covered = |x: i64, y: i64| if x < 0 || y < 0 || x >= iw || y >= ih { 0.0 } else { cover[(y * iw + x) as usize] };
    let disc: Vec<(i64, i64, f32)> = (-radius..=radius).flat_map(|dy| (-radius..=radius).map(move |dx| (dx, dy))).map(|(dx, dy)| (dx, dy, (outline + 0.5 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0))).filter(|d| d.2 > 0.0).collect();
    for y in 0..if outline > 0.0 { ih } else { 0 } {
        for x in 0..iw {
            let here = covered(x, y);
            if here <= 0.0 || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| covered(x + dx, y + dy) >= 1.0) {
                continue;
            }
            for (dx, dy, edge) in &disc {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < iw && ny < ih {
                    let at = &mut halo[(ny * iw + nx) as usize];
                    *at = at.max(here * edge);
                }
            }
        }
    }
    let out = RgbaImage::from_fn(w, h, |x, y| {
        let fill = cover[(y * w + x) as usize];
        let ring = halo[(y * w + x) as usize] * (1.0 - fill);
        let a = fill + ring;
        if a <= 0.0 {
            return Rgba([0; 4]);
        }
        let mix = |i: usize| ((colour[i] as f32 * fill + outline_colour[i] as f32 * ring) / a).round() as u8;
        Rgba([mix(0), mix(1), mix(2), (a.min(1.0) * 255.0).round() as u8])
    });
    (out, pad + font.ascent())
}

impl App {
    pub(super) fn open_text(&mut self) {
        self.text = Some(TextDialog { text: String::new(), font: FONTS[0].1.into(), size: 32.0, colour: [255; 3], outline: 2.0, outline_colour: [0; 3], x: 0.0, y: 0.0, over: true, preview: None });
    }

    /// The element as it looks now, at @2x size.
    fn underlay(&self, name: &str, size: (u32, u32)) -> RgbaImage {
        let Some(skin) = &self.skin else { return RgbaImage::new(size.0 * 2, size.1 * 2) };
        if let Some(e) = self.edits.get(name) {
            return compose::render(&e.src, skin.original(name).map(|o| o.0).as_ref(), e.layer, 2);
        }
        // What the canvas shows: the skin's picture, else the standard one; a blank stays blank.
        let shown = if skin.is_blank(name) { None } else { skin.image(name).or_else(|| skin.original(name)) };
        match shown {
            Some((img, _)) => compose::resample(&img, size.0 * 2, size.1 * 2, false),
            None => RgbaImage::new(size.0 * 2, size.1 * 2),
        }
    }

    pub(super) fn text_dialog(&mut self, ctx: &egui::Context) {
        let Some(super::Base { name, size, .. }) = self.base.clone() else {
            self.text = None;
            return;
        };
        // A canvas resized but not saved yet keeps its size.
        let size = self.edits.get(&name).map_or(size, |e| (e.layer.w, e.layer.h));
        let Some(mut d) = self.text.take() else { return };
        if size.0.max(size.1) > skin::LARGEST / 2 {
            return self.say(Err(tr!("This element is too large to edit", "Этот элемент слишком большой для правки").into()));
        }
        if d.preview.is_none() {
            let font = read_font(&d.font);
            d.preview = Some(font.map(|font| {
                let mut out = if d.over { self.underlay(&name, size) } else { RgbaImage::new(size.0 * 2, size.1 * 2) };
                if !d.text.trim().is_empty() {
                    let (words, _) = render(&font, &d.text, d.size * 2.0, d.colour, d.outline * 2.0, d.outline_colour);
                    let at = |canvas: u32, word: u32, offset: f32| (canvas as i64 - word as i64) / 2 + (offset * 2.0).round() as i64;
                    let (x, y) = (at(out.width(), words.width(), d.x), at(out.height(), words.height(), d.y));
                    image::imageops::overlay(&mut out, &words, x, y);
                }
                let tex = texture(ctx, "text-preview", &out);
                (out, tex)
            }));
        }
        let (mut apply, mut cancel, mut changed) = (false, false, false);
        let modal = egui::Modal::new(egui::Id::unique("text")).frame(theme::card()).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(tr!("Text", "Текст")).heading());
            let (area, _) = ui.allocate_exact_size(vec2(440.0, 200.0), egui::Sense::hover());
            ui.painter().rect_filled(area, 8.0, theme::GRAPHITE);
            match &d.preview {
                Some(Ok((_, tex))) => {
                    let [w, h] = tex.resolution();
                    let full = vec2(w as f32, h as f32);
                    let shown = full * ((area.width() - 16.0) / full.x).min((area.height() - 16.0) / full.y).min(4.0);
                    let rect = egui::Rect::from_center_size(area.center(), shown);
                    ui.painter().rect_stroke(rect, 0.0, (1.0, theme::SLATE), egui::StrokeKind::Outside);
                    ui.painter().image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
                Some(Err(e)) => {
                    ui.colored_label(theme::GOLD, e);
                }
                None => {}
            }
            changed |= ui.add(egui::TextEdit::multiline(&mut d.text).hint_text(tr!("Your text", "Ваш текст")).desired_rows(2).desired_width(f32::INFINITY)).changed();
            changed |= font_picker(ui, &mut d.font);
            egui::Grid::new("text-options").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
                ui.label(tr!("Size", "Размер"));
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::Slider::new(&mut d.size, 4.0..=400.0).logarithmic(true).max_decimals(0)).changed();
                    changed |= ui.color_edit_button_srgb(&mut d.colour).changed();
                });
                ui.end_row();
                ui.label(tr!("Outline", "Обводка"));
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::Slider::new(&mut d.outline, 0.0..=12.0).max_decimals(1)).changed();
                    changed |= ui.color_edit_button_srgb(&mut d.outline_colour).changed();
                });
                ui.end_row();
                ui.label(tr!("Offset", "Сдвиг"));
                ui.horizontal(|ui| {
                    for (label, v) in [("X", &mut d.x), ("Y", &mut d.y)] {
                        ui.label(label);
                        changed |= ui.add(egui::DragValue::new(v).speed(0.5).max_decimals(1)).changed();
                    }
                });
                ui.end_row();
            });
            changed |= ui.checkbox(&mut d.over, tr!("On top of the current picture", "Поверх текущей картинки")).changed();
            ui.horizontal(|ui| {
                apply = ui.add_enabled_ui(!d.text.trim().is_empty() && matches!(d.preview, Some(Ok(_))), |ui| theme::primary(ui, tr!("Apply", "Применить"))).inner.clicked();
                cancel = theme::ghost(ui, tr!("Cancel", "Отмена")).clicked();
            });
        });
        if apply && !changed {
            if let Some(Ok((img, _))) = d.preview {
                let layer = compose::Layer { w: size.0, h: size.1, scale: 0.5, ..Default::default() };
                self.add_layer(ctx, name, img, layer);
                self.say(Ok(tr!("Text added. Save to write it to the skin", "Текст добавлен. Сохраните, чтобы записать в скин").into()));
            }
        } else if !cancel && !modal.should_close() {
            if changed {
                d.preview = None;
                ctx.request_repaint();
            }
            self.text = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_has_fill_and_outline() {
        let font = FontVec::try_from_vec(std::fs::read(FONTS[1].1).unwrap()).unwrap();
        let (out, _) = render(&font, "I\nII", 40.0, [255, 0, 0], 3.0, [0, 0, 255]);
        assert!(out.height() > 80 && out.width() > 20);
        assert!(out.pixels().any(|p| p.0 == [255, 0, 0, 255]) && out.pixels().any(|p| p.0 == [0, 0, 255, 255]));
        assert_eq!(out.get_pixel(0, 0)[3], 0);
    }
}
