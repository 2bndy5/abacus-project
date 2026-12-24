# Programmer Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a programmer mode that calculates in words of 8 to 64 bits, shows every base at once, and names each step that did not fit.

**Architecture:** A new no-std crate, `abacus-words`, reads a line and calculates it step by step. `abacus::session` gets a part for this mode with its own line, `ans` and memory; the existing `Action`s go to it while the mode is on. `ui` draws the bases, notes, keypad and bits.

**Tech Stack:** Rust stable, edition 2024, `alloc`; `egui` 0.38, `serde`, `ron` as before. Tests: `proptest`, `egui_kittest`.

**Spec:** [2026-12-24-programmer-design.md](../specs/2026-12-24-programmer-design.md)

## Global Constraints

- `abacus-words`: `#![no_std]` with `alloc`, no dependencies outside tests, no `unsafe`, builds for `thumbv6m-none-eabi`.
- Every step is cut to the word size, and every cut is noted with its true value. No number is misread silently.
- What the standard and scientific modes calculate, show and save stays the same. Their tests pass unchanged, except where `Entry` changes its type.
- Files saved with version 1 load with everything in them.
- `session` never mentions `egui`. Drawing never calculates.
- The line always shows `and`, `or`, `xor`, `not` as words. `^` is never a power in this mode.
- At first: decimal, 64 bits, signed.
- Deeply nested input is refused, not a crash: at most 100 levels, on a 2 MB stack.
- The workspace lints apply. GPL-3.0-or-later. No artwork from Microsoft. Conventional commit messages. No push.

"Run the checks" means these pass with no warnings: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo test -p abacus-cas --no-default-features`.

## Review Focus

1. Undo after changing the base must not bring back `10` typed in decimal and read it as hex. (Task 4)
2. `FF` in signed 8 bits is −1. Changing to decimal must give `(-1)`, not `255`, and `-128` must turn into `80` without an overflow note. (Task 3)
3. `ans` or memory from 64 bits used in 8 bits must be cut with a note, not silently. (Tasks 2 and 4)
4. Words made of hex letters next to operators, such as `A and B`, `Dand 5` or `ans`, must be read as meant or refused. (Task 2)
5. 64 binary digits, a long line and two notes must fit the smallest window without moving the keys. (Task 5)

## File Structure

```
crates/abacus-words/
  Cargo.toml  README.md
  src/lib.rs                    public types and their documents
  src/word.rs                   Base, Size, Kind, Word, Exact; writing in a base
  src/token.rs                  splitting a line
  src/calculate.rs              reading and calculating, notes, mistakes
  src/rewrite.rs                changing a line's base
  tests/words.rs  tests/random.rs
crates/abacus/src/session/
  words.rs                      new: state of programmer mode
  mod.rs  saved.rs              modes, shared history, version 2
crates/abacus/src/ui/
  words.rs                      new: bases, notes, bits
  keypad.rs  mod.rs  panel.rs  display.rs
crates/abacus-icons/svg/        keypad.svg, bits.svg
```

---

### Task 1: Words

**Files:** Create `crates/abacus-words/{Cargo.toml,src/lib.rs,src/word.rs,tests/words.rs}`.

**Interfaces (produces):**

```rust
pub enum Base { Hex, Decimal, Octal, Binary }
pub enum Size { Bits8, Bits16, Bits32, Bits64 }      // bits(self) -> u32
pub struct Kind { pub size: Size, pub signed: bool }  // Default: 64 bits, signed
pub struct Exact { pub negative: bool, pub magnitude: u128 }  // Display writes decimal
pub struct Word { /* private */ }
impl Word {
    pub fn cut(exact: Exact, kind: Kind) -> (Word, bool);  // true if it did not fit
    pub fn from_bits(bits: u64, kind: Kind) -> Word;
    pub fn bits(self) -> u64;
    pub fn kind(self) -> Kind;
    pub fn exact(self) -> Exact;
    pub fn flip(self, bit: u32) -> Word;      // no change past the size
    pub fn to_text(self, base: Base) -> String;     // "FF", "-1", "11111111"
    pub fn to_code(self, base: Base) -> String;     // "0xFF", "-1", "0b11111111"
}
```

- [ ] **Step 1: Write the failing tests:** in signed 8 bits, bits `0xFF` write as `FF`, `-1`, `377`, `11111111`; 300 cut to unsigned 8 bits is `(44, true)`, −2 is `(254, true)`, 255 is `(255, false)`; −128 fits signed 8 bits, 128 does not; `Exact` with magnitude 0 is never negative; flipping bit 7 of 0 in signed 8 bits gives −128, bit 8 changes nothing.
- [ ] **Step 2: Run** `cargo test -p abacus-words`. Expected: does not compile.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests again, and `cargo build -p abacus-words --target thumbv6m-none-eabi`. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: add words of fixed size`

