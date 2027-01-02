# Abacus

A calculator that gives exact answers. It looks like the calculator of Windows, and works on Windows,
Linux and the web.

| Standard | Scientific | Programmer | Converter |
|---|---|---|---|
| ![Standard mode](tests/snapshots/standard-answer-dark.png) | ![Scientific mode](tests/snapshots/scientific-dark.png) | ![Programmer mode](tests/snapshots/programmer-notes-dark.png) | ![Converter](tests/snapshots/converter-length-dark.png) |

You type a line of text, and the answer is drawn with real fractions and roots. The decimal form is below
it. A `…` marks a decimal that is not exact.

When you close a bracket, its value takes the place of the answer until you go on, and the rest of the line is dimmed
meanwhile. The same goes for functions such as `sin(30)`. The key `(` counts the brackets that
are still open. While there are none, `)` does nothing.

A function key such as `sin` takes the number, name or bracket before the cursor: `30` and then `sin` gives `sin(30)`.
To multiply, type `×` first.

The memory can hold many values. Each has a name, such as `m1`, which it keeps and which the line shows when you recall it.
A line keeps the value it was given, even if you add to the stored one later. Recalled again, that one gets another name there.

On a touch screen, touch the line and drag the handle below the cursor to move it. A double tap or a long press selects a
number, a name, or a function with its brackets. Then there is a handle at each end, and a small bar to put brackets around
the selection, cut it, copy it or paste over it. Without a selection, tap the handle, or press long on an empty line, to
paste. A double click with a mouse selects in the same way.

A browser lets the app read the clipboard only if the page came over `https`, and may ask first. Without `https` there is no
*Paste* in the bar, but the paste key of a keyboard works.

`(` goes around what is selected, as the function keys do.

