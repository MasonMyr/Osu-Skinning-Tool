mod anim;
mod create;
mod digits;
mod disk;
mod external;
mod ini;
#[cfg(test)]
mod robot;
mod text;
mod views;

use crate::{catalog::{self, Element, MODES}, compose::{self, Layer}, lang, report, settings, sound, preview, skin::{self, Skin}, theme};
use egui::{pos2, vec2, Align2, Color32, ColorImage, FontId, Mesh, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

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
    stems: std::collections::BTreeSet<String>,
    mode: usize,
    filter: String,
    selected: Option<String>,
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
    creating: Option<create::NewSkin>,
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
    online: Option<views::Online>,
    /// The other skin on the import tab and what is ticked in it.
    source: Option<Skin>,
    /// Its elements and their modes.
    source_units: Vec<(String, &'static str)>,
    source_thumbs: HashMap<String, Option<TextureHandle>>,
    picked: std::collections::BTreeSet<String>,
    import_mode: usize,
    import_filter: String,
    /// Problems found, and how many pictures exist in one size only.
    report: Option<(Vec<report::Group>, usize)>,
    player: sound::Player,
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

fn anchor_of(name: &str) -> Align2 {
    if name.starts_with("mania-key") || name.starts_with("mania-note") {
        Align2::CENTER_BOTTOM
    } else if name == "spinner-metre" || name == "spinner-rpm" {
        Align2::LEFT_TOP
    } else {
        Align2::CENTER_CENTER
    }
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
            source: None,
            source_units: Vec::new(),
            source_thumbs: HashMap::new(),
            picked: Default::default(),
            import_mode: 0,
            import_filter: String::new(),
            report: None,
            player: Default::default(),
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
                self.say(Ok(trf!("Opened skin {}", "Открыт скин {}", skin.dir.file_name().unwrap_or_default().to_string_lossy())));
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
        let known = self.elements.iter().find(|e| &e.name == name);
        let original = skin.original(name);
        // SD size: what the game shows now, else (when blank) the original, else the catalog.
        let sd = |(img, f): &(RgbaImage, f32)| (((img.width() as f32 / f) as u32).max(1), ((img.height() as f32 / f) as u32).max(1));
        let blank = skin.is_blank(name);
        let current = if blank { None } else { skin.image(name) };
        let size = current.as_ref().or(original.as_ref()).map(sd).filter(|s| !blank || *s != (1, 1));
        let size = size.unwrap_or_else(|| known.map_or((128, 128), |e| e.size));
        let absent = !self.present(name);
        let current = current.map(|(img, _)| texture(ctx, name, &img));
        let original = original.map(|(img, _)| texture(ctx, name, &img));
        if !self.edits.contains_key(name) {
            if let Some((layer, src)) = skin.saved_layer(name) {
                let texture = texture(ctx, "layer", &src);
                // The texture is built untinted; `sync_colour` applies the saved colour.
                self.edits.insert(name.clone(), Edit { layer, src: Arc::new(src), texture, colour: compose::PLAIN, dirty: false });
            }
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
                // Keeps the source within GPU texture limits.
                if img.width().max(img.height()) > 4096 {
                    img = image::DynamicImage::ImageRgba8(img).resize(4096, 4096, image::imageops::FilterType::Lanczos3).to_rgba8();
                }
                let layer = Layer::fit(size.0, size.1, img.dimensions());
                self.add_layer(ctx, name, img, layer);
                self.say(Ok(tr!("Image added: drag to move, scroll to resize", "Картинка вставлена: тяните мышью, колесо меняет масштаб").into()));
            }
            Err(e) => self.say(Err(trf!("Could not open {}: {e}", "Не удалось открыть {}: {e}", path.display()))),
        }
    }

    fn load_backdrop(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| skin::load_image(&b)) {
            Ok(img) => self.backdrop = Some(texture(ctx, "backdrop", &img)),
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
            } else if edit.src.width().max(edit.src.height()) > 1024 {
                // Every step of the slider repaints this; the saved file is made from the full picture.
                let small = image::DynamicImage::ImageRgba8((*edit.src).clone()).thumbnail(1024, 1024).to_rgba8();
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

    fn save_ini(&mut self) {
        if self.ini_dirty && self.ini.is_ok() {
            let result = self.store_ini();
            self.say(result.map(|()| tr!("skin.ini saved", "skin.ini сохранён").to_string()));
        }
    }

    fn load_ini(&mut self) {
        let Some(skin) = &self.skin else { return };
        self.ini = skin.read_ini();
        self.ini_view = skin.read_ini_loosely();
        self.ini_disk = self.ini.clone().unwrap_or_default();
        self.ini_dirty = false;
    }

    /// Settings of the skin for everything but the editor of the file itself.
    fn settings(&self) -> &str {
        self.ini.as_deref().unwrap_or(&self.ini_view)
    }

    /// Writes skin.ini unless another program changed it meanwhile; then the user decides.
    fn store_ini(&mut self) -> Result<(), String> {
        let (Some(skin), Ok(text)) = (&self.skin, &self.ini) else { return Ok(()) };
        if skin.read_ini()? != self.ini_disk {
            self.ini_conflict = true;
            self.leave = None;
            return Err(tr!("skin.ini was changed by another program", "skin.ini изменён другой программой").into());
        }
        skin.write_ini(text)?;
        self.ini_disk = text.clone();
        self.ini_dirty = false;
        Ok(())
    }

    fn conflict_dialog(&mut self, ctx: &egui::Context) {
        if !self.ini_conflict {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("ini-conflict")).frame(theme::card()).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(tr!("skin.ini was changed by another program", "skin.ini изменён другой программой")).heading());
            ui.colored_label(theme::ASH, tr!("Your edits here and the changes in the file cannot both stay. Which version do you want?", "Правки здесь и изменения в файле не могут остаться вместе. Какую версию оставить?"));
            ui.horizontal(|ui| {
                if theme::primary(ui, tr!("Mine", "Мою")).clicked() {
                    self.ini_conflict = false;
                    match self.skin.as_ref().map(|s| s.read_ini()) {
                        Some(Ok(now)) => {
                            self.ini_disk = now;
                            self.save_ini();
                        }
                        Some(Err(e)) => self.say(Err(e)),
                        None => {}
                    }
                }
                if theme::ghost(ui, tr!("The one in the file", "Ту, что в файле")).clicked() {
                    self.ini_conflict = false;
                    self.load_ini();
                    self.cache = Default::default();
                    self.say(Ok(tr!("skin.ini loaded from the file", "skin.ini загружен из файла").into()));
                }
                if theme::ghost(ui, tr!("Decide later", "Решить позже")).clicked() {
                    self.ini_conflict = false;
                }
            });
        });
        if modal.should_close() {
            self.ini_conflict = false;
        }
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
        if self.ini_dirty {
            if let Err(e) = self.store_ini() {
                result = Err(e);
            }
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
            let name = skin.dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
            ui.label(RichText::new(name).monospace().color(theme::ASH));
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
                ui.add_space(8.0);
                let mut tab = self.tab as usize;
                // Right-to-left layout would mirror the tabs, so they get their own.
                ui.allocate_ui_with_layout(vec2(600.0, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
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

    fn home(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(concat!("OST ", env!("CARGO_PKG_VERSION"))).monospace().color(theme::FOG));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::ghost(ui, tr!("Русский", "English")).clicked() {
                    lang::toggle();
                }
            });
        });
        self.new_skin_dialog(&ui.ctx().clone());
        ui.vertical_centered(|ui| {
            ui.set_max_width(720.0);
            ui.add_space((ui.available_height() * 0.1).min(72.0));
            ui.label(RichText::new(tr!("Your own skin for osu!", "Свой скин для osu!")).family(theme::bold()).size(40.0).color(Color32::WHITE));
            ui.label(RichText::new(tr!("Open a skin or create a new one with the default elements", "Откройте скин или создайте новый со стандартными элементами")).size(16.0).color(theme::ASH));
            ui.add_space(24.0);
            if theme::primary(ui, tr!("Create skin", "Создать скин")).clicked() {
                self.open_new_skin();
            }
            ui.add_space(4.0);
            if theme::ghost(ui, tr!("Find skins online", "Найти скины онлайн")).clicked() {
                self.online = Some(views::Online::new(ui.ctx()));
                self.view = self.now;
            }
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr!("Your skins", "Ваши скины")).heading());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::ghost(ui, tr!("Install .osk file…", "Установить .osk…")).clicked() {
                        if let Some(osk) = self.pick_osk() {
                            self.install(&osk);
                        }
                    }
                    if theme::ghost(ui, tr!("Open a skin elsewhere…", "Открыть скин из другой папки…")).on_hover_text(tr!("Edit one skin folder that is not in the list", "Открыть для правки одну папку скина, которой нет в списке")).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder() {
                            self.open(Skin::open(dir));
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.colored_label(theme::FOG, trf!("List is read from {}", "Список берётся из {}", self.skins_dir.display()));
                if ui.link(tr!("Change folder", "Сменить папку")).on_hover_text(tr!("Choose where your osu! Skins folder is", "Указать, где лежит папка Skins вашей osu!")).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().set_directory(&self.skins_dir).pick_folder() {
                        settings::save("skins", &dir.to_string_lossy());
                        self.skins_dir = dir;
                    }
                }
            });
            let dirs: Vec<PathBuf> = std::fs::read_dir(&self.skins_dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            if dirs.is_empty() {
                ui.colored_label(theme::FOG, trf!("No skins in {} yet", "В {} пока нет скинов", self.skins_dir.display()));
            }
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                for dir in dirs {
                    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), theme::FAST);
                    let p = ui.painter();
                    p.rect(rect, 8.0, theme::mix(theme::OBSIDIAN, theme::GRAPHITE, t), Stroke::new(1.0, theme::mix(theme::IRON, theme::PINK, t)), StrokeKind::Inside);
                    p.text(rect.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, &name, FontId::new(15.0, theme::bold()), Color32::WHITE);
                    p.text(rect.right_center() - vec2(20.0, 0.0), Align2::RIGHT_CENTER, tr!("open →", "открыть →"), FontId::monospace(12.0), theme::mix(theme::FOG, theme::PINK, t));
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.open(Skin::open(dir));
                    }
                }
            });
        });
    }

    /// Small picture of an element for the list, loaded when first visible.
    fn thumb(&mut self, ctx: &egui::Context, name: &str) -> Option<TextureHandle> {
        if let Some(t) = self.thumbs.get(name) {
            return t.0.clone();
        }
        let img = self.skin.as_ref()?.image(name).map(|i| i.0).or_else(|| skin::load_image(catalog::template_of(name)?.0).ok());
        let clear = img.as_ref().is_some_and(|i| i.pixels().all(|p| p[3] == 0));
        let t = img.map(|img| {
            let small = image::DynamicImage::ImageRgba8(img).thumbnail(64, 64).to_rgba8();
            texture(ctx, name, &small)
        });
        self.thumbs.insert(name.to_string(), (t.clone(), clear));
        t
    }

    fn element_list(&mut self, ui: &mut egui::Ui) {
        let before = self.mode;
        theme::tabs(ui, "modes", &["osu!", "taiko", "catch", "mania", tr!("menu", "меню")], &mut self.mode);
        if before != self.mode {
            self.view = self.now;
        }
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr!("Search: hit100, cursor…", "Поиск: hit100, cursor…")).margin(egui::Margin::symmetric(12, 8)).desired_width(f32::INFINITY));
        let filter = self.filter.to_lowercase();
        let mode = MODES[self.mode];
        // (group, name)
        let mut rows: Vec<(String, String)> = self.elements.iter().filter(|e| !filter.is_empty() || e.mode == mode).map(|e| (e.group.clone(), e.name.clone())).collect();
        if mode == "Interface" || !filter.is_empty() {
            let mut others: Vec<&String> = self.stems.iter().filter(|s| !self.elements.iter().any(|e| e.name.eq_ignore_ascii_case(s))).collect();
            // Frame 2 goes before frame 10.
            others.sort_by_key(|s| { let base = s.trim_end_matches(|c: char| c.is_ascii_digit()); (base, s[base.len()..].parse().unwrap_or(0u64)) });
            rows.extend(others.into_iter().map(|s| (tr!("Other skin files", "Другие файлы скина").to_string(), s.clone())));
        }
        // A skin made for other modes has nothing here: say so instead of listing defaults.
        let nothing = mode != "Interface" && filter.is_empty() && !rows.iter().any(|r| self.present(&r.1) && !catalog::is_shared(&r.1));
        if nothing {
            rows.retain(|r| self.present(&r.1));
        }
        // Search looks through every mode.
        rows.retain(|r| r.1.to_lowercase().contains(&filter));
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        egui::ScrollArea::vertical().id_salt(mode).auto_shrink(false).show(ui, |ui| {
            if nothing {
                ui.add_space(12.0);
                ui.colored_label(theme::ASH, trf!("This skin has no {mode} elements. The game shows its own", "В скине нет элементов {mode}. Игра покажет свои"));
                if theme::ghost(ui, tr!("Add the default ones", "Добавить стандартные")).clicked() {
                    self.add_mode(mode);
                }
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            if rows.is_empty() && !nothing {
                ui.colored_label(theme::FOG, tr!("Nothing found", "Ничего не найдено"));
            }
            let mut group = "";
            for (g, name) in &rows {
                if g != group {
                    group = g;
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang::group(g)).small().color(theme::FOG));
                        if digits::is_digit(name) && ui.link(RichText::new(tr!("draw from a font", "нарисовать из шрифта")).small()).clicked() {
                            self.selected = Some(name.clone());
                            self.open_digits();
                        }
                    });
                }
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let selected = self.selected.as_ref() == Some(name);
                let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), theme::FAST);
                let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), selected, theme::SLOW);
                let thumb = self.thumb(ui.ctx(), name);
                let present = self.present(name);
                let blank = present && self.thumbs.get(name).is_some_and(|t| t.1);
                let p = ui.painter();
                p.rect_filled(rect, 8.0, theme::mix(theme::VOID, theme::GRAPHITE, hover.max(on)));
                p.rect_filled(Rect::from_center_size(rect.left_center() + vec2(2.0, 0.0), vec2(3.0, 24.0 * on)), 2.0, theme::PINK);
                let slot = Rect::from_center_size(rect.left_center() + vec2(28.0, 0.0), Vec2::splat(32.0));
                match thumb {
                    Some(tex) => {
                        let [w, h] = tex.resolution();
                        let size = vec2(w as f32, h as f32) * (32.0 / w.max(h).max(1) as f32);
                        p.image(tex.id(), Rect::from_center_size(slot.center(), size * (1.0 + 0.12 * hover)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(if present { 1.0 } else { 0.25 }));
                    }
                    None => {
                        p.rect_stroke(slot.shrink(4.0), 4.0, (1.0, theme::SLATE), StrokeKind::Inside);
                    }
                }
                let text = theme::mix(if present { theme::ASH } else { theme::FOG }, Color32::WHITE, hover.max(on));
                p.with_clip_rect(rect.shrink2(vec2(24.0, 0.0))).text(rect.left_center() + vec2(52.0, 0.0), Align2::LEFT_CENTER, name, FontId::monospace(13.0), text);
                let mark = rect.right_center() - vec2(12.0, 0.0);
                let note = if self.edits.get(name).is_some_and(|e| e.dirty) {
                    p.circle_filled(mark, 4.0, theme::PINK);
                    tr!("Not saved", "Не сохранено")
                } else if blank {
                    p.text(mark + vec2(4.0, 0.0), Align2::RIGHT_CENTER, tr!("blank", "пусто"), FontId::proportional(12.0), theme::GOLD);
                    tr!("Fully transparent: invisible in game", "Полностью прозрачный: в игре его не видно")
                } else if present {
                    p.circle_filled(mark, 3.0, theme::MINT);
                    tr!("In the skin", "Есть в скине")
                } else {
                    theme::trash(p, mark, theme::FOG);
                    tr!("Not in the skin: the game shows its default", "Нет в скине: игра покажет стандартный")
                };
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(note).clicked() {
                    self.selected = Some(name.clone());
                    self.tab = Tab::Editor;
                    self.view = self.now;
                }
            }
        });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, size, blank, absent, .. }) = self.base.clone() else {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("How it works", "Как это работает")).heading());
                for (n, step) in tr!(["Pick an element on the left", "Add your image", "Position it and save"], ["Выберите элемент слева", "Вставьте свою картинку", "Подвиньте и сохраните"]).iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", n + 1)).monospace().color(theme::PINK));
                        ui.colored_label(theme::ASH, *step);
                    });
                }
            });
            return;
        };
        ui.label(RichText::new(&name).family(theme::bold()).size(20.0).color(Color32::WHITE));
        ui.colored_label(theme::FOG, format!("{}×{} px (SD)", size.0, size.1));
        if self.skin.as_ref().is_some_and(|s| s.has(&name) && !s.frames(&name).is_empty()) {
            ui.colored_label(theme::GOLD, tr!("The skin has animation frames: the game shows them instead of this file. Pick them in the strip above the canvas.", "В скине есть кадры анимации: игра покажет их, а не этот файл. Выберите кадр в ленте над холстом."));
        }
        if absent {
            ui.colored_label(theme::GOLD, tr!("Not in the skin. The game shows its default.", "Нет в скине. Игра покажет стандартный."));
            let known = catalog::TEMPLATE.iter().any(|t| { let stem = catalog::split(t.0.rsplit('/').next().unwrap()).0; stem == name || catalog::frame_parent(stem) == Some(&name) });
            if (known || self.skin.as_ref().is_some_and(|s| s.is_edited(&name))) && theme::ghost(ui, tr!("Bring back", "Вернуть в скин")).clicked() {
                self.bring_back(&name);
                return;
            }
        }
        let has_layer = self.edits.contains_key(&name);
        let pick = if has_layer { theme::ghost(ui, tr!("Replace image…", "Заменить картинку…")) } else { theme::primary(ui, tr!("Add image…", "Вставить картинку…")) };
        if pick.clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter(tr!("Images", "Изображения"), &["png", "jpg", "jpeg", "bmp", "webp", "gif"]).pick_file() {
                let ctx = ui.ctx().clone();
                self.place_image(&ctx, path);
            }
        }
        self.external_buttons(ui, &name, size);
        if theme::ghost(ui, tr!("Add text…", "Добавить текст…")).clicked() {
            self.open_text();
        }
        if digits::is_digit(&name) && theme::ghost(ui, tr!("All digits from a font…", "Все цифры из шрифта…")).clicked() {
            self.open_digits();
        }
        if !has_layer && !blank && !absent && theme::ghost(ui, tr!("Edit current", "Править текущую")).on_hover_text(tr!("Recolour, crop or move the current image", "Перекрасить, обрезать или сдвинуть картинку, которая есть сейчас")).clicked() {
            let ctx = ui.ctx().clone();
            self.edit_current(&ctx);
        }
        if blank {
            ui.colored_label(theme::GOLD, tr!("The element is blank: invisible in game.", "Элемент пустой: в игре его не видно."));
        } else if name != "menu-background" && theme::ghost(ui, tr!("Make blank", "Сделать пустым")).on_hover_text(tr!("Write a transparent picture, so nothing is shown in game. Undo with Ctrl+Z", "Записать прозрачную картинку, чтобы в игре ничего не было видно. Отмена: Ctrl+Z")).clicked() {
            let result = self.on_disk(&name, self.family(&name), |skin| skin.blank(&name));
            self.say(result.map(|()| trf!("{name}: now blank", "{name}: теперь пустой")));
            return;
        }
        if !absent && theme::ghost(ui, tr!("Delete", "Удалить")).on_hover_text(tr!("Remove the files from the skin, so the game shows its default. Undo with Ctrl+Z", "Убрать файлы из скина, и игра покажет стандартный элемент. Отмена: Ctrl+Z")).clicked() {
            self.delete(&name);
            return;
        }
        if let Some(edit) = self.edits.get_mut(&name) {
            let before = edit.clone();
            let l = &mut edit.layer;
            let mut changed = false;
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("Position", "Положение")).family(theme::bold()));
                ui.horizontal(|ui| {
                    for (label, value) in [("X", &mut l.x), ("Y", &mut l.y)] {
                        ui.colored_label(theme::ASH, label);
                        changed |= ui.add(egui::DragValue::new(value).speed(0.5).range(-4096.0..=4096.0).max_decimals(1)).changed();
                    }
                });
                ui.colored_label(theme::ASH, tr!("Scale", "Масштаб"));
                changed |= ui.add(egui::Slider::new(&mut l.scale, 0.01..=16.0).logarithmic(true).clamping(egui::SliderClamping::Edits).max_decimals(3)).changed();
                ui.colored_label(theme::ASH, tr!("Width (stretch)", "Ширина (растянуть)"));
                changed |= ui.add(egui::Slider::new(&mut l.stretch, 0.1..=10.0).logarithmic(true).clamping(egui::SliderClamping::Edits).max_decimals(2)).changed();
                ui.colored_label(theme::ASH, tr!("Rotation", "Поворот"));
                changed |= ui.add(egui::Slider::new(&mut l.angle, -180.0..=180.0).suffix("°").max_decimals(0)).changed();
                ui.horizontal_wrapped(|ui| {
                    for (label, cover) in [(tr!("Fit", "Вписать"), false), (tr!("Fill", "Заполнить"), true)] {
                        if theme::ghost(ui, label).clicked() {
                            (l.x, l.y, l.scale) = (0.0, 0.0, l.fit_scale(edit.src.dimensions(), cover));
                            changed = true;
                        }
                    }
                    if theme::ghost(ui, tr!("Centre", "По центру")).clicked() {
                        (l.x, l.y) = (0.0, 0.0);
                        changed = true;
                    }
                });
            });
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("Crop", "Обрезка")).family(theme::bold()));
                for (i, label) in tr!(["Left", "Top", "Right", "Bottom"], ["Слева", "Сверху", "Справа", "Снизу"]).into_iter().enumerate() {
                    // Opposite sides together never remove the whole picture.
                    let limit = 0.95 - l.crop[(i + 2) % 4];
                    ui.colored_label(theme::ASH, label);
                    changed |= ui.add(egui::Slider::new(&mut l.crop[i], 0.0..=limit.max(0.0)).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed();
                }
            });
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("Colour", "Цвет")).family(theme::bold()));
                for (i, (label, range)) in [(tr!("Hue", "Оттенок"), -180.0..=180.0), (tr!("Saturation", "Насыщенность"), 0.0..=2.0), (tr!("Brightness", "Яркость"), 0.0..=2.0)].into_iter().enumerate() {
                    ui.colored_label(theme::ASH, label);
                    changed |= ui.add(egui::Slider::new(&mut l.colour[i], range).max_decimals(2)).changed();
                }
                if l.colour != compose::PLAIN && theme::ghost(ui, tr!("Reset colour", "Сбросить цвет")).clicked() {
                    l.colour = compose::PLAIN;
                    changed = true;
                }
            });
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(tr!("Canvas", "Холст")).family(theme::bold()));
                ui.horizontal(|ui| {
                    changed |= ui.add(egui::DragValue::new(&mut l.w).range(1..=skin::LARGEST / 2).clamp_existing_to_range(false)).changed();
                    ui.colored_label(theme::FOG, "×");
                    changed |= ui.add(egui::DragValue::new(&mut l.h).range(1..=skin::LARGEST / 2).clamp_existing_to_range(false)).changed();
                });
                changed |= ui.checkbox(&mut l.keep_base, tr!("Keep original underneath", "Оставить оригинал снизу")).changed();
            });
            if changed {
                edit.dirty = true;
                self.pending.get_or_insert((name.clone(), Some(before)));
            }
        }
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(tr!("View", "Вид")).family(theme::bold()));
            ui.checkbox(&mut self.show_guides, tr!("Guides", "Направляющие"));
            ui.checkbox(&mut self.snap, tr!("Snapping (hold Alt to skip)", "Прилипание (Alt — без него)"));
            ui.colored_label(theme::ASH, tr!("Original opacity", "Прозрачность оригинала"));
            ui.add(egui::Slider::new(&mut self.ghost, 0.0..=1.0).show_value(false));
        });
    }

    /// Save and undo stay in place while the inspector scrolls.
    fn actions(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, absent, .. }) = self.base.clone() else { return };
        ui.horizontal_wrapped(|ui| {
            let dirty = self.edits.get(&name).is_some_and(|e| e.dirty);
            if ui.add_enabled_ui(dirty, |ui| theme::primary(ui, tr!("Save", "Сохранить"))).inner.on_hover_text("Ctrl+S").clicked() {
                self.save_current();
            }
            if ui.add_enabled_ui(!self.undo.is_empty() || self.pending.is_some(), |ui| theme::ghost(ui, tr!("Undo", "Отменить"))).inner.on_hover_text(tr!("Ctrl+Z, again with Ctrl+Y", "Ctrl+Z, вернуть: Ctrl+Y")).clicked() {
                self.undo_step();
            }
            if dirty && theme::ghost(ui, tr!("Discard edits", "Убрать правки")).clicked() {
                let old = self.edits.remove(&name);
                self.pending = None;
                self.push_undo(disk::Step::edit(name.clone(), old));
                self.base = None;
            }
            if !absent && self.skin.as_ref().is_some_and(|s| s.is_edited(&name)) && theme::ghost(ui, tr!("Restore original", "Вернуть как было")).on_hover_text(tr!("Bring back the files from before the first save", "Восстановить файлы, бывшие до первого сохранения")).clicked() {
                let result = self.take_out(&name, |skin| skin.restore_original(&name));
                self.say(result.map(|()| trf!("{name}: restored", "{name}: восстановлено")));
            }
        });
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let (text, error, born) = self.status.clone();
        let age = self.now - born;
        let life = if error { 8.0 } else { 3.5 };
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

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, current, original, size, blank, absent }) = self.base.clone() else {
            ui.centered_and_justified(|ui| ui.colored_label(theme::FOG, tr!("Pick an element in the list on the left", "Выберите элемент в списке слева")));
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(&skin::files(&name)[0]).monospace().color(theme::ASH));
            if self.edits.get(&name).is_some_and(|e| e.dirty) {
                ui.label(RichText::new(tr!("not saved", "не сохранено")).small().color(theme::PINK));
            }
        });
        self.frame_strip(ui, &name, size);
        let (area, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 8.0, theme::OBSIDIAN);
        let (w, h) = self.edits.get(&name).map_or(size, |e| (e.layer.w, e.layer.h));
        if self.zoom <= 0.0 {
            self.zoom = ((area.width() - 64.0) / w as f32).min((area.height() - 64.0) / h as f32).clamp(0.1, 8.0);
        }
        let (scroll, alt, shift) = ui.input(|i| (i.smooth_scroll_delta().y, i.modifiers.alt, i.modifiers.shift));
        let z = self.zoom;
        let canvas = Rect::from_center_size(area.center(), vec2(w as f32, h as f32) * z);
        // Checkerboard shows transparency.
        let cell = 12.0;
        let board = canvas.intersect(area);
        for iy in 0..(board.height() / cell).ceil() as usize {
            for ix in 0..(board.width() / cell).ceil() as usize {
                let r = Rect::from_min_size(board.min + vec2(ix as f32, iy as f32) * cell, Vec2::splat(cell)).intersect(board);
                painter.rect_filled(r, 0.0, if (ix + iy) % 2 == 0 { theme::GRAPHITE } else { theme::IRON });
            }
        }
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let has_layer = self.edits.contains_key(&name);
        if blank && !has_layer {
            painter.text(canvas.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, tr!("blank", "пусто"), FontId::monospace(14.0), theme::FOG);
        } else if let Some(tex) = if has_layer { &original } else { current.as_ref().map_or(&original, |_| &current) } {
            let keep = self.edits.get(&name).is_some_and(|e| e.layer.keep_base);
            let alpha = match has_layer {
                true if keep => 1.0,
                true => 0.0,
                false if absent => 0.25,
                false => 1.0,
            };
            painter.image(tex.id(), canvas, full, Color32::WHITE.gamma_multiply(alpha));
        }

        if let Some(edit) = self.edits.get_mut(&name) {
            let before = edit.clone();
            let l = &mut edit.layer;
            if resp.hovered() && scroll != 0.0 {
                l.scale = (l.scale * (scroll / 400.0).exp()).clamp(0.001, 64.0);
            }
            // Corner handles resize, anywhere else moves.
            let src = l.size_of(edit.src.dimensions());
            let corner_at = |l: &Layer, p: Pos2| {
                let half = vec2(src.0, src.1) * l.scale * z / 2.0;
                let rot = egui::emath::Rot2::from_angle(l.angle.to_radians());
                let centre = canvas.center() + vec2(l.x, l.y) * z;
                [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)]
                    .into_iter()
                    .map(|c| (centre + rot * (c * half)).distance(p))
                    .enumerate()
                    .filter(|c| c.1 <= 12.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|c| c.0)
            };
            if resp.drag_started() {
                self.grab = ui.input(|i| i.pointer.press_origin()).and_then(|p| corner_at(l, p)).map(|c| (c, *l));
            }
            if !resp.dragged() && !resp.drag_stopped() {
                self.grab = None;
            }
            let hovered_corner = self.grab.map(|g| g.0).or_else(|| resp.hover_pos().and_then(|p| corner_at(l, p)));
            if let Some(c) = hovered_corner {
                // Diagonal cursor that follows the rotation.
                let turn = (l.angle + if c % 2 == 0 { 45.0 } else { 135.0 }).rem_euclid(180.0);
                let icon = match ((turn + 22.5) / 45.0) as u32 % 4 {
                    0 => egui::CursorIcon::ResizeHorizontal,
                    1 => egui::CursorIcon::ResizeNwSe,
                    2 => egui::CursorIcon::ResizeVertical,
                    _ => egui::CursorIcon::ResizeNeSw,
                };
                ui.ctx().set_cursor_icon(icon);
            }
            if let (Some((corner, start)), Some(p)) = (self.grab, resp.interact_pointer_pos()) {
                let to = (p - canvas.center()) / z;
                *l = compose::resize(start, src, corner, (to.x, to.y), alt);
            } else if resp.dragged() {
                let d = resp.drag_delta() / z;
                l.x += d.x;
                l.y += d.y;
            }
            if self.text.is_none() && self.digits.is_none() && !ui.ctx().egui_wants_keyboard_input() {
                let step = if shift { 10.0 } else { 1.0 };
                ui.input(|i| {
                    for (key, dx, dy) in [(egui::Key::ArrowLeft, -1.0, 0.0), (egui::Key::ArrowRight, 1.0, 0.0), (egui::Key::ArrowUp, 0.0, -1.0), (egui::Key::ArrowDown, 0.0, 1.0)] {
                        if i.key_pressed(key) {
                            l.x += dx * step;
                            l.y += dy * step;
                        }
                    }
                });
            }
            // Snap centre and unrotated edges to the canvas centre and edges.
            let mut snapped = [None, None];
            if resp.drag_stopped() && self.grab.is_none() && self.snap && !alt {
                let half = vec2(src.0, src.1) * l.scale / 2.0;
                let reach = 8.0 / z;
                for (axis, pos, half, limit) in [(0, &mut l.x, half.x, w as f32 / 2.0), (1, &mut l.y, half.y, h as f32 / 2.0)] {
                    let targets = [0.0, -limit + half, limit - half];
                    if let Some(t) = targets.into_iter().find(|t| (*pos - t).abs() < reach) {
                        *pos = t;
                        snapped[axis] = Some(t);
                    }
                }
            }
            if before.layer != *l {
                edit.dirty = true;
                self.pending.get_or_insert((name.clone(), Some(before)));
            }
            let l = edit.layer;
            let centre = canvas.center() + vec2(l.x, l.y) * z;
            let half = vec2(src.0, src.1) * l.scale * z / 2.0;
            let rot = egui::emath::Rot2::from_angle(l.angle.to_radians());
            let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].map(|c| centre + rot * (c * half));
            let mut mesh = Mesh::with_texture(edit.texture.id());
            let [left, top, right, bottom] = l.crop;
            let uvs = [pos2(left, top), pos2(1.0 - right, top), pos2(1.0 - right, 1.0 - bottom), pos2(left, 1.0 - bottom)];
            for (p, uv) in corners.into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex { pos: p, uv, color: Color32::WHITE });
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            // Outside the canvas is cut off in the saved file.
            painter.with_clip_rect(canvas).add(mesh);
            if let Some(tex) = &original {
                if !l.keep_base && self.ghost > 0.0 {
                    painter.image(tex.id(), canvas, full, Color32::WHITE.gamma_multiply(self.ghost));
                }
            }
            painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, theme::PINK)));
            let grip = ui.ctx().animate_bool_with_time(resp.id.with("grip"), resp.hovered() || resp.dragged(), theme::FAST);
            for p in corners {
                painter.circle(p, 3.0 + grip * 2.0, theme::VOID, Stroke::new(1.5, theme::PINK));
            }
        }

        painter.rect_stroke(canvas, 0.0, (1.0, theme::SLATE), egui::StrokeKind::Outside);
        if self.show_guides {
            let line = |a: Pos2, b: Pos2, c: Color32| painter.line_segment([a, b], Stroke::new(1.0, c));
            let c = canvas.center();
            line(pos2(c.x, canvas.top()), pos2(c.x, canvas.bottom()), theme::CYAN);
            line(pos2(canvas.left(), c.y), pos2(canvas.right(), c.y), theme::CYAN);
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                let p = canvas.lerp_inside(vec2(t, t));
                line(pos2(p.x, canvas.top()), pos2(p.x, canvas.bottom()), theme::CYAN.gamma_multiply(0.25));
                line(pos2(canvas.left(), p.y), pos2(canvas.right(), p.y), theme::CYAN.gamma_multiply(0.25));
            }
            // The 118px visible circle inside hit circle canvases.
            if name.starts_with("hitcircle") || name.contains("circle") && name.starts_with("slider") && !name.contains("follow") || name == "approachcircle" {
                painter.circle_stroke(c, 59.0 * z, Stroke::new(1.0, theme::GOLD));
            }
            let anchor = anchor_of(&name).pos_in_rect(&canvas);
            painter.circle_filled(anchor, 4.0, theme::GOLD);
        }
        let hint = if has_layer { tr!("corners or wheel: scale · arrows: 1 px · Ctrl+wheel: zoom", "уголки и колесо — масштаб · стрелки — 1 px · Ctrl+колесо — зум") } else { tr!("drop your image here", "перетащите сюда свою картинку") };
        painter.text(area.left_bottom() + vec2(12.0, -10.0), Align2::LEFT_BOTTOM, format!("{w}×{h} · {:.0}%   {hint}", z * 100.0), FontId::monospace(12.0), theme::FOG);
        let dropping = ui.input(|i| !i.raw.hovered_files.is_empty());
        let drop = ui.ctx().animate_bool_with_time(egui::Id::unique("drop"), dropping, theme::SLOW);
        if drop > 0.0 {
            painter.rect_filled(area, 8.0, theme::VOID.gamma_multiply(0.85 * drop));
            painter.rect_stroke(area.shrink(8.0 + 8.0 * (1.0 - drop)), 8.0, (2.0, theme::PINK.gamma_multiply(drop)), StrokeKind::Inside);
            painter.text(area.center(), Align2::CENTER_CENTER, tr!("Release the file", "Отпустите файл"), FontId::new(24.0, theme::bold()), theme::PEARL.gamma_multiply(drop));
        }
        let zoom_delta = ui.input(|i| i.zoom_delta());
        if resp.hovered() && zoom_delta != 1.0 {
            self.zoom = (self.zoom * zoom_delta).clamp(0.1, 16.0);
        }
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
        if ctx.input(|i| i.viewport().close_requested()) && self.unsaved() > 0 && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave = Some(Leave::Exit);
        }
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
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            match self.tab {
                Tab::Editor => self.save_current(),
                Tab::Ini => self.save_ini(),
                _ => {}
            }
        }
        if self.skin.is_some() && self.tab != Tab::Ini && !ctx.egui_wants_keyboard_input() {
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
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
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
                    Tab::Preview => {
                        ui.horizontal_wrapped(|ui| {
                            theme::tabs(ui, "scenes", &preview::scenes(), &mut self.scene);
                            if theme::ghost(ui, if self.playing { tr!("Stop", "Стоп") } else { tr!("Play", "Играть") }).clicked() {
                                self.playing = !self.playing;
                            }
                            if theme::ghost(ui, tr!("Background…", "Фон карты…")).on_hover_text(tr!("Check how the skin reads over a beatmap picture. You can also drop one here", "Проверить, как скин читается на картинке карты. Её можно и перетащить сюда")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter(tr!("Images", "Изображения"), &["png", "jpg", "jpeg", "bmp", "webp"]).pick_file() {
                                    self.load_backdrop(&ctx, &path);
                                }
                            }
                            if self.backdrop.is_some() {
                                ui.colored_label(theme::ASH, tr!("Dim", "Затемнение"));
                                ui.add(egui::Slider::new(&mut self.dim, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                                if theme::ghost(ui, tr!("Remove", "Убрать")).clicked() {
                                    self.backdrop = None;
                                }
                            }
                        });
                        if self.playing {
                            self.clock += dt.min(0.1);
                            ui.ctx().request_repaint();
                        }
                        if let Some(skin) = &self.skin {
                            let ini = self.ini.as_deref().unwrap_or(&self.ini_view);
                            let view = preview::View { scene: self.scene, keys: &mut self.mania_keys, time: self.clock, backdrop: self.backdrop.as_ref().map(|b| (b, self.dim)) };
                            preview::show(ui, skin, &mut self.cache, ini, view);
                        }
                    }
                }
            });
        });
        self.toast(&ctx);
        // A finished gesture becomes one undo step.
        if !ctx.input(|i| i.pointer.any_down() || i.smooth_scroll_delta() != Vec2::ZERO) {
            if let Some(step) = self.pending.take() {
                self.push_undo(disk::Step::edit(step.0, step.1));
            }
        }
    }
}
