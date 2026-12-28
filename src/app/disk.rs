//! The single way the app changes picture and sound files: undoable, redoable, and rolled back when
//! it fails half way.
use super::{App, Edit};
use crate::{catalog, skin::{self, Skin, Snapshot}};
use std::collections::BTreeSet;

/// One Ctrl+Z or Ctrl+Y: how things were on the other side of a change.
// shortcut: kept in memory; spill to .editor if long sessions with huge pictures need too much of it.
pub struct Step {
    name: String,
    /// Elements whose files are in `files`.
    stems: BTreeSet<String>,
    files: Option<Snapshot>,
    /// Placements in the editor.
    edits: Vec<(String, Option<Edit>)>,
    /// Keys of [Fonts] in skin.ini and their values.
    pub fonts: Vec<(&'static str, String)>,
}

impl Step {
    /// A change of placement only; nothing on disk is touched.
    pub fn edit(name: String, old: Option<Edit>) -> Self {
        Step { name: name.clone(), stems: BTreeSet::new(), files: None, edits: vec![(name, old)], fonts: Vec::new() }
    }
}

impl App {
    pub(super) fn push_undo(&mut self, step: Step) {
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
    }

    /// Runs `op`, which may touch the files of `stems`. A placement in the editor is dropped
    /// when the picture under it changed. On an error everything is put back.
    pub(super) fn on_disk<T>(&mut self, name: &str, stems: BTreeSet<String>, op: impl FnOnce(&Skin) -> Result<T, String>) -> Result<T, String> {
        let files = self.skin.as_ref().ok_or_else(String::new)?.snapshot(&stems)?;
        self.change(name, stems, files, None, op)
    }

    /// The same for sounds.
    pub(super) fn on_sounds<T>(&mut self, names: &[String], op: impl FnOnce(&Skin) -> Result<T, String>) -> Result<T, String> {
        let files = self.skin.as_ref().ok_or_else(String::new)?.snapshot_sounds(names)?;
        self.change("", BTreeSet::new(), files, None, op)
    }

    /// `files` is what to go back to if `op` fails. Undo goes back to `before` when another program
    /// had already changed the files by now.
    pub(super) fn change<T>(&mut self, name: &str, stems: BTreeSet<String>, files: Snapshot, before: Option<Snapshot>, op: impl FnOnce(&Skin) -> Result<T, String>) -> Result<T, String> {
        let skin = self.skin.as_ref().ok_or_else(String::new)?;
        let result = op(skin);
        let failed = match &result {
            Ok(_) => None,
            Err(e) => match files.restore() {
                Ok(()) => return result,
                Err(also) => Some(format!("{e}; {also}")),
            },
        };
        if let Some((name, old)) = self.pending.take() {
            self.push_undo(Step::edit(name, old));
        }
        // After a rollback that failed too, the step stays: Ctrl+Z tries again once the file is free.
        let files = before.unwrap_or(files);
        let Some(skin) = &self.skin else { return result };
        let edits: Vec<_> = stems.iter().map(|s| (s.clone(), self.edits.get(s).cloned())).collect();
        self.edits.retain(|s, _| !stems.contains(s) || !skin.redrawn(s, &files));
        self.push_undo(Step { name: name.to_string(), stems: stems.clone(), files: Some(files), edits, fonts: Vec::new() });
        self.refresh();
        self.rewatch(&stems);
        failed.map_or(result, Err)
    }

    /// Every file `op` on this one element may touch.
    pub(super) fn family(&self, stem: &str) -> BTreeSet<String> {
        self.skin.as_ref().map(|s| s.family(stem)).unwrap_or_default()
    }

    pub(super) fn save_one(&mut self, name: &str) -> Result<(), String> {
        let Some(edit) = self.edits.get(name).cloned() else { return Ok(()) };
        let stems = self.family(name);
        // Unsaved work on neighbouring frames has nothing to do with this save.
        let others: Vec<(String, Edit)> = stems.iter().filter(|s| *s != name).filter_map(|s| Some((s.clone(), self.edits.get(s)?.clone()))).collect();
        self.on_disk(name, stems, |skin| skin.save(name, &edit.src, edit.layer))?;
        self.edits.extend(others);
        self.edits.insert(name.to_string(), Edit { dirty: false, ..edit });
        Ok(())
    }

