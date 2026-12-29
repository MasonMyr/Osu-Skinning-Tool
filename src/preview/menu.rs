//! Screens outside of play: main menu, song select and mod select. Anchors come from the osu! wiki;
//! what the game draws itself and a skin cannot change is only hinted at.
use super::*;

/// Song panels: not yet played, other difficulties of the chosen song, the chosen one.
const FRESH: Color32 = Color32::from_rgb(235, 73, 153);
const SIBLING: Color32 = Color32::from_rgb(0, 150, 236);
const PLAYED: Color32 = Color32::from_rgb(233, 104, 0);
const SHADE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 190);

impl Scene<'_> {
    fn write(&self, text: &str, x: f32, y: f32, size: f32, color: Color32) {
        self.painter.text(self.at(x, y), Align2::LEFT_CENTER, text, FontId::proportional(size * self.k), color);
    }

    /// Covers the screen without distortion.
    pub(super) fn cover(&mut self, name: &str, tint: Color32) {
        if let Some((w, h)) = self.native(name) {
            self.sprite(name, Align2::CENTER_CENTER, MID, 384.0, (WIDE / w).max(768.0 / h), tint);
        }
    }

    /// The bar behind dialog buttons: fixed ends and a stretched middle, all tinted.
    fn button(&mut self, text: &str, y: f32, width: f32, tint: Color32) {
        let from = MID - width / 2.0;
        match (self.native("button-left"), self.native("button-middle"), self.native("button-right")) {
            (Some((l, h)), Some(_), Some((r, _))) => {
                self.put("button-left", Align2::LEFT_CENTER, from, y, None, tint);
                self.put("button-middle", Align2::LEFT_CENTER, from + l, y, Some((width - l - r, h)), tint);
                self.put("button-right", Align2::RIGHT_CENTER, from + width, y, None, tint);
            }
            _ => self.fill(from, y - 34.0, width, 68.0, tint),
        }
        self.painter.text(self.at(MID, y), Align2::CENTER_CENTER, text, FontId::proportional(24.0 * self.k), Color32::WHITE);
    }

    /// The cursor on its way along `path`, clicking now and then, with its trail.
    pub(super) fn cursor_at(&mut self, path: impl Fn(f32) -> (f32, f32), t: f32) {
        let ini = self.ini;
        let on = |key: &str| ini::get(ini, "General", key) != Some("0");
        // One turn in ten seconds.
        let spin = if on("CursorRotate") { t / 10.0 * std::f32::consts::TAU } else { 0.0 };
        let trail = if on("CursorTrailRotate") { spin } else { 0.0 };
        let centred = on("CursorCentre");
        // With a cursormiddle the trail is one long glowing line, without it a few separate prints.
        if self.has("cursormiddle") || !self.has("cursor") {
            let gap = (self.native("cursortrail").map_or(20.0, |d| d.0) / 2.5).max(2.0);
            let mut last = path(t);
            for i in 1..100 {
                let age = i as f32 * 0.005;
                let (x, y) = path(t - age);
                if (x - last.0).hypot(y - last.1) >= gap {
                    self.stamp("cursortrail", (x, y), 1.0, trail, centred, GLOW.gamma_multiply(1.0 - age / 0.5));
                    last = (x, y);
                }
            }
        } else {
            for i in (1..9).rev() {
                let age = i as f32 / 60.0;
                self.stamp("cursortrail", path(t - age), 1.0, trail, centred, WHITE.gamma_multiply(1.0 - age / 0.15));
            }
        }
        // A click grows the cursor to 1.3 of its size and back, a tenth of a second each way.
        let click = t.rem_euclid(1.1);
        let pressed = (click / 0.1).min((0.3 - click) / 0.1).clamp(0.0, 1.0);
        let scale = if on("CursorExpand") { 1.0 + 0.3 * pressed } else { 1.0 };
        let at = path(t);
        self.stamp("cursor", at, scale, spin, centred, WHITE);
        // The game takes the middle only from the skin that brings the cursor.
        if self.has("cursormiddle") || !self.has("cursor") {
            self.stamp("cursormiddle", at, 1.0, 0.0, centred, WHITE);
        }
    }
}

