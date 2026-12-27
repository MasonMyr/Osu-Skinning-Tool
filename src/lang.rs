//! Interface language: English by default, Russian by choice (remembered between runs).
use std::{path::PathBuf, sync::atomic::{AtomicBool, Ordering::Relaxed}};

static RU: AtomicBool = AtomicBool::new(false);

/// `tr!("English", "Русский")`
macro_rules! tr {
    ($en:expr, $ru:expr) => {
        if crate::lang::ru() { $ru } else { $en }
    };
}

/// `format!` with a string per language.
macro_rules! trf {
    ($en:literal, $ru:literal $(, $a:expr)*) => {
        if crate::lang::ru() { format!($ru $(, $a)*) } else { format!($en $(, $a)*) }
    };
}

pub fn ru() -> bool {
    RU.load(Relaxed)
}

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("osu-skin-editor/lang"))
}

pub fn load() {
    let saved = file().and_then(|f| std::fs::read_to_string(f).ok());
    RU.store(saved.is_some_and(|s| s == "ru"), Relaxed);
}

pub fn toggle() {
    let ru = !RU.fetch_xor(true, Relaxed);
    // Failing to remember the choice is harmless: the next run starts in English.
    if let Some(f) = file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, if ru { "ru" } else { "en" });
    }
}

/// Name of an element or sound group. In the data they are English, like the folders in `src/templates`.
pub fn group(name: &str) -> &str {
    if ru() { russian(name).unwrap_or(name) } else { name }
}

fn russian(name: &str) -> Option<&'static str> {
    Some(match name {
        "Catcher" => "Ловец",
        "Countdown" => "Обратный отсчёт",
        "Cursor" => "Курсор",
        "Drum" => "Барабан",
        "Effects" => "Эффекты",
        "Fruits" => "Фрукты",
        "Gameplay" => "Игра",
        "Grade Indicator" => "Маленькие оценки",
        "Hitburst" => "Результаты попаданий",
        "Hitcircle" => "Круги",
        "Hitcircle number" => "Номера на кругах",
        "Hitobject" => "Ноты",
        "Hitsounds" => "Хитсаунды",
        "Inputoverlay" => "Клавиши на экране",
        "Judgements" => "Оценки",
        "Keys" => "Клавиши",
        "Leaderboard Entry Number" => "Цифры таблицы рекордов",
        "Menu" => "Меню",
        "Mod Icon" => "Моды",
        "Notes" => "Ноты",
        "Other" => "Прочее",
        "Pause Screen" => "Пауза",
        "Pippidon" => "Pippidon",
        "Playfield" => "Игровое поле",
        "Results" => "Результаты",
        "Score Number" => "Цифры счёта",
        "Scorebar" => "Полоса здоровья",
        "Section Indicator" => "Итог отрезка",
        "Slidertrack" => "Слайдер",
        "Song select" => "Выбор песни",
        "Spinner" => "Спиннер",
        "Stage" => "Поле",
        "taiko" => "taiko",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_group_is_english_and_translated() {
        let elements = crate::catalog::elements();
        let groups = elements.iter().map(|e| e.group.as_str()).chain(crate::sound::KNOWN.iter().map(|g| g.0));
        for g in groups {
            assert!(g.is_ascii() && super::russian(g).is_some(), "{g}");
        }
    }
}
