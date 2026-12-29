use std::collections::HashSet;

include!(concat!(env!("OUT_DIR"), "/template.rs"));

pub const MODES: [&str; 5] = ["osu!", "osu!taiko", "osu!catch", "osu!mania", "Interface"];

pub struct Element {
    pub mode: &'static str,
    pub group: String,
    /// File name without `.png`.
    pub name: String,
    /// Size in SD pixels, used when neither the skin nor the template has the image.
    pub size: (u32, u32),
}

// Elements the template folder does not contain (names from the osu! wiki).
// Sizes are starting points only; the canvas size is editable.
const EXTRA: &[(&str, &str, &str, u32, u32)] = &[
    ("osu!mania", "Keys", "mania-key1 mania-key1D mania-key2 mania-key2D mania-keyS mania-keySD", 50, 107),
    ("osu!mania", "Notes", "mania-note1 mania-note2 mania-noteS mania-note1H mania-note2H mania-noteSH mania-note1L mania-note2L mania-noteSL mania-note1T mania-note2T mania-noteST", 128, 64),
    ("osu!mania", "Stage", "mania-stage-left mania-stage-right", 64, 768),
    ("osu!mania", "Stage", "mania-stage-bottom mania-stage-hint", 256, 64),
    ("osu!mania", "Stage", "mania-stage-light", 50, 400),
    ("osu!mania", "Judgements", "mania-hit0 mania-hit50 mania-hit100 mania-hit200 mania-hit300 mania-hit300g", 180, 60),
    ("osu!mania", "Effects", "mania-warningarrow lightingN lightingL", 128, 128),
    ("osu!taiko", "Drum", "taiko-bar-left", 181, 200),
    ("osu!taiko", "Drum", "taiko-bar-right taiko-bar-right-glow", 1024, 200),
    ("osu!taiko", "Drum", "taiko-drum-inner taiko-drum-outer", 90, 200),
    ("osu!taiko", "Hitobject", "taiko-glow taiko-barline taiko-slider taiko-slider-fail taiko-hit300g", 160, 160),
    ("osu!taiko", "Pippidon", "pippidonclear pippidonfail pippidonidle pippidonkiai", 200, 184),
    ("osu!catch", "Catcher", "fruit-ryuuta", 306, 320),
    ("Interface", "Menu", "menu-snow cursor-ripple button-left button-middle button-right welcome_text options-offset-tick", 64, 64),
    ("Interface", "Song select", "songselect-top songselect-bottom selection-tab selection-mode-over selection-mods-over selection-random-over selection-options-over star rank-forum", 90, 90),
    ("Interface", "Song select", "mode-osu mode-taiko mode-fruits mode-mania mode-osu-med mode-taiko-med mode-fruits-med mode-mania-med mode-osu-small mode-taiko-small mode-fruits-small mode-mania-small", 64, 64),
    ("Interface", "Gameplay", "play-skip play-warningarrow arrow-pause arrow-warning masking-border fail-background pause-replay score-pp", 128, 128),
    ("Interface", "Results", "ranking-replay ranking-retry ranking-winner", 300, 100),
    ("Interface", "Mod Icon", "selection-mod-cinema selection-mod-key9 selection-mod-mirror selection-mod-target selection-mod-freemodallowed selection-mod-touchdevice", 68, 66),
    ("Interface", "Menu", "menu-background", 1024, 768),
    ("Interface", "Menu", "menu-back selection-mode selection-mods selection-random selection-options", 90, 90),
    ("Interface", "Results", "ranking-panel", 640, 600),
    ("Interface", "Results", "ranking-title ranking-graph ranking-accuracy ranking-maxcombo ranking-perfect", 300, 100),
    ("Interface", "Results", "ranking-X ranking-XH ranking-S ranking-SH ranking-A ranking-B ranking-C ranking-D", 300, 350),
];

/// Elements the game animates (osu! wiki). Their frames are `name-0`, `name-1`…
const ANIMATED: &str = "comboburst comboburst-fruits comboburst-mania followpoint sliderfollowcircle hit0 hit50 hit100 hit100k hit300 hit300g hit300k \
    taiko-hit0 taiko-hit100 taiko-hit100k taiko-hit300 taiko-hit300k taiko-hit300g taikobigcircleoverlay taikohitcircleoverlay taiko-flower-group \
    fruit-catcher-idle fruit-catcher-fail fruit-catcher-kiai fruit-ryuuta fruit-orange fruit-orange-overlay fruit-drop \
    mania-hit0 mania-hit50 mania-hit100 mania-hit200 mania-hit300 mania-hit300g mania-note1 mania-note2 mania-noteS mania-note1H mania-note2H mania-noteSH \
    mania-note1L mania-note2L mania-noteSL mania-note1T mania-note2T mania-noteST mania-stage-bottom mania-stage-light lightingL lightingN \
    play-skip scorebar-colour ranking-accuracy ranking-maxcombo ranking-perfect menu-back";
