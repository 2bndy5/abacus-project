//! Writing an expression for someone who uses another unit of angles.

use super::{Expr, Head, Node};
use crate::{AngleUnit, Constant, Error, Limits, Rational};
use alloc::{vec, vec::Vec};

impl Expr {
    /// The same expression, written with angles in `unit`: what is `sin(pi/180)` in radians is
    /// `sin(1)` in degrees. Reading its text with that unit gives this expression back.
    ///
    /// Only show the result, or take it apart with [`Expr::view`]. Every other operation would
    /// take its angles for radians.
    ///
    /// # Errors
    ///
    /// When the result is larger than `limits` allow.
    pub fn for_angles(&self, unit: AngleUnit, limits: &Limits) -> Result<Self, Error> {
        match unit.per_half_turn() {
            Some(half_turn) => self.with_angles(half_turn, limits),
            None => Ok(self.clone()),
        }
    }

    fn with_angles(&self, half_turn: u32, limits: &Limits) -> Result<Self, Error> {
        let all = |parts: &[Self]| -> Result<Vec<Self>, Error> {
            (parts.iter())
                .map(|part| part.with_angles(half_turn, limits))
                .collect()
        };
        match self.view() {
            Node::Number(_) | Node::Constant(_) | Node::Variable(_) => Ok(self.clone()),
            Node::Sum(terms) => Self::sum(all(terms)?, limits),
            Node::Product(factors) => Self::product(all(factors)?, limits),
            Node::Power(base, exponent) => {
                let base = base.with_angles(half_turn, limits)?;
                base.power(&exponent.with_angles(half_turn, limits)?, limits)
            }
            // These are built as they are. Tidying would take their angles for radians.
            Node::Function(head @ (Head::Sin | Head::Cos | Head::Tan), args) => {
                let turn = Self::constant(Constant::Pi).invert(limits)?;
                let turn = turn.scale(&Rational::from(i64::from(half_turn)), limits)?;
                let mut angles = Vec::with_capacity(args.len());
                for arg in all(args)? {
                    let terms = match arg.view() {
                        Node::Sum(terms) => terms.clone(),
                        _ => vec![arg],
                    };
                    let terms = terms.into_iter();
                    let terms = terms.map(|term| Self::product(vec![term, turn.clone()], limits));
                    angles.push(Self::sum(terms.collect::<Result<_, _>>()?, limits)?);
                }
                Self::build(Node::Function(*head, angles), limits)
            }
            Node::Function(head @ (Head::Asin | Head::Acos | Head::Atan), args) => {
                let inner = Self::build(Node::Function(*head, all(args)?), limits)?;
                let radians = Self::constant(Constant::Pi);
                let radians = radians.scale(&Rational::ratio(1, half_turn), limits)?;
                Self::product(vec![inner, radians], limits)
            }
            Node::Function(head, args) => Self::function(*head, all(args)?, limits),
        }
    }
}
