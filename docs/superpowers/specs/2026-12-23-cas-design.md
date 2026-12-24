# Abacus CAS: design

Status: approved. Date: 2026-12-23.

"Decided" marks what the project owner chose. "Call" marks a choice made in this document that they
can overturn. Anything under "Left to the builder" is open.

## Intent

Abacus is a calculator in the spirit of Windows Calculator, built in Rust. Earlier attempts (Bevy,
Slint, Flutter) proved the look but not a lasting foundation, so everything starts fresh (decided).
This document covers the first piece only: the math engine every calculator mode will share.

Later pieces, each with its own design, in order: icon font, app with standard and scientific modes,
programmer mode and unit conversion, graphing, TI-89 emulator.

## Goals

- Exact arithmetic: `0.1 + 0.2` is `3/10`, `sin(pi/6) + 1/3` is `5/6`.
- Automatic tidying, simplification on request, and derivatives (decided).
- Decimal results to any requested precision, and a separate fast path for graphs.
- Errors that name the problem and point at the characters that caused it.
- Runs without the Rust standard library (decided: "no-std if possible").

## Non-goals for this version

Solving, factoring, integrals, limits, complex numbers, matrices, units, equations and user-defined
functions. The design leaves room for them but builds none of them. No GUI and no command-line tool.

## Anti-goals

- A wrong answer presented as exact. Leaving something unsimplified is always better.
- Any input that panics, hangs or exhausts memory.
- Calculator-button behavior in the engine. Left-to-right entry, the `%` key, memory and history
  belong to the app.

## Constraints

- License: GPL-3.0-or-later. (GPL decided; "3.0-or-later" is a call, matching `ti-emu-rs`.)
- No code is carried over from the earlier attempts (decided).
- `#![no_std]` plus `alloc`. A memory allocator is required; expression trees and big numbers grow.
- Must run on the Raspberry Pi Pico (Cortex-M0+, 264 KB RAM, 2 MB flash) and Pico 2 (decided).
- Dependencies must be GPL-compatible, no-std, and few.

## Approaches

| Approach | Gains | Costs |
|---|---|---|
| **Two forms (picked)** | Same math has the same shape; compact derivatives; easier solving later; original input kept | Two types, a conversion step, and tidying rules that must be right from the start |
| One tree, simplified on request | Least code at first | Derivatives balloon; every feature handles `x+x`, `2x` and `x*2` separately |
| Rule search (e-graphs) | Finds simplifications fixed rules miss | Unpredictable time and memory |

The owner picked two forms. A rule search could still be added behind `simplify` later.

## Shape

A Cargo workspace (edition 2024) with one member for now, `crates/abacus-cas`.

```
text --parse--> Typed --tidy(settings)--> Expr --+-- simplify / expand / diff --> Expr
                 |                               +-- approx(digits, values) ----> decimal
                 +-- spans for errors            +-- compile(variable) ---------> fast f64 function
                                                 +-- print ---------------------> text
```

- **Typed**: what was entered. Mirrors the input, including redundant parentheses, and each node knows
  its byte range in the source. Never rewritten.
- **Expr**: the tidy form. Can only be made through tidying constructors, so an untidy `Expr` cannot
  exist. Immutable and cheap to clone.

Sketch of the public surface (names may change; the split may not):

```rust
let settings = Settings::default();
let limits = &settings.limits;
let typed = parse("sin(pi/6) + 1/3", limits)?;
let expr  = typed.tidy(&settings)?;                  // 5/6
let slope = expr.diff("x", limits)?;
let text  = expr.approx(32, &[], limits)?.to_string(); // 0.83333333333333333333333333333333
let graph = expr.compile("x")?;                      // graph.at(1.5) -> f64
```

`Settings` holds the angle unit and the limits described below.

## The `sync` feature

A Cargo feature, on by default (call):

| `sync` | Shared nodes use | Expressions can move between threads | Works on |
|---|---|---|---|
| on | `Arc` | yes | Desktop, web, Android, Pico 2 |
| off | `Rc` | no | Everything, including the Pico's Cortex-M0+ |

- The choice lives behind one private type alias. No `Rc` or `Arc` appears in the public API, and
  results are identical either way.
- The feature only ever adds abilities, so it is safe when several crates in a build ask for
  different settings.
- Turning it on for a chip without atomic pointers stops the build with a message saying to use
  `default-features = false`.

## Input language