/// Animated elements whose frames have no hyphen: `sliderb0`.
const ANIMATED_JOINED: &str = "sliderb pippidonclear pippidonfail pippidonidle pippidonkiai";

/// For an animatable element or one of its frames: the element and the frame separator.
pub fn animation_of(name: &str) -> Option<(&str, &'static str)> {
    let kind = |base: &str| {
        if ANIMATED_JOINED.split_whitespace().any(|n| n == base) {
            Some("")
        } else {
            ANIMATED.split_whitespace().any(|n| n == base).then_some("-")
        }
    };
    if let Some(sep) = kind(name) {
        return Some((name, sep));
    }
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if stem.len() == name.len() {
        return None;
    }
    let (base, sep) = stem.strip_suffix('-').map_or((stem, ""), |b| (b, "-"));
    (kind(base) == Some(sep)).then_some((base, sep))
}

/// What a new skin starts with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Template {
    /// Every picture of the chosen modes, or only the required ones.
    pub full: bool,
    /// osu!, taiko, catch, mania.
    pub modes: [bool; 4],
}

impl Template {
    #[cfg(test)]
    pub const FULL: Template = Template { full: true, modes: [true; 4] };

    /// Does a new skin get the picture at template `path`? A minimal one leaves flashes, popups,
    /// note tails, the cursor centre and other extras to the game.
    pub fn includes(self, path: &str) -> bool {
        let stem = stem_of(path);
        let name = animation_of(stem).map_or(stem, |a| a.0);
        let listed = |list: &str| list.split_whitespace().any(|n| n == name || n.strip_suffix('*').is_some_and(|p| stem.starts_with(p)));
        let folder = path.split('/').next().unwrap_or("");
        // A full set also has the whole interface and everything in the folders of its modes.
        if self.full && (folder == "Interface" || MODES.iter().zip(self.modes).any(|(m, on)| on && *m == folder)) {
            return true;
        }
        listed(SHARED) || REQUIRED.iter().zip(self.modes).any(|(list, on)| on && listed(list))
    }
}

/// Pictures several modes use: having them does not mean a skin is made for the mode they are listed under.
pub fn is_shared(stem: &str) -> bool {
    let mut folders = TEMPLATE.iter().filter(|t| stem_of(t.0) == stem).map(|t| t.0.split('/').next());
    let first = folders.next();
    stem == "approachcircle" || SHARED.split_whitespace().any(|n| n == stem) || folders.any(|f| Some(f) != first)
}

/// Needed by every mode.
const SHARED: &str = "cursor cursortrail score-* scorebar-bg scorebar-colour";
/// Without these a mode looks broken or mixes two styles: osu!, taiko, catch, mania.
const REQUIRED: [&str; 4] = [
    "hitcircle hitcircleoverlay approachcircle reversearrow sliderscorepoint sliderfollowcircle sliderb default-* \
        hit0 hit50 hit100 hit100k hit300 hit300g hit300k \
        spinner-approachcircle spinner-bottom spinner-top spinner-middle spinner-middle2 spinner-glow",
    "taiko-bar-left taiko-bar-right taikohitcircle taikohitcircleoverlay taikobigcircle taikobigcircleoverlay approachcircle \
        taiko-hit0 taiko-hit100 taiko-hit100k taiko-hit300 taiko-hit300k taiko-roll-middle taiko-roll-end",
    "fruit-pear fruit-pear-overlay fruit-grapes fruit-grapes-overlay fruit-apple fruit-apple-overlay fruit-orange fruit-orange-overlay \
        fruit-bananas fruit-bananas-overlay fruit-drop fruit-catcher-idle fruit-catcher-fail fruit-catcher-kiai",
    "mania-key1 mania-key1D mania-key2 mania-key2D mania-keyS mania-keySD mania-note1 mania-note2 mania-noteS mania-note1H mania-note2H mania-noteSH \
        mania-note1L mania-note2L mania-noteSL mania-stage-left mania-stage-right mania-stage-hint \
        mania-hit0 mania-hit50 mania-hit100 mania-hit200 mania-hit300 mania-hit300g",
];

pub fn png_size(b: &[u8]) -> (u32, u32) {
    let at = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    (at(16), at(20))
}

pub fn elements() -> Vec<Element> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for &(path, bytes) in TEMPLATE {
        let parts: Vec<&str> = path.split('/').collect();
        let (name, factor) = split(parts[parts.len() - 1]);
        // lighting and sliderscorepoint are listed under two modes but are one file.
        if !seen.insert(name.to_string()) {
            continue;
        }
        let mode = MODES.into_iter().find(|m| *m == parts[0]).unwrap_or("Interface");
        let group = parts.get(1).filter(|_| parts.len() > 2).copied().unwrap_or("Other");
        out.push(Element { mode, group: group.into(), name: name.into(), size: sd_size(bytes, factor) });
    }
    for &(mode, group, names, w, h) in EXTRA {
        for name in names.split_whitespace() {
            // An animated element is listed by its frames.
            if !seen.contains(&format!("{name}-0")) && seen.insert(name.to_string()) {
                out.push(Element { mode, group: group.into(), name: name.into(), size: (w, h) });
            }
        }
    }
    out
}

