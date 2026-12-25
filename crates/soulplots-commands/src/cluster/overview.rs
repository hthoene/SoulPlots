//! `/plot cluster`: which commands for clusters there are.

use soulkit::message::Message;

use crate::{Command, PLOT, access, look};

/// Each with what stands behind it, if it cannot be run alone.
const ALL: [(&str, bool, &str); 11] = [
    ("list", true, "cluster.list.help"),
    ("info", true, "cluster.info.help"),
    ("create", false, "cluster.create.help"),
    ("delete", false, "cluster.delete.help"),
    ("resize", false, "cluster.resize.help"),
    ("invite", false, "cluster.invite.help"),
    ("kick", false, "cluster.kick.help"),
    ("leave", false, "cluster.leave.help"),
    ("helpers", false, "cluster.helpers.help"),
    ("tp", false, "cluster.tp.help"),
    ("sethome", false, "cluster.sethome.help"),
];

pub const COMMAND: Command = Command::new(
    &["cluster", "clusters"],
    "soulplots.cluster",
    |_, call| {
        let may = |name: &str| access::may(call.caller(), &format!("soulplots.cluster.{name}"));
        let shown = ALL.iter().filter(|(name, ..)| may(name));
        let commands = shown.map(|&(name, runs, about)| {
            let typed = format!("/plot cluster {name}");
            let (part, about) = (Message::from(typed.clone()), Message::new(about));
            if runs {
                look::runs(part, typed, about)
            } else {
                // The space behind it, so that an answer can be typed at once.
                look::writes(part, format!("{typed} "), about)
            }
        });
        Ok(Message::new("cluster.overview.commands")
            .arg(Message::listed(commands))
            .into())
    },
)
.within(&PLOT)
.text("cluster.overview");
