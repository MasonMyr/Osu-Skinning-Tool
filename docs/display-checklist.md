# Screens and scaling: what to check before a release

OST draws in points, so Windows scaling changes sharpness and size, not the layout. When the window is
smaller than 1180×640 points, the whole interface shrinks to fit.

## Checks

For each row: every tab opens, nothing is cut off or overlaps, a click lands on what is under the pointer.
The results below of 2027-01-01 cover the Element tab, and Preview after a click on the second screen.

| Case | How | Last result |
|---|---|---|
| 100% | Default launch on a 1920×1080 screen | passed, 2027-01-01 |
| 200% | Move the window to a screen set to 200% | passed, 2027-01-01 |
| 100% ↔ 200% | Drag between the two screens and leave it half on each | passed, 2027-01-01 |
| Maximise and restore | On both screens | passed, 2027-01-01 |
| Small screen | 1366×768 at 150%: a window of 910×455 points | passed, 2027-01-01 (window of that size; Element, Preview and Check tabs) |
| Smaller screen | 1366×768 at 200%: a window of 683×340 points | passed, 2027-01-01 (window of that size; Element, Preview and Check tabs) |
| 125%, 150%, 175% | Change the scale of one screen and repeat the first three rows | not run |
| Portrait second screen, 21:9 | Drag the window there and maximise | not run |
| Monitor disconnected | Unplug the screen that holds the window | not run: OST does not remember the window position, Windows moves the window |

## When reporting a problem

The [bug report form](https://github.com/MasonMyr/Osu-Skinning-Tool/issues/new?template=bug-report.yml) asks
for the Windows version and for the resolution and scale of every screen.
