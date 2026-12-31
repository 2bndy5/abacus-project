# Abacus

A calculator with exact answers and the look of Windows Calculator. It is still in the making.
[Try it in the browser](https://2bndy5.github.io/abacus-project/), where each commit on `main` is published.

These are its parts:

- [`abacus`](crates/abacus/README.md): the app, with standard, scientific, graphing and programmer mode, a REPL, a unit
  converter, a date calculator, and a real TI-89, TI-92 Plus or Voyage 200 for owners of its ROM.
- [`abacus-cas`](crates/abacus-cas/README.md): the math library. Exact arithmetic, simplification,
  derivatives and decimal results.
- [`abacus-words`](crates/abacus-words/README.md): whole numbers of 8 to 64 bits, for programmer mode.
- [`abacus-units`](crates/abacus-units/README.md): units of 12 quantities, from length to data, and exact
  conversion between them.
- [`abacus-dates`](crates/abacus-dates/README.md): a calendar, the time between two dates, and dates some time before or
  after another.
- [`abacus-plot`](crates/abacus-plot/README.md): curves in the plane: which points to draw, zeros, peaks, crossings,
  slopes, areas and lengths.
- [`abacus-icons`](crates/abacus-icons/README.md): the icon font, drawn for this calculator.
- `icon-builder`: the tool that builds the font from its SVG files.

Known gaps are listed as [issues](https://github.com/2bndy5/abacus-project/issues).

## Building

Install [Rust](https://rustup.rs), then:

```
cargo run --release -p abacus-app
cargo test
cargo test --release -p abacus-cas --test budget -- --ignored
cargo test --release -p abacus-plot --test speed -- --ignored
```

The last two commands check time limits, which need a release build.

The app for computers needs a C compiler, for the encryption that it gets exchange rates with. The web version and the
libraries need none.

## Contributing

A pull request is squashed into one commit with its title, and the changelogs are made from those. So the title must
follow [Conventional Commits](https://www.conventionalcommits.org), such as `fix(abacus-cas): …`.

After each merge, [release-plz](https://release-plz.dev) opens or renews a pull request with the next versions and
changelogs. Merging that one publishes the crates on [crates.io](https://crates.io) and makes the releases, with tags such
as `abacus-cas/v0.2.0`. The release of the app, `abacus-app`, has the programs for Windows, Linux, macOS and the web.

crates.io lets the workflow publish without a token, but only crates that exist. To publish a new one, add a token as
the secret `CARGO_REGISTRY_TOKEN`. While it is there, it is used for all crates.

## License

[GPL-3.0-or-later](LICENSE). Documents may embed the icon font without becoming GPL; see its
[README](crates/abacus-icons/README.md#license).
