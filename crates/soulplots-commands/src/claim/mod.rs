//! Getting plots.

mod allowed;
mod schematic;

use soulkit::command::{Failure, Outcome};
use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::view::WorkNo;

use crate::access::{self, Spot};
use crate::{Asker, Command, Effect, SoulPlots, arrive, look, merge, pay};

pub use allowed::{Getting, Limit, Wish, agree, has_room};
pub use auto::{Size, next};
pub use claim::one;

soulkit::area! { Command: claim, auto, buy, delete, setowner, grant }

/// Tells the new owner, takes them there if there is a cause for it and no other plugin refuses, and
/// joins the plot with theirs beside it if the area does that. `work` is what the claim has begun on
/// the ground.
fn done(
    caller: Asker<'_>,
    player: u128,
    (spot, work): (Spot, Option<WorkNo>),
    cause: Option<&str>,
    more: Vec<Message>,
) -> Result<Outcome<SoulPlots>, Failure> {
    let answer = taken_there(caller, player, spot, cause, more)?;
    Ok(merge::beside(caller, spot, player, work, answer))
}

fn taken_there(
    caller: Asker<'_>,
    player: u128,
    spot: Spot,
    cause: Option<&str>,
    more: Vec<Message>,
) -> Result<Outcome<SoulPlots>, Failure> {
    let view = &caller.own().view;
    let id = look::value(look::typed(view, spot));
    let line = look::done(Message::new("claim.done").arg(id));
    let Some(cause) = cause else {
        return Ok(pay::with(line.into(), more));
    };
    // The state this command began with does not know the new owner yet.
    let mut area = access::area(view, spot)?.clone();
    if area.plots.at(spot.id).is_none() {
        let inserted = area.plots.insert(Plot::new(spot.id, player, 0));
        inserted.map_err(|why| access::refused(&why, &area))?;
    }
    let to = arrive::home(&area, spot.id, player);
    let travel = match arrive::go(caller, player, to, spot, cause) {
        Ok(trip) => Outcome::Own(Effect::Travel {
            lines: vec![line],
            trips: vec![trip],
        }),
        Err(_) => line.into(),
    };
    Ok(pay::with(travel, more))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulplots_core::flag;
    use soulplots_core::grid::{Limits, PlotId};
    use soulplots_core::view::{Cluster, OnClaim, WorkNo};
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
    fn only_invited_players_claim_in_a_cluster() {
        let town = Town::new();
        let limits = Limits {
            min: PlotId::new(-1, -1),
            max: PlotId::new(1, 1),
        };
        let mut cluster = Cluster::new("market", CLEO, limits);
        cluster.helpers.push(BEN);
        town.edit(|area| area.clusters = [cluster.clone()].into());
        let anna = town.anna();
        assert_eq!(
            lines("/plot claim", &anna),
            ["Plot 1;1 lies in the cluster market, and only invited players can claim there."]
        );
        // The next free one outside of it, also for a square.
        assert_eq!(goes_to(&town, "/plot auto", &anna).unwrap(), "1;2");
        let square = goes_to(&town, "/plot auto 2,2", &town.anna()).unwrap();
        let [x, z] = PlotId::parse(&square).map(|id| [id.x, id.z]).unwrap();
        assert!(!(-2..=1).contains(&x) || !(-2..=1).contains(&z), "{square}");
        cluster.invited.push(ANNA);
        town.edit(|area| area.clusters = [cluster].into());
        assert_eq!(goes_to(&town, "/plot auto", &town.anna()).unwrap(), "0;0");
        assert_eq!(goes_to(&town, "/plot claim", &town.anna()).unwrap(), "1;1");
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
        assert_eq!(town.done(), [Order::Release]);
    }

    #[test]
    fn a_square_is_claimed_at_once_and_joined() {
        let town = Town::new();
        town.plot(0, 1, BEN);
        let anna = town.anna();
        assert!(lines("/plot auto 2,2", &anna)[0].starts_with("Plot"));
        let mine = town.view();
        let mut mine = mine.plots_of(ANNA);
        let (_, plot) = mine.next().unwrap();
        assert_eq!(plot.lots().len(), 4);
        assert!(mine.next().is_none());

        assert_eq!(
            lines("/plot auto 3,2", &town.anna()),
            ["You can claim at most 4 plots at once."]
        );
        assert!(lines("/plot auto 0,2", &town.anna())[0].starts_with("Please type how many"));
        let no_mega = town.anna().without("soulplots.auto.mega");
        assert!(lines("/plot auto 1,2", &no_mega)[0].contains("soulplots.auto.mega"));
        assert!(lines("/plot auto 1,2", &town.ordinary(1))[0].contains("soulplots.merge.2"));
    }

    #[test]
    fn a_new_plot_gets_the_schematic_of_its_area_or_the_one_that_was_chosen() {
        let town = Town::new();
        let file = |town: &Town| {
            let mut done = town.done().into_iter();
            done.find_map(|order| match order {
                Order::Paste { file, .. } => Some(file.to_string()),
                _ => None,
            })
        };
        assert_eq!(
            lines("/plot claim house", &town.anna()),
            ["In this area no schematic can be chosen."]
        );
        town.rules(|rules| {
            rules.schematic = Arc::new(OnClaim {
                always: Some("start".to_owned()),
                choice: vec!["house".to_owned(), "Barn".to_owned()],
            });
        });
        lines("/plot claim", &town.anna());
        assert_eq!(file(&town).unwrap(), "start");
        assert_eq!(
            lines("/plot 2;2 claim tower", &town.anna()),
            ["This area has no schematic tower. It offers: house, Barn"]
        );
        let told = lines("/plot 2;2 claim barn", &town.ordinary(9));
        assert_eq!(told[0], "Plot 2;2 is yours now.");
        assert_eq!(file(&town).unwrap(), "Barn");
        let poor = town.ordinary(9).without("soulplots.claim.house");
        let told = lines("/plot 3;3 claim house", &poor);
        assert!(told[0].contains("soulplots.claim.house"), "{told:?}");
        lines("/plot auto house", &town.anna());
        assert_eq!(file(&town).unwrap(), "house");
        lines("/plot auto 1,2", &town.anna());
        assert_eq!(file(&town), None);
        assert_eq!(
            lines("/plot auto 1,2 house", &town.anna()),
            ["A schematic can only be chosen for a single plot."]
        );
    }

    #[test]
    fn nobody_claims_beyond_the_border() {
        let town = Town::new();
        // The plots are 10 wide with a road of 4.
        town.border(20);
        let beyond = lines("/plot 5;5 claim", &town.anna());
        assert_eq!(beyond, ["Plot 5;5 lies beyond the border of the world."]);
        while lines("/plot auto", &town.anna())[0].ends_with("is yours now.") {}
        let count = town.view().plots_of(ANNA).count();
        assert!((1..=9).contains(&count), "{count}");
        assert_eq!(
            lines("/plot auto", &town.anna()),
            ["There is no room left for that in this area."]
        );
        town.border(2);
        assert_eq!(
            lines("/plot auto", &town.anna()),
            ["No plot of this area lies within the border of the world."]
        );
    }

    #[test]
    fn grants_are_used_up_beyond_the_limit() {
        let town = Town::new();
        assert_eq!(
            lines("/plot grant check", &town.anna()),
            ["Plots you can still claim beyond your limit: 0"]
        );
        assert_eq!(
            lines("/plot grant add Anna", &town.anna()),
            [
                "Anna can have one more plot than before.",
                "Plots you can still claim beyond your limit: 1"
            ]
        );
        assert!(lines("/plot grant add", &town.ordinary(1))[0].contains("permission"));
        // Within the limit nothing is used up.
        assert_eq!(
            lines("/plot 1;1 claim", &town.ordinary(1)),
            ["Plot 1;1 is yours now."]
        );
        assert_eq!(
            lines("/plot 1;2 claim", &town.ordinary(1)),
            [
                "Plot 1;2 is yours now.",
                "This has used up 1 of the plots you may have beyond your limit."
            ]
        );
        assert!(lines("/plot 1;3 claim", &town.ordinary(1))[0].starts_with("You have 2 of 1"));
        assert!(lines("/plot grant check", &town.anna())[0].ends_with('0'));
    }

    #[test]
    fn a_plot_costs_what_the_area_says() {
        let town = Town::new();
        town.pays(250.0);
        // The formula counts the plots one has already.
        assert_eq!(
            lines("/plot 1;1 claim", &town.ordinary(9)),
            ["Plot 1;1 is yours now."]
        );
        assert_eq!(
            lines("/plot 1;2 claim", &town.ordinary(9)),
            ["Plot 1;2 is yours now.", "You have paid $100."]
        );
        assert_eq!(
            lines("/plot 1;3 claim", &town.ordinary(9)),
            ["This costs $200, and you have $150."]
        );
        assert!(town.show(1, 3).is_none());
        assert_eq!(
            lines("/plot 1;3 claim", &town.anna()),
            ["Plot 1;3 is yours now."]
        );
        assert_eq!(town.purse(ANNA), 150.0);
        assert_eq!(town.payments(), [("claim".to_owned(), 100.0)]);
        assert!(
            lines("/plot 1;1 merge s", &town.ordinary(9))
                .contains(&"You have paid $30.".to_owned())
        );
        assert_eq!(town.purse(ANNA), 120.0);
    }

    #[test]
    fn money_comes_back_if_the_plot_is_gone_meanwhile() {
        let town = Town::new();
        town.pays(250.0);
        town.plot(5, 5, ANNA);
        let before = town.ordinary(9);
        town.plot(1, 1, BEN);
        assert_eq!(
            lines("/plot 1;1 claim", &before),
            ["Plot 1;1 already has an owner."]
        );
        assert_eq!(town.purse(ANNA), 250.0);
        assert_eq!(town.payments().len(), 1);
    }

    #[test]
    fn nothing_is_free_only_because_nobody_takes_the_money() {
        let town = Town::new();
        town.pays(250.0);
        town.close_bank();
        town.plot(5, 5, ANNA);
        assert!(lines("/plot claim", &town.ordinary(9))[0].starts_with("Nobody can pay here"));
        assert!(town.show(1, 1).is_none());
        assert_eq!(
            lines("/plot claim", &town.anna()),
            ["Plot 1;1 is yours now."]
        );
    }

    #[test]
    fn giving_up_a_plot_brings_its_owners_money() {
        let town = Town::new();
        town.pays(0.0);
        town.plot(1, 1, ANNA);
        let said = confirmed("/plot delete", &town.ordinary(9));
        assert!(said.contains(&"You get $40.".to_owned()), "{said:?}");
        assert_eq!(town.purse(ANNA), 40.0);
        town.stand(ANNA, 2, 2);
        town.plot(2, 2, BEN);
        confirmed("/plot delete", &town.anna());
        assert_eq!((town.purse(ANNA), town.purse(BEN)), (40.0, 40.0));
    }

    #[test]
    fn who_buys_a_plot_pays_its_owner() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        assert!(lines("/plot buy", &town.ordinary(1))[0].contains("not for sale"));
        lines("/plot flag set price 60", &town.anna());
        assert_eq!(
            lines("/plot buy", &town.ordinary(1)),
            ["Plots cannot be bought here."]
        );
        town.pays(100.0);
        assert!(lines("/plot buy", &town.ordinary(0))[0].starts_with("You cannot have any"));
        assert_eq!(
            lines("/plot buy", &town.ordinary(1)),
            [
                "Plot 1;1 is yours now.",
                "You have paid $60.",
                "To 2: Anna has bought your plot 1;1 for $60."
            ]
        );
        assert_eq!((town.purse(ANNA), town.purse(BEN)), (40.0, 160.0));
        let plot = town.show(1, 1).unwrap();
        assert!(plot.is_owner(ANNA) && !plot.flags.has(flag::PRICE));
        assert!(lines("/plot buy", &town.ordinary(1))[0].contains("yours already"));
    }

    /// Anna owns 1;1, and what one claims beside it is joined.
    fn joining() -> Town {
        let town = Town::new();
        town.rules(|rules| rules.joins_claimed = true);
        town.plot(1, 1, ANNA);
        town
    }

    fn size(town: &Town, x: i32, z: i32) -> usize {
        town.show(x, z).unwrap().lots().len()
    }

    #[test]
    fn a_claimed_plot_is_joined_with_ones_own_beside_it() {
        let town = joining();
        town.plot(3, 1, BEN);
        assert_eq!(
            lines("/plot 2;1 claim", &town.ordinary(9)),
            [
                "Plot 2;1 is yours now.",
                "Plot 2;1 consists of 2 plots now."
            ]
        );
        assert_eq!(size(&town, 1, 1), 2);
        assert_eq!(town.done(), [Order::Frame, Order::Merge]);
        // Nothing is beside it.
        assert_eq!(
            lines("/plot 5;5 claim", &town.ordinary(9)),
            ["Plot 5;5 is yours now."]
        );
        // A square is joined as a whole, though it is being joined itself.
        town.plot(0, 2, ANNA);
        town.done();
        let told = lines("/plot auto 1,2", &town.ordinary(9));
        assert_eq!(told[1], "Plot 0;0 consists of 5 plots now.", "{told:?}");
        assert_eq!(town.done()[2..], [Order::Merge, Order::Merge]);

        town.rules(|rules| rules.joins_claimed = false);
        assert_eq!(
            lines("/plot 5;4 claim", &town.ordinary(9)),
            ["Plot 5;4 is yours now."]
        );
    }

    #[test]
    fn the_roads_go_after_the_schematic_is_there() {
        let town = joining();
        town.rules(|rules| {
            rules.schematic = Arc::new(OnClaim {
                always: Some("start".to_owned()),
                choice: Vec::new(),
            });
        });
        let told = lines("/plot 2;1 claim", &town.ordinary(9));
        assert_eq!(told[1], "Plot 2;1 consists of 2 plots now.");
        let view = town.view();
        let works: Vec<_> = view.works().iter().collect();
        let [_, (paste, _), (merge, _)] = works[..] else {
            panic!("{works:?}")
        };
        let by = |town: &Town| {
            let view = town.view();
            let locks = &view.area(town.area()).unwrap().locks;
            [1, 2].map(|x| locks.by(PlotId::new(x, 1)))
        };
        assert_eq!(by(&town), [Some(merge), Some(paste)]);
        town.end(paste);
        assert_eq!(by(&town), [Some(merge); 2]);
        town.end(merge);
        assert_eq!(by(&town), [None; 2]);
    }

    #[test]
    fn a_claim_stays_if_joining_is_refused() {
        const NOT: &str = "It is not joined with your plots beside it.";
        let refused = |town: &Town, who, why: &str| {
            assert_eq!(
                lines("/plot 2;1 claim", who),
                ["Plot 2;1 is yours now.".to_owned(), format!("{NOT} {why}")]
            );
            assert_eq!((size(town, 1, 1), size(town, 2, 1)), (1, 1));
            assert_eq!(town.done(), [Order::Frame]);
        };
        let town = joining();
        let mut anna = town.ordinary(9);
        for number in 1..=9 {
            anna = anna.without(&format!("soulplots.merge.{number}"));
        }
        let why = "You cannot join plots. You would need the permission soulplots.merge.2.";
        refused(&town, &anna, why);

        let town = joining();
        town.plot(2, 2, ANNA);
        let mut anna = town.ordinary(9);
        for number in 3..=9 {
            anna = anna.without(&format!("soulplots.merge.{number}"));
        }
        let why = "Together these would be 3 plots, and you cannot join more than 2. You would \
                   need the permission soulplots.merge.3.";
        refused(&town, &anna, why);

        let town = joining();
        let mut anna = town.ordinary(9);
        anna.plugins.refuse = vec!["what=merge".to_owned()];
        refused(&town, &anna, "Another plugin does not allow that.");
    }

    #[test]
    fn joining_is_paid_for_itself() {
        let town = joining();
        town.pays(130.0);
        assert_eq!(
            lines("/plot 2;1 claim", &town.ordinary(9)),
            [
                "Plot 2;1 is yours now.",
                "You have paid $100.",
                "Plot 2;1 consists of 2 plots now.",
                "You have paid $30."
            ]
        );
        let paid = |name: &str, amount| (name.to_owned(), amount);
        assert_eq!(town.payments(), [paid("claim", 100.0), paid("merge", 30.0)]);

        let town = joining();
        town.pays(110.0);
        assert_eq!(
            lines("/plot 2;1 claim", &town.ordinary(9)),
            [
                "Plot 2;1 is yours now.",
                "You have paid $100.",
                "It is not joined with your plots beside it. This costs $30, and you have $10."
            ]
        );
        assert_eq!((size(&town, 2, 1), town.purse(ANNA)), (1, 10.0));
        assert_eq!(town.payments(), [paid("claim", 100.0)]);
    }
}
