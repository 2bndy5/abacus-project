# Unit conversion: design

For people who have a length, a weight or a recipe in one unit and need it in another. It shows the value in
every unit of its kind at once, and says honestly whether the number shown is exact.

"(call)" marks a choice made while writing this, not by the owner.

## Goals

- Twelve kinds: length, area, volume, weight, temperature, speed, time, energy, power, pressure, data, angle.
- Any calculation can be converted, not just a number: `5+1/3` feet are exactly 162.56 centimeters.
- A chosen pair of units as in Windows, and the same value in all other units below it.
- The same editable line, history, memory and look as the other modes.

## Not now

- Currency. It needs live rates from the internet.
- Units inside the line, such as `5 ft + 3 in`. The unit table is made so that this can use it later.
- Units made by the owner, favorites, and searching for a unit.

## What must not happen

- A rounded number that looks exact.
- A unit whose name could mean two sizes, such as a plain "gallon".
- Changes to what the other modes calculate.

## Approaches

| How it is used | Good | Bad |
|---|---|---|
| **Pair plus list (picked)** | Familiar, and answers "and in that unit?" at a glance | A little less room for keys |
| Pair only | Closest to Windows, largest keys | One target at a time |
| Units in the line | Mixes units, divides miles by hours | Much more work; names clash with `e` and `m1`; awkward with the mouse |

| Where the units live (call) | Good | Bad |
|---|---|---|
| **Own small crate (picked)** | Can be tested alone, runs on the Pico, and is ready for units in the line | One more crate |
| Inside the app | Least work | Tied to the window |
| Inside the math library | One place for all math | Physical definitions in a library that is purely mathematical |

## The window

```
┌──────────────────────────────┐
│ ≡  Length ⌄              [⟲] │   the kind
│                     5+1/3|   │   the line
│ Feet ⌄                   [⇅] │   what the line is in; swap
│                     162.56   │   the answer
│ Centimeters ⌄                │   what the answer is in
│ in  64         yd  1.777…    │
│ m   1.6256     mi  0.00101…  │   every other unit; scrolls
│ [ keypad ]                   │
└──────────────────────────────┘
```

Keypad (call). Windows has digits only, but this line can calculate:

```
7    8    9    ⌫    C
4    5    6    ×    ÷
1    2    3    +    −
0    .    (    )    =
```

- The menu gets one new entry, "Converter". The kind is chosen from the title, since twelve more entries would
  not fit the menu (call). Both lists of units scroll.
- The list has two columns and goes from small to large units. Pressing a value makes its unit the target.
  The former target then joins the list.
- Swap exchanges the two units and leaves the line alone, as in Windows.
- Choosing the same unit on both sides swaps them (call).
- Each kind remembers its pair.
- At the smallest window size, the list still shows three rows and the keypad stays whole.
- Keep on top shows the small standard keypad, as from programmer mode. Going back returns to the converter.

## The line and the answer

- The line is the one that standard and scientific mode share, with its `ans` and memory (call). So 7×8 in
  standard mode can be converted by changing the mode. `sin`, `√` and `π` can be typed.
- The answer changes while typing. `=` finishes the line and puts it in the history.
- After `=`, an operator continues from `ans`. That is the value of the line, in the unit on its side, and not
  the converted one (call).
- The decimal form is the main one here, even for fractions (call). `…` marks one that is not exact. The exact
  form, such as `127/150` for 1/3 inch in centimeters, is shown smaller below it when it has room.
- An empty line counts as 0. A line without a decimal value, such as `2x`, is explained as a mistake after `=`.
- Copying gives the converted decimal without its unit. Storing in memory keeps the exact converted value (call).
  Memory has no keys here, only its shortcuts, as there is no room.
- Long numbers in the list are shortened with `…`. Screen readers get the full unit name and value.
- A temperature below absolute zero is a mistake: "Nothing is colder than −273.15 °C". Other negative values are
  converted, since they can be differences (call).

## Copying with the mouse

The owner missed a way to copy, but a button would not fit the look. So a right-click on the answer opens a small
menu with "Copy", as in Windows Calculator. On a touch screen, a long press does the same. It works in every mode,
and also on each value of the converter's list. Nothing new is visible until then. Ctrl+C stays.

## The units

Every size is exact, and most follow from a few definitions: an inch is 0.0254 m, a pound is 0.45359237 kg,
standard gravity is 9.80665 m/s², a US gallon is 231 cubic inches and an imperial one is 4.54609 liters.

