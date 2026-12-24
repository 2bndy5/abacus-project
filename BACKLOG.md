# Backlog

Follow-ups to do later. This file stands in for a bug tracker until the repository has a remote.
Remove an entry in the commit that settles it.

## abacus-cas

### `compile` ignores the caller's limits

`Expr::compile` works out constant parts with `Limits::DEFAULT`, even when everything else uses
`Limits::SMALL`. On a Pico, one constant could then take far more time and memory than intended.

- Where: `constant` in `crates/abacus-cas/src/compile.rs`
- Idea: take `&Limits` as an argument, as `approx` and `diff` do. This changes the public function.

### `root(x, n)` does not check a variable `n`

`root(8, 1/2)` is an error because the degree must be whole. `root(4, x)` is accepted, and gives 16
when `x` is 1/2.

- Where: `Builtin::Root` in `crates/abacus-cas/src/convert.rs`
- Idea: either document it, or allow any degree except 0 so that both cases agree.

### Never run on a real Pico

The library builds for the Pico and Pico 2, but its speed, memory and stack use there are unknown.
The values in `Limits::SMALL` are guesses until it is measured on a board.

## abacus-icons and icon-builder

### The README leaves out some drawing rules

- The `preview` command must run from the repository root, because `target/icons.png` is relative.
- The style list does not mention that even-odd fills, dashes, clips, symbols, style sheets and
  overlapping parts of one filled shape are refused, or how to fix such a file.
- Where: `crates/abacus-icons/README.md`

### The line thickness test skips styles

`lines_have_the_planned_thickness` reads `stroke-width="…"` only. Inkscape writes
`style="stroke-width:…"`, so an icon saved there is not checked.

- Where: `crates/icon-builder/tests/repository.rs`
- Idea: read the thickness from the parsed drawing instead of the text.

## abacus (the app)

### Loading a file with slow memory holds up the start

Stored values are worked out again on the window's thread. With a sum of 40 huge roots, that took up to 2 seconds.
Ordinary values take no noticeable time.

- Where: `crates/abacus/src/session/saved.rs`

### Converting to all units multiplies the work of a preview

With 50 digits and a very long line, the converter says "Working…" while typing.

- Where: `convert` in `crates/abacus/src/session/units.rs`

### A replaced calculation runs on

It no longer holds up the next one, but it uses a processor core until it is done. At most four run side by
side.

- Idea: let the math library stop when asked.

### 3D graphs

The owner would like 3D graphs some day. Graphing mode draws curves in the plane only so far.

- `Path` and `Trace` in `crates/abacus-plot` work with any number of coordinates, and need another `Look` to show a
  curve in space. The saved view names its kind.

- Surfaces such as `z = x^2 - y^2` need functions of two variables. `Expr::compile` in
  `crates/abacus-cas/src/compile.rs` takes one.

### More for 2D graphs

Left out of the first version: sliders for letters such as `a` in `a*sin(x)`, equations such as `x^2+y^2=9`,
shaded inequalities such as `y<x^2`, exact integrals, and areas up to infinity.

### Small surprises in graphs

None of them shows a wrong number.

- An integral is refused if numbers on the way are too large, as with `e^(-x)/(1+e^(-x))^2` from -727, and if the curve
  crosses the axis more than 100 times. Where: `crates/abacus-plot/src/measure.rs`.
- Places where two curves that are not functions only touch, and where a curve crosses itself, are not special points.

### Before a release

- The licenses of the libraries are listed by name. Most of them also ask for their full text to be
  delivered with the program.
- `abacus.exe` has no icon of its own in the file manager, only in the window and the taskbar.
- There are no installers or packages for Windows, Linux or the web.
