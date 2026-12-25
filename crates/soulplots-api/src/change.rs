//! Claiming plots and changing them.

use std::collections::BTreeMap;

use soulkit_api::sdk::{Ctx, Uuid};
use soulkit_api::{Fault, Function, Stored, Version, Versions, record};

use crate::SOULPLOTS;
use crate::plot::{Home, Who};

record! {
    /// What shall be different at a plot. [`Change::of`] begins one.
    #[non_exhaustive]
    pub struct Change {
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// Values of flags as players type them; `null` takes a flag away.
        flags: BTreeMap<String, Option<String>> = BTreeMap::new(),
        /// Who leaves all three lists, before anybody comes into one. Whoever is in none does not matter.
        remove: Vec<Who> = Vec::new(),
        /// Who can always build from now on.
        trust: Vec<Who> = Vec::new(),
        /// Who can build while an owner is in the game.
        add: Vec<Who> = Vec::new(),
        /// Who has to stay outside. Whoever is on the plot is brought away.
        deny: Vec<Who> = Vec::new(),
        /// Its name; `null` for none.
        alias: Option<Option<String>>,
        /// Where one arrives; `null` for the usual place.
        home: Option<Option<Home>>,
        /// Who owns all parts of it from now on.
        owner: Option<Uuid>,
        /// What the caller has seen: versions of values of this plot, by their names, as `plot.get` gives
        /// them; `none` for what was not there. If one is another by now, nothing changes, and the call
        /// is refused with `conflict`. Values that are not named here are not compared.
        expects: Versions = Versions::new(),
        /// Whether the answer has the versions of what was changed.
        versions: bool = false,
    }
}

impl Change {
    /// Changes nothing yet.
    pub fn of(area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self {
            area: area.into(),
            plot: plot.into(),
            flags: BTreeMap::new(),
            remove: Vec::new(),
            trust: Vec::new(),
            add: Vec::new(),
            deny: Vec::new(),
            alias: None,
            home: None,
            owner: None,
            expects: Versions::new(),
            versions: false,
        }
    }

    /// The value of a flag, as players type it.
    #[must_use]
    pub fn flag(mut self, flag: impl Into<String>, value: impl Into<String>) -> Self {
        self.flags.insert(flag.into(), Some(value.into()));
        self
    }

    /// Takes a flag away.
    #[must_use]
    pub fn no_flag(mut self, flag: impl Into<String>) -> Self {
        self.flags.insert(flag.into(), None);
        self
    }

    /// Somebody leaves all lists.
    #[must_use]
    pub fn remove(mut self, who: impl Into<Who>) -> Self {
        self.remove.push(who.into());
        self
    }

    /// Somebody can always build.
    #[must_use]
    pub fn trust(mut self, who: impl Into<Who>) -> Self {
        self.trust.push(who.into());
        self
    }

    /// Somebody can build while an owner is in the game.
    #[must_use]
    #[allow(
        clippy::should_implement_trait,
        reason = "it is what `/plot add` does, beside `trust` and `deny`"
    )]
    pub fn add(mut self, who: impl Into<Who>) -> Self {
        self.add.push(who.into());
        self
    }

    /// Somebody has to stay outside.
    #[must_use]
    pub fn deny(mut self, who: impl Into<Who>) -> Self {
        self.deny.push(who.into());
        self
    }

    /// Its name.
    #[must_use]
    pub fn alias(self, alias: impl Into<String>) -> Self {
        let alias = Some(Some(alias.into()));
        Self { alias, ..self }
    }

    /// It has no name any more.
    #[must_use]
    pub fn no_alias(self) -> Self {
        let alias = Some(None);
        Self { alias, ..self }
    }

    /// Where one arrives.
    #[must_use]
    pub fn home(self, home: Home) -> Self {
        let home = Some(Some(home));
        Self { home, ..self }
    }

    /// One arrives at the usual place again.
    #[must_use]
    pub fn no_home(self) -> Self {
        let home = Some(None);
        Self { home, ..self }
    }

    /// Who owns it.
    #[must_use]
    pub fn owner(self, player: Uuid) -> Self {
        let owner = Some(player);
        Self { owner, ..self }
    }

    /// Only if this value, `flags.pvp`, still has the version the caller has seen.
    #[must_use]
    pub fn expect(mut self, field: impl Into<String>, version: Version) -> Self {
        self.expects.insert(field.into(), version);
        self
    }

    /// With the new versions in the answer.
    #[must_use]
    pub fn with_versions(self) -> Self {
        Self {
            versions: true,
            ..self
        }
    }
}

record! {
    /// A plot as somebody has seen it.
    pub struct Seen {
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// Versions of its values, by their names, `flags.pvp`.
        versions: Versions,
    }
}

