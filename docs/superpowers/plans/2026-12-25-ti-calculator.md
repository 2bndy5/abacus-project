# TI Calculator Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a mode to Abacus that runs a real TI-89 or TI-89 Titanium from the owner's ROM, with keys that show what they do now, and that remembers everything.

**Architecture:** `ti-emu-m68k` emulates the calculator and tells which modifier its status line shows. A new module `abacus::ti`, which never mentions `egui`, holds the calculator, its keys and labels, the pacing of typed text and the files. `ui/ti.rs` draws it, `ui/ti_input.rs` turns fingers, mouse and keyboard into keys, and `App` runs it a little in each frame.

**Tech Stack:** Rust stable, edition 2024; `egui`/`eframe` 0.38, `serde`, `ron` as before; `ti-emu-m68k` from its local folder; `web-time` (already in the lock file); `rfd` 0.18 (new). Tests: `egui_kittest`, `proptest`.

**Spec:** [2026-12-24-ti-calculator-design.md](../specs/2026-12-24-ti-calculator-design.md)

## Global Constraints

- `ti` never mentions `egui`. No `unwrap`, `expect`, `panic!` or `unsafe` outside tests. Every public item has a doc comment.
- No file of TI, no picture or text of TI's screens in any repository. Checksums are fine. Pictures only show PedroM.
- What the other modes calculate, show and save stays the same. Their tests pass unchanged, and `saved-1.ron` to `saved-4.ron` load with everything in them.
- 10 ms of work for each frame at most, and 0.1 s of the calculator's time. 60, 20 or 1 frames a second when it is busy, waits or is off. Nothing runs in another mode or a hidden window.
- 2nd is `#FCC85C`, ◆ `#3FD0BF`, letters `#B3A5FF` in the dark theme; `#8A5200`, `#00857A`, `#6A4CE2` in the light one. The screen is `#1A2118` on `#C3CFAE` in both.
- `rfd` has `default-features = false, features = ["xdg-portal"]`, and no other package is new on Windows, Linux or the web. No C.
- Never change the character of an existing icon.
- Work on `feat/ti-calculator` here and on `init-impl` in `C:\dev\ti-emu-rs`. No push, no pull request: the CI cannot see the local emulator.
- Never run the app on the owner's own files. If it must run, copy `%APPDATA%\abacus` away first and put it back byte for byte.

"Run the checks" means these pass with no warnings: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings`, `cargo test`. In `ti-emu-rs`: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo doc --no-deps`.

## Facts from trying it

- TI's OS loses alpha if the next key comes less than about 50 ms after it. Down 50 ms and up 50 ms always worked. PedroM takes any speed.
- The mark of a modifier shows about 10 ms after the key.
- When the calculator is off, it is asleep and its screen is blank. A second of that costs 0.3 ms.
- Saving or loading a state of 2.4 to 4.5 MB takes 3 to 6 ms on the desktop.
- eframe calls `App::save` every 30 seconds and at the end. In browsers it also does so when the page loses the focus and before it closes. On the desktop it does not when the window loses the focus.

## Review Focus

1. Abacus open twice, as two windows or two tabs: the older one must not write its old state over the newer one. (Task 5)
2. The window loses the focus or is minimized while a key is down: the key must not stay down, and the state must be written, also if no more frame is drawn. (Task 9)
3. Alpha lock is on and the owner types `7`, or letters are typed faster than the calculator takes them: exactly the typed characters arrive, in order. (Task 4)
4. Another ROM is opened while the first is still loading, or the program stops between writing the ROM and the state: the old state must never run with the new ROM. (Tasks 5 and 9)
5. A slow computer at 10 times the speed: the window and its menu still react, and the calculator only becomes slower. (Tasks 4 and 9)

## File Structure

