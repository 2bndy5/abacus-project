# TI-92 Plus and Voyage 200 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show the TI-92 Plus and the Voyage 200 in the TI calculator mode, with all 77 keys in every window.

**Architecture:** `ti-emu-m68k` learns the status line of the wide screens. In Abacus, `ti/keys.rs` gets a second key table, `ui/ti_wide.rs` places it (two pages, or all at once), and drawing, input and storage take the model as a parameter.

**Tech Stack:** Rust 2024, `egui` 0.38, `ti-emu-m68k`, `egui_kittest`, `proptest`. No new dependency.

**Spec:** [2026-12-31-wide-ti-calculators-design.md](../specs/2026-12-31-wide-ti-calculators-design.md)

## Global Constraints

- The rules of `AGENTS.md` in each repository. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests; every public item has a doc comment.
- Nothing of TI in any repository: no ROM, picture or text of its system. The pictures of modifier marks in `status.rs` follow the existing ones.
- The TI-89 and the Titanium look and behave as before: their snapshots and tests stay unchanged.
- Branch `claude/optimistic-newton-bplq8l` in both repositories. No pull request unless the owner asks.
- Until `ti-emu-m68k` 0.2 is published, run cargo in Abacus with `--config 'patch.crates-io.ti-emu-m68k.path="/home/user/ti-emu-rs/ti-emu-m68k"'`. Do not commit that override or the `Cargo.lock` it changes.
- "The checks" are: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings`, `cargo test --no-fail-fast -- --color=always --skip pictures`.
- The owner's ROMs, only for ignored tests: `TI_92_PLUS_ROM` and `TI_V200_ROM` name the two files in `/root/.claude/uploads/9db667c5-faa6-5ef9-88ca-0dc335d42cae/`.

## Review Focus

1. ✋ is active and text is typed: every character arrives, none is swallowed. (Task 4)
2. PedroM for the Voyage 200 is closed and opened again: it is still a Voyage 200 with its memory. (Task 3)
3. A browser that already has version 3 of the database: the old calculators are still there, and the new ones can be saved. (Task 3)
4. The page changes, or the window turns, while a finger is on a key: the key does not stay down. (Task 6)
5. `é` is typed on the computer: nothing happens, rather than an accent that waits for the next letter. (Task 2)

## Files

```
ti-emu-m68k/src/status.rs        marks at a width of 240, Modifier::Hand
crates/abacus/assets/pedrom/     pedrom9x.tib, pedromv2.tib
crates/abacus/src/ti/keys.rs     table of the wide models; lookups take the model
crates/abacus/src/ti/{mod,store}.rs, src/store.rs, src/store_web.rs
crates/abacus/src/ui/ti_wide.rs  new: places of the wide keys, and the switch
crates/abacus/src/ui/{ti,ti_input,ti_mode,ti_menu,mod}.rs
crates/abacus/src/session/{mod,saved}.rs   the page, version 10
```

---

### Task 1: The status line of the wide screens (ti-emu-rs)

**Files:** Modify `ti-emu-m68k/src/status.rs`, `src/calculator.rs` (doc comments of `modifier` and `is_busy`), `README.md` if it lists this gap. Test: `tests/modifier.rs`.

**Produces:** `Modifier::Hand` ("The next key goes with the hand key."). `Calculator::modifier()` and `is_busy()` work for `Ti92Plus` and `TiV200`.

- [ ] **Step 1: Write the failing tests.** Replace `wide_models_show_no_modifier`. `check` takes the table of orders as a parameter.

```rust
/// The wide models have no alpha. PedroM takes the hand for it.
const WIDE_ORDERS: [(&[KeyMask], Option<Modifier>); 8] = [
    (&[], None),
    (&[SECOND], Some(Modifier::Second)),
    (&[SECOND, SECOND], None),
    (&[DIAMOND], Some(Modifier::Diamond)),
    (&[SHIFT], Some(Modifier::Shift)),
    (&[SHIFT, SHIFT], None),
    (&[HAND, SECOND], Some(Modifier::Second)),
    (&[SHIFT, KeyMask::Q], None),
];
```

  `pedrom_shows_the_active_modifier_on_wide_models`: `WIDE_ORDERS` on both models, plus `[HAND]` → `Alpha`, `[HAND, HAND]` → `None`.
  Ignored `ti_os_shows_the_active_modifier_on_the_ti92_plus` and `…_on_the_voyage_200` (from `TI_92_PLUS_ROM`, `TI_V200_ROM`): `WIDE_ORDERS`, plus `[HAND]`, `[SECOND, HAND]`, `[SHIFT, HAND]`, `[DIAMOND, HAND]` → `Hand`, `[HAND, HAND]` → `None`, then `check_busy`. Start: 45 s, tap ESC, DIAMOND, Q, wait 3 s, CLEAR.
- [ ] **Step 2:** `cargo test -p ti-emu-m68k --test modifier` fails: no `Hand`.
- [ ] **Step 3: Implement.** Give `Marks` and the busy mark the screen width they belong to. TI, 240 wide: `left: 47, width: 22`; the TI-89's pictures of Second, Diamond and Shift, and Hand:

```
""
"                 ###"
"                    #"
"                 ## #"
"                # # #"
"                 ###"
```

  This was measured on both systems. PedroM, 240 wide: the TI-89's marks unchanged (`left: 41, width: 20`). Busy, 240 wide: left 220, the first 20 columns of `BUSY`.
- [ ] **Step 4:** The same command passes, and with both variables set and `-- --include-ignored ti92_plus voyage_200` too. Then `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- [ ] **Step 5: Commit** `feat(ti-emu-m68k)!: tell the active modifier on the TI-92 Plus and Voyage 200`.

