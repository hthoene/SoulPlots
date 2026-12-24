//! The flag `forcefield`: strangers near somebody who belongs to the plot are pushed away.

use super::at::{At, Ground};
use crate::flag;
use crate::plot::Standing;
use crate::view::{Here, View};

/// On which side of the forcefield somebody is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// They belong to the plot and push others away.
    Pushes,
    /// They are a stranger there.
    IsPushed,
}

/// Where a player is, and on which side; `None` where there is no forcefield.
pub fn side(view: &View, at: At, player: u128) -> Option<(Here, Side)> {
    let here = Ground::of(view, &at).filter(|here| here.is_on(flag::FORCEFIELD))?;
    here.plot?;
    let side = match here.standing(player) {
        Standing::Owner | Standing::Trusted | Standing::Added => Side::Pushes,
        Standing::Guest | Standing::Denied => Side::IsPushed,
    };
    Some((here.here, side))
}

/// The direction in x and z, one block long, in which a stranger is pushed away from somebody no
/// further than `radius`; `None` if they are further away.
pub fn push(from: [f64; 3], stranger: [f64; 3], radius: f64) -> Option<[f64; 2]> {
    let [dx, dy, dz] = [0, 1, 2].map(|axis| stranger[axis] - from[axis]);
    if dx * dx + dy * dy + dz * dz > radius * radius {
        return None;
    }
    let flat = dx.hypot(dz);
    // Whoever stands in the same place goes anywhere.
    Some(if flat < 1e-3 {
        [1.0, 0.0]
    } else {
        [dx / flat, dz / flat]
    })
}