### Task 2: Calculating a line

**Files:** Create `src/{token,calculate}.rs`, `tests/random.rs`. Modify `src/lib.rs`, `tests/words.rs`.

**Interfaces (produces):**

```rust
pub struct Known<'a> { pub name: &'a str, pub value: Exact }
pub enum Note {
    Cut { step: Range<usize>, exact: Exact, word: Word },
    Remainder { step: Range<usize>, remainder: Word },
}
pub struct Answer { pub word: Word, pub notes: Vec<Note> }   // cuts first, each kind in order
pub struct Mistake { pub message: String, pub span: Option<Range<usize>> }  // bytes, as in the app
pub fn calculate(line: &str, base: Base, kind: Kind, known: &[Known]) -> Result<Answer, Mistake>;
```

- [ ] **Step 1: Write the failing tests:**

| Line | Base, kind | Result |
|---|---|---|
| `(200+100)>>1` | decimal, u8 | 22, `Cut` at `200+100`, exact 300, word 44 |
| `3-5` | decimal, u8 | 254, `Cut`, exact −2 |
| `7÷2`, `-7/2`, `-7%2` | decimal, i8 | 3 leaves 1; −3 leaves −1; −1 without a note |
| `-128`, `-(-128)`, `-128÷-1` | decimal, i8 | −128 without a note; −128 cut from 128, both times |
| `255` | decimal, i8 | mistake at `255` |
| `FF+1`, `100` | hex, i8 | 0; mistake at `100` |
| `-128>>1`, `-128>>>1`, `1<<8`, `-1>>200` | decimal, i8 | −64; 64; 0 without a note; −1 |
| `1<<-1`, `5÷0`, `5%0` | decimal, i8 | mistakes |
| `81 rol 1`, `81 ror 9` | hex, u8 | 3; C0 |
| `1+2<<3`, `6 and 3 or 8`, `not 0 and F`, `1 or 3 xor 1` | hex, u8 | 18; A; F; 3 |
| `6 nand 3`, `6 nor 3` | decimal, u8 | 253; 248 |
| `5&3`, `5\|3`, `5^3`, `~5` | decimal, u8 | 1; 7; 6; 250 |
| `0b10` | hex | mistake: names both readings and how to write each |
| `0b10`, `0x1F`, `1_000` | decimal, i64 | 2; 31; 1000 |
| `A and B`, `Dand 5`, `ans` | hex, u8, `ans` = 300 | A; mistake at `Dand`; 44, `Cut` at `ans` |
| `12`, `9`, `1.5`, `x` | binary; octal; decimal; decimal | mistakes that name the digit, the point and the name |
| 101 brackets; `√π é` | any | mistakes, spans on character edges |

  And at random: lines of up to 12 steps, built with Rust's `wrapping_*`, `checked_*`, `rotate_*` and shift operations beside them, agree in all eight kinds; each `Cut` agrees with `i128` arithmetic, and with `u128` for unsigned products; any text of up to 200 characters gives a result or a mistake, never a panic.
