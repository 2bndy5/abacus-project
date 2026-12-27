//! The units.

use Quantity::*;

/// What a unit measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quantity {
    /// How long something is.
    Length,
    /// How large a surface is.
    Area,
    /// How much room something takes.
    Volume,
    /// Mass, as in everyday language.
    Weight,
    /// How warm something is.
    Temperature,
    /// Length per time.
    Speed,
    /// How long something takes.
    Time,
    /// Work or heat.
    Energy,
    /// Energy per time.
    Power,
    /// Force per area.
    Pressure,
    /// Amounts of information.
    Data,
    /// Parts of a turn.
    Angle,
    /// Money. It needs [`Rates`](crate::Rates).
    Currency,
}

/// The code of the currency that the rates are for.
const EURO: &str = "EUR";

/// A unit from the table. Two are equal if they have the same quantity and symbol.
#[derive(Debug)]
pub struct Unit {
    quantity: Quantity,
    name: &'static str,
    symbol: &'static str,
    /// Its size in the base unit of its quantity, written as it is defined. Currencies have none.
    pub(crate) size: &'static str,
    /// The base unit at 0 of this one. Only temperatures have one.
    pub(crate) offset: &'static str,
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        (self.quantity, self.symbol) == (other.quantity, other.symbol)
    }
}

impl Eq for Unit {}

impl Unit {
    /// What it measures.
    pub fn quantity(&self) -> Quantity {
        self.quantity
    }

    /// Its name, such as `Feet` or `US gallons`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Its symbol, such as `ft`, `US gal` or `USD`. It is unique within its quantity.
    pub fn symbol(&self) -> &'static str {
        self.symbol
    }

    pub(crate) fn is_euro(&self) -> bool {
        self.quantity == Currency && self.symbol == EURO
    }
}

impl Quantity {
    /// All of them, in the order of the menu.
    pub const ALL: [Self; 13] = [
        Length,
        Area,
        Volume,
        Weight,
        Temperature,
        Speed,
        Time,
        Energy,
        Power,
        Pressure,
        Data,
        Angle,
        Currency,
    ];

    /// Its name, such as `Length`.
    pub fn name(self) -> &'static str {
        match self {
            Length => "Length",
            Area => "Area",
            Volume => "Volume",
            Weight => "Weight",
            Temperature => "Temperature",
            Speed => "Speed",
            Time => "Time",
            Energy => "Energy",
            Power => "Power",
            Pressure => "Pressure",
            Data => "Data",
            Angle => "Angle",
            Currency => "Currency",
        }
    }

    /// Its units, smallest first. Those of temperature are in their usual order, and
    /// currencies in that of their names.
    pub fn units(self) -> &'static [Unit] {
        match self {
            Length => LENGTH,
            Area => AREA,
            Volume => VOLUME,
            Weight => WEIGHT,
            Temperature => TEMPERATURE,
            Speed => SPEED,
            Time => TIME,
            Energy => ENERGY,
            Power => POWER,
            Pressure => PRESSURE,
            Data => DATA,
            Angle => ANGLE,
            Currency => CURRENCY,
        }
    }

    /// The units to start with: the one to convert from, and the one to convert to.
    pub fn first_pair(self) -> (&'static Unit, &'static Unit) {
        match self {
            Length => (&LENGTH[4], &LENGTH[3]),
            Area => (&AREA[3], &AREA[5]),
            Volume => (&VOLUME[12], &VOLUME[10]),
            Weight => (&WEIGHT[4], &WEIGHT[5]),
            Temperature => (&TEMPERATURE[0], &TEMPERATURE[1]),
            Speed => (&SPEED[2], &SPEED[0]),
            Time => (&TIME[4], &TIME[3]),
            Energy => (&ENERGY[7], &ENERGY[4]),
            Power => (&POWER[3], &POWER[4]),
            Pressure => (&PRESSURE[4], &PRESSURE[5]),
            Data => (&DATA[9], &DATA[10]),
            Angle => (&ANGLE[3], &ANGLE[4]),
            Currency => (&CURRENCY[29], &CURRENCY[7]),
        }
    }

    /// The unit with a symbol.
    pub fn unit(self, symbol: &str) -> Option<&'static Unit> {
        self.units().iter().find(|unit| unit.symbol == symbol)
    }
}

const fn unit(
    quantity: Quantity,
    name: &'static str,
    symbol: &'static str,
    size: &'static str,
) -> Unit {
    Unit {
        quantity,
        name,
        symbol,
        size,
        offset: "0",
    }
}

const fn currency(name: &'static str, code: &'static str) -> Unit {
    unit(Currency, name, code, "")
}

