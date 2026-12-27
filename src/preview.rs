//! Animated scenes per mode on a 16:9 field 768 units high, where one SD skin pixel is one unit as in the game.
//! Positions and scales follow osu!stable closely, but it is still an approximation.
mod mania;
mod menu;

use crate::{catalog, skin::{ini_get, mania_section, Skin}, theme};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, TextureHandle};
use std::collections::HashMap;

pub fn scenes() -> [&'static str; 10] {
    ["osu!", "osu!taiko", "osu!catch", "osu!mania", tr!("Pause", "Пауза"), tr!("Results", "Результаты"), tr!("Spinner", "Спиннер"), tr!("Main menu", "Меню"), tr!("Song select", "Песни"), tr!("Mods", "Моды")]
}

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
    ini_get(ini, "General", "AnimationFramerate").and_then(|v| v.parse::<f64>().ok()).filter(|r| *r > 0.0).unwrap_or(frames.max(1) as f64).clamp(1.0, 240.0)
}

/// `Scene::since` for a picture that does not animate at all.
const STILL: f32 = -1.0;

#[derive(Default)]
pub struct Cache {
    textures: HashMap<String, Option<(TextureHandle, f32)>>,
    /// File names making up an element's animation (one entry when static).
    frames: HashMap<String, Vec<String>>,
}

/// Speed of an animation.
#[derive(Clone, Copy)]
enum Rate {
    /// `AnimationFramerate` from skin.ini.
    Skin,
    Fixed(f64),
    /// Hit lighting: all frames within 0.17 s, at most 60 per second.
    Flash,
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
}

impl Scene<'_> {
    fn frame(&mut self, name: &str) -> String {
        if !self.cache.frames.contains_key(name) {
            let skin = self.skin;
            let own = |n: &str| skin.file(n).is_some() || skin.file(&format!("{n}@2x")).is_some();
            let std = |n: &str| catalog::template_of(n).is_some();
            let series = |sep: &str, has: &dyn Fn(&str) -> bool| (0..).map(|i| format!("{name}{sep}{i}")).take_while(|n| has(n)).collect::<Vec<_>>();
            // The skin's own files win over the standard ones; frames win over the static file.
            let found = [series("-", &own), series("", &own), own(name).then(|| name.to_string()).into_iter().collect(), series("-", &std), series("", &std)]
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
        self.skin.file(name).is_some() || self.skin.file(&format!("{name}@2x")).is_some()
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
        let (r, uv) = self.mirrored(r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
        self.painter.image(tex.id(), r, uv, tint);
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

    /// The game takes the middle only from the skin that brings the cursor.
    fn cursor_middle(&mut self, x: f32, y: f32) {
        if self.has("cursormiddle") || !self.has("cursor") {
            self.c("cursormiddle", x, y);
        }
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
        self.painter.add(mesh);
    }

    /// Part `uv` of the picture stretched over a rectangle; swapped `uv` corners mirror it.
    fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, uv: Rect, tint: Color32) {
        let Some((tex, _)) = self.texture(name) else { return };
        let (r, uv) = self.mirrored(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k), uv);
        self.painter.image(tex.id(), r, uv, tint);
    }

    /// Only the left `part` of the picture, the way the health bar drains.
    fn cut(&mut self, name: &str, x: f32, y: f32, part: f32) {
        let (Some((w, h)), Some((tex, _))) = (self.native(name), self.texture(name)) else { return };
        let r = Rect::from_min_size(self.at(x, y), vec2(w * part, h) * self.k);
        self.painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(part, 1.0)), Color32::WHITE);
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
        self.painter.add(mesh);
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
    let Some(v) = ini_get(ini, section, key) else { return default };
    let n: Vec<u8> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    match n[..] {
        [r, g, b, ..] => Color32::from_rgb(r, g, b),
        _ => default,
    }
}

