# abacus-units

Converts exact values between units, without the standard library. It has twelve quantities, from length to
angle, and over 100 units.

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
- Temperatures below absolute zero are refused.
- Turn off the default feature `sync` for chips without atomic operations, such as the Raspberry Pi Pico.
