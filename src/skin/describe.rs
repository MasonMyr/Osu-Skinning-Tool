//! What each element is and when the game shows it, after the osu! wiki.
use super::catalog;

/// Names separated by spaces (`*` matches any rest) and the description. The first match wins.
const ABOUT: &[(&str, &str)] = &[
    // Cursor
    ("cursor", "The mouse cursor in menus and during play."),
    ("cursormiddle", "The centre of the cursor. It does not rotate or grow on click."),
    ("cursortrail", "The trail left behind the moving cursor."),
    ("cursor-smoke", "The line drawn while the smoke key is held."),
    ("cursor-ripple", "Rings that spread from the cursor on click."),
    // osu!
    ("hitcircle", "The circle you click. The game tints it with the combo colour."),
    ("hitcircleoverlay", "Drawn over the hit circle and not tinted: the rim and shine."),
    ("hitcircleselect", "Marks the selected circle in the beatmap editor."),
    ("approachcircle", "The ring that closes in on a circle and shows when to click."),
    ("followpoint", "The dots that lead the eye from one object to the next."),
    ("reversearrow", "Shows that a slider goes back again."),
    ("sliderstartcircle sliderstartcircleoverlay", "The circle at the start of a slider. Without it the game uses the hit circle."),
    ("sliderendcircle sliderendcircleoverlay", "The circle at the end of a slider. Without it the game uses the hit circle."),
    ("sliderb*", "The ball that travels along a slider."),
    ("sliderfollowcircle", "The ring around the ball while you hold the slider."),
    ("sliderscorepoint", "The small points along a slider that give extra combo."),
    ("sliderpoint10 sliderpoint30", "The number that pops up when a slider point or end is hit."),
    ("default-*", "Digits of the combo number on hit circles."),
    ("hit0 hit0-*", "The miss mark."),
    ("hit50 hit50-*", "Shown after a hit worth 50 points."),
    ("hit100 hit100-* hit100k hit100k-*", "Shown after a hit worth 100 points; the k version ends a combo."),
    ("hit300 hit300-* hit300g hit300g-* hit300k hit300k-*", "Shown after a perfect hit of 300 points; g and k versions end a combo."),
    ("lighting", "The flash at the place of a hit."),
    ("particle50 particle100 particle300", "Sparks that fly from a hit result."),
    ("spinner-approachcircle", "The ring that closes in while a spinner lasts."),
    ("spinner-background", "The back of the old style spinner."),
    ("spinner-circle", "The turning disc of the old style spinner."),
    ("spinner-metre", "The bars that fill up in the old style spinner."),
    ("spinner-bottom spinner-top spinner-middle spinner-middle2 spinner-glow", "A layer of the new style spinner."),
    ("spinner-spin", "The “spin!” hint."),
    ("spinner-clear", "Shown once the spinner is complete."),
    ("spinner-osu", "The older text shown at the start of a spinner."),
    ("spinner-rpm", "The panel with the spinning speed."),
    ("spinner-warning", "A warning before a spinner."),
    // taiko
    ("taikohitcircle taikohitcircleoverlay taikohitcircleoverlay-*", "A small note. The game tints it red or blue."),
    ("taikobigcircle taikobigcircleoverlay taikobigcircleoverlay-*", "A big note, hit with both keys."),
    ("taiko-bar-left", "The drum on the left, with the keys."),
    ("taiko-bar-right taiko-bar-right-glow", "The lane the notes travel on; the glow one is for kiai."),
    ("taiko-drum-inner taiko-drum-outer", "The flash of the drum when a key is pressed."),
    ("taiko-roll-middle taiko-roll-end", "Parts of the yellow drum roll."),
    ("taiko-barline", "The line that marks the start of a measure."),
    ("taiko-glow", "The glow around the hit area during kiai."),
    ("taiko-slider taiko-slider-fail", "The scrolling strip above the lane, and its look after misses."),
    ("taiko-hit*", "The result shown at the hit area."),
    ("taiko-flower-group taiko-flower-group-*", "Flowers that appear behind the character during kiai."),
    ("pippidon*", "The character above the lane, for each mood."),
    // catch
    ("fruit-catcher-*", "The catcher that collects fruit: idle, fail or kiai."),
    ("fruit-ryuuta fruit-ryuuta-*", "The old style catcher."),
    ("fruit-drop fruit-drop-*", "The small drops along juice streams."),
    ("fruit-bananas fruit-bananas-overlay", "The bananas of a banana shower."),
    ("fruit-*", "A fruit to catch. The overlay is not tinted."),
    // mania
    ("mania-key*", "A key below a column; the D version is shown while pressed."),
    ("mania-note*H mania-note*H-*", "The head of a long note."),
    ("mania-note*L mania-note*L-*", "The body of a long note."),
    ("mania-note*T mania-note*T-*", "The tail of a long note."),
    ("mania-note*", "A falling note."),
    ("mania-stage-left mania-stage-right", "The borders of the stage."),
    ("mania-stage-bottom mania-stage-bottom-*", "The decoration under the stage."),
    ("mania-stage-hint", "The judgement line where notes are hit."),
    ("mania-stage-light mania-stage-light-*", "The light in a column when its key is pressed."),
    ("mania-hit*", "The judgement shown after a note."),
    ("mania-warningarrow", "The arrow before the notes start."),
    ("lightingN lightingN-*", "The flash of a hit note."),
    ("lightingL lightingL-*", "The flash while a long note is held."),
    // Gameplay interface
    ("scorebar-bg", "The background of the health bar."),
    ("scorebar-colour scorebar-colour-*", "The health bar itself."),
    ("scorebar-ki scorebar-kidanger scorebar-kidanger2", "The mark at the end of the health bar; it changes as health drops."),
    ("scorebar-marker", "The mark of the newer health bar layout."),
    ("score-pp", "The pp label next to the counter."),
    ("score-*", "Digits and signs of the score, accuracy and combo."),
    ("scoreentry-*", "Digits of the leaderboard on the left."),
    ("inputoverlay-background inputoverlay-key", "The key press counter on the right edge."),
    ("comboburst*", "A character that bursts in from the side at combo milestones."),
    ("count1 count2 count3 go ready", "The countdown before a map starts."),
    ("section-pass section-fail", "Shown in a break: the last part went well or badly."),
    ("play-skip play-skip-*", "The button that skips the intro or a break."),
    ("play-unranked", "The mark that the score will not be ranked."),
    ("play-warningarrow arrow-pause arrow-warning", "Arrows that warn that play is about to resume."),
    ("multi-skipped", "Shown when a player asked to skip in multiplayer."),
    ("masking-border", "The border that hides the edges on wide screens."),
    ("fail-background failbackground", "The picture shown when you fail."),
    ("pause-overlay", "The background of the pause screen."),
    ("pause-continue pause-retry pause-back pause-replay", "A button of the pause or fail screen."),
    ("star star2", "Stars: difficulty rating and the sparks of breaks and kiai."),
    // Results
    ("ranking-*-small", "The small grade next to a map in the list."),
    ("ranking-X ranking-XH ranking-S ranking-SH ranking-A ranking-B ranking-C ranking-D", "The big grade on the results screen; H means with Hidden or Flashlight."),
    ("ranking-panel", "The panel with the numbers on the results screen."),
    ("ranking-title", "The heading of the results screen."),
    ("ranking-graph", "The frame of the health graph."),
    ("ranking-accuracy ranking-accuracy-* ranking-maxcombo ranking-maxcombo-* ranking-perfect ranking-perfect-*", "A label or mark on the results screen."),
    ("ranking-replay ranking-retry ranking-winner", "A button or badge of the results screen."),
    // Menus
    ("menu-background", "The picture behind the main menu. Only a .jpg file is read."),
    ("menu-back menu-back-*", "The Back button in the lower left corner."),
    ("menu-button-background", "The panel of one map in the song list."),
    ("menu-snow", "Snow in the main menu in winter."),
    ("button-left button-middle button-right", "Parts of the wide buttons in dialogs."),
    ("welcome_text", "The greeting when the game starts."),
    ("options-offset-tick", "The mark on the offset slider in the options."),
    ("selection-mod-*", "The icon of a game mod."),
    ("mode-*", "The icon of a game mode in song select."),
    ("selection-*", "Part of the bottom bar of song select."),
    ("songselect-top songselect-bottom", "The bars at the top and bottom of song select."),
    ("rank-forum", "An icon of the song select leaderboard."),
];

