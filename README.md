<p align="center"><img src="assets/icon.png" width="96" alt=""></p>
<h1 align="center">OST: osu! Skinning Tool</h1>
<p align="center">A free, open-source Windows app for making osu! skins.<br>Draw. See it move. Share the .osk.</p>
<p align="center">
  <a href="https://github.com/MasonMyr/Osu-Skinning-Tool/releases/latest"><b>Download</b></a> ·
  Version 0.1.3 ·
  <a href="CHANGELOG.md">What is new</a> ·
  <a href="https://masonmyr.github.io/Osu-Skinning-Tool/">Website</a> ·
  <a href="README.ru.md">Русский</a>
</p>

![The OST editor with an animated hit300 on the canvas](docs/shots/editor.en.png)

## Why

An osu! skin is a folder with hundreds of pictures. Each one needs an exact name, most need a second copy at twice the size, animations are numbered by hand, and a separate `skin.ini` decides how it all behaves. The usual way to check a change is to save, switch to the game, reload the skin and play.

OST exists so that more people finish the skin they started. It knows the file names, sizes and rules. You bring the art.

## What makes it different

- **You see the skin before the game does.** Animated scenes for osu!, taiko, catch and mania (1K to 18K), plus a spinner, pause, results, the main menu, song select and mods, on a 16:9 screen and over a beatmap background of your choice, using your pictures, combo colours and `skin.ini`.
- **Both sizes, always.** Save once and get the normal and the `@2x` file. If a skin only has one of them, OST makes the other without dark fringes around transparent edges.
- **Animations without renaming.** Pick all frames at once, reorder them, play them at the speed from `skin.ini`.
- **Nothing is lost.** The original file is kept before the first change, every step can be undone, and any element can be restored with one button.
- **Use the editor you already know.** Open an element in Krita, Photoshop or anything else. Save there and OST picks it up.
- **Straight into the game.** **Open in osu!** saves the skin and hands it to the running osu!stable, which turns it on and reloads it.
- **You know what each file is.** Point at an element: a card says what it is and shows it moving in its scene, with your pictures.

![A card next to the list: what hitcircle is and how it looks in play](docs/shots/cards.en.png)

![A walk through the preview: osu!, taiko, catch, mania with 4 and 7 keys, song select](docs/shots/tour.en.gif)

## Get started

1. Download the `.exe` from [Releases](https://github.com/MasonMyr/Osu-Skinning-Tool/releases/latest) and run it. Windows 10 or 11, no installation.
2. Press **Create skin**: name it, choose the full or the minimal set and the modes you want. Or open one you already have.
3. Pick an element on the left and drop your picture on the canvas. Drag to move, scroll to resize, <kbd>Ctrl</kbd>+<kbd>S</kbd> to save.
4. Check it on the **Preview** tab. Then press **Open in osu!**, or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> in the game.
5. Press **Export .osk** and share it.

> [!NOTE]
> The app is not code-signed, so Windows SmartScreen may warn you on the first start. Choose **More info**, then **Run anyway**, or [build it yourself](#build-from-source).

## Requirements

| | |
|---|---|
| **System** | Windows 10 or 11, 64-bit |
| **Disk** | About 29 MB: one `.exe`, nothing to install |
| **Memory** | About 200 MB in use |

Memory was measured as private working set on Windows 11 with version 0.1.3, on the start screen and with skins of up to 1,200 files open; it depends on the graphics driver and grows with a long undo history. Original files kept for undoing take extra space in the `.editor` folder of the skin and are not included in the exported `.osk`.

## Everything it does

| | |
|---|---|
| **Preview** | Ten live scenes. Pause, results, song select, mods, taiko and mania are placed as measured on screenshots of osu!stable; [what differs](docs/preview-differences.md) is written down |
| **Pictures** | Move, scale, stretch, rotate, crop, hue, saturation, brightness, text with an outline, hide or delete an element |
| **Animations** | Frame strip with playback, add several files, duplicate, reorder, remove and bring back |
| **Digits** | Circle numbers, score, combo and leaderboard drawn from any font in one go, with colour and outline |
| **skin.ini** | Text editor, colour pickers, a searchable key reference, reset to default |
| **Sounds** | Listen, replace, mute, restore |
| **Import** | Take single elements or all sounds from another skin |
| **Element cards** | Point at an element to read what it is and see it moving in its scene |
| **Open in osu!** | One button saves the skin, and the running osu!stable turns it on and reloads it |
| **Check** | Broken files, wrong or missing sizes, frames that cover a static picture |
| **.osk** | Install, export, find skins on [osuskins.net](https://osuskins.net) (the download itself happens in your browser) |
| **Languages** | English, Русский, 简体中文, 繁體中文, 日本語, 한국어, Español, Português (Brasil), Deutsch, Français, Polski, Bahasa Indonesia. [Add yours](locales/README.md) |
| **Updates** | At start OST asks GitHub for the number of the latest release and tells you if it is newer; nothing is downloaded on its own |

Skins are made for osu!stable. osu!lazer can import the exported `.osk`, but lazer-only features are not edited here. The preview is close to the game, not identical to it: [what differs](docs/preview-differences.md).

## Help translate OST

**We need translators.** Ten of the languages were translated by machine and no native speaker has read them yet. If you speak one of them, please fix what sounds wrong, especially the osu! terms. New languages are welcome too.

It takes one file and no programming: see [how to translate](locales/README.md), then send a pull request or [open an issue](https://github.com/MasonMyr/Osu-Skinning-Tool/issues/new) with your corrections.

## Build from source

You need [Rust](https://rustup.rs) on Windows. With the default MSVC toolchain:

```bash
git clone https://github.com/MasonMyr/Osu-Skinning-Tool
cd Osu-Skinning-Tool
cargo run --release
cargo test
```

With the GNU toolchain, `dlltool`, `as`, `windres` and `ar` from a full MinGW-w64 must be in `PATH`.

## Contributing

Bug reports, ideas, translations and pull requests are welcome. Good places to start:

- **A wrong position in the preview.** Attach a screenshot from the game next to one from OST. Scenes live in [`src/preview`](src/preview).
- **A missing element.** The list comes from the folders in `assets/templates` and from [`src/skin/catalog.rs`](src/skin/catalog.rs).
- **A translation.** Each language is one file in [`locales`](locales), see [how to add one](locales/README.md).

Please run `cargo test` before opening a pull request.

## License

The code is under the [MIT License](LICENSE).

The pictures in `assets/templates` are **not** covered by it. Part of them comes from [ppy/osu-resources](https://github.com/ppy/osu-resources), © ppy Pty Ltd, [CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/): do not use them commercially.

OST is a fan project. It is not affiliated with or endorsed by osu! or ppy Pty Ltd.
