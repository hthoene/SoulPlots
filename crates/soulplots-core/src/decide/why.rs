//! Why something may not be.

use crate::flag::{self, Flag};
use crate::rule::Deed;
use crate::set::PlotNo;
use crate::view::WorkNo;

/// Why something may not be. The text for it is made only when it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The plots of the area are not known.
    Closed,
    /// This work runs on the plot.
    Working(WorkNo),
    /// It is on the road, whose flags do not permit it.
    Road,
    /// The plot has no owner.
    Unowned,
    /// It would reach from one plot into another, or over the edge of the area.
    Crosses,
    /// The plot is somebody else's.
    NotYours {
        /// Which one.
        plot: PlotNo,
        /// A flag that would permit it.
        flag: Option<Flag>,
    },
    /// The player is added there, but no owner is online.
    OwnerAway(PlotNo),
    /// The player is denied there.
    Denied(PlotNo),
    /// The plot is done, and nobody builds on it any more.
    Done(PlotNo),
    /// A flag forbids it to everybody.
    Flag(Flag),
    /// The plot holds as many beings as this flag permits.
    Full(Flag),
    /// The chunk holds as many of these as this setting permits.
    ChunkFull(&'static str),
    /// A rule of the area forbids it to everybody.
    Area,
    /// It is beyond the border of the world.
    Border,
    /// It is higher or lower than one may build.
    Height,
    /// It is the lowest layer.
    Bedrock,
}

/// Whose the place is, for the permissions that get past a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Whose {
    /// The road.
    Road,
    /// A plot without an owner.
    Unowned,
    /// Somebody else's plot.
    Other,
}

/// What gets a player past a refusal: a permission behind `soulplots.admin.`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pass {
    /// Doing this at such a place, such as `build.road`; for [`Deed::Pvp`] the place does not
    /// matter.
    Deed(Deed, Whose),
    /// Building at any height.
    HeightLimit,
    /// Breaking the lowest layer.
    GroundLevel,
    /// Entering a plot where one is denied.
    Entry,
    /// Leaving a plot that lets nobody out.
    Exit,
    /// Going beyond the border.
    Border,
    /// Not being pushed away.
    Forcefield,
    /// Flying where a plot forbids it.
    Flight,
    /// Keeping the game mode one has.
    GameMode,
}

impl Why {
    /// The permission that gets past it for whoever comes or goes; `None` if none does.
    pub fn pass_on_the_way(self) -> Option<Pass> {
        match self {
            Self::Denied(_) | Self::Flag(flag::DENY_TELEPORT) => Some(Pass::Entry),
            Self::Flag(flag::DENY_EXIT) => Some(Pass::Exit),
            Self::Border => Some(Pass::Border),
            _ => None,
        }
    }

    /// The permission that gets past it for this deed; `None` if none does.
    pub const fn pass(self, deed: Option<Deed>) -> Option<Pass> {
        let whose = match self {
            Self::Height => return Some(Pass::HeightLimit),
            Self::Bedrock => return Some(Pass::GroundLevel),
            Self::Road => Whose::Road,
            Self::Unowned => Whose::Unowned,
            Self::NotYours { .. } | Self::OwnerAway(_) | Self::Denied(_) | Self::Done(_) => {
                Whose::Other
            }
            // What a flag forbids to owners, only the permission for PvP gets past.
            Self::Flag(_) if matches!(deed, Some(Deed::Pvp)) => Whose::Other,
            Self::Flag(_)
            | Self::Full(_)
            | Self::ChunkFull(_)
            | Self::Closed
            | Self::Working(_)
            | Self::Crosses
            | Self::Area
            | Self::Border => return None,
        };
        match deed {
            Some(deed) => Some(Pass::Deed(deed, whose)),
            None => None,
        }
    }
}

impl Pass {
    /// All of them.
    pub fn all() -> impl Iterator<Item = Self> {
        const AT_PLACES: [Deed; 6] = [
            Deed::Build,
            Deed::Destroy,
            Deed::Interact,
            Deed::Projectile,
            Deed::Pve,
            Deed::VehicleBreak,
        ];
        const PLACES: [Whose; 3] = [Whose::Road, Whose::Unowned, Whose::Other];
        let single = [
            Self::HeightLimit,
            Self::GroundLevel,
            Self::Entry,
            Self::Exit,
            Self::Border,
            Self::Forcefield,
            Self::Flight,
            Self::GameMode,
            Self::Deed(Deed::Pvp, Whose::Other),
        ];
        let at_places = AT_PLACES
            .into_iter()
            .flat_map(|deed| PLACES.map(|whose| Self::Deed(deed, whose)));
        at_places.chain(single)
    }

    /// A permission for players instead of admins that is enough for the same.
    pub const fn for_players(self) -> Option<&'static str> {
        match self {
            Self::Deed(Deed::Projectile, Whose::Other) => Some("soulplots.projectile.other"),
            Self::Deed(Deed::Projectile, Whose::Unowned) => Some("soulplots.projectile.unowned"),
            _ => None,
        }
    }

    /// The permission.
    pub const fn node(self) -> &'static str {
        use Whose::{Other, Road, Unowned};
        match self {
            Self::HeightLimit => "soulplots.admin.build.heightlimit",
            Self::GroundLevel => "soulplots.admin.destroy.groundlevel",
            Self::Entry => "soulplots.admin.entry.denied",
            Self::Exit => "soulplots.admin.exit.denied",
            Self::Border => "soulplots.admin.border.bypass",
            Self::Forcefield => "soulplots.admin.entry.forcefield",
            Self::Flight => "soulplots.admin.flight",
            Self::GameMode => "soulplots.gamemode.bypass",
            Self::Deed(Deed::Build, Road) => "soulplots.admin.build.road",
            Self::Deed(Deed::Build, Unowned) => "soulplots.admin.build.unowned",
            Self::Deed(Deed::Build, Other) => "soulplots.admin.build.other",
            Self::Deed(Deed::Destroy, Road) => "soulplots.admin.destroy.road",
            Self::Deed(Deed::Destroy, Unowned) => "soulplots.admin.destroy.unowned",
            Self::Deed(Deed::Destroy, Other) => "soulplots.admin.destroy.other",
            Self::Deed(Deed::Interact, Road) => "soulplots.admin.interact.road",
            Self::Deed(Deed::Interact, Unowned) => "soulplots.admin.interact.unowned",
            Self::Deed(Deed::Interact, Other) => "soulplots.admin.interact.other",
            Self::Deed(Deed::Projectile, Road) => "soulplots.admin.projectile.road",
            Self::Deed(Deed::Projectile, Unowned) => "soulplots.admin.projectile.unowned",
            Self::Deed(Deed::Projectile, Other) => "soulplots.admin.projectile.other",
            Self::Deed(Deed::Pve, Road) => "soulplots.admin.pve.road",
            Self::Deed(Deed::Pve, Unowned) => "soulplots.admin.pve.unowned",
            Self::Deed(Deed::Pve, Other) => "soulplots.admin.pve.other",
            Self::Deed(Deed::VehicleBreak, Road) => "soulplots.admin.vehicle.break.road",
            Self::Deed(Deed::VehicleBreak, Unowned) => "soulplots.admin.vehicle.break.unowned",
            Self::Deed(Deed::VehicleBreak, Other) => "soulplots.admin.vehicle.break.other",
            Self::Deed(Deed::Pvp, _) => "soulplots.admin.pvp",
        }
    }
}