- Numbers: `12`, `.5`, `5.`, `1.5e-3`. The decimal separator is always `.`. A typed decimal is an exact
  fraction. `Typed` can report whether the input contained a decimal, so the app can choose to show a
  decimal answer.
- `2e3` and `2e-3` are numbers; `2e` alone is 2 times the constant `e`.
- Operators: `+ - * / ^` and postfix `!`. Also accepted: `×`, `·`, `÷`, `−`, `√`, `π`.
- `√` applies to the next number, name, call or parenthesized group: `√2x` is `(√2)x`.
- Precedence, loosest first: add and subtract; multiply and divide; unary minus; power; factorial.
  Power groups to the right. `-x^2` is `-(x^2)`. `2^-3` is allowed.
- Multiplication may be implied: `2x`, `2(x+1)`, `(a)(b)`, `x y`. It has the same precedence as `*`, so
  `1/2x` is `(1/2)x`, as on a TI-89.
- Names are a letter followed by letters, digits or `_`, and are case-sensitive. `xy` is one variable.
- A name directly before `(` is a function call. An unknown function is an error that suggests `*`;
  `x(y+1)` is therefore an error, which keeps room for user-defined functions.

Functions: `sqrt cbrt root(x,n) abs sign floor ceil mod gcd lcm exp ln log(x) log(x,base) sin cos tan sec
csc cot asin acos atan sinh cosh tanh asinh acosh atanh`. Constants: `pi`, `e`.

- `log(x)` is base 10; `ln` is natural.
- `mod(a,b)` takes the sign of `b`; `mod(a,0)` is an error. `root(x,n)` needs a non-zero integer `n`.
- Bars such as `|x|` are not accepted; use `abs(x)`.
- `gcd`, `lcm` and `!` need integers; `!` also needs a non-negative one. With a variable inside they
  stay unevaluated.

## Tidying rules

**The invariant:** wherever the original expression has a real value, the tidy one has the same value.
Tidying may make an expression defined in more places (`x/x` becomes `1`), but may never change a
value. Every rule must satisfy this; a rule that cannot is not automatic.

Tidying always:

- reduces fractions and evaluates exact arithmetic;
- flattens and orders sums and products, and gathers like terms and like powers: `x+2+x` is `2x+2`,
  `x*x^2` is `x^3`;
- applies identities: `x+0`, `x*1`, `x*0`, `x^1`, `x^0`;
- multiplies a fraction or integer into a sum when nothing else is in the product (`2(x+1)` is `2x+2`),
  but never expands products or powers of sums;
- pulls perfect powers out of roots (`√8` is `2√2`) and clears a single root from a denominator
  (`1/√2` is `√2/2`);
- turns `√(x^2)` into `abs(x)`, never `x`;
- evaluates trig exactly at multiples of pi/6 and pi/4, and the matching inverse values;
- applies `sin(-x) = -sin(x)`, `cos(-x) = cos(x)` and similar for other odd and even functions;
- evaluates `ln(1)`, `ln(e^x)`, `e^(ln(x))` and exact logs such as `log(1000)`.

Real numbers only (call):

- `sqrt(-1)`, `ln(0)`, `asin(2)`, `1/0` and `0^0` are errors.
- A negative number to a fraction with an odd denominator uses the real root: `(-8)^(1/3)` is `-2`.
- A subexpression that is an error makes the whole expression an error, even when multiplied by zero.

**Angles.** `Expr` is always in radians. The unit (degrees, radians or gradians) is applied during
tidying: in degrees `sin(30)` is `1/2` and `asin(1/2)` is `30`. The derivative of a degree-mode
`sin(x)` is therefore `(pi/180) * cos(pi*x/180)`, which is mathematically right. Results print in this
radian form.

**Equality.** Two `Expr` values are equal when their tidy forms match. Unequal does not prove two
expressions are mathematically different; the documentation must say so.

## Operations on request

- **expand**: multiplies out products and integer powers of sums.
- **simplify**: tries `sin^2 + cos^2 = 1`, combining fractions over a common denominator, cancelling
  common polynomial factors in one variable (`(x^2-1)/(x-1)` is `x+1`), and expanding then regathering.
  It returns the smallest result by node count, or the input when nothing is smaller. It does not
  promise the simplest possible form.
