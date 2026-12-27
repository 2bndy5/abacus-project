//! The table of units, and known conversions.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{Expr, Limits, Settings, parse};
use abacus_units::Quantity::{self, *};
use abacus_units::{Problem, Rates};
use std::collections::HashSet;

/// Every kind with its units, smallest first or currencies by name, and its first pair.
const PLANNED: [(Quantity, &str, &str); 13] = [
    (
        Length,
        "Nanometers, Micrometers, Millimeters, Centimeters, Inches, Feet, Yards, Meters, Kilometers, Miles, Nautical miles",
        "in cm",
    ),
    (
        Area,
        "Square millimeters, Square centimeters, Square inches, Square feet, Square yards, Square meters, Acres, Hectares, Square kilometers, Square miles",
        "ft² m²",
    ),
    (
        Volume,
        "Milliliters, US teaspoons, US tablespoons, Cubic inches, Imperial fluid ounces, US fluid ounces, US cups, US pints, Imperial pints, US quarts, Liters, Imperial quarts, US gallons, Imperial gallons, Cubic feet, Cubic yards, Cubic meters",
        "US_gal L",
    ),
    (
        Weight,
        "Milligrams, Carats, Grams, Ounces, Pounds, Kilograms, Stone, US tons, Tonnes, Imperial tons",
        "lb kg",
    ),
    (Temperature, "Celsius, Fahrenheit, Kelvins", "°C °F"),
    (
        Speed,
        "Kilometers per hour, Feet per second, Miles per hour, Knots, Meters per second, Speed of light",
        "mph km/h",
    ),
    (
        Time,
        "Microseconds, Milliseconds, Seconds, Minutes, Hours, Days, Weeks, Years of 365.25 days",
        "h min",
    ),
    (
        Energy,
        "Electronvolts, Joules, Foot-pounds, Calories, Kilojoules, British thermal units, Watt-hours, Food calories, Kilowatt-hours",
        "kcal kJ",
    ),
    (
        Power,
        "BTU per hour, Watts, Metric horsepower, Mechanical horsepower, Kilowatts, Megawatts",
        "hp kW",
    ),
    (
        Pressure,
        "Pascals, Hectopascals, Millimeters of mercury, Kilopascals, Pounds per square inch, Bars, Atmospheres",
        "psi bar",
    ),
    (
        Data,
        "Bits, Bytes, Kilobits, Kilobytes, Kibibytes, Megabits, Megabytes, Mebibytes, Gigabits, Gigabytes, Gibibytes, Terabits, Terabytes, Tebibytes, Petabits, Petabytes, Pebibytes",
        "GB GiB",
    ),
    (
        Angle,
        "Arcseconds, Arcminutes, Gradians, Degrees, Radians, Turns",
        "° rad",
    ),
    (
        Currency,
        "Australian dollar, Brazilian real, British pound, Canadian dollar, Chinese yuan, Czech koruna, Danish krone, Euro, Hong Kong dollar, Hungarian forint, Icelandic krona, Indian rupee, Indonesian rupiah, Israeli shekel, Japanese yen, Malaysian ringgit, Mexican peso, New Zealand dollar, Norwegian krone, Philippine peso, Polish zloty, Romanian leu, Singapore dollar, South African rand, South Korean won, Swedish krona, Swiss franc, Thai baht, Turkish lira, US dollar",
        "USD EUR",
    ),
];

#[test]
fn the_units_are_the_planned_ones() {
    assert_eq!(PLANNED.map(|(quantity, ..)| quantity), Quantity::ALL);
    for (quantity, names, pair) in PLANNED {
        let units: Vec<_> = quantity.units().iter().map(|unit| unit.name()).collect();
        assert_eq!(units.join(", "), names);
        let (from, to) = quantity.first_pair();
        let symbols = format!("{} {}", from.symbol().replace(' ', "_"), to.symbol());
        assert_eq!(symbols, pair);
    }
}

