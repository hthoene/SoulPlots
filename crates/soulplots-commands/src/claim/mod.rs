//! Getting plots.

use soulkit::command::{Failure, Outcome};
use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::view::View;

use crate::access::{self, Spot};
use crate::{Asker, Command, Effect, SoulPlots, arrive, begin, look};

soulkit::area! { Command: claim, auto, delete, setowner }

/// Says how many plots a player can have.
const NODE: &str = "soulplots.plot";

/// How many plots somebody can have.
#[derive(Clone, Copy, Debug)]
struct Allowed {
    player: u128,
    /// `None` without a limit.
    most: Option<usize>,
    /// Whether the plots of all areas count together.
    is_global: bool,
    now_ms: i64,
}

impl Allowed {
    fn new(caller: Asker<'_>, player: u128) -> Self {
        let seen = caller.own();
        Self {
            player,
            most: access::limit(caller, NODE),
            is_global: seen.settings.limit.global,
            now_ms: seen.server.now_ms(),
        }
    }

    /// Whether one more is possible. Each id of a merged plot counts.
    fn check(self, view: &View, spot: Spot) -> Result<(), Message> {
        let Some(most) = self.most else {
            return Ok(());
        };
        let plots = view.plots_of(self.player);
        let plots = plots.filter(|(area, _)| self.is_global || *area == spot.area);
        let own = |plot: &Plot| {
            let lots = plot.lots().iter();
            lots.filter(|lot| lot.owner() == self.player).count()
        };
        let has: usize = plots.map(|(_, plot)| own(plot)).sum();
        if has < most {
            return Ok(());
        }
        let needed = access::missing(&format!("{NODE}.{}", has + 1));
        let why = if most == 0 {
            Message::new("claim.no-number")
        } else {
            Message::new("claim.too-many")
                .arg(look::value(has))
                .arg(look::value(most))
        };
        Err(Message::join([why, Message::text(" "), needed]))
    }

    /// Gives them an unowned plot.
    fn insert(self, view: &mut View, spot: Spot) -> Result<(), Message> {
        access::area(view, spot)?;
        self.check(view, spot)?;
        let plot = Plot::new(spot.id, self.player, self.now_ms);
        insert(view, spot, plot, Some(self.player))
    }
}

/// Puts in a plot nobody has owned until now, and has its walls and sign follow.
fn insert(view: &mut View, spot: Spot, plot: Plot, by: Option<u128>) -> Result<(), Message> {
    access::area(view, spot)?;
    let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
    if let Some(work) = area.locks.by(spot.id) {
        return Err(access::busy(view, work, spot.id));
    }
    let inserted = area.plots.insert(plot);
    inserted.map_err(|why| access::refused(&why, area))?;
    let framed = view.frame(spot.area, &[spot.id], by);
    framed.map_err(|why| begin::refused(&why, view, spot))?;
    Ok(())
}

/// Tells the new owner, and takes them there if the settings say so.
fn done(
    caller: Asker<'_>,
    player: u128,
    spot: Spot,
    is_taken_there: bool,
) -> Result<Outcome<SoulPlots>, Failure> {
    let view = &caller.own().view;
    let id = look::value(look::typed(view, spot));
    let line = look::done(Message::new("claim.done").arg(id));
    if !is_taken_there {
        return Ok(line.into());
    }
    // The state this command began with does not know the new owner yet.
    let mut area = access::area(view, spot)?.clone();
    let inserted = area.plots.insert(Plot::new(spot.id, player, 0));
    inserted.map_err(|why| access::refused(&why, &area))?;
    let to = arrive::home(&area, spot.id, player);
    Ok(Outcome::Own(Effect::Travel {
        lines: vec![line],
        trips: vec![arrive::go(caller, player, to, spot)],
    }))
}

#[cfg(test)]
mod tests {
    use soulplots_core::grid::PlotId;
    use soulplots_core::view::WorkNo;
    use soulplots_core::work::Order;

    use crate::testing::{ANNA, BEN, CLEO, Town, confirmed, goes_to, lines};

