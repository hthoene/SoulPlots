//! The rule of each action.

use soulkit_protect::{Action, Blast, Thing};

use super::{Deed, Guests, Only, Rule, Way};
use crate::flag::{self, Flag};

const FREE: Rule = Rule::new(Way::Free);
/// Only those with the right to build.
const BUILDERS: Rule = Rule::new(Way::Rights(Guests::Nobody)).building(Deed::Build);
/// Strangers as well, with one of these flags.
const fn using(flags: &'static [Flag]) -> Rule {
    Rule::new(Way::Rights(Guests::Any(flags))).deed(Deed::Interact)
}
/// Using a block one can right-click.
const USE: Rule = using(&[flag::USE]);
const fn hurting(flags: &'static [Flag]) -> Rule {
    Rule::new(Way::Rights(Guests::Any(flags))).deed(Deed::Pve)
}
/// Things and nature, which act only inside their own plot.
const INSIDE: Rule = Rule::new(Way::Inside);
/// The same as long as this flag is on.
const fn while_on(flag: Flag) -> Rule {
    INSIDE.needs(flag)
}
/// What moves items or blocks, for whoever has the right to build and for things in their plot.
const MACHINE: Rule = Rule::new(Way::Rights(Guests::Nobody)).deed(Deed::Interact);
/// Shooting and throwing anything but a wind charge, asked where the player stands.
pub static THROW: Rule = using(&[flag::PROJECTILES]).deed(Deed::Projectile);
const EVERYBODY: Rule = Rule::new(Way::Rights(Guests::Everybody)).deed(Deed::Interact);

