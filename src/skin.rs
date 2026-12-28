//! A skin folder on disk. Editor data lives in `.editor/`, which osu! ignores.
use crate::{catalog::{self, Template}, compose::{self, Layer}};
use image::RgbaImage;
use std::{collections::BTreeSet, fs, io, path::{Path, PathBuf}};

pub struct Skin {
    pub dir: PathBuf,
}

type Res<T> = Result<T, String>;

fn ctx<T, E: std::fmt::Display>(r: Result<T, E>, what: &Path) -> Res<T> {
    r.map_err(|e| format!("{}: {e}", what.display()))
}

pub fn load_image(bytes: &[u8]) -> Res<RgbaImage> {
    image::load_from_memory(bytes).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

/// A relative path inside the skin folder: no drive, UNC, root or `..`.
pub fn inside(name: &str) -> bool {
    !name.contains(':') && !name.starts_with(['/', '\\']) && !name.split(['/', '\\']).any(|part| part == "..")
}

/// A 1x1 (or smaller) picture: how skins hide an element.
fn is_tiny(path: &Path) -> bool {
    image::image_dimensions(path).is_ok_and(|(w, h)| w <= 1 && h <= 1)
}

/// The normal and the @2x file of an element. The game reads the menu background as .jpg only.
pub fn files(stem: &str) -> [String; 2] {
    let ext = if stem == "menu-background" { "jpg" } else { "png" };
    [format!("{stem}.{ext}"), format!("{stem}@2x.{ext}")]
}

fn save_picture(img: &RgbaImage, path: &Path) -> Res<()> {
    if path.extension().is_none_or(|e| e != "jpg") {
        return ctx(img.save_with_format(path, image::ImageFormat::Png), path);
    }
    // No transparency in a .jpg: what is see-through becomes black.
    let flat = image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| (c as u16 * a as u16 / 255) as u8))
    });
    let mut out = io::BufWriter::new(ctx(fs::File::create(path), path)?);
    ctx(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&flat), path)
}

/// Longest side of any picture the app makes. Larger ones would need gigabytes on the way.
pub const LARGEST: u32 = 8192;

fn fits(w: u32, h: u32) -> Res<()> {
    if w.max(h) <= LARGEST { Ok(()) } else { Err(trf!("{w}×{h} is too large, the limit is {LARGEST} px", "{w}×{h} — слишком много, предел {LARGEST} px")) }
}

/// Files of some elements at one moment, to go back to exactly that.
pub struct Snapshot(Vec<(PathBuf, Option<Vec<u8>>)>);

impl Snapshot {
    fn take(paths: impl Iterator<Item = PathBuf>) -> Res<Self> {
        let read = |path: PathBuf| match fs::read(&path) {
            Ok(b) => Ok((path, Some(b))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((path, None)),
            Err(e) => Err(format!("{}: {e}", path.display())),
        };
        paths.map(read).collect::<Res<_>>().map(Snapshot)
    }

    /// The same files as they are now.
    pub fn again(&self) -> Res<Self> {
        Self::take(self.0.iter().map(|f| f.0.clone()))
    }

    /// Tries every file even if one fails.
    pub fn restore(&self) -> Res<()> {
        let mut result = Ok(());
        for (path, bytes) in &self.0 {
            let done = match bytes {
                Some(b) if fs::read(path).is_ok_and(|now| now == *b) => Ok(()),
                Some(b) => path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(path, b)),
                None if path.exists() => fs::remove_file(path),
                None => Ok(()),
            };
            if let Err(e) = done {
                result = Err(format!("{}: {e}", path.display()));
            }
        }
        result
    }
}

impl Skin {
    pub fn open(dir: impl Into<PathBuf>) -> Res<Self> {
        let dir = dir.into();
        if !dir.is_dir() {
            return Err(trf!("No such folder: {}", "Нет такой папки: {}", dir.display()));
        }
        Ok(Skin { dir })
    }

