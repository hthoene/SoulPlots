//! What a rule is made of.

use soulkit_protect::catalog::{Harm, Kind};
use soulkit_protect::{Origin, What};

use crate::flag::{self, Defaults, Flag, Flags};
use crate::view::Rules;

/// What decides about one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// Who may do it.
    pub way: Way,
    /// This flag has to be on, for owners too.
    pub needs: Option<Flag>,
    /// This one as well.
    pub needs_too: Option<Flag>,
    /// This flag has to be on if it is no player who does it.
    pub needs_by_itself: Option<Flag>,
    /// This flag must not be on, for owners neither.
    pub forbids: Option<Flag>,
    /// If this flag is on, guests may not do it whatever `way` says.
    pub keeps: Option<Flag>,
    /// The middle of the permission that gets past a refusal.
    pub deed: Option<Deed>,
    /// Heights and `done` hold for it.
    pub is_building: bool,
    /// Asked only where an area is strict about this.
    pub only: Option<Only>,
}

/// Who may do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Everybody everywhere: SoulPlots has no say in it.
    Free,
    /// Everybody and everything inside a plot, if the flags do not say otherwise. On the road only
    /// if `needs` is set for it.
    Inside,
    /// Those with the right to build, things in their own plot, and these guests.
    Rights(Guests),
    /// Beings that come like this, as the area's rules say.
    Appear(Origin),
}

/// What permits it to those without the right to build. On the road its own flags are asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guests {
    /// Nothing does.
    Nobody,
    /// They may anyway, on roads and unowned plots, too.
    Everybody,
    /// One of these flags; a list of blocks has to have the block.
    Any(&'static [Flag]),
    /// All of these flags.
    Every(&'static [Flag]),
    /// The flag for using this block or this kind of being.
    Using,
    /// The flag for placing this kind of thing.
    Placing,
    /// The flag for taking down this kind of thing.
    TakingDown,
    /// Fire in the list of blocks they may place.
    Fire,
}

/// The settings below `strict`, as in [`Strict`](crate::view::Strict).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Only {
    /// `pushing-vehicles`.
    PushingVehicles,
    /// `double-chests`.
    DoubleChests,
    /// `mace-pushes`.
    MacePushes,
}

/// The groups of actions that have permissions of their own to do them anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deed {
    /// Placing and changing blocks and things.
    Build,
    /// Breaking them.
    Destroy,
    /// Using them.
    Interact,
    /// Shooting and throwing.
    Projectile,
    /// Hurting beings.
    Pve,
    /// Hurting players.
    Pvp,
    /// Breaking vehicles.
    VehicleBreak,
}

impl Rule {
    pub(super) const fn new(way: Way) -> Self {
        Self {
            way,
            needs: None,
            needs_too: None,
            needs_by_itself: None,
            forbids: None,
            keeps: None,
            deed: None,
            is_building: false,
            only: None,
        }
    }

    pub(super) const fn needs(mut self, flag: Flag) -> Self {
        self.needs = Some(flag);
        self
    }

    pub(super) const fn needs_too(mut self, flag: Flag) -> Self {
        self.needs_too = Some(flag);
        self
    }

    pub(super) const fn needs_by_itself(mut self, flag: Flag) -> Self {
        self.needs_by_itself = Some(flag);
        self
    }

    pub(super) const fn forbids(mut self, flag: Flag) -> Self {
        self.forbids = Some(flag);
        self
    }

    pub(super) const fn keeps(mut self, flag: Flag) -> Self {
        self.keeps = Some(flag);
        self
    }

    pub(super) const fn deed(mut self, deed: Deed) -> Self {
        self.deed = Some(deed);
        self
    }

    pub(super) const fn building(mut self, deed: Deed) -> Self {
        self.is_building = true;
        self.deed(deed)
    }

    pub(super) const fn only(mut self, only: Only) -> Self {
        self.only = Some(only);
        self
    }

