# Number Bases in the REPL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `hex(FF)`, `0xFF` and the like are exact numbers, `1000 to hex` shows an answer in another base, and the REPL lists the lines of programmer mode.

**Architecture:** The lexer of `abacus-cas` reads a number in another base as one token, so the parser and the math after it stay. The app splits lines the same way, reads `to hex` in the new `session/bases.rs`, and makes the second form from line and answer when it is drawn. `Session::pairs` gives entries of both kinds.

**Tech Stack:** Rust 2024, `egui` 0.38, `egui_kittest`, `proptest`. No new dependency.

**Spec:** [2027-01-02-repl-bases-design.md](../specs/2027-01-02-repl-bases-design.md)

## Global Constraints

- The rules of `AGENTS.md`. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; every public item has a doc comment; comments are short and say why.
- `abacus-cas` stays without the standard library and without a new dependency.
- "An answer is never wrong without a sign of it", and no input crashes or hangs the app.
- The explanations are those of the table in the spec, word for word.
- The main answer and `ans` stay the ordinary number.
- Nothing new is saved: `VERSION` stays 12, and `saved-1.ron` to `saved-12.ron` still load.
- The look is Fluent, made of the parts that the list has already.
- Nobody edits a `CHANGELOG.md` or a version by hand.
- No pull request unless the owner asks. If there is one, fixes are pushed in batches.
- "The checks" are: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings`, `cargo test --no-fail-fast`. For `abacus-cas` also `cargo build --workspace --exclude abacus-app --exclude icon-builder --no-default-features --target thumbv6m-none-eabi`.
- `window`, `ti_window` and `hp_window` measure time, so they never run beside another suite.
- Before Task 3, run `cargo test -p abacus-app --test window pictures` and note which pictures fail already. Never renew those.

## Pull requests

| | Branch | Title | Tasks |
|---|---|---|---|
| 1 | `claude/cas-bases` | `feat(abacus-cas): read hex, octal and binary numbers` | 1 and 2 |
| 2 | `claude/repl-bases` | `feat(abacus-app): use number bases in the REPL` | 3 to 7 |

The documents are on `claude/repl-bases`. The second branch contains the first until that is merged.

## Review Focus

1. **Exponents and signs next to hex.** `0x1E+3` is 33 and `hex(1E)-3` is 27, also when typed key by key, where `E` and `-` look like an exponent. `0xE` is no decimal number, so its answer is not shown as one. (Tasks 1 and 3)
2. **Names inside the brackets.** With `a = 5` and a function `f`, `hex(AF)`, `hex(a)` and `g(x) = hex(a)+x` use neither, and deleting `a` does not break them. (Task 3)
3. **Unfinished lines.** `hex(`, `hex(F`, `0x`, `1000 to`, `1000 to h` while typing: no crash, no wrong preview, and `)` can still be typed. (Tasks 3 and 4)
4. **Huge answers.** `2^30000 to bin` and a history full of them: the form is refused before its digits are made, and the list stays quick. (Tasks 2 and 5)
5. **Places in a mixed list.** Up, Down, Delete and a full history when lines of programmer mode stand between the others. (Task 6)

## Files

| File | |
|---|---|
| `crates/abacus-cas/src/syntax/radix.rs` (new) | `Radix`, and reading a number in a base |
| `crates/abacus-cas/src/syntax/{lexer,parser,mod}.rs`, `src/{lib,error}.rs` | The tokens and the mistakes |
| `crates/abacus-cas/src/number/rational.rs` | From digits, and to digits |
| `crates/abacus/src/session/bases.rs` (new) | `to hex`, and the second form |
| `crates/abacus/src/session/{line,names,answer,complete,mod}.rs` | Splitting, explaining, suggestions, pairs |
| `crates/abacus/src/ui/{display,repl,mod}.rs` | The second form, and lines of programmer mode |
| `crates/abacus/tests/bases.rs` (new) | The session, as in `tests/names.rs` |

---

### Task 1: The library reads numbers in other bases

**Files:**
- Create: `crates/abacus-cas/src/syntax/radix.rs`
- Modify: `crates/abacus-cas/src/syntax/{lexer,parser,mod}.rs`, `src/{lib,error}.rs`, `src/number/rational.rs`
- Test: `crates/abacus-cas/tests/syntax.rs`

**Interfaces:**
- Produces, all public:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radix { Hex, Binary, Octal }
impl Radix {
    pub const ALL: &'static [Self];
    pub fn value(self) -> u32;              // 16, 2, 8
    pub fn name(self) -> &'static str;      // "hex", "bin", "oct"
    pub fn prefix(self) -> &'static str;    // "0x", "0b", "0o"
    pub fn form(self) -> &'static str;      // "hex(digits)", …
    pub fn help(self) -> &'static str;      // "Whole number from hex digits", "… from binary digits", "… from octal digits"
    pub fn adjective(self) -> &'static str; // "hex", "binary", "octal"
}
// New kinds of ErrorKind:
WrongDigit { digit: char, radix: Radix }    // "`2` is not a binary digit"
NotWhole(Radix)                             // "only whole numbers can be hex"
NeedsDigits(Radix)                          // "`hex` takes hex digits, not a calculation"
```

- [ ] **Step 1: Write the failing tests** in `tests/syntax.rs`

```rust
#[test]
fn numbers_in_other_bases_are_exact() {
    for (text, value) in [
        ("hex(FF)", "255"), ("hex(ff)+1", "256"), ("hex (FF)", "255"), ("bin(0101)", "5"),
        ("bin(0101 1010)", "90"), ("oct(17)", "15"), ("0xFf", "255"), ("0XFF", "255"),
        ("0b0101", "5"), ("0o17", "15"), ("0xFF_FF", "65535"),
        // An `E` is a digit here.
        ("0x1E+3", "33"), ("hex(1E)-3", "27"), ("0b1e5+0", "error"),
        ("-hex(FF)", "-255"), ("2hex(FF)", "510"), ("hex(2)hex(3)", "6"), ("hex(2)3", "6"),
        ("(2)0x10", "32"), ("0x10^2", "256"), ("bin(101)!", "120"), ("hex(e)", "14"), ("hex(add)", "2781"),
        ("0x+1", "1"), // 0 times `x`, as in a graph
    ] { /* "error" expects Err; the others compare `tidy(..).to_string()` */ }
    assert!(!parse("0xE", &Limits::DEFAULT).unwrap().has_decimal());
}

#[test]
fn mistakes_in_other_bases_have_a_place() {
    use ErrorKind::*;
    for (text, kind, span) in [
        ("1+bin(12)", WrongDigit { digit: '2', radix: Radix::Binary }, 7..8),
        ("0b12", WrongDigit { digit: '2', radix: Radix::Binary }, 3..4),
        ("hex(G)", WrongDigit { digit: 'G', radix: Radix::Hex }, 4..5),
        ("0xG", WrongDigit { digit: 'G', radix: Radix::Hex }, 2..3),
        ("0xy", WrongDigit { digit: 'y', radix: Radix::Hex }, 2..3),
        ("hex()", Syntax("digits are missing"), 4..4),
        ("hex( )", Syntax("digits are missing"), 4..5),
        ("hex(_)", Syntax("digits are missing"), 4..5),
        ("hex(F.8)", NotWhole(Radix::Hex), 4..7),
        ("0xF.8", NotWhole(Radix::Hex), 0..5),
        ("hex(ans)", NeedsDigits(Radix::Hex), 4..7),
        ("hex(1+2)", NeedsDigits(Radix::Hex), 4..7),
        ("hex(sin(3))+1", NeedsDigits(Radix::Hex), 4..10),
        ("hex(-5)", NeedsDigits(Radix::Hex), 4..6),
        ("hex", MissingParentheses("hex"), 0..3),
        ("hex(FF", Syntax("expected `)`"), 6..6),
        ("2 0xFF", Syntax("two numbers in a row need an operator"), 2..6),
    ] { /* compare kind and span of the error of `parse` */ }
}
```

