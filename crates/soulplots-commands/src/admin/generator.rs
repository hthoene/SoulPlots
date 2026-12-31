//! `/plot import generator`: a world that was taken over gets the generator of the plugin.

use soulkit::arguments;
use soulkit::command::confirm::Question;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulplots_core::settings::AreaSettings;
use soulplots_core::view::AreaNo;

use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, access};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command =
    Command::new(&["import generator"], "soulplots.admin", |given, call| {
        let number = Input::read(given)?.area;
        let seen = call.own();
        let area = seen.view.area(number).ok_or_else(access::no_area)?;
        let name = Message::text(&*area.name);
        if !seen.server.makes_chunks() {
            return Err(Message::new("admin.generator.native").into());
        }
        let areas = seen.server.areas();
        let is_whole = |area: &AreaSettings| !area.is_partial() && !area.is_augmented();
        if !areas.get(&area.name).is_some_and(is_whole) {
            return Err(Message::new("admin.generator.not-whole").arg(name).into());
        }
        // Everybody is asked: it cannot be taken back.
        let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
        let sure = Message::new("admin.generator.sure").arg(name.clone());
        let about = area.name.to_string();
        call.agreement()
            .confirm(Question::new(sure, about).seconds(seconds))?;
        Ok(Outcome::later(move |caller: Asker<'_>| {
            caller.own().server.take_over(number)?;
            Ok(Message::new("admin.generator.done").arg(name).into())
        }))
    })
    .within(&PLOT)
    .text("admin.generator")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulplots_core::settings::AreaSettings;

    use crate::seen::Server;
    use crate::testing::{Town, confirmed, lines};

    #[test]
    fn a_world_gets_the_generator_after_a_question() {
        let town = Town::new();
        let line = "/plot import generator plots";
        town.add_area("plots", &AreaSettings::default()).unwrap();
        // Nobody gets past the question.
        let told = lines(line, &town.console());
        assert!(told[0].starts_with("Give world plots"), "{told:?}");
        assert_eq!(town.taken(), []);
        let told = confirmed(line, &town.console());
        assert_eq!(
            told.last().unwrap(),
            "World plots has the generator of SoulPlots now and is loaded."
        );
        assert_eq!(town.taken().len(), 1);
        // The one that is there from the beginning has no settings of its own.
        let told = lines("/plot import generator world", &town.console());
        assert!(told[0].starts_with("world is no world of plots"), "{told:?}");
    }
}
