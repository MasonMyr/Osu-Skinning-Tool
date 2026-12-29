//! Animated scenes per mode on a 16:9 field 768 units high, where one SD skin pixel is one unit as in the game.
//! Positions and scales follow osu!stable closely, but it is still an approximation.
mod catch;
mod mania;
mod menu;
mod osu;
mod results;
mod spinner;
mod taiko;

use crate::{skin::{catalog, ini, Skin}, theme};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, TextureHandle};
use std::collections::HashMap;

pub fn scenes() -> [&'static str; 10] {
    ["osu!", "osu!taiko", "osu!catch", "osu!mania", tr!("Pause", "Пауза"), tr!("Results", "Результаты"), tr!("Spinner", "Спиннер"), tr!("Main menu", "Меню"), tr!("Song select", "Песни"), tr!("Mods", "Моды")]
}

/// skin.ini keys with nothing to show in the preview: sounds, breaks and a few mania details.
const NOT_PREVIEWED: &[(&str, &str)] = &[
    ("General", "Name"),
    ("General", "Author"),
    ("General", "CustomComboBurstSounds"),
    ("General", "LayeredHitSounds"),
    ("General", "SpinnerFrequencyModulate"),
    ("Colours", "StarBreakAdditive"),
    ("Mania", "ColumnRight"),
    ("Mania", "ColourBreak"),
    ("Mania", "WarningArrow"),
];

pub fn ignores(section: &str, key: &str) -> bool {
    NOT_PREVIEWED.contains(&(section, key))
}

// Places in the list above.
const OSU: usize = 0;
const TAIKO: usize = 1;
const CATCH: usize = 2;
const MANIA: usize = 3;
const PAUSE: usize = 4;
const RESULTS: usize = 5;
const SPINNER: usize = 6;
const MENU: usize = 7;
const SONGS: usize = 8;

const WHITE: Color32 = Color32::WHITE;
/// Circle size 4: a circle is about 73 osu!pixels wide, 117 units here, drawn from a 128 px picture.
const CS: f32 = 0.91;
const WIDE: f32 = 1366.0;
const MID: f32 = WIDE / 2.0;
/// The osu! and catch playfields keep the old 1024 wide layout in the middle of a wide screen.
const SIDE: f32 = (WIDE - 1024.0) / 2.0;

/// Tint for pictures the game adds to what is under them: no alpha means pure light, black vanishes.
const GLOW: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 0);

/// What to show besides the skin itself.
pub struct View<'a> {
    pub scene: usize,
    /// osu!mania key count, chosen above the scene.
    pub keys: &'a mut usize,
    /// Seconds; drives every movement, freeze it to pause.
    pub time: f64,
    /// Beatmap background and how much it is dimmed, 0 to 1.
    pub backdrop: Option<(&'a TextureHandle, f32)>,
}

/// `AnimationFramerate` from skin.ini; without it the game plays every frame within one second.
pub fn frame_rate(ini: &str, frames: usize) -> f64 {
    ini::get(ini, "General", "AnimationFramerate").and_then(|v| v.parse::<f64>().ok()).filter(|r| *r > 0.0).unwrap_or(frames.max(1) as f64).clamp(1.0, 240.0)
}

/// `Scene::since` for a picture that does not animate at all.
const STILL: f32 = -1.0;

#[derive(Default)]
pub struct Cache {
    textures: HashMap<String, Option<(TextureHandle, f32)>>,
    /// File names making up an element's animation (one entry when static).
    frames: HashMap<String, Vec<String>>,
    /// Where elements were found for their small previews.
    cameras: HashMap<String, Option<Camera>>,
}

/// Speed of an animation.
#[derive(Clone, Copy)]
enum Rate {
    /// `AnimationFramerate` from skin.ini.
    Skin,
    Fixed(f64),
    /// Hit lighting: all frames within 0.17 s, at most 60 per second.
    Flash,
    /// All frames within a second, whatever skin.ini says.
    Own,
}

struct Scene<'a> {
    painter: Painter,
    origin: Pos2,
    k: f32,
    time: f64,
    /// Set for animations that play once from an event instead of looping with the clock.
    since: Option<f32>,
    rate: Rate,
    /// On an upside down stage everything is mirrored; `true` mirrors the pictures as well.
    flip: Option<bool>,
    /// Colour of font glyphs.
    ink: Color32,
    ini: &'a str,
    skin: &'a Skin,
    cache: &'a mut Cache,
    missing: Vec<String>,
    /// Top left corner of the whole field; `origin` moves inside it.
    field: Pos2,
    /// An element to look for, and where it was drawn, in field units.
    seen: Option<(&'a str, Vec<Rect>)>,
}

