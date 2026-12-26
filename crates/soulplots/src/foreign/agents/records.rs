//! What agents send and get.

use std::collections::BTreeMap;

use soulkit_api::sdk::BlockPos;
use soulkit_api::tools::WorldName;
use soulkit_api::{record, words};
use soulplots_api::{Ground, Side, Versions};

record! {
    /// Which plot: either `area` and `plot`, or `world` and `at`.
    pub struct Which {
        /// The name of the area.
        area: Option<String>,
        /// The id of the plot or of any part of it, `3;-2`.
        plot: Option<String>,
        /// Instead: the world.
        world: Option<WorldName>,
        /// Instead: a block in it.
        at: Option<BlockPos>,
        /// Whether the answer has the versions of the values, for `expects` of `change`.
        versions: bool = false,
    }
}

words! {
    /// What is at a place.
    pub enum Here {
        /// A plot.
        Plot = "plot",
        /// A road between plots.
        Road = "road",
        /// No plots at all.
        Nothing = "nothing",
    }
}

record! {
    /// What is there.
    pub struct Found {
        /// Whether it is a plot.
        here: Here,
        /// The area, unless there is nothing.
        area: Option<String>,
        /// The plot, if it is one.
        plot: Option<Lot>,
    }
}

record! {
    /// A plot.
    pub struct Lot {
        /// The name of its area.
        area: String,
        /// The name of its world.
        world: String,
        /// Its id, the lowest one if it was joined.
        plot: String,
        /// The ids of all its parts.
        parts: Vec<String>,
        /// The blocks of each part, from the lowest to the highest one of the world.
        boxes: Vec<Ground>,
        /// Whether it is taken. If not, it can be claimed.
        owned: bool,
        /// Its owners by name. One that is taken and has none belongs to the server.
        owners: Vec<String>,
        /// Who can always build; `*` is everybody.
        trusted: Vec<String>,
        /// Who can build while an owner is in the game.
        added: Vec<String>,
        /// Who has to stay outside.
        denied: Vec<String>,
        /// Its name, which a player has written.
        alias: Option<String>,
        /// How many days ago it was claimed.
        claimed_days_ago: Option<i64>,
        /// The flags set on it. All others are as in the area or by default.
        flags: BTreeMap<String, String>,
        /// Whether work is running on its ground, so that it cannot be changed now.
        in_work: bool,
        /// The versions of its values, if they were asked for.
        versions: Option<Versions>,
    }
}

record! {
    /// Which plots. All that is given has to fit.
    pub struct Search {
        /// Only in this area.
        area: Option<String>,
        /// Only of this owner, by name or UUID.
        owner: Option<String>,
        /// Only where this player is trusted or added, by name or UUID.
        member: Option<String>,
        /// The `next` of the answer before, for the plots behind it.
        after: Option<String>,
        /// How many at most, up to 200.
        count: u32 = 50,
    }
}

record! {
    /// A plot in a list.
    pub struct Short {
        /// The name of its area.
        area: String,
        /// Its id.
        plot: String,
        /// Of how many plots it was joined.
        parts: u32,
        /// Its owners by name; none if it belongs to the server.
        owners: Vec<String>,
        /// Its name, which a player has written.
        alias: Option<String>,
    }
}

record! {
    /// Plots with an owner.
    pub struct Plots {
        /// Them.
        plots: Vec<Short>,
        /// For `after`, if there are more.
        next: Option<String>,
    }
}

record! {
    /// Which flags.
    pub struct Sought {
        /// A part of the name or a word of the meaning, such as `pvp` or `fly`. Missing: all, without their
        /// values.
        search: Option<String>,
    }
}

record! {
    /// A flag.
    pub struct Meaning {
        /// Its name.
        name: String,
        /// What it does.
        about: String,
        /// Which values it takes.
        values: Option<String>,
    }
}

record! {
    /// Flags.
    pub struct Meanings {
        /// Them.
        flags: Vec<Meaning>,
    }
}

record! {
    /// Who gets which plot.
    pub struct Claim {
        /// The name of the area.
        area: String,
        /// The id of the plot. Missing: the next free one, near the middle of the area.
        plot: Option<String>,
        /// Who gets it, by name or UUID. Left out if you act for a player, who gets it then.
        player: Option<String>,
        /// Whether limit and price of the player do not count; then they need not be in the game. Not if
        /// you act for a player.
        free: bool = false,
    }
}

record! {
    /// A plot that somebody has got.
    pub struct Claimed {
        /// The name of the area.
        area: String,
        /// Its id.
        plot: String,
        /// What the player would be told, such as what they have paid.
        text: Option<String>,
    }
}

record! {
    /// What shall be different at a plot. Only what is named changes.
    pub struct Change {
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// Who leaves the lists of trusted, added and denied players. Each by name or UUID, or `*` for
        /// everybody. This comes first.
        remove: Vec<String> = Vec::new(),
        /// Who can always build from now on.
        trust: Vec<String> = Vec::new(),
        /// Who can build while an owner is in the game.
        add: Vec<String> = Vec::new(),
        /// Who has to stay outside. Whoever is there is brought away.
        deny: Vec<String> = Vec::new(),
        /// Flags with their values as players type them, `{"pvp": "true"}`; null takes a flag away.
        flags: BTreeMap<String, Option<String>> = BTreeMap::new(),
        /// A new name for the plot, one word; an empty one takes the name away.
        alias: Option<String>,
        /// Versions from `plot`: if one of these values is another by now, nothing changes.
        expects: Versions = Versions::new(),
    }
}

record! {
    /// What has come of a change.
    pub struct Edited {
        /// Whether anything is different now.
        changed: bool,
        /// What is different now, such as `trusted` or `flag.pvp`. For a player: what they would be told of
        /// each change.
        done: Vec<String>,
        /// What was refused, if it was for a player: the rest is done all the same.
        failed: Vec<String>,
    }
}

record! {
    /// The ground of which plot.
    pub struct Ordered {
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
    }
}

record! {
    /// What to join.
    pub struct Joined {
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// Where the plots of the same owner are that it is joined with.
        way: Side,
    }
}

record! {
    /// Work that is over.
    pub struct Worked {
        /// What it was: `clear`, `delete`, `merge` or `unlink`.
        work: String,
        /// The name of the area.
        area: String,
        /// The plot.
        plot: String,
        /// Only in a preview: what would happen.
        text: Option<String>,
    }
}
