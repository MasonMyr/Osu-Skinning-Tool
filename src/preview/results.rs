//! The results screen.
use super::*;

pub(super) fn show(s: &mut Scene, f: &Fonts, t: f32, bare: bool) {
    let &Fonts { ref score, score_overlap, .. } = f;
    // Without a beatmap picture the menu background is there. A skin may well have none.
    if bare {
        s.cover("menu-background", Color32::from_gray(90));
    }
    s.put("ranking-panel", Align2::LEFT_TOP, 0.0, 102.0, None, WHITE);
    s.put("ranking-title", Align2::RIGHT_TOP, WIDE - 32.0, 0.0, None, WHITE);
    s.glyphs(score, "01234567", (352.0, 148.0), (0.5, 0.5), 1.3, score_overlap);
    for (i, name) in ["hit300", "hit100", "hit50", "hit300g", "hit100k", "hit0"].into_iter().enumerate() {
        let (x, y) = (if i < 3 { 64.0 } else { 384.0 }, 256.0 + 96.0 * (i % 3) as f32);
        s.since = Some(STILL);
        s.pop(name, x, y, 0.5, 1.0, WHITE);
        s.since = None;
        s.glyphs(score, "128x", (x + 64.0, y), (0.0, 0.5), 1.1, score_overlap);
    }
    s.put("ranking-maxcombo", Align2::LEFT_TOP, 8.0, 480.0, None, WHITE);
    s.put("ranking-accuracy", Align2::LEFT_TOP, 291.0, 480.0, None, WHITE);
    s.glyphs(score, "727x", (24.0, 530.0), (0.0, 0.0), 1.1, score_overlap);
    s.glyphs(score, "98.76%", (310.0, 530.0), (0.0, 0.0), 1.1, score_overlap);
    s.put("ranking-graph", Align2::LEFT_TOP, 256.0, 608.0, None, WHITE);
    let age = t.rem_euclid(4.0);
    s.pop("ranking-S", WIDE - 192.0, 320.0, 1.0 + (0.5 - age).max(0.0), age * 3.0, WHITE);
    for (i, m) in ["hidden", "hardrock"].into_iter().enumerate() {
        s.c(&format!("selection-mod-{m}"), WIDE - 64.0 - 32.0 * i as f32, 416.0);
    }
    if s.native("menu-back").is_some() {
        s.put("menu-back", Align2::LEFT_BOTTOM, 0.0, 768.0, None, WHITE);
    }
}