#[test]
fn nothing_is_named_twice() {
    let names: HashSet<_> = Quantity::ALL.map(Quantity::name).into();
    assert_eq!(names.len(), 13);
    for quantity in Quantity::ALL {
        let units = quantity.units();
        let names: HashSet<_> = units
            .iter()
            .map(|unit| unit.name().to_lowercase())
            .collect();
        let symbols: HashSet<_> = units.iter().map(|unit| unit.symbol()).collect();
        assert_eq!((names.len(), symbols.len()), (units.len(), units.len()));
        for unit in units {
            assert_eq!(unit.quantity(), quantity);
            assert_eq!(quantity.unit(unit.symbol()), Some(unit));
        }
        assert_eq!(quantity.unit("?"), None);
    }
}

fn exact(text: &str) -> Expr {
    let typed = parse(text, &Limits::DEFAULT).unwrap();
    typed.tidy(&Settings::default()).unwrap()
}

fn convert(quantity: Quantity, value: &str, from: &str, to: &str) -> Result<Expr, Problem> {
    let (from, to) = (quantity.unit(from).unwrap(), quantity.unit(to).unwrap());
    from.convert(&exact(value), to, &Limits::DEFAULT)
}

#[test]
fn known_values_are_exact() {
    for (quantity, value, from, to, expected) in [
        (Length, "5+1/3", "ft", "cm", "4064/25"),
        (Length, "5+1/3", "ft", "in", "64"),
        (Length, "5+1/3", "ft", "yd", "16/9"),
        (Length, "5+1/3", "ft", "mi", "1/990"),
        (Length, "1/3", "in", "cm", "127/150"),
        (Length, "sqrt(2)", "m", "cm", "100sqrt(2)"),
        (Length, "2x", "m", "cm", "200x"),
        (Temperature, "-40", "°C", "°F", "-40"),
        (Temperature, "100", "°C", "°F", "212"),
        (Temperature, "0", "K", "°C", "-273.15"),
        (Temperature, "-273.15", "°C", "K", "0"),
        (Temperature, "-459.67", "°F", "K", "0"),
        (Temperature, "x", "K", "°C", "x-273.15"),
        (Angle, "180", "°", "rad", "pi"),
        (Angle, "1", "turn", "grad", "400"),
        (Angle, "1", "rad", "°", "180/pi"),
        (Angle, "1", "°", "″", "3600"),
        (Data, "1", "GB", "GiB", "1000000000/1073741824"),
        (Data, "1", "GiB", "B", "1073741824"),
        (Data, "1", "B", "bit", "8"),
        (Energy, "1", "kcal", "cal", "1000"),
        (Volume, "1", "US gal", "US tsp", "768"),
        (Volume, "1", "imp gal", "imp fl oz", "160"),
        (Speed, "1", "c", "m/s", "299792458"),
    ] {
        let converted = convert(quantity, value, from, to).unwrap();
        assert_eq!(converted, exact(expected), "{value} {from} in {to}");
    }
}

#[test]
fn nothing_is_colder_than_absolute_zero() {
    for (value, from) in [
        ("-273.16", "°C"),
        ("-274", "°C"),
        ("-460", "°F"),
        ("-1", "K"),
        ("-sqrt(2)", "K"),
        // Smaller than any `f64`.
        ("-10^(-400)", "K"),
    ] {
        let problem = convert(Temperature, value, from, "K").unwrap_err();
        assert!(
            matches!(problem, Problem::BelowAbsoluteZero),
            "{value} {from}"
        );
        // The same unit on both sides makes no difference.
        assert!(convert(Temperature, value, from, from).is_err());
    }
    assert!(convert(Length, "-1", "m", "cm").is_ok());
}

#[test]
fn different_quantities_do_not_mix() {
    let (foot, kilogram) = (Length.unit("ft").unwrap(), Weight.unit("kg").unwrap());
    let result = foot.convert(&exact("1"), kilogram, &Limits::DEFAULT);
    assert!(matches!(result, Err(Problem::OtherQuantity)));
}

#[test]
fn currencies_have_their_codes() {
    let codes: Vec<_> = Currency.units().iter().map(|unit| unit.symbol()).collect();
    let planned = "AUD BRL GBP CAD CNY CZK DKK EUR HKD HUF ISK INR IDR ILS JPY MYR MXN NZD NOK PHP PLN RON SGD ZAR KRW SEK CHF THB TRY USD";
    assert_eq!(codes.join(" "), planned);
}

