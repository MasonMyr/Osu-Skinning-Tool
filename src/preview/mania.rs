//! The osu!mania stage. Order of layers, sizes and timings follow osu!'s legacy skin code:
//! skin.ini counts on a 480 high screen, pictures on a 768 high one.
use super::*;

/// Seconds between rows of the pattern, rows in it, and how fast notes fall.
const GAP: f32 = 0.26;
const ROWS: usize = 16;
const PERIOD: f32 = GAP * ROWS as f32;
const SPEED: f32 = 620.0;
/// Results shown one after another, mostly good ones.
const RESULTS: [(&str, &str); 8] = [("Hit300g", "mania-hit300g"), ("Hit300", "mania-hit300"), ("Hit300g", "mania-hit300g"), ("Hit200", "mania-hit200"), ("Hit300", "mania-hit300"), ("Hit100", "mania-hit100"), ("Hit50", "mania-hit50"), ("Hit0", "mania-hit0")];

struct Note {
    column: usize,
    at: f32,
    /// Same as `at` for a plain note.
    end: f32,
}

/// Every column gets notes, some of them long, and none overlap.
fn pattern(keys: usize) -> Vec<Note> {
    // A step without a common divisor visits every column.
    let divides = |step: usize| (2..=step).any(|d| step.is_multiple_of(d) && keys.is_multiple_of(d));
    let step = [3, 5, 7].into_iter().find(|s| *s < keys.max(4) && !divides(*s)).unwrap_or(1);
    let mut notes: Vec<Note> = Vec::new();
    for row in 0..ROWS {
        let at = row as f32 * GAP;
        let count = 1 + keys / 6 + usize::from(row % 4 == 0 && (4..6).contains(&keys));
        let columns = (0..count).map(|i| (row * step + i * keys / count) % keys);
        let long = row % 5 == 2 && row + 4 < ROWS;
        for column in columns {
            if notes.iter().all(|n| n.column != column || n.end + GAP * 0.9 < at) {
                notes.push(Note { column, at, end: if long { at + GAP * 3.4 } else { at } });
            }
        }
    }
    notes
}

/// Which default picture a column uses: they alternate from both edges, an odd middle one is special.
/// `SpecialStyle` makes the outer column of an even stage special instead.
pub(super) fn column_kind(column: usize, keys: usize, special: u8) -> &'static str {
    let edge = match special {
        1 if keys.is_multiple_of(2) && keys > 4 => Some(0),
        2 if keys.is_multiple_of(2) && keys > 4 => Some(keys - 1),
        _ => None,
    };
    if edge == Some(column) || keys % 2 == 1 && column == keys / 2 {
        "S"
    } else if column.min(keys - 1 - column).is_multiple_of(2) {
        "1"
    } else {
        "2"
    }
}

/// The first of these pictures the skin has, else the first the standard skin has.
fn pick(skin: &Skin, names: &[String]) -> String {
    let own = |n: &&String| skin.has(n) || skin.has(&format!("{n}-0"));
    let std = |n: &&String| catalog::template_of(n).is_some() || catalog::template_of(&format!("{n}-0")).is_some();
    names.iter().find(own).or_else(|| names.iter().find(std)).unwrap_or(&names[0]).clone()
}

struct Config<'a> {
    section: &'a str,
}

impl Config<'_> {
    fn raw(&self, key: &str) -> Option<&str> {
        ini::get(self.section, "Mania", key).filter(|v| !v.is_empty())
    }

    fn number(&self, key: &str, default: f32) -> f32 {
        sane(self.raw(key), default)
    }

    /// One entry of a list; like the game, a broken entry counts as zero and a missing one as the default.
    fn entry(&self, key: &str, i: usize, default: f32) -> f32 {
        self.raw(key).and_then(|v| v.split(',').nth(i)).map_or(default, |v| sane(Some(v.trim()), 0.0))
    }

    fn on(&self, key: &str, default: bool) -> bool {
        self.raw(key).map_or(default, |v| v == "1")
    }

    /// A picture named in skin.ini wins over the default one.
    fn image(&self, key: &str, default: &str) -> String {
        self.raw(key).map_or(default.to_string(), |v| v.replace('\\', "/"))
    }

    fn colour(&self, key: &str, default: [u8; 4]) -> [u8; 4] {
        let n: Vec<u8> = self.raw(key).into_iter().flat_map(|v| v.split(',')).filter_map(|p| p.trim().parse().ok()).collect();
        match n[..] {
            [r, g, b] => [r, g, b, 255],
            // The game reads zero alpha as a forgotten one.
            [r, g, b, a, ..] => [r, g, b, if a == 0 { 255 } else { a }],
            _ => default,
        }
    }

    /// For flat areas the game applies the alpha twice.
    fn area(&self, key: &str, default: [u8; 4]) -> Color32 {
        let [r, g, b, a] = self.colour(key, default);
        Color32::from_rgba_unmultiplied(r, g, b, (a as u16 * a as u16 / 255) as u8)
    }
}

