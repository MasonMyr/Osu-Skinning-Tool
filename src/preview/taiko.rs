//! osu!taiko: the drum, the lane and the character above it.
use super::*;

pub(super) fn show(s: &mut Scene, f: &Fonts, t: f32) {
    // Sizes and places measured in osu!: the lane is 200 high, the drum 180 wide, the target in between.
    const NOTE: f32 = 0.742;
    const BIG: f32 = 1.142;
    const TARGET: f32 = 256.0;
    /// Top of the lane and its middle.
    const TOP: f32 = 216.0;
    const LANE: f32 = TOP + 100.0;
    /// The strip above reaches a little behind the lane.
    const STRIP: f32 = 225.0;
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
        let w = w * STRIP / h;
        let mut x = -(t * 100.0).rem_euclid(w);
        while x < WIDE {
            s.put("taiko-slider", Align2::LEFT_TOP, x, 0.0, Some((w, STRIP)), WHITE);
            x += w;
        }
    }
    s.put("taiko-bar-right", Align2::LEFT_TOP, 180.0, TOP, Some((WIDE - 180.0, 200.0)), WHITE);
    s.sprite("approachcircle", Align2::CENTER_CENTER, TARGET, LANE, 0.83, WHITE);
    s.sprite("taikobigcircle", Align2::CENTER_CENTER, TARGET, LANE, 0.8, Color32::from_white_alpha(56));

    // The last result, right at the target and gone before the next one.
    for (at, _, big, name) in NOTES {
        for age in until(at * GAP).map(|d| -d) {
            if (0.0..0.3).contains(&age) {
                let alpha = if age < 0.12 { age / 0.12 } else { 1.0 - (age - 0.12) / 0.18 };
                let scale = if age < 0.1 { 0.6 + age * 5.0 } else { 1.1 - ((age - 0.1) * 2.5).min(0.1) };
                s.since = Some(age);
                s.pop(name, TARGET, LANE, scale * if big { 1.15 } else { 1.0 }, alpha, WHITE);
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
        s.sprite("taikohitcircleoverlay", Align2::CENTER_CENTER, x, LANE, NOTE, WHITE);
    }
    let mut flying: Vec<(f32, bool, bool)> = NOTES.iter().flat_map(|n| until(n.0 * GAP).map(|d| (d, n.1, n.2))).filter(|n| n.0 > 0.0 && place(n.0) < WIDE + 100.0).collect();
    flying.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (wait, centre, big) in flying {
        let (circle, overlay, scale) = if big { ("taikobigcircle", "taikobigcircleoverlay", BIG) } else { ("taikohitcircle", "taikohitcircleoverlay", NOTE) };
        s.sprite(circle, Align2::CENTER_CENTER, place(wait), LANE, scale, if centre { red } else { blue });
        s.sprite(overlay, Align2::CENTER_CENTER, place(wait), LANE, scale, WHITE);
    }

    // The drum covers what has passed. Its halves are one picture each, mirrored for the other side.
    s.put("taiko-bar-left", Align2::LEFT_TOP, 0.0, TOP, None, WHITE);
    let version = skin_version(s.ini);
    // Before 2.1 the pictures were smaller and set into the drum.
    let ([inner_left, inner_right, inner_y], [outer_left, outer_right, outer_y]) = if version >= 2.1 { ([0.0, 90.0, 0.0], [0.0, 90.0, 0.0]) } else { ([28.8, 86.4, 49.6], [12.8, 84.8, 36.8]) };
    // (seconds since, centre or rim, left, right): sides alternate, big notes use both, a roll taps fast.
    let mut taps: Vec<(f32, bool, bool, bool)> = NOTES.iter().enumerate().flat_map(|(i, n)| until(n.0 * GAP).map(|d| (-d, n.1, n.2 || i % 2 == 0, n.2 || i % 2 == 1))).collect();
    taps.extend((0..8).flat_map(|i| until(ROLL.0 + i as f32 * GAP / 4.0).map(|d| (-d, true, i % 2 == 0, i % 2 == 1))));
    for (age, centre, left, right) in taps {
        if !(0.0..0.15).contains(&age) {
            continue;
        }
        let tint = WHITE.gamma_multiply(((0.15 - age) / 0.05).min(1.0));
        let (name, x_left, x_right, y, left_mirrored) = if centre { ("taiko-drum-inner", inner_left, inner_right, inner_y, false) } else { ("taiko-drum-outer", outer_left, outer_right, outer_y, true) };
        let Some((w, h)) = s.native(name) else { continue };
        for (on, x, mirrored) in [(left, x_left, left_mirrored), (right, x_right, !left_mirrored)] {
            if on {
                let uv = if mirrored { Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)) } else { theme::WHOLE };
                s.piece(name, (x, TOP + y, w, h), uv, tint);
            }
        }
    }
    // Whatever the size of its picture, the character is 200 high at most and stands a little into the lane.
    let fit = s.native("pippidonidle").map_or(1.0, |d| (200.0 / d.1).min(1.0));
    // The character keeps its own pace, whatever AnimationFramerate says.
    s.rate = Rate::Own;
    s.sprite("pippidonidle", Align2::LEFT_BOTTOM, 0.0, 255.0, fit, WHITE);
    s.rate = Rate::Skin;
    top_right(s, f, t);
}