fn money(value: &str, from: &str, to: &str, rates: &Rates) -> Result<Expr, Problem> {
    let (from, to) = (Currency.unit(from).unwrap(), Currency.unit(to).unwrap());
    from.convert_with(&exact(value), to, rates, &Limits::DEFAULT)
}

#[test]
fn money_is_converted_through_the_euro() {
    let rates = Rates::new([("USD", "1.0695"), ("GBP", "0.83718"), ("XXX", "2")]);
    assert_eq!(rates.len(), 2);
    for (value, from, to, expected) in [
        ("100", "EUR", "USD", "2139/20"),
        ("100", "USD", "EUR", "200000/2139"),
        ("100", "USD", "GBP", "55812/713"),
        ("7", "USD", "USD", "7"),
        ("-3", "EUR", "USD", "-6417/2000"),
    ] {
        let converted = money(value, from, to, &rates).unwrap();
        assert_eq!(converted, exact(expected), "{value} {from} in {to}");
    }
}

#[test]
fn money_without_a_rate_is_not_converted() {
    let rates = Rates::new([("USD", "1.0695")]);
    for (from, to) in [("JPY", "USD"), ("USD", "JPY"), ("EUR", "JPY")] {
        let result = money("1", from, to, &rates);
        assert!(matches!(result, Err(Problem::NoRate)), "{from} {to}");
    }
    let [dollar, euro] = ["USD", "EUR"].map(|code| Currency.unit(code).unwrap());
    let result = dollar.convert(&exact("1"), euro, &Limits::DEFAULT);
    assert!(matches!(result, Err(Problem::NoRate)));
    let same = dollar.convert(&exact("1"), dollar, &Limits::DEFAULT);
    assert_eq!(same.unwrap(), exact("1"));
    assert!(rates.has(dollar) && rates.has(euro));
    assert!(!rates.has(Currency.unit("JPY").unwrap()));
    assert!(!rates.has(Length.unit("m").unwrap()));
}

#[test]
fn only_positive_decimals_are_rates() {
    for text in [
        "",
        ".",
        "0",
        "0.0",
        "-1",
        "+1",
        "1e3",
        "1,5",
        "1.2.3",
        "NaN",
        "inf",
        "1/2",
        "sin(1)",
        " 1",
        "123456789012345678901",
    ] {
        assert!(Rates::new([("USD", text)]).is_empty(), "{text}");
    }
    // One euro is always one euro.
    assert!(Rates::new([("EUR", "2")]).is_empty());
    // The last one counts.
    let rates = Rates::new([("USD", "2"), ("USD", "4")]);
    assert_eq!(rates.len(), 1);
    assert_eq!(money("1", "EUR", "USD", &rates).unwrap(), exact("4"));
}

#[test]
fn rates_change_nothing_else() {
    let (foot, inch) = (Length.unit("ft").unwrap(), Length.unit("in").unwrap());
    let rates = Rates::new([("USD", "2")]);
    let converted = foot.convert_with(&exact("1"), inch, &rates, &Limits::DEFAULT);
    assert_eq!(converted.unwrap(), exact("12"));
}