/// In meters.
static LENGTH: &[Unit] = &[
    unit(Length, "Nanometers", "nm", "10^(-9)"),
    unit(Length, "Micrometers", "µm", "10^(-6)"),
    unit(Length, "Millimeters", "mm", "0.001"),
    unit(Length, "Centimeters", "cm", "0.01"),
    unit(Length, "Inches", "in", "0.0254"),
    unit(Length, "Feet", "ft", "12*0.0254"),
    unit(Length, "Yards", "yd", "36*0.0254"),
    unit(Length, "Meters", "m", "1"),
    unit(Length, "Kilometers", "km", "1000"),
    unit(Length, "Miles", "mi", "5280*12*0.0254"),
    unit(Length, "Nautical miles", "nmi", "1852"),
];

/// In square meters.
static AREA: &[Unit] = &[
    unit(Area, "Square millimeters", "mm²", "0.001^2"),
    unit(Area, "Square centimeters", "cm²", "0.01^2"),
    unit(Area, "Square inches", "in²", "0.0254^2"),
    unit(Area, "Square feet", "ft²", "(12*0.0254)^2"),
    unit(Area, "Square yards", "yd²", "(36*0.0254)^2"),
    unit(Area, "Square meters", "m²", "1"),
    unit(Area, "Acres", "ac", "43560*(12*0.0254)^2"),
    unit(Area, "Hectares", "ha", "100^2"),
    unit(Area, "Square kilometers", "km²", "1000^2"),
    unit(Area, "Square miles", "mi²", "(5280*12*0.0254)^2"),
];

/// In cubic meters.
static VOLUME: &[Unit] = &[
    unit(Volume, "Milliliters", "mL", "0.01^3"),
    unit(Volume, "US teaspoons", "US tsp", "231*0.0254^3/768"),
    unit(Volume, "US tablespoons", "US tbsp", "231*0.0254^3/256"),
    unit(Volume, "Cubic inches", "in³", "0.0254^3"),
    unit(
        Volume,
        "Imperial fluid ounces",
        "imp fl oz",
        "0.00454609/160",
    ),
    unit(Volume, "US fluid ounces", "US fl oz", "231*0.0254^3/128"),
    unit(Volume, "US cups", "US cup", "231*0.0254^3/16"),
    unit(Volume, "US pints", "US pt", "231*0.0254^3/8"),
    unit(Volume, "Imperial pints", "imp pt", "0.00454609/8"),
    unit(Volume, "US quarts", "US qt", "231*0.0254^3/4"),
    unit(Volume, "Liters", "L", "0.1^3"),
    unit(Volume, "Imperial quarts", "imp qt", "0.00454609/4"),
    unit(Volume, "US gallons", "US gal", "231*0.0254^3"),
    unit(Volume, "Imperial gallons", "imp gal", "0.00454609"),
    unit(Volume, "Cubic feet", "ft³", "(12*0.0254)^3"),
    unit(Volume, "Cubic yards", "yd³", "(36*0.0254)^3"),
    unit(Volume, "Cubic meters", "m³", "1"),
];

/// In kilograms.
static WEIGHT: &[Unit] = &[
    unit(Weight, "Milligrams", "mg", "10^(-6)"),
    unit(Weight, "Carats", "ct", "0.0002"),
    unit(Weight, "Grams", "g", "0.001"),
    unit(Weight, "Ounces", "oz", "0.45359237/16"),
    unit(Weight, "Pounds", "lb", "0.45359237"),
    unit(Weight, "Kilograms", "kg", "1"),
    unit(Weight, "Stone", "st", "14*0.45359237"),
    unit(Weight, "US tons", "US ton", "2000*0.45359237"),
    unit(Weight, "Tonnes", "t", "1000"),
    unit(Weight, "Imperial tons", "imp ton", "2240*0.45359237"),
];

/// In kelvins.
static TEMPERATURE: &[Unit] = &[
    Unit {
        offset: "273.15",
        ..unit(Temperature, "Celsius", "°C", "1")
    },
    Unit {
        offset: "273.15-32*5/9",
        ..unit(Temperature, "Fahrenheit", "°F", "5/9")
    },
    unit(Temperature, "Kelvins", "K", "1"),
];

/// In meters per second.
static SPEED: &[Unit] = &[
    unit(Speed, "Kilometers per hour", "km/h", "1000/3600"),
    unit(Speed, "Feet per second", "ft/s", "12*0.0254"),
    unit(Speed, "Miles per hour", "mph", "5280*12*0.0254/3600"),
    unit(Speed, "Knots", "kn", "1852/3600"),
    unit(Speed, "Meters per second", "m/s", "1"),
    unit(Speed, "Speed of light", "c", "299792458"),
];

/// In seconds.
static TIME: &[Unit] = &[
    unit(Time, "Microseconds", "µs", "10^(-6)"),
    unit(Time, "Milliseconds", "ms", "0.001"),
    unit(Time, "Seconds", "s", "1"),
    unit(Time, "Minutes", "min", "60"),
    unit(Time, "Hours", "h", "3600"),
    unit(Time, "Days", "d", "24*3600"),
    unit(Time, "Weeks", "wk", "7*24*3600"),
    unit(Time, "Years of 365.25 days", "yr", "365.25*24*3600"),
];

