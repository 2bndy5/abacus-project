# Function Help Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `abacus-cas` says which constants and functions there are, how each is written, and what it does in one line.

**Architecture:** The table in `syntax/builtin.rs` already has the name, the number of arguments and a description of each function, but the description only becomes a doc comment. It gets the written forms too, and both become public. The two constants move into a table of the same kind. An entry without its forms or help does not compile.

**Tech Stack:** Rust 2024 without the standard library. No new dependency.

**Spec:** [2026-12-31-repl-design.md](../specs/2026-12-31-repl-design.md), sections "Auto-complete, in the REPL" and "How it works". This is the third of its five pull requests. The list that shows the help is the fourth.

## Global Constraints

- The rules of `AGENTS.md`. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; every public item has a doc comment.
- "The help is part of `abacus-cas`, next to each function, so that no function can be added without it."
- "It stays without the standard library."
- What can be typed, and what it means, does not change. Nothing public is renamed or removed.
- The forms and the help need the feature `help`, which is on by default, so that small devices can leave them out. `ALL` and the names are always there.
- Help is plain English, without Markdown and without a period at the end, and at most 44 characters long. Mini mode is only 300 points wide.
- Only `crates/abacus-cas` and this plan change, so the app gets no changelog entry for something nobody sees yet.
- No pull request unless the owner asks.

## Choices for the owner to check

1. **The texts** in the tables below. They are all that a user will see of this.
2. **`asin(x)` is "Angle with the sine x"**, not "Inverse sine", which some read as 1/sin. The hyperbolic ones stay "Inverse hyperbolic sine", since their result is no angle.
3. **Left out:** `!`, `%` and `√`, which have no name to complete, and `ans`, which belongs to the app. Auto-complete adds `ans` itself.
4. **English only**, as the rest of the app.
5. **The feature `help`** was asked for by the owner. The linker already leaves out help that nobody uses, so it is mainly for whoever wants to be sure.

## Review Focus

1. A form in the help that the parser refuses, such as a wrong name or number of arguments. (Test `every_form_can_be_typed`)
2. A function that accepts one or two arguments, but shows only one form: `log`. (The same test)
3. A help text that says something untrue, such as the sign of `mod`. (Test `help_tells_the_truth`)
4. A new function that is missing in the README. (Test `the_readme_lists_all_names`)
5. A build without the feature `help`, or for a Raspberry Pi Pico, that breaks. (Step 5)

## Files

```
crates/abacus-cas/src/syntax/builtin.rs   both tables, and what is public about them
crates/abacus-cas/Cargo.toml              the feature `help`
crates/abacus-cas/tests/names.rs          new
crates/abacus-cas/README.md               how to list the names
```

---

### Task 1: Names, forms and help

**Interfaces:**
- Consumes: `Builtin::name()`, `Constant::name()`, `Builtin::arguments()` (stays private), `parse`, all as they are.
- Produces, for auto-complete:

```rust
impl Constant {
    /// All constants.
    pub const ALL: &'static [Self];
    /// What it is, in one short line.
    #[cfg(feature = "help")]
    pub fn help(self) -> &'static str;
}

impl Builtin {
    /// All functions, related ones next to each other.
    pub const ALL: &'static [Self];
    /// The ways to write it, such as `log(x)` and `log(x, b)`.
    #[cfg(feature = "help")]
    pub fn forms(self) -> &'static [&'static str];
    /// What it does, in one short line.
    #[cfg(feature = "help")]
    pub fn help(self) -> &'static str;
}
```

The texts. The order is that of `ALL`, which is the order of today.

| Constant | Help |
|---|---|
| `pi` | Circumference of a circle with diameter 1 |
| `e` | Base of the natural logarithm |