| Kind | Units | First pair |
|---|---|---|
| Length | nanometers, micrometers, millimeters, centimeters, meters, kilometers, inches, feet, yards, miles, nautical miles (1852 m) | inches → centimeters |
| Area | square millimeters, centimeters, meters, kilometers, inches, feet, yards and miles; hectares, acres (43 560 square feet) | square feet → square meters |
| Volume | milliliters, liters, cubic meters, cubic inches, cubic feet, cubic yards; US teaspoons, tablespoons, fluid ounces, cups, pints, quarts, gallons; imperial fluid ounces, pints, quarts, gallons | US gallons → liters |
| Weight | milligrams, grams, kilograms, tonnes, carats (0.2 g), ounces, pounds, stone, US tons (2000 lb), imperial tons (2240 lb) | pounds → kilograms |
| Temperature | Celsius, Fahrenheit, kelvins | Celsius → Fahrenheit |
| Speed | meters per second, kilometers per hour, feet per second, miles per hour, knots, speed of light (299 792 458 m/s) | miles per hour → kilometers per hour |
| Time | microseconds, milliseconds, seconds, minutes, hours, days, weeks, years of 365.25 days | hours → minutes |
| Energy | electronvolts (1.602176634×10⁻¹⁹ J), joules, kilojoules, calories (4.184 J), food calories (4184 J), watt-hours, kilowatt-hours, foot-pounds, British thermal units (1055.05585262 J) | food calories → kilojoules |
| Power | watts, kilowatts, megawatts, mechanical horsepower (550 foot-pounds per second), metric horsepower (75 kg × gravity × 1 m/s), BTU per hour | mechanical horsepower → kilowatts |
| Pressure | pascals, hectopascals, kilopascals, bars, atmospheres (101 325 Pa), pounds per square inch, millimeters of mercury (133.322387415 Pa) | pounds per square inch → bars |
| Data | bits, bytes; kilo-, mega-, giga-, tera- and petabits and -bytes (1000 each); kibi-, mebi-, gibi-, tebi- and pebibytes (1024 each) | gigabytes → gibibytes |
| Angle | degrees, arcminutes, arcseconds, radians, gradians, turns | degrees → radians |

- Ounces and pounds are the everyday (avoirdupois) ones. Cups are US customary ones of 8 US fluid ounces.
- Left out because their size is disputed or changes (call): imperial teaspoons and tablespoons, months, Mach.
- Feet and miles are the international ones, not those of old US land surveys.

## Shared with the other modes

- Only `=` adds to the history. Choosing another target for a finished line changes its entry (call).
- A history entry also keeps its kind and both units, shown as `ft → cm`. Choosing it brings all of that back.
  In the small window, it opens the full one, like programmer entries.
- The kind, all pairs and the mode are saved. Files of both earlier versions still load with everything in them.
- Alt+5 opens the converter; Alt+3 stays free for graphing (call). Tab reaches everything, and the menus work
  with the arrow keys. F3 to F5 do nothing here; the angle unit of `sin` stays the one of scientific mode.
- "Converter" is a choice under "Mode at the start".

## How it works

- `abacus-units`: new crate, no-std with `alloc`, no unsafe code, depending only on `abacus-cas`. It has the
  kinds and units, their names and symbols, and one function that converts an exact value.
- A unit is an exact factor to the base unit of its kind, plus an exact offset for temperatures. Factors are
  fractions, except for angles, which contain π.
- The worker thread that calculates the line also converts it to every unit, so the window never waits. Changing
  a unit only converts again.
- `abacus`: `session` gets the converter's state without egui; new files draw the units and the list.
- `abacus-icons`: an icon for swapping.

## Checks

- Every factor is compared with a published value, entered separately from the table.
- For random values and every pair of units, converting there and back gives exactly the same value, and going
  through a third unit changes nothing.
- Known points: −40 °C is −40 °F, 0 K is −273.15 °C, 180° is exactly π.
- No two units of a kind share a name or a symbol.
- Window tests for every key, copying by right-click in every mode, swapping, choosing from the list, a mode change with a line, the history, and the
  keyboard. Pictures in light and dark, also at the smallest size with the longest names and numbers.
- Files saved by both earlier versions load.
- Builds for Windows, Linux, the web and both Picos (`abacus-units`).

## Done when

1. `5+1/3` feet shows 162.56 centimeters without `…`, and 64 inches in the list.
2. Everything works with the mouse alone and with the keyboard alone, apart from memory.
3. The owner approves the screenshots.
