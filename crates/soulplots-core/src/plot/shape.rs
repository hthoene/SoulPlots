//! Which lots make one plot, and what becomes of two that are joined.

use super::{Home, Lot, Plot, TooManyMembers};
use crate::grid::{Grid, Joins, Part, PlotId, Side, Sides};

/// Why some lots are no plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    /// There is none.
    Empty,
    /// This id is there twice.
    Twice(PlotId),
    /// This one is joined at a side where no lot answers.
    OneSided(PlotId, Side),
    /// No way leads to this one.
    Apart(PlotId),
}

/// The lot with this id, in a list sorted by id.
pub(super) fn find(lots: &[Lot], id: PlotId) -> Option<&Lot> {
    let at = lots.binary_search_by_key(&id, Lot::id).ok()?;
    Some(&lots[at])
}

/// Whether sorted lots make one piece.
pub(super) fn check(lots: &[Lot]) -> Result<(), ShapeError> {
    let first = lots.first().ok_or(ShapeError::Empty)?;
    if let Some(two) = lots.windows(2).find(|two| two[0].id() == two[1].id()) {
        return Err(ShapeError::Twice(two[0].id()));
    }
    let mut is_reached = vec![false; lots.len()];
    let mut open = vec![*first];
    is_reached[0] = true;
    while let Some(lot) = open.pop() {
        for side in lot.joins().iter() {
            let next = lots.binary_search_by_key(&lot.id().next(side), Lot::id);
            let next = next
                .ok()
                .filter(|&at| lots[at].joins().has(side.opposite()));
            let at = next.ok_or(ShapeError::OneSided(lot.id(), side))?;
            if !std::mem::replace(&mut is_reached[at], true) {
                open.push(lots[at]);
            }
        }
    }
    let left = is_reached.iter().position(|is_reached| !is_reached);
    left.map_or(Ok(()), |at| Err(ShapeError::Apart(lots[at].id())))
}

impl Plot {
    /// Which parts of the road around one of its lots belong to it: that to each neighbour it is
    /// joined with, and a crossing where all four around it are joined in a ring.
    pub(crate) fn joins(&self, lot: &Lot) -> Joins {
        let is_joined = |id, side| self.lot(id).is_some_and(|lot| lot.joins().has(side));
        Side::ALL.into_iter().fold(Joins::default(), |all, side| {
            if !lot.joins().has(side) {
                return all;
            }
            let all = all.with(Part::Side(side));
            let next = side.clockwise();
            let is_ring = lot.joins().has(next)
                && is_joined(lot.id().next(side), next)
                && is_joined(lot.id().next(next), side);
            if is_ring {
                all.with(Part::Corner(side))
            } else {
                all
            }
        })
    }

    /// The same plot so many ids to the east and to the south.
    pub(crate) fn shifted(&self, [x, z]: [i32; 2]) -> Self {
        let mut plot = self.clone();
        let lots = self.lots().iter().map(|lot| {
            let id = PlotId::new(lot.id().x.saturating_add(x), lot.id().z.saturating_add(z));
            Lot::new(id, lot.owner(), lot.joins())
        });
        plot.set_lots(lots.collect());
        plot
    }

    /// Joins the lot `id` of this plot with its neighbour at a side, which belongs to `other` or,
    /// if that is `None`, to this plot as well. Members come together; flags, name, home and age
    /// are those of the lower base plot, and of the other one only what is missing there.
    pub(crate) fn joined(
        &self,
        id: PlotId,
        side: Side,
        other: Option<&Self>,
        grid: &Grid,
    ) -> Result<Self, TooManyMembers> {
        let (mut plot, second) = match other {
            Some(other) if other.id() < self.id() => (other.clone(), Some(self)),
            _ => (self.clone(), other),
        };
        let mut lots = [plot.lots(), second.map_or(&[], Self::lots)].concat();
        lots.sort_unstable_by_key(Lot::id);
        for lot in &mut lots {
            for (one, side) in [(id, side), (id.next(side), side.opposite())] {
                if lot.id() == one {
                    *lot = Lot::new(one, lot.owner(), lot.joins().with(side));
                }
            }
        }
        if let Some(second) = second {
            plot.members.join(&second.members)?;
            plot.flags.fill(&second.flags);
            if let Some(more) = second.more() {
                let (to, from) = (grid.plot(plot.id()).min, grid.plot(second.id()).min);
                let home = more.home.map(|home| Home {
                    at: [
                        home.at[0] + f64::from(from[0]) - f64::from(to[0]),
                        home.at[1],
                        home.at[2] + f64::from(from[1]) - f64::from(to[1]),
                    ],
                    ..home
                });
                plot.edit_more(|own| own.join(more, home));
            }
        }
        plot.set_lots(lots);
        for owner in plot.owners().collect::<Vec<_>>() {
            plot.members.remove(owner);
        }
        Ok(plot)
    }

    /// Each lot as a plot of its own, in the order of their ids. All keep members, flags and age;
    /// name, home, ratings and comments stay with the base plot.
    pub(crate) fn unlinked(&self) -> Vec<Self> {
        let alone = |(at, lot): (usize, &Lot)| {
            let mut plot = self.clone();
            plot.set_lots(vec![Lot::new(lot.id(), lot.owner(), Sides::NONE)]);
            if at > 0 {
                plot.edit_more(|more| *more = super::More::default());
            }
            plot.members.remove(lot.owner());
            plot
        };
        self.lots().iter().enumerate().map(alone).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(x: i32, z: i32, sides: &[Side]) -> Lot {
        Lot::new(PlotId::new(x, z), 1, Sides::of(sides))
    }

    #[test]
    fn lots_have_to_make_one_piece() {
        use Side::{East, North, South, West};
        let id = PlotId::new;
        for (lots, answer) in [
            (vec![], Err(ShapeError::Empty)),
            (vec![lot(1, 1, &[]); 2], Err(ShapeError::Twice(id(1, 1)))),
            (
                vec![lot(1, 1, &[East]), lot(2, 1, &[])],
                Err(ShapeError::OneSided(id(1, 1), East)),
            ),
            (
                vec![lot(1, 1, &[]), lot(2, 1, &[])],
                Err(ShapeError::Apart(id(2, 1))),
            ),
            (
                vec![
                    lot(2, 2, &[North]),
                    lot(2, 1, &[West, South]),
                    lot(1, 1, &[East]),
                ],
                Ok(id(1, 1)),
            ),
        ] {
            assert_eq!(Plot::merged(lots, 0).map(|plot| plot.id()), answer);
        }
    }

    #[test]
    fn a_crossing_belongs_to_a_plot_only_inside_a_ring() {
        use Side::{East, North, South, West};
        let ring = |last: &[Side], first: &[Side]| {
            let lots = vec![
                lot(1, 1, first),
                lot(2, 1, &[West, South]),
                lot(2, 2, &[North, West]),
                lot(1, 2, last),
            ];
            Plot::merged(lots, 0).unwrap()
        };
        let whole = ring(&[East, North], &[East, South]);
        for ((x, z), corner) in [
            ((1, 1), East),
            ((2, 1), South),
            ((2, 2), West),
            ((1, 2), North),
        ] {
            let joins = whole.joins(whole.lot(PlotId::new(x, z)).unwrap());
            for side in Side::ALL {
                assert_eq!(joins.has(Part::Corner(side)), side == corner);
            }
        }
        let open = ring(&[East], &[East]);
        for lot in open.lots() {
            let joins = open.joins(lot);
            assert!(
                Side::ALL
                    .into_iter()
                    .all(|side| !joins.has(Part::Corner(side)))
            );
        }
    }
}
