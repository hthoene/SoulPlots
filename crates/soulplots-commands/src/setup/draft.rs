//! What somebody has said so far about an area they want to have.

use soulkit::pos::BlockPos;
use soulplots_core::settings::AreaSettings;

use crate::Seen;

/// The answers of one player. They are kept as long as the player is in the game.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    /// Those to `/plot setup`; `None` if it has not begun.
    pub(super) setup: Option<Setup>,
    /// An area inside of a world whose corners `/plot area create` waits for.
    pub(super) corners: Option<Corners>,
}

/// How far somebody is with the questions.
#[derive(Clone, Debug)]
pub(super) struct Setup {
    pub settings: AreaSettings,
    /// The name behind that of the world.
    pub id: Option<String>,
    /// The question that is open, from 0 on.
    pub step: usize,
}

/// An area that has everything but its place.
#[derive(Clone, Debug)]
pub(super) struct Corners {
    /// Its full name.
    pub name: String,
    pub settings: AreaSettings,
    pub first: Option<BlockPos>,
}

/// What a player has said.
pub(super) fn get(seen: &Seen, player: u128) -> Draft {
    let mut found = Draft::default();
    let mut read = |draft: &mut Draft| found = draft.clone();
    seen.server.draft(player, &mut read);
    found
}

/// Changes it.
pub(super) fn change(seen: &Seen, player: u128, mut change: impl FnMut(&mut Draft)) {
    // Whoever has left meanwhile begins anew when they are back.
    seen.server.draft(player, &mut change);
}
