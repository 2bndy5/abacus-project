//! Calculates a line, one step after the other.

use crate::token::{self, NotANumber, Operator, Part, Token};
use crate::{Base, Exact, Kind, Word};
use alloc::{format, string::String, vec::Vec};
use core::ops::Range;

/// How deeply brackets and signs can be nested. More could use up the stack.
const DEEPEST: usize = 100;

/// What a name such as `ans` stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known<'a> {
    /// The name.
    pub name: &'a str,
    /// Its value. It is cut if it does not fit.
    pub value: Exact,
}

/// Something about a step that the answer alone does not show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The result did not fit.
    Cut {
        /// Where the step is in the line, in bytes.
        step: Range<usize>,
        /// The true value.
        exact: Exact,
        /// What was left of it.
        word: Word,
    },
    /// A division left something over.
    Remainder {
        /// Where the step is in the line, in bytes.
        step: Range<usize>,
        /// What was left over.
        remainder: Word,
    },
}

/// The answer of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The answer.
    pub word: Word,
    /// First what was cut, then what was left over, each in the order of calculation.
    pub notes: Vec<Note>,
}

/// Why a line has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    /// What is wrong, in plain words.
    pub message: String,
    /// Which part of the line is wrong, in bytes. It is empty when something is missing there.
    pub span: Option<Range<usize>>,
}

impl Mistake {
    fn new(message: impl Into<String>, span: Range<usize>) -> Self {
        Self {
            message: message.into(),
            span: Some(span),
        }
    }
}

/// Calculates a line in words of one kind. Numbers without a prefix are read in `base`, and
/// brackets that are open at the end count as closed.
pub fn calculate(line: &str, base: Base, kind: Kind, known: &[Known]) -> Result<Answer, Mistake> {
    let mut reader = Reader {
        line,
        base,
        kind,
        known,
        tokens: token::tokens(line),
        next: 0,
        depth: 0,
        cuts: Vec::new(),
        remainders: Vec::new(),
    };
    let answer = reader.expression(0)?;
    if let Some((part, span)) = reader.peek() {
        let message = match part {
            Part::Close => "This bracket has no partner",
            _ => "A sign is missing before this",
        };
        return Err(Mistake::new(message, span));
    }
    let mut notes = reader.cuts;
    notes.append(&mut reader.remainders);
    Ok(Answer {
        word: answer.word,
        notes,
    })
}

struct Reader<'a> {
    line: &'a str,
    base: Base,
    kind: Kind,
    known: &'a [Known<'a>],
    tokens: Vec<Token>,
    next: usize,
    depth: usize,
    cuts: Vec<Note>,
    remainders: Vec<Note>,
}

/// A value, and where it is in the line.
struct Value {
    word: Word,
    span: Range<usize>,
}

