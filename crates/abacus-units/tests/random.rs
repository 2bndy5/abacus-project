//! Converting there and back, at random.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus_cas::{Expr, Limits, Settings, parse};
use abacus_units::{Quantity, Unit};
use proptest::prelude::*;

fn three_units() -> impl Strategy<Value = [&'static Unit; 3]> {
    let quantity = proptest::sample::select(Quantity::ALL.to_vec());
    quantity.prop_flat_map(|quantity| {
        let unit = || proptest::sample::select(quantity.units().iter().collect::<Vec<_>>());
        [unit(), unit(), unit()]
    })
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_way_does_not_matter(
        [a, b, c] in three_units(),
        above in -1_000_000_000_i64..1_000_000_000,
        below in 1_i64..1_000_000,
    ) {
        let limits = &Limits::DEFAULT;
        // Nothing is colder than absolute zero.
        let above = if a.quantity() == Quantity::Temperature { above.abs() } else { above };
        let value: Expr = parse(&format!("{above}/{below}"), limits).unwrap()
            .tidy(&Settings::default()).unwrap();
        let there = a.convert(&value, b, limits).unwrap();
        prop_assert_eq!(&b.convert(&there, a, limits).unwrap(), &value);
        prop_assert_eq!(b.convert(&there, c, limits).unwrap(), a.convert(&value, c, limits).unwrap());
    }
}
