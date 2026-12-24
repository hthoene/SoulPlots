//! `/plot rate`: gives points to somebody else's plot.

use soulkit::arguments;
use soulkit::command::kind::Kind;
use soulkit::command::run::Answer;
use soulkit::command::{Before, Caller, Fault, Offers, Optional, Outcome};
use soulkit::message::Message;

use super::{rating, score};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Button, Command, Effect, PLOT, SoulPlots, begin, look};

/// What stands behind the command.
#[derive(Clone, Debug, PartialEq, Eq)]
enum What {
    /// Points, one number for each category so far.
    Points(Vec<u8>),
    Next,
    Purge,
}

/// The type of [`What`]: `8`, with categories `5,3,8`.
#[derive(Debug)]
struct OneRating;

impl Kind<SoulPlots> for OneRating {
    type Value = What;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<What, Fault> {
        match text.to_ascii_lowercase().as_str() {
            "next" => return Ok(What::Next),
            "purge" => return Ok(What::Purge),
            _ => {}
        }
        let categories = &caller.own().settings.ratings.categories;
        let (counts, points) = if categories.is_empty() {
            (1, 1..=score::MOST)
        } else {
            (categories.len(), 0..=score::MOST_EACH)
        };
        let wrong = || {
            let line = Message::new("social.rate.wrong");
            let line = line.arg(*points.start()).arg(*points.end());
            Fault::all(text, line)
        };
        let read = |text: &str| text.parse().ok().filter(|point| points.contains(point));
        let all: Option<Vec<u8>> = text.split(',').map(read).collect();
        let all = all.filter(|all| all.len() <= counts);
        all.map(What::Points).ok_or_else(wrong)
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        if caller.own().settings.ratings.categories.is_empty() {
            for point in 1..=score::MOST {
                offers.add(&point.to_string());
            }
        }
        offers.add("next");
        offers.add("purge");
    }

    fn explain(&self) -> Message {
        Message::new("social.kind.rating")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        rating: Option<What> = Optional(OneRating),
    }
}

pub const COMMAND: Command = Command::new(&["rate", "rt"], "soulplots.rate", |given, call| {
    let input = Input::read(given)?;
    let (caller, player) = (call.caller(), call.player()?);
    let ratings = &call.own().settings.ratings;
    if ratings.use_likes {
        return Err(Message::new("social.rate.likes").into());
    }
    if input.rating == Some(What::Next) {
        return rating::next(call);
    }
    let spot = access::spot(caller, input.plot)?;
    let points = match input.rating {
        Some(What::Purge) => return rating::purge(caller, spot),
        Some(What::Points(points)) => points,
        _ => Vec::new(),
    };
    rating::check(caller, access::area(&call.own().view, spot)?, spot, player)?;
    if points.len() < ratings.categories.len() {
        return Ok(menu(caller, spot, &points));
    }
    if points.is_empty() {
        let line = Message::new("social.rate.missing").arg(1).arg(score::MOST);
        return Err(line.into());
    }
    done(caller, spot, player, &points)
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("social.rate");

fn done(caller: Asker<'_>, spot: Spot, player: u128, points: &[u8]) -> Answer<SoulPlots> {
    rating::give(caller, spot, player, points)?;
    let shown: Vec<_> = points.iter().map(ToString::to_string).collect();
    let line = Message::new("social.rate.done").arg(begin::name(caller, spot));
    Ok(look::done(line.arg(look::value(shown.join(", ")))).into())
}

/// Asks for the points of the next category. A click types the command with one number more.
fn menu(caller: Asker<'_>, spot: Spot, points: &[u8]) -> Outcome<SoulPlots> {
    let ratings = &caller.own().settings.ratings;
    let name = ratings.categories.get(points.len()).cloned();
    let title = Message::new("social.rate.menu").arg(Message::colored(name.unwrap_or_default()));
    let id = look::typed(&caller.own().view, spot);
    let mut before: Vec<_> = points.iter().map(ToString::to_string).collect();
    // Has a comma follow the last one.
    before.push(String::new());
    let before = before.join(",");
    let buttons = ratings.blocks().into_iter().zip(0..);
    let buttons = buttons.map(|(item, point): (&str, u8)| Button {
        item: item.to_owned(),
        name: Message::new("social.rate.points").arg(point).arg(score::MOST_EACH),
        lore: Vec::new(),
        line: format!("/plot {id} rate {before}{point}"),
    });
    Outcome::Own(Effect::Menu {
        title,
        buttons: buttons.collect(),
    })
}
