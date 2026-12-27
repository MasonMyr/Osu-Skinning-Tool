//! The single way the app changes picture files: undoable, and rolled back when it fails half way.
use super::{App, Edit};
use crate::{catalog, skin::{Skin, Snapshot}};
use std::collections::BTreeSet;

/// One Ctrl+Z.
pub enum Step {
    /// The placement of an element before a change.
    Edit(String, Option<Edit>),
    /// Files and placements before something was written to disk.
    // shortcut: kept in memory; spill to .editor if long sessions with huge pictures need too much of it.
    Disk { name: String, files: Snapshot, edits: Vec<(String, Option<Edit>)> },
}

impl App {
    pub(super) fn push_undo(&mut self, step: Step) {
        self.undo.push(step);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
    }

    /// Runs `op`, which may touch the files of `stems`. Their placements in the editor are dropped,
    /// because the pictures under them changed. On an error everything is put back.
    pub(super) fn on_disk<T>(&mut self, name: &str, stems: BTreeSet<String>, op: impl FnOnce(&Skin) -> Result<T, String>) -> Result<T, String> {
        let skin = self.skin.as_ref().ok_or_else(String::new)?;
        let files = skin.snapshot(&stems)?;
        let result = op(skin);
        match &result {
            Ok(_) => {
                if let Some((name, old)) = self.pending.take() {
                    self.push_undo(Step::Edit(name, old));
                }
                let edits = stems.into_iter().map(|s| { let e = self.edits.remove(&s); (s, e) }).collect();
                self.push_undo(Step::Disk { name: name.to_string(), files, edits });
            }
            Err(e) => {
                if let Err(also) = files.restore() {
                    self.refresh();
                    return Err(format!("{e}; {also}"));
                }
            }
        }
        self.refresh();
        result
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

    pub(super) fn undo_step(&mut self) {
        if let Some((name, old)) = self.pending.take() {
            self.push_undo(Step::Edit(name, old));
        }
        let name = match self.undo.pop() {
            None => return,
            Some(Step::Edit(name, old)) => {
                match old {
                    Some(e) => self.edits.insert(name.clone(), Edit { dirty: true, ..e }),
                    None => self.edits.remove(&name),
                };
                self.base = None;
                name
            }
            Some(Step::Disk { name, files, edits }) => {
                let result = files.restore();
                for (stem, old) in edits {
                    match old {
                        Some(e) => self.edits.insert(stem, e),
                        None => self.edits.remove(&stem),
                    };
                }
                self.refresh();
                self.say(result.map(|()| trf!("{name}: files put back", "{name}: файлы возвращены")));
                name
            }
        };
        if !name.is_empty() {
            self.selected = Some(name);
        }
    }

    pub(super) fn delete(&mut self, name: &str) {
        let result = self.on_disk(name, self.family(name), |skin| skin.delete(name));
        self.say(result.map(|()| trf!("{name}: deleted, the game shows its default. Ctrl+Z brings it back", "{name}: удалён, игра покажет стандартный. Вернуть: Ctrl+Z")));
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
