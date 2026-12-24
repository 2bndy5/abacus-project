# Abacus

A calculator with exact answers and the look of Windows Calculator. It is still in the making. These are its
parts:

- [`abacus`](crates/abacus/README.md): the app, with standard, scientific, graphing and programmer mode, and a
  unit converter.
- [`abacus-cas`](crates/abacus-cas/README.md): the math library. Exact arithmetic, simplification,
  derivatives and decimal results.
- [`abacus-words`](crates/abacus-words/README.md): whole numbers of 8 to 64 bits, for programmer mode.
- [`abacus-units`](crates/abacus-units/README.md): units of 12 quantities, from length to data, and exact
  conversion between them.
- [`abacus-plot`](crates/abacus-plot/README.md): curves in the plane: which points to draw, zeros, peaks, crossings,
  slopes, areas and lengths.
- [`abacus-icons`](crates/abacus-icons/README.md): the icon font, drawn for this calculator.
- `icon-builder`: the tool that builds the font from its SVG files.

Known gaps are listed in the [backlog](BACKLOG.md).

A mode like the TI-89 comes next.

## Building

Install [Rust](https://rustup.rs), then:

```
cargo run --release -p abacus
cargo test
cargo test --release -p abacus-cas --test budget -- --ignored
cargo test --release -p abacus-plot --test speed -- --ignored
```

The last two commands check time limits, which need a release build. No C compiler is needed, and CI checks that.

## License

[GPL-3.0-or-later](LICENSE). Documents may embed the icon font without becoming GPL; see its
[README](crates/abacus-icons/README.md#license).
