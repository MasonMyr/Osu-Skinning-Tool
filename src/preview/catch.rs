//! osu!catch: falling fruit and the catcher.
use super::*;

pub(super) fn show(s: &mut Scene, f: &Fonts, t: f32) {
    let (k, combo) = (s.k, combo_colours(s.ini));
    hud(s, f, t);
    s.origin.x += SIDE * k;
    // Circle size 4 again. Fruit falls from above the screen to the plate at 340 of 384.
    const PLATE: f32 = 659.0;
    const START: f32 = -45.0;
    const FALL: f32 = 1.1;
    const EVERY: f32 = 0.42;
    const FRUIT: [(&str, f32); 8] = [("pear", 1.0), ("drop", 0.8), ("grapes", 1.0), ("drop", 0.8), ("apple", 1.0), ("orange", 1.0), ("drop", 0.8), ("bananas", 0.6)];
    let spot = |n: f32| 512.0 + 290.0 * (n * 0.8).sin();
    let now = (t / EVERY).floor();
    // Every eighth fruit starts a hyperdash.
    let hyper = |n: f32| (n as usize) % FRUIT.len() == 4;
    let red = rgb(s.ini, "CatchTheBeat", "HyperDash", Color32::RED);
    let fruit_red = rgb(s.ini, "CatchTheBeat", "HyperDashFruit", red);
    for ahead in (1..=(FALL / EVERY) as i32 + 1).rev() {
        let n = now + ahead as f32;
        let y = PLATE - (n * EVERY - t) / FALL * (PLATE - START);
        let (fruit, size) = FRUIT[(n as usize) % FRUIT.len()];
        // Fruit is slightly tilted, droplets keep turning.
        let angle = if fruit == "drop" { t * 6.0 } else { (n * 2.4).sin() * 0.35 };
        if hyper(n) {
            // The outline: the same fruit, a little larger, behind it.
            let [r, g, b, _] = fruit_red.to_array();
            s.turned(&format!("fruit-{fruit}"), spot(n), y, CS * size * 1.2, angle, Color32::from_rgba_unmultiplied(r, g, b, 180));
        }
        s.turned(&format!("fruit-{fruit}"), spot(n), y, CS * size, angle, combo[(n as usize / 4) % 2]);
        s.turned(&format!("fruit-{fruit}-overlay"), spot(n), y, CS * size, angle, WHITE);
    }
    // The catcher runs from one catch to the next. Its plate is 16 px below the top of the picture.
    let step = ((t / EVERY - now) * 1.3).min(1.0);
    let run = |step: f32| spot(now) + (spot(now + 1.0) - spot(now)) * step * step * (3.0 - 2.0 * step);
    const CATCHER: f32 = 0.638;
    // After a hyper fruit the catcher dashes to the next one in its own colour and leaves images behind.
    let dashing = hyper(now) && step < 1.0;
    if dashing {
        let tint = rgb(s.ini, "CatchTheBeat", "HyperDashAfterImage", red);
        for back in [0.45, 0.3, 0.15] {
            s.sprite("fruit-catcher-idle", Align2::CENTER_TOP, run((step - back).max(0.0)), PLATE - 16.0 * CATCHER, CATCHER, tint.gamma_multiply(0.6 - back));
        }
    }
    s.sprite("fruit-catcher-idle", Align2::CENTER_TOP, run(step), PLATE - 16.0 * CATCHER, CATCHER, if dashing { red } else { WHITE });
}
