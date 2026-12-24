//! Taking players to where they may be, and to their own plot.

use soulkit::message::{Message, Tone};
use soulkit_protect_server::Follows as _;
use soulkit_protect_server::movement::Place;
use soulkit_server::sdk::event::RespawnLocationEvent;
use soulkit_server::sdk::{Ctx, Owner, Player, Uuid, World, error, scheduler};
use soulkit_server::worlds;
use soulplots_commands::arrive::{self, Goal, TELEPORT, Trip};
use soulplots_core::decide::Why;
use soulplots_core::outside;
use soulplots_core::set::PlotNo;
use soulplots_core::visit;

use super::{Visits, at, passes};

impl Visits {
    /// Whether a player may be where they are; if not, the plot that denies them.
    pub(super) fn may_stay(&self, player: u128, place: &Place) -> Result<(), PlotNo> {
        match visit::may_stay(&self.rights.state.read(), at(place), player) {
            Err(why @ Why::Denied(plot)) if !passes(player, why) => Err(plot),
            _ => Ok(()),
        }
    }

    /// Brings a player to the road before a plot that denies them.
    pub(super) fn bring_out(&self, player: u128, place: &Place, plot: PlotNo) {
        let online = self.kept().players.get(player);
        if online.is_none_or(|online| online.own.trip.is_on_its_way()) {
            return;
        }
        let view = self.view();
        let here = view.here(at(place).world, place.block);
        let area = here.and_then(|here| view.area(here.area));
        let Some((area, plot)) = area.and_then(|area| Some((area, area.plots.get(plot)?))) else {
            return;
        };
        let id = Message::text(plot.id().to_string()).tone(Tone::Value);
        self.take(Trip {
            player,
            to: arrive::outside(area, plot.id()),
            line: Message::new("arrival.brought-out")
                .arg(id)
                .tone(Tone::Error),
            delay: 0,
        });
    }

    /// Brings a player back to where they were, because nobody could ask them on the way.
    pub(super) fn bring_back(&self, player: u128, from: &Place, why: Why) {
        let Some(world) = worlds::name(World(from.world)) else {
            return;
        };
        let looks = Player::new(Uuid::from_u128(player)).position();
        let (yaw, pitch) = looks.map_or((0.0, 0.0), |at| (at.yaw, at.pitch));
        let middle = |at: i32| f64::from(at) + 0.5;
        self.take(Trip {
            player,
            to: Goal::Column {
                world: world.id.into(),
                at: [middle(from.block.x), middle(from.block.z)],
                height: Some(from.block.y.into()),
                yaw,
                pitch,
            },
            line: why.text_on_the_way(),
            delay: 0,
        });
    }

    /// Takes a player to their oldest plot, if they have one.
    pub(super) fn go_home(&self, ctx: &Ctx<'_>, player: u128, cause: &str) {
        let view = self.view();
        let Some((spot, trip)) = arrive::at_own(&view, &self.files.settings(), player) else {
            return;
        };
        let Some(area) = view.area(spot.area) else {
            return;
        };
        let asked = || outside::ask(TELEPORT, Some(player), area, spot.id).with("cause", cause);
        if !self.events.is_refused(ctx, asked) {
            self.take(trip);
        }
    }

    /// Somebody has joined.
    pub(super) fn arrive(&self, player: u128) {
        if !self.files.settings().teleport.on_login {
            return;
        }
        let this = self.clone();
        // They are in no world yet.
        let soon = scheduler::run_on(Owner::of_entity(Uuid::from_u128(player)), 1, move |ctx| {
            this.go_home(ctx, player, "login");
            Ok(())
        });
        if let Err(error) = soon {
            error!("a player does not come to their plot: {error}");
        }
    }

    /// Nobody comes back to life on a plot that denies them.
    pub(super) fn lead_away(&self, ctx: &Ctx<'_>, event: &mut RespawnLocationEvent<'_>) {
        let to = event.location();
        let place = Place {
            world: to.world,
            block: worlds::block(to.pos),
        };
        if self.may_stay(event.player().to_u128(), &place).is_ok() {
            return;
        }
        // Only the tick of a world knows its spawn. From another one they are brought out.
        if let Ok(spawn) = ctx.world(to.world).spawn_point() {
            event.set_location(spawn);
        }
    }

    fn take(&self, trip: Trip) {
        let Some(travel) = self.travel.get() else {
            return;
        };
        if let Err(error) = travel.go(trip) {
            error!("a player stays where they are: {error}");
        }
    }
}