### Task 2: The keys and their labels

**Files:** Modify `src/ti/keys.rs`, and its callers in `src/ti/mod.rs`, `src/ui/ti.rs`. Icon ✋ as `hand`: append `E02F hand` to `characters.txt` (check that it is free), add its SVG, run `cargo run -p icon-builder`. Signs the fonts lack go to `signs/`. Test: `tests/ti.rs`, `tests/ti_window.rs`.

**Produces:**
- `pub const fn is_wide(model: CalculatorModel) -> bool` — `Ti92Plus` and `TiV200`.
- `pub fn all(model: CalculatorModel) -> impl Iterator<Item = &'static TiKey>` — 50 or 77.
- `pub fn find(model: CalculatorModel, mask: KeyMask) -> Option<&'static TiKey>`
- `pub fn key_for(model: CalculatorModel, character: char) -> Option<(KeyMask, Option<Modifier>)>`

- [ ] **Step 1: Write the failing tests.** `every_key_shows_what_it_does_now` gets a wide twin with the tables of the spec, typed in separately. Also:

```rust
#[test]
fn wide_models_differ_in_five_keys() {
    let labels = |model| keys::all(model).map(|key| key.shown(Some(Modifier::Diamond)).name).collect::<Vec<_>>();
    let [plus, v200] = [labels(CalculatorModel::Ti92Plus), labels(CalculatorModel::TiV200)];
    assert_eq!((plus.len(), v200.len()), (77, 77));
    assert_eq!(plus.iter().zip(&v200).filter(|(a, b)| a != b).count(), 5);
}

#[test]
fn wide_characters_have_their_keys() {
    let key = |character| keys::key_for(CalculatorModel::TiV200, character);
    assert_eq!(key('q'), Some((KeyMask::Q, None)));
    assert_eq!(key('Q'), Some((KeyMask::Q, Some(Modifier::Shift))));
    assert_eq!(key(' '), Some((KeyMask::SPACE, None)));
    assert_eq!(key('['), Some((KeyMask::COMMA, Some(Modifier::Second))));
    assert_eq!(key('|'), Some((KeyMask::K, Some(Modifier::Second))));
    assert_eq!(key('≤'), Some((KeyMask::D0, Some(Modifier::Diamond))));
    // Its label is on E, but that only waits for the next letter.
    assert_eq!(key('é'), None);
}
```

  `every_sign_can_be_written` loops over all four models.
- [ ] **Step 2:** `cargo test -p abacus-app --test ti` (with the override) fails to compile.
- [ ] **Step 3: Implement.** Dead keys get a flag in `Label`, so that `key_for` passes over them; so do `d`, `i` and other labels that already must not be typed as letters. Names of dead keys: "Acute accent", "Diaeresis", "Circumflex", "Grave accent", "Tilde", "Cedilla".
- [ ] **Step 4:** Tests pass; TI-89 tests changed only by the added argument.
- [ ] **Step 5: Commit** `feat(abacus-app): add the keys of the TI-92 Plus and Voyage 200`.

### Task 3: Opening and keeping the models

**Files:** Copy `pedrom9x.tib` and `pedromv2.tib` from `ti-emu-m68k/tests/roms` to `assets/pedrom`. Modify `src/ti/mod.rs`, `src/ti/store.rs`, `src/store.rs`, `src/store_web.rs`, `src/ui/ti_mode.rs`, `src/ui/ti_menu.rs`. Test: `tests/ti.rs`, `tests/ti_store.rs`, `tests/ti_window.rs`.

