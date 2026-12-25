# TI calculator mode: design

Written 2026-12-24. "Decided" marks the owner's choices, "call" marks the builder's.

## Why

The owner wants their old TI graphing calculators back, as a mode of Abacus: the real system, from their own ROM, on the
desktop and in the browser. Later it is also the place to try a calculator system of their own. The emulator exists, in
Rust: `ti-emu-m68k`, on top of `m68k-emu`.

## Goals

- A TI-89 or TI-89 Titanium that starts, calculates and remembers everything, like the real one.
- The keys are where they are on the original, but look like the rest of Abacus (decided).
- When 2nd, ◆, ⇧ or alpha is active, each key shows large what it does now (decided).
- The CPU can run faster than the original, for systems that compute a lot (decided).

## Not now

- TI-92, TI-92 Plus and Voyage 200. The emulator runs them, but their wide keyboard needs its own layout. This is the
  next step (call).
- Link cable, sending single programs to the calculator, shades of gray, sound, a debugger.
- Keeping the Titanium's clock right. It stops while the calculator is paused, and is set by hand (call).

## What must not happen

- Labels that do not match what a key does.
- Lost calculator memory: programs and notes in it may be years old.
- A frozen window, or CPU use while the calculator is off or another mode is open.
- Any file of TI in the repository, the packages or the pictures of the tests.
- A changed result, look or saved value in the other modes.

## Approaches

| How the emulator runs | Good | Bad |
|---|---|---|
| **In the window, a little each frame (decided)** | One way for desktop and browser. Tests are exact | A busy program at a high speed falls behind |
| On its own thread | A whole core for heavy programs | Browsers need a second way. More to test |
| A separate app | Abacus stays small | Not a mode of Abacus |

Measured on the owner's PC, for one frame of 60 in a second:

| | Desktop | Browser |
|---|---|---|
| Original speed | 1 ms | 1.5 ms |
| 10 times, starting PedroM | 2 ms | 2.5 ms |
| 10 times, the heaviest loop | 12 ms | 15 ms |

| How Abacus knows that 2nd is active (call) | Good | Bad |
|---|---|---|
| **Read the mark on the calculator's status line (picked)** | Always what the system thinks | Has to know the marks of each system |
| Count the presses | Works with any system | Goes wrong: the Titanium turns alpha lock on by itself on its Apps screen |
| Read the system's memory | Exact | Another address in every version |

## The window

```
┌──────────────────────────────┐
│ ≡  TI-89                  ⋯  │
│ ┌──────────────────────────┐ │
│ │  the screen, 160 × 100   │ │
│ └──────────────────────────┘ │
│ F1    F2    F3    F4    F5   │
│ 2nd   ⇧     ESC  ┌─┐ ⌃ ┌─┐   │
│ ◆     alpha APPS │‹│ ⌄ │›│   │
│ HOME  MODE  CATALOG ⌫  CLEAR │
│ X     Y     Z     T     ^    │
│ =     (     )     ,     ÷    │
│ |     7     8     9     ×    │
│ EE    4     5     6     −    │
│ STO▸  1     2     3     +    │
│ ON    0     .     (−)   ENTER│
└──────────────────────────────┘
```

- **Landscape** (600 or wider, and wider than high): the screen, F1 to F5, the modifiers and the arrows are on the left,
  and the other seven rows on the right, over the full height (decided).
