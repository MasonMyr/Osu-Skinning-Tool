//! The skin for comparing the preview with the game: every element is a labelled frame of its own
//! colour, so it can be found and measured on a screenshot. Nothing in it is anyone else's art.
//! `REFERENCE_SKIN="D:/osu!/Skins/OST calibration" cargo test writes_the_reference_skin -- --ignored`
use super::dialogs::text::{read_font, render, FONTS};
use crate::skin::{self, catalog};
use ab_glyph::FontVec;
use image::{imageops, Rgba, RgbaImage};
use std::{fs, path::Path};

/// Neighbours in the list get colours far apart.
fn colour(i: usize) -> [u8; 3] {
    let hue = (i as f32 * 137.508) % 360.0;
    [0.0f32, 240.0, 120.0].map(|shift| {
        let away = ((hue + shift) % 360.0 - 180.0).abs();
        (255.0 * ((away - 60.0) / 60.0).clamp(0.15, 1.0)) as u8
    })
}

/// Text in the middle of the picture, `line` of `lines`, shrunk to fit.
fn label(out: &mut RgbaImage, font: &FontVec, text: &str, line: u32, lines: u32) {
    let px = (out.height() as f32 / (lines as f32 * 1.6)).min(40.0);
    if px < 8.0 {
        return;
    }
    let (mut words, _) = render(font, text, px, [255; 3], 2.0, [0; 3]);
    let room = out.width().saturating_sub(4).max(1);
    if words.width() > room {
        let height = (words.height() * room / words.width()).max(1);
        words = imageops::resize(&words, room, height, imageops::FilterType::Triangle);
    }
    let top = (out.height() as f32 / 2.0 - (lines as f32 / 2.0 - line as f32) * px * 1.2) as i64;
    imageops::overlay(out, &words, (out.width() as i64 - words.width() as i64) / 2, top);
}

/// The @2x picture of one element: a 2 px border, corner blocks, a cross at the centre.
fn card(font: &FontVec, lines: &[&str], (w, h): (u32, u32), [r, g, b]: [u8; 3]) -> RgbaImage {
    let (w, h) = (w * 2, h * 2);
    let corner = (w.min(h) / 10).clamp(2, 12);
    let mut out = RgbaImage::from_fn(w, h, |x, y| {
        let edge = x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
        let block = (x < corner || x >= w - corner) && (y < corner || y >= h - corner);
        let cross = x.abs_diff(w / 2) < 1 && y.abs_diff(h / 2) <= corner * 2 || y.abs_diff(h / 2) < 1 && x.abs_diff(w / 2) <= corner * 2;
        Rgba([r, g, b, if edge || block || cross { 255 } else { 50 }])
    });
    for (i, text) in lines.iter().enumerate() {
        label(&mut out, font, text, i as u32, lines.len() as u32);
    }
    out
}

/// A ruler over the whole screen: a line every 64 units of the 768 high field, numbered.
fn ruler(font: &FontVec) -> RgbaImage {
    let mut out = RgbaImage::from_fn(2732, 1536, |x, y| if x % 128 < 2 || y % 128 < 2 { Rgba([90, 90, 90, 255]) } else { Rgba([16, 16, 20, 255]) });
    for step in 0..22 {
        let (words, _) = render(font, &(step * 64).to_string(), 24.0, [170; 3], 0.0, [0; 3]);
        imageops::overlay(&mut out, &words, i64::from(step * 128), 2);
        if step > 0 && step < 12 {
            imageops::overlay(&mut out, &words, 2, i64::from(step * 128));
        }
    }
    out
}

const INI: &str = "[General]\r\nName: OST calibration\r\nAuthor: OST\r\nVersion: latest\r\nCursorRotate: 0\r\nCursorExpand: 0\r\nCursorTrailRotate: 0\r\nSliderBallFlip: 0\r\nAllowSliderBallTint: 0\r\n\r\n[Colours]\r\nCombo1: 255,255,255\r\nCombo2: 255,255,255\r\nSliderBorder: 255,0,255\r\nSliderTrackOverride: 40,40,40\r\n";

fn write(dir: &Path) -> Result<usize, String> {
    let io = |e: std::io::Error| e.to_string();
    if fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} is not empty", dir.display()));
    }
    fs::create_dir_all(dir).map_err(io)?;
    let font = read_font(Path::new(FONTS[1].1))?;
    let save = |img: &RgbaImage, file: &str| img.save(dir.join(file)).map_err(|e| e.to_string());
    let (mut made, mut table) = (0, String::from("name width height red green blue\r\n"));
    for element in catalog::elements() {
        let name = element.name.as_str();
        // One still picture per animation, and nothing that would cover the screen.
        let frame = catalog::animation_of(name).filter(|a| a.0 != name);
        if frame.is_some_and(|(base, sep)| name != format!("{base}{sep}0")) || name == "masking-border" || name == "menu-background" {
            continue;
        }
        // What the template leaves empty still needs a size to be seen.
        let size = if element.size.0.min(element.size.1) <= 1 { (64, 64) } else { element.size };
        let rgb = colour(made);
        // Digits keep their sign large, so numbers stay readable in the game.
        let glyph = name.rsplit_once('-').filter(|_| crate::app::dialogs::digits::is_digit(name)).map(|(_, sign)| match sign {
            "dot" => ".",
            "comma" => ",",
            "percent" => "%",
            other => other,
        });
        let dimensions = format!("{}x{}", size.0, size.1);
        let lines = glyph.map_or_else(|| vec![name, dimensions.as_str()], |g| vec![g]);
        let large = card(&font, &lines, size, rgb);
        let [sd, hd] = skin::files(name);
        save(&large, &hd)?;
        save(&imageops::resize(&large, size.0, size.1, imageops::FilterType::Triangle), &sd)?;
        table += &format!("{name} {} {} {} {} {}\r\n", size.0, size.1, rgb[0], rgb[1], rgb[2]);
        made += 1;
    }
    let background = ruler(&font);
    let flat = |img: RgbaImage| image::DynamicImage::ImageRgba8(img).to_rgb8();
    flat(imageops::resize(&background, 1366, 768, imageops::FilterType::Triangle)).save(dir.join("menu-background.jpg")).map_err(|e| e.to_string())?;
    flat(background).save(dir.join("menu-background@2x.jpg")).map_err(|e| e.to_string())?;
    fs::write(dir.join("skin.ini"), INI).map_err(io)?;
    fs::write(dir.join("elements.txt"), table).map_err(io)?;
    Ok(made)
}