impl<'a> Scene<'a> {
    fn new(painter: Painter, origin: Pos2, k: f32, time: f64, skin: &'a Skin, cache: &'a mut Cache, ini: &'a str) -> Self {
        Scene { painter, origin, k, time, since: None, rate: Rate::Skin, flip: None, ink: Color32::WHITE, ini, skin, cache, missing: Vec::new(), field: origin, seen: None }
    }
}

impl Scene<'_> {
    fn frame(&mut self, name: &str) -> String {
        if !self.cache.frames.contains_key(name) {
            let skin = self.skin;
            let own = |n: &str| skin.has(n);
            let std = |n: &str| catalog::template_of(n).is_some();
            let series = |sep: &str, has: &dyn Fn(&str) -> bool| (0..).map(|i| format!("{name}{sep}{i}")).take_while(|n| has(n)).collect::<Vec<_>>();
            // The skin's own files win over the standard ones; frames win over the static file.
            // A frame stands for itself: `sliderb1` does not run through `sliderb10` and on.
            let single = catalog::animation_of(name).is_some_and(|a| a.0 != name);
            let found = [single.then(|| name.to_string()).into_iter().collect(), series("-", &own), series("", &own), own(name).then(|| name.to_string()).into_iter().collect(), series("-", &std), series("", &std)]
                .into_iter()
                .find(|f| !f.is_empty())
                .unwrap_or_else(|| vec![name.to_string()]);
            self.cache.frames.insert(name.to_string(), found);
        }
        // The results screen prefers the static picture, then the first frame (osu! wiki).
        if self.since == Some(STILL) && self.has(name) {
            return name.to_string();
        }
        let frames = &self.cache.frames[name];
        let rate = match self.rate {
            Rate::Skin => frame_rate(self.ini, frames.len()),
            Rate::Fixed(r) => r,
            Rate::Flash => (frames.len() as f64 / 0.17).min(60.0),
            Rate::Own => frames.len() as f64,
        };
        let at = match self.since {
            Some(age) => ((age as f64 * rate) as usize).min(frames.len() - 1),
            None => (self.time * rate) as usize % frames.len(),
        };
        frames[at].clone()
    }

    fn texture(&mut self, name: &str) -> Option<(TextureHandle, f32)> {
        let name = self.frame(name);
        if let Some(t) = self.cache.textures.get(&name) {
            return t.clone();
        }
        let found = self.skin.image(&name).or_else(|| {
            let (bytes, factor) = catalog::template_of(&name)?;
            Some((crate::skin::load_image(bytes).ok()?, factor as f32))
        });
        let t = found.map(|(img, factor)| {
            let texture = crate::app::texture(self.painter.ctx(), &name, &img);
            // A shrunk texture still has to cover the same area.
            let shrunk = texture.resolution()[0] as f32 / img.width() as f32;
            (texture, factor * shrunk)
        });
        self.cache.textures.insert(name, t.clone());
        t
    }

    fn mark(&mut self, name: &str, r: Rect) {
        if let Some((wanted, found)) = &mut self.seen
            && *wanted == name
        {
            found.push(Rect::from_min_max(((r.min - self.field) / self.k).to_pos2(), ((r.max - self.field) / self.k).to_pos2()));
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.k
    }

    fn fill(&self, x: f32, y: f32, w: f32, h: f32, color: Color32) {
        let (r, _) = self.mirrored(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k), Rect::ZERO);
        self.painter.rect_filled(r, 0.0, color);
    }

    fn mirrored(&self, r: Rect, uv: Rect) -> (Rect, Rect) {
        let Some(picture) = self.flip else { return (r, uv) };
        let sum = 2.0 * self.origin.y + 768.0 * self.k;
        let r = Rect::from_min_max(pos2(r.left(), sum - r.bottom()), pos2(r.right(), sum - r.top()));
        (r, if picture { Rect::from_min_max(pos2(uv.left(), uv.bottom()), pos2(uv.right(), uv.top())) } else { uv })
    }

    /// Does the skin itself bring this picture? The game falls back differently when it does not.
    fn has(&self, name: &str) -> bool {
        self.skin.has(name)
    }

    /// Size of a picture in field units.
    fn native(&mut self, name: &str) -> Option<(f32, f32)> {
        self.texture(name).map(|(t, factor)| {
            let [w, h] = t.resolution();
            (w as f32 / factor, h as f32 / factor)
        })
    }

    /// Draws with `anchor` of the image at (x, y). `size` overrides the native size, only where the game stretches.
    fn put(&mut self, name: &str, anchor: Align2, x: f32, y: f32, size: Option<(f32, f32)>, tint: Color32) -> f32 {
        let Some((tex, factor)) = self.texture(name) else {
            if !self.missing.iter().any(|m| m == name) {
                self.missing.push(name.into());
            }
            let (w, h) = size.unwrap_or((60.0, 30.0));
            let r = anchor.anchor_size(self.at(x, y), vec2(w, h) * self.k);
            self.painter.rect_stroke(r, 4.0, (1.0, theme::SLATE), egui::StrokeKind::Inside);
            self.painter.text(r.center(), Align2::CENTER_CENTER, name, FontId::monospace(10.0), theme::FOG);
            return w;
        };
        let [w, h] = tex.resolution();
        let (w, h) = size.unwrap_or((w as f32 / factor, h as f32 / factor));
        let r = anchor.anchor_size(self.at(x, y), vec2(w, h) * self.k);
        let (r, uv) = self.mirrored(r, theme::WHOLE);
        self.painter.image(tex.id(), r, uv, tint);
        self.mark(name, r);
        w
    }

    /// At the native size times `scale`.
    fn sprite(&mut self, name: &str, anchor: Align2, x: f32, y: f32, scale: f32, tint: Color32) {
        let size = self.native(name).map(|(w, h)| (w * scale, h * scale));
        self.put(name, anchor, x, y, size, tint);
    }

    fn c(&mut self, name: &str, x: f32, y: f32) {
        self.put(name, Align2::CENTER_CENTER, x, y, None, Color32::WHITE);
    }

    /// Centred and turned by `angle` radians.
    fn turned(&mut self, name: &str, x: f32, y: f32, scale: f32, angle: f32, tint: Color32) {
        let (Some((w, h)), Some((tex, _))) = (self.native(name), self.texture(name)) else { return };
        let centre = self.at(x, y);
        let half = vec2(w, h) * scale * self.k / 2.0;
        let rot = egui::emath::Rot2::from_angle(angle);
        let mut mesh = egui::Mesh::with_texture(tex.id());
        for (corner, uv) in [(vec2(-1.0, -1.0), pos2(0.0, 0.0)), (vec2(1.0, -1.0), pos2(1.0, 0.0)), (vec2(1.0, 1.0), pos2(1.0, 1.0)), (vec2(-1.0, 1.0), pos2(0.0, 1.0))] {
            mesh.vertices.push(egui::epaint::Vertex { pos: centre + rot * (corner * half), uv, color: tint });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        self.mark(name, mesh.calc_bounds());
        self.painter.add(mesh);
    }

    /// Part `uv` of the picture stretched over a rectangle; swapped `uv` corners mirror it.
    fn piece(&mut self, name: &str, (x, y, w, h): (f32, f32, f32, f32), uv: Rect, tint: Color32) {
        let Some((tex, _)) = self.texture(name) else { return };
        let (r, uv) = self.mirrored(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k), uv);
        self.painter.image(tex.id(), r, uv, tint);
        self.mark(name, r);
    }

    /// Only the left `part` of the picture, the way the health bar drains.
    fn cut(&mut self, name: &str, x: f32, y: f32, part: f32) {
        let (Some((w, h)), Some((tex, _))) = (self.native(name), self.texture(name)) else { return };
        let r = Rect::from_min_size(self.at(x, y), vec2(w * part, h) * self.k);
        self.painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(part, 1.0)), Color32::WHITE);
        self.mark(name, r);
    }

    /// Turned to read upwards from the bottom edge at `left`; `offset` and `part` are along the picture itself.
    fn standing(&mut self, name: &str, left: f32, scale: f32, offset: (f32, f32), part: f32) {
        let (Some((w, h)), Some((tex, _))) = (self.native(name), self.texture(name)) else { return };
        let mut mesh = egui::Mesh::with_texture(tex.id());
        for (u, v) in [(0.0, 0.0), (part, 0.0), (part, 1.0), (0.0, 1.0)] {
            let (along, across) = (offset.0 + w * u, offset.1 + h * v);
            mesh.vertices.push(egui::epaint::Vertex { pos: self.at(left + across * scale, 768.0 - along * scale), uv: pos2(u, v), color: Color32::WHITE });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        self.mark(name, mesh.calc_bounds());
        self.painter.add(mesh);
    }

    /// Like `turned`, but (x, y) is the top left corner when `centred` is off: the picture turns about it.
    fn stamp(&mut self, name: &str, (x, y): (f32, f32), scale: f32, angle: f32, centred: bool, tint: Color32) {
        let Some((w, h)) = self.native(name) else { return };
        let off = if centred { egui::Vec2::ZERO } else { egui::emath::Rot2::from_angle(angle) * (vec2(w, h) * scale / 2.0) };
        self.turned(name, x + off.x, y + off.y, scale, angle, tint);
    }

    /// Centred, at `scale` of the native size and `alpha` opacity.
    fn pop(&mut self, name: &str, x: f32, y: f32, scale: f32, alpha: f32, tint: Color32) {
        if alpha <= 0.0 {
            return;
        }
        self.sprite(name, Align2::CENTER_CENTER, x, y, scale, tint.gamma_multiply(alpha.min(1.0)));
    }

    /// Hit result appearing with a bounce and fading out; `age` is seconds since the hit.
    fn burst(&mut self, name: &str, x: f32, y: f32, size: f32, age: f32) {
        if (0.0..1.0).contains(&age) {
            let bounce = if age < 0.12 { 0.7 + age * 3.3 } else { 1.1 - (age - 0.12).min(0.08) * 1.25 };
            self.since = Some(age);
            self.pop(name, x, y, size * bounce, (1.0 - age) * 2.5, Color32::WHITE);
            self.since = None;
        }
    }

    /// Text made of skin font glyphs. `align` says which point of the text sits at (x, y): 0 to 1 each way.
    fn glyphs(&mut self, prefix: &str, text: &str, (x, y): (f32, f32), align: (f32, f32), scale: f32, overlap: f32) {
        let names: Vec<String> = text
            .chars()
            .map(|ch| match ch {
                '.' => format!("{prefix}-dot"),
                ',' => format!("{prefix}-comma"),
                '%' => format!("{prefix}-percent"),
                c => format!("{prefix}-{c}"),
            })
            .collect();
        let sizes: Vec<(f32, f32)> = names.iter().map(|n| self.native(n).unwrap_or((20.0, 30.0))).collect();
        let width: f32 = sizes.iter().map(|s| (s.0 - overlap) * scale).sum::<f32>() + overlap * scale;
        let height = sizes.iter().map(|s| s.1 * scale).fold(0.0, f32::max);
        let (mut x, y) = (x - width * align.0, y - height * align.1);
        for (name, (w, h)) in names.iter().zip(sizes) {
            self.put(name, Align2::LEFT_TOP, x, y, Some((w * scale, h * scale)), self.ink);
            x += (w - overlap) * scale;
        }
    }
}

