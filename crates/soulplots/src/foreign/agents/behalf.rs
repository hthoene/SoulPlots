//! Calls for a player who has allowed them: the commands themselves, so that nothing here has to know
//! what a player may.

use soulkit::command::Caller as _;
use soulkit_api::tools::{Caller, Instead};
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_server::sdk::{OfflinePlayer, Uuid};
use soulplots_commands::access::{self, Spot};
use soulplots_commands::foreign::{Behalf, Said, Stopped};

use super::super::caller::Call;

/// Whether the player a call is for has these permissions; without one everything is permitted.
pub fn may(call: &Call<'_>, caller: &Caller<'_>, nodes: &[&str]) -> Result<(), Refused> {
    let Some(player) = caller.player else {
        return Ok(());
    };
    is_no_operator(call, player)?;
    let own = Behalf::new(call, &call.around.by, player.to_u128());
    let mut nodes = nodes.iter();
    nodes
        .try_for_each(|node| access::needs(&own, node))
        .map_err(|why| call.refused(&why.into()))
}

/// Where operators have all permissions, nobody can tell which of them a player has as one.
fn is_no_operator(call: &Call<'_>, player: Uuid) -> Result<(), Refused> {
    let has_all = call.own().settings.op_permissions;
    // Whoever cannot be asked about counts as one.
    if has_all && OfflinePlayer::of(player).is_op().unwrap_or(true) {
        let text = "the player is an operator and has permissions of SoulPlots as such (the setting \
                    op-permissions), which do not go over to an agent";
        return Err(Refused::new(Reason::NotAllowed, text));
    }
    Ok(())
}

/// Runs a command of `/plot` for a player on a plot. `is_agreed`: they agree to what it asks.
pub fn run(
    call: &Call<'_>,
    player: Uuid,
    (spot, words): (Spot, [&str; 2]),
    is_agreed: bool,
) -> Result<Vec<String>, Instead> {
    is_no_operator(call, player)?;
    let before = typed(call, spot)?;
    let own = Behalf::new(call, &call.around.by, player.to_u128());
    let said = own.run([&before, words[0], words[1]], is_agreed);
    carry_out(call, player, said)
}

/// What is left to do of a command.
pub fn carry_out(
    call: &Call<'_>,
    player: Uuid,
    said: Result<Said, Stopped>,
) -> Result<Vec<String>, Instead> {
    let said = said.map_err(|why| match why {
        Stopped::Ask(what) => Instead::Ask(call.text(&what)),
        Stopped::Refused(why) => call.refused(&why).into(),
    })?;
    let own = player.to_u128();
    call.bring_away(said.trips);
    let others = said.others.into_iter().filter(|(other, _)| *other != own);
    call.tell(others.collect());
    Ok(said.lines.iter().map(|line| call.text(line)).collect())
}

/// How a plot is typed.
fn typed(call: &Call<'_>, spot: Spot) -> Result<String, Fault> {
    let view = call.view();
    let area = view.area(spot.area);
    let area = area.ok_or_else(|| Refused::not_found("area"))?;
    let name = &*area.name;
    if name.contains(['"', '\'', '\\', '\n']) {
        let wrong = Wrong::new("an area with this name cannot be used for a player");
        return Err(wrong.within("area").into());
    }
    Ok(if name.contains(char::is_whitespace) {
        format!("\"{name};{}\"", spot.id)
    } else {
        format!("{name};{}", spot.id)
    })
}
