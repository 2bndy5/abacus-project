# Graphing: design

Written 2026-12-24. "Decided" marks the owner's choices, "call" marks the builder's.

## Why

To understand functions at the level of a second calculus course, with numbers that can be trusted. The owner finds
graphing the weak part of Windows Calculator, so this mode may look and work differently where that makes it easier to
use (decided).

## Goals

- Curves in the plane: `y = f(x)`, parametric and polar (decided).
- The curves and what they are made of stay on one screen (call).
- The graph answers questions: where a curve is zero, where it peaks, where two cross, its slope, the area under it.
- Nothing is built so that only two dimensions fit (decided). 3D itself comes later.
- No C in the build (decided).

## Not now

- 3D. It is on the backlog (decided).
- Sliders for letters, equations such as `x^2+y^2=9`, inequalities, exact integrals, and areas up to infinity. Also on
  the backlog.
- Tables of values, data points, fitting, and saving a picture.

## What must not happen

- A line drawn across a gap, such as at 0 in `1/x`.
- Digits that are not right. What is not exact ends in `…`.
- A frozen window, or CPU use while nothing changes.
- A changed result, look or saved value in the other modes.

## Approaches

| How graphs are built | Good | Bad |
|---|---|---|
| **Own small crate, drawn with egui (picked)** | We choose the points, so gaps and corners are right. Can be tested without a window. No new dependency | Axes, moving and zooming are ours to write |
| `egui_plot` | Axes, moving and zooming exist | Only 2D; points, zeros and areas are still ours |
| Graphics card with shaders | Best for 3D surfaces | Most work; drivers differ; little gain for curves |

## The window

```
┌──────────────────────────────┐
│ ≡  Graphing       [▦] [⛶]   │   keypad; show everything
│ ● x^2−2                   ⋯  │   one line for each curve
│ ● (cos(t), sin(2t))       ⋯  │
│ + Add a curve                │
│ ┌──────────────────────────┐ │
│ │       \   │   /          │ │   drag moves, wheel or pinch zooms
│ │ ───────\──┼──●────────── │ │
│ │         \_│_/            │ │
│ └──────────────────────────┘ │
│ Zero       x = 1.414213562…  │   what is pointed at
│ Slope 2.828427125…    [Area] │
└──────────────────────────────┘
```

- **Lines.** The curve changes while its line is typed. While a line is unfinished, its last curve stays, dimmed.
  After Enter, a mistake is explained and marked as in the other modes. Up to ten curves (call).
- **The dot** has the curve's color and hides or shows it. `⋯` opens a menu: show the derivative, copy the line,
  remove.
- **Lists.** In a narrow window, three lines show and the rest scroll. In a wide one (600 or more), the lines and the
  keypad stand to the left of the graph.
- **The keypad** is closed at first, since the graph needs the room. It has digits, operators, `x`, `t`, `θ`, `( ) ,
  ^`, `√`, `π`, and the menus of functions from scientific mode.
- **Moving.** Dragging an axis stretches only that axis. At the start, a unit is equally long on both axes, so circles
  are round, and the graph goes from −10 to 10. "Show everything" picks a view with the zeros, peaks and crossings
  found between −100 and 100 (call), and the whole of parametric and polar curves. Without any, it goes back to the
  first view.
- **Grid.** Labels are round numbers (1, 2 or 5 times a power of ten) and never overlap.
- History, memory and `ans` are not part of this mode. The lines are what is kept (call).
- Keep on top shows the small standard calculator, as from the converter. Going back returns to the graph.

## What can be typed

| Curve | Typed as |
|---|---|
| Function | `x^2`, `y = x^2` or `f(x) = x^2`. A number alone is a horizontal line |
| Parametric | `(cos(t), sin(2t))` |
| Polar | `r = 1+cos(θ)`. `t` and `theta` work in place of `θ` |

- Parametric and polar curves have a range, at first 0 to 2π. It stands below the chosen line and can be edited, also
  with values such as `4π`.
- **Angles are always in radians here,** whatever scientific mode uses, and the window says so. Slopes and areas are
  only simple in radians (call).

## Asking the graph

- **Pointing** at a curve, or tapping it, puts a point on it. The point snaps to special points nearby: zeros, peaks,
  valleys, crossings, and where the curve meets the y axis. For parametric and polar curves, these are where they meet
  an axis or another curve, and where their tangent is level or upright.
- Below the graph stand the point and the slope there. The tangent is drawn as a thin line (call).
- **A click pins the point,** so it stays while the pointer moves on. Escape lets go.
- **Derivative** adds a line with the exact formula, such as `2x` for `x^2−2`. It is an ordinary line from then on,
  and does not follow later changes (call). Only functions have it.