- **Low landscape** (lower than 318, as a phone's browser): there is no title. Both menus are in a strip left of the screen,
  and F1 to F5 are above the other keys on the right. The owner chose this after trying it on a phone.
- **The arrows** are two high keys at the sides, with up and down stacked between them (decided).
- **The screen** is dark on light green, with light and dark themes alike (call). One of its pixels is a whole number of
  pixels of the monitor. Only if that would leave more than a fifth of the width empty is it scaled smoothly instead.
- There is no history or memory list here. "Keep on top" shows the small standard calculator, as from the other modes.
- The title is the name of the model. The menu entry is "TI calculator", also under "Mode at the start". Alt+6 opens it.

### Keys

| Key | 2nd | ◆ | alpha |
|---|---|---|---|
| F1, F2, F3 | F6, F7, F8 | Y=, WINDOW, GRAPH | |
| F4, F5 | | TblSet, TABLE | |
| 2nd, ⇧, ESC | –, –, QUIT | CUT, COPY, PASTE | |
| alpha, APPS | a-lock, switch | | |
| HOME, MODE, CATALOG, ⌫ | CUSTOM, ▸, i, INS | –, _, ∞, DEL | |
| X, Y, Z, T, ^ | LN, SIN, COS, TAN, π | eˣ, SIN⁻¹, COS⁻¹, TAN⁻¹, θ | |
| = ( ) , ÷ | ′ { } [ ] | | A B C D E |
| \| 7 8 9 × | ° ∫ d ; √ | | F G H I J |
| EE 4 5 6 − | ∠ : MATH MEM VAR-LINK | | K L M N O |
| STO▸ 1 2 3 + | RCL " \ UNITS CHAR | | P Q R S U |
| ON 0 . (−) ENTER | OFF < > ANS ENTRY | ≈ on ENTER | V W on 0 and `.`, space on (−) |

- 2nd functions are gold, ◆ functions teal, letters purple. Each has a darker shade for the light theme.
- **At rest,** a key shows its own label large, and the others small at the top.
- **While a modifier is active,** the two labels swap places on each key that it changes: the new one is large, in its
  color, and the key's own is small in its corner. Keys without such a label stay as they are. Nothing is dimmed
  (decided).
- **The four modifier keys** are filled with their color while they are active, and have a border in it while they are not
  (decided). ⇧ has no color of its own, so it takes that of the text. The fill is what Abacus does with 2nd already.
- alpha shows small letters. ⇧ and the lock for capitals show capital letters, since that is what is typed.
- Two keys can be held at the same time with two fingers, since games need that. A finger that slides off lets go.
- Screen readers get the name of each key, with what it does now. The calculator's screen is only a picture to them.

### Which modifier is active

- The system's status line says it. Tried with TI's systems for both models, in about 20 orders of keys: the marks are the same
  and in the same place. PedroM writes words in another place, which are known too.
- A modifier that is held counts as active, even after the system has removed its mark.
- Without a known mark, as in games or in other systems, no labels change.

### The computer's keyboard

- Characters press the key with that label. If it is a second or alpha label, the modifier is pressed first, unless it is
  active already. So `a`, `[` and `<` can simply be typed. Another modifier that is active is ended first. TI's system
  needs about a tenth of a second for each press, so what is typed faster waits. While TI's system shows `BUSY`, text
  waits until it is done, and ON stops it at once and forgets the text.
- Enter, Escape, Backspace and the arrows are themselves. Delete is CLEAR, Home is HOME, End is ON, F1 to F8 are F1 to F8.
  Page Up, Page Down, Shift and Insert are 2nd, ◆, ⇧ and alpha, and can be held. Shift that only makes a character, such
  as `(`, is not passed on.
- Ctrl and Alt shortcuts stay those of Abacus. Tab goes through the keys as elsewhere.

### The ⋯ menu

- **Open a ROM…** Also by dropping a file on the window.
- **Speed:** 1, 2, 5 or 10 times the original.
- **Reset.** It asks first, since everything outside the archive is lost, as when the batteries are taken out.
- **Remove this calculator.** It asks first, too.

## The ROM

- Without a ROM, the mode explains in a few lines what is needed, with two buttons: "Open a ROM…" and "Try PedroM".
- Upgrade files from TI, bare systems and full dumps are read. A bare system that does not name its model is taken for a
  TI-89.
- If a file cannot be used, the reason is shown, and the calculator that was there stays. For a TI-92 or Voyage 200, it
  says that Abacus cannot show that model yet.
- There is one calculator at a time (call). Opening another ROM asks first, since it replaces the memory.
- **PedroM** is a free system. It comes with Abacus for both models (0.1 MB each), under version 2 or later of the GPL,
  with its license in the settings and its source in the repository. It has a command line, but not TI's menus or
  algebra, and Abacus says so.

## Running

- Each frame runs the time since the last one, at most a tenth of a second. After 10 ms of work the frame ends, and the
  rest of the time is dropped. So the calculator becomes slow before the window does.
- It runs only while the mode is open. In another mode, and in a hidden or closed window, it is paused, and goes on from
  the same place. In a hidden window or page, `eframe` only calls `App::logic`, which pauses it.
- The window draws 60 times a second while the calculator is busy, 20 times while it waits for a key, and once a second
  while it is off. A key wakes it at once.

## What is kept

- Two files of their own beside `app.ron`: the ROM as it was opened, and the saved state of 2 to 4 MB. In browsers they are
  in IndexedDB, since the store that Abacus uses there holds only about 5 MB of text.
- `app.ron` gets the speed. Its version becomes 5, and files of versions 1 to 4 load with everything in them.
- The state is written when the window loses the focus, is hidden or closed, and when the mode is left. It is also written
  once the calculator has nothing left to do, but not more than every 5 seconds, and at least every 30 seconds while it
  runs. In browsers, losing the focus covers a change of the tab or the app, while the page lives on to finish writing. A new file
  is written completely before it takes the place of the old one. Only closing the page in the middle of
  work can lose the last seconds, since browsers do not wait.
- A state that cannot be read is kept under another name, as `app.ron` is, and the calculator starts from its ROM. A
  message says so.
- If Abacus is open twice, the window that wrote last goes on, and the other says that it no longer saves.
- If saving fails, for example in a private window, the mode still works and says that nothing will be kept.

## How it works

- **`ti-emu-m68k`** gets one new function, which tells which modifier the status line shows. It belongs there, beside the
  tests with TI's systems, which only run on the owner's computer.
- **`abacus`:** a new module `ti`, beside `session`, holds the calculator without egui: loading, running for a time, keys,
  the labels of each key and its state. New files in `ui` draw the screen and the keys, and turn fingers, mouse and keyboard into keys. A new file
  handles storage, once for files and once for browsers.
- The calculator's keys are drawn by the same code as the others, extended by small labels.
- **`abacus-icons`:** the arrows up, left and right as icons. The text fonts for signs get `⇧ ◆ ⇆ ▸ ∞ ∫ ∠ ≈ ␣ ⁻`.
- **New dependency:** `rfd` for choosing files, since a file cannot be dropped on Wayland or a phone. It is under
  the MIT license. On Windows, Linux and the web it is the only new package, has no C, and brings no second version of
  another. In browsers it uses the browser's own window.
- Nothing here is `unsafe` or can panic. The emulator returns errors for damaged files.

## Before it can be released

Work goes on in a branch with the emulator from its local folder. It cannot be merged before:

1. Both emulator crates, which are under the GPL like Abacus, are public and on crates.io. GitHub's checks and crates.io refuse
   local folders.
2. The format of saved states is fixed. From then on, a newer emulator must read older states.

## Checks

- Labels: each key and modifier, compared with a table that was entered separately. For keys that type a character,
  PedroM must type the character that the label shows.
- The active modifier: with PedroM in every test run, and with TI's systems on the owner's computer.
- In the window, with PedroM: type `12+34*5` by mouse, touch and keyboard; hold two keys; use each modifier; change the
  mode and come back; close and open; choose a wrong, a damaged and a huge file; drop a file.
- Random keys, files and saved states never crash it.
- Saving: typing something, then losing the focus, keeps it, on the desktop and in a browser.
- Files: a state that is damaged, a full disk, and a stop in the middle of writing never lose the last good state.
- Pictures, only with PedroM: light and dark, each modifier, upright, landscape and the smallest window.
- Idle: no CPU use in another mode, and nearly none while the calculator is off.
- The browser version by hand on a phone, with the owner's ROM.

## Done when

1. The owner's TI-89 and Titanium systems calculate in Abacus, on Windows and in a browser, and are still there with
   their memory after closing.
2. Every label that is shown large is what the key does.
3. The other modes are unchanged.
4. The owner approves the screenshots.
