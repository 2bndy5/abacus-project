# Programmer mode: design

For people who work with registers, masks and addresses. It shows a value in four bases at once,
calculates as a chip does, and never hides that something was cut off.

"(call)" marks a choice made while writing this, not by the owner.

## Goals

- Whole-number arithmetic in words of 8, 16, 32 and 64 bits, signed or unsigned.
- A result that does not fit is wrapped, and the window says so, with the true value.
- Hex, decimal, octal and binary side by side, and bits that can be flipped.
- The same editable line, history, memory and look as the other modes.

## Not now

- Unit conversion. It is the next project, with its own design.
- Words over 64 bits, floating-point bit patterns, byte-order swaps, bit counts.

## What must not happen

- A wrapped, cut or misread number that looks like an ordinary answer.
- Changes to what the standard and scientific modes calculate.

## Approaches

| How to calculate | Good | Bad |
|---|---|---|
| **Own small crate (picked)** | Wraps at every step; can be compared with Rust's integers; the CAS stays purely mathematical | Repeats a little parsing |
| Extend the CAS | One language for all modes | Every simplification rule would have to respect wrapping |
| Wrap at the end | Least work | `(200+100)>>1` in 8 bits gives 150, a chip gives 22 |

| When a result does not fit | Good | Bad |
|---|---|---|
| **Wrap and say so (picked)** | Matches a chip and hides nothing | Takes a little room |
| Wrap silently | Closest to Windows | Looks like a wrong sum |
| No word size | Always the exact sum | NOT, rotation and negative hex need a width |

## The window

```
┌──────────────────────────────┐
│ ≡  Programmer    [pin]  [⟲]  │
│                (200+100)>>1| │   the line
│                          22  │   the answer, in the chosen base
│   200+100 = 300, cut to 44   │   notes
│ ▌HEX  16                     │
│  DEC  22                     │   all bases; the chosen one is marked
│  OCT  26                     │
│  BIN  0001 0110              │
│ [keys|bits] 8 BIT  UNSIGNED  MS  M⌄ │
│  Bitwise⌄        Shift⌄      │
│ [ keypad, or the bits ]      │
└──────────────────────────────┘
```

Keypad, as in Windows:

```
A    <<   >>   C    ⌫
B    (    )    %    ÷
C    7    8    9    ×
D    4    5    6    −
E    1    2    3    +
F    ±    0    .    =
```

- The clear key's screen-reader name tells it apart from the digit `C`.
- Digits that the base lacks are dimmed, and so is `.`: this mode has whole numbers only.
- Clicking a base chooses it. The size key goes 64, 32, 16, 8. Another key switches signed and unsigned.
  At first it is decimal, 64 bits, signed, as in Windows.
- Bitwise opens AND, OR, XOR, NOT, NAND and NOR. Shift opens rotate left, rotate right and logical shift
  right (call).
- The bits replace the keypad when wanted: 64 cells in groups of four, with their numbers. Those beyond the
  word size are dimmed. Flipping one writes the new value as a new line, in the chosen base (call).
- If a wide binary number does not fit in one row, it takes two.

## The line

- Numbers are read in the chosen base. `0x`, `0o` and `0b` name another base. `_` may separate digits.
- In HEX, `0b10` could be binary or a hex number with a zero in front. It is refused with an explanation,
  since a guess could be wrong without notice (call).
- Choosing another base rewrites the numbers in the line, so its value stays. Numbers with a prefix stay.
- Keys and symbols: `&` is written as `and`, `|` as `or`, `^` as `xor`, `~` as `not`. In this mode `^` is
  never a power, and the word makes that visible. `nand`, `nor`, `rol`, `ror`, `<<`, `>>` and `>>>` can be
  typed too.
- What comes first, as in Rust: signs and `not`; `× ÷ %`; `+ −`; shifts and rotations; `and`, `nand`; `xor`;
  `or`, `nor`. (call for `nand`, `nor` and rotations)
- After `=`, an operator continues from `ans`, as in the other modes.

## What it calculates

- Every step is cut to the word size before the next. Notes name each step that did not fit, with its true
  value: `200+100 = 300, cut to 44`. The first is shown, with the number of others.
- In unsigned words `3−5` wraps too: `3−5 = −2, cut to 254` in 8 bits.
- `÷` gives a whole number, rounded towards zero. A remainder is noted: `7÷2 leaves 1`. `%` gives the
  remainder, with the sign of the first number, as in C and Rust. Overflow is noted before remainders.
- Hex, octal and binary numbers are bit patterns: `0xFF` is −1 in signed 8 bits. Decimal numbers are values:
  `255` does not fit in signed 8 bits and is a mistake. `−128` does fit.
- `>>` keeps the sign of signed numbers. `>>>` always fills with zeros. A shift by the word size or more
  leaves only the filling. Shifting by a negative number is a mistake. Rotation counts go around.
  Bits that a shift pushes out are not noted, since that is its purpose (call).
- Dividing by zero is a mistake, explained like the others.
- Changing size or sign calculates the line again. `ans` and memory keep their number; if it does not fit
  the new size, it is cut and noted (call).

## Shared with the other modes

- Standard and scientific keep sharing their line. Programmer mode has its own line, `ans` and memory,
  because `10` means something else in hex.
- History is one list. Each entry keeps its mode, base, size and sign. Choosing one brings all of that back.
- Copying gives the answer in the chosen base, with its prefix unless it is decimal, so it can go straight
  into code. Pasting works the other way.
- Keep on top still shows the small standard keypad.
- Mode, base, size, sign and memory are saved. Files saved by the present version still load with everything
  in them.

## Keyboard

Alt+4 opens this mode; Alt+3 stays free for graphing. As in Windows, F5 to F8 choose HEX, DEC, OCT and BIN,
and F12, F2, F3 and F4 choose 64, 32, 16 and 8 bits. These keys mean angle units only in scientific mode.
The other shortcuts stay.

## How it works

- `abacus-words`: new crate, no-std with `alloc`, no dependencies, no unsafe code. It takes a line, base,
  size, sign and known values, and returns the word and its notes, or a mistake with its place in the line. It
  also writes a word in any base and rewrites a line for another one.
- True values fit in a sign and 128 bits, since each step starts from two 64-bit words.
- `abacus`: `session` gets a part for this mode without egui. Calculation takes microseconds, so it needs no
  worker thread. New files draw the bases, the bits and the keypad.
- `abacus-icons`: icons for the keypad and bits switch. Operators are text.

## Checks

- Random lines are compared with Rust's own wrapping operations in all eight kinds of words, and the noted
  true values with 128-bit arithmetic.
- Writing a word in any base and reading it back gives the same word. Rewriting a line for another base
  keeps its value.
- Window tests for every key, flipping bits, all bases, notes, the refused `0b` in HEX, and a history entry
  that switches modes. Pictures in light and dark, also at the smallest window size with 64 bits in binary.
- A file saved by the present version loads.
- Builds for Windows, Linux, the web and both Picos (`abacus-words`).

## Done when

1. `(200+100)>>1` in 8 unsigned bits shows 22 and names the step that was cut.
2. Everything works with the mouse alone and with the keyboard alone.
3. The owner approves the screenshots.