```
C:\dev\ti-emu-rs\ti-emu-m68k\
  src/status.rs                 new: which modifier the status line shows
  tests/modifier.rs             new
crates/abacus-icons/            arrows up, left, right; ten signs
crates/abacus/
  assets/pedrom/                new: two systems, their notice and their source
  src/ti/mod.rs                 new: the calculator: opening, running, keys, typed text
  src/ti/keys.rs                new: the table of keys, and what each shows
  src/ti/store.rs               new: the format of the files, and the desktop's files
  src/ti/store_web.rs           new: the same in IndexedDB
  src/files.rs                  keeping copies, shared by both
  src/session/{mod,saved}.rs    the mode, the speed, version 5
  src/ui/ti.rs                  new: places, screen, keys, start page, menu
  src/ui/ti_input.rs            new: fingers, mouse and keyboard
  src/ui/{mod,keypad,theme,settings}.rs
  tests/ti.rs  tests/ti_store.rs  tests/ti_window.rs  tests/saved-4.ron    new
```

---

### Task 1: Which modifier is active

**Files (in `C:\dev\ti-emu-rs`):** Create `ti-emu-m68k/src/status.rs`, `ti-emu-m68k/tests/modifier.rs`. Modify `ti-emu-m68k/src/{lib,calculator}.rs`, `ti-emu-m68k/README.md`.

**Interfaces (produces):**

```rust
pub enum Modifier { Second, Diamond, Shift, Alpha, AlphaLock, CapitalLock }   // Copy, Eq, Hash, Debug
impl<D: M68kDebugger> Calculator<D> {
    /// Which modifier the status line of the system shows. `None` for no mark or an unknown one.
    pub fn modifier(&self) -> Option<Modifier>;
}
```

- [ ] **Step 1: Write the failing tests.** For PedroM on both TI-89 models, after each order of keys (each tapped, then 0.3 s):

| Keys | Modifier |
|---|---|
| none; 2nd 2nd; ◆ ◆; ⇧ ⇧; alpha ×3; 2nd alpha alpha; alpha `=`; 2nd `=` | `None` |
| 2nd; ⇧ 2nd | `Second` |
| ◆; 2nd ◆ | `Diamond` |
| ⇧; 2nd ⇧ | `Shift` |
| alpha | `Alpha` |
| alpha alpha; 2nd alpha; 2nd alpha `=` | `AlphaLock` |
| ⇧ alpha | `CapitalLock` |

  The same table as an ignored test with TI's OS for the Titanium (`examples/TI89Titanium_OS.89u`, on the home screen, where "none" and all that ends a lock is `AlphaLock` before the first HOME) and for the TI-89 (file named by `TI_89_ROM`). Also: a new calculator, one that is off, and every TI-92 model give `None`.
- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k --test modifier`. Expected: does not compile.
- [ ] **Step 3: Implement.** Compare the last six pixel rows with a list of marks as text (`#` and space): TI's at columns 34 to 49, PedroM's at columns 41 to 60. All pixels of that area must match, including the light ones. TI's OS 2.09 and the Titanium's OS have the same marks. Print the area after each order of keys to get them.
- [ ] **Step 4: Run** the tests, and the ignored ones with TI's systems. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: tell which modifier key is active`

### Task 2: Icons and signs

**Files:** Create `crates/abacus-icons/svg/{chevron-up,chevron-left,chevron-right}.svg` and ten drawings in each of `signs/regular/` and `signs/semibold/`. Modify `characters.txt`, `signs/signs.txt`, `README.md`, and what `icon-builder` writes.

**Interfaces (produces):** `icons::{CHEVRON_UP, CHEVRON_LEFT, CHEVRON_RIGHT}` as E029, E02A, E02B. The signs `⇧ ◆ ⇆ ▸ ∞ ∫ ∠ ≈ ␣ ⁻` (21E7, 25C6, 21C6, 25B8, 221E, 222B, 2220, 2248, 2423, 207B).

