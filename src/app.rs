//! The window: what is open, the frame loop and what the parts of the interface share.
mod dialogs;
mod disk;
mod editor;
mod external;
mod home;
mod online;
mod open_in_game;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod robot;
mod tabs;
mod updates;
mod window;

use crate::{preview, settings, skin::{self, catalog::{self, Element}, compose::{self, Layer}, report, Skin}, sound, theme};
use dialogs::{digits, new_skin, text};
use egui::{vec2, Align2, ColorImage, RichText, Stroke, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;
use std::{collections::{BTreeSet, HashMap}, path::PathBuf, sync::Arc};

/// Longest side of a picture the user places; keeps it within the limits of GPU textures.
const LARGEST_SOURCE: u32 = 4096;
/// While a colour slider moves, a copy of at most this size is recoloured.
const RECOLOUR_SIDE: u32 = 1024;
/// How long a message stays, in seconds.
const MESSAGE: f64 = 3.5;
const ERROR_MESSAGE: f64 = 8.0;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Editor,
    Preview,
    Import,
    Sounds,
    Check,
    Ini,
}

/// What to do once unsaved changes are dealt with.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Home,
    Exit,
}

/// The selected element, as loaded from the skin.
#[derive(Clone)]
struct Base {
    name: String,
    /// What the skin shows now, and what it was before the first change.
    current: Option<TextureHandle>,
    original: Option<TextureHandle>,
    /// SD size.
    size: (u32, u32),
    blank: bool,
    /// The skin has no file for it, so the game shows its default.
    absent: bool,
}

/// Unsaved or saved placement of one element.
#[derive(Clone)]
pub struct Edit {
    layer: Layer,
    src: Arc<RgbaImage>,
    texture: TextureHandle,
    /// Colour adjustment the texture was made with.
    colour: [f32; 3],
    dirty: bool,
}

pub struct App {
    skins_dir: PathBuf,
    new_name: String,
    skin: Option<Skin>,
    elements: Vec<Element>,
    stems: BTreeSet<String>,
    mode: usize,
    filter: String,
    selected: Option<String>,
    /// Animations opened in the list.
    unfolded: BTreeSet<String>,
    edits: HashMap<String, Edit>,
    undo: Vec<disk::Step>,
    redo: Vec<disk::Step>,
    /// State before the gesture in progress; pushed to `undo` when it ends.
    pending: Option<(String, Option<Edit>)>,
    base: Option<Base>,
    tab: Tab,
    scene: usize,
    cache: preview::Cache,
    ini: Result<String, String>,
    ini_dirty: bool,
    /// skin.ini as it was last read or written, to notice changes by other programs.
    ini_disk: String,
    /// Readable even when the file is not UTF-8 and cannot be edited.
    ini_view: String,
    ini_conflict: bool,
    /// The skin.ini reference popup and its search field.
    ini_help: bool,
    ini_search: String,
    text: Option<text::TextDialog>,
    digits: Option<digits::DigitsDialog>,
    mania_keys: usize,
    /// Beatmap background for the preview and its dim, 0 to 1.
    backdrop: Option<TextureHandle>,
    dim: f32,
    /// The set chosen for new skins, and the popup while it is open.
    template: catalog::Template,
    creating: Option<new_skin::NewSkin>,
    /// Program for outside editing, files it has open and when they were last checked.
    editor: Option<PathBuf>,
    watched: Vec<external::Watched>,
    polled: f64,
    zoom: f32,
    /// Corner being dragged and the placement it started from.
    grab: Option<(usize, Layer)>,
    snap: bool,
    show_guides: bool,
    ghost: f32,
    /// Toast text, whether it is an error, and when it appeared.
    status: (String, bool, f64),
    now: f64,
    leave: Option<Leave>,
    closing: bool,
    /// Small pictures for the list, and whether the picture is fully transparent.
    thumbs: HashMap<String, (Option<TextureHandle>, bool)>,
    /// Sounds of the skin already checked for silence.
    muted: HashMap<String, bool>,
    playing: bool,
    clock: f64,
    /// When the view last switched, to replay the fade-in.
    view: f64,
    /// Skin search, shown instead of the start screen.
    online: Option<online::Online>,
    updates: updates::Updates,
    /// How much the interface is shrunk for a small window; nothing before the first frame.
    fitted: Option<f32>,
    /// The other skin on the import tab and what is ticked in it.
    source: Option<Skin>,
    /// Its elements and their modes.
    source_units: Vec<(String, &'static str)>,
    source_thumbs: HashMap<String, Option<TextureHandle>>,
    picked: BTreeSet<String>,
    import_mode: usize,
    import_filter: String,
    /// Problems found, and how many pictures exist in one size only.
    report: Option<(Vec<report::Group>, usize)>,
    player: sound::Player,
    in_game: open_in_game::OpenInGame,
    peek: editor::peek::Peek,
}

/// The folder chosen last time, else where osu! usually is.
fn default_skins_dir() -> PathBuf {
    let usual = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("osu!/Skins");
    let chosen = settings::load("skins").map(PathBuf::from);
    chosen.into_iter().chain([usual.clone(), "D:/osu!/Skins".into(), "C:/osu!/Skins".into()]).find(|p| p.is_dir()).unwrap_or(usual)
}

/// Uploads a picture, shrunk if the GPU cannot take it at full size.
pub fn texture(ctx: &egui::Context, name: &str, img: &RgbaImage) -> TextureHandle {
    let max = ctx.input(|i| i.max_texture_side) as u32;
    let small;
    let img = if img.width().max(img.height()) > max {
        small = image::imageops::thumbnail(img, (img.width() * max / img.width().max(img.height())).max(1), (img.height() * max / img.width().max(img.height())).max(1));
        &small
    } else {
        img
    };
    let color = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img);
    ctx.load_texture(name, color, TextureOptions::LINEAR)
}