    /// Creates `parent/name` filled with the standard elements of `template`. Never writes into a non-empty folder.
    pub fn create(parent: &Path, name: &str, template: Template) -> Res<Self> {
        let name = name.trim();
        if name.is_empty() || name.ends_with('.') || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
            return Err(tr!("Invalid skin name", "Недопустимое имя скина").into());
        }
        let dir = parent.join(name);
        if fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
            return Err(trf!("Folder already exists: {}", "Папка уже занята: {}", dir.display()));
        }
        let fresh = !dir.exists();
        ctx(fs::create_dir_all(&dir), &dir)?;
        let skin = Skin { dir };
        if let Err(e) = skin.add_standard(|path| template.includes(path)).and_then(|_| skin.write_ini(&default_ini(name))) {
            // Half a skin would only block the name for the next try.
            if fresh {
                let _ = fs::remove_dir_all(&skin.dir);
            }
            return Err(e);
        }
        Ok(skin)
    }

    /// Writes the chosen standard pictures the skin does not have yet. Returns their names.
    pub fn add_standard(&self, pick: impl Fn(&str) -> bool) -> Res<BTreeSet<String>> {
        let mut added = BTreeSet::new();
        for (path, bytes) in catalog::TEMPLATE.iter().filter(|t| pick(t.0)) {
            let file = path.rsplit('/').next().unwrap();
            let (stem, factor) = catalog::split(file);
            if !added.contains(stem) && self.has(stem) {
                continue;
            }
            added.insert(stem.to_string());
            let target = self.dir.join(file);
            ctx(fs::write(&target, bytes), &target)?;
            // The game wants an SD file next to every @2x one.
            let sd = self.dir.join(format!("{stem}.png"));
            if factor == 2 && !sd.exists() {
                let big = load_image(bytes)?;
                let (w, h) = ((big.width() / 2).max(1), (big.height() / 2).max(1));
                save_picture(&compose::resample(&big, w, h, false), &sd)?;
            }
        }
        Ok(added)
    }

    /// Existing file for a name such as `hit100` or `hit100@2x` (NTFS ignores case, as osu! does).
    pub fn file(&self, stem: &str) -> Option<PathBuf> {
        if !inside(stem) {
            return None;
        }
        // `hit100@2x` is the second file of `hit100`.
        let p = match stem.strip_suffix("@2x") {
            Some(name) => self.dir.join(&files(name)[1]),
            None => self.dir.join(&files(stem)[0]),
        };
        p.is_file().then_some(p)
    }

    /// Best image the game would show and its pixels per SD pixel.
    pub fn image(&self, stem: &str) -> Option<(RgbaImage, f32)> {
        let (path, factor) = match self.file(&format!("{stem}@2x")) {
            Some(p) => (p, 2.0),
            None => (self.file(stem)?, 1.0),
        };
        Some((load_image(&fs::read(path).ok()?).ok()?, factor))
    }

    /// PNG names in the folder, without `.png` and `@2x`.
    pub fn stems(&self) -> BTreeSet<String> {
        let entries = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        entries
            .filter_map(|e| {
                let p = e.path();
                let stem = p.file_stem()?.to_str()?.trim_end_matches("@2x");
                let wanted = files(stem)[0].rsplit_once('.')?.1.to_string();
                p.extension()?.eq_ignore_ascii_case(wanted).then(|| catalog::canonical(stem))
            })
            .collect()
    }

    /// The file another program should edit: the @2x one if there is one. A blank element or one the
    /// skin lacks gets its original picture (or an empty `size` canvas) first.
    pub fn open_for_editing(&self, stem: &str, size: (u32, u32)) -> Res<PathBuf> {
        self.release(stem)?;
        // Once edited outside, a saved placement no longer matches the file.
        self.record(stem, "json", "null", &files(stem))?;
        let _ = fs::remove_file(self.meta(stem, "src.png"));
        let [sd, hd] = files(stem).map(|f| self.dir.join(f));
        if self.is_blank(stem) || !self.has(stem) {
            self.uncover(stem)?;
            let (img, factor) = self.original(stem).filter(|o| o.0.width() > 1 || o.0.height() > 1).unwrap_or_else(|| (RgbaImage::new(size.0 * 2, size.1 * 2), 2.0));
            let from_hd = factor == 2.0;
            save_picture(&img, if from_hd { &hd } else { &sd })?;
            self.match_size(stem, from_hd)?;
        }
        Ok(if hd.is_file() { hd } else { sd })
    }

    /// Remakes the other size from the one that was just changed.
    pub fn match_size(&self, stem: &str, from_hd: bool) -> Res<()> {
        self.make_size(stem, !from_hd)
    }

    /// Is `stem.png` byte for byte the standard picture a new skin is created with?
    pub fn is_standard(&self, stem: &str) -> bool {
        let file = format!("{stem}.png");
        fs::read(self.dir.join(&file)).is_ok_and(|b| catalog::TEMPLATE.iter().any(|(path, bytes)| path.rsplit('/').next() == Some(file.as_str()) && *bytes == b))
    }

    /// Pictures that exist in one size only. `true`: the @2x is missing. Subfolders count when
    /// skin.ini points at them; others are usually add-ons the game never reads.
    pub fn missing_sizes(&self) -> Vec<(String, bool)> {
        fn walk(dir: &Path, prefix: &str, out: &mut BTreeSet<String>) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    if !name.starts_with('.') {
                        walk(&e.path(), &format!("{prefix}{name}/"), out);
                    }
                } else if let Some((stem, ext)) = name.rsplit_once('.') {
                    if ext.eq_ignore_ascii_case("png") {
                        out.insert(format!("{prefix}{}", catalog::canonical(stem.trim_end_matches("@2x"))));
                    }
                }
            }
        }
        let mut stems = BTreeSet::new();
        walk(&self.dir, "", &mut stems);
        let ini = self.read_ini_loosely().replace('\\', "/").to_lowercase();
        stems.retain(|s| s.rsplit_once('/').is_none_or(|(dir, _)| ini.contains(&format!("{}/", dir.to_lowercase()))));
        // Blanks are invisible either way, and enlarging an untouched standard picture gains nothing.
        let missing = |stem: String| match (self.file(&stem), self.file(&format!("{stem}@2x"))) {
            (Some(p), None) if !is_tiny(&p) && !self.is_standard(&stem) => Some((stem, true)),
            (None, Some(p)) if !is_tiny(&p) => Some((stem, false)),
            _ => None,
        };
        stems.into_iter().filter_map(missing).collect()
    }

    /// Creates every missing size from the one that exists. Unreadable pictures are skipped and counted.
    // shortcut: runs on the UI thread; move to a background thread if big skins freeze the window too long.
    pub fn make_sizes(&self) -> (usize, usize) {
        let missing = self.missing_sizes();
        let made = missing.iter().filter(|(stem, hd)| self.make_size(stem, *hd).is_ok()).count();
        (made, missing.len() - made)
    }

    fn make_size(&self, stem: &str, hd: bool) -> Res<()> {
        let [sd_file, hd_file] = files(stem);
        let (from, to) = if hd { (sd_file, hd_file) } else { (hd_file, sd_file) };
        let from = self.dir.join(from);
        // Asked before decoding: a tiny file can unpack into gigabytes.
        let (w, h) = ctx(image::image_dimensions(&from), &from)?;
        fits(if hd { w.saturating_mul(2) } else { w }, if hd { h.saturating_mul(2) } else { h })?;
        let img = ctx(fs::read(&from), &from).and_then(|b| load_image(&b).map_err(|e| format!("{}: {e}", from.display())))?;
        let (w, h) = img.dimensions();
        let (w, h) = if w <= 1 && h <= 1 {
            (w, h) // A blank stays 1x1.
        } else if hd {
            (w * 2, h * 2)
        } else {
            (w.div_ceil(2), h.div_ceil(2))
        };
        // An element already edited has its record; a new one lets "Restore original" delete the file.
        if !self.is_edited(stem) {
            self.record(stem, "json", "null", &files(stem))?;
        }
        save_picture(&compose::resample(&img, w, h, hd), &self.dir.join(to))
    }

    pub(crate) fn meta(&self, stem: &str, ext: &str) -> PathBuf {
        self.dir.join(".editor").join(format!("{stem}.{ext}"))
    }

    fn backup(&self, file: &str) -> PathBuf {
        self.dir.join(".editor").join("backup").join(file)
    }

    fn keep_original(&self, file: &str) -> Res<()> {
        let (from, to) = (self.dir.join(file), self.backup(file));
        if from.is_file() && !to.exists() {
            ctx(fs::create_dir_all(to.parent().unwrap()), &to)?;
            ctx(fs::copy(&from, &to), &from)?;
        }
        Ok(())
    }

    /// Backs up `files` on the first change of `name` and writes the record that allows reverting.
    pub(crate) fn record(&self, name: &str, kind: &str, content: &str, files: &[String]) -> Res<()> {
        let record = self.meta(name, kind);
        if !record.is_file() {
            for file in files {
                self.keep_original(file)?;
            }
        }
        ctx(fs::create_dir_all(record.parent().unwrap()), &record)?;
        ctx(fs::write(&record, content), &record)
    }

    /// Puts every file back (or removes the ones we added). Safe to repeat: backups are
    /// dropped only after all files are back, and the record goes before them.
    pub(crate) fn restore(&self, files: &[String], record: &Path) -> Res<()> {
        for file in files {
            let (target, backup) = (self.dir.join(file), self.backup(file));
            if backup.is_file() {
                ctx(fs::copy(&backup, &target), &target)?;
            } else if target.is_file() {
                ctx(fs::remove_file(&target), &target)?;
            }
        }
        ctx(fs::remove_file(record), record)?;
        // Leftovers are harmless copies of what is now in place.
        for file in files {
            let _ = fs::remove_file(self.backup(file));
        }
        Ok(())
    }

    /// Does the skin itself have this picture, in any size?
    pub fn has(&self, stem: &str) -> bool {
        self.file(stem).is_some() || self.file(&format!("{stem}@2x")).is_some()
    }

    /// Animation frames of an element that exist in this skin. A frame has none of its own:
    /// `hit100-10` does not belong to `hit100-1`.
    pub fn frames(&self, stem: &str) -> Vec<String> {
        match catalog::animation_of(stem) {
            Some((base, sep)) if base == stem => self.animation(stem, sep),
            Some(_) => Vec::new(),
            None => self.animation(stem, "-"),
        }
    }

    /// Frames `base{sep}0`, `base{sep}1`… that exist, in the order the game plays them.
    pub fn animation(&self, base: &str, sep: &str) -> Vec<String> {
        (0..).map(|i| format!("{base}{sep}{i}")).take_while(|f| self.has(f)).collect()
    }

    /// Everything an operation on `stem` may touch: its frames, frames it hid before, and for a
    /// frame the whole animation around it.
    pub fn family(&self, stem: &str) -> BTreeSet<String> {
        let top = catalog::frame_parent(stem).unwrap_or(stem);
        let mut all: BTreeSet<String> = [stem.to_string(), top.to_string()].into();
        all.extend(self.frames(top));
        all.extend(self.hidden_frames(top));
        all
    }

    /// Appends pictures to an animation, each fitted to a `size` canvas. Returns the first new name.
    pub fn add_frames(&self, base: &str, sep: &str, images: &[RgbaImage], size: (u32, u32)) -> Res<String> {
        let start = self.animation(base, sep).len();
        for (i, img) in images.iter().enumerate() {
            let name = format!("{base}{sep}{}", start + i);
            // Only when the numbering of the skin had a hole.
            if self.has(&name) {
                return Err(trf!("{name} already exists after a gap in the numbering. Delete or rename it first", "{name} уже есть после пропуска в нумерации. Сначала удалите или переименуйте его"));
            }
            self.save(&name, img, Layer::fit(size.0, size.1, img.dimensions()))?;
        }
        Ok(format!("{base}{sep}{start}"))
    }

    /// Takes an element out of the skin, so the game shows its default. A frame takes only itself
    /// and the later ones move up; an element takes all its frames. `revert` brings the files back.
    pub fn delete(&self, stem: &str) -> Res<()> {
        let frames = self.frames(stem);
        self.hide_frames(stem, &frames)?;
        for name in std::iter::once(stem).chain(frames.iter().map(String::as_str)) {
            self.record(name, "json", "null", &files(name))?;
            for file in files(name) {
                let path = self.dir.join(file);
                if path.is_file() {
                    ctx(fs::remove_file(&path), &path)?;
                }
            }
            let _ = fs::remove_file(self.meta(name, "src.png"));
        }
        self.close_gap(stem)
    }

    /// `revert` for the user: a frame that disappears by it must not leave a hole in the animation.
    pub fn restore_original(&self, stem: &str) -> Res<()> {
        self.revert(stem)?;
        self.close_gap(stem)
    }

    fn close_gap(&self, stem: &str) -> Res<()> {
        let Some((base, sep)) = catalog::animation_of(stem).filter(|a| a.0 != stem) else { return Ok(()) };
        let Ok(gone) = stem[base.len() + sep.len()..].parse::<usize>() else { return Ok(()) };
        let mut i = gone;
        while !self.has(&format!("{base}{sep}{i}")) && self.has(&format!("{base}{sep}{}", i + 1)) {
            self.swap(&format!("{base}{sep}{i}"), &format!("{base}{sep}{}", i + 1))?;
            i += 1;
        }
        Ok(())
    }

    /// Exchanges two pictures together with their editor data and originals, so "Restore original"
    /// always means this picture and not whatever had its number first. Used to reorder animation frames.
    pub fn swap(&self, a: &str, b: &str) -> Res<()> {
        for name in [a, b] {
            self.release(name)?;
            if !self.is_edited(name) {
                self.record(name, "json", "null", &files(name))?;
            }
        }
        let ([a_sd, a_hd], [b_sd, b_hd]) = (files(a).map(|f| self.dir.join(f)), files(b).map(|f| self.dir.join(f)));
        for (x, y) in [(a_sd, b_sd), (a_hd, b_hd), (self.meta(a, "src.png"), self.meta(b, "src.png")), (self.meta(a, "json"), self.meta(b, "json")), (self.backup(&files(a)[0]), self.backup(&files(b)[0])), (self.backup(&files(a)[1]), self.backup(&files(b)[1]))] {
            let spare = x.with_extension("swap");
            let had_x = x.is_file();
            if had_x {
                ctx(fs::rename(&x, &spare), &x)?;
            }
            if y.is_file() {
                if let Err(e) = fs::rename(&y, &x) {
                    let _ = if had_x { fs::rename(&spare, &x) } else { Ok(()) };
                    return Err(format!("{}: {e}", y.display()));
                }
            }
            if had_x {
                ctx(fs::rename(&spare, &y), &y)?;
            }
        }
        Ok(())
    }

    /// Takes an element (with its frames) from another skin.
    pub fn import_element(&self, from: &Skin, stem: &str) -> Res<()> {
        let theirs = from.frames(stem);
        if !from.has(stem) && theirs.is_empty() {
            return Err(trf!("{stem}: that skin has no such image", "{stem}: в том скине нет такой картинки"));
        }
        // Our own extra frames must go too, or they would cover the imported picture.
        let mut others: BTreeSet<String> = theirs.into_iter().collect();
        others.extend(self.frames(stem));
        let others: Vec<String> = others.into_iter().collect();
        self.hide_frames(stem, &others)?;
        for name in std::iter::once(stem).chain(others.iter().map(String::as_str)) {
            self.record(name, "json", "null", &files(name))?;
            let _ = fs::remove_file(self.meta(name, "src.png"));
            for file in files(name) {
                let (source, target) = (from.dir.join(&file), self.dir.join(&file));
                if source.is_file() {
                    ctx(fs::copy(&source, &target), &source)?;
                } else if target.is_file() {
                    // Otherwise a leftover @2x would win over the imported picture.
                    ctx(fs::remove_file(&target), &target)?;
                }
            }
        }
        Ok(())
    }

    pub fn is_edited(&self, stem: &str) -> bool {
        self.meta(stem, "json").is_file()
    }

    pub fn saved_layer(&self, stem: &str) -> Option<(Layer, RgbaImage)> {
        let layer = serde_json::from_slice(&fs::read(self.meta(stem, "json")).ok()?).ok()?;
        Some((layer, load_image(&fs::read(self.meta(stem, "src.png")).ok()?).ok()?))
    }

    /// The element as it was before this editor touched it (never our own output).
    pub fn original(&self, stem: &str) -> Option<(RgbaImage, f32)> {
        let read = |p: PathBuf, factor: f32| Some((load_image(&fs::read(p).ok()?).ok()?, factor));
        let [sd, hd] = files(stem);
        let edited = self.is_edited(stem);
        let current = |f: &str, factor| if edited { None } else { read(self.dir.join(f), factor) };
        read(self.backup(&hd), 2.0)
            .or_else(|| read(self.backup(&sd), 1.0))
            .or_else(|| current(&hd, 2.0))
            .or_else(|| current(&sd, 1.0))
            .or_else(|| catalog::template_of(stem).and_then(|(bytes, factor)| Some((load_image(bytes).ok()?, factor as f32))))
    }

    /// Writes both sizes, keeping copies of whatever was there first.
    pub fn save(&self, stem: &str, src: &RgbaImage, layer: Layer) -> Res<()> {
        fits(layer.w.saturating_mul(2), layer.h.saturating_mul(2))?;
        self.release(stem)?;
        self.uncover(stem)?;
        let base = self.original(stem).map(|o| o.0);
        // The record goes first, so an interrupted save is still revertible.
        self.record(stem, "json", &serde_json::to_string(&layer).unwrap(), &files(stem))?;
        save_picture(src, &self.meta(stem, "src.png"))?;
        for (file, factor) in files(stem).iter().zip([1, 2]) {
            save_picture(&compose::render(src, base.as_ref(), layer, factor), &self.dir.join(file))?;
        }
        Ok(())
    }

    /// Hides an element: a transparent 1x1 picture for it and for every animation frame it has.
    pub fn blank(&self, stem: &str) -> Res<()> {
        let frames = self.frames(stem);
        self.hide_frames(stem, &frames)?;
        for name in std::iter::once(stem).chain(frames.iter().map(String::as_str)) {
            self.record(name, "json", "null", &files(name))?;
            let _ = fs::remove_file(self.meta(name, "src.png"));
            for file in files(name) {
                save_picture(&RgbaImage::new(1, 1), &self.dir.join(file))?;
            }
        }
        Ok(())
    }

    pub fn is_blank(&self, stem: &str) -> bool {
        self.image(stem).is_some_and(|(img, _)| img.width() <= 1 && img.height() <= 1 && img.pixels().all(|p| p[3] == 0))
    }

    /// Blank frames would keep covering a new picture of the element, so they go.
    fn uncover(&self, stem: &str) -> Res<()> {
        for frame in self.hidden_frames(stem).into_iter().filter(|f| self.is_blank(f)) {
            for file in files(&frame) {
                let path = self.dir.join(file);
                if path.is_file() {
                    ctx(fs::remove_file(&path), &path)?;
                }
            }
        }
        Ok(())
    }

    /// Frames that were blanked, replaced or deleted together with `stem`; `revert` returns them with it.
    fn hidden_frames(&self, stem: &str) -> Vec<String> {
        let list: Vec<String> = fs::read(self.meta(stem, "frames")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // The list used to live in the record itself.
        let record: Option<serde_json::Value> = fs::read(self.meta(stem, "json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let old = record.as_ref().and_then(|r| r.get("blank")?.as_array()).into_iter().flatten().filter_map(|v| v.as_str()).map(String::from);
        let all: BTreeSet<String> = list.into_iter().chain(old).filter(|f| f != stem && inside(f)).collect();
        all.into_iter().collect()
    }

    /// Adds to the list above, so doing two such things in a row forgets nothing.
    fn hide_frames(&self, stem: &str, frames: &[String]) -> Res<()> {
        let mut all: BTreeSet<String> = self.hidden_frames(stem).into_iter().collect();
        all.extend(frames.iter().cloned());
        if all.is_empty() { Ok(()) } else { self.write_hidden(stem, &all) }
    }

    fn write_hidden(&self, stem: &str, all: &BTreeSet<String>) -> Res<()> {
        let path = self.meta(stem, "frames");
        ctx(fs::create_dir_all(path.parent().unwrap()), &path)?;
        ctx(fs::write(&path, serde_json::to_string(all).unwrap()), &path)
    }

    /// A frame that gets its own picture stops following its element.
    fn release(&self, frame: &str) -> Res<()> {
        let Some(parent) = catalog::frame_parent(frame) else { return Ok(()) };
        let mut all: BTreeSet<String> = self.hidden_frames(parent).into_iter().collect();
        if !all.remove(frame) {
            return Ok(());
        }
        if self.is_edited(parent) && self.saved_layer(parent).is_none() {
            self.record(parent, "json", "null", &files(parent))?;
        }
        self.write_hidden(parent, &all)
    }

    /// Restores the files that existed before the first change and removes the ones we added.
    pub fn revert(&self, stem: &str) -> Res<()> {
        for frame in self.hidden_frames(stem) {
            self.revert(&frame)?;
        }
        if self.is_edited(stem) {
            self.restore(&files(stem), &self.meta(stem, "json"))?;
        }
        for ext in ["src.png", "frames"] {
            let _ = fs::remove_file(self.meta(stem, ext));
        }
        Ok(())
    }

    /// Every file, backup and record of these elements as they are now.
    pub fn snapshot(&self, stems: &BTreeSet<String>) -> Res<Snapshot> {
        Snapshot::take(stems.iter().flat_map(|stem| {
            let own = files(stem).into_iter().flat_map(|f| [self.dir.join(&f), self.backup(&f)]);
            own.chain(["json", "src.png", "frames"].map(|e| self.meta(stem, e))).collect::<Vec<_>>()
        }))
    }

    /// Has the picture of this element, or the one placed on it, changed since `then`?
    pub fn redrawn(&self, stem: &str, then: &Snapshot) -> bool {
        let [sd, hd] = files(stem).map(|f| self.dir.join(f));
        [sd, hd, self.meta(stem, "src.png")].iter().any(|path| then.0.iter().any(|(p, bytes)| p == path && *bytes != fs::read(path).ok()))
    }

    /// The same for sounds.
    pub fn snapshot_sounds(&self, names: &[String]) -> Res<Snapshot> {
        Snapshot::take(names.iter().flat_map(|name| {
            let own = crate::sound::EXTENSIONS.iter().map(|e| format!("{name}.{e}")).flat_map(|f| [self.dir.join(&f), self.backup(&f)]);
            own.chain([self.meta(name, "sound")]).collect::<Vec<_>>()
        }))
    }

    pub fn read_ini(&self) -> Res<String> {
        let p = self.dir.join("skin.ini");
        match fs::read(&p) {
            // Notepad may put a byte order mark in front, which would hide the first header.
            Ok(b) => String::from_utf8(b).map(|t| t.trim_start_matches('\u{feff}').to_string()).map_err(|_| tr!("skin.ini is not UTF-8: editing is off so the file is not damaged", "skin.ini не в UTF-8: редактирование отключено, чтобы не испортить файл").into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// For reading settings only: an old encoding spoils comments, not keys.
    pub fn read_ini_loosely(&self) -> String {
        fs::read(self.dir.join("skin.ini")).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).unwrap_or_default()
    }

    pub fn write_ini(&self, text: &str) -> Res<()> {
        self.keep_original("skin.ini")?;
        let p = self.dir.join("skin.ini");
        ctx(fs::write(&p, text), &p)
    }
}

pub fn default_ini(name: &str) -> String {
    format!("[General]\r\nName: {name}\r\nAuthor: \r\nVersion: latest\r\n\r\n[Colours]\r\nCombo1: 255,192,0\r\nCombo2: 0,202,0\r\nCombo3: 18,124,255\r\nCombo4: 242,24,57\r\n")
}

fn section_of(line: &str) -> Option<&str> {
    // Skins often comment their headers: `[Fonts]    // Number files`.
    line.split("//").next()?.trim().strip_prefix('[')?.strip_suffix(']')
}

fn value_of<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let line = line.split("//").next()?;
    let (k, v) = line.split_once(':')?;
    k.trim().eq_ignore_ascii_case(key).then(|| v.trim())
}

/// How many `[Mania]` sections there are: a key may belong to any of them.
pub fn mania_sections(text: &str) -> usize {
    text.lines().filter_map(section_of).filter(|s| s.eq_ignore_ascii_case("Mania")).count()
}

/// The `[Mania]` section written for this key count (each count has its own), or nothing.
pub fn mania_section(text: &str, keys: usize) -> String {
    let mut sections: Vec<String> = Vec::new();
    let mut mania = false;
    for line in text.lines() {
        if let Some(s) = section_of(line) {
            mania = s.eq_ignore_ascii_case("Mania");
            if mania {
                sections.push(String::new());
            }
        }
        if let (true, Some(section)) = (mania, sections.last_mut()) {
            section.push_str(line);
            section.push('\n');
        }
    }
    sections.into_iter().find(|s| ini_get(s, "Mania", "Keys").and_then(|k| k.parse().ok()) == Some(keys)).unwrap_or_default()
}

pub fn ini_get<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines() {
        match section_of(line) {
            Some(s) => inside = s.eq_ignore_ascii_case(section),
            None if inside => {
                if let Some(v) = value_of(line, key) {
                    return Some(v);
                }
            }
            None => {}
        }
    }
    None
}

/// Replaces the key in the section, or adds it (and the section) when missing.
pub fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let entry = format!("{key}: {value}");
    let start = lines.iter().position(|l| section_of(l).is_some_and(|s| s.eq_ignore_ascii_case(section)));
    match start {
        Some(start) => {
            let end = lines[start + 1..].iter().position(|l| section_of(l).is_some()).map_or(lines.len(), |i| start + 1 + i);
            match (start + 1..end).find(|&i| value_of(&lines[i], key).is_some()) {
                Some(i) => lines[i] = entry,
                None => lines.insert(start + 1, entry),
            }
        }
        None => lines.extend([String::new(), format!("[{section}]"), entry]),
    }
    lines.join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_save_revert() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-test-{}", std::process::id()));
        let skin = Skin::create(&root, "t", Template::FULL).unwrap();
        assert!(Skin::create(&root, "t", Template::FULL).is_err(), "must not overwrite a skin");
        assert!(Skin::create(&root, "..\\x", Template::FULL).is_err());
        let before = fs::read(skin.dir.join("hit100.png")).unwrap();
        let red = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        let layer = Layer::fit(10, 8, (4, 4));
        skin.save("hit100", &red, layer).unwrap();
        skin.save("hit100", &red, layer).unwrap();
        assert_eq!(skin.image("hit100").unwrap().0.dimensions(), (20, 16));
        assert_eq!(skin.image("hit100").unwrap().1, 2.0);
        assert_eq!(skin.saved_layer("hit100").unwrap().0, layer);
        let size = |f: &str| load_image(&fs::read(skin.dir.join(f)).unwrap()).unwrap().width();
        assert_eq!(size("mania-key1@2x.png") / 2, size("mania-key1.png"));
        assert!(catalog::elements().iter().all(|e| e.name != "mania-note1L" && !e.name.contains("@2x")));
        skin.revert("hit100").unwrap();
        assert_eq!(fs::read(skin.dir.join("hit100.png")).unwrap(), before);
        assert!(skin.file("hit100@2x").is_none() && !skin.is_edited("hit100"));
        // Blanking works for elements that exist only in the skin, too, and can be undone.
        skin.blank("mania-note1T").unwrap();
        assert!(skin.is_blank("mania-note1T") && skin.saved_layer("mania-note1T").is_none());
        fs::write(skin.dir.join("hit100-0.png"), &before).unwrap();
        skin.blank("hit100").unwrap();
        assert!(skin.is_blank("hit100") && skin.is_blank("hit100-0"));
        // Reverting the element brings its frames back too.
        skin.revert("hit100").unwrap();
        assert_eq!(fs::read(skin.dir.join("hit100-0.png")).unwrap(), before);
        skin.revert("hit100").unwrap();
        skin.revert("mania-note1T").unwrap();
        assert_eq!(fs::read(skin.dir.join("hit100.png")).unwrap(), before);
        assert!(skin.file("mania-note1T").is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn failed_revert_keeps_the_original() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-revert-{}", std::process::id()));
        let skin = Skin::create(&root, "t", Template::FULL).unwrap();
        let (sd, hd) = (skin.dir.join("hit100.png"), skin.dir.join("hit100@2x.png"));
        fs::copy(&sd, &hd).unwrap();
        let before = fs::read(&sd).unwrap();
        skin.save("hit100", &RgbaImage::new(2, 2), Layer::fit(4, 4, (2, 2))).unwrap();
        let lock = |on: bool| {
            let mut p = fs::metadata(&hd).unwrap().permissions();
            p.set_readonly(on);
            fs::set_permissions(&hd, p).unwrap();
        };
        lock(true);
        assert!(skin.revert("hit100").is_err());
        assert!(skin.revert("hit100").is_err());
        lock(false);
        skin.revert("hit100").unwrap();
        assert_eq!((fs::read(&sd).unwrap(), fs::read(&hd).unwrap()), (before.clone(), before));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn imports_from_another_skin() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-import-{}", std::process::id()));
        let (a, b) = (Skin::create(&root, "a", Template::FULL).unwrap(), Skin::create(&root, "b", Template::FULL).unwrap());
        let before = fs::read(a.dir.join("cursor.png")).unwrap();
        fs::write(a.dir.join("cursor@2x.png"), "mine").unwrap();
        fs::write(b.dir.join("cursor.png"), "theirs").unwrap();
        fs::write(b.dir.join("cursor-0.png"), "frame").unwrap();
        a.import_element(&b, "cursor").unwrap();
        assert_eq!(fs::read(a.dir.join("cursor.png")).unwrap(), b"theirs");
        assert!(a.file("cursor@2x").is_none() && a.file("cursor-0").is_some());
        assert!(a.saved_layer("cursor").is_none());
        a.revert("cursor").unwrap();
        assert_eq!(fs::read(a.dir.join("cursor.png")).unwrap(), before);
        assert_eq!(fs::read(a.dir.join("cursor@2x.png")).unwrap(), b"mine");
        assert!(a.file("cursor-0").is_none());
        assert!(a.import_element(&b, "no-such").is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn animation_frames() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-anim-{}", std::process::id()));
        let skin = Skin::create(&root, "t", Template::FULL).unwrap();
        let red = RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
        assert_eq!(skin.add_frames("hit100", "-", &[red.clone(), red.clone()], (4, 4)).unwrap(), "hit100-0");
        assert_eq!(skin.add_frames("hit100", "-", &[red], (4, 4)).unwrap(), "hit100-2");
        assert_eq!(skin.animation("hit100", "-").len(), 3);
        skin.delete("hit100-2").unwrap();
        assert_eq!(skin.animation("hit100", "-").len(), 2);
        // A frame the skin came with can be brought back after removing it.
        let before = fs::read(skin.dir.join("sliderb0.png")).unwrap();
        skin.delete("sliderb0").unwrap();
        assert_eq!(skin.animation("sliderb", "").len(), 9, "later frames move up");
        // The freed last number now holds the original of the deleted frame.
        skin.revert("sliderb9").unwrap();
        assert_eq!(fs::read(skin.dir.join("sliderb9.png")).unwrap(), before);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn makes_missing_sizes() {
        let dir = std::env::temp_dir().join(format!("osu-skin-editor-sizes-{}", std::process::id()));
        fs::create_dir_all(dir.join("fonts")).unwrap();
        let png = |f: &str, w, h| RgbaImage::new(w, h).save(dir.join(f)).unwrap();
        png("a.png", 10, 6);
        png("b@2x.png", 11, 8);
        png("blank.png", 1, 1);
        png("fonts/score-0.png", 4, 4);
        fs::write(dir.join("junk.png"), "junk").unwrap();
        fs::write(dir.join("skin.ini"), "[Fonts]\r\nScorePrefix: Fonts\\score\r\n").unwrap();
        fs::create_dir_all(dir.join("addons")).unwrap();
        png("addons/extra.png", 4, 4);
        let skin = Skin::open(&dir).unwrap();
        assert_eq!(skin.make_sizes(), (3, 1), "the broken file is counted");
        assert!(!dir.join("addons/extra@2x.png").exists(), "the game never reads this folder");
        let size = |f: &str| image::image_dimensions(dir.join(f)).unwrap();
        assert_eq!((size("a@2x.png"), size("b.png")), ((20, 12), (6, 4)));
        assert_eq!(size("fonts/score-0@2x.png"), (8, 8));
        assert!(skin.file("blank@2x").is_none(), "blanks are left alone");
        assert_eq!(skin.missing_sizes(), [("junk".to_string(), true)]);
        skin.revert("a").unwrap();
        assert!(skin.file("a").is_some() && skin.file("a@2x").is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn swaps_frames() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-swap-{}", std::process::id()));
        let skin = Skin::create(&root, "t", Template::FULL).unwrap();
        let img = |w| RgbaImage::from_pixel(w, 4, image::Rgba([255; 4]));
        skin.add_frames("hit100", "-", &[img(4), img(2)], (8, 8)).unwrap();
        let read = |f: &str| fs::read(skin.dir.join(f)).unwrap();
        let (first, second) = (read("hit100-0.png"), read("hit100-1.png"));
        skin.swap("hit100-0", "hit100-1").unwrap();
        assert_eq!((read("hit100-0.png"), read("hit100-1.png")), (second, first));
        // The editable source moves with its picture.
        assert_eq!(skin.saved_layer("hit100-0").unwrap().1.width(), 2);
        // Restoring means this picture, wherever it has moved.
        let before = read("sliderb0.png");
        skin.swap("sliderb0", "sliderb1").unwrap();
        skin.revert("sliderb1").unwrap();
        assert_eq!(read("sliderb1.png"), before, "it keeps its new place");
        assert_ne!(read("sliderb0.png"), before);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_commented_headers() {
        let ini = "[General]    // Misc\r\nName: a\r\n[Fonts]// numbers\r\nScoreOverlap: 8   // px\r\n";
        assert_eq!(ini_get(ini, "Fonts", "ScoreOverlap"), Some("8"));
        assert_eq!(ini_set(ini, "Fonts", "ScoreOverlap", "9").matches("[Fonts]").count(), 1);
    }

    #[test]
    fn finds_the_mania_section() {
        let ini = "[General]\nName: a\n[Mania]\nKeys: 4\nHitPosition: 1\n[Mania]\nKeys: 7\nHitPosition: 2\n[Fonts]\n";
        assert_eq!(ini_get(&mania_section(ini, 7), "Mania", "HitPosition"), Some("2"));
        assert!(mania_section(ini, 5).is_empty());
    }

    #[test]
    fn edits_outside_and_reverts() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-outside-{}", std::process::id()));
        let skin = Skin::create(&root, "t", Template { full: false, modes: [false, false, false, true] }).unwrap();
        assert!(skin.file("hitcircle").is_none(), "a mania skin has no circles");
        let path = skin.open_for_editing("hitcircle", (128, 128)).unwrap();
        assert!(path.is_file() && skin.file("hitcircle").is_some() && skin.file("hitcircle@2x").is_some());
        // The other program saves a new picture, the other size follows.
        let suffix = path.to_string_lossy().ends_with("@2x.png");
        RgbaImage::new(40, 20).save(&path).unwrap();
        skin.match_size("hitcircle", suffix).unwrap();
        let other = if suffix { "hitcircle.png" } else { "hitcircle@2x.png" };
        assert_eq!(image::image_dimensions(skin.dir.join(other)).unwrap(), if suffix { (20, 10) } else { (80, 40) });
        skin.revert("hitcircle").unwrap();
        assert!(skin.file("hitcircle").is_none() && skin.file("hitcircle@2x").is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    /// Root and a skin with frames hit100-0..2 of widths 10, 11, 12.
    fn animated(tag: &str) -> (PathBuf, Skin) {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-{tag}-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let skin = Skin::open(&root).unwrap();
        for i in 0..3 {
            RgbaImage::from_pixel(10 + i, 4, image::Rgba([255; 4])).save(root.join(format!("hit100-{i}.png"))).unwrap();
        }
        RgbaImage::from_pixel(9, 4, image::Rgba([255; 4])).save(root.join("hit100.png")).unwrap();
        (root, skin)
    }

    fn widths(skin: &Skin) -> Vec<u32> {
        skin.animation("hit100", "-").iter().map(|f| skin.image(f).unwrap().0.width()).collect()
    }

    #[test]
    fn redrawn_frames_survive_their_element() {
        let (root, skin) = animated("survive");
        let red = RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        skin.blank("hit100").unwrap();
        skin.save("hit100-0", &red, Layer::fit(20, 20, (2, 2))).unwrap();
        skin.save("hit100", &red, Layer::fit(30, 30, (2, 2))).unwrap();
        assert_eq!(widths(&skin), [40], "the redrawn frame stays, blank ones no longer cover the picture");
        // Two imports in a row still remember our own frames.
        let other = {
            fs::create_dir_all(root.join("other")).unwrap();
            Skin::open(root.join("other")).unwrap()
        };
        red.save(other.dir.join("hit100.png")).unwrap();
        skin.revert("hit100").unwrap();
        skin.revert("hit100-0").unwrap();
        assert_eq!(widths(&skin), [10, 11, 12]);
        skin.import_element(&other, "hit100").unwrap();
        skin.import_element(&other, "hit100").unwrap();
        assert!(widths(&skin).is_empty());
        skin.revert("hit100").unwrap();
        assert_eq!((widths(&skin), skin.image("hit100").unwrap().0.width()), (vec![10, 11, 12], 9));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn delete_and_snapshot() {
        let (root, skin) = animated("delete");
        // A middle frame leaves no hole; the whole element takes its frames along.
        skin.delete("hit100-1").unwrap();
        assert_eq!(widths(&skin), [10, 12]);
        let before = skin.snapshot(&skin.family("hit100")).unwrap();
        skin.delete("hit100").unwrap();
        assert!(!skin.has("hit100") && widths(&skin).is_empty());
        before.restore().unwrap();
        assert!(skin.has("hit100"));
        assert_eq!(widths(&skin), [10, 12]);
        skin.delete("hit100").unwrap();
        skin.revert("hit100").unwrap();
        assert!(skin.has("hit100") && skin.has("hit100-0"));
        // Restoring an added middle frame closes the hole as well.
        let red = RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
        skin.add_frames("followpoint", "-", &[red.clone(), red.clone(), red], (8, 8)).unwrap();
        skin.restore_original("followpoint-1").unwrap();
        assert_eq!(skin.animation("followpoint", "-").len(), 2);
        assert!(!skin.has("followpoint-2"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn long_animations_blank_editing_and_jpg() {
        let (root, skin) = animated("misc");
        let white = RgbaImage::from_pixel(8, 8, image::Rgba([255; 4]));
        for i in 3..12 {
            white.save(root.join(format!("hit100-{i}.png"))).unwrap();
        }
        // hit100-10 is not a frame of hit100-1.
        skin.blank("hit100-1").unwrap();
        assert!(skin.is_blank("hit100-1") && !skin.is_blank("hit100-10"));
        // Another program gets a real picture, not the 1x1 one.
        skin.blank("hit100").unwrap();
        let path = skin.open_for_editing("hit100", (64, 64)).unwrap();
        assert!(image::image_dimensions(path).unwrap().0 > 1);
        assert!(widths(&skin).is_empty(), "blank frames would hide it");
        // The menu background is a .jpg for the game.
        skin.save("menu-background", &white, Layer::fit(16, 8, (8, 8))).unwrap();
        assert!(root.join("menu-background.jpg").is_file() && !root.join("menu-background.png").exists());
        assert!(skin.stems().contains("menu-background") && skin.image("menu-background").is_some());
        skin.revert("menu-background").unwrap();
        assert!(!skin.has("menu-background"));
        fs::write(root.join("skin.ini"), "\u{feff}[General]\r\nName: a\r\n").unwrap();
        assert_eq!(ini_get(&skin.read_ini().unwrap(), "General", "Name"), Some("a"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn other_capitals_and_huge_pictures() {
        let dir = std::env::temp_dir().join(format!("osu-skin-editor-caps-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for name in ["HitCircle.png", "HIT300-0@2X.PNG", "SliderB3.png", "My-Own.png"] {
            RgbaImage::new(4, 4).save_with_format(dir.join(name), image::ImageFormat::Png).unwrap();
        }
        let skin = Skin::open(&dir).unwrap();
        let stems = skin.stems();
        assert!(["hitcircle", "sliderb3", "My-Own"].iter().all(|s| stems.contains(*s)), "{stems:?}");
        // Doubling this would take gigabytes: it is skipped, not attempted.
        image::GrayImage::new(6000, 10).save(dir.join("cursor.png")).unwrap();
        assert_eq!(skin.make_sizes().1, 1);
        assert!(skin.save("cursor", &RgbaImage::new(1, 1), Layer::fit(5000, 10, (1, 1))).is_err());
        fs::write(dir.join("skin.ini"), b"[Fonts] // \xef\xf0\r\nScorePrefix: fonts\\num\r\n").unwrap();
        assert!(skin.read_ini().is_err());
        assert_eq!(ini_get(&skin.read_ini_loosely(), "Fonts", "ScorePrefix"), Some("fonts\\num"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stays_inside_the_skin() {
        let skin = Skin::open(std::env::temp_dir()).unwrap();
        for name in ["\\\\host\\share\\x", "//host/share/x", "C:/x", "/x", "a/../../x"] {
            assert!(!inside(name) && skin.file(name).is_none(), "{name}");
        }
        assert!(inside("fonts/score-0"));
    }

    #[test]
    fn ini_edit() {
        let t = "[General]\nName: a // c\n[Colours]\nCombo1: 1,2,3\n";
        assert_eq!(ini_get(t, "general", "name"), Some("a"));
        let t = ini_set(t, "Colours", "Combo1", "4,5,6");
        let t = ini_set(&t, "Fonts", "ScorePrefix", "x");
        assert_eq!(ini_get(&t, "Colours", "Combo1"), Some("4,5,6"));
        assert_eq!(ini_get(&t, "Fonts", "ScorePrefix"), Some("x"));
        assert_eq!(ini_get(&t, "General", "Name"), Some("a"));
    }
}
