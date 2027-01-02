# Z80 TI calculators: design

Written 2027-01-02, for #46. "Decided" marks the owner's choices, "call" marks the builder's.

## Why

The TI-82 to TI-86 are the calculators that most people remember from school. Abacus runs the TI-89 family already. This
adds the calculators with a Z80 processor, and starts with the TI-84 Plus (decided).

## Goals

- A TI-84 Plus and a TI-84 Plus Silver Edition that start, calculate, draw graphs and remember everything. The two differ
  only in their amount of memory and a few numbers.
- They open from a copy of the owner's calculator, or from an update of its system from TI (`.8Xu`), which is easier to
  get.
- They are models like the others in the mode *TI calculator*, with the same menus, files and speeds (call).
- The emulator is a library of its own, `ti-emu-z80`, next to `ti-emu-m68k` (decided).

## Not now

- The other models. Next are the TI-83 Plus and its Silver Edition, which are mostly the same machine, then the TI-82, 83,
  85 and 86. The TI-84 Plus C has another screen, and the CE has another processor.
- Link cable, USB and sending single programs to the calculator. Until then, a program has to be in the copy already, or be
  typed in.
- Shades of gray, which some games make by switching pixels fast. They flicker.
- A system to try without a ROM. See "Without a ROM".
- Keeping the calculator's clock right, as with the Titanium.

## What must not happen

- Any file, text or picture of TI's system in a repository, a package or a test. That includes an image that joins TI's
  system with other code.
- Lost calculator memory, also if the processor library is replaced later.
- A crash or an endless loop from a damaged file, a damaged state or a wild program.
- A changed look, file or behavior of the four models that exist.

## Approaches

| How to get a Z80 TI calculator | Good | Bad |
|---|---|---|
| **Own machine around the processor `iz80`, with TilEm as the reference (decided)** | All Rust, so it works in the browser. Same shape as `ti-emu-m68k` | The machine is ours to write |
| Bind TilEm itself | Complete and proven | C in the build, which the browser version must not have |
| Build on super-calculator-lite | Has several models | Made for its own app, not published as a library |
| Own processor too | Full control | Much work before anything runs. Possible later (decided) |

| How Abacus hosts a second emulator (call) | Good | Bad |
|---|---|---|
| **`Ti` can hold either emulator (picked)** | One mode for menus, files, questions and typing | A change to code that works |
| A second mode next to it, as for HP | Nothing old changes | About a thousand more lines that do the same |

## What was tried

A throwaway program ran `iz80` with the hardware that TilEm describes, on the owner's two images with system 2.55. It is
not kept.

| Question | Result |
|---|---|
| Does it start? | Yes, both models. They calculate, draw a graph, switch off and on again |
| Is `iz80` fast enough? | Six seconds of drawing a graph took 0.15 to 0.24 s here, natively. The browser was not measured |
| Can the emulator know that 2nd or alpha is active? | Yes, from one byte of the system's memory. Right for 2nd, alpha and alpha lock |
| Is an update enough? | Yes, joined with the published BootFree, which is the boot page of the owner's images to the byte. Every screen was the same as with the image |
| Does the archive work? | Yes, on both models |
| What if there is only the boot page? | BootFree says that no system is loaded, without anything of TI |

Not tried: other versions of the system, a boot page of TI, and games.

## The library `ti-emu-z80`

It is a new member of the workspace in `ti-emu-rs`, with the same license and strict lints, and it works like its sibling: it
runs only when told to, never looks at the computer's clock, and gives an error for a bad file instead of a panic.

- **Same names where they mean the same:** `Calculator`, `CalculatorModel`, `RomImage`, `KeyMask`, `Modifier`,
  `DisplayBuffer`, `Error`. Shared code is not moved to a third crate yet. Two users are too few to know its shape (call).
- **`CalculatorModel`** has `Ti84Plus` (1 MB) and `Ti84PlusSe` (2 MB). Differences are numbers in one table, so the
  TI-83 Plus can follow.
- **`KeyMask`** has the 50 keys of the calculator. **`Modifier`** is 2nd, alpha or alpha lock.
- **The screen** is 96 × 64, and blank while it is switched off.

### The processor

`iz80` is used in one private module only, and does not show in the public interface. Our own processor could take its
place there (decided). Four things need care:

- **It does not tell reading an instruction from reading data.** The TI-84 Plus forbids running some memory. The module
  knows where the instruction starts, and the machine compares addresses. In the trial, it raised no false alarm.
- **It does not advance while it sleeps.** The machine moves the time to the next event itself. This also makes a waiting
  calculator cost almost nothing.
- **It runs on after a HALT with interrupts off,** as soon as an interrupt waits. A real one stays halted, so the module holds
  the interrupt back.
- **Its saved form is its own.** Our state writes the registers in our layout, and checks them when it loads. So another
  processor can read old states, and a damaged one cannot cause the one panic in `iz80`. The version of `iz80` is pinned
  exactly, since this depends on its internals.

### The machine

One small module for each part, with TilEm's description as the reference and credit to it in the README: memory pages and
their protection, flash, screen, keyboard, interrupts and timers, clock, the MD5 helper, and the remaining ports. Link and USB
ports answer "no cable".

- Time is counted for each instruction, with the extra delays of memory and screen. The processor runs at 6 or 15 MHz, as
  the system chooses. A higher speed in Abacus does not speed up timers, as in the sibling.
- Writing to flash takes its time, since systems wait for it. The archive and the applications live there, so flash is a part
  of the state.
