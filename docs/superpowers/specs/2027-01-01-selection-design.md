# Selecting text by touch

For [issue 71](https://github.com/2bndy5/abacus-project/issues/71). The owner asked for a handle at each end of a selection, and
for brackets around what is selected. Everything marked (call) was decided while writing this, and is open to change.

## Goals

- A finger can select a part of the line, and change both ends of the selection.
- `(` puts brackets around a selection instead of deleting it. A name chosen from the list of the REPL does the same.
- A phone can copy a part of the line.

## Not now

- Pasting by touch. `egui` cannot ask a browser for what was copied.
- A menu for the right mouse button. A mouse has the keys of the keyboard for it.
- Selecting in the TI and HP calculators, in answers, or over several lines of the REPL.

## What must not happen

- Typing on after brackets deletes them, because they are still selected.
- A phone that composes a word gets brackets around it. Composed letters look like a selection, but nobody selected them.
- A touch on a handle or on the bar closes the phone's keyboard.

## What is there today

- A double tap selects a word as `egui` sees it: `12` of `12.5`, and only `sin` of `sin(60)`. A drag over the line selects too.
- `egui` tells of a long press after 0.8 seconds. The line does nothing with it.
- The handle moves the cursor, and drops the selection.

## Approaches

1. **Extend what is there (chosen, call).** `egui` keeps drawing the line and the selection. The handles and the bar are drawn
   over it, as the handle of the cursor is. `session` decides what an item is and what brackets do, so it is tested without a
   window.
2. The browser's own selection, with a real text field over the canvas. It would bring the phone's own handles and its menu, but
   only on the web, and two fields would have to agree on each letter.
3. A text field of our own instead of the one of `egui`. Full control, but it would have to do composing, undo and screen readers
   again.

## Selecting (calls)

A **double tap, a double click or a long press** selects the item at that place:

| Line | Touched | Selected |
|---|---|---|
| `12.5+sin(60)×7` | `2` | `12.5` |
| the same | `sin`, or one of its brackets | `sin(60)` |
| the same | `6` | `60` |
| the same | `+` | `+` |
| `2×(1+2)` | a bracket | `(1+2)` |
| `√(8)+1` | `√` | `√(8)` |

- Next to the text, it is the item at that end of the line. A bracket without a partner is selected alone.
- In programmer mode and in date fields, it is the letters and digits that stand together, such as `DEAD_BEEF`.
- A third tap selects everything, as now. Dragging over the line still selects.

## The handles (calls)

- After a finger selected something, there is a ring below each end. They look like that of the cursor, which Windows also has.
- Each moves only its own end, and stops one character before the other. So the selection is never empty, and the ends never
  change places.
- If the ends are close together, the rings move apart, and each can be touched on its outer side.
- An end that is scrolled out of sight has no ring. Dragging one to the edge scrolls a long line, as that of the cursor does.
- They go away as that of the cursor does: with the next change, or a touch elsewhere. A mouse never shows them.

## Brackets

- `(`, typed or pressed, turns a selected `1+2` into `(1+2)`, **with the cursor after it and nothing selected** (call). So `^2`
  can follow at once, as after the function keys. If it stayed selected, `^` would delete it.
- `)` replaces a selection, as now (call). Pasted text does too, also if it is a bracket.
- **A name from the list of the REPL** goes around what its letters replaced: select `1+2`, type `ta` and accept `tan`, and the
  line has `tan(1+2)`. A function of two values leaves the cursor after the comma: `mod(1+2,`. This holds while only letters were
  typed since, and not for constants (call).
- In a finished line, `(`, the function keys and the other keys that act on an item use what is selected there (call). Now they
  take `ans`, and the selection is lost.

## The bar (call)

```
      ┌──────┬───────┬────────┬─────────┐
      │  ( ) │  Cut  │  Copy  │  Paste  │
      └──────┴───────┴────────┴─────────┘
   12.5+ sin(60) ×7
        ○       ○
```

It is above the line while the handles are there and none is dragged, or below the handles if there is no room above. It has
the frame and shadow of the app's menus. `( )` saves the way to the signs of the phone's keyboard, since the REPL has no keys.
After *Copy*, the selection stays.

*Paste* was added after the owner tried it on a phone. Without a selection, a tap on the handle or a long press on an empty
line offers it alone. Browsers let a page read the clipboard only over `https`, so without that it is not shown. Copying has
an older way, which works there too.

## Done when

- All of this works in every mode with a line, with the phone upright and on its side, and in mini mode.
- It was tried in a real Chromium with simulated touch, and by the owner on a phone.