/// The pause screen.
pub(super) fn pause(s: &mut Scene) {
    // At its own size in the middle: on a wide screen the sides stay uncovered.
    s.c("pause-overlay", MID, 384.0);
    for (i, name) in ["pause-continue", "pause-retry", "pause-back"].into_iter().enumerate() {
        s.c(name, MID, 224.0 + 176.0 * i as f32);
    }
}

pub(super) fn main(s: &mut Scene, t: f32, own_back: bool) {
    let white = Color32::WHITE;
    if own_back {
        s.cover("menu-background", white);
    }
    s.fill(0.0, 0.0, WIDE, 86.0, Color32::from_black_alpha(110));
    s.fill(0.0, 682.0, WIDE, 86.0, Color32::from_black_alpha(110));
    if s.native("menu-snow").is_some() {
        for i in 0..36 {
            let seed = i as f32 * 12.9898;
            let x = (seed.sin() * 43758.547).rem_euclid(1.0) * WIDE + 24.0 * (t * 0.7 + seed).sin();
            let y = (t * (40.0 + (i % 5) as f32 * 14.0) + (seed.cos() * 24634.635).rem_euclid(1.0) * 820.0).rem_euclid(820.0) - 26.0;
            s.pop("menu-snow", x, y, 0.5 + (i % 4) as f32 * 0.15, 1.0, GLOW);
        }
    }
    // MenuGlow colours the spectrum around the logo; the logo itself is not skinnable.
    let glow = rgb(s.ini, "Colours", "MenuGlow", Color32::from_rgb(0, 78, 155));
    let centre = s.at(MID, 384.0);
    for i in 0..90 {
        let a = i as f32 / 90.0 * std::f32::consts::TAU;
        let level = (0.5 + 0.5 * (a * 5.0 + t * 3.1).sin()) * (0.6 + 0.4 * (a * 3.0 - t * 4.3).cos());
        let dir = vec2(a.cos(), a.sin()) * s.k;
        s.painter.line_segment([centre + dir * 196.0, centre + dir * (204.0 + 90.0 * level)], egui::Stroke::new(9.0 * s.k, glow.gamma_multiply(0.75)));
    }
    s.painter.circle(centre, 194.0 * s.k, theme::GRAPHITE, egui::Stroke::new(12.0 * s.k, white));
    s.painter.text(centre, Align2::CENTER_CENTER, tr!("game logo", "логотип игры"), FontId::proportional(26.0 * s.k), theme::ASH);
    // Shown when the client starts: unfolds, then fades.
    let age = t.rem_euclid(7.0);
    if age < 2.4 && s.native("welcome_text").is_some_and(|d| d.0 > 2.0) {
        let (w, h) = s.native("welcome_text").unwrap_or_default();
        let open = (age / 0.4).min(1.0);
        s.put("welcome_text", Align2::CENTER_CENTER, MID, 384.0, Some((w * (0.9 + 0.1 * age / 2.4), h * open)), white.gamma_multiply(((2.4 - age) / 0.6).min(1.0)));
    }
    s.cursor_at(|t| (MID + 420.0 * (t * 0.7).sin(), 440.0 + 180.0 * (t * 1.1).cos()), t);
}

