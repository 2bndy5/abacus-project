# Date calculator: design

For people who want to know how long it is between two days, or which day it is some time before or after another.
It completes the modes that Windows Calculator has, apart from currency. Issue
[#44](https://github.com/2bndy5/abacus-project/issues/44).

"(call)" marks a choice made while writing this, not by the owner.

## Goals

- The time between two dates, in years, months and days, and in days alone.
- The date that is some years, months and days after or before another, with its weekday.
- A form, as in Windows.

## Not now

- Currency. It has a design of its own.
- Times of day, time zones, and with them daylight saving time.
- Other calendars, working days and holidays.
- History and memory (call). The form shows all that went into the answer.

## What must not happen

- A date that can be read two ways, such as `3/4/2026`.
- A day that was changed without a word, such as 31 February to 28 February.
- An hour that is lost or won, and moves the answer by a day.
- Changes to the line, `ans` or history of the other modes.

## Approaches

| How it is used | Good | Bad |
|---|---|---|
| **Form (picked by the owner)** | Familiar, and hard to get wrong | Nothing can be calculated in the fields |
| Typed line | Like the rest of Abacus, with `ans` and history | `2026-12-27` is a subtraction already, so it needs a new syntax |

| Where the calendar lives | Good | Bad |
|---|---|---|
| **Own small crate (picked)** | Can be tested alone, and runs on the Pico, as the other libraries do | One more crate |
| `jiff` for everything | Least work | Changes 31 February to 28 February without telling. It is only used for today's date |

## The window

```
┌──────────────────────────────┐   ┌──────────────────────────────┐
│ ≡  Difference ⌄              │   │ ≡  Add or subtract ⌄         │
│ From                         │   │ From                         │
│ [ 27 Dec 2026        ] [▦]   │   │ [ 31 Jan 2027        ] [▦]   │
│ To                           │   │ ( Add )  ( Subtract )        │
│ [ 1 Mar 2027         ] [▦]   │   │ Years    Months    Days      │
│                              │   │ [ 0  ]   [ 1  ]    [ 0  ]    │
│ 2 months, 2 days             │   │ Sunday, 28 February 2027     │
│ 64 days                      │   │ February has no day 31       │
└──────────────────────────────┘   └──────────────────────────────┘
```

- The menu gets one entry, "Date". The form is chosen from the title, as the kind is in the converter (call).
- `▦` opens a month with its days to press, with keys for the month and the year before and after, and "Today".
  Weeks start on Monday (call).
- A field takes `2026-12-27`, `27 Dec 2026` and `Dec 27, 2026`, with short or whole English month names. After
  Enter, Tab or a click elsewhere, it shows `27 Dec 2026`.
- What is not a date is explained: "Write a date as 2026-12-27 or 27 Dec 2026". While it is typed, the last answer
  goes away.
- Both forms start with today, no time to add, and "Add".
- A right-click or Ctrl+C copies the main answer.
- Everything fits the smallest window, and phones on their side.

## The rules

- **Calendar:** the Gregorian one, for the years 1 to 9999, also before it was introduced. For a date before
  15 October 1582 a note says so: "Counted with today's calendar, which began in 1582".
- **Difference:** as many whole months as fit from the earlier date, then the days that are left. Twelve months are a
  year. The end day is not counted, as in Windows. The order of the dates does not matter. The same day is "Same date".
- **Parts of 0** are left out. "1 day" and "2 days" are told apart.
- **Adding:** first the years and months, then the days. A day that the month does not have becomes its last one, and
  a note says so: "February has no day 31". The note is there for a difference too, when it was needed.
- **Subtracting** does the same in the other direction.
- **Outside of the years 1 to 9999** there is no answer: "The years go from 1 to 9999".
- An amount is a whole number of up to 7 digits. An empty one is 0.
- **Today** is the local date of the computer, read when the app starts and when "Today" is pressed. The
  time zone matters only for this.

## Shared with the other modes

- The mode is saved and can be the one at the start. The dates are not saved, since yesterday's "today" would mislead
  (call).
- File version 6, since an older Abacus does not know the mode. `saved-5.ron` is added.
- Alt+7, `#date` in the address, and `abacus date` open it. The others keep their digits (call).
- Keep on top shows the small standard keypad, as from the converter.

## How it works

- `abacus-dates`: new crate, no-std with `alloc`, no dependencies. It has dates, their weekdays and names, reading and
  writing them, adding, and differences.
- `session` gets the state of both forms, without egui. It is told what today is, so tests always have the same day.
- `ui/dates.rs` draws the forms. The fields use the one text field of the window, as the ranges of a graph do.
- Only the app asks for the local date, with `jiff` (picked by the owner). It brings no C on any system. If it cannot
  find the time zone, today is the date in UTC (call).

## Before the release

crates.io lets a workflow publish only crates that exist. So the owner has to publish `abacus-dates` once by hand and
allow the workflow there, before the release pull request is merged.

## Done when

1. 27 Dec 2026 to 1 Mar 2027 shows "2 months, 2 days" and "64 days".
2. 31 Jan 2027 plus 1 month shows "Sunday, 28 February 2027" and its note.
3. Both forms work with the mouse alone and with the keyboard alone.
4. The owner approves the screenshots.
