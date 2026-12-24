//! Fighting, beings and nature, for everybody alike. Section 7.3.

use super::Kind;
use super::list::{About, flags};

flags! {
    after super::guests::END;
    /// Players may hurt each other.
    PVP = About::off("pvp");
    /// Strangers may hurt beings, and explosions do.
    PVE = About::off("pve");
    /// Players take no damage.
    INVINCIBLE = About::off("invincible");
    /// Nothing is lost on dying.
    KEEP_INVENTORY = About::off("keep-inventory");
    /// Explosions break blocks.
    EXPLOSION = About::off("explosion");
    /// Fire destroys blocks.
    BLOCK_BURN = About::off("block-burn");
    /// Fire can be lit.
    BLOCK_IGNITION = About::on("block-ignition");
    /// Beings break blocks.
    MOB_BREAK = About::off("mob-break");
    /// Beings place blocks.
    MOB_PLACE = About::off("mob-place");
    /// Beings change blocks.
    ENTITY_CHANGE_BLOCK = About::off("entity-change-block");
    /// What is shot or thrown changes blocks.
    PROJECTILE_CHANGE_BLOCK = About::off("projectile-change-block");
    /// Broken blocks drop items.
    TILE_DROP = About::on("tile-drop");
    /// Players may drop items.
    ITEM_DROP = About::on("item-drop");
    /// Blocks break at once in survival.
    INSTABREAK = About::off("instabreak");
    /// Beacons act.
    BEACON_EFFECTS = About::on("beacon-effects");
    /// Whoever dies with the effect "weaving" leaves cobwebs.
    WEAVING_DEATH_PLACE = About::off("weaving-death-place");
    /// Redstone works.
    REDSTONE = About::on("redstone");
    /// Blocks are not updated by their neighbours.
    DISABLE_PHYSICS = About::off("disable-physics");
    /// Whether water and lava flow.
    LIQUID_FLOW = About::new("liquid-flow", Kind::Choice(&[
        &["default"], &["enabled", "true"], &["disabled", "false"],
    ])).by_default();
    /// Crops grow.
    CROP_GROW = About::on("crop-grow");
    /// Grass spreads.
    GRASS_GROW = About::on("grass-grow");
    /// Kelp grows.
    KELP_GROW = About::on("kelp-grow");
    /// Mycelium spreads.
    MYCEL_GROW = About::on("mycel-grow");
    /// Vines grow.
    VINE_GROW = About::on("vine-grow");
    /// Concrete powder hardens in water.
    CONCRETE_HARDEN = About::on("concrete-harden");
    /// Leaves without a tree decay.
    LEAF_DECAY = About::on("leaf-decay");
    /// Copper weathers.
    COPPER_OXIDE = About::off("copper-oxide");
    /// Coral dies without water.
    CORAL_DRY = About::off("coral-dry");
    /// Farmland dries.
    SOIL_DRY = About::off("soil-dry");
    /// Ice forms.
    ICE_FORM = About::off("ice-form");
    /// Ice melts.
    ICE_MELT = About::off("ice-melt");
    /// Snow settles.
    SNOW_FORM = About::off("snow-form");
    /// Snow melts.
    SNOW_MELT = About::on("snow-melt");
    /// Most beings and things of all kinds.
    ENTITY_CAP = About::new("entity-cap", Kind::Whole);
    /// Most animals, villagers and monsters together.
    MOB_CAP = About::new("mob-cap", Kind::Whole);
    /// Most animals and villagers.
    ANIMAL_CAP = About::new("animal-cap", Kind::Whole);
    /// Most monsters.
    HOSTILE_CAP = About::new("hostile-cap", Kind::Whole);
    /// Most projectiles, hanging and other things.
    MISC_CAP = About::new("misc-cap", Kind::Whole);
    /// Most boats and minecarts.
    VEHICLE_CAP = About::new("vehicle-cap", Kind::Whole);
}