Also: a number of 20,000 `F` is `TooLarge` with `Limits::DEFAULT`, while `bin( )` with 20,000 `1` is fine, since that number has about 6,000 decimal digits.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-cas --test syntax bases`
Expected: FAIL, no `Radix` in `abacus_cas`

- [ ] **Step 3: Implement**

- `lexer::next`: `0x`, `0b` or `0o` (either case) followed by an ASCII letter, digit or `_` is a `Token::Number` up to the end of the letters, digits and `_`, plus `.` and what follows, so that the `NotWhole` has its place. A name of a `Radix`, maybe spaces, and `(` is a new `Token::Digits` up to the matching `)`.
- In the parser, `Token::Digits` starts a value like `Token::Number`, but multiplies like `Token::Name`, so that `2hex(FF)` is a product. Neither sets `decimal` for its `e`.
- What is in the brackets is checked in this order: nothing but spaces and `_` → digits are missing; letters, digits, `_`, spaces and `.` only, with a `.` → `NotWhole`; any other sign → `NeedsDigits`; two or more letters without a digit, one of them wrong → `NeedsDigits`; else the first wrong one → `WrongDigit`.
- `Rational::from_digits(digits: &str, radix: Radix, limits: &Limits) -> Result<Self, Error>`, `pub(crate)`, refuses too many digits before it reads them, as `from_decimal_text` does.
- `name()` in the parser gives `MissingParentheses` for a `Radix` without a bracket. A function that `parse_with` is told about cannot replace them.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p abacus-cas`
Expected: PASS, with all older tests unchanged