/// A column with its place on the screen.
struct Column {
    x: f32,
    w: f32,
    kind: &'static str,
    /// Being pressed now, or seconds since the release.
    released: f32,
}

pub(super) fn show(s: &mut Scene, keys: usize, t: f32, combo_font: &str, combo_overlap: f32) {
    let section = ini::mania_section(s.ini, keys);
    let c = Config { section: &section };
    let version = skin_version(s.ini);
    let white = Color32::WHITE;

    // Ten keys and more are two stages unless the skin says otherwise.
    let split = keys > 1 && c.on("SplitStages", keys >= 10);
    let per_stage = if split { keys.div_ceil(2) } else { keys };
    let special = c.number("SpecialStyle", 0.0) as u8;
    let mut widths: Vec<f32> = (0..keys).map(|i| c.entry("ColumnWidth", i, 30.0) * 1.6).collect();
    let mut gaps: Vec<f32> = (0..keys).map(|i| match i + 1 {
        next if next == keys => 0.0,
        next if split && next == per_stage => c.number("StageSeparation", 40.0) * 1.6,
        _ => c.entry("ColumnSpacing", i, 0.0) * 1.6,
    }).collect();
    let total = |w: &[f32], g: &[f32]| w.iter().sum::<f32>() + g.iter().sum::<f32>();
    // Very wide stages are shrunk to stay on the screen.
    let fit = ((WIDE - 160.0) / total(&widths, &gaps).max(1.0)).min(1.0);
    widths.iter_mut().chain(gaps.iter_mut()).for_each(|v| *v *= fit);
    let left = (c.number("ColumnStart", 136.0) * 1.6).min(WIDE - 80.0 - total(&widths, &gaps)).max(80.0);
    let narrowest = widths.iter().copied().fold(f32::MAX, f32::min).max(1.0);
    // Notes of all columns share one height, set by the narrowest column.
    let note_width = match c.number("WidthForNoteHeightScale", 0.0) {
        v if v > 0.0 => v * 1.6 * fit,
        _ => narrowest,
    };
    let hit = c.number("HitPosition", 402.0).clamp(240.0, 480.0) * 1.6;

    let notes = pattern(keys);
    let pass = (t / PERIOD).floor();
    // Every note around now, in seconds until its start and its end.
    let near: Vec<(usize, f32, f32)> = notes.iter().flat_map(|n| [1.0, 0.0, -1.0].map(|p| { let base = (pass + p) * PERIOD - t; (n.column, base + n.at, base + n.end) })).collect();
    let mut columns: Vec<Column> = Vec::new();
    let mut x = left;
    for i in 0..keys {
        let released = near.iter().filter(|n| n.0 == i && n.1 <= 0.0).map(|n| if n.2 > n.1 { -n.2 } else { -n.1 - 0.08 }).fold(f32::MAX, f32::min).max(0.0);
        columns.push(Column { x, w: widths[i], kind: column_kind(i % per_stage, per_stage.min(keys), special), released });
        x += widths[i] + gaps[i];
    }

    // An upside down stage is mirrored; keys and notes may ask to keep their pictures upright.
    let down = !c.on("UpsideDown", false);
    let mirror = |upright: bool| if down { None } else { Some(!upright) };
    let height = |s: &mut Scene, name: &str| s.native(name).map_or(note_width / 2.0, |d| d.1 * note_width / d.0.max(1.0));

    for (n, stage) in columns.chunks(per_stage).enumerate() {
        let first = n * per_stage;
        let (from, to) = (stage[0].x, stage[stage.len() - 1].x + stage[stage.len() - 1].w);
        let (wide, centre) = (to - from, (from + to) / 2.0);
        s.flip = mirror(false);

        // Borders are stretched to the screen height and keep their width.
        for (key, default, anchor, x) in [("StageLeft", "mania-stage-left", Align2::RIGHT_TOP, from), ("StageRight", "mania-stage-right", Align2::LEFT_TOP, to)] {
            let name = c.image(key, default);
            if let Some((w, _)) = s.native(&name) {
                s.put(&name, anchor, x, 0.0, Some((w, 768.0)), white);
            }
        }
        let line = c.area("ColourColumnLine", [255; 4]);
        for (i, col) in stage.iter().enumerate() {
            s.fill(col.x, 0.0, col.w, 768.0, c.area(&format!("Colour{}", first + i + 1), [0, 0, 0, 255]));
            // Each column has a line on its left; the right one is drawn for the last, or for all since 2.4.
            let widths = [c.entry("ColumnLineWidth", first + i, 2.0), c.entry("ColumnLineWidth", first + i + 1, 2.0)].map(|w| w.max(0.0) * 0.74);
            s.fill(col.x, 0.0, widths[0], hit, line);
            if i + 1 == stage.len() || version >= 2.4 {
                s.fill(col.x + col.w - widths[1], 0.0, widths[1], hit, line);
            }
        }
        let hint = c.image("StageHint", "mania-stage-hint");
        if let Some((_, h)) = s.native(&hint) {
            s.put(&hint, Align2::CENTER_CENTER, centre, hit, Some((wide, h * 0.9 * 1.6025)), white);
        }
        if c.on("JudgementLine", true) {
            s.fill(from, hit - 0.5, wide, 1.0, c.area("ColourJudgementLine", [255; 4]).gamma_multiply(0.9));
        }

        // Column lights: full while pressed, then they fade and sink.
        let light = c.image("StageLight", "mania-stage-light");
        s.rate = Rate::Fixed(match c.number("LightFramePerSecond", 60.0) { v if v > 0.0 => v as f64, _ => 24.0 });
        for (i, col) in stage.iter().enumerate() {
            let left = 1.0 - col.released / 0.25;
            if left > 0.0 {
                let [r, g, b, a] = c.colour(&format!("ColourLight{}", first + i + 1), [255; 4]);
                let tint = Color32::from_rgba_unmultiplied(r, g, b, a).gamma_multiply(left);
                let tall = s.native(&light).map_or(0.0, |d| d.1) * left;
                s.put(&light, Align2::LEFT_BOTTOM, col.x, c.number("LightPosition", 413.0) * 1.6, Some((col.w, tall)), tint);
            }
        }
        s.rate = Rate::Skin;

        // A bar line every four rows.
        let thick = c.number("BarlineHeight", 1.2);
        if thick > 0.0 {
            let mut y = hit - SPEED * (GAP * 4.0 - t.rem_euclid(GAP * 4.0));
            while y > 0.0 {
                s.fill(from, y - thick, wide, thick, c.area("ColourBarline", [255; 4]));
                y -= SPEED * GAP * 4.0;
            }
        }

        for (i, col) in stage.iter().enumerate() {
            let index = first + i;
            let under = c.on("KeysUnderNotes", false);
            for step in if under { ["key", "notes"] } else { ["notes", "key"] } {
                if step == "key" {
                    // Keys stand at the bottom of the screen, as wide as their column and as tall as drawn.
                    s.flip = mirror(!c.on(&format!("KeyFlipWhenUpsideDown{index}"), c.on("KeyFlipWhenUpsideDown", true)));
                    let d = if col.released < 0.08 { "D" } else { "" };
                    let key = c.image(&format!("KeyImage{index}{d}"), &format!("mania-key{}{d}", col.kind));
                    if let Some((_, h)) = s.native(&key) {
                        s.put(&key, Align2::LEFT_BOTTOM, col.x, 768.0, Some((col.w, h)), white);
                    }
                    continue;
                }
                s.flip = mirror(!c.on(&format!("NoteFlipWhenUpsideDown{index}"), c.on("NoteFlipWhenUpsideDown", true)));
                let named = |p: &str| c.image(&format!("NoteImage{index}{p}"), &format!("mania-note{}{p}", col.kind));
                for &(_, start, end) in near.iter().filter(|n| n.0 == index && n.2 > 0.0) {
                    let place = |wait: f32| hit - wait.max(0.0) * SPEED;
                    if place(start) < -80.0 && place(end) < -80.0 {
                        continue;
                    }
                    if end <= start {
                        let note = named("");
                        let tall = height(s, &note);
                        s.put(&note, Align2::LEFT_BOTTOM, col.x, place(start), Some((col.w, tall)), white);
                        continue;
                    }
                    let head = pick(s.skin, &[named("H"), named("")]);
                    let tail = pick(s.skin, &[named("T"), named("H"), named("")]);
                    let (head_h, tail_h) = (height(s, &head), height(s, &tail));
                    // The body runs from the middle of the tail to the middle of the head, which waits at the line.
                    let (top, bottom) = (place(end) - tail_h / 2.0, place(start) - head_h / 2.0);
                    if bottom > top {
                        body(s, &c, index, version, &named("L"), (col.x, col.w, top, bottom), start <= 0.0);
                    }
                    // The tail is the head turned upside down.
                    s.piece(&tail, (col.x, place(end) - tail_h, col.w, tail_h), Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)), white);
                    s.put(&head, Align2::LEFT_BOTTOM, col.x, place(start), Some((col.w, head_h)), white);
                }
            }
        }
        s.flip = mirror(false);
        // Made for a 480 high screen and never stretched; covers everything on the stage.
        let foot = c.image("StageBottom", "mania-stage-bottom");
        if s.native(&foot).is_some() {
            s.sprite(&foot, Align2::CENTER_BOTTOM, centre, 768.0, 1.6, white);
        }

        // The last result on this stage: it jumps in, settles smaller and is gone.
        s.flip = mirror(true);
        let last = near.iter().filter(|n| (first..first + stage.len()).contains(&n.0)).flat_map(|n| [n.1, n.2]).filter(|w| *w <= 0.0).fold(f32::MIN, f32::max);
        let age = -last;
        if age < 0.22 {
            let turn = ((t + last) / GAP).round() as usize;
            let (key, default) = RESULTS[(turn + n) % RESULTS.len()];
            let mix = |a: f32, b: f32, k: f32| a + (b - a) * k.clamp(0.0, 1.0);
            let scale = match age {
                _ if key == "Hit0" => mix(1.2, 1.0, age / 0.1),
                a if a < 0.04 => mix(0.8, 1.0, a / 0.04),
                a if a < 0.08 => mix(0.85, 0.7, (a - 0.04) / 0.04),
                a => mix(0.7, 0.4, (a - 0.18) / 0.04),
            };
            (s.since, s.rate) = (Some(age), Rate::Fixed(20.0));
            s.pop(&c.image(key, default), centre, c.number("ScorePosition", 300.0) * 1.6, scale, (age / 0.02).min((0.22 - age) / 0.04), white);
            (s.since, s.rate) = (None, Rate::Skin);
        }
    }

    // Hit lighting shines over everything: one flash per hit and per released hold, a loop while holding.
    s.flip = mirror(false);
    s.rate = Rate::Flash;
    for &(i, start, end) in &near {
        let col = &columns[i];
        let size = |key: &str| if version < 2.5 { 1.0 } else { match c.entry(key, i, 0.0) { v if v != 0.0 => v / 30.0, _ => c.entry("ColumnWidth", i, 30.0) / 30.0 } };
        let middle = col.x + col.w / 2.0;
        let age = -if end > start { end } else { start };
        if (0.0..0.2).contains(&age) {
            s.since = Some(age);
            let strength = (age / 0.08).min((0.2 - age) / 0.12).min(1.0);
            s.sprite(&c.image("LightingN", "lightingN"), Align2::CENTER_CENTER, middle, hit, size("LightingNWidth"), GLOW.gamma_multiply(strength));
            s.since = None;
        }
        if end > start && start <= 0.0 && end > -0.12 {
            let strength = (-start / 0.08).min((end + 0.12) / 0.12).min(1.0);
            s.sprite(&c.image("LightingL", "lightingL"), Align2::CENTER_CENTER, middle, hit, size("LightingLWidth"), GLOW.gamma_multiply(strength));
        }
    }
    s.rate = Rate::Skin;
    s.flip = None;

    // The health bar stands on its end to the right of the stage.
    let (_, to) = (left, columns[keys - 1].x + columns[keys - 1].w);
    let health = 0.75 + 0.2 * (t * 0.9).sin();
    let (x, y) = if s.has("scorebar-marker") { (12.0, 12.5) } else { (5.0, 16.0) };
    s.standing("scorebar-bg", to + 1.0, 0.7, (0.0, 0.0), 1.0);
    s.standing("scorebar-colour", to + 1.0, 0.7, (x, y), health);

    s.flip = mirror(true);
    let holding = near.iter().any(|n| n.2 > n.1 && n.1 <= 0.0 && n.2 > 0.0);
    let [r, g, b, _] = if holding { c.colour("ColourHold", [255, 191, 51, 255]) } else { [255; 4] };
    s.ink = Color32::from_rgb(r, g, b);
    let combo = pass.max(0.0) as usize * notes.len() + near.iter().filter(|n| n.1 <= 0.0 && n.1 > -(t - pass * PERIOD) - 0.001).count();
    let (from, to) = (columns[0].x, columns[keys - 1].x + columns[keys - 1].w);
    s.glyphs(combo_font, &(combo + 1).to_string(), ((from + to) / 2.0, c.number("ComboPosition", 111.0) * 1.6), (0.5, 0.5), 1.0, combo_overlap);
    s.ink = white;
    s.flip = None;

    /// The middle of a hold note between `top` and `bottom`.
    fn body(s: &mut Scene, c: &Config, index: usize, version: f32, name: &str, (x, w, top, bottom): (f32, f32, f32, f32), held: bool) {
        // Its animation runs only while the note is held.
        (s.since, s.rate) = if held { (None, Rate::Fixed(1000.0 / 30.0)) } else { (Some(0.0), Rate::Skin) };
        let tile = s.native(name).map_or(0.0, |d| d.1 * w / d.0.max(1.0));
        // Before 2.5 a body is always one stretched picture; later skins repeat it from the bottom.
        let default = if version < 2.5 { 0.0 } else { 2.0 };
        let style = c.number(&format!("NoteBodyStyle{index}"), c.number("NoteBodyStyle", default)) as u8;
        let long = bottom - top;
        if style == 0 || tile < 8.0 {
            s.piece(name, (x, top, w, long), theme::WHOLE, Color32::WHITE);
        } else {
            // Whole tiles above the screen are skipped: from the top by starting later, from the bottom by stopping.
            let (above, long) = if style == 1 { (((-top / tile).floor() - 1.0).max(0.0) * tile, long) } else { (0.0, bottom - top.max(-tile)) };
            let mut done = above;
            while done < long {
                let part = (long - done).min(tile);
                let share = part / tile;
                if style == 1 {
                    s.piece(name, (x, top + done, w, part), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, share)), Color32::WHITE);
                } else {
                    s.piece(name, (x, bottom - done - part, w, part), Rect::from_min_max(pos2(0.0, 1.0 - share), pos2(1.0, 1.0)), Color32::WHITE);
                }
                done += part;
            }
        }
        (s.since, s.rate) = (None, Rate::Skin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_column_layouts() {
        let layout = |keys| (0..keys).map(|i| column_kind(i, keys, 0)).collect::<String>();
        assert_eq!([layout(1), layout(4), layout(5), layout(6), layout(7)], ["S", "1221", "12S21", "121121", "121S121"]);
        assert_eq!((column_kind(0, 8, 1), column_kind(7, 8, 2), column_kind(0, 4, 1)), ("S", "S", "1"));
    }

    #[test]
    fn pattern_uses_every_column_without_overlaps() {
        for keys in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 18] {
            let notes = pattern(keys);
            assert!((0..keys.min(ROWS)).filter(|c| notes.iter().any(|n| n.column == *c)).count() == keys.min(ROWS), "{keys}K leaves columns empty");
            assert!(notes.iter().any(|n| n.end > n.at), "{keys}K has no hold");
            for (i, a) in notes.iter().enumerate() {
                assert!(a.end < PERIOD);
                assert!(notes[i + 1..].iter().all(|b| b.column != a.column || b.at > a.end));
            }
        }
    }

    #[test]
    fn reads_settings_like_the_game() {
        let c = Config { section: "[Mania]\nKeys: 4\nColumnWidth: 45,x\nColour1: 1,2,3,0\nNoteImage0: a\\b\nHitPosition:\n" };
        assert_eq!([0, 1, 2].map(|i| c.entry("ColumnWidth", i, 30.0)), [45.0, 0.0, 30.0]);
        assert_eq!((c.colour("Colour1", [9; 4]), c.colour("Colour2", [9; 4])), ([1, 2, 3, 255], [9; 4]));
        assert_eq!((c.image("NoteImage0", "z"), c.image("NoteImage1", "z")), ("a/b".into(), "z".into()));
        assert_eq!(c.number("HitPosition", 402.0), 402.0);
    }
}