record! {
    /// What a change has done.
    #[non_exhaustive]
    pub struct Changed {
        /// What is different now, by the keys of the event `soulplots:plot`: `owners`, `trusted`,
        /// `alias`, `flag.pvp` and so on. Empty if everything was so already.
        differs: Vec<String>,
        /// If versions were asked for: the plot, with the versions of what the call names, as they are
        /// after it.
        plots: Option<Vec<Seen>>,
    }
}

impl Changed {
    /// These keys.
    pub const fn new(differs: Vec<String>) -> Self {
        let plots = None;
        Self { differs, plots }
    }
}

record! {
    /// How many plots to claim, beside each other and merged into one.
    pub struct Size {
        /// How many in x.
        x: u32 = 1,
        /// How many in z.
        z: u32 = 1,
    }
}

record! {
    /// A plot for a player: either `plot` or `auto`.
    pub struct Claim {
        /// Who gets it.
        player: Uuid,
        /// The name of the area.
        area: String,
        /// The id of the plot, which nobody owns.
        plot: Option<String>,
        /// The next free place for so many plots, as `/plot auto` finds it; `{}` for one. Several are
        /// joined on their ground afterwards; until `soulplots:ground` tells that this is done,
        /// `plot.change` answers `busy`.
        auto: Option<Size>,
        /// Leaves limit and price away. Without it the player has to be in the game.
        free: bool = false,
    }
}

impl Claim {
    /// This plot.
    pub fn of(player: Uuid, area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self {
            player,
            area: area.into(),
            plot: Some(plot.into()),
            auto: None,
            free: false,
        }
    }

    /// The next free plots.
    pub fn next(player: Uuid, area: impl Into<String>, size: Size) -> Self {
        Self {
            player,
            area: area.into(),
            plot: None,
            auto: Some(size),
            free: false,
        }
    }

    /// Without limit and price.
    #[must_use]
    pub fn for_free(self) -> Self {
        Self { free: true, ..self }
    }
}

record! {
    /// What a claim has done.
    #[non_exhaustive]
    pub struct Claimed {
        /// The id of the plot, of several the lowest one.
        plot: String,
        /// Whether it is being paid right now. A payment is written to the disk first, which no call
        /// waits for: limit, money and other plugins have allowed the claim, and a moment later the plot
        /// belongs to the player. `soulplots:plot` tells it, and `plot.get` says who owns it. In the rare
        /// case that it fails, such as when somebody else is faster, the money is given back.
        paying: bool,
    }
}

impl Claimed {
    /// This plot.
    pub const fn new(plot: String, paying: bool) -> Self {
        Self { plot, paying }
    }
}

/// Changes a plot; [`change`] calls it.
pub const CHANGE: Function<Change, Changed> = Function::change(
    "plot.change",
    "Changes what a plot has besides its ground, all or nothing. Other plugins are asked about each \
     thing that would be different, with `soulplots:ask`. It counts at once, and the file follows half a \
     second later. A refusal says in `field` which field is to blame, if it is one.",
);

/// How many plots one call of [`ARE_SAVED`] can be about.
pub const MOST_SEEN: usize = 1000;

record! {
    /// Plots of which somebody wants to know whether they are on the disk.
    pub struct Unsure {
        /// Up to 1000, each with the versions that are meant, as `plot.change` has answered them. Empty
        /// for the whole file alone.
        plots: Vec<Seen>,
    }
}

record! {
    /// What is on the disk.
    #[non_exhaustive]
    pub struct Kept {
        /// Whether all plots of all areas are on the disk as they are now.
        all: bool,
        /// Why the last attempt to write the file has failed. Missing: it has not.
        text: Option<String>,
        /// For each of the plots, in the same order, what has become of those versions.
        plots: Vec<Stored> = Vec::new(),
    }
}

impl Kept {
    /// For a file that has everything, or not.
    pub const fn new(all: bool, text: Option<String>, plots: Vec<Stored>) -> Self {
        Self { all, text, plots }
    }
}

/// Whether changes are on the disk; [`SAVED`](crate::SAVED) tells when it is worth asking.
pub const ARE_SAVED: Function<Unsure, Kept> = Function::restricted(
    "plots.saved",
    "Whether values are on the disk, by their versions. It waits for nothing, and knows it after \
     SoulPlots was loaded anew or the server has crashed as well.",
);

/// Claims a plot; [`claim`] calls it.
pub const CLAIM: Function<Claim, Claimed> = Function::change(
    "plot.claim",
    "Claims a plot for a player as `/plot claim` and `/plot auto` do, with limit and price, but \
     teleports nobody.",
);

/// Changes a plot, all or nothing, and answers what is different now.
pub fn change(ctx: &Ctx<'_>, change: Change) -> Result<Vec<String>, Fault> {
    Ok(SOULPLOTS.call(ctx, &CHANGE, change)?.differs)
}

/// Claims a plot for a player.
pub fn claim(ctx: &Ctx<'_>, claim: Claim) -> Result<Claimed, Fault> {
    SOULPLOTS.call(ctx, &CLAIM, claim)
}