/// Element name and pixels per SD pixel of a template file name.
pub fn split(file: &str) -> (&str, u32) {
    let stem = file.trim_end_matches(".png");
    stem.strip_suffix("@2x").map_or((stem, 1), |s| (s, 2))
}

/// Element name of a template path: `hit100` for `osu!/Hitburst/hit100@2x.png`.
pub fn stem_of(path: &str) -> &str {
    split(path.rsplit('/').next().unwrap_or(path)).0
}

fn sd_size(png: &[u8], factor: u32) -> (u32, u32) {
    let (w, h) = png_size(png);
    ((w / factor).max(1), (h / factor).max(1))
}

pub fn template_of(name: &str) -> Option<(&'static [u8], u32)> {
    TEMPLATE.iter().find_map(|(path, bytes)| {
        let (stem, factor) = split(path.rsplit('/').next()?);
        (stem == name).then_some((*bytes, factor))
    })
}

/// The standard picture that stands for an element: its own, or the first frame of an animation
/// that has only frames.
pub fn face_of(name: &str) -> Option<(&'static [u8], u32)> {
    template_of(name).or_else(|| animation_of(name).filter(|a| a.0 == name).and_then(|(base, sep)| template_of(&format!("{base}{sep}0"))))
}

/// The name as the game documents it: skins write `HitCircle.png`, and Windows does not care.
pub fn canonical(stem: &str) -> String {
    static NAMES: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let listed = elements().into_iter().map(|e| e.name);
        let animated = ANIMATED.split_whitespace().chain(ANIMATED_JOINED.split_whitespace()).map(String::from);
        listed.chain(animated).map(|n| (n.to_lowercase(), n)).collect()
    });
    let lower = stem.to_lowercase();
    if let Some(name) = names.get(&lower) {
        return name.clone();
    }
    // A frame: the element in its proper spelling and the same number.
    let base = lower.trim_end_matches(|c: char| c.is_ascii_digit());
    let element = names.get(base.strip_suffix('-').unwrap_or(base)).filter(|_| base.len() < lower.len());
    element.map_or_else(|| stem.to_string(), |n| format!("{n}{}", &lower[base.strip_suffix('-').unwrap_or(base).len()..]))
}

/// The element a frame belongs to: `hit100` for `hit100-3`, `sliderb` for `sliderb0`.
pub fn frame_parent(name: &str) -> Option<&str> {
    if let Some((base, _)) = animation_of(name) {
        return (base != name).then_some(base);
    }
    let (base, n) = name.rsplit_once('-')?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(base)
}

#[cfg(test)]
mod tests {
    #[test]
    fn templates_name_real_pictures() {
        use super::{Template, REQUIRED, SHARED, TEMPLATE};
        let stems: Vec<&str> = TEMPLATE.iter().map(|(p, _)| super::stem_of(p)).collect();
        for name in REQUIRED.iter().chain([&SHARED]).flat_map(|l| l.split_whitespace()) {
            let found = stems.iter().any(|s| *s == name || super::animation_of(s).is_some_and(|a| a.0 == name) || name.strip_suffix('*').is_some_and(|p| s.starts_with(p)));
            assert!(found, "no template picture for {name}");
        }
        let pick = |full, modes| Template { full, modes };
        let has = |t: Template, stem: &str| TEMPLATE.iter().any(|(p, _)| super::stem_of(p) == stem && t.includes(p));
        // Full osu! + mania: extras of both, nothing from the other two.
        let two = pick(true, [true, false, false, true]);
        assert!(has(two, "lighting") && has(two, "cursormiddle") && has(two, "mania-note1L-3") && has(two, "pause-retry"));
        assert!(!has(two, "fruit-pear") && !has(two, "taiko-bar-left"));
        let mania = pick(false, [false, false, false, true]);
        assert!(has(mania, "mania-note1L-3") && has(mania, "cursor") && !has(mania, "hitcircle") && !has(mania, "pause-retry"));
        assert!(!has(pick(false, [true; 4]), "lighting"));
        assert!(TEMPLATE.iter().all(|(p, _)| Template::FULL.includes(p)), "full with every mode is the whole template");
    }

    #[test]
    fn finds_the_animation_of_a_frame() {
        use super::animation_of as a;
        assert_eq!((a("hit100"), a("hit100-12")), (Some(("hit100", "-")), Some(("hit100", "-"))));
        assert_eq!((a("sliderb3"), a("pippidonidle")), (Some(("sliderb", "")), Some(("pippidonidle", ""))));
        assert_eq!(a("mania-note1L-0"), Some(("mania-note1L", "-")));
        // Font glyphs and plain elements are not animations.
        assert_eq!((a("default-1"), a("cursor"), a("sliderb-3")), (None, None, None));
    }
}