fn rgb(ini: &str, section: &str, key: &str, default: Color32) -> Color32 {
    let Some(v) = ini::get(ini, section, key) else { return default };
    let n: Vec<u8> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    match n[..] {
        [r, g, b, ..] => Color32::from_rgb(r, g, b),
        _ => default,
    }
}

/// The first two circle colours in play. The game has its own only when the skin names none, and it
/// starts with the second.
fn combo_colours(ini: &str) -> [Color32; 2] {
    let own: Vec<Color32> = (1..=8).map(|i| format!("Combo{i}")).filter(|k| ini::get(ini, "Colours", k).is_some()).map(|k| rgb(ini, "Colours", &k, Color32::WHITE)).collect();
    let all = if own.is_empty() { vec![Color32::from_rgb(255, 192, 0), Color32::from_rgb(0, 202, 0), Color32::from_rgb(18, 124, 255), Color32::from_rgb(242, 24, 57)] } else { own };
    [all[1 % all.len()], all[2 % all.len()]]
}

/// A number from skin.ini within reason: a stranger's file must not freeze the preview.
fn sane(value: Option<&str>, default: f32) -> f32 {
    value.and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(default, |v| v.clamp(-4096.0, 4096.0))
}

/// `Version` from skin.ini as the game understands it.
fn skin_version(ini: &str) -> f32 {
    match ini::get(ini, "General", "Version") {
        // "latest" and anything newer.
        Some(v) => v.parse().unwrap_or(9.0),
        None if ini.trim().is_empty() => 9.0,
        None => 1.0,
    }
}

