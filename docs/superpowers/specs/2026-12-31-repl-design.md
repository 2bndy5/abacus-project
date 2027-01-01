# REPL and mini mode: design

For people who type their calculations, on a computer or a phone, and want to see the earlier ones while they do. The
work on the REPL also makes typing better in the other modes. Mini mode then takes over its display.

"(call)" marks a choice made while writing this, not by the owner.

## Goals

- A mode where the typed line comes first, below the finished lines.
- Less work with the caret, above all on touch screens.
- Help with the names of constants and functions while typing.
- A mini mode that shows more than a small copy of standard mode, and that browsers have too.

## Not now

- Variables and functions of the user. They are [an issue](https://github.com/2bndy5/abacus-project/issues/67) of their own.
- Auto-complete in other modes (call).
- Lines of programmer mode and the converter in the REPL (call).

## What must not happen

- A line that disappears because it had a mistake.
- A line that means something else after a function was put around part of it, without that being seen.
- An input that is hidden behind the keyboard of a phone.
- `=` or Enter that types a suggestion in place of calculating.
- A user without a mouse or without a keyboard who cannot get out of mini mode.

## Approaches

| How the REPL is built | Good | Bad |
|---|---|---|
| **A mode that shows the shared history (picked)** | Exact answers, `ans`, saving and recalling are there already | It has to leave out entries of programmer mode and the converter |
| A mode with a transcript of its own | Could hold more, such as mistakes | A second history to save, and `ans` would differ between modes |
| Another look of scientific mode | No new mode | Two layouts to test for one mode, and no `#repl` |

| Keys in the REPL | Good | Bad |
|---|---|---|
| **None (picked by the owner)** | All the room is for lines. Names such as `pi` and `sqrt` need no special key | Phones depend on their own keyboard |
| Hidden behind a button, as in graphing | `√` and `π` by touch | Takes the room of the lines while it is open |

| Mini mode | Good | Bad |
|---|---|---|
| **The display of the REPL, with standard keys if there is room (picked by the owner)** | One display to build, and a mouse is enough in a larger window | The smallest window needs a keyboard |
| Standard mode in small, as before | Nothing to do | Shows one line, and is not in browsers |

## The REPL

```
┌──────────────────────────────────┐
│ ≡  REPL             DEG  [mini]  │
│                                  │
│ sin(60)+√(8)÷6                   │
│                        √2/3+√3/2 │
│                   1.3374299245…  │
│▒ans×2▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒│  pointed at: one background
│▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒2√2/3+√3▒▒│  for the line and its answer
│──────────────────────────────────│
│ > 5!+|                           │
│                                  │  the preview, in grey
└──────────────────────────────────┘
```

- The newest entry is at the bottom, above the input. A new answer scrolls there.
- **A line and its answer are a pair.** The line is at the left, the answer at the right with its other form below.
  Pointing at any part of a pair gives all of it one background. Pairs are further apart than the rows within one, so that
  they can be told apart without a pointer too (call).
- A long line wraps. A long answer shrinks, and then a shorter decimal stands for it, as in the history (call).
- `=` and Enter calculate. The pair joins the list and the input is empty again.
- **A mistake** keeps the line in the input, with the caret at the problem and the explanation in place of the preview.
- Starting with an operator continues from the answer: `×2` becomes `ans×2`. As elsewhere, `-` does so too. After Escape, it
  is a minus sign (call).
- Up and Down go through the earlier lines. Down after the newest brings back what was being typed. A click on a pair
  brings its line back in the same way. Such a line keeps the `ans` it had, as in the history.
- A right-click or a long press on a pair offers "Copy answer", "Copy line", "Delete" and "Clear history" (call).
- The angle unit is in the title bar, since there are no keys for it. F3 to F5 work too (call).
- History, `ans`, memory and angle unit are shared with standard and scientific mode. The shortcuts of the memory work, but
  there are no memory keys (call).
- If the settings keep no history, the latest pair is still shown (call).
- It is last in the menu, and opens with Alt+9, `#repl` and `abacus repl`. The others keep their digits (call).

### On phones

- Touching the input shows the phone's keyboard. The page shrinks to what the keyboard leaves free, so that the input
  stays above it. Today the page keeps its size and would hide it.
- The keyboard must not correct names, such as `asin`, or start them with a capital letter.

## Typing

In each mode with a line of math:

- **`=` with a mistake moves the caret** to the end of the part that is wrong, or to where something is missing. Nothing is
  selected, so that typing on does not delete it (call). If the place is not known, the caret stays.
- **Function keys wrap the item before the caret**, as the key `√` does:

  | Line, with the caret at `\|` | Key | Now | Before |
  |---|---|---|---|
  | `2+30\|` | sin | `2+sin(30)\|` | `2+30sin(\|` |
  | `(1+2)\|` | ln | `ln(1+2)\|` | `(1+2)ln(\|` |
  | `2+\|` | sin | `2+sin(\|` | the same |
  | after `=` | sin | `sin(ans)\|` | `sin(\|` |

  To multiply, type `×` first. A name that is typed by hand stays as typed.
- **A handle below the caret** appears when a finger touches the line. Dragging it moves the caret, and scrolls a long line
  at its edges. It goes away with the next typed character, or a touch elsewhere. A mouse never shows it (call). It does not
  hide the phone's keyboard.

## Auto-complete, in the REPL

```
│   log(x), log(x, b)              │
│   Base 10, or base b             │
│ ▸ floor(x)       Rounds down     │
│──────────────────────────────────│
│ > 2×lo|                          │
```

- It opens above the input while a name is typed that starts or contains (call) the letters before the caret. Names that
  start with them come first.
- It lists `pi`, `e`, `ans` if there is one, and all functions, each with how it is written and one line of help.
- It takes at most half of the height above the input. If three entries do not fit there, it stays closed (call).
- Tab, a click or a tap accepts. Up and Down choose while it is open, and Escape closes it. **Enter always calculates.**
- Accepting a function types its opening bracket, unless there is one. Before a number, a name, a function call, a bracket or
  a root, it is put around that item, also if spaces are in between: `lo|30` becomes `log(30)|`, and `ta|sin(60)` becomes
  `tan(sin(60))|`.
- The help is part of `abacus-cas`, next to each function, so that no function can be added without it.

## Mini mode

- It shows the REPL's list, input and preview, without the menu. Leaving it brings back the mode and the size from before.

| | On a computer | In a browser |
|---|---|---|
| Shape | A small window that stays on top | The whole page, to be read from across a room |
| At first | 300 × 240 points (call), no keys | The latest pairs that fit, at least one |
| Keys | Those of standard mode, from 420 points of height on (call) | None (call) |
| Text | The usual size | Grows with the page: about 8 lines fit its height (call) |
| Full screen | | If the browser allows it. If not, it fills the page |
| Leaving | "Back to full view" | The same, or Escape with an empty line. Leaving full screen leaves mini mode too, and there Escape always does so |

- With keys, `=` does what Enter does: the pair joins the list.
- The angle unit stays in the title bar, since the answers depend on it.
- Auto-complete works if it has room. It may cover the whole list here, since half of it would have no room for three names.

## How it works

- `session` gets `Mode::Repl`, without egui code. It uses the exact line of standard mode, but empties it after an answer. The
  steps through earlier lines are there too, with the line that was being typed.
- `ui/repl.rs` draws the list, and `ui/complete.rs` the suggestions. Mini mode draws the same with another scale.
- The wrapping belongs to `Edit::Call` in `session/line.rs`, next to that of `Edit::Root`.
- The one text field of the window stays the only one.
- `abacus-cas` makes public which constants and functions there are, how they are written, and their help. It stays without
  the standard library.
- File version 11, since an older Abacus does not know the mode. `saved-10.ron` must still load.
- The page follows the browser's visible area for the phone's keyboard. No new dependency.

## Order

Each is a pull request that is useful alone:

1. `abacus-app`: typing.
2. `abacus-app`: the REPL, with the page that makes room for a phone's keyboard.
3. `abacus-cas`: names and help of constants and functions.
4. `abacus-app`: auto-complete.
5. `abacus-app`: mini mode.

## Done when

1. `1/(2-2)+5` and Enter keeps the line, explains it, and puts the caret at the problem.
2. `2+30` and the key sin give `2+sin(30)`, in scientific mode and wherever else that key is.
3. A line and answers from scientific mode are in the REPL, and the other way around, also after a restart.
4. Two long pairs next to each other can be told apart with and without the pointer on one.
5. Everything in the REPL works with the keyboard alone, and with touch and a phone's keyboard alone.
6. Mini mode opens and closes on a computer and in a browser, from each mode, and brings that mode back.
7. The input stays visible above the keyboard on a real Android phone and a real iPhone. The owner has to try this, since
   a simulated phone has no keyboard.
8. The owner approves the screenshots.
