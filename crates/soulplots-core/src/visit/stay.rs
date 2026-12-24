//! What holds for a player as long as they are at a place.

use std::sync::Arc;

use soulkit_protect::effect::{GameMode, Steps, Time, Wants, Weather};

use super::at::{At, Ground};
use crate::decide::Pass;
use crate::flag::{self, Flag, Value};
use crate::plot::Standing;
use crate::view::View;

/// Ticks of a day.
const DAY: u32 = 24_000;

/// What holds for one player at one place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stay {
    /// What SoulKit applies and takes back.
    pub wants: Wants,
    /// Whether one can fly; `None`: as the game mode has it.
    pub flies: Option<bool>,
    /// The disc that is played, by the name of its item.
    pub music: Option<Arc<str>>,
    /// How far the world goes, in blocks from its middle.
    pub border: Option<i32>,
}

/// What holds for a player here. `sees_time` is whether they want to see time and weather of
/// plots; `has` whether they have a permission, asked only where it matters.
pub fn stay(
    view: &View,
    at: At,
    player: u128,
    sees_time: bool,
    has: impl Fn(Pass) -> bool,
) -> Stay {
    let Some(here) = Ground::of(view, &at) else {
        return Stay::default();
    };
    let steps = |flag| match here.value(flag) {
        Some(&Value::Interval { seconds, amount }) => Some(Steps {
            every: seconds,
            by: amount.into(),
            min: 0.0,
            max: f64::MAX,
        }),
        _ => None,
    };
    let time = match here.value(flag::TIME) {
        #[allow(clippy::cast_possible_wrap, reason = "less than a day")]
        Some(&Value::Whole(time)) => Some(Time::Fixed((time % DAY) as i32)),
        _ => None,
    };
    let weather = here.choice(flag::WEATHER).map(|weather| {
        if weather == "rain" {
            Weather::Rain
        } else {
            Weather::Clear
        }
    });
    let flies = match here.choice(flag::FLY) {
        Some("enabled") => Some(true),
        Some("disabled") if !has(Pass::Flight) => Some(false),
        _ => None,
    };
    Stay {
        wants: Wants {
            mode: mode(&here, player).filter(|_| !has(Pass::GameMode)),
            time: time.filter(|_| sees_time),
            weather: weather.filter(|_| sees_time),
            heal: steps(flag::HEAL),
            feed: steps(flag::FEED),
            is_safe: false,
        },
        flies,
        music: match here.value(flag::MUSIC) {
            Some(Value::Text(disc)) => Some(Arc::clone(disc)),
            _ => None,
        },
        border: here.area.border().filter(|_| !has(Pass::Border)),
    }
}

/// The game mode of the plot, or else that of the whole area.
fn mode(here: &Ground<'_>, player: u128) -> Option<GameMode> {
    let of = |flag: Flag| {
        let name = here.choice(flag)?;
        GameMode::ALL.into_iter().find(|mode| mode.name() == name)
    };
    let is_guest = matches!(here.standing(player), Standing::Guest | Standing::Denied);
    let guests = if is_guest {
        of(flag::GUEST_GAMEMODE)
    } else {
        None
    };
    guests
        .or_else(|| of(flag::GAMEMODE))
        .or(here.area.rules.game_mode)
}
