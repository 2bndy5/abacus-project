# Auto-Complete Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** While a name is typed in the REPL, a list above the input shows the constants and functions that match, with their help, and completes the name.

**Architecture:** `session` decides what is suggested and what accepting does to the line, without egui code. `ui/complete.rs` draws the list, keeps which entry is chosen, and never takes the focus from the one text field. The names and the help come from `abacus-cas`.

**Tech Stack:** Rust 2024, `egui` 0.38, `egui_kittest`, `proptest`. No new dependency.

**Spec:** [2026-12-31-repl-design.md](../specs/2026-12-31-repl-design.md), section "Auto-complete, in the REPL". This is the fourth of its five pull requests. Mini mode is not part of it.

## Global Constraints

- The rules of `AGENTS.md`. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; every public item has a doc comment.
- **"Enter always calculates."** `=` and Enter never accept a suggestion.
- "It takes at most half of the height above the input. If three entries do not fit there, it stays closed."
- The look is Fluent: the frame, shadow and rounding of the app's menus, hover from `colors.flat`, and the accent bar of `mark` for the chosen entry. Nothing from Material.
- The one text field of the window (`display::line_id()`) stays the only one, and keeps the focus. A phone's keyboard stays open while the list is touched.
- Only in the REPL. Other modes do not change.
- Only `crates/abacus` and the documents change.
- No pull request unless the owner asks. If there is one, fixes are pushed in batches.
- "The checks" are: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings`, `cargo test --no-fail-fast -- --color=always --skip pictures`.
- Before Task 1, run `cargo test -p abacus-app --test window pictures` and note which pictures fail already. Never renew those.

## Decisions of the owner

1. **The list needs two letters.** So `e` is never listed, since it is only one.
2. **Up and Down move in an open list.** Escape closes it. Only typing opens it: not going back to a line, clicking, or moving the cursor.
3. **The chosen entry shows the sign of the Tab key**, an arrow to a bar. The first entry is chosen from the start.
4. **A setting turns the list off**, "Suggest names in the REPL". Tab then still completes with the first match.
5. **A constant shows its value** where a function shows its arguments: `pi = 3.14159…`, `ans = 1/2`. So it cannot be taken for a function whose arguments are missing. The list therefore also opens at a complete `pi` or `ans`.

## Choices of this plan, which the owner saw

1. **Order:** the exact name, then names that start with the letters, then those that contain them, and of equals the shortest. `sin` gives sin, sinh, asin, asinh. Capital letters count as small ones.
2. **One row for each entry**, with the help at the right in grey, shortened with `…` if there is no room.
3. **It stays closed** in the middle of a name. Letters typed directly before a known name are not in its middle: `ta|sin(60)` opens the list (after the owner tried it).
4. **Functions of two values** take the item after the cursor as the first: `mo|7` becomes `mod(7,|`. An item is a number, a name, a function call, a bracket or a root, also after spaces (after the owner tried it).
5. **A constant before a number or a bracket** gets `×`, since `pi30` would be another name, and `ans(1)` a function.

## Choices that follow from the decisions

1. With a single entry there is nothing to choose, so Up and Down go through the earlier lines: `2+pi` and Up works as before.
2. Tab completes only what it would change. After a complete `pi`, it moves the focus as usual, and the entry has no sign of the key.
3. Where the list has no room, Tab completes with the first match too, as with the setting turned off.
4. With fingers, there is no sign of the key.
5. The value of `ans` is the text that its answer already has, so nothing is calculated for the list. Without one, it is just `ans`.

## Review Focus

1. **Phones that compose words.** The letters arrive as a selection, not before the cursor (tried: `lo` is the selection 0 to 2). The list must open all the same, and after accepting, the keyboard must not send the letters again. (Tasks 2 and 4)
2. Enter with the list open, also right after a letter, calculates what is typed. (Task 3)
3. `2+pi` and Up goes to an earlier line, since there is nothing to choose. `2+si` and Up chooses. (Task 3)
4. `=` and then letters and Tab before the answer is there: Tab completes the new line, not the finished one. (Task 3)
5. The list opens, closes and gets shorter while a finger scrolls it, or a menu opens above it: nothing is accepted that was not on the screen. (Task 3)

## Files

```
crates/abacus/src/session/line.rs       Edit::Complete, the name that is being typed
crates/abacus/src/session/complete.rs   new: what is suggested
crates/abacus/src/session/mod.rs        when suggestions are there
crates/abacus/src/ui/complete.rs        new: the list
crates/abacus/src/ui/mod.rs             keys, and the place of the list
crates/abacus/src/ui/display.rs         the text field keeps Tab while the list is open
crates/abacus/tests/{session,window,random}.rs
crates/abacus/README.md
```

---

### Task 1: Completing a name in a line

**Files:** Modify `src/session/line.rs`. Test: `tests/session.rs`.

**Interfaces:**
- Consumes: `tokens`, `Line::is_in_exponent`, `Line::replace`, `Builtin::ALL`, `Builtin::forms`.
- Produces:

```rust
/// Puts a constant or a function in place of the letters before the cursor. A function gets its
/// bracket, around the number, bracket or root that follows.
Edit::Complete(&'static str)

/// The letters before the cursor that may become a name. While a phone composes a word, it is
/// selected, so the end of the selection counts as the cursor.
pub fn letters(&self) -> Option<&str>
```

- [ ] **Step 1: Write the failing tests.**
  - `a_name_is_completed`, with `|` as the cursor before and after:

| Line | Name | Result |
|---|---|---|
| `2×lo\|` | log | `2×log(\|` |
| `lo\|30` | log | `log(30)\|` |
| `lo\|30^2` | log | `log(30)\|^2` |
| `lo\|(1+2)` | log | `log(1+2)\|` |
| `lo\|(1+2` | log | `log(\|1+2` |
| `sq\|√4+1` | sqrt | `sqrt(√4)\|+1` |
| `si\|√(4)` | sin | `sin(√(4))\|` |
| `lo\|+1` | log | `log(\|+1` |
| `mo\|7` | mod | `mod(7,\|` |
| `mo\|(7,3)` | mod | `mod(7,3)\|` |
| `2an\|` | ans | `2ans\|` |
| `pi\|30` | pi | `pi×\|30` |
| `Si\|` | sin | `sin(\|` |
| `2+[lo]` (selected) | log | `2+log(\|` |

  - `letters_that_may_become_a_name`: there for `lo|`, `2lo|`, `2+[lo]`, `x+Si|`; none for an empty line, `2|`, `l|`, `2e|`, `l|o`, `lo|x`, `lo |`, `(|`, `π|`.

- [ ] **Step 2: Run them.** `cargo test -p abacus-app --test session name`. Expected: FAIL to compile, since `Edit::Complete` is missing.

- [ ] **Step 3: Implement.** The item after the cursor is any roots, followed by a number or a pair of brackets that is closed. Anything else counts as no item. A function takes two values if each of its `forms()` has a comma. Letters followed by another letter or `_` are the middle of a name, so there are none.

- [ ] **Step 4: Run them again.** Expected: PASS. Add `Edit::Complete` with `log`, `mod` and `pi` to the random edits of `tests/random.rs`, and run `PROPTEST_CASES=20000 cargo test -p abacus-app --test random`. Expected: PASS.

- [ ] **Step 5: Commit:** `feat(abacus-app): complete a name in a line`

### Task 2: What is suggested

**Files:** Create `src/session/complete.rs`. Modify `src/session/mod.rs`. Test: `tests/session.rs`.

**Interfaces:**
- Consumes: `Line::letters`, `Edit::Complete` from Task 1; `Constant::ALL`, `Builtin::ALL`, `name`, `forms`, `help`.
- Produces:

```rust
/// A name that can complete what is being typed.
pub struct Suggestion {
    /// The name.
    pub name: &'static str,
    /// The ways to write a function. A constant has none.
    pub forms: &'static [&'static str],
    /// What a constant is, as a decimal or as its answer was shown.
    pub value: Option<String>,
    /// What it means.
    pub help: &'static str,
    /// Whether it is there already, so that completing it would change nothing.
    pub is_typed: bool,
}

/// What can complete the name that is being typed in the REPL, the best first.
pub fn suggestions(&self) -> Vec<Suggestion>

/// Closes the suggestions until something is typed.
Action::CloseSuggestions
```

- [ ] **Step 1: Write the failing tests.**
  - `names_are_suggested_in_order`: `sin` gives `sin, sinh, asin, asinh`; `lo` gives `log, floor`; `an` starts with `ans` if there is an answer, and never has it without one; `SI` gives the same names as `si`; `xyz` gives none. The help of `ans` is "The last answer".
  - `constants_show_their_value`: `pi` has the value `3.14159…` and no forms. After `1/3+1/6=`, `ans` has the value `1/2`. A line that was brought back with an older `ans` shows that one. Functions have no value.
  - `a_name_that_is_there_needs_no_completion`: `is_typed` is set for `pi` and `ans`, but not for `lo`, and not for `sin`, since the bracket is missing.
  - `only_typing_opens_the_suggestions`: there after `Insert("lo")`, and after Backspace in `log(`. None after `Action::Step(Older)` to a line that ends in a name, after `Edit::Select`, after `=`, after a change of mode and back, after `Edit::Complete`, in standard mode, and after `CloseSuggestions` until the next letter or Backspace.
  - `suggestions_come_while_a_word_is_composed`: `Edit::Write { text: "2+lo", anchor: 2, cursor: 4 }` gives `log, floor`, and completing `log` leaves `2+log(` with the cursor at the end and nothing selected.

- [ ] **Step 2: Run them.** Expected: FAIL to compile.

- [ ] **Step 3: Implement.** `Session` remembers with one `bool` whether the last thing that happened to the line was typing: `Insert`, `Backspace`, or a `Write` with another text. Constants come before functions, each in the order of the library, and the sort is stable.

- [ ] **Step 4: Run them again.** Expected: PASS. Add `CloseSuggestions` to `tests/random.rs`, with the property that every suggestion can be accepted, and that `letters()` was there. Run it with 20000 cases. Expected: PASS.

- [ ] **Step 5: Commit:** `feat(abacus-app): find names for what is typed in the REPL`

### Task 3: The list

**Files:** Create `src/ui/complete.rs`. Modify `src/ui/mod.rs`, `src/ui/display.rs`. Test: `tests/window.rs`, pictures `complete-{dark,light,phone-dark}`.

**Interfaces:**
- Consumes: `Session::suggestions`, `Action::CloseSuggestions`, `Edit::Complete`.
- Produces:

```rust
/// The names that complete what is typed.
#[derive(Default)]
pub struct Complete { /* the chosen name, and whether the list was drawn */ }
impl Complete {
    /// Draws the list at the bottom of `above`, if there is something to show and room for it.
    pub fn show(&mut self, ui: &mut Ui, above: Rect, session: &Session, colors: &Colors) -> Option<Command>;
    /// Whether it was on the screen in the last frame.
    pub fn is_open(&self) -> bool;
    /// Whether it was there with more than one entry.
    pub fn has_choice(&self) -> bool;
}

/// Completes the name with the chosen entry.
Command::Accept
/// Chooses the next entry, or the one before.
Command::Choose { is_next: bool }
```

- [ ] **Step 1: Write the failing tests** in `tests/window.rs`.
  - `a_name_completes_with_tab`: `2×lo`, Tab gives `2×log(`; the line still has the focus, and typing goes on there. Without a match, and after `pi`, Tab moves the focus as before.
  - `the_arrows_choose_a_name`: `sin`, Down, Tab gives `sinh(`. Up from the first entry goes to the last. When the letters change, the first is chosen again.
  - `enter_calculates_with_the_list_open`: `ln(1)+si` and Enter shows a mistake and keeps the line; `5+pi` and Enter makes a pair. Letters and Enter in the same frame do the same.
  - `escape_closes_the_list_first`: the first Escape keeps the line, the second clears it.
  - `the_arrows_go_through_lines_without_a_list`: after `1+1=`, `2+pi` and Up brings back `1+1`. After Enter with the list open, Up in the same frame also goes to the earlier line.
  - `a_name_completes_by_click_and_by_touch`: both accept, the line keeps the focus, and in `phone()` the keyboard stays wanted (`output.ime` is there).
  - `names_wait_for_the_answer`: the slow line of `slow_line()`, `=`, `si` and Tab in one frame give a pair and the line `sin(`.
  - `the_list_can_be_turned_off`: with `suggests: false` there is no list, `lo` and Tab gives `log(`, Up goes to an earlier line, and Escape clears. The setting is in the settings as "Suggest names", and is kept in the saved file. A file without it has it on.
  - `the_list_needs_room`: at most half of the height above the input, closed where three entries do not fit, and closed while a menu is open. Five matches where only three fit scroll, and Down keeps the chosen one visible.

- [ ] **Step 2: Run them.** Expected: FAIL.

- [ ] **Step 3: Implement.**
  - An `egui::Area` in `Order::Foreground`, not a `Popup`, since a popup would take the keys. It is as wide as the input, up to 420 points, and its bottom is at the line above the input. Rows are 32 points high: the forms in 14 points at the left, the help in 13 points and `colors.dim` at the right.
  - `Settings::suggests: bool`, on by default. No new version of the file, since an older Abacus skips it.
  - The sign of the Tab key is drawn with lines at the right end of the chosen row: a new icon would change `abacus-icons` too.
  - A row is a button named `log(x), log(x, b): Logarithm, base 10 or base b` for screen readers. Pressing it returns `Edit::Complete` with its own name, so that it does not matter if the list changes meanwhile.
  - `type_keys` turns Tab, Up, Down and Escape into the commands above. Tab does so while the chosen entry is not `is_typed`, Up and Down while `has_choice()`, Escape while `is_open()`. `Accept` and `Choose` wait like other typing does, and look at `suggestions()` when it is their turn: without any, `Accept` does nothing and `Choose` becomes a step through the lines.
  - egui moves the focus on Tab before the app sees it, unless the text field asks for the key. `display::Look` gets `keeps_tab: bool` for `TextEdit::lock_focus`.

- [ ] **Step 4: Run them again.** Expected: PASS.

- [ ] **Step 5: Pictures.** `2×lo` with two pairs above, dark and light, and `co` in `phone()` with `set_visible(Some(0.0..=380.0))`. Look at each: the chosen entry can be told apart, no text is cut off without `…`, and it looks like the app's own menus.

- [ ] **Step 6: Commit:** `feat(abacus-app): suggest names in the REPL`

### Task 4: Phones, and the documents

**Files:** Modify `src/ui/mod.rs`, `crates/abacus/README.md`. Test: `tests/window.rs`, and by hand in Chromium.

- [ ] **Step 1: Write the failing test,** `a_composed_word_is_completed_once`: `Event::Ime(ImeEvent::Preedit)` with `l`, then `lo`, opens the list. Accepting gives `log(`, and the frame asks to end the composition (`output.ime` has `should_interrupt_composition`).

- [ ] **Step 2:** Run it. Expected: FAIL at the composition. Call `memory.interrupt_ime()` when a name is accepted. Run it again. Expected: PASS.

- [ ] **Step 3: Try it on the page.** Build it as in the README, check that the page is that build, and open `#repl` in Chromium with the profile of a phone and a simulated `visualViewport` of half the height. With `Input.imeSetComposition` of the DevTools protocol, compose `lo`, tap the first entry, then compose `5`: the line is `log(5`, and the hidden field keeps the focus. Also try typing, Tab, the arrows and Escape with a keyboard, and dragging a long list.

- [ ] **Step 4: Documents.** In the section "REPL" of `crates/abacus/README.md`: a sentence about the list, with the picture `complete-dark`. In its table of keys: Tab, Up, Down and Escape while the list is open.

- [ ] **Step 5:** Run the checks. Expected: all pass. Run the pictures, and renew only those that did not fail before.

- [ ] **Step 6: Commit:** `feat(abacus-app): complete names with a phone's keyboard`

## Left for the owner

- A real Android phone and a real iPhone: the list opens while typing, a tap completes the name once, and the keyboard stays open.
- The pictures of Task 3, since mini mode will show the same list.
