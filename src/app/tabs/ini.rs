//! The skin.ini tab and its reference popup (keys and defaults from the osu! wiki).
use crate::{app::App, preview, skin::{self, ini}, theme};
use egui::{vec2, RichText, Stroke};

/// Section, key, default (or an example), English, Russian.
type Key = (&'static str, &'static str, &'static str, &'static str, &'static str);

const KEYS: &[Key] = &[
    ("General", "Name", "My skin", "Skin name", "Название скина"),
    ("General", "Author", "", "Who made it", "Автор"),
    ("General", "Version", "latest", "Layout rules: 1.0 to 2.7 or latest. Set a number before sharing", "Правила отображения: 1.0–2.7 или latest. Перед публикацией укажите номер"),
    ("General", "AnimationFramerate", "-1", "Frames per second; -1 plays all frames in one second", "Кадров в секунду; -1 — все кадры за секунду"),
    ("General", "AllowSliderBallTint", "0", "Tint the slider ball with the combo colour", "Красить шар слайдера цветом комбо"),
    ("General", "ComboBurstRandom", "0", "Show combobursts in random order", "Комбобёрсты в случайном порядке"),
    ("General", "CursorCentre", "1", "1: cursor anchored at its centre, 0: top left", "1 — курсор по центру картинки, 0 — по левому верхнему углу"),
    ("General", "CursorExpand", "1", "Cursor grows on click", "Курсор увеличивается при клике"),
    ("General", "CursorRotate", "1", "Cursor keeps rotating", "Курсор вращается"),
    ("General", "CursorTrailRotate", "1", "Cursor trail rotates", "След курсора вращается"),
    ("General", "CustomComboBurstSounds", "50,100", "Combo counts that play the comboburst sound", "На каких комбо играть звук комбобёрста"),
    ("General", "HitCircleOverlayAboveNumber", "1", "Draw the circle overlay above the number", "Оверлей круга поверх цифры"),
    ("General", "LayeredHitSounds", "1", "Always play hitnormal under other hitsounds", "Всегда подмешивать hitnormal"),
    ("General", "SliderBallFlip", "1", "Mirror the slider ball on the way back", "Отражать шар слайдера на обратном пути"),
    ("General", "SpinnerFadePlayfield", "0", "Black bars during spinners", "Чёрные полосы во время спиннера"),
    ("General", "SpinnerFrequencyModulate", "1", "Spin sound rises in pitch", "Тон звука спиннера растёт"),
    ("General", "SpinnerNoBlink", "0", "Keep the top spinner meter bar steady", "Верхняя полоса спиннера не мигает"),
    ("Colours", "Combo1", "255,192,0", "Combo colour, shown last", "Цвет комбо, показывается последним"),
    ("Colours", "Combo2", "0,202,0", "Combo colour, shown first", "Цвет комбо, показывается первым"),
    ("Colours", "Combo3", "18,124,255", "Combo colour 3", "Цвет комбо 3"),
    ("Colours", "Combo4", "242,24,57", "Combo colour 4", "Цвет комбо 4"),
    ("Colours", "Combo5", "255,128,255", "Combo colour 5 (up to Combo8)", "Цвет комбо 5 (всего до Combo8)"),
    ("Colours", "SliderBorder", "255,255,255", "Slider edge", "Кромка слайдера"),
    ("Colours", "SliderTrackOverride", "0,0,0", "One colour for every slider body", "Один цвет тела для всех слайдеров"),
    ("Colours", "SliderBall", "2,170,255", "Default slider ball colour", "Цвет стандартного шара слайдера"),
    ("Colours", "SpinnerBackground", "100,100,100", "Tint of spinner-background", "Оттенок spinner-background"),
    ("Colours", "InputOverlayText", "0,0,0", "Numbers on the input keys", "Цифры на клавишах ввода"),
    ("Colours", "MenuGlow", "0,78,155", "Main menu spectrum bars", "Полосы спектра в меню"),
    ("Colours", "SongSelectActiveText", "0,0,0", "Text of the selected song panel", "Текст выбранной панели песни"),
    ("Colours", "SongSelectInactiveText", "255,255,255", "Text of other song panels", "Текст остальных панелей"),
    ("Colours", "StarBreakAdditive", "255,182,193", "Star colour during breaks", "Цвет звёзд в перерыве"),
    ("Fonts", "HitCirclePrefix", "default", "Picture prefix for circle numbers, may include a folder", "Префикс картинок цифр на кругах, можно с папкой"),
    ("Fonts", "HitCircleOverlap", "-2", "Overlap of circle numbers, px", "Наложение цифр на кругах, px"),
    ("Fonts", "ScorePrefix", "score", "Picture prefix for score digits", "Префикс цифр счёта"),
    ("Fonts", "ScoreOverlap", "0", "Overlap of score digits", "Наложение цифр счёта"),
    ("Fonts", "ComboPrefix", "score", "Picture prefix for combo digits", "Префикс цифр комбо"),
    ("Fonts", "ComboOverlap", "0", "Overlap of combo digits", "Наложение цифр комбо"),
    ("CatchTheBeat", "HyperDash", "255,0,0", "Catcher colour during hyperdash", "Цвет ловца при гипердэше"),
    ("CatchTheBeat", "HyperDashFruit", "255,0,0", "Outline of hyperdash fruit", "Обводка гипер-фрукта"),
    ("CatchTheBeat", "HyperDashAfterImage", "255,0,0", "Trail after a hyperdash", "Шлейф после гипердэша"),
    ("Mania", "ColumnStart", "136", "Where the left column starts", "Где начинается левая колонка"),
    ("Mania", "ColumnRight", "19", "Right limit for columns", "Правая граница колонок"),
    ("Mania", "ColumnWidth", "30,30,30,30", "Width of each column", "Ширина каждой колонки"),
    ("Mania", "ColumnSpacing", "0,0,0", "Gaps between columns", "Зазоры между колонками"),
    ("Mania", "ColumnLineWidth", "2,2,2,2,2", "Separator widths", "Толщина разделителей"),
    ("Mania", "BarlineHeight", "1.2", "Barline thickness", "Толщина тактовой черты"),
    ("Mania", "HitPosition", "402", "Height of the judgement line", "Высота линии попадания"),
    ("Mania", "LightPosition", "413", "Height of stage lights", "Высота подсветки колонок"),
    ("Mania", "ScorePosition", "325", "Height of hit results", "Высота оценок"),
    ("Mania", "ComboPosition", "111", "Height of the combo counter", "Высота счётчика комбо"),
    ("Mania", "JudgementLine", "1", "Extra line above the stage hint", "Доп. линия над stage-hint"),
    ("Mania", "LightingNWidth", "30,30,30,30", "Width of note hit lighting", "Ширина вспышки нот"),
    ("Mania", "LightingLWidth", "30,30,30,30", "Width of hold note lighting", "Ширина вспышки длинных нот"),
    ("Mania", "LightFramePerSecond", "60", "Speed of the stage light animation", "Скорость анимации подсветки"),
    ("Mania", "SpecialStyle", "0", "Special lane: 0 none, 1 left, 2 right", "Особая дорожка: 0 нет, 1 слева, 2 справа"),
    ("Mania", "UpsideDown", "0", "Notes fly upwards", "Ноты летят вверх"),
    ("Mania", "SplitStages", "0", "Split the stage in two", "Разделить поле на две части"),
    ("Mania", "StageSeparation", "40", "Distance between split stages", "Расстояние между частями поля"),
    ("Mania", "KeysUnderNotes", "0", "Notes cover the keys", "Ноты перекрывают клавиши"),
    ("Mania", "NoteBodyStyle", "1", "Hold body: 0 stretch, 1 repeat from top, 2 from bottom", "Тело длинной ноты: 0 растянуть, 1 повтор сверху, 2 снизу"),
    ("Mania", "Colour1", "0,0,0,255", "Background of column 1 (Colour2, …)", "Фон колонки 1 (Colour2, …)"),
    ("Mania", "ColourLight1", "55,255,255", "Light of column 1", "Подсветка колонки 1"),
    ("Mania", "ColourColumnLine", "255,255,255,255", "Column separators", "Разделители колонок"),
    ("Mania", "ColourBarline", "255,255,255,255", "Barline colour", "Цвет тактовой черты"),
    ("Mania", "ColourJudgementLine", "255,255,255", "Judgement line colour", "Цвет линии попадания"),
    ("Mania", "ColourHold", "255,191,51,255", "Combo counter during a hold", "Комбо во время удержания"),
    ("Mania", "ColourBreak", "255,0,0", "Combo counter on a break", "Комбо при обрыве"),
    ("Mania", "KeyImage0", "mania-key1", "Key picture of the first column (KeyImage0D: pressed)", "Клавиша первой колонки (KeyImage0D — нажатая)"),
    ("Mania", "NoteImage0", "mania-note1", "Note of the first column (0H head, 0L body, 0T tail)", "Нота первой колонки (0H начало, 0L тело, 0T конец)"),
    ("Mania", "StageLeft", "mania-stage-left", "Left border picture", "Левый край поля"),
    ("Mania", "StageRight", "mania-stage-right", "Right border picture", "Правый край поля"),
    ("Mania", "StageBottom", "mania-stage-bottom", "Bottom picture", "Низ поля"),
    ("Mania", "StageHint", "mania-stage-hint", "Judgement line picture", "Картинка линии попадания"),
    ("Mania", "StageLight", "mania-stage-light", "Column light picture", "Картинка подсветки"),
    ("Mania", "WarningArrow", "mania-warningarrow", "Arrow before the map starts", "Стрелка перед началом"),
    ("Mania", "Hit300g", "mania-hit300g", "Picture for MAX (also Hit300, Hit200, …)", "Картинка MAX (так же Hit300, Hit200, …)"),
];

/// Adds a key with its default; a new `[Mania]` section needs its `Keys` line first.
fn add_key(text: &str, section: &str, key: &str, value: &str) -> String {
    let text = if section == "Mania" && ini::get(text, "Mania", "Keys").is_none() { ini::set(text, "Mania", "Keys", "4") } else { text.to_string() };
    ini::set(&text, section, key, value)
}

impl App {
    pub(in crate::app) fn load_ini(&mut self) {
        let Some(skin) = &self.skin else { return };
        self.ini = skin.read_ini();
        self.ini_view = skin.read_ini_loosely();
        self.ini_disk = self.ini.clone().unwrap_or_default();
        self.ini_dirty = false;
    }

    /// Settings of the skin for everything but the editor of the file itself.
    pub(in crate::app) fn settings(&self) -> &str {
        self.ini.as_deref().unwrap_or(&self.ini_view)
    }

    /// Writes skin.ini unless another program changed it meanwhile; then the user decides.
    pub(in crate::app) fn store_ini(&mut self) -> Result<(), String> {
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

    pub(in crate::app) fn save_ini(&mut self) {
        if self.ini_dirty && self.ini.is_ok() {
            let result = self.store_ini();
            self.say(result.map(|()| tr!("skin.ini saved", "skin.ini сохранён").to_string()));
        }
    }

    pub(in crate::app) fn conflict_dialog(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app) fn ini_tab(&mut self, ui: &mut egui::Ui) {
        let name = self.skin.as_ref().map(|s| skin::name_of(&s.dir)).unwrap_or_default();
        let text = match &mut self.ini {
            Ok(t) => t,
            Err(e) => {
                ui.colored_label(theme::GOLD, e.as_str());
                return;
            }
        };
        let (mut changed, mut save, mut reload) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            for (key, default) in [("Combo1", [255, 192, 0]), ("Combo2", [0, 202, 0]), ("Combo3", [18, 124, 255]), ("Combo4", [242, 24, 57]), ("SliderBorder", [255, 255, 255])] {
                let parsed: Vec<u8> = ini::get(text, "Colours", key).unwrap_or("").split(',').filter_map(|p| p.trim().parse().ok()).collect();
                let mut rgb = <[u8; 3]>::try_from(parsed).unwrap_or(default);
                ui.label(key);
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    *text = ini::set(text, "Colours", key, &format!("{},{},{}", rgb[0], rgb[1], rgb[2]));
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr!("Add a mania section:", "Добавить секцию mania:"));
            for keys in [4, 5, 6, 7, 8] {
                if ui.button(format!("{keys}K")).clicked() {
                    let widths = vec!["30"; keys].join(",");
                    text.push_str(&format!("\r\n[Mania]\r\nKeys: {keys}\r\nColumnWidth: {widths}\r\nHitPosition: 402\r\n"));
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            save |= ui.add_enabled_ui(self.ini_dirty || changed, |ui| theme::primary(ui, tr!("Save skin.ini", "Сохранить skin.ini"))).inner.clicked();
            reload = ui.add_enabled_ui(self.ini_dirty, |ui| theme::ghost(ui, tr!("Discard edits", "Убрать правки"))).inner.clicked();
            if theme::ghost(ui, tr!("Default", "По умолчанию")).on_hover_text(tr!("Replace the text with a new skin's skin.ini. Nothing is written until you save", "Заменить текст на skin.ini нового скина. Файл не меняется, пока не сохраните")).clicked() {
                *text = ini::default(&name);
                changed = true;
            }
            if theme::ghost(ui, tr!("Reference", "Справка")).clicked() {
                self.ini_help = true;
            }
        });
        egui::Frame::new().fill(theme::VOID).stroke(Stroke::new(1.0, theme::IRON)).corner_radius(8).inner_margin(12).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let edit = egui::TextEdit::multiline(text).code_editor().frame(egui::Frame::NONE).desired_width(f32::INFINITY).min_size(ui.available_size());
                changed |= ui.add(edit).changed();
            });
        });
        if self.ini_help {
            let search = &mut self.ini_search;
            let mut close = false;
            let modal = egui::Modal::new(egui::Id::unique("ini-help")).frame(theme::card()).show(ui.ctx(), |ui| {
                ui.set_width(720.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("skin.ini reference", "Справка по skin.ini")).heading());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = theme::ghost(ui, tr!("Close", "Закрыть")).clicked();
                        ui.hyperlink_to(tr!("Full wiki page", "Полная статья wiki"), tr!("https://osu.ppy.sh/wiki/en/Skinning/skin.ini", "https://osu.ppy.sh/wiki/ru/Skinning/skin.ini"));
                    });
                });
                ui.colored_label(theme::FOG, tr!("Keys are case sensitive. “Add” writes the key with the value shown; then save the file.", "Регистр в ключах важен. «Добавить» вписывает ключ с показанным значением; затем сохраните файл."));
                ui.add(theme::field(search, tr!("Search", "Поиск")).desired_width(f32::INFINITY));
                let find = search.to_lowercase();
                let height = (ui.ctx().content_rect().height() - 240.0).max(200.0);
                egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink(false).show(ui, |ui| {
                    let mut section = "";
                    let several = ini::mania_sections(text) > 1;
                    for &(s, key, default, en, ru) in KEYS {
                        let about = tr!(en, ru);
                        if !format!("{s} {key} {about}").to_lowercase().contains(&find) {
                            continue;
                        }
                        if s != section {
                            section = s;
                            ui.add_space(12.0);
                            ui.label(RichText::new(format!("[{s}]")).monospace().color(theme::PINK));
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(560.0);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(RichText::new(format!("{key}: {default}")).monospace());
                                ui.colored_label(theme::ASH, about);
                                if preview::ignores(s, key) {
                                    ui.colored_label(theme::FOG, tr!("Not shown in the preview", "В превью не показывается"));
                                }
                            });
                            ui.allocate_ui_with_layout(vec2(120.0, 32.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if s == "Mania" && several {
                                    ui.colored_label(theme::FOG, tr!("add by hand", "впишите сами")).on_hover_text(tr!("This skin.ini has several [Mania] sections, one per key count. Write the key into the one you need", "В этом skin.ini несколько секций [Mania], по одной на число клавиш. Впишите ключ в нужную"));
                                } else if ini::get(text, s, key).is_some() {
                                    ui.colored_label(theme::MINT, tr!("in file", "в файле"));
                                } else if theme::ghost(ui, tr!("Add", "Добавить")).clicked() {
                                    *text = add_key(text, s, key, default);
                                    changed = true;
                                }
                            });
                        });
                    }
                });
            });
            if close || modal.should_close() {
                self.ini_help = false;
            }
        }
        if changed {
            self.ini_dirty = true;
            self.cache = Default::default();
        }
        if save {
            self.save_ini();
        }
        if reload {
            self.load_ini();
            self.cache = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key of the reference is either read by the preview or listed as not shown, here and in the document.
    #[test]
    fn every_key_is_previewed_or_said_not_to_be() {
        let drawn = [include_str!("../../preview.rs"), include_str!("../../preview/osu.rs"), include_str!("../../preview/taiko.rs"), include_str!("../../preview/catch.rs"), include_str!("../../preview/mania.rs"), include_str!("../../preview/menu.rs"), include_str!("../../preview/spinner.rs"), include_str!("../../preview/results.rs")].concat();
        let document = include_str!("../../../docs/preview-differences.md");
        for &(section, key, ..) in KEYS {
            if preview::ignores(section, key) {
                assert!(document.contains(&format!("`{key}`")), "{key} is not in the document");
                continue;
            }
            // Numbered keys are built from their stem.
            let stem = key.trim_end_matches(|c: char| c.is_ascii_digit());
            assert!(drawn.contains(&format!("\"{key}\"")) || stem != key && drawn.contains(&format!("{stem}{{")), "[{section}] {key} does nothing in the preview");
        }
    }

    #[test]
    fn a_mania_key_brings_its_section() {
        let text = add_key("[General]\r\nName: a\r\n", "Mania", "HitPosition", "402");
        assert_eq!(ini::get(&text, "Mania", "Keys"), Some("4"));
        assert_eq!(ini::get(&text, "Mania", "HitPosition"), Some("402"));
        assert_eq!((ini::mania_sections(&text), ini::mania_sections(&format!("{text}[mania] // 7K\r\nKeys: 7"))), (1, 2));
    }
}
