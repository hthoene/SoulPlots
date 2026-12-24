//! Prices of an area.

use std::sync::Arc;

use souledit_core::common::random::PositionRandom;
use souledit_core::expr::{ExprError, Expression, Memory, Place, Variables};
use soulkit::pos::BlockPos;

/// How the settings write the number of plots.
const PLOTS: &str = "{plots}";
/// The same as a variable.
const VARIABLE: &str = "plots";

/// What something costs: `100`, or `100 * {plots}` for more with each plot somebody has.
#[derive(Clone, Debug)]
pub struct Price(Kind);

#[derive(Clone, Debug)]
enum Kind {
    Number(f64),
    Formula {
        text: Arc<str>,
        formula: Arc<Expression>,
    },
}

/// What claiming, merging and giving up a plot costs or brings in an area.
#[derive(Clone, Debug, PartialEq)]
pub struct Prices {
    /// `economy.prices.claim`.
    pub claim: Price,
    /// `economy.prices.merge`, for each plot joined.
    pub merge: Price,
    /// `economy.prices.sell`, which the owner gets for each plot given up.
    pub sell: Price,
}

/// Why a price has no value: the formula takes too long, or its result is no amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceError;

impl Price {
    /// The same for everybody.
    pub const fn fixed(number: f64) -> Self {
        Self(Kind::Number(number))
    }

    /// Reads one. It follows the rules of `SoulEdit`'s expressions.
    pub fn parse(text: &str) -> Result<Self, ExprError> {
        let formula = text.trim().replace(PLOTS, VARIABLE);
        let names = Variables {
            names: &[VARIABLE],
            world: false,
        };
        let formula = Expression::parse(&formula, names)?;
        Ok(Self(Kind::Formula {
            text: text.trim().into(),
            formula: Arc::new(formula),
        }))
    }

    /// The number, if it is no formula.
    pub const fn number(&self) -> Option<f64> {
        match self.0 {
            Kind::Number(number) => Some(number),
            Kind::Formula { .. } => None,
        }
    }

    /// The formula, as the settings have it; empty for a number.
    pub fn text(&self) -> &str {
        match &self.0 {
            Kind::Number(_) => "",
            Kind::Formula { text, .. } => text,
        }
    }

    /// The price for somebody who has so many plots, in whole hundredths. Below 0 it is nothing.
    #[allow(clippy::cast_precision_loss, reason = "nobody has that many plots")]
    pub fn of(&self, plots: usize) -> Result<f64, PriceError> {
        let formula = match &self.0 {
            Kind::Number(number) => return Ok(*number),
            Kind::Formula { formula, .. } => formula,
        };
        let mut place = Place {
            at: BlockPos::new(0, 0, 0),
            random: PositionRandom::new(0),
            world: None,
            shared: &mut Memory::new(),
        };
        let mut frame = formula.frame();
        let price = formula.run(&mut frame, &[plots as f64], &mut place);
        let price = price.map_err(|_| PriceError)?;
        if price.is_finite() {
            Ok((price.max(0.0) * 100.0).round() / 100.0)
        } else {
            Err(PriceError)
        }
    }

    /// The price of several plots, one after the other: each one counts for the next.
    pub fn of_more(&self, plots: usize, more: usize) -> Result<f64, PriceError> {
        (plots..plots + more).map(|plots| self.of(plots)).sum()
    }
}

impl PartialEq for Price {
    fn eq(&self, other: &Self) -> bool {
        self.number() == other.number() && self.text() == other.text()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_can_grow_with_the_plots() {
        let price = |text: &str| Price::parse(text).unwrap();
        assert_eq!(price("100").of(7), Ok(100.0));
        assert_eq!(price("100 * {plots}").of(3), Ok(300.0));
        assert_eq!(price("100 * 1.5 ^ {plots}").of(2), Ok(225.0));
        assert_eq!(price("10 / 3").of(0), Ok(3.33));
        assert_eq!(price("5 - {plots}").of(9), Ok(0.0));
        assert_eq!(price("50 * {plots}").of_more(1, 3), Ok(300.0));
        assert_eq!(price("1 / {plots}").of(0), Err(PriceError));
        for wrong in ["", "100 *", "{plot}", "ten"] {
            assert!(Price::parse(wrong).is_err(), "{wrong}");
        }
    }
}
