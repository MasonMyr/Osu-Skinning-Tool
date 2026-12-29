//! Reading and changing `skin.ini` text without touching its comments and order.

pub fn default(name: &str) -> String {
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
    sections.into_iter().find(|s| get(s, "Mania", "Keys").and_then(|k| k.parse().ok()) == Some(keys)).unwrap_or_default()
}

pub fn get<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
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
pub fn set(text: &str, section: &str, key: &str, value: &str) -> String {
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
    fn reads_commented_headers() {
        let ini = "[General]    // Misc\r\nName: a\r\n[Fonts]// numbers\r\nScoreOverlap: 8   // px\r\n";
        assert_eq!(get(ini, "Fonts", "ScoreOverlap"), Some("8"));
        assert_eq!(set(ini, "Fonts", "ScoreOverlap", "9").matches("[Fonts]").count(), 1);
    }

    #[test]
    fn finds_the_mania_section() {
        let ini = "[General]\nName: a\n[Mania]\nKeys: 4\nHitPosition: 1\n[Mania]\nKeys: 7\nHitPosition: 2\n[Fonts]\n";
        assert_eq!(get(&mania_section(ini, 7), "Mania", "HitPosition"), Some("2"));
        assert!(mania_section(ini, 5).is_empty());
    }
}