pub(super) fn songs(s: &mut Scene, t: f32, own_back: bool) {
    let white = Color32::WHITE;
    if own_back {
        s.cover("menu-background", white);
    }
    // The mode icon flashes with the beat behind everything, small stars drift to the left.
    if s.native("mode-osu").is_some() {
        s.pop("mode-osu", MID, 384.0, 1.0, 0.25 + 0.5 * (1.0 - (t * 2.0).fract()), GLOW);
    }
    if s.native("star2").is_some_and(|d| d.0 > 2.0) {
        for i in 0..24 {
            let seed = i as f32 * 78.233;
            let x = WIDE + 30.0 - (t * (120.0 + (i % 6) as f32 * 40.0) + (seed.sin() * 9631.7).rem_euclid(1.0) * 1430.0).rem_euclid(1430.0);
            // They stream along the chosen panel.
            s.pop("star2", x, 307.0 + (seed.cos() * 1733.1).rem_euclid(1.0) * 120.0, 0.6, 0.5, GLOW);
        }
    }

    // Local scores reuse the panel picture at a smaller scale.
    for (i, (name, points)) in [("Player", "9,182,440"), ("Rival", "8,730,115"), ("Friend", "7,904,662"), ("Guest", "5,310,087")].into_iter().enumerate() {
        let y = 246.0 + 62.0 * i as f32;
        s.sprite("menu-button-background", Align2::LEFT_CENTER, 6.0, y, 0.56, Color32::from_rgba_premultiplied(0, 0, 0, 150));
        s.pop(["ranking-S-small", "ranking-A-small", "ranking-B-small", "ranking-C-small"][i], 34.0, y, 1.0, 1.0, white);
        s.write(name, 62.0, y - 11.0, 18.0, white);
        s.write(&format!("{points} · {}x", 727 - i * 116), 62.0, y + 12.0, 14.0, theme::PEARL);
    }

    // The song list: the chosen difficulty sticks out, the rest curves away from it.
    let active = rgb(s.ini, "Colours", "SongSelectActiveText", Color32::BLACK);
    let idle = rgb(s.ini, "Colours", "SongSelectInactiveText", white);
    let songs = [("Night Train", "Paper Lanterns", "Hard", 3.8, PLAYED), ("Tidepool", "Glass Harbour", "Easy", 1.6, SIBLING), ("Tidepool", "Glass Harbour", "Normal", 2.4, SIBLING), ("Tidepool", "Glass Harbour", "Insane", 5.3, white), ("Tidepool", "Glass Harbour", "Extra", 6.2, SIBLING), ("Low Orbit", "Kite Season", "Hyper", 4.5, FRESH), ("Marmalade", "Sunday Tram", "Hard", 3.1, FRESH), ("Echo Park", "Nine Rivers", "Insane", 5.0, PLAYED)];
    for (i, (title, artist, level, stars, tint)) in songs.into_iter().enumerate() {
        let away = i as f32 - 3.0;
        let chosen = i == 3;
        // Other songs stand further right than the difficulties of the chosen one.
        let (x, y) = (748.0 + 14.0 * away.abs() + if tint == white || tint == SIBLING { 0.0 } else { 70.0 }, 367.0 + 95.0 * away);
        s.put("menu-button-background", Align2::LEFT_CENTER, x, y, None, if chosen { white } else { tint.gamma_multiply(0.92) });
        let ink = if chosen { active } else { idle };
        s.pop(["ranking-A-small", "ranking-X-small", "ranking-S-small", "ranking-SH-small", "ranking-B-small", "", "", "ranking-C-small"][i], x + 38.0, y, 1.0, if tint == FRESH { 0.0 } else { 1.0 }, white);
        s.write(title, x + 70.0, y - 26.0, 24.0, ink);
        s.write(&format!("{artist} // OST"), x + 70.0, y - 6.0, 15.0, ink);
        s.write(level, x + 70.0, y + 11.0, 16.0, ink);
        if s.native("star").is_some() {
            for n in 0..stars as usize + 1 {
                let part = (stars - n as f32).min(1.0);
                // The last star shrinks to its fraction.
                let size = 0.35 * if part < 1.0 { 0.4 + 0.6 * part } else { 1.0 };
                s.pop("star", x + 156.0 + 54.0 * n as f32, y + 29.0, size, 1.0, ink);
            }
        }
    }

    // The header: its last column is repeated up to the edge. Without a picture the game has its own.
    match s.native("songselect-top") {
        Some((w, h)) => {
            if w < WIDE {
                s.piece("songselect-top", (w, 0.0, WIDE - w, h), Rect::from_min_max(pos2(0.995, 0.0), pos2(1.0, 1.0)), white);
            }
            s.put("songselect-top", Align2::LEFT_TOP, 0.0, 0.0, None, white);
        }
        None => s.fill(0.0, 0.0, WIDE, 96.0, SHADE),
    }
    s.write("Glass Harbour - Tidepool [Insane]", 40.0, 20.0, 26.0, white);
    s.write(tr!("Mapped by OST", "Автор карты: OST"), 40.0, 44.0, 16.0, white);
    s.write("Length: 03:12  BPM: 174  Objects: 812", 8.0, 68.0, 16.0, white);
    s.write("CS:4 AR:9 OD:8 HP:6 Stars:5.3", 8.0, 90.0, 13.0, white);
    for (i, text) in tr!(["Collections", "Recent", "By artist", "By difficulty", "No grouping"], ["Коллекции", "Недавние", "По авторам", "По сложности", "Без групп"]).into_iter().enumerate() {
        let (x, chosen) = (WIDE - 631.0 + 118.5 * i as f32, i == 4);
        let tint = if chosen { white } else { Color32::from_rgb(198, 40, 87) };
        if s.native("selection-tab").is_some() {
            s.put("selection-tab", Align2::LEFT_TOP, x, 53.0, None, tint);
        } else {
            s.fill(x, 53.0, 116.0, 24.0, tint);
        }
        s.painter.text(s.at(x + 69.0, 66.0), Align2::CENTER_CENTER, text, FontId::proportional(13.0 * s.k), if chosen { Color32::BLACK } else { white });
    }

    // The footer is stretched over the whole width and keeps its height.
    match s.native("songselect-bottom") {
        Some((_, h)) => {
            s.put("songselect-bottom", Align2::LEFT_BOTTOM, 0.0, 768.0, Some((WIDE, h)), white);
        }
        None => s.fill(0.0, 680.0, WIDE, 88.0, SHADE),
    }
    let old = skin_version(s.ini) < 2.0;
    // Buttons stand on the bottom edge; before 2.0 they hung from a line 87 px above it.
    let (anchor, y) = if old { (Align2::LEFT_TOP, 681.0) } else { (Align2::LEFT_BOTTOM, 768.0) };
    let hovered = (t / 0.9) as usize % 6;
    let mut x = 224.0;
    for (i, (name, step)) in [("selection-mode", 92.0), ("selection-mods", 77.0), ("selection-random", 77.0), ("selection-options", 77.0)].into_iter().enumerate() {
        s.put(name, anchor, x, y, None, white);
        let over = format!("{name}-over");
        if hovered == i && s.native(&over).is_some() {
            s.put(&over, anchor, x, y, None, white);
        }
        x += step;
    }
    if s.native("mode-osu-small").is_some() {
        s.put("mode-osu-small", Align2::CENTER_CENTER, 270.0, 712.0, None, GLOW);
    }
    back(s);
    s.cursor_at(|t| (900.0 + 200.0 * (t * 0.8).sin(), 420.0 + 150.0 * (t * 1.3).cos()), t);
}

