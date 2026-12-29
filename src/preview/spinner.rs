//! The spinner, in the old and the new look.
use super::*;

pub(super) fn show(s: &mut Scene, f: &Fonts, t: f32) {
    let &Fonts { ref score, score_overlap, .. } = f;
    // Numbers from osu!stable, given for a 480 high screen there.
    const CENTRE: f32 = 248.0 * 1.6;
    /// Height of the black bars of SpinnerFadePlayfield.
    const BAR: f32 = 29.0 * 1.6;
    let now = t.rem_euclid(4.5);
    let progress = (now / 3.0).min(1.0);
    let turn = now * 9.0;
    hud(s, f, t);
    if ini::get(s.ini, "General", "SpinnerFadePlayfield") == Some("1") {
        for y in [0.0, 768.0 - BAR] {
            s.fill(0.0, y, WIDE, BAR, Color32::BLACK);
        }
    }
    if s.has("spinner-background") {
        // The old look: one disc and a meter filling up from the bottom in ten bars.
        let tint = rgb(s.ini, "Colours", "SpinnerBackground", Color32::from_rgb(100, 100, 100));
        s.turned("spinner-background", MID, CENTRE, 1.0, 0.0, tint);
        s.turned("spinner-circle", MID, CENTRE, 1.0, turn, WHITE);
        if let Some((w, h)) = s.native("spinner-metre") {
            // Unless told not to, the bar above the full ones flickers, more often the nearer it is.
            let blink = ini::get(s.ini, "General", "SpinnerNoBlink") != Some("1");
            let tenths = (progress * 10.0).min(if blink { 9.9 } else { 10.0 });
            let chance = ((t * 30.0) as u32).wrapping_mul(2_654_435_761) as f32 / u32::MAX as f32;
            let bars = tenths.floor() + f32::from(u8::from(blink && chance < tenths.fract()));
            let hidden = 1.0 - bars / 10.0;
            s.piece("spinner-metre", (SIDE, 29.0 * 1.6 + h * hidden, w, h * (1.0 - hidden)), Rect::from_min_max(pos2(0.0, hidden), pos2(1.0, 1.0)), WHITE);
        }
    } else {
        // The new look: discs at different speeds that grow while the middle turns red.
        let size = 0.8 + 0.2 * (1.0 - (1.0 - progress).powi(2));
        s.turned("spinner-glow", MID, CENTRE, size, 0.0, {
            let [r, g, b] = [3.0, 151.0, 255.0].map(|c: f32| (c * progress) as u8);
            Color32::from_rgba_premultiplied(r, g, b, 0)
        });
        s.turned("spinner-bottom", MID, CENTRE, size, turn / 6.0, WHITE);
        s.turned("spinner-top", MID, CENTRE, size, turn / 2.0, WHITE);
        s.turned("spinner-middle2", MID, CENTRE, size, turn, WHITE);
        s.turned("spinner-middle", MID, CENTRE, size, 0.0, theme::mix(WHITE, Color32::RED, now / 4.5));
    }
    s.turned("spinner-approachcircle", MID, CENTRE, 1.86 - 1.76 * now / 4.5, 0.0, WHITE);
    s.pop("spinner-spin", MID, 364.0 * 1.6, 1.0, (1.4 - now) * 3.0, WHITE);
    if progress >= 1.0 {
        s.pop("spinner-clear", MID, 144.0 * 1.6, 1.0, (now - 3.0) * 4.0, WHITE);
    }
    s.put("spinner-rpm", Align2::LEFT_TOP, MID - 87.0 * 1.6, 445.0 * 1.6, None, WHITE);
    s.glyphs(score, &format!("{}", (now * 160.0).min(477.0) as u32), (MID + 80.0 * 1.6, 448.0 * 1.6), (1.0, 0.0), 0.9, score_overlap);
}