- [ ] **Step 5: Commit**

```bash
git add crates/abacus-cas && git commit -m "feat(abacus-cas): read hex, octal and binary numbers"
```

### Task 2: The library writes them

**Files:**
- Modify: `crates/abacus-cas/src/number/rational.rs`, `crates/abacus-cas/README.md`
- Test: `crates/abacus-cas/tests/properties.rs`, `crates/abacus-cas/src/number/rational_tests.rs`

**Interfaces:**
- Consumes: `Radix`, `Rational::from_digits`
- Produces: `pub fn digits_in(&self, radix: Radix, longest: usize) -> Option<String>` on `Rational`: capital digits without a prefix, `-` in front if negative, `None` if it is not whole or has more than `longest` digits

- [ ] **Step 1: Write the failing tests**

```rust
// rational_tests.rs
assert_eq!(number("1000").digits_in(Radix::Hex, 200).as_deref(), Some("3E8"));
assert_eq!(number("-255").digits_in(Radix::Hex, 200).as_deref(), Some("-FF"));
assert_eq!(number("0").digits_in(Radix::Binary, 200).as_deref(), Some("0"));
assert_eq!(number("1/2").digits_in(Radix::Hex, 200), None);
assert_eq!(number("15").digits_in(Radix::Binary, 4).as_deref(), Some("1111"));
assert_eq!(number("16").digits_in(Radix::Binary, 4), None);

// properties.rs: for any i128 and each radix, `name(digits)` and `prefix` + digits both parse to the same number
fn digits_can_be_typed_back(value in any::<i128>()) { /* … */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-cas digits`
Expected: FAIL, no method `digits_in`

- [ ] **Step 3: Implement** `digits_in`. It compares the bits of the number with `longest` before it makes any digits.

- [ ] **Step 4: README**, "The input language": one point each for `hex(FF)`, the prefixes, and `Radix::ALL`.

- [ ] **Step 5: Run the checks**, with the build for `thumbv6m-none-eabi`

Expected: all pass

- [ ] **Step 6: Commit**

```bash
git add crates/abacus-cas && git commit -m "feat(abacus-cas): write whole numbers in other bases"
```

### Task 3: The app types them

**Files:**
- Create: `crates/abacus/tests/bases.rs`, with the `Keys` helper of `tests/names.rs`
- Modify: `crates/abacus/src/session/{line,names,answer,complete}.rs`, `crates/abacus/tests/random.rs`

**Interfaces:**
- Consumes: `Radix` and the three kinds of mistakes
- Produces: `line::tokens` gives the digits of `0xFF` and those between the brackets of `hex(…)` as one `Kind::Number`. `hex`, `(` and `)` stay tokens of their own, so that counting and closing brackets works as before. `line::is_known` knows the three names

- [ ] **Step 1: Write the failing tests** in `tests/bases.rs`

