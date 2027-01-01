# Text Selection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A finger can select a part of the line and change both its ends, and `(` or a completed name goes around what is selected.

**Architecture:** `session/line.rs` decides what an item is, what was selected by the user, and what goes around it, without egui code. `ui/display.rs` turns taps into selections. The handles move out of it into `ui/handles.rs`, with the bar. The one text field of `egui` stays.

**Tech Stack:** Rust 2024, `egui` 0.38, `egui_kittest`, `proptest`. No new dependency.

**Spec:** [2027-01-01-selection-design.md](../specs/2027-01-01-selection-design.md)

## Global Constraints

- The rules of `AGENTS.md`. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; every public item has a doc comment.
- "With the cursor after it and nothing selected", after brackets were put around a selection.
- "A phone that composes a word" never "gets brackets around it".
- "A touch on a handle or on the bar" never "closes the phone's keyboard".
- The look is Fluent: rings as now, and the frame and shadow of the app's menus for the bar. Nothing from Material.
- The one text field (`display::line_id()`) stays the only one, and keeps the focus.
- Only `crates/abacus` and the documents change. The format of saved files does not.
- No pull request unless the owner asks. If there is one, fixes are pushed in batches.
- "The checks" are: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings`, `cargo test --no-fail-fast -- --color=always --skip pictures`.
- Before Task 1, run `cargo test -p abacus-app --test window pictures` and note which pictures fail already. Never renew those.

## Review Focus

1. **Composed letters are a selection too.** After the preedit `lo`, `(` gives `lo(`, and after `l` and `lo`, accepting `log` gives `log(`, not `log(l)`. (Tasks 1 and 2)
2. **A long press is also a drag.** While the finger stays down, `egui` moves one end of the selection to it in each frame. The item must stay selected until the finger leaves. (Task 3)
3. One selected character: both rings are 11 points apart, and each must still be grabbed and moved. (Task 4)
4. Dragging the first end of a long line to the edge: `egui` scrolls only to the cursor, so the dragged end has to be the cursor. (Task 4)
5. The bar in the smallest mini mode and on a phone on its side with its keyboard: it stays inside what is visible, and does not cover the line. (Task 5)

## Files

| File | Responsibility |
|---|---|
| `src/session/line.rs` | `Edit::Open`, `Line::item_at`, `Line::word_at`, whether the user selected, what letters replaced |
| `src/session/mod.rs`, `src/session/words.rs` | `Edit::Open`, and selections in a finished line |
| `src/ui/display.rs` | the line; a double tap and a long press |
| `src/ui/handles.rs` (new) | the three handles, moved from `display.rs`, and the bar |
| `src/ui/mod.rs`, `src/ui/keypad.rs` | `(` as `Edit::Open`; when handles and bar are there; cut and copy |

Paths are below `crates/abacus/`.

### Task 1: Brackets around a selection

**Files:** Modify `src/session/line.rs`, `src/session/mod.rs`, `src/session/words.rs`, `src/ui/mod.rs`, `src/ui/keypad.rs`. Test: `tests/session.rs`, `tests/words.rs`, `tests/window.rs`.

**Interfaces:**
- Produces: `Edit::Open`, "Types an opening bracket, or puts brackets around what the user selected"; `Line::is_chosen(&self) -> bool`, whether something is selected and the last edit was `Edit::Select`.

- [ ] **Step 1: Write the failing tests.** In `tests/session.rs`:

```rust
#[test]
fn a_bracket_goes_around_the_selection() {
    for (text, anchor, cursor, after) in [
        ("1+2×3", 0, 3, "(1+2)|×3"),
        ("1+2×3", 3, 0, "(1+2)|×3"),
        ("2π", 1, 3, "2(π)|"),
        ("1+2", 1, 1, "1(|+2"),
    ] {
        let mut line = Line::new(text);
        line.edit(&Select { anchor, cursor });
        line.edit(&Open);
        let (start, end) = line.selection();
        assert_eq!(start, end, "{text}");
        let (left, right) = line.text().split_at(end);
        assert_eq!(format!("{left}|{right}"), after);
    }
    // Composed letters are selected, but not by the user.
    let mut line = Line::default();
    line.edit(&Write { text: "lo".into(), anchor: 0, cursor: 2 });
    assert!(!line.is_chosen());
}

#[test]
fn a_selection_in_a_finished_line_is_used() {
    for (edit, after) in [
        (Open, "(1+2)×3"),
        (Call("sin"), "sin(1+2)×3"),
        (Square, "(1+2)^2×3"),
        (Negate, "-(1+2)×3"),
    ] {
        let mut keys = keys("1+2×3=");
        keys.act(Action::Edit(Select { anchor: 0, cursor: 3 }));
        keys.act(Action::Edit(edit.clone()));
        assert_eq!(keys.line(), after, "{edit:?}");
    }
    // Without a selection, they start the next line as before.
    let mut keys = keys("1+2=");
    keys.act(Action::Edit(Open));
    assert_eq!(keys.line(), "(");
}
```

  - `tests/words.rs`, `a_bracket_goes_around_selected_words`: `F0 or 0F` in hex, all selected, `Edit::Open` gives `(F0 or 0F)`.
  - `tests/window.rs`, `an_open_bracket_keeps_what_is_selected`: `1+2` and Ctrl+A, then once the key "Open bracket" and once the typed `(`: both give `(1+2)`, and `^2` typed on gives `(1+2)^2`. Pasting `(` over a selection gives `(`. The same typed `(` in the REPL, in programmer mode and in a curve of the graph.
  - `tests/window.rs`, `a_composed_word_gets_no_brackets`: in the REPL, the preedit `lo`, the commit `lo` and the text `(` in one frame, and then each in its own frame: both give `lo(`.

- [ ] **Step 2: Run them.** `cargo test -p abacus-app --test session bracket`, and the same for the others. Expected: FAIL, since `Open` does not exist.

- [ ] **Step 3: Implement.**
  - `Line` keeps whether the last edit was `Edit::Select`. It does not count for `==`, which `Session::edit` uses to see changes, so `PartialEq` is written by hand.
  - `Edit::Open` wraps if `is_chosen()`, else it is `Insert("(")`.
  - In `start_line` of `session/mod.rs`, return at once if `is_chosen()` for `Open`, `Call`, `CallWith`, `Square`, `Cube`, `Reciprocal` and `Negate`. In that of `words.rs`, for `Open` and `Negate`. Otherwise `Open` starts a line like `Insert("(")`.
  - `typed` in `ui/mod.rs` and `OPEN` in `keypad.rs` use `Edit::Open`. Pasting stays `Insert`. Date fields stay as they are.

- [ ] **Step 4: Run all tests of the crate, without pictures.** Expected: PASS.

- [ ] **Step 5: Commit:** `feat(abacus-app): put brackets around a selection`

### Task 2: A completed name goes around what it replaced

**Files:** Modify `src/session/line.rs`. Test: `tests/session.rs`, `tests/window.rs`.

**Interfaces:**
- Consumes: `Line::is_chosen`.
- Produces: no new public name. `Line` remembers the text that letters replaced, and where.

- [ ] **Step 1: Write the failing tests.** In `tests/session.rs`:

```rust
#[test]
fn a_completed_name_takes_the_selection() {
    for (name, letters, after) in [
        ("tan", "ta", "tan(1+2)|×3"),
        ("mod", "mo", "mod(1+2,|×3"),
        ("pi", "p", "pi|×3"),
    ] {
        let mut line = Line::new("1+2×3");
        line.edit(&Select { anchor: 0, cursor: 3 });
        for letter in letters.chars() {
            line.edit(&Insert(letter.into()));
        }
        // `p` alone is too short for the list.
        if letters.len() == 1 {
            line.edit(&insert("i"));
        }
        line.edit(&Complete(name));
        let (left, right) = line.text().split_at(line.selection().1);
        assert_eq!(format!("{left}|{right}"), after);
    }
}
```

  - `what_was_replaced_is_forgotten`: after selecting `1+2` in `1+2×3` and typing `ta`, each of these and then `Complete("tan")` gives no `1+2`: `Insert("+")` and then `ta`; moving the cursor to 0 and back to 2; `Backspace` twice and then `ta`. With one `Backspace` and another `a`, it is still `tan(1+2)×3`.
  - `tests/window.rs`, `a_phone_completes_around_a_selection`: in the REPL with `1+2` selected by Ctrl+A, the preedits `t` and `ta`, and a tap on the entry of `tan`: `tan(1+2)`. Without a selection, the preedits `l` and `lo` and a tap on `log` give `log(`.

- [ ] **Step 2: Run them.** Expected: FAIL, with `tan(×3` or similar.

- [ ] **Step 3: Implement.** After each edit, `Line::edit` compares with the line from before, so that `Insert` and the `Write` of the text field are treated alike:
  - It begins to remember if `is_chosen()` was true, the text before and after the selection is unchanged, and only letters are in its place.
  - It goes on while the same text stands before and after, with at least one letter and nothing else in between, and the edit was not `Select`. Otherwise it forgets.
  - `complete` uses what is remembered if the letters begin where it was. It then puts it behind the bracket, and leaves alone what follows. Constants ignore it.

- [ ] **Step 4: Run all tests of the crate, without pictures.** Expected: PASS. `random.rs` too, which types and completes in any order.

- [ ] **Step 5: Commit:** `feat(abacus-app): complete a name around the selection`

### Task 3: Select an item

**Files:** Modify `src/session/line.rs`, `src/ui/display.rs`, `src/ui/curves.rs`, `src/ui/dates.rs`. Test: `tests/session.rs`, `tests/window.rs`.

**Interfaces:**
- Produces: `Line::item_at(&self, at: usize) -> Option<Range<usize>>` and `Line::word_at(&self, at: usize) -> Option<Range<usize>>`, for the character that starts at or contains the byte `at`, or the last one if `at` is the end; `None` only for an empty line. `Look::has_items: bool`, false in programmer mode and for dates, which use `word_at`.

- [ ] **Step 1: Write the failing tests.** In `tests/session.rs`:

```rust
#[test]
fn items_of_a_line() {
    for (text, touched, item) in [
        ("12.5+sin(60)×7", "2.5", "12.5"),
        ("12.5+sin(60)×7", "+", "+"),
        ("12.5+sin(60)×7", "in", "sin(60)"),
        ("12.5+sin(60)×7", "(", "sin(60)"),
        ("12.5+sin(60)×7", ")", "sin(60)"),
        ("12.5+sin(60)×7", "60", "60"),
        ("12.5+sin(60)×7", "", "7"),
        ("2×((1+2)+3)", "(1", "(1+2)"),
        ("√(8)+1", "√", "√(8)"),
        ("√(8)+1", "(", "√(8)"),
        ("2e-3+1", "e", "2e-3"),
        ("2+(1", "(", "("),
        ("2+sin", "sin", "sin"),
        ("1 + 2", " +", "1"),
    ] {
        let at = if touched.is_empty() { text.len() } else { text.find(touched).unwrap() };
        let range = Line::new(text).item_at(at).unwrap();
        assert_eq!(&text[range], item, "{text} at {touched}");
    }
    assert_eq!(Line::default().item_at(0), None);
    let word = Line::new("DEAD_BEEF and 1F").word_at(6).unwrap();
    assert_eq!(word, 0..9);
}
```

  - `tests/random.rs`: for any line and any `at` up to its length, both give a range that is not empty, lies between characters and is inside the line.
  - `tests/window.rs`. The steps of `phone()` are ¼ s, too long for a double tap. Add `quick_phone()`, the same with `with_step_dt(0.03)`, and `press_at(window, at, is_pressed)`, which sends the events of `tap` for one half of it:
    - `a_double_tap_selects_an_item`: `12.5+sin(60)×7` in standard mode, the REPL and a curve, touched twice at the `2`: `(0, 4)` is selected. Twice at the `i` of `sin`: `(5, 12)`. The keyboard is wanted after each. A third tap selects everything.
    - `a_double_click_selects_an_item`: the same with a mouse. A double click whose second press is dragged on selects more, as before.
    - `a_long_press_selects_an_item`: pressed for 1.2 s at the `2`: `(0, 4)` while the finger is down, also after it moves by 2 points, and after it has left.
    - `words_are_selected_in_programmer_mode`: `DEAD and BEEF` in hex, a double tap on `BEEF`.

- [ ] **Step 2: Run them.** Expected: FAIL. The double tap gives `(0, 2)`, and the long press an empty selection.

- [ ] **Step 3: Implement.**
  - `item_at` finds the token there, or the last one before a space. For a name or `√` it takes `item_at_start` from there on. For a bracket it finds the partner, and the name or `√` directly before. Everything else is one token.
  - `edit` in `display.rs` looks at `double_clicked()` and `long_touched()` of the text field. The character is the one under the finger, not the nearest place between two.
  - After a long press, it ignores how the text field moves the selection until no button is down. A temporary value at `line_id()` keeps that.

- [ ] **Step 4: Run all tests of the crate, without pictures.** Expected: PASS.

- [ ] **Step 5: Commit:** `feat(abacus-app): select an item with a double tap or a long press`

### Task 4: A handle at each end

**Files:** Create `src/ui/handles.rs`. Modify `src/ui/display.rs`, `src/ui/mod.rs`. Test: `tests/window.rs`.

**Interfaces:**
- Consumes: the selections of Task 3; `Drawn` of `display.rs`, now visible in `ui`.
- Produces: `handles::show(ctx: &Context, line: &Line, colors: &Colors) -> Option<Action>` in place of `display::handle`, and `handles::is_held(ctx: &Context) -> bool` in place of `display::is_handle_held`, true for any of them. Labels: "Cursor handle" as now, "Start of the selection", "End of the selection".

- [ ] **Step 1: Move the code** without changing what it does. Run `cargo test -p abacus-app --test window handle`. Expected: PASS. Commit: `refactor(abacus-app): move the handle to its own file`

- [ ] **Step 2: Write the failing tests:**
  - `a_selection_has_two_handles`: after a double tap on `12.5`, both labels are there and "Cursor handle" is not. Each is below its end: their painted rings are at least 18 points apart. With a mouse there are none.
  - `each_handle_moves_its_end`: in `12.5+sin(60)×7` with `sin(60)` selected, dragging the start to the left edge of the field selects `12.5+sin(60)`, and then the end to the right edge selects everything. The keyboard is wanted in every frame.
  - `the_ends_never_meet`: dragging the start far to the right of the end leaves the one character before the end selected, and the other way round. Letting go and dragging back works.
  - `close_handles_can_both_be_grabbed`: with one digit of `1234567890` selected, each handle moves only its end.
  - `the_first_end_scrolls_a_long_line`: `1234567890+` 20 times and `7`, with the cursor at the end. A double tap on a number that is visible, then hold its start at the left edge of the field: the start arrives at 0, and the end stays where it was.
  - `an_end_out_of_sight_has_no_handle`: after that, there is a start, but no end.
  - `the_handles_go_away`: as `the_handle_goes_away`, for both.

- [ ] **Step 3: Run them.** Expected: FAIL, since there is only "Cursor handle".

- [ ] **Step 4: Implement.**
  - All three share the code for the grip, the edge and the pace. They differ in the place, the label, and which of `anchor` and `cursor` they move.
  - The dragged end becomes the cursor of `Edit::Select`, the other one the anchor.
  - The rings stay below their ends if these are at least 18 points apart. Otherwise both move outward by the same distance. The area to touch is 44 × 36 as now, but ends in the middle between the two rings.
  - `View::has_handle` covers all of them.

- [ ] **Step 5: Run all tests of the window, without pictures.** Expected: PASS.

- [ ] **Step 6: Commit:** `feat(abacus-app): show a handle at each end of a selection`

### Task 5: The bar

**Files:** Modify `src/ui/handles.rs`, `src/ui/mod.rs`. Test: `tests/window.rs`.

**Interfaces:**
- Consumes: `handles::show` and `handles::is_held`; `Edit::Open`; `Line::is_chosen`.
- Produces: `handles::bar(ctx: &Context, line: Rect, visible: Rect, colors: &Colors) -> Option<Command>`, and `Command::Cut`. Labels: "Brackets", "Cut", "Copy".

- [ ] **Step 1: Write the failing tests:**
  - `a_selection_has_a_bar`: after a double tap on `60` in `12.5+sin(60)×7`, the three labels are there. "Brackets" gives `sin((60))`, "Cut" gives `12.5+sin()×7` and copies `60`, "Copy" copies `60` and leaves the selection and the bar. The keyboard is wanted in every frame of each tap.
  - `the_bar_has_its_reasons`: none with a mouse, with the cursor alone, after a preedit, while a handle is held, or with a menu open. It is back after the handle is let go.
  - `the_bar_fits`: at 360 × 640 and 640 × 360 in standard mode and the REPL, in the REPL with only 200 points visible above the keyboard, and in mini mode at 220 × 200: the bar is inside what is visible, and covers neither the line nor a ring.
  - `a_held_cut_waits`: `1+1=` and a tap on "Cut" in one frame act in that order.

- [ ] **Step 2: Run them.** Expected: FAIL.

- [ ] **Step 3: Implement.** The bar is an `Area` with `Frame::popup`, with the buttons of `keypad::Button` and `without_focus()`, each 36 points high. It stands centered above the selection, moved inside the window, and below the rings if there is no room above. `hide_keyboard` treats a touch on it like one on a handle. `Command::Cut` copies as `Command::Copy` does, and then acts `Edit::Delete`, also in a field.

- [ ] **Step 4: Run all tests of the window, without pictures.** Expected: PASS.

- [ ] **Step 5: Commit:** `feat(abacus-app): offer brackets, cut and copy for a selection`

### Task 6: Pictures, a real page and the documents

**Files:** Modify `tests/window.rs`, `README.md`.

- [ ] **Step 1: Pictures** `selection-dark` and `selection-light`, a phone in standard mode with `sin(60)` selected in `12.5+sin(60)×7`, and `selection-repl-dark`, the REPL with one digit selected. Create only these, and look at each.

- [ ] **Step 2: README.** Extend the line on the handle: a double tap or a long press selects, the handles change it, and `(` or a name goes around it.

- [ ] **Step 3: Try a real page.** Build the web version, and drive it in Chromium with simulated touch: a double tap, a long press (no menu of the browser may open), both handles, each key of the bar, and `(` typed over a selection; upright, on its side, and in mini mode. Check that it is the build just made.

- [ ] **Step 4: The checks, and all pictures.** Expected: PASS, apart from the pictures that failed before.

- [ ] **Step 5: Commit:** `docs(abacus-app): explain how to select by touch`

## After the last task

One review of the whole branch by a fresh reviewer. Then ask the owner before opening a pull request. Its title: `feat(abacus-app): select by touch, and put brackets around a selection`. It closes #71.

The owner tries on a real phone: a long press and a double tap, whether the rings are easy to grab, and `(` from the phone's own keyboard over a selection. Android's keyboard may send it as composed text, which no simulation here shows.
