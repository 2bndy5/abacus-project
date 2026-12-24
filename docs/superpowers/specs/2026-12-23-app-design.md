# Abacus app: design

Written 2026-12-23. "Decided" marks the owner's choices, "call" marks the builder's.

## Why

A desktop calculator with the look of Windows Calculator and better math underneath: whole lines that can
be edited, and exact answers. It is the first program that uses `abacus-cas` and `abacus-icons`.

## Goals

- Standard and scientific modes, in egui (decided).
- Only the look comes from Windows Calculator. Where its behavior and precision conflict, precision wins
  (decided).
- An editable line and exact answers in both modes (decided).
- The line is plain text. The answer is drawn as math, with real fractions and roots (decided).
- Fast to start, and idle when nothing changes. High CPU use is why the Bevy attempt was dropped.

## Non-goals

- Programmer, conversion, graphing and TI-89 modes. Each comes later with its own design.
- Typing inside fractions and roots. It could be added later.
- Input niceties, such as showing the value of a bracket when it is closed. They wait for a polish pass
  (decided) and go in the backlog.
- Android, translations and installers. The web version is built in CI, but not released (call).

## Anti-goals

- Showing a rounded answer as if it were exact.
- Freezing the window while a calculation runs.
- Code or artwork from the earlier attempts or from Microsoft.

## Approaches

| Approach | For | Against |
|---|---|---|
| **Text in, math out (picked)** | Typing, selecting and pasting work as in any text field. Drawn answers can be reused for graphing and TI-89 | Fractions in the line itself stay flat |
| Math everywhere | Prettiest | Cursor, selection and pasting all built by hand |
| Plain text only | Quickest | Long answers are hard to read |

## The window

```
┌──────────────────────────────┐
│ ≡  Scientific   [pin]   [⟲]  │   menu, mode, keep on top, history
│                    √(8) ÷ 6| │   the line
│                          √2  │
│                          ──  │   the answer
│                           3  │
│               0.4714045208…  │   the other form
│ MC   MR   M+   M−   MS   M⌄  │
│ [ keypad of the mode ]       │
└──────────────────────────────┘
```

- The menu switches modes and opens settings. Both modes share the line, answer, history and memory, so
  switching keeps them (call).
- When the window is wide enough, history and memory sit in a panel at the right. Otherwise they open
  over the keypad, as in Windows (call).
- Keep on top shows a small window with the line, the answer and the standard keypad (call).
- Colors follow the system's light or dark theme, or the choice in settings.

## Entering a calculation

- Keys on screen and on the keyboard type into the line at the cursor. A selection is replaced.
- Function keys type the name and an opening bracket: `sin(`. If something is selected, they wrap it.
  Missing closing brackets at the end are filled in (call).
- `x²`, `1/x` and `±` act on the number, name or bracket before the cursor. `1/x` types `^(-1)` (call).
- `CE` clears the number or name at the cursor. `C` clears the line. Escape is `C`, and Enter is `=`.
- After `=`, typing a number starts a new line. Typing an operator continues from the answer, written
  as `ans` (call).
- `ans` and recalled memory keep their exact value, however it is shown.
- Pasted text may contain line breaks and the signs `× · ÷ − √ π`. Anything the library does not
  understand is marked as a mistake, never dropped silently (call).
- Unknown names are allowed: `x + x` gives `2x`, with no decimal (call).

### Percent

`%` is new in `abacus-cas` (call; **please check this one**):

| Line | Answer | Rule |
|---|---|---|
| `200 + 10%` | 220 | After `+` or `−`, a percentage of everything before it in the same sum |
| `200 − 10%` | 180 | |
| `200 × 10%` | 20 | Anywhere else, `%` divides by 100 |
| `10%` | 1/10 | |

This is what Windows and most phones do. The rule applies only when the percentage is the whole term, so
`200 + 10% × 3` is 200.3.

## The answer

- While typing, a preview shows in grey. `=` makes it final and adds it to the history.
- The exact form is on top and the decimal below. If the line contains a decimal point or `%`, the
  decimal is on top. If both forms are the same, only one shows (call).
- A decimal that was rounded ends with `…`, so it never looks exact (call). Decimals have 16 significant
  digits by default. The setting goes from 6 to 50.
- An exact form too wide for the window shrinks to a smallest size, and then scrolls sideways. Exact
  forms of more than 200 characters are left out, with the decimal in their place (call).
- Whole numbers and decimals are grouped in threes: `1,234,567`. The line itself is not grouped, because
  a comma separates function arguments.
