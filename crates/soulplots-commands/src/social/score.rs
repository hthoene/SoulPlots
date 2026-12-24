//! What ratings amount to.

use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::settings::Ratings;

use crate::access::Spot;

/// The points of a like and of a dislike.
pub const LIKES: [u8; 2] = [10, 1];
/// The most points without categories, and in each category.
pub const MOST: u8 = 10;
pub const MOST_EACH: u8 = 8;
/// So many ratings of an average plot count with those a plot has, so that a single good one does
/// not win over many.
const PRIOR: f64 = 3.0;

/// The sum of what each player gives on average, and how many they are.
fn sum(plot: &Plot) -> (f64, u32) {
    let ratings = plot.more().map_or(&[][..], |more| &more.ratings);
    let mut all = (0.0, 0);
    for rating in ratings {
        let count = u32::try_from(rating.points.len()).unwrap_or(u32::MAX);
        if count > 0 {
            let points: u32 = rating.points.iter().map(|&point| u32::from(point)).sum();
            all.0 += f64::from(points) / f64::from(count);
            all.1 += 1;
        }
    }
    all
}

/// The ratings of a plot in words; `None` if there are none.
pub fn shown(plot: &Plot, settings: &Ratings) -> Option<Message> {
    let (sum, count) = sum(plot);
    if count == 0 {
        return None;
    }
    if settings.use_likes {
        let ratings = &plot.more()?.ratings;
        let likes = ratings.iter().filter(|rating| is_like(&rating.points));
        let likes = likes.count();
        let line = Message::new("social.likes").arg(likes);
        return Some(line.arg(ratings.len() - likes));
    }
    let most = if settings.categories.is_empty() {
        MOST
    } else {
        MOST_EACH
    };
    let mean = sum / f64::from(count);
    let line = Message::new("social.mean").arg(format!("{mean:.1}"));
    Some(line.arg(most).arg(count))
}

fn is_like(points: &[u8]) -> bool {
    points.iter().all(|&point| point > MOST / 2)
}

/// Puts the best rated plots first; those without ratings stand with the average ones.
pub fn best_first(plots: &mut [(Spot, Option<&Plot>)]) {
    let sum_of = |plot: Option<&Plot>| plot.map_or((0.0, 0), sum);
    let all = plots.iter().map(|(_, plot)| sum_of(*plot));
    let all = all.fold((0.0, 0), |all: (f64, u32), one| {
        (all.0 + one.0, all.1 + one.1)
    });
    let average = if all.1 == 0 {
        0.0
    } else {
        all.0 / f64::from(all.1)
    };
    let score = |plot: Option<&Plot>| {
        let (sum, count) = sum_of(plot);
        (sum + PRIOR * average) / (f64::from(count) + PRIOR)
    };
    plots.sort_by(|one, other| score(other.1).total_cmp(&score(one.1)));
}

/// Whether anybody has rated it.
pub fn is_rated(plot: &Plot) -> bool {
    plot.more().is_some_and(|more| !more.ratings.is_empty())
}
