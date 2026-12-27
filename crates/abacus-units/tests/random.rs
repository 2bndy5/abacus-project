//! Converting there and back, at random.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus_cas::{Expr, Limits, Settings, parse};
use abacus_units::{Quantity, Rates, Unit};
use proptest::prelude::*;

fn three_units() -> impl Strategy<Value = [&'static Unit; 3]> {
    let quantity = proptest::sample::select(Quantity::ALL.to_vec());
    quantity.prop_flat_map(|quantity| {
        let unit = || proptest::sample::select(quantity.units().iter().collect::<Vec<_>>());
        [unit(), unit(), unit()]
    })
}

/// A rate for every currency.
fn rates() -> impl Strategy<Value = Rates> {
    let currencies = Quantity::Currency.units();
    let rate = (0_u32..100_000, 1_u32..1_000_000);
    let rates = proptest::collection::vec(rate, currencies.len());
    rates.prop_map(|rates| {
        let texts: Vec<_> = (rates.iter())
            .map(|(whole, part)| format!("{whole}.{part:06}"))
            .collect();
        let codes = currencies.iter().map(|unit| unit.symbol());
        Rates::new(codes.zip(texts.iter().map(String::as_str)))
    })
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_way_does_not_matter(
        [a, b, c] in three_units(),
        above in -1_000_000_000_i64..1_000_000_000,
        below in 1_i64..1_000_000,
        rates in rates(),
    ) {
        let limits = &Limits::DEFAULT;
        // Nothing is colder than absolute zero.
        let above = if a.quantity() == Quantity::Temperature { above.abs() } else { above };
        let value: Expr = parse(&format!("{above}/{below}"), limits).unwrap()
            .tidy(&Settings::default()).unwrap();
        let there = a.convert_with(&value, b, &rates, limits).unwrap();
        prop_assert_eq!(&b.convert_with(&there, a, &rates, limits).unwrap(), &value);
        prop_assert_eq!(b.convert_with(&there, c, &rates, limits).unwrap(), a.convert_with(&value, c, &rates, limits).unwrap());
    }
}