fn back(s: &mut Scene) {
    if s.native("menu-back").is_some() {
        s.put("menu-back", Align2::LEFT_BOTTOM, 0.0, 768.0, None, Color32::WHITE);
    } else {
        s.fill(0.0, 706.0, 150.0, 48.0, Color32::from_rgb(238, 51, 153));
        s.write(tr!("back", "назад"), 60.0, 730.0, 20.0, Color32::WHITE);
    }
}

pub(super) fn mods(s: &mut Scene, t: f32, own_back: bool) {
    if own_back {
        s.cover("menu-background", Color32::WHITE);
    }
    s.fill(0.0, 0.0, WIDE, 768.0, Color32::from_black_alpha(215));
    s.write(tr!("Mod select", "Выбор модов"), 60.0, 80.0, 34.0, Color32::WHITE);
    let rows: [(&str, &[&str]); 3] = [
        (tr!("Reduction", "Облегчение"), &["easy", "nofail", "halftime"]),
        (tr!("Increase", "Усложнение"), &["hardrock", "suddendeath", "doubletime", "hidden", "flashlight"]),
        (tr!("Special", "Особые"), &["relax", "relax2", "spunout", "autoplay", "scorev2"]),
    ];
    let mut n = 0;
    let picked = (t / 0.8) as usize % 13;
    for (r, (label, names)) in rows.into_iter().enumerate() {
        let y = 220.0 + 96.0 * r as f32;
        s.write(label, 37.0, y, 30.0, theme::PEARL);
        for (i, name) in names.iter().enumerate() {
            // A chosen mod grows and tilts.
            let on = n == picked || matches!(*name, "hidden" | "doubletime");
            s.turned(&format!("selection-mod-{name}"), 384.0 + 105.5 * i as f32, y, if on { 1.25 } else { 1.0 }, if on { 0.1 } else { 0.0 }, Color32::WHITE);
            n += 1;
        }
    }
    s.button(tr!("1. Reset all mods", "1. Сбросить все моды"), 541.0, 736.0, Color32::from_rgb(230, 80, 30));
    s.button(tr!("2. Close", "2. Закрыть"), 621.0, 736.0, Color32::from_rgb(120, 120, 130));
    s.cursor_at(|t| (800.0 + 180.0 * (t * 0.9).sin(), 420.0 + 140.0 * (t * 1.2).cos()), t);
}
