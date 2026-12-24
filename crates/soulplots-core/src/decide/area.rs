//! Whether a tool may edit a whole box, without asking for each block.

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Action, Case, Subject, What};

use super::judge::{Found, height, judge};
use super::{Protection, Why};
use crate::flag;
use crate::grid::{Part, PlotId, Side};
use crate::plot::Standing;
use crate::rule::{self, Rule};
use crate::set::Place;
use crate::view::Area;

/// Cells looked at if only the answer is wanted. A box with more of them is mixed; whoever asks
/// cuts it into smaller ones.
const MOST_CELLS: u64 = 4096;

const PARTS: [Part; 9] = [
    Part::Plot,
    Part::Side(Side::North),
    Part::Side(Side::East),
    Part::Side(Side::South),
    Part::Side(Side::West),
    Part::Corner(Side::North),
    Part::Corner(Side::East),
    Part::Corner(Side::South),
    Part::Corner(Side::West),
];

/// Who edits with a tool, and how.
#[derive(Clone, Copy, Debug)]
pub struct Tool {
    /// The player; `None` for nobody that is known.
    pub player: Option<u128>,
    /// [`Action::Break`] or [`Action::Place`].
    pub action: Action,
    /// What tools may less than hands does not hold: added players may edit, and so may all on a
    /// plot with [`no-worldedit`](flag::NO_WORLDEDIT).
    pub is_unbound: bool,
}

/// What a tool may do in a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Everything is open to it.
    All,
    /// Nothing is.
    Nothing,
    /// Some blocks are.
    Some,
}

impl Protection<'_> {
    /// How far a tool may edit a box: never further than by hand, but less far, see [`Tool`].
    /// `passes` says whether the player gets past a refusal. `refuse` gets boxes with the blocks
    /// that stay as they are; no block is in two of them. Without it the answer comes sooner.
    ///
    /// The time goes with the cells the box touches, not with its blocks.
    pub fn reach(
        &self,
        tool: Tool,
        within: &BlockBox,
        passes: &dyn Fn(Why) -> bool,
        mut refuse: Option<&mut dyn FnMut(BlockBox)>,
    ) -> Reach {
        let mut case = Case::new(tool.action, What::Nothing);
        case.subject = tool.player.map_or(Subject::Unknown, Subject::Player);
        let rule = rule::of(tool.action);
        let total = volume(within);
        let (mut seen, mut refused) = (0_u128, 0_u128);
        for &number in self.areas {
            let Some(area) = self.view.area(number) else {
                continue;
            };
            let grid = area.plots.grid();
            let Some(cells) = grid.cells(within) else {
                continue;
            };
            let across = |from: i32, to: i32| u64::from(to.abs_diff(from)) + 1;
            let count = across(cells.min.x, cells.max.x) * across(cells.min.z, cells.max.z);
            if refuse.is_none() && count > MOST_CELLS {
                return Reach::Some;
            }
            let too_high = refused_heights(rule, &case, area, within, passes);
            let [low, high] = [within.min().y, within.max().y];
            for id in (cells.min.x..=cells.max.x)
                .flat_map(|x| (cells.min.z..=cells.max.z).map(move |z| PlotId::new(x, z)))
            {
                for plan in PARTS.into_iter().filter_map(|part| grid.part(id, part)) {
                    let Some(piece) = plan.between(low, high).intersection(within) else {
                        continue;
                    };
                    let [x, z] = plan.min;
                    let found = Found {
                        area: Some((number, area)),
                        id,
                        place: area.plots.place(x, z),
                    };
                    let mut close = |piece: BlockBox| {
                        refused += volume(&piece);
                        if let Some(refuse) = &mut refuse {
                            refuse(piece);
                        }
                    };
                    match self.tool(rule, &case, tool, &found) {
                        // As with hands: whoever gets past a refusal is not asked for the height.
                        Err(why) if passes(why) && !is_final(&found, tool) => {}
                        Err(_) => close(piece),
                        Ok(()) => {
                            for &[low, high] in &too_high {
                                let (min, max) = (piece.min(), piece.max());
                                close(BlockBox::new(
                                    BlockPos::new(min.x, low, min.z),
                                    BlockPos::new(max.x, high, max.z),
                                ));
                            }
                        }
                    }
                    seen += volume(&piece);
                    if refuse.is_none() && refused > 0 && refused < seen {
                        return Reach::Some;
                    }
                }
            }
        }
        match refused {
            0 => Reach::All,
            refused if refused == total => Reach::Nothing,
            _ => Reach::Some,
        }
    }

    fn tool(&self, rule: &Rule, case: &Case, tool: Tool, at: &Found<'_>) -> Result<(), Why> {
        if is_final(at, tool) {
            return Err(Why::Flag(flag::NO_WORLDEDIT));
        }
        judge(rule, case, at, None, self.online)?;
        let (Place::Plot(number), Some((_, area))) = (at.place, at.area) else {
            return Ok(());
        };
        let standing = area.plots.get(number).zip(tool.player);
        match standing.map(|(plot, player)| plot.standing(player)) {
            Some(Standing::Added) if !tool.is_unbound => Err(Why::OwnerAway(number)),
            _ => Ok(()),
        }
    }
}

/// Whether the plot is closed to tools, whatever permissions the player has.
fn is_final(at: &Found<'_>, tool: Tool) -> bool {
    let (Place::Plot(number), Some((_, area)), false) = (at.place, at.area, tool.is_unbound) else {
        return false;
    };
    let plot = area.plots.get(number);
    plot.is_some_and(|plot| area.rules.flags.is_on(&plot.flags, flag::NO_WORLDEDIT))
}

/// The heights of a box where the player may not build, from the lowest to the highest, both
/// included.
fn refused_heights(
    rule: &Rule,
    case: &Case,
    area: &Area,
    within: &BlockBox,
    passes: &dyn Fn(Why) -> bool,
) -> Vec<[i32; 2]> {
    let [low, high] = [within.min().y, within.max().y];
    // Where the answer can change.
    let [first, last] = area.rules.heights;
    let after = |y: i32| y.saturating_add(1);
    let mut starts = vec![low, first, after(last)];
    starts.extend(area.rules.bedrock.map(after));
    starts.retain(|y| (low..=high).contains(y));
    starts.sort_unstable();
    starts.dedup();
    let ends = starts.iter().skip(1).map(|next| next - 1).chain([high]);
    let runs = starts.iter().zip(ends).map(|(&start, end)| [start, end]);
    runs.filter(|run| {
        let at = BlockPos::new(0, run[0], 0);
        height(rule, case, &area.rules, at).is_err_and(|why| !passes(why))
    })
    .collect()
}

fn volume(of: &BlockBox) -> u128 {
    of.size().map(u128::from).into_iter().product()
}