**Produces:**
- `ti::MODELS: [CalculatorModel; 4]` = Ti89, Ti89Ti, Ti92Plus, TiV200. Ids `ti-92plus`, `ti-v200`.
- `Ti::open_as(rom: Arc<[u8]>, model: CalculatorModel) -> Result<Ti, String>`: `model` is used if the ROM does not name one.
- `store::TI92PLUS`, `store::TIV200`: files `ti-92plus-rom`, `ti-92plus-state`, `ti-v200-rom`, `ti-v200-state`; tables `ti-92plus`, `ti-v200`.

- [ ] **Step 1: Write the failing tests.**
  - `pedrom_starts_as_every_model`: for each of `MODELS`, `Ti::pedrom(model).unwrap().model() == model`; it types `12+34*5` and ENTER, and the screen shows 182 (new files in `tests/ti-screens`, made with PedroM).
  - `a_kept_pedrom_stays_a_voyage_200`: save PedroM for the V200 in a folder, open a new window on it, expect the model `TiV200`, the same screen and no message.
  - `models_keep_independent_files` runs for all four.
  - `files_that_cannot_be_used_say_why` stays as it is: the original TI-92 is still refused.
- [ ] **Step 2:** They fail.
- [ ] **Step 3: Implement.** `index(model)` in `ti_mode.rs` becomes the position in `ti::MODELS`. `activate` opens a slot with `open_as(rom, self.selected)`. `DB_VERSION` becomes 4; the upgrade already creates only the missing tables. `ti_menu::MODELS` lists all four as "TI-89", "TI-89 Titanium", "TI-92 Plus", "Voyage 200". The start page says "This runs a real TI-89, TI-89 Titanium, TI-92 Plus or Voyage 200."
- [ ] **Step 4:** The checks pass. By hand in Chromium: make a calculator with a build of `main`, open this build on the same origin, find it there, add a Voyage 200, reload, find both.
- [ ] **Step 5: Commit** `feat(abacus-app): open TI-92 Plus and Voyage 200 ROMs`.

### Task 4: Typing on the wide models

**Files:** Modify `src/ti/mod.rs`, `src/ui/ti_input.rs`. Test: `tests/ti.rs`, `tests/ti_window.rs`.

**Consumes:** `key_for(model, character)`, `is_wide`, `Modifier::Hand`.

- [ ] **Step 1: Write the failing tests.**
  - `wide_models_type_what_is_typed`: with PedroM as both models, `"abQz 7(,["` arrives as typed (screens in `tests/ti-screens`). PedroM has no `|` on 2nd K, so signs on letters are only tried with TI's systems.
  - `typing_ends_the_hand_first`: tap `HAND`, type `ab`; PedroM shows `ab` and `active()` is `None`.
  - Ignored `the_wide_systems_of_ti_type_too`, for both ROMs: the same after `HAND`, comparing the screen with that of a calculator where `ab` was typed without it. Also each character that `key_for` knows changes the entry line.
  - `computer_keys_of_the_wide_models`: F6 holds `KeyMask::F6` with no 2nd, Insert holds `HAND`, Home types Q with ◆. On the TI-89, F6 still is 2nd F1.
  - The `proptest` `nothing_crashes_it` picks one of the four models.
- [ ] **Step 2:** They fail.
- [ ] **Step 3: Implement.** The key that ends or starts a modifier depends on the model: on wide ones `Hand`, `Alpha`, `AlphaLock` and `CapitalLock` belong to `KeyMask::HAND`. A held `HAND` counts as `Hand`. `named` takes the model.
- [ ] **Step 4:** The checks pass, and the ignored tests with the ROMs.
- [ ] **Step 5: Commit** `feat(abacus-app): type on the TI-92 Plus and Voyage 200`.

### Task 5: The places of the keys, and the page

**Files:** Create `src/ui/ti_wide.rs`. Modify `src/ui/ti.rs`, `src/session/mod.rs`, `src/session/saved.rs`. Test: in `ti_wide.rs`, `tests/session.rs`.

**Produces:**
- `session::TiPage { Numbers, Letters }`, `Default` = `Numbers`; `Settings::ti_page: TiPage`; `VERSION` = 10.
- `ti::places(rect: Rect, model: CalculatorModel, page: TiPage) -> Places`; `Places` gets `switch: Option<Rect>`, `None` for the TI-89 and when all keys are there.
- `ti_wide::places(rect: Rect, page: TiPage, model: CalculatorModel) -> Places`.

