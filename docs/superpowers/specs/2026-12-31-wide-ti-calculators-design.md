# TI-92 Plus and Voyage 200: design

Written 2026-12-31. "Decided" marks the owner's choices, "call" marks the builder's. It extends the
[design of the TI calculator](2026-12-24-ti-calculator-design.md), whose rules still hold.

## Why

The emulator already runs both models, and the owner has the system of each. Only a layout was missing: they have 77 keys
instead of 50, with a whole typewriter keyboard, and the window is 340 × 580.

## Goals

- Both models in the menu, each with its own ROM and memory, and with PedroM to try them.
- Every key can be reached in an upright window, and F1 to F8 always at once (decided).
- When 2nd, ◆ or ⇧ is active, each key still shows large what it does now.

**Not now:** the original TI-92, a mark for the lock of capitals, typing `é` and other accents, dragging with ✋ by mouse.

**What must not happen:** a changed look, label or saved memory of the TI-89 and the Titanium; any file, picture or text of TI
in the repository.

## Approaches

| | Good | Bad |
|---|---|---|
| **F1 to F8 stay, the lower six rows are one of two pages (decided)** | Large keys, digits where the TI-89 has them | A tap to change the page |
| F keys in a menu too | One row more | TI's menus and the V200's Apps screen need F keys all the time |
| Letters and digits at once, stacked | No pages | About 14 rows, too low to tap in the standard window |

## Upright

```
 F1  F2  F3  F4  F5  F6  F7  F8     8 keys
 2nd   ⇧   ESC    ‹  ⌃  ›           as on the TI-89, with ✋ in place of alpha
 ◆     ✋  APPS   ‹  ⌄  ›
 [123|abc]   MODE    ⌫    CLEAR     the switch has the width of two keys
 ───── 123 ─────    ──────── abc ────────
 SIN COS TAN LN ^    1 2 3 4 5 6 7 8 9 0
 =   (   )   ,  ÷    Q W E R T Y U I O P
 X   7   8   9  ×    A S D F G H J K L ,
 θ   4   5   6  −    Z X C V B N M ( ) =
 STO 1   2   3  +    +  −  ×  ÷  ^  (−)          6 keys
 ON  0   .  (−) ENTER  ON θ STO space . ENTER    6 keys
```

- The switch looks like that of programmer mode: the chosen half has a line below it. Only a tap changes it. The choice is
  saved (decided). It starts with 123 (call).
- Digits, operators, brackets, X, θ, STO, ON and ENTER are on both pages.
- A finger that holds a key lets go of it when the page changes (call).

## Landscape

Changed after the owner had tried it: the keys had too much of the window.

- **All 77 keys, no pages:** the title, then the screen as large as fits, then six rows of keys with a third of the height. At
  the left, ten columns wide: F1 to F8, the two rows with modifiers and arrows, then `Q…P`, `A…L θ`, `Z…M ⌫ space` with a
  space of two keys. At the right, five columns wide: `SIN COS TAN LN ^`, `= ( ) , ÷`, `MODE 7 8 9 ×`, `CLEAR 4 5 6 −`,
  `STO 1 2 3 +`, `ON 0 . (−) ENTER`. For windows at least 600 wide and wider than high, from a height of 540 on.
- **Lower, as a phone on its side:** pages. At the left title, screen and the two rows with modifiers. At the right eight
  rows: F1 to F8, the switch row and the page. The screen gets the width that ten keys do not need. Below 310, the title is
  a strip, as on the TI-89.
- **Between 420 and 540:** whichever of the two has the larger screen.

## Labels

Tried on both systems (2.09 and 3.10), key by key. "Dead" keys put an accent on the next letter.

| Keys | 2nd |
|---|---|
| Q W E R T Y U I O P | ? ! é(dead) @ # ▸ ü(dead) i ô(dead) _ |
| A S D F G H J K L θ | à(dead) ß ° ∠ GREEK & ∞ \| " : |
| Z X C V B N M = | CAPS © ç(dead) ≠ ′ ñ(dead) ; \ |
| 0 1 2 3 4 5 6 7 8 9 | < EE CATALOG CUSTOM Σ MATH MEM ∫ d x⁻¹ |
| . (−) + − × ÷ ^ | > ANS CHAR VAR-LINK √ ] π |
| ( ) , SIN COS TAN LN | { } [ SIN⁻¹ COS⁻¹ TAN⁻¹ eˣ |
| ESC APPS ⌫ STO ENTER ON | QUIT ⇆ INS RCL ENTRY OFF |

| Keys | ◆ |
|---|---|
| Q W E R T Y | HOME Y= WINDOW GRAPH TblSet TABLE |
| S F K O P N | SAVE FORMAT KEY OPEN UNITS NEW |
| X C V | CUT COPY PASTE |
| = 0 . ENTER ⌫ | ≠ ≤ ≥ ≈ DEL |
| APPS | FLASH on the TI-92 Plus, DESKTOP on the Voyage 200 |
| 7, LN, 9, ^ | only on the Voyage 200: log, log, root, root |

- OPEN, NEW, CUT, COPY, PASTE are from the system's own F1 menu, and DEL is as on the TI-89. The plan tries those that did nothing visible on
  the home screen. A label that a test does not confirm is left out.
- Letters are shown as capitals, as they are printed, though they type small ones. ⇧ does not change them (call).
- **Keys narrower than 48** show no small labels at rest. While a modifier is active, they show the new label large, as small as it
  has to be, and their own in the corner (call, told to the owner).

## Modifiers

- Both systems of TI draw the marks of the TI-89, 13 pixels further right, and `BUSY` at 220. PedroM draws its marks in the same place
  as on the TI-89. `ti-emu-m68k` learns this, for the 240 pixels wide screens.
- ✋ has a mark too. While it is active, **TI's system swallows the next key**, so typed text must end it first. It becomes `Modifier::Hand`.
  PedroM takes ✋ for alpha. The ✋ key is filled for both.
- 2nd+Z locks capitals, but nothing on the screen says so. Then a small letter from the computer's keyboard arrives as a capital. This is a known gap.

## The computer's keyboard

As on the TI-89, but letters are keys of their own and capitals need ⇧. F6 to F8 are keys of their own. Home is ◆ Q, Insert is ✋, space is
the space key. Typing never depends on the page that is shown.

## What is kept

- Two more pairs of files, `ti-92plus-*` and `ti-v200-*`. In browsers, two more tables need version 4 of the database.
- `app.ron` gets the page, and version 10.
- PedroM for the Voyage 200 does not name its model, so a kept ROM is opened as the model of its slot.

## Before it can be released

`ti-emu-m68k` 0.2 must be on crates.io. Until then the branch only builds with a local override, so the CI cannot pass.

## Checks

- Labels against a table entered separately. Characters: PedroM types letters, digits and common signs; it lacks the signs on letters. With `TI_92_PLUS_ROM` and `TI_V200_ROM`, TI's systems do too.
- Every key once in landscape, and reachable upright on at least one page, without overlaps, at all sizes of the TI-89's test.
- Pictures with PedroM: both pages, dark and light, 2nd and ◆, landscape, low, smallest. The TI-89's pictures stay the same.
- The owner tries it on a phone and approves the pictures.
