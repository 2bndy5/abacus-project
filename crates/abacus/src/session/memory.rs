//! Adding to the memory, which can take a while for values with many roots.

use super::{Answer, Value, Work, answer::both_forms};
use abacus_cas::{AngleUnit, Expr, Limits};

/// A value to add to a stored one, when it is its turn.
#[derive(Clone, Debug)]
pub(super) struct Addition {
    pub index: usize,
    pub is_subtracted: bool,
    pub value: Value,
    pub angle: AngleUnit,
    pub digits: usize,
}

/// A sum for the memory.
#[derive(Clone, Debug)]
pub struct MemoryJob {
    pub(super) stored: Option<Value>,
    pub(super) addition: Addition,
}

/// The new value, or `None` if it is past the limits.
#[derive(Clone, Debug)]
pub struct MemoryOutcome(pub(super) Option<Answer>);

impl MemoryJob {
    fn sum(&self) -> Option<Answer> {
        let limits = &Limits::DEFAULT;
        let Addition { value, .. } = &self.addition;
        let sign = if self.addition.is_subtracted { -1 } else { 1 };
        let term = Expr::product(vec![Expr::integer(sign), value.expr.clone()], limits);
        let stored = self.stored.as_ref();
        let before = stored.map_or(Expr::integer(0), |stored| stored.expr.clone());
        let value = Value {
            expr: Expr::sum(vec![before, term.ok()?], limits).ok()?,
            is_decimal: value.is_decimal || stored.is_some_and(|stored| stored.is_decimal),
        };
        both_forms(value, self.addition.angle, self.addition.digits, limits).ok()
    }
}

impl Work for MemoryJob {
    type Outcome = MemoryOutcome;

    fn work(&mut self) -> Option<MemoryOutcome> {
        Some(MemoryOutcome(self.sum()))
    }

    fn is_optional(&self) -> bool {
        false
    }

    fn failed(&mut self) -> Option<MemoryOutcome> {
        Some(MemoryOutcome(None))
    }
}
