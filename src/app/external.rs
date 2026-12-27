//! Editing a picture in a program of the user's choice and picking up what it saves.
use super::App;
use crate::{skin::Snapshot, theme};
use std::{collections::BTreeSet, path::{Path, PathBuf}, process::Command, time::SystemTime};

/// A file handed to another program: element, path and the time it was last seen changed.
pub struct Watched {
    stem: String,
    path: PathBuf,
    seen: SystemTime,
    /// The files as they were at that time: undo returns to them.
    before: Option<Snapshot>,
}

fn setting() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("osu-skin-editor/editor"))
}

pub fn saved_editor() -> Option<PathBuf> {
    let path = PathBuf::from(std::fs::read_to_string(setting()?).ok()?);
    path.is_file().then_some(path)
}

fn modified(path: &Path) -> SystemTime {
    std::fs::metadata(path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

impl App {
    fn choose_editor(&mut self) -> bool {
        let Some(app) = rfd::FileDialog::new().set_title(tr!("Choose an image editor", "Выберите редактор изображений")).set_directory(std::env::var_os("ProgramFiles").unwrap_or_default()).add_filter(tr!("Programs", "Программы"), &["exe"]).pick_file() else {
            return false;
        };
        // Forgetting the choice only means asking again next time.
        if let Some(file) = setting() {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, app.to_string_lossy().as_bytes());
        }
        self.editor = Some(app);
        true
    }

    fn edit_externally(&mut self, stem: &str, size: (u32, u32)) {
        if self.editor.is_none() && !self.choose_editor() {
            return;
        }
        // The other program must see what is on screen.
        if self.edits.get(stem).is_some_and(|e| e.dirty) {
            self.save_current();
            if self.edits.get(stem).is_some_and(|e| e.dirty) {
                return;
            }
        }
        let Some(editor) = self.editor.clone() else { return };
        // If the program does not start, on_disk puts the saved placement back.
        let result = self.on_disk(stem, self.family(stem), |skin| {
            // Some Windows programs do not understand forward slashes.
            let path = PathBuf::from(skin.open_for_editing(stem, size)?.to_string_lossy().replace('/', "\\"));
            Command::new(&editor).arg(&path).spawn().map_err(|e| format!("{}: {e}", editor.display()))?;
            Ok(path)
        });
        match result {
            Ok(path) => {
                self.watched.retain(|w| w.stem != stem);
                self.watched.push(Watched { stem: stem.to_string(), seen: modified(&path), path, before: None });
                self.rewatch(&[stem.to_string()].into());
                self.say(Ok(tr!("Opened. Save the file there and it updates here", "Открыто. Сохраните файл там, и он обновится здесь").into()));
            }
            Err(e) => self.say(Err(e)),
        }
    }

    pub(super) fn external_buttons(&mut self, ui: &mut egui::Ui, stem: &str, size: (u32, u32)) {
        let program = self.editor.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned());
        let label = program.as_ref().map_or_else(|| tr!("Edit in another program…", "Редактировать в программе…").to_string(), |n| trf!("Edit in {n}", "Редактировать в {n}"));
        let hint = tr!("Opens the file of this element. Changes are picked up when you save it there. Note: MS Paint loses transparency", "Откроет файл элемента. Изменения подхватятся после сохранения там. Учтите: Paint теряет прозрачность");
        if theme::ghost(ui, &label).on_hover_text(hint).clicked() {
            self.edit_externally(stem, size);
        }
        if program.is_some() && ui.link(tr!("Choose another program", "Выбрать другую программу")).clicked() {
            self.choose_editor();
        }
    }

    /// After our own writes to these elements: they are not saves of the other program.
    pub(super) fn rewatch(&mut self, stems: &BTreeSet<String>) {
        for w in self.watched.iter_mut().filter(|w| stems.contains(&w.stem)) {
            w.seen = modified(&w.path);
            w.before = self.skin.as_ref().and_then(|s| s.snapshot(&[w.stem.clone()].into()).ok());
        }
    }

    /// Looks for saves made by the other program, about once a second.
    pub(super) fn poll_external(&mut self, ctx: &egui::Context) {
        if self.watched.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        if self.now - self.polled < 0.8 {
            return;
        }
        self.polled = self.now;
        for i in 0..self.watched.len() {
            let w = &self.watched[i];
            let time = modified(&w.path);
            // A half-written file does not decode yet: try again on the next round.
            if time == w.seen || std::fs::read(&w.path).ok().is_none_or(|b| crate::skin::load_image(&b).is_err()) {
                continue;
            }
            let (stem, path) = (w.stem.clone(), w.path.clone());
            self.watched[i].seen = time;
            let stems: BTreeSet<String> = [stem.clone()].into();
            let before = self.watched[i].before.take();
            let Some(Ok(now)) = self.skin.as_ref().map(|s| s.snapshot(&stems)) else { return };
            let result = self.change(&stem, stems, now, before, |skin| skin.match_size(&stem, path.to_string_lossy().contains("@2x.")));
            self.say(result.map(|()| trf!("{stem}: updated from the editor", "{stem}: обновлено из редактора")));
        }
    }
}
