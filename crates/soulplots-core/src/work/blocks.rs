//! Blocks players name for a component.

use std::sync::Arc;

use souledit_core::common::state::{Fact, StateSet};
use souledit_core::common::tables::Tables;
use souledit_core::parse::Context;
use souledit_core::pattern::Pattern;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::BlockState;

use crate::blank;
use crate::flag::{BlockList, StateTable};

/// This text names no blocks on this server; from here on it is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusableBlocks(pub String);

/// Reads blocks for a component, such as `stone` or `stone:50,andesite:50`. `forbidden` are those
/// nobody may set.
pub fn parse_blocks(
    text: &str,
    seed: u64,
    tables: &Tables,
    forbidden: Option<&StateSet>,
) -> Result<Box<dyn Pattern>, UnusableBlocks> {
    let nowhere = BlockPos::new(0, 0, 0);
    let area = BlockBox::new(nowhere, nowhere);
    let (states, biomes) = (Arc::clone(&tables.states), Arc::clone(&tables.biomes));
    let mut context = Context::new(states, biomes, area, seed);
    context.allows_data = false;
    if let Some(forbidden) = forbidden {
        context.forbidden = forbidden.clone();
    }
    blank::parse_blocks(text, &context).map_err(UnusableBlocks)
}

/// The states of blocks with contents or data of their own, such as chests and signs.
pub fn states_with_data(table: &StateTable) -> &StateSet {
    table.with_fact(Fact::BlockEntity)
}

/// The states of these blocks and tags, such as `tnt` and `#doors`. Those this server does not know
/// are left out: the list is made for several versions of the game.
pub fn states_of<'a>(names: impl IntoIterator<Item = &'a str>, table: &StateTable) -> StateSet {
    let lists = names.into_iter();
    let lists: Vec<_> = lists
        .filter_map(|name| BlockList::of([name], table, false).ok())
        .collect();
    let is_in = |state: &souledit_core::common::state::StateId| {
        let state = BlockState(state.get().into());
        lists.iter().any(|list| list.has(state))
    };
    table.states().filter(is_in).collect()
}