- [ ] **Step 1: Write the failing test** in `icon-builder`, beside those for the present signs: both sign fonts have all 17 characters, each with ink inside its width.
- [ ] **Step 2: Run** `cargo test -p icon-builder -p abacus-icons`. Expected: the new characters are missing.
- [ ] **Step 3: Draw them.** The chevrons are `chevron-down.svg` turned. Signs follow the line widths of the present ones.
- [ ] **Step 4: Run** `cargo run -p icon-builder`, the tests, and `cargo run -p icon-builder -- preview target/icons.png`. Look at the picture. Expected: pass; the drawings of the old icons unchanged.
- [ ] **Step 5: Run the checks and commit** `feat(abacus-icons): add three arrows and ten signs`

### Task 3: The keys and what they show

**Files:** Create `src/ti/{mod,keys}.rs`, `tests/ti.rs`. Modify `Cargo.toml`, `src/lib.rs`, `tests/licenses.rs`, `assets/libraries.txt`, `assets/library-licenses.txt`.

**Interfaces (produces):**

```rust
pub enum Face { Text(Cow<'static, str>), Icon(&'static str) }          // Icon: from abacus_icons
pub enum Role { Second, Diamond, Letter }
pub struct Label { pub face: Face, pub name: &'static str }          // name: for screen readers
pub struct TiKey {
    pub mask: KeyMask, pub own: Label,
    pub second: Option<Label>, pub diamond: Option<Label>, pub letter: Option<char>,
}
pub const FUNCTIONS: [TiKey; 5];        // F1 to F5
pub const MODIFIERS: [[TiKey; 3]; 2];   // 2nd ⇧ ESC, ◆ alpha APPS
pub const ARROWS: [TiKey; 4];           // left, up, down, right
pub const MAIN: [[TiKey; 5]; 7];        // HOME to ENTER
/// What a key shows now. The colors follow from the roles, and `None` is the key's own label.
pub struct Shown {
    pub large: (Face, Option<Role>),
    pub left: Option<(Face, Option<Role>)>, pub right: Option<(Face, Option<Role>)>,
    pub name: String,
}
impl TiKey { pub fn shown(&self, active: Option<Modifier>) -> Shown; }
/// The key and the modifier that type a character. `None` if no key does.
pub fn key_for(character: char) -> Option<(KeyMask, Option<Modifier>)>;
```

- [ ] **Step 1: Write the failing tests:**
  - The whole table of the design, entered separately in the test as one string for each modifier in the order of the window, against `shown(..).large`.
  - At rest, 2nd labels are on the left, ◆ labels and letters on the right. `7` under `Second` shows `∫` large as `Second`, `7` left without a role, and `G` right as `Letter`. Under `Alpha`, it shows `g` large, `∫` left, `7` right.
  - `Alpha` and `AlphaLock` give `a`; `Shift` and `CapitalLock` give `A`. X, Y, Z, T, HOME and the digits without a letter are the same under all of those as at rest.
  - F4 under `Second`, CLEAR under all, and the arrows under all are the same as at rest. alpha under `Second` shows `a-lock`; 2nd under `Diamond` shows `CUT`.
  - The names under each modifier are unique among all keys.
  - `key_for`: every one-character label gives its key and modifier; `a` is `Alpha`, `A` is `Shift`; `x` is X alone and `X` is X with `Shift`; `i` and `d` are letters; `*`, `/`, `-` and `'` stand for `×`, `÷`, `−` and `′`; a space is `Alpha` with (−); `é` and a line break give `None`.