/// `*` stands for any run of characters.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => name.strip_prefix(head).is_some_and(|rest| (0..=rest.len()).any(|i| rest.is_char_boundary(i) && matches(tail, &rest[i..]))),
    }
}

const UNKNOWN: &str = "An extra file of this skin. OST does not know what the game uses it for.";

fn find(name: &str) -> Option<&'static (&'static str, &'static str)> {
    ABOUT.iter().find(|a| a.0.split(' ').any(|p| matches(p, name)))
}

/// Every description, for the check of the translations.
#[cfg(test)]
pub fn texts() -> impl Iterator<Item = &'static str> {
    ABOUT.iter().map(|a| a.1).chain([UNKNOWN])
}

/// One or two lines about an element or one of its frames.
pub fn about(name: &str) -> &'static str {
    let found = find(name).or_else(|| find(catalog::frame_parent(name)?));
    match found {
        Some((_, english)) => tr!(english),
        None => tr!(UNKNOWN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_element_is_described() {
        let missing: Vec<String> = catalog::elements().into_iter().map(|e| e.name).filter(|n| find(n).or_else(|| find(catalog::frame_parent(n)?)).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
        assert!(matches("mania-note*L", "mania-note1L") && !matches("mania-note*L", "mania-note1") && matches("sliderb*", "sliderb"));
    }
}