- [ ] **Step 1: Write the failing tests.** With the sizes of `everything_has_its_place`:
  - no two of header, screen, switch and keys overlap, and all are inside;
  - for (720, 580) and (1920, 1080): 77 keys, each mask once, no switch, for both pages alike;
  - else: a switch; Numbers has 51 keys, Letters 73; the masks of both together are all 77;
  - keys that are on every page (F1 to F8, 2nd, ⇧, ESC, ◆, ✋, APPS, arrows, MODE, ⌫, CLEAR) are in the same place on both;
  - for (340, 580): D5 is in the same row and column of ten rows and five columns as on the TI-89; every key is at least 32 wide and 30 high.
  - For (300, 460) at least 28 × 20, and for low windows at least 27 × 21.
  - A saved session keeps `Letters`; `saved-7.ron` loads with `Numbers`.
- [ ] **Step 2:** They fail.
- [ ] **Step 3: Implement** the three layouts of the spec with `keypad::cell` and `keypad::dpad`. Limits: all keys from 600 wide, wider than high and 420 high, left part 50 %; other landscape, left part 45 %; title as a strip below `LOW_WINDOW`. The screen's height comes from the model's `display_geometry()`, and is cut before the rows get lower than `LOW`.
- [ ] **Step 4:** The checks pass.
- [ ] **Step 5: Commit** `feat(abacus-app): lay out the wide keyboard of the TI-92 Plus`.

### Task 6: Drawing the keys and the switch

**Files:** Modify `src/ui/ti.rs`, `ti_wide.rs`, `ti_mode.rs`, `ti_input.rs`, `mod.rs`. Test: `tests/ti_window.rs`, new snapshots.

**Consumes:** `Places::switch`, `Settings::ti_page`.

- [ ] **Step 1: Write the failing tests.** The helper `pedrom_as(model)` starts and calculates like `pedrom()`.
  - `the_switch_changes_the_page`: labels "Numbers" and "Letters", the first toggled; `Q` is not there; after a click on "Letters" it is, and `settings().ti_page == TiPage::Letters`.
  - `a_page_that_goes_away_lets_go`: a finger holds 7, another taps "Letters"; `held()` is empty. The same when the window becomes 800 × 360 while a letter is held.
  - `no_label_is_cut_off` also for both wide models, both pages, all sizes, for none, Second, Diamond and Shift.
  - `only_active_modifier_keys_are_filled`: ✋ is filled after it was tapped.
  - Pictures `ti-92-{numbers,letters,letters-light,second,diamond,landscape,low,smallest}.png`.
- [ ] **Step 2:** They fail.
- [ ] **Step 3: Implement.**
  - The switch: two halves with "123" and "abc", drawn as `keypad::Button::marked`, as the bits of programmer mode are. A click gives `Command::Act(Action::Change(settings))`.
  - `Ti::places` is asked with the page of this frame. `TiInput` drops fingers, the mouse and nothing else when a key's place is gone.
  - A key narrower than 40 has no corners at rest. With a modifier it has its own label in one corner, and the large label shrinks to the width of the key less 4, down to 6.5.
- [ ] **Step 4:** The checks pass. `UPDATE_SNAPSHOTS=1 cargo test -p abacus-app --test ti_window pictures`; look at each new picture. `git status` shows no changed TI-89 picture but the start page and menu.
- [ ] **Step 5: Commit** `feat(abacus-app): show the TI-92 Plus and Voyage 200`.

### Task 7: Labels that the home screen did not confirm, and the README

**Files:** Modify `src/ti/keys.rs`, `crates/abacus/README.md`, `README.md`. Test: `tests/ti.rs`.

- [ ] **Step 1:** Ignored test `labels_of_ti_do_something`, for both ROMs: in the program editor or with text in the entry line, OPEN, NEW, CUT, COPY, PASTE and DEL each change the screen as their label says (compare before and after; write nothing of the screen to the repository).
- [ ] **Step 2:** Run it with the ROMs. Take out each label that it does not confirm, there and in the table of the spec.
- [ ] **Step 3:** README: the four models, the switch, the keys Home, Insert and F6 to F8 on wide models, and that a lock of capitals does not show. Add `ti-92-letters.png`.
- [ ] **Step 4:** The checks pass in both repositories.
- [ ] **Step 5: Commit** `docs(abacus-app): describe the TI-92 Plus and Voyage 200`, and push both branches.

### After it: for the owner

1. Release `ti-emu-m68k` 0.2 by merging its branch and the pull request of `release-plz`.
2. Then set `ti-emu-m68k = "0.2.0"` in `crates/abacus/Cargo.toml`, update `Cargo.lock`, and the CI can pass.
3. Try it on a phone.
