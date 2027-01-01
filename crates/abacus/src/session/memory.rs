//! The stored values, and adding to them, which can take a while for values with many roots.

use super::{Answer, Value, Work, answer::both_forms};
use abacus_cas::{AngleUnit, Expr, Limits};

/// Stored values, newest first. Each keeps its number for as long as it is there.
#[derive(Clone, Debug)]
pub(super) struct Stored<T> {
    values: Vec<T>,
    /// As many as there are values, and each smaller than the one before.
    numbers: Vec<u32>,
}

impl<T> Default for Stored<T> {
    fn default() -> Self {
        Self::new(Vec::new(), Vec::new())
    }
}

impl<T> Stored<T> {
    /// Numbers that cannot be, such as those of an older file, are replaced.
    pub fn new(values: Vec<T>, mut numbers: Vec<u32>) -> Self {
        // The highest one leaves room for more.
        let can_be = numbers.len() == values.len()
            && numbers.is_sorted_by(|newer, older| newer > older)
            && numbers
                .iter()
                .all(|number| (1..u32::MAX / 2).contains(number));
        if !can_be {
            numbers = (1..).take(values.len()).collect();
            numbers.reverse();
        }
        Self { values, numbers }
    }

    pub fn values(&self) -> &[T] {
        &self.values
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.values.get_mut(index)
    }

    pub fn numbers(&self) -> &[u32] {
        &self.numbers
    }

    fn next_number(&self) -> u32 {
        self.numbers.first().map_or(1, |newest| newest + 1)
    }

    pub fn store(&mut self, value: T) {
        self.numbers.insert(0, self.next_number());
        self.values.insert(0, value);
    }

    pub fn forget(&mut self, index: usize) {
        if index < self.values.len() {
            self.values.remove(index);
            self.numbers.remove(index);
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The name of a value in the list.
    pub fn name(&self, index: usize) -> Option<String> {
        Some(name(*self.numbers.get(index)?))
    }

    /// The name to recall a value by: its own, unless that means something else in the line. Then it
    /// is one that nothing in the list has.
    pub fn free_name(&self, index: usize, is_free: impl Fn(&str) -> bool) -> Option<String> {
        let own = *self.numbers.get(index)?;
        let mut names = std::iter::once(own).chain(self.next_number()..).map(name);
        names.find(|name| is_free(name))
    }
}

fn name(number: u32) -> String {
    format!("m{number}")
}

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
