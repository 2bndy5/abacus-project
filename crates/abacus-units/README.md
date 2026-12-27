# abacus-units

Converts exact values between units, without the standard library. It has twelve quantities, from length to
angle, with over 100 units, and 30 currencies.

```rust
use abacus_cas::{Limits, Settings, parse};
use abacus_units::{Problem, Quantity};

fn main() -> Result<(), Problem> {
    let limits = &Limits::DEFAULT;
    let value = parse("5 + 1/3", limits)?.tidy(&Settings::default())?;

    let (Some(foot), Some(centimeter)) = (Quantity::Length.unit("ft"), Quantity::Length.unit("cm")) else {
        return Ok(());
    };
    let converted = foot.convert(&value, centimeter, limits)?;
    assert_eq!(converted.to_string(), "4064/25");
    assert_eq!(converted.approx(10, &[], limits)?.to_string(), "162.56");
    Ok(())
}
```

- Every size is exact and written in [the table](src/table.rs) the way it is defined, such as `231*0.0254^3`
  cubic meters for a US gallon. Angles contain π.
- Units whose name could mean two sizes are named in full, such as US and imperial gallons.
- Currencies need rates, which you bring along. They are for one euro, as the European Central Bank writes them:

  ```rust
  use abacus_cas::{Expr, Limits};
  use abacus_units::{Problem, Quantity, Rates};

  fn main() -> Result<(), Problem> {
      let limits = &Limits::DEFAULT;
      let rates = Rates::new([("USD", "1.0695"), ("GBP", "0.83718")]);
      let currency = |code| Quantity::Currency.unit(code).ok_or(Problem::NoRate);

      let pounds = currency("USD")?.convert_with(&Expr::integer(100), currency("GBP")?, &rates, limits)?;
      assert_eq!(pounds.approx(6, &[], limits)?.to_string(), "78.2777");
      Ok(())
  }
  ```

- Temperatures below absolute zero are refused.
- Turn off the default feature `sync` for chips without atomic operations, such as the Raspberry Pi Pico.
