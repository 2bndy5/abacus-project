# abacus-words

Whole-number arithmetic in words of 8 to 64 bits, as on a chip. It says so when a result does not fit.
Without the standard library or any other dependency.

```rust
use abacus_words::{Base, Kind, Note, Size, calculate, rewrite};

fn main() -> Result<(), abacus_words::Mistake> {
    let kind = Kind { size: Size::Bits8, signed: false };

    let line = "(200+100)>>1";
    let answer = calculate(line, Base::Decimal, kind, &[])?;
    assert_eq!(answer.word.to_text(Base::Decimal), "22");
    assert_eq!(answer.word.to_code(Base::Hex), "0x16");

    let Some(Note::Cut { step, exact, word }) = answer.notes.first() else { return Ok(()) };
    assert_eq!(&line[step.clone()], "200+100");
    assert_eq!((exact.to_string(), word.to_text(Base::Decimal)), ("300".into(), "44".into()));

    assert_eq!(rewrite("255+1", Base::Decimal, Base::Hex, kind), "FF+1");
    Ok(())
}
```

## What a line can have

| | |
|---|---|
| Numbers | in the chosen base, or with `0x`, `0o` or `0b`. `_` may separate digits |
| `+ - × ÷ %` | also `*` and `/`. `÷` rounds towards zero, `%` gives the remainder |
| `<< >> >>>` | `>>` keeps the sign of signed words, `>>>` fills with zeros |
| `rol ror` | rotate left and right |
| `and or xor not nand nor` | also `&`, `\|`, `^` and `~` |

What comes first: signs and `not`, then `× ÷ %`, `+ -`, shifts and rotations, `and nand`, `xor`, and
`or nor`.

## Rules

- Every step is cut to the word size before the next. A `Note` names the step and its true value. Bits that
  a shift pushes out are not noted.
- Hex, octal and binary numbers are bits: `0xFF` is −1 in signed 8 bits. Decimal numbers are values, so 255
  is a mistake there.
- `rewrite` turns a number that did not fit into its bits: 200 in signed 8 bits becomes `C8`, which is −56.
  `repaired` finds such a number, so that this can be said.
- Where a number could be read in two ways, it is a mistake: `0b10` in hex.