/// Digit pictures named in skin.ini: file prefix and how far neighbours overlap.
struct Fonts {
    score: String,
    score_overlap: f32,
    combo: String,
    combo_overlap: f32,
    circle: String,
    circle_overlap: f32,
}

impl Fonts {
    fn new(ini: &str) -> Self {
        let font = |key: &str, default: &str| ini::get(ini, "Fonts", key).unwrap_or(default).replace('\\', "/");
        let overlap = |key: &str, default: f32| sane(ini::get(ini, "Fonts", key), default);
        Fonts {
            score: font("ScorePrefix", "score"),
            score_overlap: overlap("ScoreOverlap", 0.0),
            combo: font("ComboPrefix", "score"),
            combo_overlap: overlap("ComboOverlap", 0.0),
            circle: font("HitCirclePrefix", "default"),
            circle_overlap: overlap("HitCircleOverlap", -2.0),
        }
    }
}

/// Score and accuracy.
fn top_right(s: &mut Scene, f: &Fonts, t: f32) {
    let points = format!("{:08}", (t * 9137.0) as u64 % 100_000_000);
    s.glyphs(&f.score, &points, (WIDE - 8.0, 0.0), (1.0, 0.0), 1.0, f.score_overlap);
    let below = s.native(&format!("{}-0", f.score)).map_or(48.0, |d| d.1) + 6.0;
    s.glyphs(&f.score, "98.76%", (WIDE - 8.0, below), (1.0, 0.0), 0.6, f.score_overlap);
}