- **diff**: derivative with respect to one variable; other variables are constants. `abs(x)` gives
  `x/abs(x)`, which stays undefined at 0. `floor`, `ceil`, `sign`, `mod`, `gcd`, `lcm` and `!` give a "not
  differentiable" error when they contain the variable, and 0 otherwise.
- **print**: one-line text that parses back to an equal `Expr` in radian mode, with polynomials in
  descending powers. A read-only view of both trees lets the app draw stacked fractions and roots.

## Decimal results

**Precise (`approx`).** Uses `dashu` decimal floats. The caller gives the number of significant digits
and values for variables; the result is correctly rounded in ordinary cases, tested against
independent references. It works with guard digits. When subtraction cancels them it retries with
more, up to four times the requested digits. A result still indistinguishable from zero is reported as
0, and dividing by it is an error.

**Fast (`compile`).** Turns an expression in one variable into an `f64` function using `libm`. It does
not allocate per call and returns NaN where the expression is undefined. This exists because the
precise path takes roughly 0.1 to 0.6 ms per function call at 34 to 50 digits, far too slow for
redrawing a graph of a thousand points.

## Limits

Two presets, both adjustable through `Settings`. The small values are starting points to tune on a
real board:

| Limit | Default | Small (Pico) | Reason |
|---|---|---|---|
| Digits in an exact integer | 10,000 | 1,000 | Default is about the range of Windows Calculator; allows `3248!` |
| Nesting depth | 128 | 32 | Protects small stacks |
| Nodes in one expression | 20,000 | 1,000 | Bounds memory and time |
| Decimal exponent | ±10,000 | ±1,000 | Keeps `e^(10^30)` and trig of huge values from running away |
| Requested decimal digits | 1,000 | 50 | Bounds time |
| Largest factor tried in a root | 1,000,000 | 1,000 | Bounds time |

On a microcontroller the firmware supplies the allocator, and running out of memory is its to handle.
The limits make that unlikely, not impossible.

Every operation that can grow or run long takes these limits. A decimal beyond the exponent limit is
"too large"; one too close to zero becomes 0.

Size is estimated before computing, so `9^9^9^9` returns "too large" at once. `expand` returns "too
large" when it hits a limit; `simplify` returns its best result so far. Exact root extraction
leaves the root as it is when the factor limit is reached.

## Errors

One error type with a kind, a readable message, and a source range when the input text is known.
Kinds: syntax, unknown function, wrong number of arguments, undefined result (with the reason), missing
variable value, not differentiable, too large. Errors from later operations on an `Expr` have no range.

`dashu` panics on invalid input such as `ln(-1)`. The engine must check every domain before calling it,
behind one internal number module so the rest of the crate never touches `dashu` directly.

## Dependencies

- `dashu-int`, `dashu-ratio`, `dashu-float` (0.6, MIT or Apache-2.0): exact and decimal numbers.
- `libm` (MIT): the fast path.

Checked on 2026-12-23: the three `dashu` crates compile inside a no-std library with default features
off. They also compile for the Pico (`thumbv6m-none-eabi`) and Pico 2 (`thumbv8m.main-none-eabihf`),
where a test program using fractions and nine decimal functions took about 130 KB and 123 KB of flash.
It was not run on a board, so speed and RAM use there are unknown.

## Quality bar

- Test-first. `unsafe` is forbidden; `unwrap`, `expect` and `panic` are denied outside tests; every
  public item is documented.
- Generated tests check these rules on random expressions:
  - tidying preserves values wherever the original is defined;
  - tidying twice changes nothing;
  - printing then parsing gives an equal expression;
  - derivatives agree with numeric slopes;
  - the fast and precise paths agree;
  - random text never panics.
- Continuous integration runs formatting and lints, runs the tests with `sync` on and off, and builds
  for `wasm32-unknown-unknown`, the Pico 2 (`sync` on) and the Pico (`sync` off).

## Done means

1. Every example in this document is a passing test.
2. The generated tests pass.
3. The wasm, Pico and Pico 2 builds pass.
4. `9^9^9^9`, 10,000 opening parentheses and `(x+1)^100000` with `expand` each return an error in
   under 100 ms on a desktop.
5. A thousand points of `sin(x)/x + x^2` evaluate in under 1 ms on the fast path.

## Left to the builder

Internal module layout, parsing technique, the internal ordering of terms, how the fast function is
represented, test tooling, guard-digit counts, and exact names. The `egui-spike` folder stays out of
version control and is only a visual reference.
