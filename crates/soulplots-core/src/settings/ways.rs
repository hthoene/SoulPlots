//! How many plots somebody can have, and how one gets to them.

use soulkit::config::{Switch, Whole};
use soulkit::settings;

settings! {
    /// Permissions such as soulplots.plot.5 say how many plots a player can have, and
    /// soulplots.trust.5, soulplots.add.5 and soulplots.deny.5 how long the lists of a plot can be.
    /// Without any number it is 0.
    pub struct Limit {
        /// Whether the plots of all areas count together. false: each area by itself.
        global: bool = false => Switch; mark(careful),
        /// The highest number that is looked for in such a permission. More is only possible without a
        /// limit, with * instead of the number.
        max_plots: u32 = 127 => Whole(1, 10_000); mark(careful) unit "plots",
    }
}

settings! {
    pub struct Teleport {
        /// Whether /plot claim takes the player to the plot.
        on_claim: bool = true => Switch; mark(normal),
        /// The same for /plot auto.
        on_auto: bool = true => Switch; mark(normal),
        /// Whether everybody on a plot is brought to the road when it is cleared.
        on_clear: bool = false => Switch; mark(normal),
        /// The same for /plot delete.
        on_delete: bool = false => Switch; mark(normal),
        /// Whether players come to their own first plot whenever they join the server.
        on_login: bool = false => Switch; mark(normal),
        /// The same when they come back to life.
        on_death: bool = false => Switch; mark(normal),
        /// Seconds one has to stand still before a command takes one to a plot. Not for players with
        /// the permission soulplots.teleport.delay.bypass.
        delay: u32 = 0 => Whole(0, 3600); mark(careful) unit "seconds",
        /// Whether plots of several worlds are counted world by world instead of by age alone, as in
        /// /plot home 2.
        per_world_visit: bool = false => Switch; mark(normal),
        /// Whether a merged plot is found by the names of all of its owners. false: only by that of
        /// the owner of its lowest id.
        visit_merged_owners: bool = true => Switch; mark(normal),
    }
}
