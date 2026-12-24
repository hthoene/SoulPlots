//! `/plot reload`: reads settings, areas and texts again.

use soulkit::command::{Caller, Outcome};
use soulkit::config::reloaded;
use soulkit::files::Problem;

use crate::{Command, PLOT, SoulPlots};

pub const COMMAND: Command = Command::new(
    &["reload", "rl"],
    "soulplots.admin.command.reload",
    |_, _| {
        Ok(Outcome::later(|caller: &dyn Caller<SoulPlots>| {
            let renewed = caller.own().server.reload();
            let texts = if renewed.problems.is_empty() {
                caller.reload_texts()
            } else {
                Vec::new()
            };
            let mut lines = reloaded(&renewed.problems, &texts);
            let more = renewed.waiting.iter().chain(&renewed.plots);
            lines.extend(more.map(Problem::message));
            Ok(lines.into())
        }))
    },
)
.within(&PLOT)
.text("admin.reload");

#[cfg(test)]
mod tests {
    use soulkit::message::{Message, Tone};

    use super::*;
    use crate::seen::Renewed;
    use crate::testing::{Town, lines};

    fn reload(renewed: Renewed) -> Vec<String> {
        let town = Town::new();
        town.renews(renewed);
        lines("/plot rl", &town.console())
    }

    #[test]
    fn it_names_mistakes_and_what_waits() {
        assert_eq!(
            reload(Renewed::default()),
            ["Settings and texts are up to date."]
        );
        let problem = |what: &str, tone| Problem::of("a.toml", Message::text(what).tone(tone));
        let told = reload(Renewed {
            problems: vec![problem("wrong", Tone::Error)],
            ..Renewed::default()
        });
        assert_eq!(
            told,
            [
                "The settings have errors, so the old ones stay in force:",
                "a.toml: wrong"
            ]
        );
        let told = reload(Renewed {
            waiting: vec![problem("later", Tone::Quiet)],
            plots: vec![problem("torn", Tone::Error)],
            ..Renewed::default()
        });
        assert_eq!(told[1..], ["a.toml: later", "a.toml: torn"]);
    }
}