    /// Goes to the state in `step` and returns the way back. If files cannot be written the step is
    /// handed back, because it may hold the only copy of a picture.
    fn travel(&mut self, step: Step) -> Result<Step, Box<(Step, String)>> {
        let mut back = Step { name: step.name.clone(), stems: step.stems.clone(), files: None, edits: Vec::new(), fonts: Vec::new() };
        if let Some(files) = &step.files {
            match files.again().and_then(|now| files.restore().map(|()| now)) {
                Ok(now) => back.files = Some(now),
                Err(e) => return Err(Box::new((step, e))),
            }
        }
        for (stem, old) in step.edits {
            let now = match old {
                // Without files in the step the picture on disk is a different one.
                Some(e) => self.edits.insert(stem.clone(), Edit { dirty: e.dirty || step.files.is_none(), ..e }),
                None => self.edits.remove(&stem),
            };
            back.edits.push((stem, now));
        }
        if let Ok(text) = &mut self.ini {
            for (key, value) in step.fonts {
                back.fonts.push((key, skin::ini_get(text, "Fonts", key).unwrap_or("0").to_string()));
                *text = skin::ini_set(text, "Fonts", key, &value);
            }
            self.ini_dirty = *text != self.ini_disk;
        }
        Ok(back)
    }

    pub(super) fn undo_step(&mut self) {
        if let Some((name, old)) = self.pending.take() {
            self.push_undo(Step::edit(name, old));
        }
        if let Some(step) = self.undo.pop() {
            self.walk(step, false);
        }
    }

    pub(super) fn redo_step(&mut self) {
        if let Some(step) = self.redo.pop() {
            self.walk(step, true);
        }
    }

    fn walk(&mut self, step: Step, forward: bool) {
        let (name, on_disk, stems) = (step.name.clone(), step.files.is_some(), step.stems.clone());
        let (from, to) = if forward { (true, false) } else { (false, true) };
        let result = match self.travel(step) {
            Ok(back) => {
                if to { self.redo.push(back) } else { self.undo.push(back) }
                Ok(())
            }
            Err(failed) => {
                let (step, e) = *failed;
                if from { self.redo.push(step) } else { self.undo.push(step) }
                Err(e)
            }
        };
        self.base = None;
        if on_disk {
            self.refresh();
            self.rewatch(&stems);
            let what = if name.is_empty() { tr!("the last change", "последнее изменение").to_string() } else { name.clone() };
            self.say(result.map(|()| if forward { trf!("Done again: {what}", "Повторено: {what}") } else { trf!("Undone: {what}. Ctrl+Y does it again", "Отменено: {what}. Повторить: Ctrl+Y") }));
        }
        if !name.is_empty() {
            self.selected = Some(name);
        }
    }

    /// Runs `op`, which may take this frame out. The later ones then move up, and their unsaved
    /// placements go with them.
    pub(super) fn take_out(&mut self, name: &str, op: impl FnOnce(&Skin) -> Result<(), String>) -> Result<(), String> {
        let frames = |app: &Self| app.skin.as_ref().zip(catalog::animation_of(name)).map(|(s, (base, sep))| s.animation(base, sep)).unwrap_or_default();
        let old = frames(self);
        let from = old.iter().position(|f| f == name).unwrap_or(old.len());
        let later: Vec<Option<Edit>> = old.iter().skip(from + 1).map(|f| self.edits.get(f).cloned()).chain([None]).collect();
        self.on_disk(name, self.family(name), op)?;
        if frames(self).len() < old.len() {
            for (frame, edit) in old[from..].iter().zip(later) {
                match edit {
                    Some(e) => self.edits.insert(frame.clone(), e),
                    None => self.edits.remove(frame),
                };
            }
        }
        Ok(())
    }

    pub(super) fn delete(&mut self, name: &str) {
        let result = self.take_out(name, |skin| skin.delete(name));
        self.say(result.map(|()| trf!("{name}: deleted, the game shows its default. Undo with Ctrl+Z", "{name}: удалён, игра покажет стандартный. Вернуть: Ctrl+Z")));
    }

    /// Puts a deleted element back, or adds the standard picture of one the skin never had.
    pub(super) fn bring_back(&mut self, name: &str) {
        let mut stems = self.family(name);
        let same = |stem: &str| stem == name || catalog::frame_parent(stem) == Some(name);
        stems.extend(catalog::TEMPLATE.iter().map(|t| catalog::split(t.0.rsplit('/').next().unwrap()).0).filter(|s| same(s)).map(String::from));
        let result = self.on_disk(name, stems, |skin| {
            if skin.is_edited(name) {
                skin.revert(name)?;
            }
            if !skin.has(name) && skin.frames(name).is_empty() {
                skin.add_standard(|path| same(catalog::split(path.rsplit('/').next().unwrap()).0))?;
            }
            Ok(())
        });
        self.say(result.map(|()| trf!("{name}: back in the skin", "{name}: снова в скине")));
    }