    #[test]
    fn a_claimed_plot_is_ones_own_at_once() {
        let town = Town::new();
        assert_eq!(
            goes_to(&town, "/plot claim", &town.ordinary(1)).unwrap(),
            "1;1"
        );
        assert!(town.show(1, 1).unwrap().is_owner(ANNA));
        assert_eq!(
            lines("/plot claim", &town.ordinary(1)),
            ["Plot 1;1 is yours already."]
        );
        assert_eq!(
            lines("/plot 5;5 c", &town.ordinary(1)),
            [
                "You have 1 of 1 possible plots. You would need the permission \
              soulplots.plot.2."
            ]
        );
        assert_eq!(
            lines("/plot 5;5 claim", &town.ordinary(2)),
            ["Plot 5;5 is yours now."]
        );
        town.plot(3, 3, BEN);
        assert_eq!(
            lines("/plot 3;3 claim", &town.anna()),
            ["Plot 3;3 belongs to Ben."]
        );
    }

    #[test]
    fn nobody_claims_without_a_number_on_roads_or_where_nothing_is_known() {
        let town = Town::new();
        assert_eq!(
            lines("/plot auto", &town.ordinary(0)),
            ["You cannot have any plots. You would need the permission soulplots.plot.1."]
        );
        let lock = [PlotId::new(1, 1), PlotId::new(0, 0)];
        town.edit(|area| area.locks.lock(lock, WorkNo(1)).unwrap());
        assert!(lines("/plot claim", &town.anna())[0].starts_with("Work is still running"));
        assert_eq!(goes_to(&town, "/plot auto", &town.anna()).unwrap(), "0;1");
        town.edit(|area| area.is_open = false);
        for line in ["/plot 2;2 claim", "/plot auto"] {
            assert!(lines(line, &town.anna())[0].starts_with("The plots here cannot be read"));
        }
        let mut anna = town.anna();
        let body = anna.body.as_mut().unwrap();
        (body.0.x, body.0.z) = (0, 0);
        assert_eq!(lines("/plot claim", &anna), ["You are not on a plot."]);
        anna.world = Some("minecraft:the_nether".to_owned());
        assert_eq!(lines("/plot claim", &anna), ["There are no plots here."]);
    }

    #[test]
    fn who_types_before_the_other_change_gets_another_plot() {
        let town = Town::new();
        let before = town.anna();
        town.plot(1, 1, BEN);
        assert_eq!(
            lines("/plot claim", &before),
            ["Plot 1;1 already has an owner."]
        );
        town.plot(0, 0, BEN);
        town.settings(|settings| settings.teleport.on_auto = false);
        let before = town.anna();
        town.plot(0, 1, BEN);
        assert_eq!(lines("/plot auto", &before), ["Plot -1;1 is yours now."]);
    }

    #[test]
    fn a_plot_given_up_is_free_when_its_ground_is_done() {
        let town = Town::new();
        lines("/plot claim", &town.anna());
        assert_eq!(town.done(), [Order::Frame]);
        let told = confirmed("/plot delete", &town.ordinary(1));
        assert!(told[0].starts_with("Give up plot 1;1? "), "{told:?}");
        assert!(told[2].starts_with("Plot 1;1 is given up."), "{told:?}");
        assert!(town.show(1, 1).is_none());
        assert!(lines("/plot claim", &town.anna())[0].starts_with("Work is still running"));
        assert_eq!(town.done(), [Order::Delete]);
        assert_eq!(
            lines("/plot claim", &town.anna()),
            ["Plot 1;1 is yours now."]
        );
    }

    #[test]
    fn admins_give_plots_to_others() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        lines("/plot setowner Ben", &town.ordinary(1));
        assert!(town.show(1, 1).unwrap().is_owner(ANNA));
        let admin = town.anna().without("soulplots.confirm.bypass");
        let told = confirmed("/plot setowner Cleo", &admin);
        assert_eq!(told[0], "Give plot 1;1 to Cleo?");
        assert_eq!(told[2], "Plot 1;1 belongs to Cleo now.");
        assert!(town.show(1, 1).unwrap().is_owner(CLEO));
        assert_eq!(town.done(), [Order::Signs]);
        assert_eq!(
            lines("/plot 5;5 setowner Ben", &town.anna()),
            [
                "Plot 5;5 belongs to Ben now.",
                "To 2: Plot 5;5 is yours now."
            ]
        );
        assert_eq!(town.done(), [Order::Frame]);
        assert_eq!(
            lines("/plot setowner none", &town.anna()),
            ["Nobody owns plot 1;1 any more."]
        );
        assert!(town.show(1, 1).is_none());
        assert_eq!(town.done(), [Order::Frame]);
    }
}