/// In joules.
static ENERGY: &[Unit] = &[
    unit(Energy, "Electronvolts", "eV", "1.602176634*10^(-19)"),
    unit(Energy, "Joules", "J", "1"),
    unit(
        Energy,
        "Foot-pounds",
        "ft·lb",
        "12*0.0254*0.45359237*9.80665",
    ),
    unit(Energy, "Calories", "cal", "4.184"),
    unit(Energy, "Kilojoules", "kJ", "1000"),
    unit(Energy, "British thermal units", "BTU", "1055.05585262"),
    unit(Energy, "Watt-hours", "Wh", "3600"),
    unit(Energy, "Food calories", "kcal", "4184"),
    unit(Energy, "Kilowatt-hours", "kWh", "1000*3600"),
];

/// In watts.
static POWER: &[Unit] = &[
    unit(Power, "BTU per hour", "BTU/h", "1055.05585262/3600"),
    unit(Power, "Watts", "W", "1"),
    unit(Power, "Metric horsepower", "PS", "75*9.80665"),
    unit(
        Power,
        "Mechanical horsepower",
        "hp",
        "550*12*0.0254*0.45359237*9.80665",
    ),
    unit(Power, "Kilowatts", "kW", "1000"),
    unit(Power, "Megawatts", "MW", "10^6"),
];

/// In pascals.
static PRESSURE: &[Unit] = &[
    unit(Pressure, "Pascals", "Pa", "1"),
    unit(Pressure, "Hectopascals", "hPa", "100"),
    unit(Pressure, "Millimeters of mercury", "mmHg", "133.322387415"),
    unit(Pressure, "Kilopascals", "kPa", "1000"),
    unit(
        Pressure,
        "Pounds per square inch",
        "psi",
        "0.45359237*9.80665/0.0254^2",
    ),
    unit(Pressure, "Bars", "bar", "10^5"),
    unit(Pressure, "Atmospheres", "atm", "101325"),
];

/// In bits.
static DATA: &[Unit] = &[
    unit(Data, "Bits", "bit", "1"),
    unit(Data, "Bytes", "B", "8"),
    unit(Data, "Kilobits", "kbit", "1000"),
    unit(Data, "Kilobytes", "kB", "8*1000"),
    unit(Data, "Kibibytes", "KiB", "8*1024"),
    unit(Data, "Megabits", "Mbit", "1000^2"),
    unit(Data, "Megabytes", "MB", "8*1000^2"),
    unit(Data, "Mebibytes", "MiB", "8*1024^2"),
    unit(Data, "Gigabits", "Gbit", "1000^3"),
    unit(Data, "Gigabytes", "GB", "8*1000^3"),
    unit(Data, "Gibibytes", "GiB", "8*1024^3"),
    unit(Data, "Terabits", "Tbit", "1000^4"),
    unit(Data, "Terabytes", "TB", "8*1000^4"),
    unit(Data, "Tebibytes", "TiB", "8*1024^4"),
    unit(Data, "Petabits", "Pbit", "1000^5"),
    unit(Data, "Petabytes", "PB", "8*1000^5"),
    unit(Data, "Pebibytes", "PiB", "8*1024^5"),
];

/// In radians.
static ANGLE: &[Unit] = &[
    unit(Angle, "Arcseconds", "″", "pi/(180*3600)"),
    unit(Angle, "Arcminutes", "′", "pi/(180*60)"),
    unit(Angle, "Gradians", "grad", "pi/200"),
    unit(Angle, "Degrees", "°", "pi/180"),
    unit(Angle, "Radians", "rad", "1"),
    unit(Angle, "Turns", "turn", "2pi"),
];

/// Those with rates of the European Central Bank, and the euro.
static CURRENCY: &[Unit] = &[
    currency("Australian dollar", "AUD"),
    currency("Brazilian real", "BRL"),
    currency("British pound", "GBP"),
    currency("Canadian dollar", "CAD"),
    currency("Chinese yuan", "CNY"),
    currency("Czech koruna", "CZK"),
    currency("Danish krone", "DKK"),
    currency("Euro", "EUR"),
    currency("Hong Kong dollar", "HKD"),
    currency("Hungarian forint", "HUF"),
    currency("Icelandic krona", "ISK"),
    currency("Indian rupee", "INR"),
    currency("Indonesian rupiah", "IDR"),
    currency("Israeli shekel", "ILS"),
    currency("Japanese yen", "JPY"),
    currency("Malaysian ringgit", "MYR"),
    currency("Mexican peso", "MXN"),
    currency("New Zealand dollar", "NZD"),
    currency("Norwegian krone", "NOK"),
    currency("Philippine peso", "PHP"),
    currency("Polish zloty", "PLN"),
    currency("Romanian leu", "RON"),
    currency("Singapore dollar", "SGD"),
    currency("South African rand", "ZAR"),
    currency("South Korean won", "KRW"),
    currency("Swedish krona", "SEK"),
    currency("Swiss franc", "CHF"),
    currency("Thai baht", "THB"),
    currency("Turkish lira", "TRY"),
    currency("US dollar", "USD"),
];