- [ ] **Step 2: Run** `cargo test -p abacus-words`. Expected: `calculate` not found.
- [ ] **Step 3: Implement.** Order, first to last: signs and `not`; `× ÷ %`; `+ −`; `<< >> >>> rol ror`; `and nand`; `xor`; `or nor`. Same level goes left to right. A run of letters and digits is one token: a keyword, a known name or a number, else a mistake. A minus sign directly before a decimal number is read as part of it when checking whether it fits.
- [ ] **Step 4: Run** the tests, and the random ones once with `PROPTEST_CASES=100000`. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: calculate in words, step by step`

### Task 3: Changing the base

**Files:** Create `src/rewrite.rs`. Modify `src/lib.rs`, `tests/words.rs`, `tests/random.rs`.

**Interfaces (produces):** `pub fn rewrite(line: &str, from: Base, to: Base, kind: Kind) -> String`

- [ ] **Step 1: Write the failing tests:** in i8, `7F+1` from hex to decimal is `127+1`; `5-FF` is `5-(-1)`; `-128` from decimal to hex is `80`; `0x1F+10` from decimal to binary is `0x1F+1010`; `ans+10` keeps `ans`; `10+(` and `10 and` keep the rest as it is; a number that cannot be read stays. At random: if a line has an answer, the rewritten line has the same word and the same exact values in its notes, for all bases and kinds.
- [ ] **Step 2: Run** the tests. Expected: `rewrite` not found.
- [ ] **Step 3: Implement** on the tokens of Task 2. Spaces and everything between numbers stay.
- [ ] **Step 4: Run** the tests, random ones once with 100000 cases. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: change the base of a line`

### Task 4: The session

**Files:** Create `crates/abacus/src/session/words.rs`. Modify `src/session/{mod,line,saved}.rs`, `Cargo.toml`, `tests/{session,random}.rs`; `src/ui/panel.rs` only as far as `Entry` needs.

**Interfaces:**
- Consumes: all of `abacus-words`.
- Produces:

```rust
pub enum Mode { Standard, Scientific, Programmer }
pub enum Entry { Exact(ExactEntry), Word(WordEntry) }     // ExactEntry is today's Entry
pub struct WordEntry { line, base, kind, known: Vec<(String, Exact)>, answer: abacus_words::Answer }
pub enum WordShown { Nothing, Preview(Answer), Final(Answer), Mistake(Mistake) }
// new in Action: Base(Base), Size(Size), Signed(bool), Flip(u32)
impl Session { pub fn words(&self) -> &Words }
impl Words { pub fn base(&self), kind(&self), shown(&self) -> &WordShown, memory(&self) -> &[Word] }
```

  `Session::line()`, `copy()` and `renames()` answer for the mode that is on.
- [ ] **Step 1: Write the failing tests:**
  - in programmer mode, typing `6&3=` gives the line `6 and 3` and copies `2`; in hex, `FF=` copies `0xFF`; pasting it back gives the same word in decimal and hex;
  - switching modes keeps both lines; `ans` and memory of one mode are not seen in the other;
  - `Base` rewrites the line and clears undo by changing `renames()`; `Size` and `Signed` calculate it again;
  - `300=` in 64 bits, then 8 bits unsigned, then `ans+0=`: 44 with a note at `ans`. The same through memory;
  - after `=`, `+` continues from `ans` and a digit starts a new line; `Flip(0)` on 6 starts the line `7`;
  - `±` turns `5` into `(-5)` or `-5` and back, and leaves hex numbers' patterns alone;
  - recalling a word entry from scientific mode switches the mode, base, size and sign; recalling an exact one switches back;
  - text saved by today's `main` (kept as `tests/saved-1.ron`, with history, memory and settings) loads with all of it; version 2 survives a round trip; damaged word entries are skipped;
  - at random, any actions in any mode never panic, and a final word answer equals `calculate` of its line.
- [ ] **Step 2: Run** `cargo test -p abacus`. Expected: does not compile, `Programmer` not found.
- [ ] **Step 3: Implement.** Save `tests/saved-1.ron` first, from the code before this task. Calculate directly in `act`, without a `Job`.
- [ ] **Step 4: Run** the tests; the random ones once with 30000 cases. Expected: pass, with the older tests unchanged apart from `Entry`.
- [ ] **Step 5: Run the checks and commit** `feat: add programmer mode to the session`

### Task 5: The window

**Files:** Create `crates/abacus/src/ui/words.rs`, two icons. Modify `src/ui/{mod,keypad,panel,display}.rs`, `tests/window.rs`, `crates/abacus-icons/characters.txt`.

**Interfaces (produces):** `keypad::PROGRAMMER: [[Key; 5]; 6]`, laid out as in the design. Accessible names: `Digit A` to `Digit F`, `Shift left`, `Shift right`, `Remainder`; the others as in standard mode. Bases: `HEX: 16` and so on, with the value.

- [ ] **Step 1: Write the failing tests:**
  - every key changes something from the line `1`, except dimmed ones; in binary only `0` and `1` are on, and `.` never is;
  - clicking a base chooses it; the size key goes 64, 32, 16, 8, 64; the sign key switches;
  - the Bitwise and Shift menus type their operators;
  - `(200+100)>>1=` in u8 shows 22 and the label `200+100 = 300, cut to 44`; three cuts show the first and `and 2 more`; `7÷2` shows `7÷2 leaves 1`;
  - `0b10` in hex explains itself in place of the answer;
  - Alt+4, F5 to F8, F12, F2, F3 and F4 work here, and F3 to F5 still set angles in scientific mode;
  - at 300 by 460 with 64 binary digits, a long line and notes, everything stays in its place, and no text is cut off without a way to scroll;
  - keep on top from programmer mode shows the standard keypad and comes back;
  - history rows of both kinds, with the base or size of word entries; 60 idle steps ask for no frame;
  - pictures of hex, binary with 64 bits, and notes, in light and dark, and one at the smallest size.
- [ ] **Step 2: Run** `cargo test -p abacus --test window`. Expected: does not compile, `PROGRAMMER` not found.
- [ ] **Step 3: Implement.** Draw `keypad` and `bits` as new icons in the font's style.
- [ ] **Step 4: Run** the tests and look at every picture.
- [ ] **Step 5: Run the checks and commit** `feat: add the window of programmer mode`

### Task 6: The bits

**Files:** Modify `src/ui/{words,mod}.rs`, `tests/window.rs`.

- [ ] **Step 1: Write the failing tests:** the switch replaces the keypad with 64 cells named `Bit 0: 1` and so on, and back; clicking `Bit 3: 0` on the answer 6 starts a line with 14 in the chosen base; in 8 bits, bits 8 to 63 are dimmed; every bit can be reached and flipped by keyboard; typing goes on while bits show; pictures in light and dark.
- [ ] **Step 2: Run** the tests. Expected: no switch found.
- [ ] **Step 3: Implement** with `Action::Flip`.
- [ ] **Step 4: Run** the tests and look at the pictures. Use the real window with the mouse alone and the keyboard alone.
- [ ] **Step 5: Run the checks and commit** `feat: show and flip bits`
- [ ] **Step 6: Send screenshots to the owner** and carry on.

### Task 7: Everywhere else, and documents

**Files:** Modify `.github/workflows/ci.yml`, `README.md`, `crates/abacus/README.md`, `BACKLOG.md`. Create `crates/abacus-words/README.md`.

- [ ] **Step 1:** Add `abacus-words` to CI's builds for the web and both Picos.
- [ ] **Step 2:** Build the web version without warnings and try the mode in a browser. Run the tests on Linux without pictures.
- [ ] **Step 3:** Measure the release build: first frame under 1 s, no CPU over 20 idle seconds in this mode.
- [ ] **Step 4:** Start the app on a copy of a file saved by the merged version. Expected: history, memory and settings are there.
- [ ] **Step 5:** Documents: the crate's README with an example that runs as a test, the app's shortcuts and a picture, the root README's parts list.
- [ ] **Step 6: Run the checks and commit** `ci: cover programmer mode`

---

## Before merging

- One fresh reviewer has read the whole branch, and its important findings are fixed.
- The owner has approved the screenshots, taken from the final build.