- **Area** shades a part between two edges, which can be dragged or typed. It is measured to the x axis, or to another
  function chosen beside it.

| Curve | What Area shows |
|---|---|
| Function | The integral, where parts below the axis count as negative; the area, if that differs; the length |
| Two functions | The area between them |
| Polar | The area swept from the origin, which counts twice where the curve goes around twice; the length |
| Parametric | The integral of y dx along the curve; the length |

- Right-click or long press on a value copies it, as in the other modes.
- **Keyboard:** Tab reaches the graph. Left and Right move along the curve, Ctrl with them jumps to the next special
  point, Up and Down change the curve, `+` and `−` zoom, and Shift with the arrows moves the view.

## Numbers that can be trusted

- The picture uses fast `f64` values. What is shown as a number is calculated again.
- **Zeros, peaks and crossings of functions** are refined with the exact expression to ten digits. If the rounded
  number is exactly right when put back into the expression, it has no `…`. A sign change across a gap is no zero.
- **Slopes** come from the exact derivative. Where there is none, as at the corner of `|x|`, it says so.
- **Areas, lengths and the other special points** are calculated in two ways. Only digits on which both agree are
  shown, at most ten. If they do not agree on three, it says that there is no reliable value. Where a curve jumps, as
  `floor(x)` does, the parts are added. An area across a place where the curve is undefined or has no bound, such as
  `1/x` from −1 to 1, is refused. If such a place is at an edge, the area is shown if it has a value: `1/√x` from 0 to
  1 is 2, but `1/x` from 0 to 1 has none.
- An area that only comes out whole by calculation is still marked: `sin(x)` from 0 to π gives `2.000000000…`.
  Polynomials are integrated exactly, so `x` from 0 to 2 gives `2` (call).
- Only special points inside the view are looked for. If there are more than 100, as in `sin(1000x)`, the point does
  not snap, and the window says that there are too many (call).

## How it works

- **`abacus-plot`:** new crate, no-std with `alloc`, no unsafe code, depending only on `abacus-cas`. It reads a line
  as a curve, chooses points, and finds special points, areas and lengths. It knows nothing of egui.
- **What is drawn, how it is looked at, and drawing are separate.** A curve gives a point with any fixed number of
  coordinates for each value of its parameter. A view turns points into places on the screen. Choosing points only
  needs both, so it would work for curves in space with another view. Surfaces would be a second thing to draw beside
  curves. Only the plane is built now.
- **Choosing points:** it starts evenly and halves steps until the line bends less than half a pixel. Where halving
  never settles, the line is broken. The number of points is limited, so that `sin(1/x)` becomes a dense band and not
  a hang.
- **Work runs outside the drawing thread.** While the view moves, the last points move along and new ones follow. In a
  browser, which has no such thread, the work is cut into parts of a few milliseconds.
- `session` gets the graph's state without egui. `ui` draws it. `math` in the app, which draws fractions, is
  unchanged.
- **Saving:** lines, colors, ranges and the view. The file gets version 4; files of versions 1 to 3 load with
  everything in them. The saved view names its kind, so that a 3D one can be added.
- Alt+3 opens the mode, and it is a choice under "Mode at the start". `abacus-icons` gets the icons for it, and signs
  such as `θ` and `∫` if our text font lacks them.

## Checks

- Known answers: zeros of `x^2−2`, `x^3−x` and `sin(x)`; a double zero (`x^2`); peaks of `x·e^(−x)`; the area under
  `sin(x)` from 0 to π is 2; the unit circle has length 2π; `r = 1+cos(θ)` has area 3π/2.
- Curves that are easy to get wrong: `1/x`, `tan(x)`, `√x`, `|x|`, `floor(x)`, `sin(1/x)`, `1/(x−0.001)`, `x^400`, and
  constant and empty lines.
- For random functions: no point where the function is undefined, and no line across a known gap.
- Window tests with mouse, touch and keyboard; pictures in light and dark, narrow, wide and at 300 by 460.
- Moving the view with ten curves keeps 60 pictures per second in the release build, and idle uses no CPU.
- Builds for Windows, Linux and the web, and for both Picos (`abacus-plot`). A CI check that nothing in the build
  compiles C.

## Done when

1. `x^2−2` shows its zero as 1.414213562… and its lowest point as exactly (0, −2).
2. A rose, a loop and a circle can be typed, and look right.
3. Everything works with the mouse alone and with the keyboard alone.
4. The owner approves the screenshots.
