//! How many beings and things a plot may hold. Section 7.3 of the specification.

use soulkit_protect::catalog::Harm;

use crate::flag::{self, Flag, FlagSet, Value};
use crate::view::{Here, View};

/// The flags that limit them, in the order of [`Beings`].
pub const CAPS: [Flag; 6] = [
    flag::ENTITY_CAP,
    flag::MOB_CAP,
    flag::ANIMAL_CAP,
    flag::HOSTILE_CAP,
    flag::MISC_CAP,
    flag::VEHICLE_CAP,
];

/// How many there are of what each of [`CAPS`] limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beings(pub [u32; CAPS.len()]);

/// Which of [`CAPS`] limit a kind of being. Dropped items, falling blocks and the like count
/// nowhere: one that does not appear would be lost.
const fn counts(harm: Harm) -> [bool; CAPS.len()] {
    //   entity, mob, animal, hostile, misc, vehicle
    match harm {
        Harm::Animal | Harm::Villager => [true, true, true, false, false, false],
        Harm::Monster => [true, true, false, true, false, false],
        Harm::ArmorStand
        | Harm::Crystal
        | Harm::Frame
        | Harm::Painting
        | Harm::Cushion
        | Harm::Shot => [true, false, false, false, true, false],
        Harm::Vehicle => [true, false, false, false, false, true],
        Harm::Player | Harm::Nothing => [false; CAPS.len()],
    }
}

/// Whether a being or thing counts at all.
pub const fn is_counted(harm: Harm) -> bool {
    counts(harm)[0]
}

impl Beings {
    /// One more.
    pub fn add(&mut self, harm: Harm) {
        for (count, is_one) in self.0.iter_mut().zip(counts(harm)) {
            *count += u32::from(is_one);
        }
    }
}

/// The caps that hold for one kind of being at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps([Option<u32>; CAPS.len()]);

impl Caps {
    /// `None` if nothing limits it there.
    pub fn of(view: &View, here: Here, harm: Harm) -> Option<Self> {
        let mut caps = [None; CAPS.len()];
        for ((cap, flag), is_one) in caps.iter_mut().zip(CAPS).zip(counts(harm)) {
            if is_one && let Some(Value::Whole(most)) = view.value(here, flag) {
                *cap = Some(most);
            }
        }
        (caps != [None; CAPS.len()]).then_some(Self(caps))
    }

    /// The cap that leaves no room for one more.
    pub fn full(&self, beings: &Beings) -> Option<Flag> {
        let mut caps = self.0.iter().zip(beings.0).zip(CAPS);
        caps.find_map(|((most, count), flag)| (count >= (*most)?).then_some(flag))
    }

    /// Whether a flag of [`CAPS`] is among these.
    pub fn is_set(flags: &FlagSet) -> bool {
        CAPS.into_iter().any(|flag| flags.has(flag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::Flags;
    use crate::grid::{Grid, PlotId};
    use crate::plot::Plot;
    use crate::set::Plots;
    use crate::view::{Area, WorldKey};
    use soulkit::pos::BlockPos;

    #[test]
    fn a_being_needs_room_below_each_cap_that_counts_it() {
        let mut flags = Flags::default();
        assert!(flags.set(flag::MOB_CAP, Value::Whole(3)));
        assert!(flags.set(flag::HOSTILE_CAP, Value::Whole(1)));
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        let mut plot = Plot::new(PlotId::new(1, 1), 1, 0);
        plot.flags = flags;
        plots.insert(plot).unwrap();
        let mut view = View::default();
        view.insert(Area::new("w", "w", plots)).unwrap();
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        view.load(key, "w");
        let caps = |x, harm| {
            let here = view.here(key, BlockPos::new(x, 64, 5)).unwrap();
            Caps::of(&view, here, harm)
        };
        assert_eq!(caps(18, Harm::Monster), None);
        assert_eq!(caps(5, Harm::Vehicle), None);
        assert_eq!(caps(5, Harm::Nothing), None);
        let mut beings = Beings::default();
        let monster = caps(5, Harm::Monster).unwrap();
        let animal = caps(5, Harm::Animal).unwrap();
        assert_eq!(monster.full(&beings), None);
        beings.add(Harm::Monster);
        beings.add(Harm::Frame);
        assert_eq!(monster.full(&beings), Some(flag::HOSTILE_CAP));
        assert_eq!(animal.full(&beings), None);
        beings.add(Harm::Animal);
        beings.add(Harm::Villager);
        assert_eq!(animal.full(&beings), Some(flag::MOB_CAP));
        assert_eq!(beings, Beings([4, 3, 2, 1, 1, 0]));
    }
}
