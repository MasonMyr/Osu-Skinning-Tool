//! Interface languages. English is written in the code and doubles as the key; every other language
//! is a file in `locales/` that `build.rs` puts into the program (see `locales/README.md`), or one
//! put into a `locales` folder next to the program. The choice is remembered between runs.
use crate::settings;
use std::{collections::HashMap, fmt::Display, path::Path, sync::{OnceLock, atomic::{AtomicUsize, Ordering::Relaxed}}};

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// The translation of an English string, or that string where there is none.
macro_rules! tr {
    ($english:expr) => {
        crate::lang::get($english)
    };
}

/// `tr!` with named places: `trf!("Opened {name}", name = skin)`.
macro_rules! trf {
    ($english:literal $(, $name:ident = $value:expr)*) => {
        crate::lang::fill(tr!($english), &[$((stringify!($name), &$value as &dyn std::fmt::Display)),*])
    };
}

pub struct Language {
    /// The name of its file, such as `ru`.
    pub code: String,
    /// What the language calls itself.
    pub name: String,
    words: HashMap<String, String>,
}

/// One file of translations.
fn read(code: &str, json: &str) -> Result<Language, serde_json::Error> {
    // Notepad may put a byte order mark in front.
    let mut words: HashMap<String, String> = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
    let name = words.remove("@name").unwrap_or_else(|| code.into());
    Ok(Language { code: code.into(), name, words })
}

/// Files of a folder join the languages; one with the code of a known language replaces it. A file
/// that cannot be read is left out.
fn add_from(folder: &Path, languages: &mut Vec<Language>) {
    let mut files: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for path in files {
        let (Some(code), Ok(json)) = (path.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&path)) else { continue };
        let Ok(language) = read(code, &json) else { continue };
        match languages.iter_mut().find(|l| l.code == language.code) {
            Some(known) => *known = language,
            None => languages.push(language),
        }
    }
}

/// English first, then the built-in `locales/`, then what lies next to the program.
pub fn all() -> &'static [Language] {
    static ALL: OnceLock<Vec<Language>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut languages = vec![Language { code: "en".into(), name: "English".into(), words: HashMap::new() }];
        // A broken built-in file does not get past the tests.
        languages.extend(LOCALES.iter().map(|&(code, json)| read(code, json).unwrap_or_else(|e| panic!("locales/{code}.json: {e}"))));
        if let Some(beside) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("locales"))) {
            add_from(&beside, &mut languages);
        }
        languages
    })
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// The place of the chosen language in `all`.
pub fn current() -> usize {
    CURRENT.load(Relaxed)
}

pub fn set(index: usize) {
    if let Some(language) = all().get(index) {
        CURRENT.store(index, Relaxed);
        settings::save("lang", &language.code);
    }
}

pub fn load() {
    let saved = settings::load("lang");
    CURRENT.store(all().iter().position(|l| saved.as_deref() == Some(l.code.as_str())).unwrap_or(0), Relaxed);
}

pub fn get(english: &str) -> &str {
    all()[current()].words.get(english).filter(|w| !w.is_empty()).map_or(english, String::as_str)
}

/// Puts the values into the `{name}` places of a text, in whatever order the language wants them.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let place = after.split_once('}').and_then(|(name, tail)| Some((values.iter().find(|v| v.0 == name)?, tail)));
        match place {
            Some(((_, value), tail)) => {
                out += &value.to_string();
                rest = tail;
            }
            // Not one of ours: kept as written.
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};

    /// The string literal at the start of `code`, and what follows it.
    fn literal(code: &str) -> Option<(String, &str)> {
        let mut text = String::new();
        let mut chars = code.strip_prefix('"')?.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => return Some((text, &code[i + 2..])),
                '\\' => match chars.next()?.1 {
                    'n' => text.push('\n'),
                    other => text.push(other),
                },
                c => text.push(c),
            }
        }
        None
    }

    /// Every English string written inside `tr!` or `trf!`.
    fn in_code(dir: &Path, out: &mut BTreeSet<String>) {
        for path in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                in_code(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("lang.rs") {
                let source = fs::read_to_string(&path).unwrap();
                for (at, open) in ["tr!(", "trf!("].iter().flat_map(|m| source.match_indices(m)) {
                    // `include_str!(` is not ours.
                    if !source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        out.extend(literal(source[at + open.len()..].trim_start()).map(|l| l.0));
                    }
                }
            }
        }
    }

    fn places(text: &str) -> BTreeSet<&str> {
        text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect()
    }

    /// Russian is complete; other languages may be in part, but never with strings the program does
    /// not have or with lost `{places}`.
    #[test]
    fn locales_match_the_program() {
        let mut used = BTreeSet::new();
        in_code(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut used);
        // Text kept in tables.
        used.extend(crate::skin::describe::texts().chain(crate::app::table_texts()).map(String::from));
        used.extend(crate::skin::catalog::elements().into_iter().map(|e| e.group));
        used.extend(crate::sound::KNOWN.iter().map(|g| g.0.to_string()));
        // The group of a template picture that lies in no subfolder; none does today.
        used.insert("Other".into());
        // Only the files of the repository: a developer may have others next to the test program.
        for language in &LOCALES.iter().map(|&(code, json)| read(code, json).unwrap()).collect::<Vec<_>>() {
            let code = language.code.as_str();
            for (english, translated) in &language.words {
                assert!(used.contains(english), "{code}: the program has no string {english:?}");
                assert!(translated.is_empty() || places(english) == places(translated), "{code}: {english:?} and {translated:?} differ in their {{places}}");
            }
            if code == "ru" {
                let missing: Vec<_> = used.iter().filter(|u| !language.words.contains_key(*u)).collect();
                assert!(missing.is_empty(), "{code} lacks {missing:#?}");
            }
        }
    }

    #[test]
    fn files_next_to_the_program_add_and_replace() {
        let dir = std::env::temp_dir().join(format!("osu-skin-editor-locales-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("xx.json"), "\u{feff}{\"@name\": \"New\", \"Cancel\": \"No\"}").unwrap();
        fs::write(dir.join("ru.json"), "{\"@name\": \"Mine\"}").unwrap();
        fs::write(dir.join("broken.json"), "{").unwrap();
        let mut languages = vec![read("ru", "{}").unwrap()];
        add_from(&dir, &mut languages);
        let found: Vec<_> = languages.iter().map(|l| (l.code.as_str(), l.name.as_str())).collect();
        assert_eq!(found, [("ru", "Mine"), ("xx", "New")]);
        assert_eq!(languages[1].words["Cancel"], "No");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn places_are_filled_in_any_order() {
        assert_eq!(fill("{b} of {a}, {a}", &[("a", &1), ("b", &"two")]), "two of 1, 1");
        // A value is not searched again, and unknown places stay.
        assert_eq!(fill("{a} {x} {", &[("a", &"{b}"), ("b", &2)]), "{b} {x} {");
    }
}
