//! `/plot takeback`: brings back plots that were put aside because another world has the name of
//! theirs now.

use soulkit::arguments;
use soulkit::command::run::Answer;
use soulkit::command::{Failure, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::view::AreaNo;

use crate::access;
use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command = Command::new(
    &["takeback"],
    "soulplots.admin.command.takeback",
    |given, call| {
        let area = Input::read(given)?.area;
        let view = &call.caller().own().view;
        let own = view.area(area).ok_or_else(access::no_area)?;
        access::is_open(own)?;
        // Its ground would come to plots that are not there any more.
        let is_beside = |name: &str| {
            let other = view.find(name).and_then(|(number, _)| view.area(number));
            other.is_some_and(|other| other.world == own.world)
        };
        let mut works = view.works().iter();
        if works.any(|(_, work)| work.places().any(|place| is_beside(&place.area))) {
            return Err(Message::new("admin.takeback.at-work").arg(&*own.world).into());
        }
        // It writes files.
        Ok(Outcome::later(move |caller| run(area, caller)))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.takeback");

fn run(area: AreaNo, caller: Asker<'_>) -> Answer<SoulPlots> {
    let done = caller.own().server.take_back(area).map_err(|error| {
        Failure::from(Message::new("admin.database.failed").arg(error.to_string()))
    })?;
    if done.is_empty() {
        return Err(Message::new("admin.takeback.nothing").into());
    }
    let mut lines = Vec::new();
    for one in done {
        let back = one.back.unwrap_or_default();
        lines.push(Message::new("admin.takeback.done").arg(&*one.area).arg(back));
        if let Some(aside) = one.aside {
            lines.push(Message::new("admin.takeback.aside").arg(aside));
        }
    }
    Ok(lines.into())
}

#[cfg(test)]
mod tests {
    use soulplots_core::store::Exchanged;

    use crate::testing::{Town, lines};

    #[test]
    fn it_says_what_is_back_and_what_went() {
        let town = Town::new();
        let console = town.console();
        assert!(lines("/plot takeback world", &console)[0].starts_with("Nothing was put aside"));
        town.takes_back(vec![Exchanged {
            area: "world".into(),
            aside: Some("world@now".to_owned()),
            back: Some("world@before".to_owned()),
        }]);
        let told = lines("/plot takeback world", &console);
        assert_eq!(told[0], "world has the plots of world@before again.");
        assert!(told[1].contains("world@now"), "{told:?}");
    }
}
