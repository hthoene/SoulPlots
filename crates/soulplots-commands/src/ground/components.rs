//! `/plot components`: offers blocks an admin has chosen for parts of a plot.

use soulkit::arguments;
use soulkit::command::kind::{Kind, Rest};
use soulkit::command::{Before, Caller, Fault, Offers, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::settings::Preset;
use soulplots_core::view::Area;
use soulplots_core::work::parse_blocks;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::pay::{self, Deal};
use crate::{Asker, Button, Command, Effect, PLOT, SoulPlots, begin, look};

/// The name of an entry.
#[derive(Debug)]
struct OnePreset;

impl Kind<SoulPlots> for OnePreset {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let presets = caller.own().server.presets();
        let offered = presets.iter().filter(|(_, preset)| is_for(caller, preset));
        offered.for_each(|(name, _)| offers.add(name));
    }

    fn explain(&self) -> Message {
        Message::new("ground.kind.preset")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        preset: Option<String> = Optional(OnePreset),
    }
}

pub const COMMAND: Command = Command::new(
    &["components"],
    "soulplots.components",
    |given, call| {
        let input = Input::read(given)?;
        let caller = call.caller();
        let seen = call.own();
        if !seen.settings.enabled_components.component_presets {
            return Err(Message::new("ground.components.off").into());
        }
        let spot = access::spot(caller, input.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.components.other")?;
        let area = access::area(&seen.view, spot)?;
        let presets = seen.server.presets();
        let Some(name) = input.preset else {
            call.player()?;
            let id = look::typed(&seen.view, spot);
            let offered = presets.iter().filter(|(_, preset)| is_for(caller, preset));
            let buttons: Vec<_> = offered
                .map(|(name, preset)| button(caller, area, &id, name, preset))
                .collect();
            if buttons.is_empty() {
                return Err(Message::new("ground.components.none").into());
            }
            let title = Message::new("ground.components.menu").arg(id);
            return Ok(Outcome::Own(Effect::Menu { title, buttons }));
        };
        let found = presets.find(&name);
        let found = found.filter(|(_, preset)| is_for(caller, preset));
        let (name, preset) = found.ok_or_else(|| {
            Message::new("ground.components.unknown").arg(look::value(&*name))
        })?;
        super::set::is_there(area, preset.component)?;
        let tables = seen.server.tables();
        let tables = tables.ok_or_else(|| Message::new("ground.no-names"))?;
        let seed = seen.server.now_ms().cast_unsigned();
        if parse_blocks(&preset.pattern, seed, &tables, None).is_err() {
            let what = Message::new("ground.components.broken");
            return Err(what.arg(look::value(name)).into());
        }
        let deal = Deal {
            from: begin::who(caller),
            to: None,
            amount: pay::fixed(caller, area, preset.cost),
            command: "components",
            area: spot.area,
            plot: Some(spot.id),
        };
        let (component, blocks) = (preset.component, preset.pattern.clone());
        pay::run(
            caller,
            deal,
            move |caller| {
                let more = [
                    ("component", component.name().to_owned()),
                    ("blocks", blocks.clone()),
                ];
                let what = ("component", &more[..]);
                begin::work(caller, spot, right, what, |view, plot, by| {
                    view.set_component(spot.area, plot, component, (&blocks, seed), by)
                })
            },
            move |caller, (), more| {
                let line = Message::new("ground.set.begun").arg(look::value(component.name()));
                let line = look::done(line.arg(begin::name(caller, spot)));
                Ok(pay::with(line.into(), more))
            },
        )
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("ground.components");

/// Whether the sender sees an entry.
fn is_for(caller: Asker<'_>, preset: &Preset) -> bool {
    preset.permission.is_empty() || access::may(caller, &preset.permission)
}

fn button(caller: Asker<'_>, area: &Area, id: &str, name: &str, preset: &Preset) -> Button {
    let shown = if preset.name.is_empty() {
        look::value(name)
    } else {
        Message::colored(preset.name.clone())
    };
    let about = preset.description.iter();
    let mut lore: Vec<_> = about.map(|line| Message::colored(line.clone())).collect();
    let price = pay::fixed(caller, area, preset.cost);
    if let Some(bank) = caller.own().server.bank().filter(|_| price > 0.0) {
        let price = look::value(bank.shown(price));
        lore.push(Message::new("ground.components.price").arg(price));
    }
    Button {
        item: preset.icon.clone(),
        name: shown,
        lore,
        line: format!("/plot {id} components {name}"),
    }
}