/// A quantity, the unit its sizes are in, and the sizes.
type Sizes = (Quantity, &'static str, &'static [(&'static str, f64)]);

/// Published sizes in the unit of each group, written down apart from the table.
const PUBLISHED: [Sizes; 11] = [
    (
        Length,
        "m",
        &[
            ("nm", 1e-9),
            ("µm", 1e-6),
            ("mm", 1e-3),
            ("cm", 1e-2),
            ("in", 0.0254),
            ("ft", 0.3048),
            ("yd", 0.9144),
            ("m", 1.0),
            ("km", 1e3),
            ("mi", 1609.344),
            ("nmi", 1852.0),
        ],
    ),
    (
        Area,
        "m²",
        &[
            ("mm²", 1e-6),
            ("cm²", 1e-4),
            ("in²", 6.4516e-4),
            ("ft²", 0.09290304),
            ("yd²", 0.83612736),
            ("m²", 1.0),
            ("ac", 4046.856),
            ("ha", 1e4),
            ("km²", 1e6),
            ("mi²", 2.589988e6),
        ],
    ),
    (
        Volume,
        "mL",
        &[
            ("mL", 1.0),
            ("US tsp", 4.928922),
            ("US tbsp", 14.78676),
            ("in³", 16.38706),
            ("imp fl oz", 28.41306),
            ("US fl oz", 29.57353),
            ("US cup", 236.5882),
            ("US pt", 473.1765),
            ("imp pt", 568.2612),
            ("US qt", 946.3529),
            ("L", 1e3),
            ("imp qt", 1136.5225),
            ("US gal", 3785.412),
            ("imp gal", 4546.09),
            ("ft³", 28316.85),
            ("yd³", 764554.9),
            ("m³", 1e6),
        ],
    ),
    (
        Weight,
        "kg",
        &[
            ("mg", 1e-6),
            ("ct", 2e-4),
            ("g", 1e-3),
            ("oz", 0.02834952),
            ("lb", 0.4535924),
            ("kg", 1.0),
            ("st", 6.350293),
            ("US ton", 907.1847),
            ("t", 1e3),
            ("imp ton", 1016.047),
        ],
    ),
    (
        Speed,
        "m/s",
        &[
            ("km/h", 0.2777778),
            ("ft/s", 0.3048),
            ("mph", 0.44704),
            ("kn", 0.5144444),
            ("m/s", 1.0),
            ("c", 299792458.0),
        ],
    ),
    (
        Time,
        "s",
        &[
            ("µs", 1e-6),
            ("ms", 1e-3),
            ("s", 1.0),
            ("min", 60.0),
            ("h", 3600.0),
            ("d", 86400.0),
            ("wk", 604800.0),
            ("yr", 31557600.0),
        ],
    ),
    (
        Energy,
        "J",
        &[
            ("eV", 1.602177e-19),
            ("J", 1.0),
            ("ft·lb", 1.355818),
            ("cal", 4.184),
            ("kJ", 1e3),
            ("BTU", 1055.056),
            ("Wh", 3600.0),
            ("kcal", 4184.0),
            ("kWh", 3.6e6),
        ],
    ),
    (
        Power,
        "W",
        &[
            ("BTU/h", 0.2930711),
            ("W", 1.0),
            ("PS", 735.4988),
            ("hp", 745.6999),
            ("kW", 1e3),
            ("MW", 1e6),
        ],
    ),
    (
        Pressure,
        "Pa",
        &[
            ("Pa", 1.0),
            ("hPa", 100.0),
            ("mmHg", 133.3224),
            ("kPa", 1e3),
            ("psi", 6894.757),
            ("bar", 1e5),
            ("atm", 101325.0),
        ],
    ),
    (
        Data,
        "bit",
        &[
            ("bit", 1.0),
            ("B", 8.0),
            ("kbit", 1e3),
            ("kB", 8e3),
            ("KiB", 8192.0),
            ("Mbit", 1e6),
            ("MB", 8e6),
            ("MiB", 8388608.0),
            ("Gbit", 1e9),
            ("GB", 8e9),
            ("GiB", 8.589935e9),
            ("Tbit", 1e12),
            ("TB", 8e12),
            ("TiB", 8.796093e12),
            ("Pbit", 1e15),
            ("PB", 8e15),
            ("PiB", 9.007199e15),
        ],
    ),
    (
        Angle,
        "rad",
        &[
            ("″", 4.848137e-6),
            ("′", 2.908882e-4),
            ("grad", 0.01570796),
            ("°", 0.01745329),
            ("rad", 1.0),
            ("turn", std::f64::consts::TAU),
        ],
    ),
];

#[test]
fn sizes_agree_with_published_ones() {
    for (quantity, base, sizes) in PUBLISHED {
        assert_eq!(sizes.len(), quantity.units().len(), "{quantity:?}");
        let mut last = 0.0;
        for (unit, (symbol, size)) in quantity.units().iter().zip(sizes) {
            assert_eq!(unit.symbol(), *symbol);
            let converted = convert(quantity, "1", symbol, base).unwrap();
            let converted = converted
                .approx(15, &[], &Limits::DEFAULT)
                .unwrap()
                .to_f64();
            assert!(
                (converted / size - 1.0).abs() < 1e-6,
                "{symbol}: {converted}, not {size}"
            );
            assert!(converted > last, "{symbol} is out of order");
            last = converted;
        }
    }
}
