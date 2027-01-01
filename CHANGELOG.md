# Changelog

What changed for people who use OST. The section of a version becomes the text of its release.

## Unreleased

**New**

- Ten more languages: Simplified and Traditional Chinese, Japanese, Korean, Spanish, Portuguese (Brazil), German, French, Polish and Indonesian. The language is chosen from a list on the start screen.
- Translations live in separate files, so anyone can add a language: see `locales/README.md`. A file in a `locales` folder next to the program works without building it.

**Fixed**

- On small or scaled screens, such as 1366×768 at 150%, OST no longer runs off the screen: the window opens maximised and the interface shrinks to fit it.

<details><summary>По-русски</summary>

**Новое**

- Ещё десять языков: китайский упрощённый и традиционный, японский, корейский, испанский, португальский (Бразилия), немецкий, французский, польский и индонезийский. Язык выбирается из списка на стартовом экране.
- Переводы вынесены в отдельные файлы, так что добавить язык может любой: см. `locales/README.md`. Файл в папке `locales` рядом с программой работает без сборки.

**Исправлено**

- На маленьких экранах и при увеличенном масштабе, например 1366×768 со 150%, OST больше не выходит за края: окно открывается развёрнутым, а интерфейс уменьшается под него.

</details>

## 0.1.3

**New**

- OST looks for a newer version when it starts and says so on the start screen, where **Check for updates** asks again. It only reads the number of the latest release on GitHub; nothing is downloaded on its own.
- The preview follows more of the game: the cursor turns, grows on a click and leaves the right kind of trail, the slider ball flips, combo bursts appear, the spinner blinks and fades the field, key presses are counted, fruit shows hyperdashes.
- Pause, results, song select, mod select, osu!taiko and the osu!mania judgements stand where osu!stable draws them, measured on screenshots.
- The Preview tab links to the list of known differences and to a form for reporting a new one.
- Rest the pointer on an element in the list: a card says what it is and shows it moving, the way the game does, with your saved pictures.
- **Open in osu!** saves your changes and hands the skin to the running osu!stable, which turns it on and reloads it. The skin has to be in that game's Skins folder; the button is off while a beatmap is open.

<details><summary>По-русски</summary>

**Новое**

- OST при запуске проверяет, нет ли новой версии, и пишет об этом на стартовом экране; там же кнопка **«Проверить обновления»**. Читается только номер последнего релиза на GitHub, сама программа ничего не скачивает.
- Превью ближе к игре: курсор вращается, увеличивается при клике и оставляет правильный след, шар слайдера отражается, появляются комбобёрсты, спиннер мигает и затемняет поле, нажатия клавиш считаются, у фруктов виден гипердэш.
- Пауза, результаты, выбор песни, моды, osu!taiko и оценки osu!mania стоят там же, где в osu!stable: положения замерены по снимкам из игры.
- На вкладке «Просмотр» есть ссылки на список известных отличий и на форму для сообщения о новом.
- Задержите курсор на элементе в списке: карточка объяснит, что это, и покажет его в движении, как в игре, с вашими сохранёнными картинками.
- Кнопка **«Открыть в osu!»** сохраняет правки и передаёт скин запущенной osu!stable: игра сама включает и перечитывает его. Скин должен лежать в папке Skins этой игры; пока открыта карта, кнопка недоступна.

</details>

## 0.1.2

**New**

- An animation is one line in the element list, in the mode it belongs to. The arrow on the right, or a click on the name, opens its frames.
- Buttons next to the canvas are grouped by what they do: the picture, another program, the element in the skin.
- **Remove this** takes the selected frame out of an animation.
- A fully transparent element has a red dot in the list instead of the word "blank".

**Fixed**

- A size typed in **Digits from a font** is taken as a percentage: 150 or 150% gives 150%, not 200%. The same goes for cropping and for dimming the preview background.

<details><summary>По-русски</summary>

**Новое**

- Анимация занимает в списке элементов одну строку, в своём режиме. Стрелка справа или нажатие на название открывает её кадры.
- Кнопки рядом с холстом сгруппированы по смыслу: картинка, другая программа, элемент в скине.
- Кнопка **«Убрать этот»** убирает из анимации выбранный кадр.
- Полностью прозрачный элемент отмечен в списке красной точкой, а не словом «пусто».

**Исправлено**

- Размер, введённый в окне **«Цифры из шрифта»**, читается как проценты: 150 или 150% даёт 150%, а не 200%. То же с обрезкой и затемнением фона в просмотре.

</details>

## 0.1.1

**New**

- Sounds have a **Stop** button. A sound also stops when you leave the tab.
- Muted sounds and fully transparent pictures are marked in the lists.
- The skins folder you choose is remembered between runs.

**Fixed**

- Unsaved changes on other frames and digits no longer disappear when you hide, delete or restore one of them.
- Sounds with old codecs (GSM 6.10) play instead of showing an error.
- The Import tab scrolls smoothly, and colour sliders respond faster on large pictures.
- The skin check notices a damaged menu background.
- With several `[Mania]` sections in `skin.ini`, the reference no longer adds a key to the wrong one.
- The digits window closes when another skin opens, so it cannot write files under the old names.
- A skin or an `.osk` that could not be finished, for example on a full disk, leaves no half-made files.
- Frames in the element list go in number order: 2 before 10.
- The frame around skins in the online list is whole, and the tab marker slides straight.

<details><summary>По-русски</summary>

**Новое**

- У звуков есть кнопка **«Стоп»**. Звук останавливается и при уходе с вкладки.
- Заглушенные звуки и полностью прозрачные картинки отмечены в списках.
- Выбранная папка скинов запоминается между запусками.

**Исправлено**

- Несохранённые правки соседних кадров и цифр больше не пропадают, если скрыть, удалить или вернуть один из них.
- Звуки со старыми кодеками (GSM 6.10) играют, а не выдают ошибку.
- Вкладка «Импорт» прокручивается плавно, ползунки цвета быстрее отвечают на больших картинках.
- Проверка скина замечает повреждённый фон меню.
- Если в `skin.ini` несколько секций `[Mania]`, справка больше не добавляет ключ не в ту.
- Окно цифр закрывается при открытии другого скина и не запишет файлы под старыми именами.
- Если скин или `.osk` не удалось доделать, например кончилось место на диске, недоделанных файлов не остаётся.
- Кадры в списке элементов идут по номеру: 2 раньше 10.
- Рамка у скинов в онлайн-каталоге целая, полоска вкладок ездит ровно.

</details>

## 0.1.0

First public version.