    /// Whether nobody ever refuses it.
    #[inline]
    pub const fn is_free(&self) -> bool {
        matches!(self.way, Way::Free)
    }

    /// Whether an area with these rules has a say in it.
    #[inline]
    pub const fn is_used(&self, rules: &Rules) -> bool {
        match self.only {
            None => true,
            Some(Only::PushingVehicles) => rules.strict.pushing_vehicles,
            Some(Only::DoubleChests) => rules.strict.double_chests,
            Some(Only::MacePushes) => rules.strict.mace_pushes,
        }
    }
}

impl Guests {
    /// Whether flags permit it to strangers.
    #[inline]
    pub(crate) fn may(self, defaults: &Defaults, own: &Flags, what: What) -> bool {
        let is_on = |&flag: &Flag| match flag {
            flag::BREAK | flag::PLACE | flag::USE => {
                matches!(what, What::Block(block) if defaults.has_block(own, flag, block))
            }
            flag => defaults.is_on(own, flag),
        };
        match self {
            Self::Nobody => false,
            Self::Everybody => true,
            Self::Any(flags) => flags.iter().any(is_on),
            Self::Every(flags) => flags.iter().all(is_on),
            Self::Using => using(what).iter().any(is_on),
            Self::Placing => placing(what).iter().any(is_on),
            Self::TakingDown => taking_down(what).iter().any(is_on),
            Self::Fire => defaults.names_block(own, flag::PLACE, "fire"),
        }
    }

    /// The flags that could permit it.
    pub fn flags(self, what: What) -> &'static [Flag] {
        match self {
            Self::Nobody | Self::Everybody => &[],
            Self::Any(flags) | Self::Every(flags) => flags,
            Self::Using => using(what),
            Self::Placing => placing(what),
            Self::TakingDown => taking_down(what),
            Self::Fire => &[flag::PLACE],
        }
    }
}

/// Which flags let strangers use a block or a being.
fn using(what: What) -> &'static [Flag] {
    let being = match what {
        What::Being(being) => being,
        What::Block(_) => return &[flag::USE],
        What::Nothing => return &[],
    };
    match being.kind {
        Kind::Player => &[flag::PLAYER_INTERACT],
        Kind::Trader => &[flag::VILLAGER_INTERACT],
        Kind::Creeper | Kind::SulfurCube => &[flag::HOSTILE_INTERACT],
        Kind::Boat | Kind::Seat | Kind::ChestBoat | Kind::ChestMinecart | Kind::WorkMinecart => {
            &[flag::VEHICLE_USE]
        }
        Kind::Cushion | Kind::ArmorStand | Kind::Hanging => &[flag::MISC_INTERACT],
        Kind::Knot => &[flag::HANGING_BREAK],
        Kind::Interaction => &[flag::INTERACTION_INTERACT],
        Kind::Allay | Kind::Steed | Kind::Saddled | Kind::Other => match being.harm {
            _ if being.is_tame => &[flag::ANIMAL_INTERACT, flag::TAMED_INTERACT],
            Harm::Monster => &[flag::HOSTILE_INTERACT],
            _ => &[flag::ANIMAL_INTERACT],
        },
        Kind::FallingBlock => &[],
    }
}

/// Which flags let strangers put something up.
fn placing(what: What) -> &'static [Flag] {
    match what {
        What::Being(being) if matches!(being.kind, Kind::Hanging | Kind::Knot) => {
            &[flag::HANGING_PLACE]
        }
        // With something in the hand that is put up on a block, the block clicked.
        What::Being(_) | What::Block(_) => &[flag::MISC_PLACE],
        What::Nothing => &[],
    }
}

/// Which flags let strangers take something down.
fn taking_down(what: What) -> &'static [Flag] {
    match what {
        What::Being(being) if being.kind == Kind::Cushion => &[flag::MISC_BREAK],
        _ => &[flag::HANGING_BREAK],
    }
}