/// Health bar, score and combo.
fn hud(s: &mut Scene, f: &Fonts, t: f32) {
    let health = 0.75 + 0.2 * (t * 0.9).sin();
    s.put("scorebar-bg", Align2::LEFT_TOP, 0.0, 0.0, None, WHITE);
    // A skin with a marker uses the newer health bar layout.
    let newer = s.has("scorebar-marker");
    let (x, y) = if newer { (12.0, 12.5) } else { (5.0, 16.0) };
    s.cut("scorebar-colour", x, y, health);
    let (w, h) = s.native("scorebar-colour").unwrap_or((640.0, 16.0));
    let (end, tint) = if newer { ("scorebar-marker", GLOW) } else { ("scorebar-ki", WHITE) };
    s.put(end, Align2::CENTER_CENTER, x + w * health, y + h / 2.0, None, tint);
    top_right(s, f, t);
    s.glyphs(&f.combo, &format!("{}x", (t * 3.0) as u32 % 999), (4.0, 766.0), (0.0, 1.0), 1.28, f.combo_overlap);
}

pub fn show(ui: &mut egui::Ui, skin: &Skin, cache: &mut Cache, ini: &str, view: View) {
    let View { scene, keys, time, backdrop } = view;
    if scene == MANIA {
        const COUNTS: [usize; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 18];
        let mut at = COUNTS.iter().position(|k| k == keys).unwrap_or(3);
        theme::tabs(ui, "mania-keys", &COUNTS.map(|k| format!("{k}K")).each_ref().map(String::as_str), &mut at);
        *keys = COUNTS[at];
    }
    let keys = *keys;
    let avail = ui.available_size() - vec2(0.0, 28.0);
    let k = (avail.x / WIDE).min(avail.y / 768.0).max(0.1);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 768.0 * k), egui::Sense::hover());
    let rect = Rect::from_center_size(area.center(), vec2(WIDE, 768.0) * k);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, Color32::BLACK);
    if let Some((tex, dim)) = backdrop {
        let [w, h] = tex.resolution();
        let size = vec2(w as f32, h as f32);
        let cover = (rect.width() / size.x).max(rect.height() / size.y);
        let light = ((1.0 - dim).clamp(0.0, 1.0) * 255.0) as u8;
        painter.image(tex.id(), Rect::from_center_size(rect.center(), size * cover), theme::WHOLE, Color32::from_gray(light));
    }
    let mut s = Scene::new(painter, rect.min, k, time, skin, cache, ini);
    play(&mut s, scene, keys, backdrop.is_none());
    let missing = std::mem::take(&mut s.missing);
    if !missing.is_empty() {
        ui.colored_label(theme::ASH, trf!("Missing from both the skin and the template: {}", "Нет ни в скине, ни в шаблоне: {}", missing.join(", ")));
    }
}

/// Draws one scene.
fn play(s: &mut Scene, scene: usize, keys: usize, bare: bool) {
    let t = s.time as f32;
    let fonts = Fonts::new(s.ini);
    match scene {
        OSU => osu::show(s, &fonts, t),
        TAIKO => taiko::show(s, &fonts, t),
        CATCH => catch::show(s, &fonts, t),
        MANIA => {
            mania::show(s, keys, t, &fonts.combo, fonts.combo_overlap);
            top_right(s, &fonts, t);
        }
        PAUSE => menu::pause(s),
        RESULTS => results::show(s, &fonts, t, bare),
        SPINNER => spinner::show(s, &fonts, t),
        MENU => menu::main(s, t, bare),
        SONGS => menu::songs(s, t, bare),
        _ => menu::mods(s, t, bare),
    }
}

