//! osu!standard: a slider, two circles, hit results and the key overlay.
use super::*;

pub(super) fn show(s: &mut Scene, f: &Fonts, t: f32) {
    let &Fonts { ref circle, circle_overlap, .. } = f;
    let (ini, k, combo) = (s.ini, s.k, combo_colours(s.ini));
    let setting = |section: &str, key: &str| ini::get(ini, section, key);
    // Behind everything else, as in the game.
    combo_burst(s, t);
    hud(s, f, t);
    s.origin.x += SIDE * k;
    // Slider: body first, the circles lie on it.
    let (from, to) = (pos2(560.0, 300.0), pos2(820.0, 300.0));
    let border = rgb(ini, "Colours", "SliderBorder", WHITE);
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
        let [circle, overlay] = end_of(s, name);
        s.sprite(circle, Align2::CENTER_CENTER, at.x, at.y, CS, combo[0]);
        s.sprite(overlay, Align2::CENTER_CENTER, at.x, at.y, CS, WHITE);
    }
    s.sprite("sliderscorepoint", Align2::CENTER_CENTER, 690.0, from.y, CS, WHITE);
    // The arrow points back along the slider.
    s.turned("reversearrow", to.x, to.y, CS * (1.0 + 0.2 * (1.0 - (t * 2.0).fract())), std::f32::consts::PI, WHITE);
    let along = 1.0 - ((t * 0.55).rem_euclid(2.0) - 1.0).abs();
    let ball = from.x + (to.x - from.x) * along;
    let tint = if setting("General", "AllowSliderBallTint") == Some("1") { combo[0] } else { rgb(ini, "Colours", "SliderBall", WHITE) };
    // The ball faces where it goes: on the way back it is upside down, unless SliderBallFlip mirrors
    // it instead. Its speed follows the slider, not AnimationFramerate.
    let back = (t * 0.55).rem_euclid(2.0) > 1.0;
    let mirrored = setting("General", "SliderBallFlip") != Some("0");
    s.rate = Rate::Fixed(36.0);
    if let Some((w, h)) = s.native("sliderb") {
        let (w, h) = (w * CS, h * CS);
        let uv = match (back, mirrored) {
            (false, _) => theme::WHOLE,
            (true, true) => Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)),
            (true, false) => Rect::from_min_max(pos2(1.0, 1.0), pos2(0.0, 0.0)),
        };
        s.piece("sliderb", (ball - w / 2.0, from.y - h / 2.0, w, h), uv, tint);
    }
    s.rate = Rate::Skin;
    s.sprite("sliderfollowcircle", Align2::CENTER_CENTER, ball, from.y, CS, WHITE);

    // Follow points lie along the path between the two circles.
    let (a, b) = (pos2(230.0, 250.0), pos2(410.0, 390.0));
    let angle = (b - a).angle();
    for step in [0.42, 0.58] {
        let p = a.lerp(b, step);
        s.turned("followpoint", p.x, p.y, CS, angle, WHITE);
    }
    const BEAT: f32 = 2.4;
    const HIT: f32 = 1.4;
    // Old skins carry the misspelled key, which the game still reads.
    let above = setting("General", "HitCircleOverlayAboveNumber").or_else(|| setting("General", "HitCircleOverlayAboveNumer")) != Some("0");
    // The later circle is drawn first, so the earlier one stays on top.
    for (i, at) in [(1, b), (0, a)] {
        let age = (t - i as f32 * 0.6).rem_euclid(BEAT);
        if age < HIT {
            let fade = (age / 0.4).min(1.0);
            s.pop("hitcircle", at.x, at.y, CS, fade, combo[i]);
            if !above {
                s.pop("hitcircleoverlay", at.x, at.y, CS, fade, WHITE);
            }
            s.glyphs(circle, &format!("{}", i + 1), (at.x, at.y), (0.5, 0.5), CS * 0.8, circle_overlap);
            if above {
                s.pop("hitcircleoverlay", at.x, at.y, CS, fade, WHITE);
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
    s.turned("inputoverlay-background", edge, 420.0, 1.0, std::f32::consts::FRAC_PI_2, WHITE);
    for i in 0..4 {
        let phase = t + i as f32 * 0.6;
        let pressed = i < 2 && phase.rem_euclid(1.2) < 0.15;
        // The upper two light up yellow, the lower two purple.
        let lit = if i < 2 { Color32::from_rgb(255, 222, 0) } else { Color32::from_rgb(248, 0, 158) };
        let y = 349.0 + 47.0 * i as f32;
        s.pop("inputoverlay-key", edge, y, if pressed { 0.8 } else { 1.0 }, 1.0, if pressed { lit } else { WHITE });
        if i < 2 {
            s.ink = rgb(ini, "Colours", "InputOverlayText", Color32::BLACK);
            s.glyphs("scoreentry", &((phase / 1.2) as u32 + 1).to_string(), (edge, y), (0.5, 0.5), 1.0, 0.0);
            s.ink = WHITE;
        }
    }

    s.cursor_at(|t| (730.0 + 180.0 * (t * 1.3).sin(), 520.0 + 90.0 * (t * 2.1).sin()), t);
}

/// A character that slides in from one side and then the other. Several pictures take turns,
/// in random order when skin.ini asks for it.
fn combo_burst(s: &mut Scene, t: f32) {
    const EVERY: f32 = 6.0;
    let (nth, age) = ((t / EVERY) as usize, t.rem_euclid(EVERY) - 2.0);
    if !(0.0..1.6).contains(&age) {
        return;
    }
    let count = (0..).take_while(|i| s.has(&format!("comboburst-{i}"))).count();
    let random = ini::get(s.ini, "General", "ComboBurstRandom") == Some("1");
    let at = if random { (nth.wrapping_mul(2_654_435_761) >> 7) % count.max(1) } else { nth % count.max(1) };
    let name = if count == 0 { "comboburst".to_string() } else { format!("comboburst-{at}") };
    let Some((w, h)) = s.native(&name) else { return };
    let slid = (age / 0.2).min(1.0);
    let tint = WHITE.gamma_multiply(((1.6 - age) / 0.4).min(1.0));
    let (x, uv) = if nth % 2 == 0 {
        (-w * (1.0 - slid), theme::WHOLE)
    } else {
        (WIDE - w * slid, Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)))
    };
    s.piece(&name, (x, 768.0 - h, w, h), uv, tint);
}
