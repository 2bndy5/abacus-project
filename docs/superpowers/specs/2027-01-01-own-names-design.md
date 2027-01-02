# Variables and functions of the user: design

For people who calculate with the same values again and again: give a value or a formula a name, and use it in later lines.
This is [issue 67](https://github.com/2bndy5/abacus-project/issues/67), the follow-up of the
[REPL](2026-12-31-repl-design.md).

"Decided" marks the owner's choices, "(call)" those made while writing this.

## Goals

- `a = 5` and `f(x) = a×x^2+1` in the REPL and in mini mode, and lines such as `f(3)+a` after that.
- Names are kept between runs, can be seen in one place, and can be deleted there.
- Auto-complete knows them.

## Not now

- Names in graphing and programmer mode. A curve such as `f(x)=x^2` stays a curve.
- Functions without a value in the brackets, and functions with cases.
- Typing `m1` to get a stored value without recalling it. `m1`, `m2` and so on are reserved, so that this can come later.
- Values that follow others: after `a = 5` and `b = a+1`, `b` stays 6 when `a` changes.

## What must not happen

- An answer with another value of a name than the user thinks, without a sign of it.
- A function that never ends, or that stops the page in a browser.
- An old answer in the list that changes by itself.
- `=` that no longer calculates where it did before.

## Approaches

| How a function is used | Good | Bad |
|---|---|---|
| **`abacus-cas` calculates its formula with the values filled in (picked)** | Errors such as a division by zero are found as in any line, and the limits are in one place | A new kind of part in `Typed`, which is a breaking change of the library |
| The app puts the text of the formula into the line | No change of the library | Brackets, angles and places of mistakes go wrong easily |
| Calculate the formula once, with unknown values | Quick | `x/x` would become 1, also at 0 |

| A line that is brought back | Good | Bad |
|---|---|---|
| **Uses today's values (decided)** | The point of changing `a`. A name means one thing at a time | The line can give another answer than before |
| Keeps the old ones, as it does with `ans` | The same answer | `a` has two values at once |

## Defining

```
> a = 5
                               5
> f(x) = a×x^2+1
                        a x²+1
> f(3)+a
                              51
```

- **`=` is written only where it defines something:** in the REPL or mini mode, with the cursor at the end of a line that is
  nothing but a free name, or a free name with names in brackets, such as `f(x, y)`. Everywhere else it calculates, as
  before. Enter always calculates, so `a` and Enter shows the value of `a`.
- **`f(a)` and `=` calculates** if there is a function `f` and each name in the brackets has a value, since that is a use
  and not a definition (call). To define `f` anew, another letter goes in the brackets.
- The on-screen `=` of mini mode always calculates (call).
- **Names** have letters, digits and `_`, and start with a letter. Capitals count: `A` is not `a`.
- **Taken names** cannot be defined: `pi`, `e`, `ans`, all functions of Abacus, and `m1`, `m2` and so on. `e=` shows the
  value of `e`, as now.
- A name means one thing. `f = 3` replaces a function `f`, and a new formula replaces the old one, without a question (call).
- **A variable gets a value, not a formula.** `a = a+1` uses the old `a`. Its value becomes `ans`.
- **A function keeps its formula.** `a` in it is the `a` of the moment when it is used, and so is the unit of angles (call).
  In `f(x)`, `x` is what is in the brackets, also if there is a variable `x`.
- Defining a function shows its tidy formula, with the names in it, and does not change `ans` (call).
- What is wrong is explained, with the cursor there, and nothing is defined:

| Line | Explanation |
|---|---|
| `a = b+1`, `f(x) = b×x`, without a `b` | `b has no value yet` |
| `sin = 3` (pasted), `f(e) = 2`, `E = 5` (`2E3` is a number) | `sin has a meaning already. Choose another name` |
| `f(x) = f(x-1)` | `f cannot use itself` |
| `f(x) = g(x)`, when `g` uses `f` | `f would use itself, through g` |
| `f(x, x) = x` | `x is there twice` |
| `2+3 = 5` | `Only a name can stand before =` |
| `f(x) = ans+x`, `f(x) = m1×x` | `A formula cannot use ans`, `A formula cannot use m1` |
| `a = ` | `Something is missing at the end` |

## Using

- In each mode that shares the line with the REPL: standard, scientific and the converter.
- `f(1, 2)` for a function of one value is a mistake: `f takes 1 value, not 2`. `f` without a bracket too.
- A mistake inside a formula is shown at the place where the function is used: `f(0)` is underlined for `f(x) = 1/x`.
- A formula with a decimal point makes the answer a decimal one, as a number with one does.
- **A formula that uses something deleted** is a mistake when it is used: `f uses g, which is gone`.
- A letter without a value stays a letter, as now: `c+c` is `2c`.

## Bringing a line back

- It uses today's values (decided). If it has a name of the user, its answer is calculated again at once, so that the old
  answer is never shown below the input as if it were today's.
- The pair in the list stays as it was. If the new answer differs, Enter adds a new pair.
- `ans` and `m1` keep the values that they had then, as before.
- A finished line that is calculated again because the number of digits was changed keeps its values.

## Seeing and deleting

```
┌────────────────────────────────────┐
│ ≡  REPL              x=  DEG [mini]│   x= opens the list, and closes it
│ f(x) = a×x^2+1                  🗑 │
│ a = 5                           🗑 │
│────────────────────────────────────│
│ > |                                │
└────────────────────────────────────┘
```

- In the REPL, a button `x=` in the title shows the names in place of the finished lines. It is there only if there are
  names (call). Where history and memory are at the side, "Names" is a third tab. Mini mode has neither (call).
- The newest definition comes first. A click types the name, and for a function its bracket.
- Deleting asks nothing. The line that defined it is still in the history (call).
- Clearing the history deletes no names.
- **Auto-complete** lists names from two letters on, before those of Abacus that match as well: `rate = 0.19`, and
  `area(r)` with its formula as the help.

## How it works

- `abacus-cas`: `parse_with` is told which functions there are and how many values they take. `tidy_using` is given values
  and functions. A function is calculated with what is in its brackets filled in first.
- **Limits:** the nesting of all formulas that are inside each other counts together, and so does the number of parts that are
  calculated. So `f9(x) = f8(x)+f8(x)` and so on ends with "The result is too large", at the same size as a long line.
- `session/names.rs` reads definitions and keeps the names, without egui code. A `Job` takes along only the names that its
  line reaches. The worker calculates, and its outcome says what was defined.
- The history keeps the values of variables in a line, as it does for `ans`. Two equal lines with different answers are two
  entries.
- `ans` is saved on its own, since definitions can push its line out of the history. That is so without a history too
  (decided in the review).
- File version 12, since an older Abacus would lose the names. `saved-11.ron` must still load.

## Order

1. `abacus-cas`: functions of the user. A breaking change, so its next version is 0.2.0.
2. `abacus-app`: names.

## Done when

1. `a = 5`, `f(x) = a×x^2+1` and `f(3)+a` give 51, by keyboard alone and by touch alone, and after a restart too.
2. After `a = 7`, the line `a×2` from before shows 14 in the input and still 10 in the list.
3. All lines of the table above are explained as written there.
4. A chain of 40 functions that each use the one before twice ends at once, also in a browser.
5. All that `=` did before in other modes and lines is unchanged.
6. The owner approves the screenshots and has tried it on a phone.
