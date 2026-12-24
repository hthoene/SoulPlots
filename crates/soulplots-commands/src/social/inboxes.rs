//! The three boxes of a plot, and who may do what with them.

use soulkit::command::kind::Choice;
use soulkit::message::Message;
use soulplots_core::plot::{Inbox, Plot};

use crate::{Asker, access, begin};

/// Reads and tidies up the boxes of other people's plots.
const OTHER: &str = "soulplots.admin.inbox.other";

/// The boxes by name.
pub const INBOX: Choice<Inbox> = Choice(&[
    (&["owner"], Inbox::Owner),
    (&["public"], Inbox::Public),
    (&["report"], Inbox::Report),
]);

/// Something done with a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Read,
    Write,
    Modify,
}

/// The name of a box.
pub const fn name(inbox: Inbox) -> &'static str {
    match inbox {
        Inbox::Owner => "owner",
        Inbox::Public => "public",
        Inbox::Report => "report",
    }
}

/// An error if the sender may not do that with a box. What is written to an owner only they read,
/// and only they tidy up the box for everybody.
pub fn needs(caller: Asker<'_>, plot: &Plot, inbox: Inbox, deed: Deed) -> Result<(), Message> {
    let verb = match deed {
        Deed::Read => "read",
        Deed::Write => "write",
        Deed::Modify => "modify",
    };
    access::needs(caller, &format!("soulplots.inbox.{verb}.{}", name(inbox)))?;
    let is_owners = match inbox {
        Inbox::Owner => deed != Deed::Write,
        Inbox::Public => deed == Deed::Modify,
        Inbox::Report => false,
    };
    let is_owner = begin::who(caller).is_some_and(|player| plot.is_owner(player));
    if is_owners && !is_owner {
        access::needs(caller, OTHER)?;
    }
    Ok(())
}
