//! What strangers may do. Section 7.2.

use super::Kind;
use super::list::{About, flags};

flags! {
    after 0;
    /// Blocks strangers may break.
    BREAK = About::new("break", Kind::Blocks).guests();
    /// Blocks strangers may place.
    PLACE = About::new("place", Kind::Blocks).guests();
    /// Blocks strangers may use.
    USE = About::new("use", Kind::Blocks).guests();
    /// Strangers may write on signs and dye them.
    EDIT_SIGN = About::off("edit-sign").guests();
    /// Strangers may step on pressure plates.
    DEVICE_INTERACT = About::off("device-interact").guests();
    /// Strangers may set off sculk sensors.
    SCULK_SENSOR_INTERACT = About::off("sculk-sensor-interact").guests();
    /// Strangers may use interaction entities.
    INTERACTION_INTERACT = About::off("interaction-interact").guests();
    /// Strangers may not take books from lecterns, only read them.
    LECTERN_READ_BOOK = About::off("lectern-read-book").guests();
    /// Strangers may put up paintings, frames and leash knots.
    HANGING_PLACE = About::off("hanging-place").guests();
    /// Strangers may take down paintings, frames and leash knots.
    HANGING_BREAK = About::off("hanging-break").guests();
    /// Strangers may put down armour stands and the like.
    MISC_PLACE = About::off("misc-place").guests();
    /// Strangers may use armour stands and the like, and turn what is in a frame.
    MISC_INTERACT = About::off("misc-interact").guests();
    /// Strangers may break armour stands and the like.
    MISC_BREAK = About::off("misc-break").guests();
    /// Strangers may put down boats and minecarts.
    VEHICLE_PLACE = About::off("vehicle-place").guests();
    /// Strangers may use boats and minecarts.
    VEHICLE_USE = About::off("vehicle-use").guests();
    /// Strangers may break boats and minecarts.
    VEHICLE_BREAK = About::off("vehicle-break").guests();
    /// Strangers may hurt animals.
    ANIMAL_ATTACK = About::off("animal-attack").guests();
    /// Strangers may feed, breed, shear and milk animals.
    ANIMAL_INTERACT = About::off("animal-interact").guests();
    /// Strangers may hurt tamed animals.
    TAMED_ATTACK = About::off("tamed-attack").guests();
    /// Strangers may use tamed animals.
    TAMED_INTERACT = About::off("tamed-interact").guests();
    /// Strangers may hurt monsters.
    HOSTILE_ATTACK = About::off("hostile-attack").guests();
    /// Strangers may use monsters, such as naming them.
    HOSTILE_INTERACT = About::off("hostile-interact").guests();
    /// Strangers may trade with villagers.
    VILLAGER_INTERACT = About::off("villager-interact").guests();
    /// Strangers may right-click players.
    PLAYER_INTERACT = About::off("player-interact").guests();
    /// Strangers may shoot and throw.
    PROJECTILES = About::off("projectiles").guests();
    /// Strangers may throw wind charges, if they may shoot.
    WIND_CHARGE = About::off("wind-charge").guests();
    /// Strangers may fish.
    FISHING = About::off("fishing").guests();
    /// Strangers may not copy blocks with their contents.
    PREVENT_CREATIVE_COPY = About::off("prevent-creative-copy").guests();
    /// Strangers may not pick up items.
    DROP_PROTECTION = About::off("drop-protection").guests();
}
