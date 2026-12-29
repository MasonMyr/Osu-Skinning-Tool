//! What each element is and when the game shows it, after the osu! wiki.
use super::catalog;

/// Names separated by spaces (`*` at the end matches any rest), English, Russian. The first match wins.
const ABOUT: &[(&str, &str, &str)] = &[
    // Cursor
    ("cursor", "The mouse cursor in menus and during play.", "Курсор мыши в меню и во время игры."),
    ("cursormiddle", "The centre of the cursor. It does not rotate or grow on click.", "Середина курсора. Не вращается и не увеличивается при клике."),
    ("cursortrail", "The trail left behind the moving cursor.", "След за движущимся курсором."),
    ("cursor-smoke", "The line drawn while the smoke key is held.", "Линия, которая рисуется при зажатой клавише дыма."),
    ("cursor-ripple", "Rings that spread from the cursor on click.", "Круги, расходящиеся от курсора при клике."),
    // osu!
    ("hitcircle", "The circle you click. The game tints it with the combo colour.", "Круг, по которому нажимают. Игра красит его цветом комбо."),
    ("hitcircleoverlay", "Drawn over the hit circle and not tinted: the rim and shine.", "Рисуется поверх круга и не окрашивается: обводка и блики."),
    ("hitcircleselect", "Marks the selected circle in the beatmap editor.", "Отмечает выбранный круг в редакторе карт."),
    ("approachcircle", "The ring that closes in on a circle and shows when to click.", "Кольцо, которое сжимается к кругу и показывает момент нажатия."),
    ("followpoint", "The dots that lead the eye from one object to the next.", "Точки, ведущие взгляд от одного объекта к следующему."),
    ("reversearrow", "Shows that a slider goes back again.", "Показывает, что слайдер пойдёт обратно."),
    ("sliderstartcircle sliderstartcircleoverlay", "The circle at the start of a slider. Without it the game uses the hit circle.", "Круг в начале слайдера. Без него игра берёт обычный круг."),
    ("sliderendcircle sliderendcircleoverlay", "The circle at the end of a slider. Without it the game uses the hit circle.", "Круг в конце слайдера. Без него игра берёт обычный круг."),
    ("sliderb*", "The ball that travels along a slider.", "Шар, который катится по слайдеру."),
    ("sliderfollowcircle", "The ring around the ball while you hold the slider.", "Кольцо вокруг шара, пока вы держите слайдер."),
    ("sliderscorepoint", "The small points along a slider that give extra combo.", "Маленькие точки на слайдере, дающие комбо."),
    ("sliderpoint10 sliderpoint30", "The number that pops up when a slider point or end is hit.", "Число, всплывающее при взятии точки или конца слайдера."),
    ("default-*", "Digits of the combo number on hit circles.", "Цифры порядкового номера на кругах."),
    ("hit0 hit0-*", "The miss mark.", "Значок промаха."),
    ("hit50 hit50-*", "Shown after a hit worth 50 points.", "Появляется после попадания на 50 очков."),
    ("hit100 hit100-* hit100k hit100k-*", "Shown after a hit worth 100 points; the k version ends a combo.", "Появляется после попадания на 100 очков; вариант k завершает комбо."),
    ("hit300 hit300-* hit300g hit300g-* hit300k hit300k-*", "Shown after a perfect hit of 300 points; g and k versions end a combo.", "Появляется после точного попадания на 300; варианты g и k завершают комбо."),
    ("lighting", "The flash at the place of a hit.", "Вспышка на месте попадания."),
    ("particle50 particle100 particle300", "Sparks that fly from a hit result.", "Искры, разлетающиеся от оценки попадания."),
    ("spinner-approachcircle", "The ring that closes in while a spinner lasts.", "Кольцо, которое сжимается, пока идёт спиннер."),
    ("spinner-background", "The back of the old style spinner.", "Фон спиннера старого вида."),
    ("spinner-circle", "The turning disc of the old style spinner.", "Вращающийся диск спиннера старого вида."),
    ("spinner-metre", "The bars that fill up in the old style spinner.", "Шкала, заполняющаяся в спиннере старого вида."),
    ("spinner-bottom spinner-top spinner-middle spinner-middle2 spinner-glow", "A layer of the new style spinner.", "Слой спиннера нового вида."),
    ("spinner-spin", "The “spin!” hint.", "Подсказка «крути!»."),
    ("spinner-clear", "Shown once the spinner is complete.", "Появляется, когда спиннер пройден."),
    ("spinner-osu", "The older text shown at the start of a spinner.", "Старая надпись в начале спиннера."),
    ("spinner-rpm", "The panel with the spinning speed.", "Плашка со скоростью вращения."),
    ("spinner-warning", "A warning before a spinner.", "Предупреждение перед спиннером."),
    // taiko
    ("taikohitcircle taikohitcircleoverlay taikohitcircleoverlay-*", "A small note. The game tints it red or blue.", "Маленькая нота. Игра красит её в красный или синий."),
    ("taikobigcircle taikobigcircleoverlay taikobigcircleoverlay-*", "A big note, hit with both keys.", "Большая нота, бьётся двумя клавишами."),
    ("taiko-bar-left", "The drum on the left, with the keys.", "Барабан слева с клавишами."),
    ("taiko-bar-right taiko-bar-right-glow", "The lane the notes travel on; the glow one is for kiai.", "Дорожка, по которой едут ноты; glow — для киаи."),
    ("taiko-drum-inner taiko-drum-outer", "The flash of the drum when a key is pressed.", "Вспышка барабана при нажатии."),
    ("taiko-roll-middle taiko-roll-end", "Parts of the yellow drum roll.", "Части жёлтой дроби."),
    ("taiko-barline", "The line that marks the start of a measure.", "Черта в начале такта."),
    ("taiko-glow", "The glow around the hit area during kiai.", "Свечение вокруг зоны удара в киаи."),
    ("taiko-slider taiko-slider-fail", "The scrolling strip above the lane, and its look after misses.", "Прокручивающаяся полоса над дорожкой и её вид после промахов."),
    ("taiko-hit*", "The result shown at the hit area.", "Оценка у зоны удара."),
    ("taiko-flower-group taiko-flower-group-*", "Flowers that appear behind the character during kiai.", "Цветы за персонажем во время киаи."),
    ("pippidon*", "The character above the lane, for each mood.", "Персонаж над дорожкой, для каждого настроения."),
    // catch
    ("fruit-catcher-*", "The catcher that collects fruit: idle, fail or kiai.", "Ловец фруктов: обычный, после промаха или в киаи."),
    ("fruit-ryuuta fruit-ryuuta-*", "The old style catcher.", "Ловец старого вида."),
    ("fruit-drop fruit-drop-*", "The small drops along juice streams.", "Мелкие капли в потоках сока."),
    ("fruit-bananas fruit-bananas-overlay", "The bananas of a banana shower.", "Бананы во время бананового дождя."),
    ("fruit-*", "A fruit to catch. The overlay is not tinted.", "Фрукт, который нужно поймать. Overlay не окрашивается."),
    // mania
    ("mania-key*", "A key below a column; the D version is shown while pressed.", "Клавиша под колонкой; вариант D виден при нажатии."),
    ("mania-note*H mania-note*H-*", "The head of a long note.", "Начало длинной ноты."),
    ("mania-note*L mania-note*L-*", "The body of a long note.", "Тело длинной ноты."),
    ("mania-note*T mania-note*T-*", "The tail of a long note.", "Конец длинной ноты."),
    ("mania-note*", "A falling note.", "Падающая нота."),
    ("mania-stage-left mania-stage-right", "The borders of the stage.", "Боковые края поля."),
    ("mania-stage-bottom mania-stage-bottom-*", "The decoration under the stage.", "Украшение под полем."),
    ("mania-stage-hint", "The judgement line where notes are hit.", "Линия попадания, на которой нажимают ноты."),
    ("mania-stage-light mania-stage-light-*", "The light in a column when its key is pressed.", "Подсветка колонки при нажатии."),
    ("mania-hit*", "The judgement shown after a note.", "Оценка после ноты."),
    ("mania-warningarrow", "The arrow before the notes start.", "Стрелка перед началом нот."),
    ("lightingN lightingN-*", "The flash of a hit note.", "Вспышка при попадании по ноте."),
    ("lightingL lightingL-*", "The flash while a long note is held.", "Вспышка, пока держат длинную ноту."),
    // Gameplay interface
    ("scorebar-bg", "The background of the health bar.", "Подложка полосы здоровья."),
    ("scorebar-colour scorebar-colour-*", "The health bar itself.", "Сама полоса здоровья."),
    ("scorebar-ki scorebar-kidanger scorebar-kidanger2", "The mark at the end of the health bar; it changes as health drops.", "Значок на конце полосы здоровья; меняется, когда здоровья мало."),
    ("scorebar-marker", "The mark of the newer health bar layout.", "Значок новой раскладки полосы здоровья."),
    ("score-pp", "The pp label next to the counter.", "Надпись pp у счётчика."),
    ("score-*", "Digits and signs of the score, accuracy and combo.", "Цифры и знаки счёта, точности и комбо."),
    ("scoreentry-*", "Digits of the leaderboard on the left.", "Цифры таблицы рекордов слева."),
    ("inputoverlay-background inputoverlay-key", "The key press counter on the right edge.", "Счётчик нажатий у правого края."),
    ("comboburst*", "A character that bursts in from the side at combo milestones.", "Персонаж, выезжающий сбоку на круглых значениях комбо."),
    ("count1 count2 count3 go ready", "The countdown before a map starts.", "Обратный отсчёт перед началом карты."),
    ("section-pass section-fail", "Shown in a break: the last part went well or badly.", "Показывается в перерыве: отрезок пройден хорошо или плохо."),
    ("play-skip play-skip-*", "The button that skips the intro or a break.", "Кнопка пропуска вступления или перерыва."),
    ("play-unranked", "The mark that the score will not be ranked.", "Пометка, что результат не попадёт в таблицу."),
    ("play-warningarrow arrow-pause arrow-warning", "Arrows that warn that play is about to resume.", "Стрелки, предупреждающие о возобновлении игры."),
    ("multi-skipped", "Shown when a player asked to skip in multiplayer.", "Показывается, когда игрок попросил пропуск в мультиплеере."),
    ("masking-border", "The border that hides the edges on wide screens.", "Рамка, закрывающая края на широких экранах."),
    ("fail-background failbackground", "The picture shown when you fail.", "Картинка при проигрыше."),
    ("pause-overlay", "The background of the pause screen.", "Фон экрана паузы."),
    ("pause-continue pause-retry pause-back pause-replay", "A button of the pause or fail screen.", "Кнопка экрана паузы или проигрыша."),
    ("star star2", "Stars: difficulty rating and the sparks of breaks and kiai.", "Звёзды: сложность карты и искры в перерывах и киаи."),
    // Results
    ("ranking-*-small", "The small grade next to a map in the list.", "Маленькая оценка рядом с картой в списке."),
    ("ranking-X ranking-XH ranking-S ranking-SH ranking-A ranking-B ranking-C ranking-D", "The big grade on the results screen; H means with Hidden or Flashlight.", "Большая оценка на экране результатов; H — с Hidden или Flashlight."),
    ("ranking-panel", "The panel with the numbers on the results screen.", "Панель с цифрами на экране результатов."),
    ("ranking-title", "The heading of the results screen.", "Заголовок экрана результатов."),
    ("ranking-graph", "The frame of the health graph.", "Рамка графика здоровья."),
    ("ranking-accuracy ranking-accuracy-* ranking-maxcombo ranking-maxcombo-* ranking-perfect ranking-perfect-*", "A label or mark on the results screen.", "Подпись или отметка на экране результатов."),
    ("ranking-replay ranking-retry ranking-winner", "A button or badge of the results screen.", "Кнопка или значок экрана результатов."),
    // Menus
    ("menu-background", "The picture behind the main menu. Only a .jpg file is read.", "Картинка за главным меню. Читается только .jpg."),
    ("menu-back menu-back-*", "The Back button in the lower left corner.", "Кнопка «Назад» в левом нижнем углу."),
    ("menu-button-background", "The panel of one map in the song list.", "Плашка одной карты в списке песен."),
    ("menu-snow", "Snow in the main menu in winter.", "Снег в главном меню зимой."),
    ("button-left button-middle button-right", "Parts of the wide buttons in dialogs.", "Части широких кнопок в диалогах."),
    ("welcome_text", "The greeting when the game starts.", "Приветствие при запуске игры."),
    ("options-offset-tick", "The mark on the offset slider in the options.", "Метка на ползунке смещения в настройках."),
    ("selection-mod-*", "The icon of a game mod.", "Значок мода."),
    ("mode-*", "The icon of a game mode in song select.", "Значок режима игры в выборе песни."),
    ("selection-*", "Part of the bottom bar of song select.", "Часть нижней панели выбора песни."),
    ("songselect-top songselect-bottom", "The bars at the top and bottom of song select.", "Верхняя и нижняя полосы выбора песни."),
    ("rank-forum", "An icon of the song select leaderboard.", "Значок таблицы рекордов в выборе песни."),
];

/// `*` stands for any run of characters.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => name.strip_prefix(head).is_some_and(|rest| (0..=rest.len()).any(|i| rest.is_char_boundary(i) && matches(tail, &rest[i..]))),
    }
}

fn find(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    ABOUT.iter().find(|a| a.0.split(' ').any(|p| matches(p, name)))
}

/// One or two lines about an element or one of its frames.
pub fn about(name: &str) -> &'static str {
    let found = find(name).or_else(|| find(catalog::frame_parent(name)?));
    match found {
        Some((_, en, ru)) => tr!(*en, *ru),
        None => tr!("An extra file of this skin. OST does not know what the game uses it for.", "Дополнительный файл скина. OST не знает, для чего игра его берёт."),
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