#[cfg(test)]
impl Cache {
    pub fn in_a_scene(&self, name: &str) -> bool {
        matches!(self.cameras.get(name), Some(Some(_)))
    }
}

/// Where a scene draws an element at one moment, in field units.
#[cfg(test)]
pub fn drawn(painter: &Painter, skin: &Skin, cache: &mut Cache, ini: &str, scene: usize, name: &str, time: f64) -> Vec<Rect> {
    let mut s = Scene::new(painter.with_clip_rect(Rect::NOTHING), Pos2::ZERO, 1.0, time, skin, cache, ini);
    s.seen = Some((name, Vec::new()));
    play(&mut s, scene, 4, true);
    s.seen.map(|f| f.1).unwrap_or_default()
}

/// Keys of the stage shown in a small preview: it uses all three kinds of columns.
const PEEK_KEYS: usize = 7;
/// Moments looked at to learn where an element appears.
const SAMPLES: usize = 24;
const SAMPLE_STEP: f64 = 0.25;
/// A small preview never shows less of the field than this many units across.
const CLOSEST: f32 = 240.0;
/// Appearances this far apart are two different places.
const APART: f32 = 120.0;

/// Which scene has an element and what part of the field to look at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    scene: usize,
    view: Rect,
    /// The moment of the loop at which the element first appears.
    from: f64,
}

/// The first place an element was drawn at, with everything that leads on from it: a digit of the
/// score is also in the combo counter, and a view of both would show neither.
fn place(found: &[Rect]) -> Option<Rect> {
    let mut all = *found.first()?;
    loop {
        let before = all;
        for r in found {
            if all.expand(APART).intersects(*r) {
                all = all.union(*r);
            }
        }
        if all == before {
            return Some(all);
        }
    }
}

/// A 16:9 window of the field around everything in `all`.
fn around(all: Rect) -> Rect {
    let width = (all.width() * 1.6).max(all.height() * 1.6 * 16.0 / 9.0).clamp(CLOSEST, WIDE);
    let size = vec2(width, width * 9.0 / 16.0);
    let fit = |centre: f32, size: f32, field: f32| (centre - size / 2.0).clamp(0.0, (field - size).max(0.0));
    Rect::from_min_size(pos2(fit(all.center().x, size.x, WIDE), fit(all.center().y, size.y, 768.0)), size)
}

/// The scene that draws an element, the one of its mode first. Looked up once until the skin changes.
// shortcut: the first look runs on the UI thread (about 0.2 s cold); spread it over frames if big skins stall.
pub fn camera(painter: &Painter, skin: &Skin, cache: &mut Cache, ini: &str, name: &str, mode: &str) -> Option<Camera> {
    if let Some(known) = cache.cameras.get(name) {
        return *known;
    }
    let found = search(painter, skin, cache, ini, name, mode);
    cache.cameras.insert(name.to_string(), found);
    found
}

fn search(painter: &Painter, skin: &Skin, cache: &mut Cache, ini: &str, name: &str, mode: &str) -> Option<Camera> {
    let painter = painter.with_clip_rect(Rect::NOTHING);
    let own = catalog::MODES.iter().position(|m| *m == mode).filter(|m| *m <= MANIA);
    let others = [OSU, TAIKO, CATCH, MANIA, PAUSE, RESULTS, SPINNER, MENU, SONGS, SONGS + 1];
    for scene in own.into_iter().chain(others.into_iter().filter(|s| Some(*s) != own)) {
        let mut s = Scene::new(painter.clone(), Pos2::ZERO, 1.0, 0.0, skin, cache, ini);
        s.seen = Some((name, Vec::new()));
        let mut from = None;
        for step in 0..SAMPLES {
            (s.time, s.origin) = (step as f64 * SAMPLE_STEP, s.field);
            play(&mut s, scene, PEEK_KEYS, true);
            if from.is_none() && s.seen.as_ref().is_some_and(|f| !f.1.is_empty()) {
                from = Some(s.time);
            }
        }
        let found = s.seen.map(|f| f.1).unwrap_or_default();
        let inside = |r: &Rect| r.intersect(Rect::from_min_size(Pos2::ZERO, vec2(WIDE, 768.0)));
        if let Some(all) = place(&found.iter().map(inside).filter(Rect::is_positive).collect::<Vec<_>>()) {
            return Some(Camera { scene, view: around(all), from: from.unwrap_or(0.0) });
        }
    }
    None
}

