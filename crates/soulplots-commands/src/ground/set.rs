//! `/plot set`: gives a part of a plot other blocks.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Kind, Rest};
use soulkit::command::{Before, Caller, Fault, Offers, Required};
use soulkit::message::Message;
use soulplots_core::view::Area;
use soulplots_core::work::{Component, UnusableBlocks, parse_blocks, states_of, states_with_data};

use crate::access::{self, Spot};
use crate::kind::{OnePlot, offer_blocks};
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

const COMPONENT: Choice<Component> = Choice(&[
    (&["main"], Component::Main),
    (&["floor"], Component::Floor),
    (&["air"], Component::Air),
    (&["all"], Component::All),
    (&["border"], Component::Border),
    (&["wall"], Component::Wall),
    (&["outline"], Component::Outline),
    (&["middle"], Component::Middle),
]);

/// Uses the blocks the settings forbid.
const UNSAFE: &str = "soulplots.admin.unsafe";

/// Blocks, as in `stone:50,andesite:30`. Read only when it is known who may use which.
#[derive(Debug)]
struct Blocks;

impl Kind<SoulPlots> for Blocks {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        offer_blocks(caller, offers, "##");
    }

    fn explain(&self) -> Message {
        Message::new("ground.kind.blocks")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        component: Component = Required(COMPONENT),
        blocks: String = Required(Blocks),
    }
}

pub const COMMAND: Command = Command::new(&["set", "s"], "soulplots.set", |given, call| {
    let input = Input::read(given)?;
    let (caller, component) = (call.caller(), input.component);
    let spot = access::spot(caller, input.plot)?;
    let right = access::manage(caller, spot, "soulplots.admin.command.set")?;
    access::needs(caller, &format!("soulplots.set.{component}"))?;
    is_there(access::area(&caller.own().view, spot)?, component)?;
    // Any number does, as long as the next command gets another one.
    let seed = call.own().server.now_ms().cast_unsigned();
    check(caller, &input.blocks, seed)?;
    let more = [
        ("component", component.name().to_owned()),
        ("blocks", input.blocks.clone()),
    ];
    begin::work(caller, spot, right, ("component", &more), |view, plot, by| {
        view.set_component(spot.area, plot, component, (&input.blocks, seed), by)
    })?;
    let line = Message::new("ground.set.begun").arg(look::value(component.name()));
    Ok(look::done(line.arg(begin::name(caller, spot))).into())
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("ground.set");

/// Whether the plots of an area have such a part.
pub fn is_there(area: &Area, component: Component) -> Result<(), Message> {
    let is_wall = matches!(component, Component::Border | Component::Wall);
    if is_wall && area.plots.grid().road() == 0 {
        return Err(Message::new("ground.set.no-wall"));
    }
    Ok(())
}

/// Whether the sender may use these blocks, and the server has them.
fn check(caller: Asker<'_>, text: &str, seed: u64) -> Result<(), Message> {
    let seen = caller.own();
    let tables = seen.server.tables();
    let tables = tables.ok_or_else(|| Message::new("ground.no-names"))?;
    let UnusableBlocks(from) = match parse_blocks(text, seed, &tables, None) {
        Err(wrong) => wrong,
        Ok(_) if access::may(caller, UNSAFE) => return Ok(()),
        Ok(_) => {
            let names = seen.settings.general.invalid_blocks.iter();
            let forbidden = states_of(names.map(String::as_str), &tables.states);
            let settings = &seen.settings;
            let usable = parse_blocks(text, seed, &tables, Some(&forbidden));
            // A layer of chests is what the limits per chunk are there for.
            let usable = match usable {
                Ok(_) if settings.enabled_components.chunk_processor => {
                    let with_data = states_with_data(&tables.states);
                    parse_blocks(text, seed, &tables, Some(with_data))
                }
                usable => usable,
            };
            let Err(UnusableBlocks(from)) = usable else {
                return Ok(());
            };
            let why = Message::new("ground.set.forbidden").arg(look::value(from));
            let needed = access::missing(UNSAFE);
            return Err(Message::join([why, Message::text(" "), needed]));
        }
    };
    Err(Message::new("ground.set.no-blocks").arg(look::value(from)))
}
