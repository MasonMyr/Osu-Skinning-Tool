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

/// Element and sound group names are Russian in the data (the template folders are named so).
pub fn group(name: &str) -> &str {
    if ru() {
        return name;
    }
    match name {
        "Клавиши" => "Keys",
        "Ноты" => "Notes",
        "Оценки" => "Judgements",
        "Поле" => "Stage",
        "Эффекты" => "Effects",
        "Барабан" => "Drum",
        "Меню" => "Menu",
        "Результаты" => "Results",
        "Хитсаунды" => "Hitsounds",
        "Игра" => "Gameplay",
        "Прочее" => "Other",
        "Выбор песни" => "Song select",
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_group_has_an_english_name() {
        let elements = crate::catalog::elements();
        let groups = elements.iter().map(|e| e.group.as_str()).chain(crate::sound::KNOWN.iter().map(|g| g.0));
        for g in groups {
            assert!(super::group(g).is_ascii(), "no English name for {g}");
        }
    }
}
