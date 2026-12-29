# How the preview differs from osu!

The preview is meant to show how a skin will look in **osu!stable**, not to replay the game. This page says
what it simplifies and what it leaves out. Anything else that looks different is a bug:
[report it](https://github.com/MasonMyr/Osu-Skinning-Tool/issues/new?template=preview-mismatch.yml).

Positions, sizes and behaviour come from the [osu! wiki](https://osu.ppy.sh/wiki/en/Skinning) and from the
legacy skin code of [osu!lazer](https://github.com/ppy/osu), which reproduces stable.

**Measured against osu!stable** at 1920×1080: gameplay HUD, pause, results, spinner, song select, mod
select, the drum and lane of osu!taiko, the catcher, and the osu!mania stage at four keys. An automated test keeps these within 5 screen pixels
(`src/app/reference.rs`, which also makes the skin the screenshots were taken with). Positions of moving objects, the
song list and the main menu are not covered by it.

## Depends on your settings or account

- The key overlay is drawn only if the game is told to always show it, or during some replays.
- Your `menu-background`, `menu-snow` and `welcome_text` are shown by the game to osu!supporters only.

## True for every scene

- The screen is always 16:9. Other aspect ratios are not shown
  ([#2](https://github.com/MasonMyr/Osu-Skinning-Tool/issues/2)).
- Movement is a short scripted loop. Cursor paths, note timing, score, accuracy and combo are made up.
- Settings of the game itself (cursor size, dim, hidden interface, mods) are not applied.
- Sounds are not played.
- Only saved files are shown, not the edit you are working on.
- Beatmap skins are not applied over yours.

## Scene by scene

| Scene | Follows the game | Approximate | Not shown |
|---|---|---|---|
| **osu!** | Circle size 4, numbers, overlay order, combo colours, cursor and both kinds of trail, slider ball, follow circle, hit results, combo burst, health bar | Slider body (drawn by the preview), follow points, how long results stay, when the combo burst comes | Lighting and particles, `sliderb-nd` and `sliderb-spec`, follow circle growing on a tick |
| **osu!taiko** | Lane, drum, notes, drum rolls | Character speed, the scrolling strip, the glow of big notes, place of the accuracy | Kiai, flowers, the character's other moods, denden spinner |
| **osu!catch** | Circle size 4, fruit and overlays, catcher size | Fruit paths, hyperdash outline and after images | Fail and kiai catcher, fruit stacked on the plate, lighting |
| **osu!mania** | Stage layout from 1K to 18K, keys, notes, long notes, lights, judgements, `[Mania]` settings | Note speed, when judgements and lighting appear | Warning arrow, combo break colour |
| **Pause** | Buttons and overlay | Button positions | The fail screen |
| **Results** | Panel, grade, counts, graph frame | Positions, the numbers | The graph line, replay and retry buttons |
| **Spinner** | Old and new style, metre and its blinking, approach circle | Turning speed, size of the black bars | Bonus score |
| **Main menu** | Background, snow, welcome text, spectrum colour | Spectrum movement | The logo (it cannot be skinned) |
| **Song select** | Panels, grades, stars, bottom buttons, top and bottom bars | The song list, text placement | Search, ranking tabs |
| **Mods** | Mod icons and dialog buttons | Positions | Score multiplier |

## skin.ini

Every key of the built-in reference changes the preview, except these:

| Key | Why it is not shown |
|---|---|
| `Name`, `Author` | Nothing to draw |
| `CustomComboBurstSounds`, `LayeredHitSounds`, `SpinnerFrequencyModulate` | Sounds only |
| `StarBreakAdditive` | There is no break scene |
| `ColumnRight`, `ColourBreak`, `WarningArrow` | Not implemented in the osu!mania stage |

The reference in the program marks the same keys.