Programmer mode calculates with whole numbers of 8 to 64 bits, as a chip does. It shows the answer in four
bases, and says so when a step did not fit. Bits can be seen and flipped. See
[`abacus-words`](../abacus-words/README.md#what-a-line-can-have) for all operators.

The converter shows a value, or a whole calculation, in another unit, and in all other units of the same
quantity below. Press one of those to make it the main one. The converter shares its line, `ans` and memory
with standard and scientific mode, and `ans` is the value in the unit you typed it in.

### Currencies

| The question | An answer |
|---|---|
| ![Abacus asks before it goes online](tests/snapshots/currency-question-dark.png) | ![100 US dollars in euros](tests/snapshots/currency-dark.png) |

Exchange rates are the only thing that Abacus gets from the internet, and it asks before the first time. Then it gets the
whole list at most once a day, while currencies are shown. The server sees your IP address, but not what you calculate.

- The rates are those of the European Central Bank, for 30 currencies. It has new ones on working days, at about 16:00
  in Frankfurt. The day of the rates is always shown, and stands out when they are more than a week old.
- On a computer, they come from the bank itself. In the settings you can choose
  [Frankfurter](https://frankfurter.dev) instead, which passes them on. Its traffic goes through Cloudflare. The web
  version always uses Frankfurter, since browsers do not let a page read those of the bank.
- The rates are kept, so currencies work without a network too. The settings can also turn all of this off, or get rates
  only when you press the key for it.
- They are only for information. What a bank or a shop takes is different.

To copy an answer, a value of the converter's list or a value below a graph, right-click it, or press it long on a
touch screen.

## REPL

| A calculation goes on | A mistake |
|---|---|
| ![Finished lines above the next one](tests/snapshots/repl-dark.png) | ![A line with a missing value](tests/snapshots/repl-mistake-dark.png) |

![Names that complete what is typed](tests/snapshots/complete-dark.png)

This mode has no keys. You type a line below the finished ones, and Enter moves it up with its answer. It shares the history,
`ans`, the memory and the angle unit with standard and scientific mode.

- Start with an operator to go on from the last answer. After Escape, `-` is a sign instead.
- Up and Down go through the earlier lines, and a click brings one back too. A line that comes back keeps the `ans` and the
  angle unit it had. Down after the newest line brings back what you were typing.
- After two letters, a list shows the names that match: functions with what they take, constants with their value. Tab, a
  click or a tap completes the name, and puts the brackets of a function around the number, name or function that
  follows: `ta` before `sin(60)` gives `tan(sin(60))`. Enter always calculates. The settings can turn the list off. Tab
  then completes with the first match.
- A name can also be typed over a selection. Completing it puts the brackets around what was selected: select `1+2`, type
  `ta` and press Tab for `tan(1+2)`.
- Right-click a line, or press it long on a touch screen, to copy it or its answer, to delete it, or to clear the history.
- A `)` without a partner can be typed here. Enter then says what is wrong.
- Lines of the converter are not shown. Those of programmer mode are, with their base and size. A click opens one there.

### Hex, octal and binary

![Answers with their hex form](tests/snapshots/repl-bases-dark.png)

Whole numbers can be typed in another base, also in standard and scientific mode:

| Line | Answer | Below it |
|---|---|---|
| `hex(FF)+1` | 256 | `hex(100)` |
| `0xFF+1` | 256 | `0x100` |
| `bin(0101)`, `0b0101` | 5 | `bin(101)`, `0b101` |
| `oct(17)`, `0o17` | 15 | `oct(17)`, `0o17` |
| `1000 to hex` | 1000 | `hex(3E8)` |

- Only digits can stand in the brackets, so `hex(a)` is 10, even if you have a variable `a`. Spaces and `_` may separate
  them.
- `to hex`, `to oct` and `to bin` at the end of a line show its answer in that base. Alone, they show the last answer.
- The form below the answer is there for whole numbers of up to 200 digits.
- Words of a fixed size, `and`, `or` and shifts are in [programmer mode](#programmer-mode).

### Your own names

![The names with what they stand for](tests/snapshots/names-repl-dark.png)

Give a value or a formula a name in the REPL, and use it in the lines after that, also in standard mode, scientific mode and
the converter:

| Line | Answer |
|---|---|
| `a = 5` | 5 |
| `f(x) = a×x^2+1` | the formula |
| `f(3)+a` | 51 |

- `=` is typed only after a new name, or after one with names in brackets, such as `f(x, y)`. Everywhere else it calculates,
  as Enter always does. In mini mode, the `=` among the keys calculates too.
- A formula cannot be stored in the memory or converted.
- A variable keeps its value until you give it another one. `a = a+1` adds 1 to it. A function uses the values of the moment
  when you use it, and the angle unit too.
- A line that comes back uses today's values. Its old answer stays in the list.
- `x=` at the top shows all names. Click one to type it, or delete it there. In a wide window, they are beside the history
  and the memory of the other modes. Clearing the history does not delete them.
- The names of Abacus, such as `e` and `sin`, and those of stored values, such as `m1`, are taken. So are `E` and names
  such as `E1`, since `2E1` is a number.

## Mini mode

| On a computer | In a browser |
|---|---|
| ![A small window with the latest line](tests/snapshots/mini-dark.png) | ![The latest lines in large letters](tests/snapshots/mini-page-dark.png) |

The button at the right of the title shows the REPL alone, from any mode. "Back to full view" brings back the mode and the size
from before.

- On a computer, it is a small window that stays on top of the others. Make it 420 points high, and it has the keys of standard
  mode too.
- In a browser, it is the whole page in large letters, to be read from across a room. It uses the full screen if the browser
  allows that. Escape leaves it too: in full screen at once, and otherwise when the line is empty.

## Graphs

| Asking for a point | An area |
|---|---|
| ![A zero with its tangent](tests/snapshots/graph-tangent-dark.png) | ![A shaded area](tests/snapshots/graph-area-dark.png) |

| Curve | Typed as |
|---|---|
| Function | `x^2`, `y = x^2` or `f(x) = x^2` |
| Parametric | `(cos(t), sin(2t))` |
| Polar | `r = 1+cos(θ)`, or with `t` or `theta` in place of `θ` |

There can be ten curves. The dot before a line hides its curve, and `⋯` adds the derivative or removes the line.
Angles are always in radians here. Parametric and polar curves have a range, which can be typed, such as `4π`.

- Drag the graph to move it, and turn the wheel or pinch to zoom. Drag an axis to stretch only that one.
- Point at a curve to see the point and the slope there. Zeros, peaks, valleys and crossings attract the pointer, and
  so do points where a curve crosses itself. A click or tap pins the point, and Escape lets go of it.
- *Area* measures the part between two edges, to the x axis or to another function. Drag the edges, or type them.

As everywhere, a `…` marks a number that is not exact. The digits before it are right, except that the last one is
rounded.

## Dates

| The time between two dates | Some time before or after a date |
|---|---|
| ![Two months and two days](tests/snapshots/dates-difference-dark.png) | ![A month after 31 January](tests/snapshots/dates-add-dark.png) |

The mode *Date* has two forms. Its title changes from one to the other.

- Write a date as `2026-12-27`, `27 Dec 2026` or `Dec 27, 2026`, or choose it from the calendar beside the field. A date
  such as `3/4/2026` is refused, since it means another day in some countries.
- Years and months are added before days. If the month does not have the day, its last one is taken, and the answer says
  so: a month after 31 January is 28 February, since "February has no day 31".
- The second date is not counted, so from Monday to Tuesday is one day.
- The years go from 1 to 9999. Before October 1582, people used another calendar, and the answer says that too.

The dates are not kept when you close Abacus. It starts with today.

## A real TI-89

| At rest | After 2nd |
|---|---|
| ![The TI-89 with PedroM](tests/snapshots/ti-dark.png) | ![What the keys do after 2nd](tests/snapshots/ti-second.png) |

The mode *TI calculator* runs a TI-89, TI-89 Titanium, TI-92 Plus or Voyage 200 with the emulator `ti-emu-m68k`.
The large label of a key is what it does now, so it changes with 2nd, ◆, ⇧ and alpha.
Choose the model from the title in the app bar. Each model keeps its own ROM and state, so an inactive
model does not run while another one is shown.

It needs a ROM: a copy of your own calculator, or an upgrade of its system from TI, such as `.89u`, `.9xu` or `.v2u`. **Abacus has nothing
of TI in it, and cannot give you a ROM.** To look around without one, try PedroM. That is a free system with a command
line, but without the menus and the algebra of TI. Its [license](assets/pedrom/pedrom.txt) and
[source](assets/pedrom/pedrom-src.tar.bz2) are in this repository.

| TI-92 Plus, `123` | TI-92 Plus, `abc` |
|---|---|
| ![The digits of the TI-92 Plus](tests/snapshots/ti-92-numbers.png) | ![The letters of the TI-92 Plus](tests/snapshots/ti-92-letters.png) |

The TI-92 Plus and the Voyage 200 have 77 keys. Upright, and in a low window such as a phone on its side, the switch `123` / `abc` chooses
which of them the lower rows show. A larger window that is wider than high shows all of them below the screen, without the switch.
Capital lock (2nd Z) works there, but nothing on the screen of the calculator tells that it is on.
With PedroM, the keys then keep showing what they do after 2nd, though they type letters.

- Open a ROM with `⋯`, or drop the file on the window.
- Everything in the calculator's memory is there again next time. It stands still while you are in another mode, and
  while the window is hidden or closed.
- `⋯` also makes it 2, 5 or 10 times as fast, for programs that calculate for long. Games are hard to play then.
- *Reset* takes the batteries out. Only what is archived is left.

## HP calculators

The mode *HP calculator* runs an HP 48SX, 48GX, 38G, 49G, 39G or 40G. Choose its model from the
title in the app bar, then open or download a ROM for it. ROMs and states are kept separately for
each model; switching models snapshots the visible calculator and stops it until it is shown again.

## Run it

`cargo install abacus-app` installs the program `abacus` and needs a C compiler, and `cargo binstall abacus-app` does so
without building it. The programs are also at each [release](https://github.com/2bndy5/abacus-project/releases/latest).

It starts in the mode from last time, or in the one you name:

| On the web | On the command line |
|---|---|
| [`…/abacus-project/#graphing`](https://2bndy5.github.io/abacus-project/#graphing) | `abacus graphing` |

The names are `standard`, `scientific`, `graphing`, `programmer`, `converter`, `ti-calc`, `hp-calc`,
`date` and `repl`. On the web, the
address changes with the mode, so that it can be bookmarked.

`abacus "path/to/my ti89.rom"` opens a ROM in the TI calculator, and so does dropping the file on the program's icon on
Windows. If the calculator has the same ROM already, it goes on where it was. Otherwise Abacus asks before it replaces
it. A file with the name of a mode needs its folder too, such as `./graphing`.

From a copy of the repository:

```
cargo run --release -p abacus-app
```

For a web page, install [`wasm-bindgen`](https://github.com/wasm-bindgen/wasm-bindgen) in the version that
`Cargo.lock` names, then:

```
cargo build --release -p abacus-app --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/abacus.wasm
cp crates/abacus/web/* target/web/
```

Serve `target/web` with any web server. In a browser, a slow calculation stops the page until it is done.

## Keyboard

Everything that can be typed on the keys can be typed on the keyboard, such as `sin(30)`, `pi` or `7!`.

| Keys | What they do |
|---|---|
| Enter or `=` | Finish the calculation. In the REPL, `=` after a new name [defines it](#your-own-names) |
| Escape | Clear, or close what is open. In a browser, also leave mini mode |
| `@` | Square root of the item before the cursor, or of what comes next |
| F9 | Change the sign |
| F3, F4, F5 | Degrees, radians, gradians, in scientific mode and the REPL |
| F5, F6, F7, F8 | Hex, decimal, octal, binary, in programmer mode |
| F12, F2, F3, F4 | 64, 32, 16, 8 bits, in programmer mode |
| Ctrl+C | Copy the selection, or else the answer |
| Ctrl+M, Ctrl+R | Store in memory, recall. The converter has no keys for the memory |
| Ctrl+P, Ctrl+Q | Add to memory, subtract from it |
| Ctrl+L | Clear the memory |
| Ctrl+H | History |
| Alt+1 to Alt+9 | Standard, scientific, graphing, programmer, date, converter, TI calculator, HP calculator, REPL |
| Tab, then Space or Enter | Reach and press any key or menu |
| Up, Down | Move in an open list of units, or go through the earlier lines of the REPL |
| Tab | Complete the name before the cursor, in the REPL |
| Up, Down, Escape | Choose from the list of names in the REPL, close it |
| Page Up, Page Down | Scroll the REPL |
| Shift+F10 | Open the menu of the line that Up brought back, in the REPL |
| Arrows | Go to another day or week in the calendar of a date |

With the Tab key, the graph itself can be reached too. Then:

| Keys | What they do |
|---|---|
| Left, Right | Move along the curve |
| Ctrl+Left, Ctrl+Right | Go to the next special point |
| Up, Down | Go to another curve |
| `+`, `-` | Zoom |
| Shift with the arrows | Move the view |
| Ctrl+C | Copy the point |

In the mode with the TI calculator, characters are typed with whatever keys they need there. For the others:

| Keys | The key of the calculator |
|---|---|
| Enter, Escape, Backspace, arrows | The same |
| Shift, tapped alone or with an arrow | ⇧ |
| Page Up, Page Down, Insert | 2nd, ◆, alpha, or ✋ on the TI-92 Plus and Voyage 200 |
| Delete | CLEAR |
| Home, End | HOME (◆ Q on the TI-92 Plus and Voyage 200), ON |
| F1 to F8 | The same. On the TI-89, F6 to F8 are 2nd with F1 to F3 |

## The saved file

Settings, history, memory, your names, the last answer and exchange rates are in `app.ron`, in
`%APPDATA%\abacus\data` on Windows and `~/.local/share/abacus` on Linux. If a part of it cannot be read, or if a newer version wrote it, the other parts are
still used. The old text is kept in the same file under `abacus-unread-1` and so on. A file that cannot be read at all
is copied to `app-unread-1.ron` beside it. There can be 20 of each. Only exchange rates that cannot be read are not
kept, since Abacus can get them again.

Each emulator model has its own ROM and state files, named for the model (for example, `ti-89-rom`
and `hp-48gx-state`). A state that cannot be read, or not with that ROM, is kept under an unread
name. The old one-calculator-per-brand files are moved into model-specific storage when first read.
In browsers, the same model-specific slots are in IndexedDB, in the database `abacus`. If Abacus is
open twice, the window that saved a model last goes on saving it, and the other one says that it no
longer does.

## Tests

`cargo test -p abacus-app` also compares pictures of the window with those in `tests/snapshots`. They differ a
little between graphics drivers. Add `-- --skip pictures` to leave them out, or set `UPDATE_SNAPSHOTS=1` to
make new ones. After a change of libraries, `UPDATE_LICENSES=1 cargo test -p abacus-app` renews the list and the texts in the
settings.