/// The first two circle colours in play. The game has its own only when the skin names none, and it
/// starts with the second.
fn combo_colours(ini: &str) -> [Color32; 2] {
    let own: Vec<Color32> = (1..=8).map(|i| format!("Combo{i}")).filter(|k| ini_get(ini, "Colours", k).is_some()).map(|k| rgb(ini, "Colours", &k, Color32::WHITE)).collect();
    let all = if own.is_empty() { vec![Color32::from_rgb(255, 192, 0), Color32::from_rgb(0, 202, 0), Color32::from_rgb(18, 124, 255), Color32::from_rgb(242, 24, 57)] } else { own };
    [all[1 % all.len()], all[2 % all.len()]]
}

/// A number from skin.ini within reason: a stranger's file must not freeze the preview.
fn sane(value: Option<&str>, default: f32) -> f32 {
    value.and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(default, |v| v.clamp(-4096.0, 4096.0))
}

/// `Version` from skin.ini as the game understands it.
fn skin_version(ini: &str) -> f32 {
    match ini_get(ini, "General", "Version") {
        // "latest" and anything newer.
        Some(v) => v.parse().unwrap_or(9.0),
        None if ini.trim().is_empty() => 9.0,
        None => 1.0,
    }
}

pub fn show(ui: &mut egui::Ui, skin: &Skin, cache: &mut Cache, ini: &str, view: View) {
    let View { scene, keys, time, backdrop } = view;
    if scene == 3 {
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
        painter.image(tex.id(), Rect::from_center_size(rect.center(), size * cover), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_gray(light));
    }
    let mut s = Scene { painter, origin: rect.min, k, time, since: None, rate: Rate::Skin, flip: None, ink: Color32::WHITE, ini, skin, cache, missing: Vec::new() };
    let white = Color32::WHITE;
    let t = time as f32;
    let combo = combo_colours(ini);
    let setting = |section: &str, key: &str| ini_get(ini, section, key);
    let font = |key: &str, default: &str| setting("Fonts", key).unwrap_or(default).replace('\\', "/");
    let number = |key: &str, default: f32| sane(setting("Fonts", key), default);
    let (score, combo_font, digits) = (font("ScorePrefix", "score"), font("ComboPrefix", "score"), font("HitCirclePrefix", "default"));
    let (score_overlap, combo_overlap, digit_overlap) = (number("ScoreOverlap", 0.0), number("ComboOverlap", 0.0), number("HitCircleOverlap", -2.0));
    let points = format!("{:08}", (t * 9137.0) as u64 % 100_000_000);
    // Circle size 4: a circle is about 73 osu!pixels wide, 117 units here, drawn from a 128 px picture.
    const CS: f32 = 0.91;

    let top_right = |s: &mut Scene| {
        s.glyphs(&score, &points, (WIDE - 8.0, 0.0), (1.0, 0.0), 1.0, score_overlap);
        let below = s.native(&format!("{score}-0")).map_or(48.0, |d| d.1) + 4.0;
        s.glyphs(&score, "98.76%", (WIDE - 8.0, below), (1.0, 0.0), 0.6, score_overlap);
    };
    let hud = |s: &mut Scene| {
        let health = 0.75 + 0.2 * (t * 0.9).sin();
        s.put("scorebar-bg", Align2::LEFT_TOP, 0.0, 0.0, None, white);
        // A skin with a marker uses the newer health bar layout.
        let newer = s.has("scorebar-marker");
        let (x, y) = if newer { (12.0, 12.5) } else { (5.0, 16.0) };
        s.cut("scorebar-colour", x, y, health);
        let (w, h) = s.native("scorebar-colour").unwrap_or((640.0, 16.0));
        let (end, tint) = if newer { ("scorebar-marker", GLOW) } else { ("scorebar-ki", white) };
        s.put(end, Align2::CENTER_CENTER, x + w * health, y + h / 2.0, None, tint);
        top_right(s);
        s.glyphs(&combo_font, &format!("{}x", (t * 3.0) as u32 % 999), (4.0, 766.0), (0.0, 1.0), 1.28, combo_overlap);
    };

    match scene {
        0 => {
            hud(&mut s);
            s.origin.x += SIDE * k;
            // Slider: body first, the circles lie on it.
            let (from, to) = (pos2(560.0, 300.0), pos2(820.0, 300.0));
            let border = rgb(ini, "Colours", "SliderBorder", white);
            let body = setting("Colours", "SliderTrackOverride").map_or(combo[0], |_| rgb(ini, "Colours", "SliderTrackOverride", combo[0]));
            for (width, color) in [(112.0, border), (100.0, theme::mix(Color32::BLACK, body, 0.35))] {
                s.painter.line_segment([s.at(from.x, from.y), s.at(to.x, to.y)], egui::Stroke::new(width * s.k, color));
                for end in [from, to] {
                    s.painter.circle_filled(s.at(end.x, end.y), width / 2.0 * s.k, color);
                }
            }
            // Without its own picture a slider end is an ordinary hit circle.
            let end_of = |s: &Scene, name: &'static str| if s.has(name) { [name, if name == "sliderstartcircle" { "sliderstartcircleoverlay" } else { "sliderendcircleoverlay" }] } else { ["hitcircle", "hitcircleoverlay"] };
            for (name, at) in [("sliderstartcircle", from), ("sliderendcircle", to)] {
                let [circle, overlay] = end_of(&s, name);
                s.sprite(circle, Align2::CENTER_CENTER, at.x, at.y, CS, combo[0]);
                s.sprite(overlay, Align2::CENTER_CENTER, at.x, at.y, CS, white);
            }
            s.sprite("sliderscorepoint", Align2::CENTER_CENTER, 690.0, from.y, CS, white);
            // The arrow points back along the slider.
            s.turned("reversearrow", to.x, to.y, CS * (1.0 + 0.2 * (1.0 - (t * 2.0).fract())), std::f32::consts::PI, white);
            let along = 1.0 - ((t * 0.55).rem_euclid(2.0) - 1.0).abs();
            let ball = from.x + (to.x - from.x) * along;
            let tint = if setting("General", "AllowSliderBallTint") == Some("1") { combo[0] } else { white };
            s.sprite("sliderb", Align2::CENTER_CENTER, ball, from.y, CS, tint);
            s.sprite("sliderfollowcircle", Align2::CENTER_CENTER, ball, from.y, CS, white);

            // Follow points lie along the path between the two circles.
            let (a, b) = (pos2(230.0, 250.0), pos2(410.0, 390.0));
            let angle = (b - a).angle();
            for step in [0.42, 0.58] {
                let p = a.lerp(b, step);
                s.turned("followpoint", p.x, p.y, CS, angle, white);
            }
            const BEAT: f32 = 2.4;
            const HIT: f32 = 1.4;
            let above = setting("General", "HitCircleOverlayAboveNumber") != Some("0");
            // The later circle is drawn first, so the earlier one stays on top.
            for (i, at) in [(1, b), (0, a)] {
                let age = (t - i as f32 * 0.6).rem_euclid(BEAT);
                if age < HIT {
                    let fade = (age / 0.4).min(1.0);
                    s.pop("hitcircle", at.x, at.y, CS, fade, combo[i]);
                    if !above {
                        s.pop("hitcircleoverlay", at.x, at.y, CS, fade, white);
                    }
                    s.glyphs(&digits, &format!("{}", i + 1), (at.x, at.y), (0.5, 0.5), CS * 0.8, digit_overlap);
                    if above {
                        s.pop("hitcircleoverlay", at.x, at.y, CS, fade, white);
                    }
                    s.pop("approachcircle", at.x, at.y, CS * (1.0 + 3.0 * (1.0 - age / HIT)), fade, combo[i]);
                } else {
                    let after = age - HIT;
                    s.pop("hitcircle", at.x, at.y, CS * (1.0 + after), 1.0 - after * 5.0, combo[i]);
                    s.burst(["hit300g", "hit300"][i], at.x, at.y, CS, after);
                }
            }
            for (i, name) in ["hit100", "hit50", "hit0"].into_iter().enumerate() {
                s.burst(name, 260.0 + 130.0 * i as f32, 540.0, CS, (t - i as f32 * 0.4).rem_euclid(1.6));
            }

            // Key overlay on the right edge.
            let edge = WIDE - SIDE - 24.0;
            s.turned("inputoverlay-background", edge, 420.0, 1.0, std::f32::consts::FRAC_PI_2, white);
            for i in 0..4 {
                let pressed = i < 2 && (t + i as f32 * 0.6).rem_euclid(1.2) < 0.15;
                s.pop("inputoverlay-key", edge, 349.0 + 47.0 * i as f32, if pressed { 0.85 } else { 1.0 }, 1.0, if pressed { theme::GOLD } else { white });
            }

            let path = |t: f32| (730.0 + 180.0 * (t * 1.3).sin(), 520.0 + 90.0 * (t * 2.1).sin());
            for i in (1..16).rev() {
                let (x, y) = path(t - i as f32 * 0.018);
                s.pop("cursortrail", x, y, 1.0, 1.0 - i as f32 / 16.0, white);
            }
            let (x, y) = path(t);
            let anchor = if setting("General", "CursorCentre") == Some("0") { Align2::LEFT_TOP } else { Align2::CENTER_CENTER };
            s.put("cursor", anchor, x, y, None, white);
            s.cursor_middle(x, y);
        }
        1 => {
            // Sizes and places from osu!: the lane is 200 high, the drum 180 wide, the target in between.
            const NOTE: f32 = 0.742;
            const BIG: f32 = 1.142;
            const TARGET: f32 = 256.0;
            const LANE: f32 = 300.0;
            const SPEED: f32 = 300.0;
            const GAP: f32 = 0.5;
            let red = Color32::from_rgb(235, 69, 44);
            let blue = Color32::from_rgb(67, 142, 172);
            let yellow = Color32::from_rgb(252, 184, 6);
            // Slot, centre or rim, big, result. The roll fills slots 6 to 8.
            const NOTES: [(f32, bool, bool, &str); 7] = [(0.0, true, false, "taiko-hit300"), (1.0, true, false, "taiko-hit300"), (2.0, false, false, "taiko-hit100"), (3.0, true, true, "taiko-hit300k"), (4.5, false, false, "taiko-hit0"), (9.5, false, true, "taiko-hit100k"), (11.0, true, false, "taiko-hit300")];
            const ROLL: (f32, f32) = (6.0 * GAP, 8.0 * GAP);
            const PERIOD: f32 = 12.0 * GAP;
            // Seconds until (or, below zero, since) a moment of the pattern in the passes around now.
            let pass = (t / PERIOD).floor();
            let until = |at: f32| [2.0, 1.0, 0.0, -1.0].map(|n| (pass + n) * PERIOD + at - t);

            // The strip above the lane scrolls; the character stands on the lane in front of it.
            if let Some((w, h)) = s.native("taiko-slider").filter(|d| d.1 > 2.0 && d.0 / d.1 > 0.05) {
                let w = w * 208.0 / h;
                let mut x = -(t * 100.0).rem_euclid(w);
                while x < WIDE {
                    s.put("taiko-slider", Align2::LEFT_TOP, x, 0.0, Some((w, 208.0)), white);
                    x += w;
                }
            }
            s.put("taiko-bar-right", Align2::LEFT_TOP, 180.0, 200.0, Some((WIDE - 180.0, 200.0)), white);
            s.sprite("approachcircle", Align2::CENTER_CENTER, TARGET, LANE, 0.83, white);
            s.sprite("taikobigcircle", Align2::CENTER_CENTER, TARGET, LANE, 0.8, Color32::from_white_alpha(56));

            // The last result, right at the target and gone before the next one.
            for (at, _, big, name) in NOTES {
                for age in until(at * GAP).map(|d| -d) {
                    if (0.0..0.3).contains(&age) {
                        let alpha = if age < 0.12 { age / 0.12 } else { 1.0 - (age - 0.12) / 0.18 };
                        let scale = if age < 0.1 { 0.6 + age * 5.0 } else { 1.1 - ((age - 0.1) * 2.5).min(0.1) };
                        s.since = Some(age);
                        s.pop(name, TARGET, LANE, scale * if big { 1.15 } else { 1.0 }, alpha, white);
                        s.since = None;
                    }
                }
            }

            // Later ones first, so the nearest note is on top.
            let place = |wait: f32| TARGET + wait * SPEED;
            for from in until(ROLL.0) {
                let (x, end) = (place(from), place(from + ROLL.1 - ROLL.0));
                if end < 0.0 || x > WIDE + 100.0 {
                    continue;
                }
                // A roll is a yellow note whose middle is stretched to the end piece.
                let tall = 128.0 * NOTE;
                let cap = s.native("taiko-roll-end").map_or(tall / 2.0, |d| d.0 * tall / d.1.max(1.0));
                s.put("taiko-roll-end", Align2::LEFT_CENTER, end, LANE, Some((cap, tall)), yellow);
                s.put("taiko-roll-middle", Align2::LEFT_CENTER, x, LANE, Some((end - x, tall)), yellow);
                s.sprite("taikohitcircle", Align2::CENTER_CENTER, x, LANE, NOTE, yellow);
                s.sprite("taikohitcircleoverlay", Align2::CENTER_CENTER, x, LANE, NOTE, white);
            }
            let mut flying: Vec<(f32, bool, bool)> = NOTES.iter().flat_map(|n| until(n.0 * GAP).map(|d| (d, n.1, n.2))).filter(|n| n.0 > 0.0 && place(n.0) < WIDE + 100.0).collect();
            flying.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (wait, centre, big) in flying {
                let (circle, overlay, scale) = if big { ("taikobigcircle", "taikobigcircleoverlay", BIG) } else { ("taikohitcircle", "taikohitcircleoverlay", NOTE) };
                s.sprite(circle, Align2::CENTER_CENTER, place(wait), LANE, scale, if centre { red } else { blue });
                s.sprite(overlay, Align2::CENTER_CENTER, place(wait), LANE, scale, white);
            }

            // The drum covers what has passed. Its halves are one picture each, mirrored for the other side.
            s.put("taiko-bar-left", Align2::LEFT_TOP, 0.0, 200.0, None, white);
            let version = skin_version(ini);
            // Before 2.1 the pictures were smaller and set into the drum.
            let ([inner_left, inner_right, inner_y], [outer_left, outer_right, outer_y]) = if version >= 2.1 { ([0.0, 90.0, 0.0], [0.0, 90.0, 0.0]) } else { ([28.8, 86.4, 49.6], [12.8, 84.8, 36.8]) };
            // (seconds since, centre or rim, left, right): sides alternate, big notes use both, a roll taps fast.
            let mut taps: Vec<(f32, bool, bool, bool)> = NOTES.iter().enumerate().flat_map(|(i, n)| until(n.0 * GAP).map(|d| (-d, n.1, n.2 || i % 2 == 0, n.2 || i % 2 == 1))).collect();
            taps.extend((0..8).flat_map(|i| until(ROLL.0 + i as f32 * GAP / 4.0).map(|d| (-d, true, i % 2 == 0, i % 2 == 1))));
            for (age, centre, left, right) in taps {
                if !(0.0..0.15).contains(&age) {
                    continue;
                }
                let tint = white.gamma_multiply(((0.15 - age) / 0.05).min(1.0));
                let (name, x_left, x_right, y, left_mirrored) = if centre { ("taiko-drum-inner", inner_left, inner_right, inner_y, false) } else { ("taiko-drum-outer", outer_left, outer_right, outer_y, true) };
                let Some((w, h)) = s.native(name) else { continue };
                for (on, x, mirrored) in [(left, x_left, left_mirrored), (right, x_right, !left_mirrored)] {
                    if on {
                        let uv = if mirrored { Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)) };
                        s.piece(name, x, 200.0 + y, w, h, uv, tint);
                    }
                }
            }
            // Whatever the size of its picture, the character fits above the lane.
            let fit = s.native("pippidonidle").map_or(1.0, |d| (200.0 / d.1).min(1.0));
            s.sprite("pippidonidle", Align2::LEFT_BOTTOM, 0.0, 200.0, fit, white);
            top_right(&mut s);
        }
        2 => {
            hud(&mut s);
            s.origin.x += SIDE * k;
            // Circle size 4 again. Fruit falls from above the screen to the plate at 340 of 384.
            const PLATE: f32 = 659.0;
            const START: f32 = -45.0;
            const FALL: f32 = 1.1;
            const EVERY: f32 = 0.42;
            const FRUIT: [(&str, f32); 8] = [("pear", 1.0), ("drop", 0.8), ("grapes", 1.0), ("drop", 0.8), ("apple", 1.0), ("orange", 1.0), ("drop", 0.8), ("bananas", 0.6)];
            let spot = |n: f32| 512.0 + 290.0 * (n * 0.8).sin();
            let now = (t / EVERY).floor();
            for ahead in (1..=(FALL / EVERY) as i32 + 1).rev() {
                let n = now + ahead as f32;
                let y = PLATE - (n * EVERY - t) / FALL * (PLATE - START);
                let (fruit, size) = FRUIT[(n as usize) % FRUIT.len()];
                // Fruit is slightly tilted, droplets keep turning.
                let angle = if fruit == "drop" { t * 6.0 } else { (n * 2.4).sin() * 0.35 };
                s.turned(&format!("fruit-{fruit}"), spot(n), y, CS * size, angle, combo[(n as usize / 4) % 2]);
                s.turned(&format!("fruit-{fruit}-overlay"), spot(n), y, CS * size, angle, white);
            }
            // The catcher runs from one catch to the next. Its plate is 16 px below the top of the picture.
            let step = ((t / EVERY - now) * 1.3).min(1.0);
            let x = spot(now) + (spot(now + 1.0) - spot(now)) * step * step * (3.0 - 2.0 * step);
            const CATCHER: f32 = 0.638;
            s.sprite("fruit-catcher-idle", Align2::CENTER_TOP, x, PLATE - 16.0 * CATCHER, CATCHER, white);
        }
        3 => {
            mania::show(&mut s, keys, t, &combo_font, combo_overlap);
            top_right(&mut s);
        }
        4 => {
            if let Some((w, h)) = s.native("pause-overlay") {
                s.sprite("pause-overlay", Align2::CENTER_CENTER, MID, 384.0, (WIDE / w).max(768.0 / h), white);
            }
            for (i, name) in ["pause-continue", "pause-retry", "pause-back"].into_iter().enumerate() {
                s.c(name, MID, 224.0 + 160.0 * i as f32);
            }
        }
        5 => {
            // Without a beatmap picture the menu background is there. A skin may well have none.
            if let Some((w, h)) = s.native("menu-background").filter(|_| backdrop.is_none()) {
                let cover = (WIDE / w).max(768.0 / h);
                s.sprite("menu-background", Align2::CENTER_CENTER, MID, 384.0, cover, Color32::from_gray(90));
            }
            s.put("ranking-panel", Align2::LEFT_TOP, 0.0, 102.0, None, white);
            s.put("ranking-title", Align2::RIGHT_TOP, WIDE - 32.0, 0.0, None, white);
            s.glyphs(&score, "01234567", (352.0, 148.0), (0.5, 0.5), 1.3, score_overlap);
            for (i, name) in ["hit300", "hit100", "hit50", "hit300g", "hit100k", "hit0"].into_iter().enumerate() {
                let (x, y) = (if i < 3 { 64.0 } else { 384.0 }, 256.0 + 96.0 * (i % 3) as f32);
                s.since = Some(STILL);
                s.pop(name, x, y, 0.5, 1.0, white);
                s.since = None;
                s.glyphs(&score, "128x", (x + 64.0, y), (0.0, 0.5), 1.1, score_overlap);
            }
            s.put("ranking-maxcombo", Align2::LEFT_TOP, 8.0, 500.0, None, white);
            s.put("ranking-accuracy", Align2::LEFT_TOP, 291.0, 500.0, None, white);
            s.glyphs(&score, "727x", (24.0, 548.0), (0.0, 0.0), 1.1, score_overlap);
            s.glyphs(&score, "98.76%", (310.0, 548.0), (0.0, 0.0), 1.1, score_overlap);
            s.put("ranking-graph", Align2::LEFT_TOP, 256.0, 608.0, None, white);
            let age = t.rem_euclid(4.0);
            s.pop("ranking-S", WIDE - 192.0, 320.0, 1.0 + (0.5 - age).max(0.0), age * 3.0, white);
            for (i, m) in ["hidden", "hardrock"].into_iter().enumerate() {
                s.c(&format!("selection-mod-{m}"), WIDE - 64.0 - 48.0 * i as f32, 540.0);
            }
        }
        7 => menu::main(&mut s, t, backdrop.is_none()),
        8 => menu::songs(&mut s, t, backdrop.is_none()),
        9 => menu::mods(&mut s, t, backdrop.is_none()),
        _ => {
            // Numbers from osu!stable, given for a 480 high screen there.
            const CENTRE: f32 = 248.0 * 1.6;
            let now = t.rem_euclid(4.5);
            let progress = (now / 3.0).min(1.0);
            let turn = now * 9.0;
            hud(&mut s);
            if s.has("spinner-background") {
                // The old look: one disc and a meter filling up from the bottom in ten bars.
                let tint = rgb(ini, "Colours", "SpinnerBackground", Color32::from_rgb(100, 100, 100));
                s.turned("spinner-background", MID, CENTRE, 1.0, 0.0, tint);
                s.turned("spinner-circle", MID, CENTRE, 1.0, turn, white);
                if let Some((w, h)) = s.native("spinner-metre") {
                    let hidden = 1.0 - (progress * 10.0).floor() / 10.0;
                    s.piece("spinner-metre", SIDE, 29.0 * 1.6 + h * hidden, w, h * (1.0 - hidden), Rect::from_min_max(pos2(0.0, hidden), pos2(1.0, 1.0)), white);
                }
            } else {
                // The new look: discs at different speeds that grow while the middle turns red.
                let size = 0.8 + 0.2 * (1.0 - (1.0 - progress).powi(2));
                s.turned("spinner-glow", MID, CENTRE, size, 0.0, {
                    let [r, g, b] = [3.0, 151.0, 255.0].map(|c: f32| (c * progress) as u8);
                    Color32::from_rgba_premultiplied(r, g, b, 0)
                });
                s.turned("spinner-bottom", MID, CENTRE, size, turn / 6.0, white);
                s.turned("spinner-top", MID, CENTRE, size, turn / 2.0, white);
                s.turned("spinner-middle2", MID, CENTRE, size, turn, white);
                s.turned("spinner-middle", MID, CENTRE, size, 0.0, theme::mix(white, Color32::RED, now / 4.5));
            }
            s.turned("spinner-approachcircle", MID, CENTRE, 1.86 - 1.76 * now / 4.5, 0.0, white);
            s.pop("spinner-spin", MID, 364.0 * 1.6, 1.0, (1.4 - now) * 3.0, white);
            if progress >= 1.0 {
                s.pop("spinner-clear", MID, 144.0 * 1.6, 1.0, (now - 3.0) * 4.0, white);
            }
            s.put("spinner-rpm", Align2::LEFT_TOP, MID - 87.0 * 1.6, 445.0 * 1.6, None, white);
            s.glyphs(&score, &format!("{}", (now * 160.0).min(477.0) as u32), (MID + 80.0 * 1.6, 448.0 * 1.6), (1.0, 0.0), 0.9, score_overlap);
        }
    }
    let missing = std::mem::take(&mut s.missing);
    if !missing.is_empty() {
        ui.colored_label(theme::ASH, trf!("Missing from both the skin and the template: {}", "Нет ни в скине, ни в шаблоне: {}", missing.join(", ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