- Keys that are pressed together show up as on the real keyboard, with its false extra keys.
- An unknown port reads as 0. It never stops the calculator.
- The state has a version, the model and a checksum, as in the sibling. It holds the flash, so it does not need the ROM.

### Which modifier is active

TI's system keeps it in one byte at a fixed address, which it documents for programmers. For the TI-89, reading memory was
rejected because the address changes with every version. Here it has stayed the same, as far as I know, but only 2.55 was tried (call). It only counts while the
register that the system keeps at its own flags points there. In a game that uses it otherwise, no labels change.

### Opening a file

| File | How it is known | What is done |
|---|---|---|
| Copy of a calculator | 1 MB or 2 MB, with a system in it. Size gives the model | Used as it is |
| Update `.8Xu` | TI's header, with the mark of the TI-84 Plus | Joined with BootFree |
| Anything else | | An error that says what is wrong. An update for another calculator is named as that |

- An update does not say whether it is for the Silver Edition, and works for both. Abacus takes the model that is selected
  in the title, or else the TI-84 Plus.
- Each line of an update has a checksum, and each page must be one that a system may use. TI's signature is not checked.
- The system only starts if a mark says that it was installed completely. The joined image gets that mark.
- An empty certificate is made valid, as TilEm does.

### BootFree

BootFree is a free replacement for the boot page by Benjamin Moody. Its notice allows copies as long as the notice stays.
Its README asks not to *distribute* images that join it with TI's system, and allows making them for personal use. So:

- The library contains BootFree's page for each model, its source and its notice. Abacus lists the notice under *About*.
- The join happens on the owner's device, in memory. Abacus keeps the file as the owner opened it, never the joined
  image, and has no way to export one.
- Before it is added, its license text and where the files come from are checked again at the source.

## In Abacus

### One mode, two emulators

- Abacus gets its own `TiModel` for all six models. `Ti` holds one of the two emulators and answers for it, so the window
  no longer names the types of `ti-emu-m68k`.
- This is a change of its own, without any visible difference, before the new models are added. The existing tests and pictures
  must pass as they are.
- The models have the ids `ti-84plus` and `ti-84plus-se`, and files named after them. In the browser, each gets a table of its
  own, added like the ones before. What is kept for other models is not touched.

### Keys

The keyboard has the same shape as that of the TI-89: five keys, two rows of three next to the arrows, and seven rows of five.
So the present layouts are used, upright, in landscape and in a low window.

| Key | 2nd | alpha |
|---|---|---|
| Y=, WINDOW, ZOOM, TRACE, GRAPH | STAT PLOT, TBLSET, FORMAT, CALC, TABLE | F1 to F5 |
| 2nd, MODE, DEL | –, QUIT, INS | |
| ALPHA, X,T,θ,n, STAT | A-LOCK, LINK, LIST | |
| MATH, APPS, PRGM, VARS, CLEAR | TEST, ANGLE, DRAW, DISTR, – | A B C |
| x⁻¹ SIN COS TAN ^ | MATRIX SIN⁻¹ COS⁻¹ TAN⁻¹ π | D E F G H |
| x² , ( ) ÷ | √ EE { } e | I J K L M |
| LOG 7 8 9 × | 10ˣ u v w [ | N O P Q R |
| LN 4 5 6 − | eˣ L4 L5 L6 ] | S T U V W |
| STO▸ 1 2 3 + | RCL L1 L2 L3 MEM | X Y Z θ " |
| ON 0 . (−) ENTER | OFF CATALOG i ANS ENTRY | space : ? SOLVE on 0 . (−) ENTER |

- They look and act as on the TI-89: the large label is what the key does now. Colors stay Abacus's own, gold for 2nd
  and purple for letters.
- From the computer's keyboard, digits, signs and letters type what they say. Small letters become capitals, since the
  system has no small ones at rest. Enter, Backspace (DEL), Escape (CLEAR) and the arrows do the obvious (call).

### Without a ROM

The start page of these models asks for a file and says which ones work. It does not offer a system to try, since there is no
PedroM for them. KnightOS is free and could take that place, but was not tried. That is a follow-up, if it works (call).

## Checks

- **In the library:** small Z80 programs of our own, with their source, for each part of the machine: paging,
  protection, flash, timers, sleep, keyboard, screen. Random bytes as ROM, update and state must give an error or run, and
  never panic or hang. A state that is saved and loaded goes on exactly as without it.
- **BootFree alone** must start and show its message. This is the one real program that the tests on GitHub can run.
- **With TI's system:** ignored tests read `TI_84_PLUS_ROM`, `TI_84_PLUS_SE_ROM` and `TI_84_PLUS_UPDATE`. They calculate, draw,
  archive a variable, switch off and on, and compare the update with the image.
- **The processor:** the known test program ZEXALL as an ignored test, to run when `iz80` is updated or replaced. `iz80`
  passed it here.
- **In Abacus:** the tests of the window for the new models use a small test system of our own. AGENTS.md gets the names of the
  new variables. Speed in the browser is measured before the release, and the keys are tried on a real phone.

## Order

1. `ti-emu-rs`: the library `ti-emu-z80`, and its release on crates.io by the owner.
2. `abacus-project`: `Ti` for two emulators, with nothing new to see. This does not depend on step 1.
3. `abacus-project`: the two models.

Steps 1 and 2 are separate plans, and step 3 belongs to the plan of step 2.