/// A small moving picture in `area`: the element in its scene, or on its own when no scene draws it.
/// Returns false when neither the skin nor the template has a picture.
pub fn peek(painter: &Painter, area: Rect, skin: &Skin, cache: &mut Cache, ini: &str, (name, camera): (&str, Option<Camera>), time: f64) -> bool {
    let painter = painter.with_clip_rect(area);
    painter.rect_filled(area, 8.0, Color32::BLACK);
    if let Some(Camera { scene, view, from }) = camera {
        let k = area.width() / view.width();
        let mut s = Scene::new(painter, area.min - view.min.to_vec2() * k, k, from + time, skin, cache, ini);
        play(&mut s, scene, PEEK_KEYS, true);
        return true;
    }
    let mut s = Scene::new(painter, area.min, 1.0, time, skin, cache, ini);
    let Some((texture, factor)) = s.texture(name) else { return false };
    let [w, h] = texture.resolution();
    let size = vec2(w as f32, h as f32) / factor;
    // Small elements are shown larger, but not so much that they turn into blur.
    let shown = size * (area.width() * 0.9 / size.x).min(area.height() * 0.9 / size.y).min(2.0);
    s.painter.image(texture.id(), Rect::from_center_size(area.center(), shown), theme::WHOLE, Color32::WHITE);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_previews_find_their_element() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-peek-{}", std::process::id()));
        let skin = Skin::create(&root, "full", catalog::Template::FULL).unwrap();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mut cache = Cache::default();
            let mut of = |name: &str, mode: &str| camera(ui.painter(), &skin, &mut cache, "", name, mode);
            for (name, mode, scene) in [("hitcircle", "osu!", OSU), ("taikohitcircle", "osu!taiko", TAIKO), ("fruit-pear", "osu!catch", CATCH), ("mania-key1", "osu!mania", MANIA), ("pause-retry", "Interface", PAUSE), ("spinner-approachcircle", "osu!", SPINNER), ("ranking-S", "Interface", RESULTS)] {
                let found = of(name, mode).unwrap_or_else(|| panic!("{name} is in no scene"));
                assert_eq!(found.scene, scene, "{name}");
                let v = found.view;
                assert!((v.width() / v.height() - 16.0 / 9.0).abs() < 0.01 && v.left() >= 0.0 && v.right() <= WIDE + 0.1, "{name}: {v:?}");
            }
            assert_eq!(of("comboburst", "osu!").unwrap().from, 2.0, "the card does not open on an empty field");
            let digit = of("score-0", "Interface").unwrap();
            assert!(digit.view.width() < 700.0, "one place, not the whole field: {digit:?}");
            assert_eq!(of("count3", "Interface"), None, "no scene draws it: shown on its own");
        });
        out.textures_delta.clear();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_frame_is_not_the_start_of_another_run() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-frame-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for i in 0..20 {
            image::RgbaImage::new(2, 2).save(root.join(format!("sliderb{i}.png"))).unwrap();
        }
        let skin = Skin::open(&root).unwrap();
        let ctx = egui::Context::default();
        let mut cache = Cache::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mut s = Scene::new(ui.painter().clone(), Pos2::ZERO, 1.0, 0.5, &skin, &mut cache, "");
            assert_eq!(s.frame("sliderb1"), "sliderb1");
            s.frame("sliderb");
        });
        out.textures_delta.clear();
        assert_eq!(cache.frames["sliderb"].len(), 20);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Each of these settings changes what its scene draws at some moment of the loop.
    #[test]
    fn visual_settings_change_the_picture() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-switches-{}", std::process::id()));
        let skin = Skin::create(&root, "full", catalog::Template::FULL).unwrap();
        // The old spinner has a picture of its own, the trail of loose prints has no cursormiddle.
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut cache = Cache::default();
        let mut drawn = |scene: usize, ini: &str| {
            let mut all = String::new();
            for step in 0..60 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let painter = ui.painter().with_clip_rect(Rect::EVERYTHING);
                    let mut s = Scene::new(painter, Pos2::ZERO, 1.0, step as f64 * 0.21, &skin, &mut cache, ini);
                    play(&mut s, scene, 4, true);
                });
                out.textures_delta.clear();
                all += &format!("{:?}", out.shapes);
            }
            all
        };
        for (scene, section, line) in [
            (OSU, "General", "CursorExpand: 0"),
            (OSU, "General", "CursorRotate: 0"),
            (OSU, "General", "CursorTrailRotate: 0"),
            (OSU, "General", "CursorCentre: 0"),
            (OSU, "General", "SliderBallFlip: 0"),
            (OSU, "Colours", "SliderBall: 255,0,0"),
            (OSU, "Colours", "InputOverlayText: 255,0,0"),
            (OSU, "General", "HitCircleOverlayAboveNumer: 0"),
            (SPINNER, "General", "SpinnerFadePlayfield: 1"),
            (SPINNER, "General", "SpinnerNoBlink: 1"),
            (CATCH, "CatchTheBeat", "HyperDash: 0,255,0"),
            (CATCH, "CatchTheBeat", "HyperDashFruit: 0,255,0"),
            (CATCH, "CatchTheBeat", "HyperDashAfterImage: 0,255,0"),
        ] {
            assert!(drawn(scene, "") != drawn(scene, &format!("[{section}]\n{line}\n")), "{line} changes nothing");
        }
        assert!(drawn(OSU, "") == drawn(OSU, ""), "the same settings draw the same");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Several combo bursts take turns, in another order when asked to.
    #[test]
    fn combo_bursts_take_turns() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-burst-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for i in 0..4 {
            image::RgbaImage::new(10 + i, 10).save(root.join(format!("comboburst-{i}.png"))).unwrap();
        }
        let skin = Skin::open(&root).unwrap();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let order = |ini: &str| {
            let mut cache = Cache::default();
            (0..4).map(|n| {
                let mut shown = None;
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    for i in 0..4 {
                        let painter = ui.painter().with_clip_rect(Rect::EVERYTHING);
                        let mut s = Scene::new(painter, Pos2::ZERO, 1.0, n as f64 * 6.0 + 2.5, &skin, &mut cache, ini);
                        s.seen = Some((["comboburst-0", "comboburst-1", "comboburst-2", "comboburst-3"][i], Vec::new()));
                        play(&mut s, OSU, 4, true);
                        if s.seen.is_some_and(|f| !f.1.is_empty()) {
                            shown = Some(i);
                        }
                    }
                });
                out.textures_delta.clear();
                shown.expect("a burst is on the screen")
            }).collect::<Vec<_>>()
        };
        assert_eq!(order(""), [0, 1, 2, 3]);
        assert_ne!(order("[General]\nComboBurstRandom: 1\n"), [0, 1, 2, 3]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn colours_follow_the_skin() {
        let c = |r, g, b| Color32::from_rgb(r, g, b);
        assert_eq!(combo_colours(""), [c(0, 202, 0), c(18, 124, 255)]);
        assert_eq!(combo_colours("[Colours]\nCombo1: 255,0,0\n"), [c(255, 0, 0); 2]);
        assert_eq!(combo_colours("[Colours]\nCombo1: 1,1,1\nCombo2: 2,2,2\n"), [c(2, 2, 2), c(1, 1, 1)]);
    }

    /// Every scene, at many moments, with a full skin and with an empty one.
    #[test]
    fn all_scenes_draw() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-scenes-{}", std::process::id()));
        std::fs::create_dir_all(root.join("empty")).unwrap();
        let full = Skin::create(&root, "full", catalog::Template::FULL).unwrap();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let picture = ctx.load_texture("back", egui::ColorImage::filled([16, 9], Color32::RED), Default::default());
        for skin in [&full, &Skin::open(root.join("empty")).unwrap()] {
            let mut cache = Cache::default();
            for scene in 0..scenes().len() {
                for (step, mut keys) in [1, 4, 7, 18, 4, 5, 6, 8].into_iter().enumerate() {
                    let hostile = "[General]\nVersion: nan\nAnimationFramerate: 1e-30\n[Fonts]\nScoreOverlap: nan\nHitCircleOverlap: 1e38\n[Mania]\nKeys: 7\nWidthForNoteHeightScale: 100000000000\nColumnWidth: 1e30,-5,nan,inf,0,,x\nHitPosition: inf\nBarlineHeight: 1e20\nColumnStart: -1e30\nNoteBodyStyle: 1\nLightingNWidth: 1e30\nLightFramePerSecond: 1e-30\n";
                    let ini = ["", "[Mania]\nKeys: 4\nNoteBodyStyle: 2\nColour1: 1,2,3,4\n", hostile][step % 3];
                    let mut out = ctx.run_ui(Default::default(), |ui| {
                        let view = View { scene, keys: &mut keys, time: step as f64 * 0.7, backdrop: (step % 2 == 0).then_some((&picture, 0.5)) };
                        show(ui, skin, &mut cache, ini, view);
                    });
                    // Nothing uploads them here.
                    out.textures_delta.clear();
                }
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
