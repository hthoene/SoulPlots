//! `/plot inbox`: reads what was written about a plot.

use soulkit::arguments;
use soulkit::command::kind::{Choice, PAGE};
use soulkit::command::page::page_turned;
use soulkit::command::run::Answer;
use soulkit::command::{Before, Fault, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::plot::{Comment, Inbox, Plot};
use soulplots_core::profile::Profile;

use super::inboxes::{Deed, INBOX, name, needs};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Delete,
    Clear,
}

const WHAT: Choice<What> = Choice(&[(&["delete"], What::Delete), (&["clear"], What::Clear)]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        inbox: Option<Inbox> = Optional(INBOX),
        what: Option<What> = Optional(WHAT),
        number: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command = Command::new(&["inbox"], "soulplots.inbox", |given, call| {
    let input = Input::read(given)?;
    let caller = call.caller();
    let spot = access::spot(caller, input.plot)?;
    let (_, plot) = access::owned(access::area(&call.own().view, spot)?, spot.id)?;
    let Some(inbox) = input.inbox else {
        return overview(caller, spot, plot);
    };
    match input.what {
        None => read(caller, spot, plot, inbox, input.number),
        Some(What::Clear) => delete(caller, spot, plot, inbox, None),
        Some(What::Delete) => {
            let which = || Fault::end(Message::new("social.inbox.which"));
            let number = input.number.ok_or_else(which)?;
            delete(caller, spot, plot, inbox, Some(number))
        }
    }
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("social.inbox");

/// The comments of a box, the oldest first.
fn comments(plot: &Plot, inbox: Inbox) -> impl DoubleEndedIterator<Item = &Comment> {
    let all = plot.more().map_or(&[][..], |more| &more.comments);
    all.iter().filter(move |comment| comment.inbox == inbox)
}

/// The boxes the sender may read, with how much is in them.
fn overview(caller: Asker<'_>, spot: Spot, plot: &Plot) -> Answer<SoulPlots> {
    let id = look::typed(&caller.own().view, spot);
    let title = Message::new("social.inbox.title").arg(look::value(&*id));
    let mut lines = vec![title.heading()];
    for (names, inbox) in INBOX.0 {
        if needs(caller, plot, *inbox, Deed::Read).is_err() {
            continue;
        }
        let shown = look::runs(
            look::value(names[0]),
            format!("/plot {id} inbox {}", names[0]),
            Message::new("social.inbox.open"),
        );
        let count = comments(plot, *inbox).count();
        let new = new(caller, spot, plot, *inbox);
        lines.push(if new > 0 {
            let line = Message::new("social.inbox.line-new");
            line.arg(shown).arg(look::value(count)).arg(look::value(new))
        } else {
            let line = Message::new("social.inbox.line");
            line.arg(shown).arg(look::value(count))
        });
    }
    if lines.len() == 1 {
        return Err(Message::new("access.no-permission").into());
    }
    Ok(lines.into())
}

/// How many comments for the owner the sender has not read yet.
fn new(caller: Asker<'_>, spot: Spot, plot: &Plot, inbox: Inbox) -> usize {
    let seen = caller.own();
    let owner = begin::who(caller).filter(|player| plot.is_owner(*player));
    let profile = owner.and_then(|player| seen.server.profile(player));
    let (Some(profile), Some(area)) = (profile, seen.view.area(spot.area)) else {
        return 0;
    };
    if inbox != Inbox::Owner {
        return 0;
    }
    let until = profile.read_until(&area.name, spot.id);
    let new = comments(plot, inbox).filter(|comment| comment.at_ms > until);
    new.count()
}

/// A page, the newest first. The numbers are those `delete` takes.
fn read(
    caller: Asker<'_>,
    spot: Spot,
    plot: &Plot,
    inbox: Inbox,
    page: Option<usize>,
) -> Answer<SoulPlots> {
    needs(caller, plot, inbox, Deed::Read)?;
    let seen = caller.own();
    let mut all: Vec<_> = (1_usize..).zip(comments(plot, inbox)).collect();
    all.reverse();
    if all.is_empty() {
        return Ok(Message::new("social.inbox.empty").into());
    }
    let id = look::typed(&seen.view, spot);
    let title = Message::new("social.inbox.box").arg(look::value(name(inbox)));
    let title = title.arg(look::value(&*id));
    let again = format!("/plot {id} inbox {}", name(inbox));
    let may_delete = needs(caller, plot, inbox, Deed::Modify).is_ok();
    let turn = |page| format!("{again} {page}");
    let lines = page_turned(title, &all, page, turn, |(number, comment)| {
        let mut shown = look::value(format!("#{number}"));
        if may_delete {
            let explained = Message::new("social.inbox.delete");
            shown = look::writes(shown, format!("{again} delete {number}"), explained);
        }
        let at = seen.settings.timeformat.write(comment.at_ms);
        Message::new("social.inbox.comment")
            .arg(shown)
            .arg(look::value(&*comment.name).hover(Message::text(at)))
            .arg(Message::colored(&*comment.text))
    })?;
    // Reading the newest ones is what counts.
    if inbox == Inbox::Owner
        && page.unwrap_or(1) == 1
        && let Some(player) = begin::who(caller).filter(|player| plot.is_owner(*player))
        && let Some(area) = seen.view.area(spot.area)
    {
        let now = seen.server.now_ms();
        let read = &mut |profile: &mut Profile| profile.has_read(&area.name, spot.id, now);
        seen.server.change_profile(player, read);
    }
    Ok(Outcome::Reply(lines))
}

/// Deletes one comment, or all of a box.
fn delete(
    caller: Asker<'_>,
    spot: Spot,
    plot: &Plot,
    inbox: Inbox,
    number: Option<usize>,
) -> Answer<SoulPlots> {
    needs(caller, plot, inbox, Deed::Modify)?;
    // Somebody may have written meanwhile, so it is the comment that counts and not its number.
    let gone: Vec<_> = match number {
        None => comments(plot, inbox).cloned().collect(),
        Some(number) => {
            let comment = comments(plot, inbox).nth(number.saturating_sub(1));
            comment.cloned().into_iter().collect()
        }
    };
    if gone.is_empty() {
        return Err(Message::new(match number {
            Some(_) => "social.inbox.no-such",
            None => "social.inbox.empty",
        })
        .into());
    }
    let count = gone.len();
    caller.own().change(|view| {
        let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
        let (plot, _) = access::owned(area, spot.id)?;
        let changed = area.plots.change(plot, |plot| {
            plot.edit_more(|more| more.comments.retain(|comment| !gone.contains(comment)));
        });
        changed.map_err(|why| access::refused(&why, area))
    })?;
    let line = Message::new("social.inbox.deleted").arg(look::value(count));
    Ok(look::done(line).into())
}