```rust
#[test]
fn numbers_in_other_bases_can_be_typed() {
    for (line, answer) in [
        ("hex(FF)+1", "256"), ("hex(FF", "255"), ("0xFF+1", "256"), ("oct(377)+1", "256"),
        ("bin(1111 1111)+1", "256"), ("0x1E+3", "33"), ("hex(1E)-3", "27"), ("0x1e-3", "27"),
    ] { /* typed key by key with `type_in`, in the REPL, standard and scientific mode */ }
}

#[test]
fn letters_in_the_brackets_are_digits() {
    let mut keys = repl("a=5\nf(x)=x+1\n");
    for (line, answer) in [
        ("hex(a)", "10"), ("a+hex(A)", "15"), ("hex(AF)", "175"), ("f(hex(f))", "16"), ("0xaf", "175"),
    ] { /* … */ }
    // `g` does not need `a`.
    keys.type_in("g(x)=hex(a)+x\n").act(Action::ForgetName("a".into()));
    keys.type_in("g(1)\n");
    assert_eq!(keys.last(), "g(1) → 11");
}

#[test]
fn mistakes_in_other_bases_are_explained() {
    const HINT: &str = "Only hex digits can stand here. To show an answer in hex, end the line with to hex";
    for (line, message, part) in [
        ("bin(12)", "2 is not a binary digit", "2"), ("0b12", "2 is not a binary digit", "2"),
        ("hex(G)", "G is not a hex digit", "G"), ("0xG", "G is not a hex digit", "G"),
        ("hex()", "Digits are missing here", ""),
        ("hex(F.8)", "Only whole numbers can be hex", "F.8"), ("0xF.8", "Only whole numbers can be hex", "0xF.8"),
        ("hex(ans)", HINT, "ans"), ("hex(1+2)", HINT, "1+2"), ("hex(-5)", HINT, "-5"),
        ("hex", "Write hex with brackets: hex(…)", "hex"),
        ("bin=5", "bin has a meaning already. Choose another name", "bin"),
    ] { /* with `1` and Enter before, so that `ans` has a value */ }
}

#[test]
fn bases_complete() {
    // letters typed, then Tab: the line, with `|` at the cursor
    for (line, completed) in [("he|", "hex(|"), ("oc|17", "oct(17)|"), ("1+bi|", "1+bin(|")] { /* … */ }
    // `FF` selected, `hex` typed, Tab
    assert_eq!(line, "hex(FF)");
    // No list while digits are typed.
    for line in ["hex(ad", "0xad", "hex(as"] { /* `suggestions()` is empty */ }
}
```

Also in `line.rs` unit tests: `open_brackets("hex(FF") == 1`; a closed `hex(FF)` is one item for `sin` and `item_at`.
In `tests/random.rs`, add `hex(`, `bin(`, `0x`, `0b`, `to hex` and `F` to what `text()` and `edit()` make.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-app --test bases`
Expected: FAIL; `a+hex(A)` and the messages differ

- [ ] **Step 3: Implement**

- `line::tokens`: as in Interfaces. Between the brackets, only letters, digits, `_`, `.` and spaces make a `Number`; anything else is split as before, so that the library explains it.
- `is_in_exponent` is false after such a number. `item_at_start` and `Edit::Complete` treat the three names as functions of one value.
- `answer::explain`: the texts of the spec, made with `Radix::adjective` and `Radix::name`.
- `complete::suggestions`: `Radix::ALL` with form and help, after the functions.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p abacus-app --lib --test bases --test names --test session --test random --test graph --test words`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add crates/abacus && git commit -m "feat(abacus-app): type numbers in other bases"
```

### Task 4: `to hex`

**Files:**
- Create: `crates/abacus/src/session/bases.rs`
- Modify: `crates/abacus/src/session/{mod,answer,names,line,complete}.rs`
- Test: `crates/abacus/tests/bases.rs`

**Interfaces:**
- Consumes: `Rational::digits_in`
- Produces:

```rust
/// What the end of a line asks for, such as `to hex`.
pub(super) struct Target {
    pub radix: Radix,
    /// Where `to hex` is.
    pub span: Range<usize>,
}
pub(super) fn target(line: &str) -> Option<Target>;
/// The answer as `hex(100)` or `0x100`, if the line has such a number or asks for it.
pub(super) fn form(line: &str, answer: &Answer) -> Option<String>;
// public
impl ExactEntry { pub fn in_base(&self) -> Option<String> }
impl Session { pub fn in_base(&self) -> Option<String> }   // of the shown answer
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn whole_answers_show_the_base() {
    for (line, form) in [
        ("hex(FF)+1", Some("hex(100)")), ("0xff+1", Some("0x100")), ("0XFF", Some("0xFF")),
        ("1000 to hex", Some("hex(3E8)")), ("5 to bin", Some("bin(101)")), ("8 to oct", Some("oct(10)")),
        ("0xFF+1 to bin", Some("0b100000000")),
        ("bin(11)+hex(F)", Some("bin(10010)")), // the first number decides
        ("1-hex(FF)", Some("-hex(FE)")), ("1-0xFF", Some("-0xFE")),
        ("hex(FF)/2", None), ("sqrt(0x2)", None), ("hex(F)x", None), ("255", None),
        ("bin(1)×2^300", None), // more than 200 digits
        ("f(x)=hex(F)+x", None),
    ] { /* `entry.in_base()`, the same after a restart, and the main answer is unchanged */ }
    // The next line goes on from the ordinary number.
    let mut keys = repl("1000 to hex\n+1\n");
    assert_eq!((keys.last(), last_form(&keys)), ("ans+1 → 1001".into(), None));
}