impl Reader<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.next).cloned()
    }

    /// Where the part before the next one ends.
    fn end(&self) -> usize {
        let last = self.next.checked_sub(1).and_then(|i| self.tokens.get(i));
        last.map_or(0, |(_, span)| span.end)
    }

    /// Reads operators of this level and higher.
    fn expression(&mut self, least: u32) -> Result<Value, Mistake> {
        let mut left = self.value()?;
        while let Some((part, span)) = self.peek() {
            let operator = match part {
                Part::Operator(operator) if operator.level() >= least => operator,
                Part::Other => return Err(self.unreadable(span)),
                _ => break,
            };
            self.next += 1;
            let right = self.expression(operator.level() + 1)?;
            left = self.step(operator, &left, &right)?;
        }
        Ok(left)
    }

    fn value(&mut self) -> Result<Value, Mistake> {
        let Some((part, span)) = self.peek() else {
            let end = self.line.len();
            return Err(Mistake::new("Something is missing at the end", end..end));
        };
        self.next += 1;
        match part {
            Part::Run => self.run(span.clone(), None),
            Part::Operator(Operator::Minus) => self.negative(span),
            Part::Operator(Operator::Plus) => {
                let value = self.nested(&span, Self::value)?;
                Ok(Value {
                    word: value.word,
                    span: span.start..value.span.end,
                })
            }
            Part::Not => {
                let value = self.nested(&span, Self::value)?;
                Ok(Value {
                    word: Word::from_bits(!value.word.bits(), self.kind),
                    span: span.start..value.span.end,
                })
            }
            Part::Open => {
                let value = self.nested(&span, |reader| reader.expression(0))?;
                match self.peek() {
                    None => {}
                    Some((Part::Close, _)) => self.next += 1,
                    Some((_, span)) => {
                        return Err(Mistake::new("A sign is missing before this", span));
                    }
                }
                Ok(Value {
                    word: value.word,
                    span: span.start..self.end(),
                })
            }
            Part::Other => Err(self.unreadable(span)),
            Part::Operator(_) | Part::Close => Err(Mistake::new("A value is missing here", span)),
        }
    }

    fn nested(
        &mut self,
        span: &Range<usize>,
        read: impl FnOnce(&mut Self) -> Result<Value, Mistake>,
    ) -> Result<Value, Mistake> {
        if self.depth == DEEPEST {
            return Err(Mistake::new("This is nested too deeply", span.clone()));
        }
        self.depth += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }

    /// What follows a minus sign.
    fn negative(&mut self, sign: Range<usize>) -> Result<Value, Mistake> {
        if let Some((Part::Run, span)) = self.peek()
            && let Ok(number) = token::number(&self.line[span.clone()], self.base)
            && number.takes_sign(self.kind)
        {
            self.next += 1;
            return self.run(span, Some(sign));
        }
        let value = self.nested(&sign, Self::value)?;
        let exact = value.word.exact();
        let span = sign.start..value.span.end;
        Ok(self.cut(Exact::new(!exact.is_negative(), exact.magnitude()), span))
    }

    /// Reads a number or a name. The sign is one that belongs to the number.
    fn run(&mut self, span: Range<usize>, sign: Option<Range<usize>>) -> Result<Value, Mistake> {
        let run = &self.line[span.clone()];
        if let Some(known) = self.known.iter().find(|known| known.name == run) {
            return Ok(self.cut(known.value, span));
        }
        let message = match token::number(run, self.base) {
            Ok(number) => {
                let span = sign.as_ref().map_or(span.start, |sign| sign.start)..span.end;
                let Some(word) = number.word(sign.is_some(), self.kind) else {
                    let text = &self.line[span.clone()];
                    return Err(Mistake::new(self.does_not_fit(text, number.base), span));
                };
                return Ok(Value { word, span });
            }
            Err(NotANumber::Name) if run == "ans" => "There is no earlier answer yet".into(),
            Err(NotANumber::Name) => format!("{run} has no value here"),
            Err(NotANumber::NoDigits) => format!("Digits are missing after {run}"),
            Err(NotANumber::Ambiguous) => {
                let hex = run[1..].to_ascii_uppercase();
                let binary = token::number(run, Base::Binary).ok();
                let binary = binary.and_then(|number| number.word(false, self.kind));
                match binary {
                    Some(word) => format!(
                        "{run} can be hex or binary. Write {hex} for the hex number, {} for the \
                         binary one",
                        word.to_code(Base::Hex)
                    ),
                    None => format!("{run} can be hex or binary. Write {hex} for the hex number"),
                }
            }
            Err(NotANumber::Digit(place, base)) => {
                let digit = run[place..].chars().next().unwrap_or_default();
                let base = match base {
                    Base::Hex => "a hex",
                    Base::Decimal => "a decimal",
                    Base::Octal => "an octal",
                    Base::Binary => "a binary",
                };
                let start = span.start + place;
                let span = start..start + digit.len_utf8();
                return Err(Mistake::new(format!("{digit} is not {base} digit"), span));
            }
        };
        Err(Mistake::new(message, span))
    }

    fn does_not_fit(&self, number: &str, base: Base) -> String {
        let bits = self.kind.size.bits();
        if base != Base::Decimal {
            return format!("{number} does not fit in {bits} bits");
        }
        let signed = if self.kind.signed {
            "signed"
        } else {
            "unsigned"
        };
        let (least, most) = token::range(self.kind);
        format!(
            "{number} does not fit: {signed} {bits}-bit numbers go from {} to {}",
            least.exact(),
            most.exact()
        )
    }

    fn unreadable(&self, span: Range<usize>) -> Mistake {
        let message = match &self.line[span.clone()] {
            "." => "This mode has whole numbers only",
            _ => "This character has no meaning here",
        };
        Mistake::new(message, span)
    }

    /// Cuts the result of a step to the word size, and notes it if that changed it.
    fn cut(&mut self, exact: Exact, span: Range<usize>) -> Value {
        let (word, is_cut) = Word::cut(exact, self.kind);
        if is_cut {
            self.cuts.push(Note::Cut {
                step: span.clone(),
                exact,
                word,
            });
        }
        Value { word, span }
    }

    fn step(&mut self, operator: Operator, left: &Value, right: &Value) -> Result<Value, Mistake> {
        use Operator::*;
        let span = left.span.start..right.span.end;
        let (a, b) = (left.word, right.word);
        let (x, y) = (a.exact(), b.exact());
        let is_negative = x.is_negative() != y.is_negative();
        let bits = match operator {
            Plus | Minus => {
                let flips = operator == Minus;
                let y = Exact::new(y.is_negative() != flips, y.magnitude());
                // Two words together are far below 128 bits.
                let sum = x.checked_add(y).unwrap_or_default();
                return Ok(self.cut(sum, span));
            }
            Times => {
                // Two words of 64 bits have at most 128 together.
                let magnitude = x.magnitude() * y.magnitude();
                return Ok(self.cut(Exact::new(is_negative, magnitude), span));
            }
            Divide | Remainder => {
                if y.magnitude() == 0 {
                    return Err(Mistake::new("Cannot divide by zero", span));
                }
                let rest = Exact::new(x.is_negative(), x.magnitude() % y.magnitude());
                if operator == Remainder {
                    return Ok(self.cut(rest, span));
                }
                if rest.magnitude() != 0 {
                    self.remainders.push(Note::Remainder {
                        step: span.clone(),
                        remainder: Word::cut(rest, self.kind).0,
                    });
                }
                let quotient = Exact::new(is_negative, x.magnitude() / y.magnitude());
                return Ok(self.cut(quotient, span));
            }
            ShiftLeft | ShiftRight | LogicalRight => {
                if y.is_negative() {
                    let message = "A shift needs a number that is not negative";
                    return Err(Mistake::new(message, right.span.clone()));
                }
                let count = u32::try_from(y.magnitude()).unwrap_or(u32::MAX);
                shift(operator, a, count)
            }
            RotateLeft => rotate(a, b.bits()),
            RotateRight => rotate(a, b.bits().wrapping_neg()),
            And => a.bits() & b.bits(),
            Nand => !(a.bits() & b.bits()),
            Xor => a.bits() ^ b.bits(),
            Or => a.bits() | b.bits(),
            Nor => !(a.bits() | b.bits()),
        };
        Ok(Value {
            word: Word::from_bits(bits, self.kind),
            span,
        })
    }
}

fn shift(operator: Operator, word: Word, count: u32) -> u64 {
    match operator {
        Operator::ShiftLeft => word.bits().checked_shl(count).unwrap_or(0),
        Operator::ShiftRight if word.is_negative() => {
            // Shifting the flipped bits fills with zeros, which flip back to ones.
            let flipped = Word::from_bits(!word.bits(), word.kind());
            !flipped.bits().checked_shr(count).unwrap_or(0)
        }
        _ => word.bits().checked_shr(count).unwrap_or(0),
    }
}

/// Rotates to the left. Every size divides 2^64, so a count can wrap around before.
fn rotate(word: Word, count: u64) -> u64 {
    let size = word.kind().size.bits();
    let count = (count % u64::from(size)) as u32;
    let right = word.bits().checked_shr(size - count).unwrap_or(0);
    word.bits() << count | right
}
