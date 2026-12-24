# Abacus icon font: design

Written 2026-12-23. "Decided" marks the owner's choices, "call" marks the builder's.

## Why

The calculator should look like Windows Calculator. Its icons come from two Microsoft fonts that we
cannot ship, so we draw our own (decided: a GPL font that we authored). The font must look the same on
Windows, Linux, Android and the web.

## Goals

- Every icon that the standard and scientific modes need, 36 in all.
- The same thin, light feel as Windows Calculator (decided).
- Drawings the owner can open and change in any vector editor.
- One command rebuilds the font.

## Non-goals

- Digits, letters and labels such as `CE`, `sin` or `ln`. They use the app's text font, which the app
  project will choose.
- Icons for programmer, conversion and graphing modes. They come with those modes.
- The app's own logo.

## Anti-goals

- Tracing, converting or copying outlines from Microsoft's fonts or any other font. Windows Calculator
  is a reference for which icons exist and how light they feel, nothing more.

## Approaches

| Approach | For | Against |
|---|---|---|
| **SVG files and a small Rust tool (chosen)** | Easy to edit, clear changes in git, needs only Rust | We write the tool |
| A font editor such as FontForge | Mature, full control | Large extra install, hard to automate and review |
| SVGs drawn directly by the app | No font | Harder to size and align with text, more work per frame |

## The icons

| Group | Names |
|---|---|
| Operators | `add` `subtract` `multiply` `divide` `equals` `percent` `negate` |
| Editing | `backspace` |
| Powers and roots | `reciprocal` `square` `cube` `power` `square-root` `cube-root` `nth-root` `ten-power` `two-power` `e-power` |
| Other math | `log-base` `factorial` `absolute` `floor` `ceiling` `pi` `e` |
| Scientific keypad | `second` `trigonometry` `function` |
| Window | `menu` `history` `keep-on-top` `back-to-full-view` `settings` `back` `delete` `chevron-down` |

Letters inside icons, such as the italic *x* in *x*², are drawn by us too.

## Style

- Drawn on a square of 24 units, with 2 units kept clear at each edge (call).
- Lines 1.25 units thick with rounded ends (call). At the trial's 16-pixel icon size that is a little
  under one pixel, close to Windows.
- Small raised digits use thinner lines, so that they do not look bolder than the rest (call).
- One color. The app colors them like text, so light, dark and disabled states work by themselves.

## How it works

```
icons/*.svg --build tool--> abacus-icons.ttf + a Rust list of names --> the app
```

- `crates/abacus-icons` holds the SVG files, the finished font and the names, such as
  `icons::BACKSPACE`. It has no dependencies.
- `crates/icon-builder` is the tool. It is never part of the app. It turns lines into outlines and
  writes the font with the `write-fonts` crate (MIT or Apache-2.0).
- The finished font is kept in git, so building the app does not need the tool (call).
- Characters come from the range Unicode sets aside for private use, starting at U+E000. A small list
  fixes the character of each icon, so adding one never moves the others (call).
- The Pico builds in CI are limited to `abacus-cas`, since the tool needs the standard library.

## License

GPL-3.0-or-later with the Free Software Foundation's font exception, so that a document that embeds
the font does not have to be GPL. The font file states this itself.

## Checks

Automatic:

- each SVG has exactly one name and character, and the other way around;
- each icon is non-empty and stays inside its square;
- rebuilding gives exactly the font in git;
- an independent font reader can load the font and find every icon.

By eye: the tool also writes a preview sheet with every icon on calculator keys, light and dark, at 16,
24 and 48 pixels. It is drawn from the finished font, not from the SVGs. **The owner approves the sheet
before the font is merged.**

## Done means

1. All 36 icons are in the font and the automatic checks pass.
2. The font displays correctly in egui, checked in a throwaway window.
3. The owner has approved the preview sheet.

## Left to the builder

The exact shapes, the SVG features the tool accepts, how lines become outlines, and file layout inside
the two crates.
