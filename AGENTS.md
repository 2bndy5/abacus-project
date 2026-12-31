# For coding agents

Abacus is a calculator in Rust with the look of Windows Calculator, drawn with `egui`. It has its own math library, icon
font and unit tables. The [README](README.md) lists the crates, and each crate has a README with its rules. Read that one
before you change the crate.

## Commands

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --no-fail-fast -- --color=always --skip pictures # the CI test command
cargo test                    # all crates, including pictures
cargo test -p abacus-cas      # one crate
cargo run --release -p abacus-app
```

Some changes need more:

| After a change of | Run |
|---|---|
| anything the browser version uses | `cargo clippy -p abacus-app --target wasm32-unknown-unknown -- -D warnings` |
| a library | `cargo build --workspace --exclude abacus-app --exclude icon-builder --no-default-features --target thumbv6m-none-eabi` |
| the speed of `abacus-cas` | `cargo test --release -p abacus-cas --test budget -- --ignored` |
| the speed of `abacus-plot` | `cargo test --release -p abacus-plot --test speed -- --ignored` |
| how the window looks | `UPDATE_SNAPSHOTS=1 cargo test -p abacus-app --test window pictures`, then look at each changed picture |
| dependencies | `UPDATE_LICENSES=1 cargo test -p abacus-app --test licenses` |
| the icon of the app | `UPDATE_ICON=1 cargo test -p abacus-app --test logo` |
| an icon of a key | `cargo run -p icon-builder`. Never edit the `.ttf` files or `icons.rs` by hand |
| a workflow | `uvx zizmor --persona pedantic .` |

Pictures differ a little between graphics drivers, so the CI skips them (`-- --skip pictures`). If they fail before your
change, say so and do not renew them.

## Rules

- **An answer is never wrong without a sign of it.** A decimal that is not exact ends in `…`, and what cannot be
  calculated is an error. Prefer an error to a guess.
- **Input never crashes the app or hangs it.** `unwrap`, `expect`, `panic!` and `unsafe` are not allowed outside tests.
  Everything a user can type stays within `Limits`.
- **The window does not wait for a calculation.** Work goes to a `Worker`. Browsers have no thread for it, so split long
  work into small steps, as graphs do. One slow calculation still stops the page there.
- **The app's package is `abacus-app`**, since `abacus` is taken on crates.io. Its folder, library and program are named
  `abacus`.
- **No C in the build but `aws-lc`**, which the app gets exchange rates with. The web version and the libraries have none.
  Check what a new dependency brings along, and whether it is needed at all.
- **The libraries have no standard library** and depend on nothing of the app. `abacus-cas`, `abacus-dates`,
  `abacus-plot`, `abacus-units` and `abacus-words` must build for a Raspberry Pi Pico.
- **Saved files stay readable.** After a change of the format, `tests/saved-*.ron` must still load. When an older
  version could misread the new format, raise `VERSION` in `session/saved.rs` and add a file for it.
- **Nothing of TI in the repository:** no ROM, and no picture or text of its system. Pictures and tests use PedroM. The
  tests with TI's systems are ignored, and read `TI_89_ROM`, `TI_89_TITANIUM_ROM`, `TI_92_PLUS_ROM` and `TI_V200_ROM`.
- **Never change the character of an existing icon.** Append new ones to `characters.txt`.
- **Every public item has a doc comment.** Comments are short, in plain English, and say why, not what.

## Tests

Write the test first and watch it fail. A bug gets a test that reproduces it.

- `crates/abacus/tests/window.rs` drives the real window by clicks, touches and keys.
- `ti_window.rs` does so for the TI calculator, `ti.rs` tests it without a window, and `ti_store.rs` its files.
- `random.rs` and `properties.rs` try random input. When one fails, the bug is real: reproduce it with the printed input,
  and fix the cause.
- What a simulated event leaves out can hide a bug. For example, browsers send `pointerdown` before `touchstart`, so for a
  moment a finger looks like a mouse. Try changes of input on a real page too.
- Before you trust a page on `localhost`, check that it is the build you just made.

## Do not touch the user's data

The app saves to `%APPDATA%\abacus` on Windows and `~/.local/share/abacus` on Linux. Running it changes those files:
`app.ron` may be somebody's own history, and `ti-state` is the memory of their calculator. Prefer the tests. If you must
run the app, keep a copy of the folder and put it back.

Only `App::new` opens the files of the TI calculator. Tests use `App::with_ti` or `App::with_ti_store`, with a folder of
their own.

## Pull requests

- Work on a branch. Nothing is pushed to `main` directly.
- One topic for each pull request. It is squashed, and **its title goes into the changelogs**, so it must follow
  [Conventional Commits](https://www.conventionalcommits.org) and tell a user what changed: `fix(abacus-cas): …`.
- A pull request is listed in the changelog of every crate whose files it changes. Do not mix unrelated crates.
- Do not edit a `CHANGELOG.md` or a version by hand, since `release-plz` does. Merging its pull request makes a release,
  so leave that to the maintainer.

## Workflows

- Only actions from `actions/` and `github/`, and `cargo-binstall` to install tools. Pin each to a commit, with its tag in
  a comment.
- No jobs that nobody asked for, and Linux only, unless a release needs another system.
- Never cache `target/`. It is too large for the free storage.
- cargo prints colors there. A test that reads the output of `cargo` must pass `--color never`.

## Plans and designs

Large features were designed first, in [`docs/superpowers`](docs/superpowers). Those files tell why something is the way
it is, but the code may have moved on. Known gaps are [issues](https://github.com/2bndy5/abacus-project/issues).