    /// Adds every standard picture of one mode, for a skin made without it.
    pub(super) fn add_mode(&mut self, folder: &str) {
        let pick = |path: &str| path.split('/').next() == Some(folder);
        let stems = catalog::TEMPLATE.iter().filter(|t| pick(t.0)).map(|t| catalog::split(t.0.rsplit('/').next().unwrap()).0.to_string()).collect();
        let result = self.on_disk("", stems, |skin| skin.add_standard(pick));
        self.say(result.map(|added| trf!("Elements added: {}", "Добавлено элементов: {}", added.len())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::Layer;
    use image::{Rgba, RgbaImage};

    fn picture(width: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, 4, Rgba([200, 40, 90, 255]))
    }

    /// The app with a skin that has hit100 (9 wide) and frames 10 and 11 wide.
    fn start(tag: &str) -> (std::path::PathBuf, egui::Context, App) {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-app-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for (name, width) in [("hit100", 9), ("hit100-0", 10), ("hit100-1", 11)] {
            picture(width).save(root.join(format!("{name}.png"))).unwrap();
        }
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.open(Skin::open(&root));
        app.selected = Some("hit100".into());
        app.prepare(&ctx);
        (root, ctx, app)
    }

    fn width(app: &App, name: &str) -> Option<u32> {
        app.skin.as_ref().unwrap().image(name).map(|i| i.0.width())
    }

    #[test]
    fn undo_gives_back_exactly_what_was_there() {
        let (root, ctx, mut app) = start("undo");
        // Something drawn in another program: neither the original nor our own output.
        app.on_disk("hit100", app.family("hit100"), |skin| skin.open_for_editing("hit100", (9, 4))).unwrap();
        picture(33).save(root.join("hit100@2x.png")).unwrap();
        app.add_layer(&ctx, "hit100".into(), picture(5), Layer::fit(20, 4, (5, 4)));
        app.save_one("hit100").unwrap();
        assert_eq!((width(&app, "hit100"), app.unsaved()), (Some(40), 0));
        app.undo_step();
        assert_eq!((width(&app, "hit100"), app.unsaved()), (Some(33), 1), "the drawing is back, the layer waits unsaved");
        app.undo_step();
        assert!(app.edits.is_empty());

        // Blank and delete take the saved placement with them and return it.
        app.add_layer(&ctx, "hit100".into(), picture(5), Layer::fit(20, 4, (5, 4)));
        app.save_one("hit100").unwrap();
        app.on_disk("hit100", app.family("hit100"), |skin| skin.blank("hit100")).unwrap();
        assert!(app.edits.is_empty() && width(&app, "hit100-1") == Some(1));
        app.undo_step();
        assert_eq!((width(&app, "hit100"), width(&app, "hit100-1")), (Some(40), Some(11)));
        assert!(app.edits.contains_key("hit100") && app.skin.as_ref().unwrap().saved_layer("hit100").is_some());
        app.delete("hit100");
        assert!(!app.present("hit100"));
        app.undo_step();
        assert_eq!(width(&app, "hit100"), Some(40));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn failure_changes_nothing_and_neighbours_stay() {
        let (root, ctx, mut app) = start("fail");
        let failed: Result<(), String> = app.on_disk("hit100", app.family("hit100"), |skin| {
            skin.blank("hit100")?;
            Err("no".into())
        });
        assert!(failed.is_err() && app.undo.is_empty());
        assert_eq!((width(&app, "hit100"), width(&app, "hit100-0")), (Some(9), Some(10)));
        assert!(!app.skin.as_ref().unwrap().is_edited("hit100"));
        // Saving an element leaves unsaved work on its frame alone.
        app.add_layer(&ctx, "hit100-0".into(), picture(5), Layer::fit(8, 8, (5, 4)));
        app.add_layer(&ctx, "hit100".into(), picture(5), Layer::fit(8, 8, (5, 4)));
        app.save_one("hit100").unwrap();
        assert!(app.edits["hit100-0"].dirty && !app.edits["hit100"].dirty);
        app.save_all();
        assert_eq!(app.unsaved(), 0);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn deleted_and_missing_elements_come_back() {
        let (root, _, mut app) = start("back");
        app.delete("hit100");
        app.bring_back("hit100");
        assert_eq!((width(&app, "hit100"), width(&app, "hit100-1")), (Some(9), Some(11)));
        // Never in the skin: the standard picture is added, and a whole mode at once.
        app.bring_back("hitcircle");
        assert!(app.present("hitcircle"));
        assert!(!app.present("fruit-pear"));
        app.add_mode("osu!catch");
        assert!(app.present("fruit-pear"));
        app.undo_step();
        assert!(!app.present("fruit-pear"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
