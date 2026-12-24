//! A fixed area for `scripts/server.py test`, in packages built with `SOULPLOTS_TRIAL_AREA` set and
//! in no others. Obsolete as soon as areas and plots come from files.

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, raw};
use soulplots_core::grid::{Grid, PlotId, Side};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::set::Plots;
use soulplots_core::view::{Area, View};

use crate::plugin::SoulPlots;

/// Whether this package has it.
pub const IS_ON: bool = option_env!("SOULPLOTS_TRIAL_AREA").is_some();

/// The UUIDs a server without accounts gives to Olga, Alan, Tina, Dora and Greg.
const OWNER: u128 = 0x198f_d558_9c4d_350f_909f_c5d1_4eb4_6d1d;
const ADDED: u128 = 0xaadd_60d7_c606_3cea_aae0_2abc_4276_4018;
const TRUSTED: u128 = 0x2a66_04b5_b8fb_3d8f_a1e0_bcfe_af22_31e3;
const DENIED: u128 = 0x8cbf_ccd5_45c0_3ec0_b3aa_1c06_ebdb_cdd4;
const GUEST: u128 = 0xcab9_0691_0126_3637_9d67_cdab_bfe7_e51f;

/// What an admin would give to everybody, behind `soulplots.`.
const EVERYBODY: [&str; 31] = [
    "use",
    "claim",
    "auto",
    "plot.4",
    "info",
    "home",
    "visit",
    "visit.owned",
    "visit.shared",
    "visit.other",
    "visit.unowned",
    "middle",
    "list",
    "list.mine",
    "list.all",
    "trust",
    "trust.2",
    "add",
    "add.2",
    "deny",
    "deny.2",
    "remove",
    "kick",
    "leave",
    "flag",
    "flag.add",
    "flag.remove",
    "set.flag",
    "set.flag.use",
    "set.flag.use.stone",
    "set.flag.use.#buttons",
];

/// Gives every player these permissions, since the server of the tests has no plugin for them.
pub fn let_players_play(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
    load.on::<event::PlayerJoin>().handle(|_, _, event| {
        let player = event.player();
        let grant = |node: &&str| {
            raw::commands::grant(player, &format!("soulplots.{node}"), true, 0).map(drop)
        };
        EVERYBODY.iter().try_for_each(grant)
    })?;
    Ok(())
}

/// Plots of 20 blocks with roads of 7 in the main world. 1;1 has an owner and somebody in each list,
/// 1;2 and 2;2 are merged and the owner's, 1;0 is the stranger's, all others are free.
pub fn insert(view: &mut View) -> Result<()> {
    let failed = |error: &dyn std::fmt::Debug| Error::msg(format!("no area to try: {error:?}"));
    let grid = Grid::new(20, 7, None).map_err(|error| failed(&error))?;
    let mut plots = Plots::new(grid);
    let mut home = Plot::new(PlotId::new(1, 1), OWNER, 0);
    for (player, role) in [
        (ADDED, Role::Added),
        (TRUSTED, Role::Trusted),
        (DENIED, Role::Denied),
    ] {
        let put = home.members.put(player, role);
        put.map_err(|error| failed(&error))?;
    }
    let own = |x, z, owner| Plot::new(PlotId::new(x, z), owner, 0);
    for plot in [home, own(1, 2, OWNER), own(2, 2, OWNER), own(1, 0, GUEST)] {
        plots.insert(plot).map_err(|error| failed(&error))?;
    }
    let joined = plots.join(PlotId::new(1, 2), Side::East);
    joined.map_err(|error| failed(&error))?;
    let area = Area::new("world", "world", plots);
    view.insert(area).map_err(|error| failed(&error))?;
    Ok(())
}