- Copying takes the selected part of the line. With nothing selected, it takes the top form as text that
  can be pasted back in, without grouping.

### Mistakes

- While typing, an unfinished line shows no error, only no preview.
- After `=`, the mistake is underlined in the line and explained in place of the answer.
- "Too large" and "undefined" are explained the same way. The line stays as it was, ready to edit.

## Keypads

Standard:

```
%      CE    C     ⌫
1/x    x²    ²√x   ÷
7      8     9     ×
4      5     6     −
1      2     3     +
±      0     .     =
```

Scientific, with a row above for the angle unit (DEG, RAD, GRAD), trigonometry and functions:

```
2nd    π     e     C     ⌫
x²     1/x   |x|   exp   mod
²√x    (     )     n!    ÷
xʸ     7     8     9     ×
10ˣ    4     5     6     −
log    1     2     3     +
ln     ±     0     .     =
```

- `2nd` turns `x²`, `²√x`, `xʸ`, `10ˣ`, `log` and `ln` into `x³`, `³√x`, `ʸ√x`, `2ˣ`, `logᵧx` and `eˣ`.
- Trigonometry opens the six functions, with switches for inverse and hyperbolic. Functions opens
  absolute value, floor, ceiling, sign, gcd and lcm. An inverse the library lacks is dimmed.
- `exp` types `e` after a number, for `2e3`. `mod` types `mod(`.
- Degrees are the default, as in Windows. The angle unit is stored with each history entry.

## History and memory

- An entry keeps the line, both forms of the answer, the angle unit and what `ans` stood for. Choosing
  one brings its line back for editing.
- Memory is a list of exact values with `MC MR M+ M− MS`, as in Windows.
- History, memory, settings and window size are kept between runs. History keeps 200 entries by default.
- A damaged settings file means default settings, not a crash.

## Settings

Theme (system, light, dark), accent color, mode at start (last used or fixed), digits shown, number of
history entries.

## How it works

```
keys --> session --> worker: parse, tidy, approx --> session --> window
                                                       |
                                                    saved file
```

- `crates/abacus` is the app.
  - `session` holds the line, answer, history and memory, and has no egui code, so tests can drive it key
    by key.
  - `math` turns an `Expr` into boxes with positions, given a way to measure text. It has no egui code
    either.
  - `ui` draws both and turns clicks into keys.
- Calculations run on one worker thread. Only the newest line matters: older waiting ones are dropped,
  and late answers are ignored (call).
- The preview uses stricter limits than `=`, so typing stays quick. If a line is too large for the
  preview, only the preview is missing (call).
- On the web there is no worker thread. The stricter limits apply to `=` too (call).
- While `=` takes longer than a moment, the answer shows that it is working, and the line can still be
  edited. That starts a new calculation (call).
- egui repaints only on input, a new answer or an animation.

Changes to `abacus-cas`: add `%`, and let known values such as `ans` and memory be filled in while a line
is tidied. Filling them in afterwards would make `ans ÷ ans` give 1 even when `ans` is 0.

## Fonts

- Text: Selawik, Microsoft's open stand-in for Segoe UI, under the SIL Open Font License (call). It was
  checked while planning: the license is right, but `−`, `√` and `π` are missing. We draw those three
  ourselves with our icon tool, in a small font of their own, since changing Selawik would need a new
  name. This keeps the Windows look, which switching to Inter would lose.
- Icons and key signs: `abacus-icons`. New icons are drawn if a key needs one.
- The app shows the license of each font and library in its About section.

## Checks

Automatic:

- key-by-key tests of the session: editing, `ans`, memory, percent, mistakes, history;
- random keys never crash the session or leave the cursor inside a character;
- copying an answer and pasting it back gives the same value;
- the box layout of fractions, roots and powers, including nested ones;
- pictures of both modes, light and dark, compared with approved ones;
- a repaint count that stays still while the window is idle.

By eye: the owner approves screenshots of both modes before the app is merged.

## Done means

1. Every key on both keypads works by click and by keyboard, where a keyboard key exists.
2. The app runs on Windows and Linux, and the web version builds.
3. The window opens in under a second, idles near 0% CPU, and stays responsive during a slow calculation.
   These are measured on the owner's computer in a release build.
4. The owner has approved the screenshots.

## Left to the builder

Exact sizes, colors and spacing, the saved file's format, module layout inside the crate, and keyboard
shortcuts beyond the usual ones.
