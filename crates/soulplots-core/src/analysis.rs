//! How much work is in a plot, from its blocks: ten values, and one number made of them with the weights
//! of the settings. Section 17.3 of the specification. The values come from
//! [`Measuring`](crate::work::Measuring).

use crate::settings::Calibration;

/// What is measured in each column of blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    /// Blocks that untouched ground does not have there.
    Changes,
    /// Sides of blocks that air touches.
    Faces,
    /// Different states of blocks.
    Data,
    /// Blocks of air.
    Air,
    /// Different blocks.
    Variety,
}

/// How many there are.
const COUNT: usize = Metric::ALL.len();

/// Fewer rated plots say nothing.
pub const LEAST_RATED: usize = 10;
/// The highest weight that is found by itself. Values lie up to a hundred times apart.
const HEAVIEST: f64 = 1000.0;

/// The sums over the columns that were looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sums {
    columns: u64,
    totals: [u64; COUNT],
    squares: [u64; COUNT],
}

/// What was measured: a hundred times the mean of each [`Metric`] over all columns, and a hundred times
/// its standard deviation, in the order of [`Metric::ALL`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Values {
    /// The means.
    pub means: [i64; COUNT],
    /// The standard deviations.
    pub spreads: [i64; COUNT],
}

impl Metric {
    /// All of them, as they are shown.
    pub const ALL: [Self; 5] = [
        Self::Changes,
        Self::Faces,
        Self::Data,
        Self::Air,
        Self::Variety,
    ];

    /// The name of its setting; that for the spread has `-sd` behind it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Changes => "changes",
            Self::Faces => "faces",
            Self::Data => "data",
            Self::Air => "air",
            Self::Variety => "variety",
        }
    }
}

impl Sums {
    /// Takes in a column.
    pub fn add(&mut self, column: [u32; COUNT]) {
        self.columns += 1;
        for (at, value) in column.into_iter().enumerate() {
            self.totals[at] += u64::from(value);
            self.squares[at] += u64::from(value) * u64::from(value);
        }
    }

    /// Both together.
    pub fn unite(&mut self, other: &Self) {
        self.columns += other.columns;
        for at in 0..COUNT {
            self.totals[at] += other.totals[at];
            self.squares[at] += other.squares[at];
        }
    }

    /// The values; all 0 if there was no column.
    pub fn values(&self) -> Values {
        let mut values = Values::default();
        let columns = u128::from(self.columns);
        if columns == 0 {
            return values;
        }
        let whole = |number: u128| i64::try_from(number).unwrap_or(i64::MAX);
        for at in 0..COUNT {
            let (sum, squares) = (u128::from(self.totals[at]), u128::from(self.squares[at]));
            values.means[at] = whole((sum * 100 + columns / 2) / columns);
            let variance = (columns * squares - sum * sum) * 10_000 / (columns * columns);
            values.spreads[at] = whole(variance.isqrt());
        }
        values
    }
}

impl Values {
    /// The sum of all values with their weights.
    pub fn complexity(&self, weights: &Calibration) -> i64 {
        let (means, spreads) = weights.weights();
        let sum = |values: &[i64; COUNT], weights: [i32; COUNT]| {
            let parts = values.iter().zip(weights);
            parts.fold(0_i64, |sum, (value, weight)| {
                sum.saturating_add(value.saturating_mul(weight.into()))
            })
        };
        sum(&self.means, means).saturating_add(sum(&self.spreads, spreads))
    }

    #[allow(clippy::cast_precision_loss, reason = "far smaller than that")]
    fn all(&self) -> [f64; COUNT * 2] {
        std::array::from_fn(|at| {
            let value = if at < COUNT {
                self.means[at]
            } else {
                self.spreads[at - COUNT]
            };
            value as f64
        })
    }
}

