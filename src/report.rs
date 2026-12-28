//! The skin check: what the game will not show the way you expect.
use crate::{catalog, skin::{self, Skin}};

pub struct Group {
    pub title: String,
    pub hint: &'static str,
    /// Element name and a note; the name opens in the editor.
    pub items: Vec<(String, String)>,
}

/// Only what the skin author would want to fix: hidden elements and ones left to the game are fine.
pub fn check(skin: &Skin) -> Vec<Group> {
    let dims = |file: String| image::image_dimensions(skin.dir.join(file)).map_err(|e| e.to_string());
    let (mut broken, mut wrong_hd, mut no_hd, mut no_sd, mut framed, mut size) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let stems = skin.stems();
    for stem in &stems {
        let has = |f: String| skin.dir.join(&f).is_file().then(|| (dims(f.clone()), f));
        let [sd, hd] = skin::files(stem).map(has);
        for (result, file) in [&sd, &hd].into_iter().flatten() {
            if let Err(e) = result {
                broken.push((stem.clone(), format!("{file}: {e}")));
            }
        }
        // The game stretches the background over the screen, whatever its size.
        if stem == "menu-background" {
            continue;
        }
        let sd = sd.and_then(|s| s.0.ok());
        let hd = hd.and_then(|s| s.0.ok());
        let Some(shown) = hd.map(|(w, h)| (w / 2, h / 2)).or(sd) else { continue };
        if [sd, hd].iter().flatten().all(|&(w, h)| w <= 1 && h <= 1) {
            continue;
        }
        match (sd, hd) {
            (Some((w, h)), Some((w2, h2))) if w2.abs_diff(w * 2) > 1 || h2.abs_diff(h * 2) > 1 => wrong_hd.push((stem.clone(), trf!("{w}×{h} and @2x {w2}×{h2}", "{w}×{h} и @2x {w2}×{h2}"))),
            (Some(_), None) if !skin.is_standard(stem) => no_hd.push((stem.clone(), tr!("normal size only", "только обычный размер").into())),
            (None, Some(_)) => no_sd.push((stem.clone(), tr!("@2x only", "только @2x").into())),
            _ => {}
        }
        if !skin.frames(stem).is_empty() {
            framed.push((stem.clone(), tr!("the game shows the frames, not this file", "игра покажет кадры, а не этот файл").into()));
        }
        if let Some((bytes, factor)) = catalog::template_of(stem) {
            let (w, h) = catalog::png_size(bytes);
            let standard = (w / factor, h / factor);
            if standard.0 > 1 && (shown.0.abs_diff(standard.0) > standard.0 / 4 || shown.1.abs_diff(standard.1) > standard.1 / 4) {
                size.push((stem.clone(), trf!("{}×{}, default {}×{}", "{}×{}, стандартный {}×{}", shown.0, shown.1, standard.0, standard.1)));
            }
        }
    }
    let mut groups = vec![
        Group { title: tr!("Broken files", "Повреждённые файлы").into(), hint: tr!("Replace the image.", "Замените картинку."), items: broken },
        Group { title: tr!("Wrong @2x", "Неверный @2x").into(), hint: tr!("@2x must be exactly twice the normal size.", "@2x должен быть ровно вдвое больше обычного."), items: wrong_hd },
        Group { title: tr!("Frames override the image", "Кадры перекрывают картинку").into(), hint: tr!("Edit the frames or delete them.", "Правьте кадры или удалите их."), items: framed },
        Group { title: tr!("Size far from the default", "Размер сильно отличается от стандартного").into(), hint: tr!("Not an error, but the element will look bigger or smaller than usual.", "Не ошибка, но элемент будет крупнее или мельче обычного."), items: size },
        Group { title: tr!("No normal size", "Нет обычного размера").into(), hint: tr!("The game needs a normal file next to every @2x one.", "Игре нужен обычный файл рядом с каждым @2x."), items: no_sd },
        Group { title: tr!("No @2x", "Нет @2x").into(), hint: tr!("The image will look blurry on large screens.", "На больших экранах картинка будет мыльной."), items: no_hd },
    ];
    groups.retain(|g| !g.items.is_empty());
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_skin_is_clean() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-clean-{}", std::process::id()));
        // Each mode alone and all together, in both sets.
        let modes = [[true, false, false, false], [false, true, false, false], [false, false, true, false], [false, false, false, true], [true; 4]];
        for (i, (full, modes)) in [true, false].into_iter().flat_map(|full| modes.map(|m| (full, m))).enumerate() {
            let skin = Skin::create(&root, &i.to_string(), crate::catalog::Template { full, modes }).unwrap();
            let found: Vec<_> = check(&skin).into_iter().map(|g| (g.title, g.items)).collect();
            assert!(found.is_empty() && skin.missing_sizes().is_empty(), "full {full} {modes:?}: {found:?} {:?}", skin.missing_sizes());
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn finds_problems() {
        let dir = std::env::temp_dir().join(format!("osu-skin-editor-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = |name: &str, w, h| image::RgbaImage::new(w, h).save(dir.join(name)).unwrap();
        png("cursor.png", 76, 76);
        png("cursor@2x.png", 76, 76);
        png("hit100.png", 1, 1);
        std::fs::write(dir.join("hit50.png"), "junk").unwrap();
        std::fs::write(dir.join("menu-background.jpg"), "junk").unwrap();
        let skin = Skin::open(&dir).unwrap();
        let groups = check(&skin);
        let has = |title: &str, name: &str| groups.iter().any(|g| g.title.starts_with(title) && g.items.iter().any(|i| i.0 == name));
        assert!(has("Wrong", "cursor") && has("Broken", "hit50") && has("Broken", "menu-background"));
        assert!(groups.iter().all(|g| g.items.iter().all(|i| i.0 != "hit100")), "hidden on purpose");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
