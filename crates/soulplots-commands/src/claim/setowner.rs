//! `/plot setowner`: gives a plot to somebody else, or to nobody.

use soulkit::arguments;
use soulkit::command::confirm::Agreement;
use soulkit::command::kind::Kind;
use soulkit::command::players::{Everyone, KnownPlayer, PlayerNames, SomePlayers};
use soulkit::command::{Answer, Before, Caller, Fault, Offers, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::outside;
use soulplots_core::plot::Plot;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, Effect, PLOT, SoulPlots, ask, begin, look};

/// Asked for even where the plot is one's own, as in the original.
const NODE: &str = "soulplots.admin.command.setowner";

/// A player, or `none`.
#[derive(Debug)]
struct NewOwner;

const PLAYER: SomePlayers = SomePlayers(Everyone::No, 1);
const NONE: &str = "none";

impl Kind<SoulPlots> for NewOwner {
    /// `None` for nobody.
    type Value = Option<PlayerNames>;

    fn parse(
        &self,
        text: &str,
        caller: &dyn Caller<SoulPlots>,
    ) -> Result<Option<PlayerNames>, Fault> {
        if text.eq_ignore_ascii_case(NONE) {
            return Ok(None);
        }
        Kind::<SoulPlots>::parse(&PLAYER, text, caller).map(Some)
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        PLAYER.suggest(caller, offers);
        offers.add(NONE);
    }

    fn explain(&self) -> Message {
        Message::new("claim.kind.owner")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        owner: Option<PlayerNames> = Required(NewOwner),
    }
}

pub const COMMAND: Command =
    Command::new(&["setowner", "owner", "so", "seto"], NODE, |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let spot = access::spot(caller, input.plot)?;
        let agreement = call.agreement();
        let Some(player) = input.owner else {
            return nobody(caller, &agreement, spot);
        };
        player.look_up(caller, move |players, caller| {
            let player = players.known.into_iter().next();
            let player = player.ok_or_else(|| Message::new("access.changed"))?;
            give(caller, &agreement, spot, &player)
        })
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("claim.setowner");

fn nobody(caller: Asker<'_>, agreement: &Agreement, spot: Spot) -> Answer<SoulPlots> {
    let right = access::manage(caller, spot, NODE)?;
    let id = begin::name(caller, spot);
    let sure = Message::new("claim.setowner.sure-none").arg(id.clone());
    begin::sure(caller, agreement, spot, sure)?;
    let owner = ("owner", String::new());
    begin::work(caller, spot, right, ("owner", &[owner]), |view, plot, by| {
        view.release(spot.area, plot, by)
    })?;
    Ok(look::done(Message::new("claim.setowner.none").arg(id)).into())
}

fn give(
    caller: Asker<'_>,
    agreement: &Agreement,
    spot: Spot,
    player: &KnownPlayer,
) -> Answer<SoulPlots> {
    let (id, name) = (begin::name(caller, spot), player.shown());
    let seen = caller.own();
    let area = access::area(&seen.view, spot)?;
    let owner = ("owner", outside::player(Some(player.id)));
    let owned = access::owned(area, spot.id).ok();
    if owned.is_some_and(|(_, plot)| plot.lots().iter().all(|lot| lot.owner() == player.id)) {
        return Err(Message::new("claim.taken").arg(id).arg(name).into());
    }
    if owned.is_some() {
        let right = access::manage(caller, spot, NODE)?;
        let sure = Message::new("claim.setowner.sure");
        let sure = sure.arg(id.clone()).arg(name.clone());
        begin::sure(caller, agreement, spot, sure)?;
        begin::work(caller, spot, right, ("owner", &[owner]), |view, plot, by| {
            view.give(spot.area, plot, player.id, by)
        })?;
    } else {
        ask::others(caller, "owner", spot, &[owner])?;
        let plot = Plot::new(spot.id, player.id, seen.server.now_ms());
        seen.change(|view| super::allowed::insert(view, spot, plot, begin::who(caller)))?;
    }
    let mut others = caller.players().into_iter().map(|online| online.id);
    let others = others.find(|id| *id == player.id && begin::who(caller) != Some(*id));
    let told = Message::new("claim.setowner.told").arg(id.clone());
    let line = Message::new("claim.setowner.done").arg(id).arg(name);
    Ok(Outcome::Own(Effect::Tell {
        lines: vec![look::done(line)],
        others: others.map(|id| (id, told)).into_iter().collect(),
    }))
}
