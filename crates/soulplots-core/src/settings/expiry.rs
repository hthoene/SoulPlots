//! When plots of players who stay away are given back.

use soulkit::config::{List, Switch, Text, Whole};
use soulkit::settings;

settings! {
    /// Which plots expire, once enabled-components.plot-expiry is on. A plot expires when all of its
    /// owners have been away long enough; never while one of them is online, while the server does not
    /// know when they were there last, or while the flag keep holds, and never a plot of the server.
    pub struct Expiry {
        /// Days since the last of its owners was online.
        days: u32 = 90 => Whole(1, 36_500); mark(careful) unit "days",
        /// The worlds in which this holds; "*": all of them.
        worlds: Vec<String> = vec!["*".to_owned()] => List(Text, 1000); mark(careful),
        /// Plots of owners who came to the server for the first time at least so many days ago do not
        /// expire. -1: the age of an account does not matter.
        skip_account_age_days: i32 = -1 => Whole(-1, 36_500); mark(careful) none(-1) unit "days",
        /// Whether owners the server knows neither a name nor any data of count as away. Leave this off
        /// after moving to another server without the data of the players, or every plot expires.
        delete_if_owner_is_unknown: bool = false => Switch; mark(careful),
        /// Plots expire only while an area has more plots than this, the oldest first. -1: always.
        required_plots: i32 = -1 => Whole(-1, i32::MAX); mark(careful) none(-1),
        /// Whether staff with the permission soulplots.admin.command.autoclear decide about each one on
        /// entering it. false: the plots are deleted by themselves, with everything on them.
        confirmation: bool = true => Switch; mark(careful),
        /// Only expired plots with less work in them than this go: the sum of what is measured with the
        /// weights in calibration. /plot debugexec analyze shows it for a plot. -1: every expired plot goes,
        /// whatever is built on it, and nothing is measured.
        threshold: i32 = -1 => Whole(-1, i32::MAX); mark(careful) none(-1),
        calibration: Calibration,
    }
}

const WEIGHT: Whole<i32> = Whole(-1_000_000, 1_000_000);

settings! {
    /// How much each value of a plot weighs when a threshold is set. Each is a hundred times what the columns
    /// of the plot have on average, or, with -sd, a hundred times the standard deviation. /plot debugexec
    /// calibrate-analysis finds weights and a threshold from what players have rated.
    pub struct Calibration {
        /// Different blocks in a column.
        variety: i32 = 0 => WEIGHT; mark(normal),
        /// The standard deviation of that.
        variety_sd: i32 = 0 => WEIGHT; mark(normal),
        /// Blocks that untouched ground does not have there.
        changes: i32 = 0 => WEIGHT; mark(normal),
        /// The standard deviation of that.
        changes_sd: i32 = 1 => WEIGHT; mark(normal),
        /// Sides of blocks that air touches.
        faces: i32 = 0 => WEIGHT; mark(normal),
        /// The standard deviation of that.
        faces_sd: i32 = 0 => WEIGHT; mark(normal),
        /// Different states of blocks in a column.
        data: i32 = 0 => WEIGHT; mark(normal),
        /// The standard deviation of that.
        data_sd: i32 = 0 => WEIGHT; mark(normal),
        /// Blocks of air.
        air: i32 = 0 => WEIGHT; mark(normal),
        /// The standard deviation of that.
        air_sd: i32 = 0 => WEIGHT; mark(normal),
    }
}

impl Calibration {
    /// The weights of the means and of the spreads, in the order of [`Metric::ALL`](crate::analysis::Metric::ALL).
    pub const fn weights(&self) -> ([i32; 5], [i32; 5]) {
        (
            [self.changes, self.faces, self.data, self.air, self.variety],
            [
                self.changes_sd,
                self.faces_sd,
                self.data_sd,
                self.air_sd,
                self.variety_sd,
            ],
        )
    }

    /// The other way round.
    pub const fn with_weights(means: [i32; 5], spreads: [i32; 5]) -> Self {
        let [changes, faces, data, air, variety] = means;
        let [changes_sd, faces_sd, data_sd, air_sd, variety_sd] = spreads;
        Self {
            variety,
            variety_sd,
            changes,
            changes_sd,
            faces,
            faces_sd,
            data,
            data_sd,
            air,
            air_sd,
        }
    }
}
