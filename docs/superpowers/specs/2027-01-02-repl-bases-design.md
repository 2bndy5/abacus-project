# Number bases in the REPL: design

For people who have a number in hex, octal or binary and want to calculate with it, and for those who go back and forth
between the REPL and programmer mode. This is [issue 77](https://github.com/2bndy5/abacus-project/issues/77), a follow-up of
the [REPL](2026-12-31-repl-design.md).

"Decided" marks the owner's choices, "(call)" those made while writing this.

## Goals

- `hex(FF)`, `bin(0101)` and `oct(17)` are exact whole numbers. `0xFF`, `0b0101` and `0o17` mean the same.
- `1000 to hex` shows an answer in another base.
- The REPL and mini mode list the lines of programmer mode, and choosing one opens it there.

## Not now

- `and`, `or`, `xor`, `not`, shifts and word sizes outside programmer mode. They can be added later without changing this.
- Fractions in other bases, such as `hex(F.8)`, and bases other than 2, 8 and 16.
- `hex(FF)` in programmer mode, which has its own base and the prefixes.
- Lines of the converter in the REPL.

## What must not happen

- A number that is read in another base than the user meant, without a sign of it. Today, `0xFF` is read as `0×FF` and
  gives 0.
- A line of programmer mode that comes back with another answer. `FF+1` is 0 in 8 bits and 256 as an exact number.
- A variable `a` or `f` that changes what `hex(AF)` is, or the other way round.

## Approaches

| Lines of programmer mode in the REPL | Good | Bad |
|---|---|---|
| Show them, and open programmer mode | Least work | No other base can be typed |
| **The same, and exact numbers in other bases (decided)** | Each line keeps one meaning | No word size in the REPL |
| Programmer mode inside the REPL | Its lines can be changed there | Two sets of rules in one list, and names clash with hex digits |

| How a number is typed | Good | Bad |
|---|---|---|
| **`hex(FF)`, and `0xFF` too (decided)** | Reads like the other functions, and prefixes are there for those who know them | `hex(10)` is 16 here, while Python's `hex(10)` is `0xa` |
| Only prefixes | One way | Known to programmers only |
| A base for the whole line | Least to type | `10` means something else from line to line |

| Where it is read | Good | Bad |
|---|---|---|
| **In `abacus-cas`, as a number (picked)** | Right in every mode, and limits and places of mistakes work as for any number | The library gets a little larger |
| The app puts decimal numbers into the line | No change of the library | Places of mistakes go wrong, and each place that reads a line has to do it |

## Typing numbers

```
> hex(FF)+1
                 256
            hex(100)
> 0xFF+1
                 256
               0x100
> 1000 to hex
                1000
            hex(3E8)
```

- They work wherever `abacus-cas` reads a line: the REPL, mini mode, standard and scientific mode, the converter and graphs.
- Digits can be capital or small. `hex`, `bin` and `oct` are small, as all functions are. The prefixes can be capital too.
- **Only digits go in the brackets**, so `a` is ten there, also if there is a variable `a`. Spaces between digits and `_` are
  left out, as in `bin(0101 1010)` (call). A minus sign goes before: `-hex(FF)` is −255.
- A missing bracket at the end is filled in, as for any function.
- `0x`, `0b` and `0o` start a number only if a letter, a digit or `_` follows (call). So `0x+1` in a graph still is
  0 times `x`, plus 1, but `0xy` is a mistake now.
- **Mistakes are explained** at the place where they are:

| Line | What it says |
|---|---|
| `bin(12)`, `0b12` | `2 is not a binary digit` |
| `hex(G)`, `0xG` | `G is not a hex digit` |
| `hex()` | `Digits are missing here` |
| `hex(F.8)`, `0xF.8` | `Only whole numbers can be hex` |
| `hex(ans)`, `hex(rate)`, `hex(1+2)`, `hex(-5)`: a word with other letters, or a calculation | `Only hex digits can stand here. To show an answer in hex, end the line with to hex` |

- `hex(e)` and `hex(add)` are numbers, 14 and 2781, since each letter is a digit. The answer shows that (call).
- **Auto-complete** lists `hex(digits)`, `bin(digits)` and `oct(digits)`, with one line of help each. They go around a selection
  or what follows, as other functions do.
- **`hex`, `bin` and `oct` are taken names** from now on. No released version has names of the user, so this breaks no
  release. Who named something `hex` in a version between releases is told that a part of the file could not be read, and
  the old text is kept.

## Showing an answer in a base

- If a line has a number in another base, a whole answer shows that form below it, as the first such number is written:
  `hex(100)` or `0x100`. It can be typed back (call).
- **`to hex`, `to bin` or `to oct` at the end of a line** asks for that form (decided). It wins over the numbers in the line. The
  form is `hex(3E8)`, or `0x3E8` if the line has a number with a prefix (call).
- The main answer and `ans` stay the ordinary number, so the next line can go on from it. Negative numbers are `−hex(FF)`.
- It works in the REPL, mini mode, standard and scientific mode. The converter shows units instead, and graphs have no
  answer, so `to hex` is a mistake in both (call).
- Right after an answer, `to hex` alone means `ans to hex`. `ans` is put in front when the first letter of a base follows
  `to `, much as programmer mode does for `and` (call). Before that, it could still become `to = 5`.
- `to` stays free as a name. Only `to` and one of the three names at the very end of a line mean this, where `hex` without
  brackets means nothing else.
- A definition cannot end with it: `a = 255 to hex` says `A definition cannot have to hex` (call).
- An answer that is no whole number, or that was rounded, has no such form. Without `to hex`, it is left out. With it, the
  line is a mistake: `Only a whole number can be shown in hex`.
- The form wraps in the list, as long answers do. One of more than 200 characters is left out, and `to bin` says
  `The answer is too long to show in binary` (call).

## Lines of programmer mode

```
│ > 2+3                              │
│                                  5 │
│ HEX 8 BIT UNSIGNED, cut            │
│ > FF+1                             │
│                                  0 │
│────────────────────────────────────│
│ > |                                │
```

- They stand in the list where they were calculated, with the same tag as in the history of the other modes: base, size,
  sign, and `cut` if a step did not fit. The tag stands above the line (call).
- **A click opens the line in programmer mode** (decided), with its base, size and sign. In mini mode, this leaves mini mode
  (call). Its screen-reader name says so.
- Up and Down pass over them, since an arrow key should not change the mode (call).
- The menu has the same items as for other lines. "Copy answer" copies `0x0`, or `12` for a decimal line, and that can be
  pasted into the REPL. The bits of a negative number would be another value there, so `−1` in 8 bits is copied as `-0x1`
  (call).
- **`ans` stays the last answer of the REPL**, since programmer mode has its own (call). Auto-complete shows its value.
- Without a history, only the latest line of the REPL is there, as before.

## How it works

- `abacus-cas`: the lexer reads a whole `hex(FF)` or `0xFF` as one number, so the parser and everything after it stay as they
  are. The three names, with their forms and help, are a new `Radix` beside `Builtin`, since they take no value. The
  existing limit for the digits of a number holds.
- `session/line.rs` splits a line the same way, so that no digit in it is taken for a name or an exponent: `0x1E+3` is 33.
- `to hex` is read by the app, next to definitions, and is not part of the library.
- The second form is made from the line and its answer when it is drawn. Nothing new is saved, and the file stays version 12.
- `Session::pairs` gives the entries of both kinds. Only exact ones can be stepped to.

## Order

1. `abacus-cas`: numbers in other bases. This also fixes `0xFF`.
2. `abacus-app`: `to hex`, the second form, auto-complete, and the lines of programmer mode.

## Done when

1. `hex(FF)+1`, `0xFF+1`, `oct(377)+1` and `bin(1111 1111)+1` give 256, each with its second form, which can be typed back.
2. All lines of the table above are explained as written there, at the right place.
3. After `a = 5`, `hex(a)` is 10 and `a+hex(A)` is 15.
4. Each whole number in a base that is shown and typed back gives the same number, tried with random ones.
5. `FF+1` from programmer mode in 8 bits shows 0 in the REPL, and still does after a click.
6. Graphs, saved files and lines without other bases work as before.
7. The owner approves the screenshots and has tried it on a phone.
