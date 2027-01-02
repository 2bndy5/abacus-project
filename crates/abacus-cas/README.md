# abacus-cas

Exact arithmetic, simplification, derivatives and decimal results, without the standard library.

```rust
use abacus_cas::{Settings, parse};

fn main() -> Result<(), abacus_cas::Error> {
    let settings = Settings::default();
    let limits = &settings.limits;

    let expr = parse("sin(pi/6) + 1/3", limits)?.tidy(&settings)?;
    assert_eq!(expr.to_string(), "5/6");
    assert_eq!(expr.approx(10, &[], limits)?.to_string(), "0.8333333333");

    let curve = parse("x^2 + 3x", limits)?.tidy(&settings)?;
    assert_eq!(curve.diff("x", limits)?.to_string(), "2x + 3");

    let graph = curve.compile("x", limits)?;
    assert_eq!(graph.at(1.5), 6.75);
    Ok(())
}
```

## Two forms

- `Typed` is what was entered, with the place of each part in the text.
- `Expr` is the tidy form. Fractions are reduced, like terms are gathered and exact values such as
  `sin(pi/6)` are filled in. It is cheap to clone.

Tidying never changes a value. It may make an expression defined in more places: `x/x` becomes `1`,
also at 0. Only real numbers are supported, so `sqrt(-1)` is an error.

`simplify` and `expand` do more on request. The result of `simplify` is not always the simplest form.

Two `Expr` values are equal when their tidy forms match. **Unequal expressions may still have the same
value:** `sin(x)^2 + cos(x)^2` is not equal to `1` until it is simplified.

`for_angles` writes it in the unit someone uses.
`tidy_with` also takes values for names, such as an earlier answer.

`Expr` always uses radians. `Settings` can take angles in degrees or gradians, and converts them.

## The input language

- `+ - * / ^ !`, and also `× · ÷ − √ π`.
- `10%` is 1/10. After `+` or `-` it is a part of what comes before: `200 + 10%` is 220.
- `2x`, `2(x+1)` and `x y` multiply. `1/2x` is `(1/2)x`.
- `xy` is one variable. `x(y+1)` is an error, since it looks like a function call: write `x*(y+1)`.
- `2e3` is 2000, and `2e` is 2 times the constant `e`.
- Functions: `sqrt cbrt root(x,n) abs sign floor ceil mod gcd lcm exp ln log(x) log(x,base) sin cos
  tan sec csc cot asin acos atan sinh cosh tanh asinh acosh atanh`.
- `Builtin::ALL` and `Constant::ALL` list all names. `forms` says how a function is written, and `help`
  what a name means.
- `hex(FF)`, `bin(101)` and `oct(17)` are whole numbers, and so are `0xFF`, `0b101` and `0o17`. Only digits can stand in
  the brackets, so `hex(e)` is 14. Spaces and `_` may separate them. `0x+1` still is 0 times `x`, plus 1.
- `Radix::ALL` lists these bases. `Rational::digits_in` writes a whole number in one of them.
- `parse_with` also reads functions that it is told about, such as `f(3)`. `tidy_using` takes their formulas and
  calculates them with the arguments filled in, in the unit of angles of the input.
- `root(x,n)` is `x^(1/n)`. The degree can be any number except 0, so `root(8,1/2)` is 64.

## Decimal results

- `approx` gives any number of digits, up to a limit. When digits cancel it works with more. A value
  that still looks like zero with four times the digits, and at least 40, is given as 0. Angles of
  1,000 or more digits are too large.
- `compile` gives a fast `f64` function for graphs. It returns NaN where the expression is undefined.

## Limits

`Limits` bounds the size of numbers and expressions, so that input such as `9^9^9^9` gives an error
at once. Each limit applies to one step, so a long input with many hard steps can still take
seconds. An app should calculate outside its drawing thread.

Functions of your own that use each other count together: how deeply their formulas are nested, and how many parts of them
are worked on. So one that uses itself gives an error too.

To end a calculation that is no longer needed, set `should_stop` to a function that says so. It is asked often, and
after a yes the result is the error `Stopped`.

Input nested to the default limit needs up to about 300 KB of stack.

## Small devices

| `sync` feature | Expressions can move between threads | Works on |
|---|---|---|
| on (default) | yes | Desktop, web, Android, Raspberry Pi Pico 2 |
| off | no | Everything, including the Raspberry Pi Pico |

For a Pico:

```toml
abacus-cas = { version = "0.1", default-features = false }
```

Start from `Limits::SMALL` there. The firmware must supply an allocator. The library builds for both
Picos, but it has not been run on one: its speed and memory use there are unknown.

## License

GPL-3.0-or-later.
