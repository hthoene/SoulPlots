//! What each flag does, for players. The core has the same sentences for the reference; here they
//! are texts that can be translated.

use soulkit::message::Message;
use soulplots_core::plot::AnyFlag;

/// The text of a flag that can be set.
pub fn text(flag: &AnyFlag) -> Message {
    let flag = match flag {
        AnyFlag::Own(flag) => flag,
        AnyFlag::Foreign(flag) => return Message::text(&*flag.help),
    };
    let texts = TEXTS.iter();
    let key = texts
        .copied()
        .find(|key| key.strip_prefix("flag.about.") == Some(flag.name()));
    key.map_or_else(|| Message::text(flag.help()), Message::new)
}

const TEXTS: &[&str] = &[
    "flag.about.break",
    "flag.about.place",
    "flag.about.use",
    "flag.about.edit-sign",
    "flag.about.device-interact",
    "flag.about.sculk-sensor-interact",
    "flag.about.interaction-interact",
    "flag.about.lectern-read-book",
    "flag.about.hanging-place",
    "flag.about.hanging-break",
    "flag.about.misc-place",
    "flag.about.misc-interact",
    "flag.about.misc-break",
    "flag.about.vehicle-place",
    "flag.about.vehicle-use",
    "flag.about.vehicle-break",
    "flag.about.animal-attack",
    "flag.about.animal-interact",
    "flag.about.tamed-attack",
    "flag.about.tamed-interact",
    "flag.about.hostile-attack",
    "flag.about.hostile-interact",
    "flag.about.villager-interact",
    "flag.about.player-interact",
    "flag.about.projectiles",
    "flag.about.wind-charge",
    "flag.about.fishing",
    "flag.about.prevent-creative-copy",
    "flag.about.drop-protection",
    "flag.about.pvp",
    "flag.about.pve",
    "flag.about.invincible",
    "flag.about.keep-inventory",
    "flag.about.explosion",
    "flag.about.block-burn",
    "flag.about.block-ignition",
    "flag.about.mob-break",
    "flag.about.mob-place",
    "flag.about.entity-change-block",
    "flag.about.projectile-change-block",
    "flag.about.tile-drop",
    "flag.about.item-drop",
    "flag.about.instabreak",
    "flag.about.beacon-effects",
    "flag.about.weaving-death-place",
    "flag.about.redstone",
    "flag.about.disable-physics",
    "flag.about.liquid-flow",
    "flag.about.crop-grow",
    "flag.about.grass-grow",
    "flag.about.kelp-grow",
    "flag.about.mycel-grow",
    "flag.about.vine-grow",
    "flag.about.concrete-harden",
    "flag.about.leaf-decay",
    "flag.about.copper-oxide",
    "flag.about.coral-dry",
    "flag.about.soil-dry",
    "flag.about.ice-form",
    "flag.about.ice-melt",
    "flag.about.snow-form",
    "flag.about.snow-melt",
    "flag.about.entity-cap",
    "flag.about.mob-cap",
    "flag.about.animal-cap",
    "flag.about.hostile-cap",
    "flag.about.misc-cap",
    "flag.about.vehicle-cap",
    "flag.about.greeting",
    "flag.about.farewell",
    "flag.about.plot-title",
    "flag.about.titles",
    "flag.about.notify-enter",
    "flag.about.notify-leave",
    "flag.about.gamemode",
    "flag.about.guest-gamemode",
    "flag.about.fly",
    "flag.about.time",
    "flag.about.weather",
    "flag.about.music",
    "flag.about.feed",
    "flag.about.heal",
    "flag.about.deny-exit",
    "flag.about.forcefield",
    "flag.about.untrusted-visit",
    "flag.about.deny-teleport",
    "flag.about.deny-portals",
    "flag.about.deny-portal-travel",
    "flag.about.blocked-cmds",
    "flag.about.chat",
    "flag.about.description",
    "flag.about.price",
    "flag.about.hide-info",
    "flag.about.no-worldedit",
    "flag.about.server-plot",
    "flag.about.keep",
];

#[cfg(test)]
mod tests {
    use soulplots_core::flag::Flag;

    use super::*;
    use crate::testing::english;

    #[test]
    fn every_flag_has_its_text() {
        let own = || Flag::all().filter(|flag| !flag.is_internal());
        let texts: Vec<_> = own()
            .map(|flag| english().text(&text(&flag.into())))
            .collect();
        let helps: Vec<_> = own().map(Flag::help).collect();
        assert_eq!(texts, helps);
        let keys = own().map(|flag| format!("flag.about.{}", flag.name()));
        assert!(TEXTS.iter().copied().eq(keys));
    }
}
