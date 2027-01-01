//! Look and motion: flat dark surfaces, one accent (the osu! pink), no shadows.
use crate::lang;
use std::{os::windows::io::AsRawHandle, sync::{Arc, Mutex}};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY},
};
use egui::{epaint::text::{FontData, FontDefinitions}, vec2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, TextureHandle, Ui, Vec2};

pub const VOID: Color32 = Color32::from_rgb(0x0d, 0x0e, 0x11);
pub const OBSIDIAN: Color32 = Color32::from_rgb(0x14, 0x15, 0x1a);
pub const GRAPHITE: Color32 = Color32::from_rgb(0x1e, 0x20, 0x28);
pub const IRON: Color32 = Color32::from_rgb(0x28, 0x2a, 0x36);
pub const SLATE: Color32 = Color32::from_rgb(0x3b, 0x3f, 0x4b);
pub const FOG: Color32 = Color32::from_rgb(0x7c, 0x83, 0x91);
pub const ASH: Color32 = Color32::from_rgb(0x9c, 0xa3, 0xaf);
pub const PEARL: Color32 = Color32::from_rgb(0xe5, 0xe7, 0xeb);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x66, 0xaa);
pub const PINK_HOVER: Color32 = Color32::from_rgb(0xff, 0x85, 0xbb);
pub const CYAN: Color32 = Color32::from_rgb(0x06, 0xb6, 0xd4);
pub const GOLD: Color32 = Color32::from_rgb(0xfa, 0xcc, 0x15);
pub const RED: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);
pub const MINT: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);

pub const FAST: f32 = 0.12;
pub const SLOW: f32 = 0.28;

/// Texture coordinates of a whole picture.
pub const WHOLE: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 1.0, y: 1.0 } };

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Windows fonts for the scripts Segoe UI lacks, used for language names and skin names whatever
/// the language: Chinese and Japanese, Korean, Thai and the scripts of India.
const WIDE_FONTS: [&str; 4] = ["msyh.ttc", "malgun.ttf", "LeelawUI.ttf", "Nirmala.ttc"];

