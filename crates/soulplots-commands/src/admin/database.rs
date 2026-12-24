//! `/plot database`: a readable file of all plots, a copy besides the daily ones, and whether the
//! file on the disk is right. Moving between databases, for which the original has it, does not
//! exist: there is one storage.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::run::Answer;
use soulkit::command::{Failure, Outcome, Required};
use soulkit::files::Problem;
use soulkit::message::Message;

use crate::{Asker, Command, PLOT, SoulPlots, look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Export,
    Backup,
    Check,
}

const WHAT: Choice<What> = Choice(&[
    (&["export"], What::Export),
    (&["backup"], What::Backup),
    (&["check"], What::Check),
]);

arguments! {
    struct Input for SoulPlots {
        what: What = Required(WHAT),
    }
}

pub const COMMAND: Command = Command::new(
    &["database", "convert"],
    "soulplots.database",
    |given, _| {
        let what = Input::read(given)?.what;
        // It reads or writes a whole file.
        Ok(Outcome::later(move |caller| run(what, caller)))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.database");

fn run(what: What, caller: Asker<'_>) -> Answer<SoulPlots> {
    let server = &caller.own().server;
    let failed = |error: std::io::Error| {
        Failure::from(Message::new("admin.database.failed").arg(error.to_string()))
    };
    let written = |key: &'static str, name: String| {
        look::done(Message::new(key).arg(look::value(name))).into()
    };
    match what {
        What::Export => Ok(written("admin.database.exported", server.export().map_err(failed)?)),
        What::Backup => Ok(written("admin.database.backed-up", server.back_up().map_err(failed)?)),
        What::Check => {
            let checked = server.check().map_err(failed)?;
            let (plots, copies) = (look::value(checked.plots), look::value(checked.copies));
            if checked.wrong.is_empty() {
                let line = Message::new("admin.database.right").arg(plots).arg(copies);
                return Ok(look::done(line).into());
            }
            let count = look::value(checked.wrong.len() + checked.more);
            let line = Message::new("admin.database.wrong").arg(count).arg(plots);
            let mut lines = vec![look::error(line)];
            lines.extend(checked.wrong.iter().map(Problem::message));
            if checked.more > 0 {
                lines.push(Message::new("store.more").arg(look::value(checked.more)));
            }
            Ok(lines.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use soulplots_core::store::Checked;

    use super::*;
    use crate::testing::{Town, lines};

    #[test]
    fn it_names_the_files_and_what_differs() {
        let town = Town::new();
        let console = town.console();
        assert_eq!(
            lines("/plot database export", &console),
            ["All plots are in the file exports/a.json in the folder of the plugin."]
        );
        let told = lines("/plot convert backup", &console);
        assert!(told[0].contains("copies/a.log"), "{told:?}");
        assert_eq!(
            lines("/plot database check", &console),
            ["The file holds all 5 plots as they are. 2 copies can be read."]
        );
        let problem = Problem::of("plots.log", Message::new("store.missing"));
        town.checks(Checked { plots: 5, copies: 2, wrong: vec![problem], more: 3 });
        let told = lines("/plot database check", &console);
        assert_eq!(told.len(), 3, "{told:?}");
        assert_eq!(told[1], "plots.log: this plot is not in the file");
        assert!(lines("/plot database sqlite", &console)[0].contains("export"));
    }
}
