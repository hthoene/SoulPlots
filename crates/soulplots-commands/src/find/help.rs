//! `/plot help`: what one can do, by subject.

use soulkit::arguments;
use soulkit::command::help::{explain_to, list};
use soulkit::command::kind::{Kind, PAGE};
use soulkit::command::spec::all;
use soulkit::command::{Caller, Fault, Offers, Optional};
use soulkit::message::Message;

use crate::{
    Asker, COMMANDS, Command, PLOT, SoulPlots, admin, backup, claim, cluster, file, flag, ground, look, member, merge, road, setting,
    setup, social,
};

/// Some commands under a name.
struct Subject {
    /// Its name, and those players know from elsewhere.
    names: &'static [&'static str],
    about: &'static str,
    commands: &'static [&'static Command],
}

/// The subjects: the areas of [`COMMANDS`].
const SUBJECTS: [Subject; 14] = [
    Subject {
        names: &["claiming"],
        about: "find.help.claiming",
        commands: claim::COMMANDS,
    },
    Subject {
        names: &["finding", "teleport", "info", "basics"],
        about: "find.help.finding",
        commands: super::COMMANDS,
    },
    Subject {
        names: &["members"],
        about: "find.help.members",
        commands: member::COMMANDS,
    },
    Subject {
        names: &["settings"],
        about: "find.help.settings",
        commands: setting::COMMANDS,
    },
    Subject {
        names: &["flags"],
        about: "find.help.flags",
        commands: flag::COMMANDS,
    },
    Subject {
        names: &["blocks"],
        about: "find.help.blocks",
        commands: ground::COMMANDS,
    },
    Subject {
        names: &["backups"],
        about: "find.help.backups",
        commands: backup::COMMANDS,
    },
    Subject {
        names: &["merging"],
        about: "find.help.merging",
        commands: merge::COMMANDS,
    },
    Subject {
        names: &["social", "rating", "chat"],
        about: "find.help.social",
        commands: social::COMMANDS,
    },
    Subject {
        names: &["schematics", "schematic"],
        about: "find.help.schematics",
        commands: file::COMMANDS,
    },
    Subject {
        names: &["roads"],
        about: "find.help.roads",
        commands: road::COMMANDS,
    },
    Subject {
        names: &["areas"],
        about: "find.help.areas",
        commands: setup::COMMANDS,
    },
    Subject {
        names: &["clusters"],
        about: "find.help.clusters",
        commands: cluster::COMMANDS,
    },
    Subject {
        names: &["administration"],
        about: "find.help.administration",
        commands: admin::COMMANDS,
    },
];
const EVERYTHING: &str = "all";

/// A subject, `all`, or a command. A number alone is the page.
#[derive(Debug)]
struct OneSubject;

impl Kind<SoulPlots> for OneSubject {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_ascii_lowercase())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for subject in SUBJECTS.iter().filter(|subject| count(caller, subject) > 0) {
            offers.add(subject.names[0]);
        }
        offers.add(EVERYTHING);
    }

    fn explain(&self) -> Message {
        Message::new("find.kind.subject")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulPlots>) -> bool {
        text.parse::<usize>().is_err()
    }
}

arguments! {
    struct Input for SoulPlots {
        subject: Option<String> = Optional(OneSubject),
        page: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command = Command::new(&["help", "?"], "soulplots.use", |given, call| {
    let input = Input::read(given)?;
    let caller = call.caller();
    let Some(name) = input.subject else {
        return Ok(match input.page {
            Some(page) => everything(caller, Some(page))?,
            None => overview(caller),
        }
        .into());
    };
    if name == EVERYTHING {
        return Ok(everything(caller, input.page)?.into());
    }
    let subject = SUBJECTS.iter().find(|subject| subject.names.contains(&&*name));
    if let Some(subject) = subject {
        let title = Message::new("find.help.subject").arg(look::value(subject.names[0]));
        let again = format!("/plot help {name}");
        let commands = subject.commands.iter().copied();
        return Ok(list(title, commands, input.page, &again, caller)?.into());
    }
    let is_it = |command: &&Command| {
        command.names.contains(&&*name) && command.is_shown(|node| caller.may(node))
    };
    let command = all(COMMANDS).find(is_it).ok_or_else(|| {
        let what = Message::new("find.help.unknown").arg(look::value(&*name));
        Fault::all(call.line(), what)
    })?;
    Ok(explain_to(command, caller).into())
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("find.help");

fn everything(caller: Asker<'_>, page: Option<usize>) -> Result<Vec<Message>, Fault> {
    let title = Message::new("find.help.everything");
    list(title, all(COMMANDS), page, "/plot help all", caller)
}

/// How many of its commands the sender may use.
fn count(caller: Asker<'_>, subject: &Subject) -> usize {
    let commands = subject.commands.iter();
    let shown = commands.filter(|command| command.is_shown(|node| caller.may(node)));
    shown.count()
}

/// The subjects with commands the sender may use, to click on.
fn overview(caller: Asker<'_>) -> Vec<Message> {
    let mut lines = vec![Message::new("find.help.title").heading()];
    for subject in &SUBJECTS {
        let count = count(caller, subject);
        if count > 0 {
            let name = subject.names[0];
            let open = Message::new("find.help.open");
            let shown = look::runs(look::value(name), format!("/plot help {name}"), open);
            let line = Message::new("find.help.line").arg(shown);
            lines.push(line.arg(Message::new(subject.about)));
        }
    }
    let open = Message::new("find.help.open");
    let shown = look::runs(look::value(EVERYTHING), "/plot help all", open);
    lines.push(Message::new("find.help.line").arg(shown).arg(Message::new("find.help.all")));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_subject() {
        let subjects: usize = SUBJECTS.iter().map(|subject| subject.commands.len()).sum();
        assert_eq!(subjects, all(COMMANDS).count());
    }
}