/// Fonts of the interface. The same characters look different in Chinese and Japanese, so the font
/// of the chosen language goes first. Called again when the language changes.
pub fn fonts(ctx: &egui::Context) {
    // System fonts (system-ui and a mono substitute); egui defaults stay as fallback.
    let mut fonts = FontDefinitions::default();
    let mut load = |name: &str, file: &str| {
        let bytes = std::fs::read(format!("C:/Windows/Fonts/{file}")).ok()?;
        let mut data = FontData::from_owned(bytes);
        if name != "mono" {
            data.tweak.y_offset_factor = -0.1;
        }
        fonts.font_data.insert(name.into(), data.into());
        Some(name.to_string())
    };
    let (ui_font, bold_font, mono) = (load("ui", "segoeui.ttf"), load("ui-bold", "seguisb.ttf"), load("mono", "consola.ttf"));
    fonts.families.entry(FontFamily::Proportional).or_default().splice(0..0, ui_font);
    fonts.families.entry(FontFamily::Monospace).or_default().splice(0..0, mono);
    let mut strong = fonts.families[&FontFamily::Proportional].clone();
    strong.splice(0..0, bold_font);
    fonts.families.insert(bold(), strong);
    let code = lang::all()[lang::current()].code.as_str();
    // Loaded only for their own language.
    let own = match code {
        "ja" => "YuGothM.ttc",
        "ko" => "malgun.ttf",
        "zh-TW" => "msjh.ttc",
        _ => "msyh.ttc",
    };
    for file in std::iter::once(own).chain(WIDE_FONTS.into_iter().filter(|f| *f != own)) {
        // Read once: they are large.
        if let Some(data) = wide_font(file) {
            fonts.font_data.insert(file.into(), data);
            for family in [FontFamily::Proportional, FontFamily::Monospace, bold()] {
                fonts.families.entry(family).or_default().push(file.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn wide_font(file: &str) -> Option<Arc<FontData>> {
    static READ: Mutex<Vec<(String, Option<Arc<FontData>>)>> = Mutex::new(Vec::new());
    let mut read = READ.lock().ok()?;
    if let Some((_, data)) = read.iter().find(|r| r.0 == file) {
        return data.clone();
    }
    // Borrowed, not owned: egui copies owned bytes for every family that uses them.
    let data = map(&format!("C:/Windows/Fonts/{file}")).map(|b| Arc::new(FontData::from_static(b)));
    read.push((file.into(), data.clone()));
    data
}

/// The file as memory shared with Windows, for as long as the program runs. Reading these fonts
/// instead would add some 70 MB to it.
fn map(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let length = usize::try_from(file.metadata().ok()?.len()).ok()?;
    // SAFETY: a read only view of a whole system font, which nobody writes to. It is never unmapped,
    // so the bytes live as long as the program; the view holds the mapping after its handle is closed.
    unsafe {
        let mapping = CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        if mapping.is_null() {
            return None;
        }
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(mapping);
        (!view.Value.is_null()).then(|| std::slice::from_raw_parts(view.Value.cast::<u8>(), length))
    }
}

pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.animation_time = FAST;
        s.text_styles = [
            (TextStyle::Heading, FontId::new(20.0, bold())),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(16.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.slider_width = 130.0;
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        let v = &mut s.visuals;
        v.panel_fill = VOID;
        v.window_fill = OBSIDIAN;
        v.extreme_bg_color = VOID;
        v.faint_bg_color = OBSIDIAN;
        v.override_text_color = Some(PEARL);
        v.selection.bg_fill = PINK.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = PINK;
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.window_stroke = Stroke::new(1.0, IRON);
        v.slider_trailing_fill = true;
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke = Stroke::new(1.0, IRON);
        for (state, fill, line) in [(&mut w.inactive, GRAPHITE, IRON), (&mut w.hovered, IRON, PINK), (&mut w.active, SLATE, PINK), (&mut w.open, GRAPHITE, SLATE)] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.corner_radius = CornerRadius::same(8);
        }
    });
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn card() -> egui::Frame {
    egui::Frame::new().fill(OBSIDIAN).stroke(Stroke::new(1.0, IRON)).corner_radius(8).inner_margin(16)
}

/// A titled card as wide as its column.
pub fn section<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).family(bold()));
            content(ui)
        })
        .inner
}

/// A one-line text field.
pub fn field<'a>(text: &'a mut String, hint: &str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text).hint_text(hint.to_string()).margin(egui::Margin::symmetric(12, 8))
}

/// A slider for a share: 1.0 is shown, and typed, as 100%.
pub fn percent(value: &mut f32, range: std::ops::RangeInclusive<f32>) -> egui::Slider<'_> {
    egui::Slider::new(value, range).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)).custom_parser(|text| {
        let number = text.trim().trim_end_matches('%').trim_end().replace(',', ".");
        number.parse::<f64>().ok().map(|v| v / 100.0)
    })
}

/// A picture centred in `rect`, as large as fits but at most `limit` times its size.
pub fn picture(p: &egui::Painter, rect: Rect, texture: &TextureHandle, limit: f32, tint: Color32) -> Rect {
    let [w, h] = texture.resolution();
    let full = vec2(w.max(1) as f32, h.max(1) as f32);
    let shown = Rect::from_center_size(rect.center(), full * (rect.width() / full.x).min(rect.height() / full.y).min(limit));
    p.image(texture.id(), shown, WHOLE, tint);
    shown
}

/// A small triangle that turns from "closed" (0) to "open" (1).
pub fn arrow(p: &egui::Painter, c: Pos2, open: f32, color: Color32) {
    let rot = egui::emath::Rot2::from_angle(open * std::f32::consts::FRAC_PI_2);
    let points = [vec2(-2.0, -4.5), vec2(3.0, 0.0), vec2(-2.0, 4.5)].map(|v: Vec2| c + rot * v);
    p.add(egui::Shape::line(points.to_vec(), Stroke::new(1.6, color)));
}