#[test]
#[ignore]
fn writes_the_reference_skin() {
    let dir = std::env::var_os("REFERENCE_SKIN").expect("REFERENCE_SKIN");
    println!("{} elements", write(Path::new(&dir)).unwrap());
}

/// Centres of pictures measured on screenshots of osu!stable at 1920×1080 with this skin:
/// scene of the preview, element, x and y in screen pixels. No x (a negative one) for what moves along.
const MEASURED: &[(usize, &str, f32, f32)] = &[
    // Gameplay.
    (0, "scorebar-bg", 532.0, 50.0),
    // Pause.
    (4, "pause-continue", 960.0, 315.0),
    (4, "pause-retry", 960.0, 562.5),
    (4, "pause-back", 960.0, 810.0),
    (4, "pause-overlay", 960.0, 540.0),
    // Song select.
    (8, "menu-back", 63.0, 1017.5),
    (8, "selection-mode", 377.0, 1017.5),
    (8, "selection-mods", 496.5, 1017.5),
    (8, "selection-random", 604.5, 1017.5),
    (8, "selection-options", 714.5, 1017.5),
    (8, "selection-tab", 1097.0, 138.0),
    (8, "selection-tab", 1763.0, 138.0),
    (8, "mode-osu-small", 380.5, 1001.0),
    (8, "mode-osu", 960.0, 540.0),
    // Mod select.
    (9, "selection-mod-easy", 540.0, 310.0),
    (9, "selection-mod-halftime", 836.0, 310.0),
    (9, "selection-mod-hardrock", 540.0, 445.0),
    (9, "selection-mod-flashlight", 1133.0, 445.0),
    (9, "selection-mod-relax", 540.0, 580.0),
    (9, "selection-mod-scorev2", 1133.0, 580.0),
    (9, "button-left", 488.0, 760.0),
    (9, "button-right", 1433.0, 760.0),
    (9, "button-left", 488.0, 872.5),
    // Results.
    (5, "ranking-panel", 437.5, 500.0),
    (5, "ranking-title", 1615.0, 87.0),
    (5, "ranking-S", 1651.0, 450.0),
    (5, "ranking-maxcombo", 124.5, 710.0),
    (5, "ranking-accuracy", 545.0, 715.0),
    (5, "ranking-graph", 583.0, 962.0),
    (5, "hit300", 90.0, 360.0),
    (5, "hit0", 540.0, 630.0),
    (5, "selection-mod-hidden", 1831.5, 585.0),
    (5, "menu-back", 63.0, 1017.0),
    // Spinner.
    (6, "spinner-circle", 960.0, 557.0),
    (6, "spinner-approachcircle", 960.0, 557.0),
    (6, "spinner-spin", 960.0, 819.0),
    (6, "spinner-rpm", 961.0, 1042.0),
    // osu!taiko.
    (1, "taiko-bar-left", 126.5, 444.0),
    (1, "approachcircle", 360.0, 443.0),
    (1, "pippidonidle", 153.5, 218.0),
    (1, "taikohitcircle", -1.0, 443.0),
    // osu!catch.
    (2, "fruit-catcher-idle", -1.0, 1054.0),
    // osu!mania, four keys.
    (3, "mania-key1", 340.0, 1005.0),
    (3, "mania-stage-bottom", 441.0, 1007.0),
    (3, "mania-stage-hint", 441.0, 904.0),
    (3, "mania-hit300g", 441.0, 731.0),
];

#[test]
fn the_preview_agrees_with_screenshots_of_the_game() {
    /// Screen pixels per unit of the 768 high field at 1080.
    const PIXELS: f32 = 1080.0 / 768.0;
    /// How far the preview may be off, in screen pixels.
    const CLOSE: f32 = 5.0;
    let dir = std::env::temp_dir().join(format!("osu-skin-editor-reference-{}", std::process::id()));
    write(&dir).unwrap();
    let skin = skin::Skin::open(&dir).unwrap();
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut wrong = Vec::new();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let mut cache = crate::preview::Cache::default();
        for &(scene, name, x, y) in MEASURED {
            let found: Vec<_> = (0..8).flat_map(|i| crate::preview::drawn(ui.painter(), &skin, &mut cache, INI, scene, name, f64::from(i) * 0.3)).map(|r| r.center().to_vec2() * PIXELS).collect();
            if !found.iter().any(|c| (x < 0.0 || (c.x - x).abs() <= CLOSE) && (c.y - y).abs() <= CLOSE) {
                wrong.push(format!("{name} ({x}, {y}): {:?}", found.first()));
            }
        }
    });
    out.textures_delta.clear();
    fs::remove_dir_all(&dir).unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
