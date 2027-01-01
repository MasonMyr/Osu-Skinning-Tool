# Translating OST

English is written in the program itself. Every other language is one file in this folder:
`ru.json` is Russian. A file added here becomes a language in the list on the start screen.

## Try a translation without building

Make a folder named `locales` next to the `.exe` and put your file there. Start the program: the language
is in the list. A file with the code of a built-in language, such as `ru.json`, replaces it. A file with a
mistake in it is left out: check the commas and quotes if your language does not appear.

## Add a language

1. Copy `ru.json` to `<code>.json`, for example `de.json` or `pt-BR.json`.
2. Set `"@name"` to what the language calls itself: `"Deutsch"`.
3. Translate the text on the **right** side of each line. The left side is the English original, leave it as it is.
4. Keep the `{places}` such as `{name}` or `{count}`: the program puts values there. You may move them within the sentence.
5. Put the file next to the program (see above) or run `cargo run --release`, choose your language at the top right of the start screen and look around. `cargo test` checks the file.
6. Send a pull request.

A translation may be partial: a line that is missing or empty (`""`) is shown in English.

## Things to watch

- **Length.** Buttons and tabs have limited room. If a word does not fit, prefer a shorter one.
- **Scripts.** Latin, Cyrillic, Greek, Chinese, Japanese, Korean and Thai are drawn with the fonts of Windows.
  Right-to-left scripts such as Arabic and Hebrew are not supported by the interface library.
- **Links.** A line whose English is a link to the osu! wiki may point to the page in your language.

## For programmers

Write new text as `tr!("English")`, or `trf!("Opened {name}", name = skin)` when it carries values, and add the
Russian line to `ru.json`. The tests fail when `ru.json` lacks a string, when any file has a string the
program does not, or when `{places}` differ.