/// The dialog for choosing pictures.
fn pick_images() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(tr!("Images", "Изображения"), &["png", "jpg", "jpeg", "bmp", "webp", "gif"])
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let mut app = App {
            skins_dir: default_skins_dir(),
            new_name: String::new(),
            skin: None,
            elements: catalog::elements(),
            stems: Default::default(),
            mode: 0,
            filter: String::new(),
            selected: None,
            unfolded: Default::default(),
            edits: HashMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            base: None,
            tab: Tab::Editor,
            scene: 0,
            cache: Default::default(),
            ini: Ok(String::new()),
            ini_dirty: false,
            ini_disk: String::new(),
            ini_view: String::new(),
            ini_conflict: false,
            ini_help: false,
            ini_search: String::new(),
            text: None,
            digits: None,
            mania_keys: 4,
            backdrop: None,
            dim: 0.6,
            template: catalog::Template { full: true, modes: [false; 4] },
            creating: None,
            editor: external::saved_editor(),
            watched: Vec::new(),
            polled: 0.0,
            zoom: 0.0,
            grab: None,
            snap: true,
            show_guides: true,
            ghost: 0.35,
            status: (String::new(), false, 0.0),
            now: 0.0,
            leave: None,
            closing: false,
            thumbs: HashMap::new(),
            muted: HashMap::new(),
            playing: true,
            clock: 0.0,
            view: 0.0,
            online: None,
            updates: updates::Updates::new(ctx),
            fitted: None,
            source: None,
            source_units: Vec::new(),
            source_thumbs: HashMap::new(),
            picked: Default::default(),
            import_mode: 0,
            import_filter: String::new(),
            report: None,
            player: Default::default(),
            in_game: open_in_game::OpenInGame::new(),
            peek: Default::default(),
        };
        // Optional argument: a skin folder to open right away.
        if let Some(dir) = std::env::args().nth(1) {
            app.open(Skin::open(dir));
        }
        app
    }

    fn say(&mut self, result: Result<String, String>) {
        self.status = match result {
            Ok(s) => (s, false, self.now),
            Err(s) => (s, true, self.now),
        };
    }

    fn unsaved(&self) -> usize {
        self.edits.values().filter(|e| e.dirty).count() + self.ini_dirty as usize
    }

    fn open(&mut self, skin: Result<Skin, String>) {
        match skin {
            Ok(skin) => {
                self.stems = skin.stems();
                self.say(Ok(trf!("Opened skin {}", "Открыт скин {}", skin::name_of(&skin.dir))));
                self.skin = Some(skin);
                self.thumbs.clear();
                self.muted.clear();
                self.tab = Tab::Editor;
                self.view = self.now;
                self.online = None;
                self.source = None;
                self.report = None;
                self.edits.clear();
                self.undo.clear();
                self.redo.clear();
                self.pending = None;
                self.base = None;
                self.selected = None;
                self.unfolded.clear();
                self.load_ini();
                self.cache = Default::default();
                self.watched.clear();
                // These know the file names of the skin before.
                self.text = None;
                self.digits = None;
            }
            Err(e) => self.say(Err(e)),
        }
    }

    fn refresh(&mut self) {
        if let Some(skin) = &self.skin {
            self.stems = skin.stems();
        }
        self.cache = Default::default();
        self.thumbs.clear();
        self.muted.clear();
        self.base = None;
        self.report = None;
        if !self.ini_dirty {
            self.load_ini();
        }
    }

    /// The entry of the catalogue for an element, an animation or one of its frames.
    fn listed(&self, name: &str) -> Option<&Element> {
        let unit = |n| catalog::animation_of(n).map(|a| a.0);
        let exact = self.elements.iter().find(|e| e.name.eq_ignore_ascii_case(name));
        exact.or_else(|| unit(name).and_then(|base| self.elements.iter().find(|e| unit(&e.name) == Some(base))))
    }

    /// Is the element, or its animation, in the skin?
    fn present(&self, name: &str) -> bool {
        self.stems.contains(name) || catalog::animation_of(name).is_some_and(|(base, sep)| base == name && self.stems.contains(&format!("{base}{sep}0")))
    }

    /// Loads the original image and any saved placement for the selected element.
    fn prepare(&mut self, ctx: &egui::Context) {
        let (Some(skin), Some(name)) = (&self.skin, &self.selected) else { return };
        if self.base.as_ref().is_some_and(|b| &b.name == name) {
            return;
        }
        let known = self.listed(name);
        let original = skin.original(name);
        // SD size: what the game shows now, else (when blank) the original, else the catalog.
        let sd = |(img, f): &(RgbaImage, f32)| (((img.width() as f32 / f) as u32).max(1), ((img.height() as f32 / f) as u32).max(1));
        let blank = skin.is_blank(name);
        // An animation without a still picture shows its first frame.
        let current = if blank { None } else { skin.image(name).or_else(|| skin.image(skin.frames(name).first()?)) };
        let size = current.as_ref().or(original.as_ref()).map(sd).filter(|s| !blank || *s != (1, 1));
        let size = size.unwrap_or_else(|| known.map_or((128, 128), |e| e.size));
        let absent = !self.present(name);
        let current = current.map(|(img, _)| texture(ctx, name, &img));
        let original = original.map(|(img, _)| texture(ctx, name, &img));
        if !self.edits.contains_key(name)
            && let Some((layer, src)) = skin.saved_layer(name)
        {
            let texture = texture(ctx, "layer", &src);
            // The texture is built untinted; `sync_colour` applies the saved colour.
            self.edits.insert(name.clone(), Edit { layer, src: Arc::new(src), texture, colour: compose::PLAIN, dirty: false });
        }
        self.base = Some(Base { name: name.clone(), current, original, size, blank, absent });
        self.zoom = 0.0;
    }

    fn place_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        let Some(Base { name, size, .. }) = self.base.clone() else { return };
        // A canvas resized but not saved yet keeps its size.
        let size = self.edits.get(&name).map_or(size, |e| (e.layer.w, e.layer.h));
        let loaded = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| skin::load_image(&b));
        match loaded {
            Ok(mut img) => {
                if img.width().max(img.height()) > LARGEST_SOURCE {
                    img = image::DynamicImage::ImageRgba8(img).resize(LARGEST_SOURCE, LARGEST_SOURCE, image::imageops::FilterType::Lanczos3).to_rgba8();
                }
                let layer = Layer::fit(size.0, size.1, img.dimensions());
                self.add_layer(ctx, name, img, layer);
                self.say(Ok(tr!("Image added: drag to move, scroll to resize", "Картинка вставлена: тяните мышью, колесо меняет масштаб").into()));
            }
            Err(e) => self.say(Err(trf!("Could not open {}: {e}", "Не удалось открыть {}: {e}", path.display()))),
        }
    }

    fn add_layer(&mut self, ctx: &egui::Context, name: String, img: RgbaImage, layer: Layer) {
        let texture = texture(ctx, "layer", &img);
        let old = self.edits.insert(name.clone(), Edit { layer, src: Arc::new(img), texture, colour: compose::PLAIN, dirty: true });
        self.push_undo(disk::Step::edit(name, old));
    }

    /// Makes the element's own picture editable, to recolour, crop or move it.
    fn edit_current(&mut self, ctx: &egui::Context) {
        let (Some(skin), Some(Base { name, size, .. })) = (&self.skin, self.base.clone()) else { return };
        let Some((img, factor)) = skin.image(&name).filter(|_| !skin.is_blank(&name)).or_else(|| skin.original(&name)) else {
            return self.say(Err(tr!("This element has no image yet", "У этого элемента ещё нет картинки").into()));
        };
        let layer = Layer { w: size.0, h: size.1, scale: 1.0 / factor, ..Default::default() };
        self.add_layer(ctx, name, img, layer);
    }

    /// Re-uploads the picture when its colour adjustment changed.
    fn sync_colour(&mut self, ctx: &egui::Context) {
        let Some(name) = &self.selected else { return };
        if let Some(edit) = self.edits.get_mut(name).filter(|e| e.colour != e.layer.colour) {
            edit.colour = edit.layer.colour;
            edit.texture = if edit.colour == compose::PLAIN {
                texture(ctx, "layer", &edit.src)
            } else if edit.src.width().max(edit.src.height()) > RECOLOUR_SIDE {
                // Every step of the slider repaints this; the saved file is made from the full picture.
                let small = image::DynamicImage::ImageRgba8((*edit.src).clone()).thumbnail(RECOLOUR_SIDE, RECOLOUR_SIDE).to_rgba8();
                texture(ctx, "layer", &compose::recolour(&small, edit.colour))
            } else {
                texture(ctx, "layer", &compose::recolour(&edit.src, edit.colour))
            };
        }
    }

    fn save_current(&mut self) {
        let Some(name) = self.selected.clone().filter(|n| self.edits.get(n).is_some_and(|e| e.dirty)) else { return };
        let result = self.save_one(&name);
        let [sd, hd] = skin::files(&name);
        self.say(result.map(|()| trf!("Saved: {sd} and {hd}. In game: Ctrl+Alt+Shift+S", "Сохранено: {sd} и {hd}. В игре: Ctrl+Alt+Shift+S")));
    }

    fn save_all(&mut self) {
        let mut dirty: Vec<String> = self.edits.iter().filter(|e| e.1.dirty).map(|e| e.0.clone()).collect();
        // An element before its frames, always in the same order.
        dirty.sort();
        let mut result = Ok(tr!("All changes saved", "Все изменения сохранены").to_string());
        for name in dirty {
            if let Err(e) = self.save_one(&name) {
                result = Err(e);
            }
        }
        if self.ini_dirty
            && let Err(e) = self.store_ini()
        {
            result = Err(e);
        }
        self.refresh();
        self.say(result);
    }

    fn finish_leave(&mut self, ctx: &egui::Context, leave: Leave) {
        self.leave = None;
        match leave {
            Leave::Home => {
                self.skin = None;
                self.watched.clear();
                self.edits.clear();
                self.undo.clear();
                self.redo.clear();
                self.pending = None;
                self.ini_dirty = false;
                self.base = None;
                self.selected = None;
                self.source = None;
                self.report = None;
                self.view = self.now;
            }
            Leave::Exit => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn request_leave(&mut self, ctx: &egui::Context, leave: Leave) {
        if self.unsaved() == 0 {
            self.finish_leave(ctx, leave);
        } else {
            self.leave = Some(leave);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let Some(skin) = &self.skin else { return };
            let name = skin::name_of(&skin.dir);
            // The rest of the bar has a fixed width; a long name gives way to it.
            let room = (ui.available_width() - 1000.0).max(60.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(RichText::new(name).monospace().color(theme::ASH)).truncate());
            });
            if theme::ghost(ui, tr!("← Home", "← На главную")).clicked() {
                let ctx = ui.ctx().clone();
                self.request_leave(&ctx, Leave::Home);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let unsaved = self.unsaved();
                if unsaved > 0 && theme::primary(ui, &trf!("Save all · {unsaved}", "Сохранить всё · {unsaved}")).clicked() {
                    self.save_all();
                }
                if unsaved == 0 && theme::ghost(ui, tr!("Export .osk", "Экспорт .osk")).clicked() {
                    self.export();
                }
                self.open_in_game_button(ui);
                ui.add_space(8.0);
                let mut tab = self.tab as usize;
                // Right-to-left layout would mirror the tabs, so they get their own.
                ui.allocate_ui_with_layout(vec2(530.0, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    theme::tabs(ui, "tabs", &tr!(["Element", "Preview", "Import", "Sounds", "Check", "skin.ini"], ["Элемент", "Просмотр", "Импорт", "Звуки", "Проверка", "skin.ini"]), &mut tab);
                });
                let tab = [Tab::Editor, Tab::Preview, Tab::Import, Tab::Sounds, Tab::Check, Tab::Ini][tab];
                if tab != self.tab {
                    self.tab = tab;
                    self.view = self.now;
                }
            });
        });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let (text, error, born) = self.status.clone();
        let age = self.now - born;
        let life = if error { ERROR_MESSAGE } else { MESSAGE };
        let show = ctx.animate_bool_with_time(egui::Id::unique("toast"), !text.is_empty() && age < life, theme::SLOW);
        if show <= 0.0 {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((life - age).max(0.05)));
        egui::Area::new(egui::Id::unique("toast-area")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -20.0 + 24.0 * (1.0 - show))).interactable(false).show(ctx, |ui| {
            ui.multiply_opacity(show);
            theme::card().fill(theme::GRAPHITE).stroke(Stroke::new(1.0, if error { theme::GOLD } else { theme::SLATE })).show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.label(RichText::new(text).color(if error { theme::GOLD } else { theme::PEARL }));
            });
        });
    }

}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl App {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt as f64));
        self.now = now;
        self.fit_window(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.unsaved() > 0 && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave = Some(Leave::Exit);
        }
        let busy = self.poll_in_game(&ctx);
        if let Some(leave) = self.leave {
            egui::Modal::new(egui::Id::unique("leave")).frame(theme::card()).show(&ctx, |ui| {
                ui.label(RichText::new(tr!("You have unsaved changes", "Есть несохранённые изменения")).heading());
                ui.colored_label(theme::ASH, trf!("Changes: {}", "Изменений: {}", self.unsaved()));
                ui.horizontal(|ui| {
                    if theme::primary(ui, tr!("Save all", "Сохранить всё")).clicked() {
                        self.save_all();
                        if self.unsaved() == 0 {
                            self.finish_leave(&ctx, leave);
                        }
                    }
                    if theme::ghost(ui, tr!("Don't save", "Не сохранять")).clicked() {
                        self.finish_leave(&ctx, leave);
                    }
                    if theme::ghost(ui, tr!("Cancel", "Отмена")).clicked() {
                        self.leave = None;
                    }
                });
            });
        }
        if !busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            match self.tab {
                Tab::Editor => self.save_current(),
                Tab::Ini => self.save_ini(),
                _ => {}
            }
        }
        if !busy && self.skin.is_some() && self.tab != Tab::Ini && !ctx.egui_wants_keyboard_input() {
            let ctrl_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
            if ctx.input_mut(|i| i.consume_key(ctrl_shift, egui::Key::Z) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)) {
                self.redo_step();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.undo_step();
            }
        }
        // Its stop button is only on that tab.
        if self.skin.is_none() || self.tab != Tab::Sounds {
            self.player.stop();
        }
        self.prepare(&ctx);
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())).filter(|_| !busy) {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osk")) {
                self.install(&path);
            } else if self.skin.is_some() && self.tab == Tab::Preview {
                self.load_backdrop(&ctx, &path);
            } else if self.skin.is_some() {
                self.tab = Tab::Editor;
                self.place_image(&ctx, path);
            }
        }
        self.sync_colour(&ctx);
        self.poll_external(&ctx);
        self.conflict_dialog(&ctx);
        self.text_dialog(&ctx);
        self.digits_dialog(&ctx);

        let bar = egui::Frame::new().fill(theme::VOID).inner_margin(egui::Margin::symmetric(20, 12));
        let side = egui::Frame::new().fill(theme::VOID).inner_margin(12);
        if self.skin.is_some() {
            egui::Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui));
        }
        // Views slide up and fade in after a switch.
        let age = ((now - self.view) as f32 / theme::SLOW).clamp(0.0, 1.0);
        let shown = 1.0 - (1.0 - age).powi(3);
        if age < 1.0 {
            ctx.request_repaint();
        }
        let enter = |ui: &mut egui::Ui| {
            ui.multiply_opacity(0.2 + 0.8 * shown);
            ui.add_space(8.0 * (1.0 - shown));
        };
        if self.skin.is_none() {
            egui::CentralPanel::default().frame(side).show(ui, |ui| {
                enter(ui);
                if self.online.is_some() {
                    self.online_view(ui);
                } else {
                    self.home(ui);
                }
            });
            self.toast(&ctx);
            return;
        }
        if matches!(self.tab, Tab::Editor | Tab::Ini) {
            egui::Panel::left("elements").default_size(360.0).size_range(340.0..=480.0).frame(side).show(ui, |ui| self.element_list(ui));
        }
        if self.tab == Tab::Editor {
            egui::Panel::right("inspector").default_size(300.0).size_range(280.0..=420.0).frame(side).show(ui, |ui| {
                egui::Panel::bottom("actions").frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 8))).show(ui, |ui| self.actions(ui));
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.inspector(ui));
            });
        }
        egui::CentralPanel::default().frame(side).show(ui, |ui| {
            theme::card().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                enter(ui);
                match self.tab {
                    Tab::Editor => self.canvas(ui),
                    Tab::Ini => self.ini_tab(ui),
                    Tab::Import => self.import_view(ui),
                    Tab::Sounds => self.sounds_view(ui),
                    Tab::Check => self.check_view(ui),
                    Tab::Preview => self.preview_tab(ui, dt),
                }
            });
        });
        self.peek(&ctx);
        self.toast(&ctx);
        // A finished gesture becomes one undo step.
        if !ctx.input(|i| i.pointer.any_down() || i.smooth_scroll_delta() != Vec2::ZERO)
            && let Some(step) = self.pending.take()
        {
            self.push_undo(disk::Step::edit(step.0, step.1));
        }
    }
}
