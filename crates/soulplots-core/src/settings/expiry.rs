//! When plots of players who stay away are given back.

use soulkit::config::{self, List, Rule, Switch, Text, Whole};
use soulkit::message::Message;
use soulkit::settings;

settings! {
    /// Which plots expire, once enabled-components.plot-expiry is on. A plot expires when all of its
    /// owners have been away long enough; never while one of them is online, while the server does not
    /// know when they were there last, or while the flag keep holds, and never a plot of the server.
    pub struct Expiry {
        /// Days since the last of its owners was online.
        days: u32 = 90 => Whole(1, 36_500),
        /// The worlds in which this holds; "*": all of them.
        worlds: Vec<String> = vec!["*".to_owned()] => List(Text, 1000),
        /// Plots of owners who came to the server for the first time at least so many days ago do not
        /// expire. -1: the age of an account does not matter.
        skip_account_age_days: i32 = -1 => Whole(-1, 36_500),
        /// Whether owners the server knows neither a name nor any data of count as away. Leave this off
        /// after moving to another server without the data of the players, or every plot expires.
        delete_if_owner_is_unknown: bool = false => Switch,
        /// Plots expire only while an area has more plots than this, the oldest first. -1: always.
        required_plots: i32 = -1 => Whole(-1, i32::MAX),
        /// Whether staff with the permission soulplots.admin.command.autoclear decide about each one on
        /// entering it. false: the plots are deleted by themselves, with everything on them.
        confirmation: bool = true => Switch,
        /// -1: every expired plot goes, whatever is built on it. Plots cannot be judged by their builds
        /// yet, so nothing else is accepted.
        threshold: i32 = -1 => NoThreshold,
    }
}

/// Only -1: with any other value an admin expects some plots to stay, and all would go.
#[derive(Clone, Copy, Debug)]
struct NoThreshold;

impl Rule for NoThreshold {
    type Value = i32;

    fn read(&self, value: &config::Value<'_>) -> Result<i32, Message> {
        let is_none = value.as_whole() == Some(-1);
        is_none
            .then_some(-1)
            .ok_or_else(|| Message::new("setup.no-threshold"))
    }

    fn write(&self, value: &i32) -> String {
        value.to_string()
    }
}