#[test]
fn what_has_no_form_is_explained() {
    for (line, message, part) in [
        ("1÷3 to hex", "Only a whole number can be shown in hex", "to hex"),
        ("√2 to bin", "Only a whole number can be shown in binary", "to bin"),
        ("2^300 to bin", "The answer is too long to show in binary", "to bin"),
        ("a=255 to hex", "A definition cannot have to hex", "to hex"),
        ("f(x)=x to oct", "A definition cannot have to oct", "to oct"),
        ("(1+ to hex", "Something is missing at the end", ""),
    ] { /* … */ }
    // In the converter: "The converter cannot show hex", at `to hex`
}

#[test]
fn to_hex_goes_on_from_the_answer() {
    let mut keys = repl("1000\n");
    keys.type_in("to hex");
    assert_eq!(keys.line(), "ans to hex");
    // At once too, as a phone or the clipboard sends it.
    keys.write("to hex");
    assert_eq!(keys.line(), "ans to hex");
    // Without an answer, or with a variable `to`, nothing is put in front.
}

#[test]
fn to_is_still_a_name() { /* `to=5`, then `to+1` is 6, `2to` is 10, and `to to hex` shows `hex(5)` */ }
```

Also: `1000 to he` and Tab gives `1000 to hex`, without a bracket; `(1000 to hex` closes its bracket; standard and scientific mode show the same forms; `2^30000 to bin` ends at once, in the preview too.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-app --test bases`
Expected: FAIL, no method `in_base`

- [ ] **Step 3: Implement**

- `target` reads the last two tokens: the name `to`, a space, and a name of a `Radix`, with nothing after them but spaces.
- `answer()` and `names::used` work on the line without the target. `answer()` checks the value last, so that an error in the line comes first.
- `form`: the radix is that of the target, or else of the first number in a base. The prefix is used if that first number has one. The limit is 200 digits. A `-` goes before the name or prefix.
- `Session::edit`: after an `Insert` in the REPL, standard or scientific mode, a line that now starts with `to ` and did not before gets `ans ` in front, if there is an answer and no variable `to`.
- `Session::in_base` is `None` while the value of a closed bracket is shown.
- `complete`: after the word `to`, a `Radix` completes without a bracket.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p abacus-app --lib --test bases --test names --test session --test random --test units`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add crates/abacus && git commit -m "feat(abacus-app): show answers in other bases with to hex"
```

### Task 5: The window shows the second form

**Files:**
- Modify: `crates/abacus/src/ui/{display,repl}.rs`
- Test: `crates/abacus/tests/window.rs`

**Interfaces:**
- Consumes: `ExactEntry::in_base`, `Session::in_base`
- Produces: `PairAnswer::new(ctx, width, answer, in_base: Option<&str>)`

- [ ] **Step 1: Write the failing tests** in `tests/window.rs`

- `a_second_form_shows_the_base`: after `hex(FF)+1` and Enter in the REPL, the pair is named `hex(FF)+1 = 256, also hex(100)`, following how `display::finished` writes it. In scientific mode, `Also: hex(100)` is there.
- `a_long_binary_form_wraps`: in a window of 320 points, `2^180 to bin` shows all 181 digits inside the list, on several rows, and no row of the next pair overlaps it. In the input's preview, it ends in `…` if it does not fit.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-app --test window base`
Expected: FAIL, the form is not found

- [ ] **Step 3: Implement.** The form takes the place of the other one, so at most two are shown. In the list it is laid out as the line is, by `wrapped`, aligned to the right, at 13 points in the dim color. `measure` already has the line and the answer in its key.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p abacus-app --test window`
Expected: PASS, apart from the pictures that failed before

- [ ] **Step 5: Commit**

```bash
git add crates/abacus && git commit -m "feat(abacus-app): draw the answer in its base"
```

### Task 6: Lines of programmer mode in the list

**Files:**
- Modify: `crates/abacus/src/session/{mod,words}.rs`, `crates/abacus/src/ui/{repl,mod}.rs`, and the tests that use `pairs()`
- Test: `crates/abacus/tests/{bases,window}.rs`

**Interfaces:**
- Produces: `Session::pairs(&self) -> Vec<(Option<usize>, &Entry)>`, and `pub fn to_type(&self) -> String` on `WordEntry`: the answer as it can be typed in the REPL

- [ ] **Step 1: Write the failing tests**

```rust
// tests/bases.rs
#[test]
fn lines_of_programmer_mode_are_listed() {
    // In the REPL `1+1`; in programmer mode, hex, 8 bits, unsigned: `FF+1`; in the REPL `2+2`.
    assert_eq!(lines(&keys), ["1+1", "FF+1", "2+2"]);
    // Up and Down pass over it, and a draft comes back at the end.
    // Older: `2+2`, older: `1+1`, older: still `1+1`, newer: `2+2`, newer: the draft `7`.
    // Deleting `FF+1` while `1+1` or `2+2` is brought back keeps the place.
    // `ans` is 4, and not 0.
    // Recalling `FF+1` gives programmer mode, hex, 8 bits, unsigned, with the answer 0.
    // `revision()` changes when programmer mode adds a line.
}

#[test]
fn copied_answers_of_programmer_mode_keep_their_value() {
    // base, kind, line, text, and the value of that text in the REPL
    for (base, signed, line, text, value) in [
        (Base::Hex, false, "FF", "0xFF", "255"), (Base::Hex, true, "FF", "-0x1", "-1"),
        (Base::Binary, false, "101", "0b101", "5"), (Base::Decimal, true, "-12", "-12", "-12"),
    ] { /* 8 bits */ }
}
```

In `tests/window.rs`:
- `a_line_of_programmer_mode_opens_there`: its name is `Hex, 8 bits, unsigned, cut: FF+1 = 0. Open in programmer mode`. A click shows programmer mode with `FF+1`. In mini mode, a click leaves mini mode first, and the window has its old size.
- `programmer_lines_have_a_menu`: a right-click gives the same four items, and "Copy answer" copies `0x0`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p abacus-app --test bases programmer`
Expected: FAIL, `FF+1` is not in the list

- [ ] **Step 3: Implement**

- `pairs()` gives `Entry::Word` too, and `Entry::Exact` that `is_pair`. `Step::Older` and `Step::Newer` look for the next exact one. Places count all pairs, so `follow_pairs` stays.
- The row: `words::tag`, with `, cut` as in the history list, at 11 points in the dim color; the line, wrapped; the answer from `words::grouped`, wrapped too. Move the making of the tag out of `panel.rs`, so that both use it.
- A click on it is `Action::Recall`. `ui/mod.rs` leaves mini mode before it, as the button for that does.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p abacus-app --lib --test bases --test names --test session --test random --test words`, then `cargo test -p abacus-app --test window`
Expected: PASS, apart from the pictures that failed before

- [ ] **Step 5: Commit**

```bash
git add crates/abacus && git commit -m "feat(abacus-app): list lines of programmer mode in the REPL"
```

### Task 7: Documents, pictures, and a real page

**Files:**
- Modify: `crates/abacus/README.md`, `crates/abacus/tests/window.rs`
- Create: `crates/abacus/tests/snapshots/repl-bases-{dark,light}.png`

- [ ] **Step 1: README.** In the part about the REPL: `hex(FF)` and the prefixes, `to hex`, that only digits go in the brackets, and that a click on a line of programmer mode opens it there. Replace "Lines of programmer mode and the converter are not shown" by one about the converter alone.
- [ ] **Step 2: Pictures.** `pictures_of_bases`: a REPL of 360 × 560 points with `hex(FF)+1`, `0xFF+1`, `1000 to hex` and a cut line of programmer mode, in both themes. Look at them before committing.
- [ ] **Step 3: A real page.** Build the web version and open it at phone size in Chromium: type `hex(FF)+1=`, `1000`, `to hex` by keyboard and by an input method that composes; click a line of programmer mode; the same in mini mode. Expected: as in the spec, without an error in the console.
- [ ] **Step 4: Run the checks**

Expected: all pass, apart from the pictures noted before Task 3

- [ ] **Step 5: Commit**

```bash
git add crates/abacus && git commit -m "docs(abacus-app): describe number bases"
```