fn pill(ui: &mut Ui, text: &str, idle: Color32, hover: Color32, line: Color32, color: Color32) -> Response {
    let font = FontId::new(14.0, bold());
    // Dark text on a faded fill would be unreadable.
    let color = if ui.is_enabled() { color } else { FOG };
    let idle = if ui.is_enabled() { idle } else { Color32::TRANSPARENT };
    let line = if ui.is_enabled() { line } else { SLATE };
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let size = vec2(galley.size().x + 40.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), FAST);
    let press = if resp.is_pointer_button_down_on() { 1.5 } else { 0.0 };
    let fade = if ui.is_enabled() { 1.0 } else { 0.4 };
    let r = rect.shrink(press);
    ui.painter().rect(r, 8.0, mix(idle, hover, t).gamma_multiply(fade), Stroke::new(1.0, mix(line, PINK, t).gamma_multiply(fade)), StrokeKind::Inside);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The single pink call to action.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    pill(ui, text, PINK, PINK_HOVER, PINK, VOID)
}

pub fn ghost(ui: &mut Ui, text: &str) -> Response {
    pill(ui, text, Color32::TRANSPARENT, GRAPHITE, SLATE, PEARL)
}

/// A small bin, drawn because no font here has a plain one.
pub fn trash(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let line = Stroke::new(1.2, color);
    p.line_segment([c + vec2(-5.0, -3.5), c + vec2(5.0, -3.5)], line);
    p.line_segment([c + vec2(-1.5, -5.5), c + vec2(1.5, -5.5)], line);
    p.add(egui::Shape::line(vec![c + vec2(-3.8, -3.5), c + vec2(-3.0, 5.5), c + vec2(3.0, 5.5), c + vec2(3.8, -3.5)], line));
    for x in [-1.2, 1.2] {
        p.line_segment([c + vec2(x, -1.0), c + vec2(x, 3.2)], line);
    }
}

/// Text tabs with a pink marker that slides to the selected one.
pub fn tabs(ui: &mut Ui, id: &str, labels: &[&str], selected: &mut usize) {
    let id = ui.scope_id().with(id);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut marker = None;
        for (i, label) in labels.iter().enumerate() {
            let galley = ui.painter().layout_no_wrap((*label).into(), FontId::new(14.0, bold()), Color32::WHITE);
            let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, 32.0), Sense::click());
            if resp.clicked() {
                *selected = i;
            }
            let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), FAST);
            let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), *selected == i, SLOW);
            ui.painter().rect_filled(rect, 8.0, GRAPHITE.gamma_multiply(hover.max(on)));
            let color = mix(mix(ASH, PEARL, hover), Color32::WHITE, on);
            ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
            if *selected == i {
                marker = Some(rect);
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        if let Some(r) = marker {
            // Measured from the tabs themselves: when a dialog moves, the marker goes with it at once.
            let origin = ui.min_rect().min;
            let x = ui.ctx().animate_value_with_time(id.with("x"), r.left() + 14.0 - origin.x, SLOW);
            let w = ui.ctx().animate_value_with_time(id.with("w"), r.width() - 28.0, SLOW);
            let y = ui.ctx().animate_value_with_time(id.with("y"), r.bottom() - 2.0 - origin.y, SLOW);
            ui.painter().rect_filled(Rect::from_min_size(origin + vec2(x, y), vec2(w, 2.0)), 1.0, PINK);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_marker_slides_level_while_the_tabs_move() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut markers = Vec::new();
        for step in 0..12 {
            // The second tab is chosen on the same frame the whole row jumps down.
            let (mut selected, top) = if step < 6 { (0, 50.0) } else { (1, 80.0) };
            let input = egui::RawInput { time: Some(step as f64 * 0.05), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                ui.add_space(top);
                tabs(ui, "t", &["one", "two"], &mut selected);
            });
            out.textures_delta.clear();
            let marker = out.shapes.iter().find_map(|s| match &s.shape { egui::Shape::Rect(r) if r.fill == PINK => Some(r.rect), _ => None }).unwrap();
            markers.push((marker.left(), marker.top() - top));
        }
        assert!(markers.iter().all(|m| (m.1 - markers[0].1).abs() < 0.1), "{markers:?}");
        assert!(markers[7].0 > markers[5].0 && markers[7].0 < markers[11].0, "{markers:?}");
    }
}