/// Weights with which plots that players rate higher have a higher complexity, and the threshold below
/// which about so many percent of these plots lie. `None` if there are too few or nothing about them goes
/// along with the ratings.
///
/// Each value weighs the more, the better it goes along with the ratings and the less it varies by
/// itself. One that goes the other way does not count.
pub fn calibrate(rated: &[(Values, f64)], percent: u32) -> Option<(Calibration, i32)> {
    if rated.len() < LEAST_RATED {
        return None;
    }
    let ratings: Vec<f64> = rated.iter().map(|(_, rating)| *rating).collect();
    let values: Vec<_> = rated.iter().map(|(values, _)| values.all()).collect();
    let weights: [f64; COUNT * 2] = std::array::from_fn(|at| {
        let own: Vec<f64> = values.iter().map(|values| values[at]).collect();
        let (related, spread) = (correlation(&own, &ratings), spread(&own));
        if related > 0.0 && spread > 0.0 {
            related / spread
        } else {
            0.0
        }
    });
    let heaviest = weights.iter().copied().fold(0.0, f64::max);
    if heaviest <= 0.0 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, reason = "at most HEAVIEST")]
    let whole = weights.map(|weight| (weight / heaviest * HEAVIEST).round() as i32);
    let calibration = Calibration::with_weights(
        std::array::from_fn(|at| whole[at]),
        std::array::from_fn(|at| whole[at + COUNT]),
    );
    let mut all: Vec<i64> = rated
        .iter()
        .map(|(values, _)| values.complexity(&calibration))
        .collect();
    all.sort_unstable();
    let below = all.len() * percent as usize / 100;
    let threshold = all.get(below).or(all.last()).copied().unwrap_or_default();
    Some((calibration, i32::try_from(threshold).unwrap_or(i32::MAX)))
}

#[allow(clippy::cast_precision_loss, reason = "nobody has that many plots")]
fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn spread(values: &[f64]) -> f64 {
    let mean_value = mean(values);
    let squares: Vec<f64> = values
        .iter()
        .map(|value| (value - mean_value).powi(2))
        .collect();
    mean(&squares).sqrt()
}

/// Between -1 and 1; 0 if one of them is always the same.
fn correlation(one: &[f64], other: &[f64]) -> f64 {
    let (mean_one, mean_other) = (mean(one), mean(other));
    let products: Vec<f64> = one
        .iter()
        .zip(other)
        .map(|(a, b)| (a - mean_one) * (b - mean_other))
        .collect();
    let spreads = spread(one) * spread(other);
    if spreads > 0.0 {
        mean(&products) / spreads
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sums(columns: &[[u32; COUNT]]) -> Sums {
        let mut sums = Sums::default();
        for column in columns {
            sums.add(*column);
        }
        sums
    }

    #[test]
    fn values_are_a_hundred_times_the_mean_and_the_spread() {
        // As the documentation of the original has it: seven changes in each column are 700.
        let all = sums(&[[7, 0, 1, 10, 2], [7, 4, 1, 20, 4]]);
        let values = all.values();
        assert_eq!(values.means, [700, 200, 100, 1500, 300]);
        assert_eq!(values.spreads, [0, 200, 0, 500, 100]);
        let mut parts = sums(&[[7, 0, 1, 10, 2]]);
        parts.unite(&sums(&[[7, 4, 1, 20, 4]]));
        assert_eq!(parts, all);
        assert_eq!(Sums::default().values(), Values::default());

        assert_eq!(values.complexity(&Calibration::default()), 0);
        let weights = Calibration::with_weights([1, 0, 0, 0, 0], [0, 2, 0, 0, -1]);
        assert_eq!(values.complexity(&weights), 700 + 400 - 100);
    }

    #[test]
    fn weights_follow_the_ratings() {
        // The more changes the better, the more air the worse; the rest is always the same.
        let plot = |number: u32| {
            let values = sums(&[[number * 3, 5, 5, 100 - number, 5]; 2]).values();
            (values, f64::from(number) / 2.0)
        };
        let rated: Vec<_> = (0..20).map(plot).collect();
        let (weights, threshold) = calibrate(&rated, 25).unwrap();
        assert_eq!(
            weights,
            Calibration::with_weights([1000, 0, 0, 0, 0], [0; COUNT])
        );
        let complexity = |values: &Values| values.complexity(&weights);
        let below = rated
            .iter()
            .filter(|(values, _)| complexity(values) < threshold.into());
        assert_eq!(below.count(), 5);
        assert_eq!(calibrate(&rated[..9], 25), None);
        let alike: Vec<_> = rated.iter().map(|(values, _)| (*values, 3.0)).collect();
        assert_eq!(calibrate(&alike, 25), None);
        // Everything lies below what lies highest, but for that itself.
        assert!(calibrate(&rated, 100).is_some());
    }
}