/// The rule of an action.
#[inline]
#[allow(clippy::too_many_lines, reason = "a table")]
pub fn of(action: Action) -> &'static Rule {
    match action {
        // Blocks.
        Action::Break => {
            &const { Rule::new(Way::Rights(Guests::Any(&[flag::BREAK]))).building(Deed::Destroy) }
        }
        Action::Place => {
            &const { Rule::new(Way::Rights(Guests::Any(&[flag::PLACE]))).building(Deed::Build) }
        }
        Action::JoinChest => {
            &const {
                Rule::new(Way::Rights(Guests::Any(&[flag::PLACE])))
                    .building(Deed::Build)
                    .only(Only::DoubleChests)
            }
        }
        Action::SplitChest => {
            &const {
                Rule::new(Way::Rights(Guests::Any(&[flag::BREAK])))
                    .building(Deed::Destroy)
                    .only(Only::DoubleChests)
            }
        }
        Action::Light => {
            &const {
                Rule::new(Way::Rights(Guests::Fire))
                    .building(Deed::Build)
                    .needs(flag::BLOCK_IGNITION)
            }
        }
        Action::FertilizeGround
        | Action::Rework
        | Action::LightCandle
        | Action::PutOutCampfire
        | Action::FillPortalFrame
        | Action::SpawnBeing
        | Action::SpawnInFluid => &BUILDERS,

        Action::Trample => &const { BUILDERS.needs_by_itself(flag::ENTITY_CHANGE_BLOCK) },

        // Using blocks.
        Action::Fertilize
        | Action::ShearBlock
        | Action::Operate
        | Action::UseWorkstation
        | Action::OpenEnderChest
        | Action::UseAnvil
        | Action::AdjustBlock
        | Action::PutOutCandle
        | Action::PutBook
        | Action::FillCauldron
        | Action::EmptyCauldron
        | Action::FillComposter
        | Action::TurnStatue
        | Action::Sleep
        | Action::UseAnchor
        | Action::UseBlock
        | Action::TiltDripleaf
        | Action::LightOre => &USE,
        Action::TakeBook => &const { USE.keeps(flag::LECTERN_READ_BOOK) },
        Action::EditSign | Action::DyeSign => &const { using(&[flag::EDIT_SIGN]) },
        Action::PressPlate => &const { using(&[flag::USE, flag::DEVICE_INTERACT]) },
        Action::SetOffSensor => &const { using(&[flag::SCULK_SENSOR_INTERACT]) },
        Action::PutOutSelf => &const { using(&[flag::USE, flag::BREAK]) },
        Action::CopyBlock => &const { EVERYBODY.keeps(flag::PREVENT_CREATIVE_COPY) },

        // Beings and things, and blocks of the same use: TNT and sulfur cubes, chests and horses.
        Action::UseBeing | Action::Mount | Action::OpenContainer | Action::LightTnt => {
            &const { Rule::new(Way::Rights(Guests::Using)).deed(Deed::Interact) }
        }
        Action::Trade => &const { using(&[flag::VILLAGER_INTERACT]) },
        Action::LightCreeper => &const { using(&[flag::HOSTILE_INTERACT]) },
        Action::GiveToAllay => &const { using(&[flag::ANIMAL_INTERACT]) },
        Action::OpenMinecart => &const { using(&[flag::VEHICLE_USE]) },
        Action::UseInteraction => &const { using(&[flag::INTERACTION_INTERACT]) },
        Action::ChangeArmorStand | Action::TurnFrame => &const { using(&[flag::MISC_INTERACT]) },
        Action::BreakHanging => {
            &const { Rule::new(Way::Rights(Guests::TakingDown)).deed(Deed::Destroy) }
        }
        Action::ChangeFrame
        | Action::UseKnot
        | Action::DestroyThing(Thing::Frame | Thing::Painting) => {
            &const { using(&[flag::HANGING_BREAK]).deed(Deed::Destroy) }
        }
        Action::PlaceThing => &const { Rule::new(Way::Rights(Guests::Placing)).deed(Deed::Build) },
        Action::PlaceVehicle => &const { using(&[flag::VEHICLE_PLACE]).deed(Deed::Build) },
        Action::PushVehicle => &const { using(&[flag::VEHICLE_USE]).only(Only::PushingVehicles) },
        Action::PickUp => &const { EVERYBODY.keeps(flag::DROP_PROTECTION) },
        Action::Drop => &const { EVERYBODY.needs(flag::ITEM_DROP) },
        Action::Fish => &const { using(&[flag::FISHING]).deed(Deed::Projectile) },
        Action::BurstWind => {
            &const {
                Rule::new(Way::Rights(Guests::Every(&[
                    flag::WIND_CHARGE,
                    flag::PROJECTILES,
                ])))
                .deed(Deed::Projectile)
            }
        }
        Action::MakePortal => &const { BUILDERS.forbids(flag::DENY_PORTALS) },

        // Fighting. The victim's place decides.
        Action::HurtPlayer => &const { while_on(flag::PVP).deed(Deed::Pvp) },
        // The original lets everybody through a tripwire, a mob that hurts a player is no matter
        // of protection, and whom a potion or a rocket harms is asked as hurting them. An explosion
        // hurts whoever is there, whoever is behind it, if `pve` is on. Which portals are made and
        // where they lead is decided elsewhere.
        Action::CrossTripwire
        | Action::LightPortal
        | Action::EnterPortal(_)
        | Action::HurtPlayerFrom
        | Action::BlowUpPlayer
        | Action::MobHurtsPlayer
        | Action::SplashPotion
        | Action::HurtByFirework => &FREE,
        Action::PushWithMace => &const { INSIDE.only(Only::MacePushes) },
        Action::HurtAnimal => &const { hurting(&[flag::ANIMAL_ATTACK, flag::PVE]) },
        Action::HurtTamed => &const { hurting(&[flag::TAMED_ATTACK, flag::PVE]) },
        Action::HurtMonster => &const { hurting(&[flag::HOSTILE_ATTACK, flag::PVE]) },
        Action::HurtVillager | Action::HurtCrystal => &const { hurting(&[flag::PVE]) },
        Action::HurtArmorStand | Action::DestroyThing(Thing::ArmorStand) => {
            &const { using(&[flag::MISC_BREAK]).deed(Deed::Destroy) }
        }
        Action::HurtVehicle => &const { using(&[flag::VEHICLE_BREAK]).deed(Deed::VehicleBreak) },
        // For the gust of a mace this flag is enough.
        Action::Explode(_) | Action::PushByBlast(Blast::Gust) => &const { while_on(flag::EXPLOSION) },
        // Whoever has thrown a wind charge needs both flags as well.
        Action::PushByBlast(Blast::WindCharge) => {
            &const { while_on(flag::EXPLOSION).needs_too(flag::PVP) }
        }
        Action::PushByBlast(_) => &const { while_on(flag::EXPLOSION).needs_too(flag::PVE) },
        Action::Shoot(_) => &const { while_on(flag::PROJECTILE_CHANGE_BLOCK) },
        Action::MobBreaks(_) => &const { while_on(flag::MOB_BREAK) },
        Action::MobPlaces(_) => &const { while_on(flag::MOB_PLACE) },
        Action::MobChanges(_) => &const { while_on(flag::ENTITY_CHANGE_BLOCK) },
        Action::LeaveCobwebs => &const { while_on(flag::WEAVING_DEATH_PLACE) },
        Action::Appear(origin) => appear(origin),

        // Machines.
        Action::MoveItem
        | Action::SwapDisc
        | Action::TakeItem
        | Action::CarryItem
        | Action::SoakUp
        | Action::Land
        | Action::JumpEgg
        | Action::GrowTree => &MACHINE,
        Action::FlowWater | Action::FlowLava => &const { while_on(flag::LIQUID_FLOW) },

        // Also for pistons that need no wire, such as beside a block of redstone.
        Action::PushBlock => &const { while_on(flag::REDSTONE) },

        // Nature.
        Action::RollVehicle
        | Action::HardenLava
        | Action::GrowRock
        | Action::SpreadMushroom
        | Action::SpreadSculk
        | Action::MeltFrostedIce
        | Action::MoistenFarmland
        // What wind pushes is asked as hurting it.
        | Action::HurtByBlast(Blast::WindCharge | Blast::Gust) => &INSIDE,
        Action::HurtByBlast(_) => &const { while_on(flag::PVE) },
        Action::HardenConcrete => &const { while_on(flag::CONCRETE_HARDEN) },
        Action::SpreadFire | Action::LightByLava | Action::LightByLightning => {
            &const { while_on(flag::BLOCK_IGNITION) }
        }
        Action::Burn => &const { while_on(flag::BLOCK_BURN) },
        Action::GrowCrop => &const { while_on(flag::CROP_GROW) },
        Action::GrowKelp => &const { while_on(flag::KELP_GROW) },
        Action::GrowVine => &const { while_on(flag::VINE_GROW) },
        Action::SpreadGrass => &const { while_on(flag::GRASS_GROW) },
        Action::SpreadMycelium => &const { while_on(flag::MYCEL_GROW) },
        Action::SettleSnow | Action::TrailSnow => &const { while_on(flag::SNOW_FORM) },
        Action::MeltSnow => &const { while_on(flag::SNOW_MELT) },
        Action::FreezeWater | Action::FreezeUnderfoot => &const { while_on(flag::ICE_FORM) },
        Action::MeltIce => &const { while_on(flag::ICE_MELT) },
        Action::DecayLeaves => &const { while_on(flag::LEAF_DECAY) },
        Action::WeatherCopper => &const { while_on(flag::COPPER_OXIDE) },
        Action::DryCoral => &const { while_on(flag::CORAL_DRY) },
        Action::DryFarmland => &const { while_on(flag::SOIL_DRY) },
    }
}

const fn appear(origin: soulkit_protect::Origin) -> &'static Rule {
    use soulkit_protect::Origin::{Breeding, Dispenser, Egg, Nature, Plugin, Spawner, Tame};
    match origin {
        Nature => &const { Rule::new(Way::Appear(Nature)) },
        Spawner => &const { Rule::new(Way::Appear(Spawner)) },
        Egg => &const { Rule::new(Way::Appear(Egg)) },
        Dispenser => &const { Rule::new(Way::Appear(Dispenser)) },
        Breeding => &const { Rule::new(Way::Appear(Breeding)) },
        Plugin => &const { Rule::new(Way::Appear(Plugin)) },
        Tame => &FREE,
    }
}