| Forms | Help |
|---|---|
| `sqrt(x)` | Square root |
| `cbrt(x)` | Cube root |
| `root(x, n)` | The nth root of x |
| `abs(x)` | Absolute value, without the sign |
| `sign(x)` | -1, 0 or 1, for the sign of x |
| `floor(x)` | Rounds down |
| `ceil(x)` | Rounds up |
| `mod(a, b)` | Remainder of a/b, with the sign of b |
| `gcd(a, b)` | Greatest common divisor |
| `lcm(a, b)` | Least common multiple |
| `exp(x)` | e to the power of x |
| `ln(x)` | Natural logarithm, base e |
| `log(x)`, `log(x, b)` | Logarithm, base 10 or base b |
| `sin(x)`, `cos(x)`, `tan(x)` | Sine of an angle; Cosine of an angle; Tangent of an angle |
| `sec(x)`, `csc(x)`, `cot(x)` | Secant, 1/cos(x); Cosecant, 1/sin(x); Cotangent, 1/tan(x) |
| `asin(x)`, `acos(x)`, `atan(x)` | Angle with the sine x; Angle with the cosine x; Angle with the tangent x |
| `sinh(x)`, `cosh(x)`, `tanh(x)` | Hyperbolic sine; Hyperbolic cosine; Hyperbolic tangent |
| `asinh(x)`, `acosh(x)`, `atanh(x)` | Inverse hyperbolic sine; Inverse hyperbolic cosine; Inverse hyperbolic tangent |

- [ ] **Step 1: Write the failing tests** in `tests/names.rs`.
  - `every_form_can_be_typed`: for each of `Builtin::ALL`, `forms()` is not empty, and `parse` of each form gives `TypedView::Call(function, args)` with that function. Its counts of arguments are exactly those that `parse` accepts when `name(1)`, `name(1,1)` and `name(1,1,1)` are tried. Each of `Constant::ALL` parses from its name to that constant.
  - `every_name_has_a_short_help`: for all of both, `help()` is not empty, has at most 44 characters, no backtick, and does not end in a period. No name is there twice, and there are 28 functions and 2 constants.
  - `help_tells_the_truth`: with `parse` and `tidy`, `mod(-7,3)` is `2`, `mod(7,-3)` is `-2`, `sign(-3)` is `-1`, `sign(0)` is `0`, `floor(-2.5)` is `-3`, `ceil(-2.5)` is `-2`, `root(-8,3)` is `-2`, `log(1000)` is `3`, `log(8,2)` is `3`, and `asin(1)` is `pi/2`. For x = 1, `sec(x)-1/cos(x)`, `csc(x)-1/sin(x)` and `cot(x)-1/tan(x)` are 0 by `approx`.
  - `the_readme_lists_all_names`: the list after "Functions:" in `include_str!("../README.md")` has every function, as a whole word.

- [ ] **Step 2: Run them.** `cargo test -p abacus-cas --test names`. Expected: it does not compile, since `ALL`, `forms` and `help` are missing.

- [ ] **Step 3: Implement** in `builtin.rs`. A line of the table becomes `Log "log" 1..=2 ["log(x)", "log(x, b)"] "Logarithm, base 10 or base b",`. The doc comment of each variant is its help with a period: `#[doc = concat!($help, ".")]`. A macro `constants!` of the same kind makes `Constant`, its `ALL`, `name`, `from_name` and `help`, and keeps its derives, with `PartialOrd` and `Ord`, and the order `Pi`, `E`.

- [ ] **Step 4: Run all tests of the crate.** `cargo test -p abacus-cas`. Expected: PASS, with no changed test in another file.

- [ ] **Step 5: README.** In "The input language", after the list of functions, a sentence about `ALL`, `forms` and `help`. In "Small devices", the feature `help`. The example belongs to the doc comment of `forms`, since the README is tested without the feature too:

```rust
use abacus_cas::Builtin;

let log = Builtin::ALL.iter().find(|function| function.name() == "log");
let log = log.map(|function| (function.forms(), function.help()));
assert_eq!(log, Some((&["log(x)", "log(x, b)"][..], "Logarithm, base 10 or base b")));
```

  Then run the checks. Expected: all pass.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --no-fail-fast -- --color=always --skip pictures
cargo clippy -p abacus-cas --all-targets --no-default-features -- -D warnings
cargo test -p abacus-cas --no-default-features
cargo build --workspace --exclude abacus-app --exclude icon-builder --no-default-features --target thumbv6m-none-eabi
```

- [ ] **Step 6: Commit:** `feat(abacus-cas): list all constants and functions with a line of help`