- [ ] **Step 2: Run** `cargo test -p abacus-app --test ti`. Expected: does not compile.
- [ ] **Step 3: Implement**, with `ti-emu-m68k = { path = "../../../ti-emu-rs/ti-emu-m68k", version = "0.1.0" }`. The licenses test leaves out the two emulator crates, as it does with `abacus`, since they are the owner's under the same license.
- [ ] **Step 4: Run** the tests, `cargo test -p abacus-app --test licenses` and the wasm clippy. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: describe the keys of the TI-89`

### Task 4: The calculator

**Files:** Modify `src/ti/mod.rs`, `tests/ti.rs`, and `.gitattributes` (`*.tib` and `*.bz2` are binary). Create `assets/pedrom/{pedrom89.tib,pedrom89ti.tib,pedrom.txt,pedrom-src.tar.bz2}`, copied from `ti-emu-rs/ti-emu-m68k/tests/roms`.

**Interfaces (consumes):** Tasks 1 and 3. **Produces:**

```rust
pub enum Pace { Busy, Waiting, Off }
pub struct Ti { /* private */ }
impl Ti {
    pub const MOST: usize = 8 << 20;                                  // bytes of a file
    pub fn open(rom: Arc<[u8]>) -> Result<Self, String>;              // the reason, for the owner
    pub fn pedrom(model: CalculatorModel) -> Result<Self, String>;    // Ti89 or Ti89Ti
    pub fn rom(&self) -> &Arc<[u8]>;
    pub fn model(&self) -> CalculatorModel;
    pub fn load(&mut self, state: &[u8]) -> Result<(), String>;       // keeps the speed that was set
    pub fn state(&self) -> Vec<u8>;
    pub fn reset(&mut self) -> Result<(), String>;
    pub fn set_speed(&mut self, times: u32);                          // 1, 2, 5 or 10
    /// Runs for some seconds, until `go_on` says no. It is asked every 2 ms of the calculator's time.
    pub fn run(&mut self, seconds: f64, go_on: impl FnMut() -> bool);
    pub fn pace(&self) -> Pace;
    /// The keys that are down now. Presses and releases what has changed.
    pub fn hold(&mut self, keys: KeyMask);
    pub fn tap(&mut self, keys: KeyMask);
    /// Types a character once the ones before are through. `false` if no key has it.
    pub fn type_character(&mut self, character: char) -> bool;
    /// Taps a key with a modifier, such as F6, in the same queue.
    pub fn type_key(&mut self, key: KeyMask, modifier: Option<Modifier>);
    pub fn active(&self) -> Option<Modifier>;                          // held keys first
    pub fn screen(&self) -> &DisplayBuffer;
    /// Whether something has happened since the last `set_kept` that is worth keeping.
    pub fn is_changed(&self) -> bool;
    pub fn set_kept(&mut self);
}
```

- [ ] **Step 1: Write the failing tests,** with PedroM on both models, started once and then loaded from that state:
  - Typing `12+34*5` and ENTER shows 182. The screens are stored as text in `tests/ti-screens/` and looked at.
  - Every character that `key_for` knows, typed in one go in groups of 15, appears in order, as a stored text screen that was looked at. The same with alpha lock on before, and while 2nd is active.
  - `7`, `a`, `B`, `[`, `7` arrive in that order at a speed of 1 and of 10.
  - A character waits while the calculator runs a program that does not look at its keys, and none is lost up to 200. More are refused.
  - On a system without marks (a hand-made ROM), `a` gives alpha and then the key, and never hangs.
  - `active` is `Second` while 2nd is held, also after `=`, and `None` after letting go.
  - `run` with `go_on` that says no at the first question ends within 2 ms of the calculator's time.
  - `pace` is `Waiting` after the start, `Off` a second after 2nd ON, and `Busy` during a loop and for 0.5 s after a key.
  - `is_changed` is `false` after `set_kept` and 60 s of waiting, and `true` after a key.
  - Errors in words: a TI-92 dump says "Abacus cannot show the TI-92 yet"; a text file, a cut ROM and 9 MB of anything give a reason. A bare system without a model is a TI-89. With the owner's ROMs, ignored: both start.
  - Random keys, holds, characters, resets, states and cut or changed files never panic (`proptest`, 64 cases, under 20 s).
- [ ] **Step 2: Run** the tests. Expected: does not compile.
- [ ] **Step 3: Implement.** The queue of typed keys takes a step in each slice of `run`:

```text
idle, and a character waits that needs modifier W (or none):
  A = active()
  A satisfies W                 -> tap the key, take the character off the queue
  tried 3 times, or W pressed once and the system shows no marks -> the same
  A is some other modifier      -> tap the key that ends it (2nd, ◆, ⇧, or alpha for all three alpha states)
  A is none                     -> tap W
after each tap: down 50 ms, then up 50 ms, then idle
```

  `Alpha` is satisfied by `Alpha` and `AlphaLock`, `Shift` for a letter by `Shift` and `CapitalLock`, none only by none. `is_changed` becomes true with a key, or after 0.5 s without sleep.
- [ ] **Step 4: Run** the tests, and the ignored ones with the owner's ROMs. Expected: pass. Read the stored screens.
- [ ] **Step 5: Run the checks and commit** `feat: run a TI-89 in Abacus`

### Task 5: Keeping the calculator

**Files:** Create `src/ti/store.rs`, `tests/ti_store.rs`. Modify `src/files.rs`.

**Interfaces (produces):**

```rust
pub struct Kept { pub rom: Vec<u8>, pub state: Option<Vec<u8>> }
pub enum Event {
    /// What was there. `None` if nothing is kept yet.
    Loaded(Option<Kept>),
    /// Another window has written since. This one no longer writes.
    Taken,
    /// It cannot be read or written, and why.
    Failed(String),
}
pub struct Store { /* private */ }
impl Store {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self;        // the owner's; loads at once
    pub fn in_folder(folder: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self;   // not on the web
    pub fn replace(&self, rom: Arc<[u8]>);      // writes the ROM and drops the old state
    pub fn save(&self, state: Vec<u8>);
    pub fn refuse(&self);                       // the state cannot be used: keep it under another name
    pub fn remove(&self);                       // both files
    pub fn receive(&self) -> Option<Event>;
    pub fn finish(&mut self);                   // waits until all is written; nothing on the web
}
```

  Files: `ti-rom` is the ROM as it was opened. `ti-state` is `ABTI`, one byte for the version (1), the 64-bit FNV-1a sum of its ROM, a 64-bit count that grows with each write, and the emulator's state; numbers are big-endian.

- [ ] **Step 1: Write the failing tests,** in a folder of their own:
  - Nothing there gives `Loaded(None)`. A ROM and a state come back from a new `Store`.
  - The state of another ROM is not given out. After `replace`, no state is.
  - Two stores on one folder: the first writes, the second writes, the first writes again. The first gets `Taken`, and the second's state is there.
  - A state that is cut or has another version is kept as `ti-state-unread-1`, and `refuse` does the same; up to 20, and the same content once.
  - A file left from a stopped write (`ti-state.new`) changes nothing. A folder that cannot be written gives `Failed`, and the old files are whole.
  - A file that is there but cannot be read gives `Failed`, and later writes do not replace it.
  - After `finish`, everything is on the disk. Many saves in a row write the last one, not all.
- [ ] **Step 2: Run** `cargo test -p abacus-app --test ti_store`. Expected: does not compile.
- [ ] **Step 3: Implement** with one thread and a channel. A write goes to `<name>.new`, is synced and then renamed. Before a write of the state, the header of the file that is there must have the count that this store knows. `keep_damaged` and this share one function in `files.rs` that finds a free name. `Store::new` uses `eframe::storage_dir("abacus")`; without a folder it fails like an unwritable one.
- [ ] **Step 4: Run** the tests. Expected: pass, also those of `keep_damaged`.
- [ ] **Step 5: Run the checks and commit** `feat: keep the calculator between runs`

### Task 6: The mode and its settings

**Files:** Modify `src/session/{mod,saved}.rs`, `src/ui/{mod,settings}.rs`, `tests/{session,random,window}.rs`. Create `tests/saved-4.ron`.

**Interfaces (produces):** `Mode::TiCalculator`; `Settings::ti_speed: u32`, by default 1, and in range only 1, 2, 5 and 10 (others become 1). `mode_name` gives "TI calculator".

- [ ] **Step 1:** Before any change, write `tests/saved-4.ron` with the present code, from a session with an entry of each kind, a memory, a graph and changed settings, as was done for `saved-3.ron`.
- [ ] **Step 2: Write the failing tests:**
  - `saved-4.ron` loads with everything in it, and a speed of 1. Mode and speed come back from version 5.
  - The menu entry, Alt+6 and "Mode at the start" open the mode. The line, history and memory of the other modes are the same after a visit, and typing there changes no line.
  - "Keep on top" from this mode shows the standard keys, and going back returns to it.
- [ ] **Step 3: Run** the tests. Expected: they fail for the missing mode.
- [ ] **Step 4: Implement.** The mode is apart, as graphing is, and `Action::Edit` does nothing in it. `VERSION` becomes 5. Until Task 7, the mode shows only its title.
- [ ] **Step 5: Run** the tests. Expected: pass. Only the pictures with the settings change; look at them.
- [ ] **Step 6: Run the checks and commit** `feat: add a mode for a TI calculator`

### Task 7: The screen and the keys

**Files:** Create `src/ui/ti.rs`, `tests/ti_window.rs`. Modify `src/ui/{mod,keypad,theme}.rs`.

**Interfaces (consumes):** Tasks 3, 4 and 6. **Produces:**

```rust
// ui/ti.rs
pub struct Places { pub screen: Rect, pub keys: Vec<(&'static TiKey, Rect)> }   // all 50 keys
pub fn places(rect: Rect) -> Places;                       // below or beside the header
pub fn screen(ui: &mut Ui, rect: Rect, ti: &Ti, texture: &mut Option<TextureHandle>, colors: &Colors);
/// Draws the keys. Returns those that were pressed without a pointer, by Enter, Space or a screen reader.
pub fn keys(ui: &mut Ui, places: &Places, ti: &Ti, down: KeyMask, colors: &Colors) -> KeyMask;
// ui/theme.rs
Colors { second, diamond, letter: Color32, .. }
// ui/keypad.rs, on Button
pub fn corners(self, left: Option<(Label, Color32)>, right: Option<(Label, Color32)>) -> Self;
pub fn tint(self, color: Color32, is_active: bool) -> Self;   // border, or fill with a contrasting text
pub fn colored(self, color: Color32) -> Self;                 // the large label
pub fn down(self, is_down: bool) -> Self;                     // drawn as pressed
// ui/mod.rs, on App, for the tests
pub fn with_ti(self, ti: Ti) -> Self;                          // keeps nothing
pub fn ti(&self) -> Option<&Ti>;
```

- [ ] **Step 1: Write the failing tests,** with PedroM from a stored state:
  - `places`: 50 keys that do not overlap and lie inside, at 340×580, 300×460, 720×580, 800×360 and 1920×1080. From 600 wide and wider than high, the seven rows are right of the screen over the full height; else below. Keys are at least 20 high at 300×460 and 32 at 340×580.
  - One pixel of the calculator is a whole number of the monitor's pixels, at 1, 1.25, 1.5 and 2 pixels per point, unless more than a fifth of the width would stay empty.
  - Each key is found by its name. With 2nd active, `F6` is there and `F1` is not; 2nd is marked as chosen.
  - Colors: the four modifier keys have a border of their color at rest. An active one is filled with it, as is alpha in both locks. No other key changes its fill, and nothing is dimmed. ⇧ has the color of the text.
  - No label is cut off or leaves its key at 300×460, under each modifier (`painted`).
  - Every character of the labels is in Selawik or our signs, without egui's own fonts.
  - The contrast of the three colors on a key is at least 4.5 in both themes, and so is the text on the filled ones.
  - Pictures: dark and light at rest; each of the six modifiers, dark; landscape 800×360; 300×460.
- [ ] **Step 2: Run** `cargo test -p abacus-app --test ti_window`. Expected: does not compile.
- [ ] **Step 3: Implement.** Heights as in the approved mockup: header 40, screen 208 at 320×200 with a margin of 4 above and below, the other ten rows share the rest with gaps of 2. Corner labels have 9 points, the large one `min(19, max(14, 0.42 × height))`, smaller for more than three letters, and stands at the bottom. The left part in landscape is 332 wide. The texture is made again only if the screen or the colors changed; `NEAREST` for whole pixels, else `LINEAR`.
- [ ] **Step 4: Run** the tests and look at every picture beside the mockup. Expected: pass; pictures of the other modes unchanged.
- [ ] **Step 5: Run the checks and commit** `feat: draw the TI-89 and its keys`. Send the pictures to the owner and carry on.

### Task 8: Fingers, mouse and keyboard

**Files:** Create `src/ui/ti_input.rs`. Modify `src/ui/mod.rs`, `tests/ti_window.rs`.

**Interfaces (consumes):** Tasks 4 and 7. **Produces:**

```rust
#[derive(Default)]
pub struct TiInput { /* fingers, mouse and keys that are down */ }
impl TiInput {
    /// Follows this frame's events, in order, and presses and releases keys. Returns shortcuts of Abacus.
    pub fn follow(&mut self, ctx: &Context, places: &Places, is_covered: bool, ti: &mut Ti) -> Vec<Command>;
    pub fn let_go(&mut self, ti: &mut Ti);          // of everything
    pub fn down(&self) -> KeyMask;
}
```

- [ ] **Step 1: Write the failing tests:**
  - `12+34*5` and ENTER give 182 by clicks, by touches, and by the keyboard (text events and Enter).
  - A press and release within one frame is a key. Two fingers on 2nd and `=` hold both. A finger or the mouse that slides off lets go, and does not press the next key. A touch that arrives after the browser's `pointerdown` presses once.
  - Enter, Escape, Backspace, arrows, Delete, Home, End, F1 to F5, Page Up, Page Down and Insert press ENTER, ESC, ⌫, arrows, CLEAR, HOME, ON, F1 to F5, 2nd, ◆ and alpha while they are down. The computer's own repeats are ignored. F6 to F8 are 2nd with F1 to F3.
  - Shift tapped alone is ⇧. Shift with an arrow holds ⇧ until Shift is up. Shift with `(` types only `(`.
  - Ctrl+C, Alt+1 and Alt+6 do not reach the calculator. Tab goes through the keys, and then Enter and Space press the one with the focus.
  - With a menu, a question or the settings open, nothing reaches the calculator, and Escape closes that. A key that was down before is let go.
  - A phone's keyboard never opens in this mode.
- [ ] **Step 2: Run** the tests. Expected: they fail.
- [ ] **Step 3: Implement.** Work on `input.events` in order and compare places with `Places`, not with egui's responses, since those join all fingers into one. Fingers win while any is down. `type_keys` hands over to this in the mode. ⇧ goes down with the first named key that comes with Shift, or as a tap when Shift goes up and nothing came in between.
- [ ] **Step 4: Run** the tests. Expected: pass, also those of the other modes.
- [ ] **Step 5: Run the checks and commit** `feat: use the TI-89 by touch, mouse and keyboard`

### Task 9: Opening, running and saving

**Files:** Modify `src/ui/{mod,ti,settings}.rs`, `Cargo.toml`, `assets/libraries.txt`, `assets/library-licenses.txt`, `tests/ti_window.rs`.

**Interfaces (consumes):** all before. **Produces:** `Command::Ti(TiCommand)` with `enum TiCommand { Pick, Pedrom(CalculatorModel), Speed(u32), Reset, Remove, Answer(bool) }`; `App::with_ti_store(self, store: Store) -> Self` for the tests; `App::open_ti(&mut self, ctx: &Context, bytes: Vec<u8>)`, which the picker, a dropped file and the tests use.

- [ ] **Step 1: Write the failing tests,** each with a store in a folder of its own:
  - Without a ROM: a text and the buttons "Open a ROM…" and "Try PedroM". The second offers "TI-89" and "TI-89 Titanium", says that it has no menus or algebra of TI, and starts it. The title is then the model's name.
  - Type, close (`save` and `on_exit`), start again: the same screen, without starting anew. The same after another mode, after `focused = false`, and after `logic` alone with a minimized window. A key that was down at that moment is up.
  - Typing and then waiting writes once within 6 s, and not again in the next 60 s. A busy calculator is written every 30 s.
  - Opening a second ROM asks; "Cancel" keeps the calculator, "Replace" starts the new one, and the old state is gone. A wrong, a cut and a 9 MB file show the reason and keep the calculator. A dropped file does the same as an opened one, and is ignored in other modes. A file that is opened while the first is loading waits for it, then asks.
  - Reset and Remove ask first. Reset starts the system again, and Remove shows the start page and leaves no file.
  - Speed 1, 2, 5 and 10 are in the menu with a mark at the present one, and come back after closing.
  - A state that cannot be used starts from the ROM and says so. `Taken` and `Failed` show their message until it is closed, and the calculator goes on.
  - Nothing runs in another mode, with the small window, or minimized: the calculator's clock stands still, and no frame is asked for. After a pause of an hour it runs at most 0.1 s in the first frame.
  - Frames asked for: at once when busy, after 50 ms when waiting, after 1 s when off; then a frame may run 1 s, so that its clock is right. A key wakes it in the same frame.
  - The settings show PedroM's notice, and where its source is.
- [ ] **Step 2: Run** the tests. Expected: they fail.
- [ ] **Step 3: Implement.** The store is opened when the mode is first shown, and nothing is written before `Loaded`. `App::save` writes the state if `is_changed`, which covers the 30 seconds, the end, and browsers. The rest is the change of the focus, `logic` when the window is not visible, leaving the mode, and 5 s after the last write once it is not busy. The budget uses `web_time::Instant`. The picker runs `rfd::FileDialog` on its own thread, and `AsyncFileDialog` with `spawn_local` on the web; both answer through a channel and wake the window. The size is checked before reading where the file system tells it.
- [ ] **Step 4: Run** the tests, `UPDATE_LICENSES=1 cargo test -p abacus-app --test licenses`, and compare the lock file: only `rfd` is new, and Apple's second `objc2-uniform-type-identifiers`. Expected: pass.
- [ ] **Step 5: Run the checks and commit** `feat: open, run and keep a TI calculator`

### Task 10: Browsers, the real program and documents

**Files:** Create `src/ti/store_web.rs`. Modify `src/ti/store.rs`, `Cargo.toml`, `README.md`, `crates/abacus/README.md`, `AGENTS.md`, the design (what turned out different).

**Interfaces:** `store_web::Store` has the functions of Task 5 without `in_folder`. Database `abacus`, store `ti`, with the keys `rom`, `state` and `state-unread-1` to `-20`; the values are the bytes of Task 5's files.

- [ ] **Step 1: Implement** the store. The check of the count and the write are in one transaction, so that two tabs cannot pass each other. The format is the code of Task 5. A page that is hidden (`document.hidden`) does not run the calculator.
- [ ] **Step 2: Try it** in a page with PedroM, built and served from `target/web`, after checking that it is the new build. Each must hold: type, reload, still there; type, switch the tab, close the page, still there; two tabs, and the older one says `Taken`; a private window says that nothing is kept; choose and drop a file; at 10 times the speed the menu still reacts; nothing runs while hidden. Read the console: no errors.
- [ ] **Step 3: Try the real program** on Windows with a copy of the data folder, and the owner's TI-89 and Titanium ROMs: calculate, close, start, still there; no CPU use over 20 s in another mode, and less than 1 % while it is off. Put the folder back and compare it. Run `cargo test -- --skip pictures` on Linux if WSL is there, else say that it was not done.
- [ ] **Step 4: Documents:** the mode, its keyboard and a picture with PedroM in `crates/abacus/README.md`; the ROM and that Abacus has none of TI; where the files are, in `AGENTS.md`.
- [ ] **Step 5: Run the checks and commit** `feat: keep the TI calculator in browsers`, and `docs: describe the TI calculator`

---

## Before merging

- One fresh reviewer has read both branches, and the important findings are fixed.
- The owner has tried it on a phone with their ROM, and approved the screenshots from the final build.
- Both emulator crates are on crates.io, the dependency has no path, and the format of saved states is fixed.
