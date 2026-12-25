//! What players read when they come to another plot, and what its owners learn.

use soulkit::command::players::KnownPlayer;
use soulkit::message::{Click, Message, Tone};
use soulkit_protect_server::Follows as _;
use soulkit_protect_server::movement::Step;
use soulkit_server::sdk::{Player, Result, Uuid, services};
use soulkit_server::who;
use soulplots_core::expiry::Reason;
use soulplots_core::plot::{Lot, Plot};
use soulplots_core::profile::Personal;
use soulplots_core::settings::Settings;
use soulplots_core::view::{Area, View};
use soulplots_core::visit::{self, At, COMMENTS, Title, UNSEEN_ENTRY, UNSEEN_EXIT};

use super::{Visits, at};
use crate::nodes;

/// Decides about plots nobody uses any more.
const STAFF: &str = "soulplots.admin.command.autoclear";

impl Visits {
    /// Says everything that belongs to this step.
    pub(super) fn greet(&self, player: u128, step: &Step) {
        let (view, settings) = (self.view(), self.files.settings());
        let (from, to) = (step.from.as_ref().map(at), at(&step.to));
        let said = visit::said(&view, from, to, player, &settings.titles);
        let line = |key: &'static str, line: Option<(&Plot, &str)>| {
            let (plot, text) = line?;
            Some(
                Message::new(key)
                    .arg(name(plot))
                    .arg(filled(player, text, &settings)),
            )
        };
        // What an owner has written speaks for the plot, not for the plugin.
        let written = [
            line("arrival.farewell", said.farewell),
            line("arrival.greeting", said.greeting),
        ];
        for line in written.into_iter().flatten() {
            self.notify(player, &line, false, &settings);
        }
        let news = [
            self.comments(&view, to, player, &settings),
            self.expired(&view, to, player),
        ];
        for line in news.into_iter().flatten() {
            self.notify(player, &line, true, &settings);
        }
        if let Some(title) = said.title
            && self.rights.is_on(player, Personal::Titles)
        {
            // Whoever leaves in this moment reads nothing.
            let _ = self.show(player, title, &settings);
        }
        let news = [
            ("arrival.left", said.left, UNSEEN_EXIT),
            ("arrival.entered", said.entered, UNSEEN_ENTRY),
        ];
        for (key, plot, unseen) in news {
            if let Some((_, plot)) = plot
                && !nodes::may(player, unseen)
            {
                self.tell_owners(plot, key, player, &settings);
            }
        }
    }

    /// How many comments are new, for an owner who enters their plot.
    fn comments(&self, view: &View, to: At, player: u128, settings: &Settings) -> Option<Message> {
        if !settings.enabled_components.comment_notifier {
            return None;
        }
        let (area, plot) = plot_at(view, to)?;
        let profile = self
            .rights
            .players
            .get(player)
            .filter(|_| plot.is_owner(player))?;
        let new = profile.unread(&area.name, plot);
        let line = Message::new("arrival.comments")
            .arg(name(plot))
            .arg(value(new.to_string()));
        (new > 0 && nodes::may(player, COMMENTS)).then_some(line)
    }

    /// Asks staff about a plot nobody uses any more.
    fn expired(&self, view: &View, to: At, player: u128) -> Option<Message> {
        let here = view.here(to.world, to.block)?;
        let (area, plot) = plot_at(view, to)?;
        let reason = self.expiry.reason(view, here.area, plot.id())?;
        if !nodes::may(player, STAFF) || !self.rights.is_on(player, Personal::ClearConfirmation) {
            return None;
        }
        let key = match reason {
            Reason::Away => "arrival.expired",
            Reason::Banned => "arrival.banned",
        };
        let choice = |key: &'static str, about: &'static str, command: &str| {
            let command = format!("/plot {};{} {command}", area.name, plot.id());
            let part = Message::new(key).tone(Tone::Accent);
            part.click(Click::Suggest(command)).hover(Message::new(about))
        };
        let line = Message::new(key)
            .arg(name(plot))
            .arg(choice(
                "arrival.expired.delete",
                "arrival.expired.delete-about",
                "delete",
            ))
            .arg(choice(
                "arrival.expired.keep",
                "arrival.expired.keep-about",
                "flag set keep true",
            ))
            .arg(choice(
                "arrival.expired.later",
                "arrival.expired.later-about",
                "flag set keep 1d",
            ));
        Some(line)
    }

    fn tell_owners(&self, plot: &Plot, key: &'static str, player: u128, settings: &Settings) {
        let players = &self.kept().players;
        let Some(online) = players.get(player) else {
            return;
        };
        let line = Message::new(key).arg(value(online.name())).arg(name(plot));
        let owners = players.all().into_iter();
        for owner in owners.filter(|owner| plot.is_owner(*owner)) {
            self.notify(owner, &line, true, settings);
        }
    }

    /// In the chat, if it `is_ours` with our name in front, or above the hotbar if the settings say so.
    fn notify(&self, player: u128, line: &Message, is_ours: bool, settings: &Settings) {
        let Some(texts) = self.texts() else {
            return;
        };
        let uuid = Uuid::from_u128(player);
        let to = Player::new(uuid);
        // Fails only when the player has left.
        let _ = if settings.chat.notification_as_actionbar {
            to.action_bar(texts.text(line, Some(uuid)))
        } else if is_ours {
            to.send(texts.answer(line, Some(uuid)))
        } else {
            to.send(texts.text(line, Some(uuid)))
        };
    }

    fn show(&self, player: u128, title: Title<'_>, settings: &Settings) -> Result<()> {
        let Some(texts) = self.texts() else {
            return Ok(());
        };
        let uuid = Uuid::from_u128(player);
        let [title, subtitle] = match title {
            Title::Own(both) => [0, 1].map(|at| filled(player, &both[at], settings)),
            Title::Usual(plot) => [
                Message::new("arrival.title.name").arg(name(plot)),
                owners(plot),
            ],
        };
        let settings = &settings.titles;
        if settings.titles_as_actionbar {
            let both = Message::join([title, Message::text(" "), subtitle]);
            return Player::new(uuid).action_bar(texts.text(&both, Some(uuid)));
        }
        let [title, subtitle] = [title, subtitle].map(|part| texts.text(&part, Some(uuid)));
        let ticks = |ticks| i32::try_from(ticks).unwrap_or(i32::MAX);
        Player::new(uuid).title(
            &title,
            &subtitle,
            ticks(settings.titles_fade_in),
            ticks(settings.titles_stay),
            ticks(settings.titles_fade_out),
        )
    }
}

fn plot_at(view: &View, at: At) -> Option<(&Area, &Plot)> {
    let here = view.here(at.world, at.block)?;
    let area = view.area(here.area)?;
    let soulplots_core::set::Place::Plot(plot) = here.place else {
        return None;
    };
    Some((area, area.plots.get(plot)?))
}

fn value(text: impl Into<String>) -> Message {
    Message::text(text.into()).tone(Tone::Value)
}

/// The name of a plot, or its id.
pub(super) fn name(plot: &Plot) -> Message {
    let id = || plot.id().to_string();
    value(plot.alias().map_or_else(id, str::to_owned))
}

/// A line below the title that names each owner once.
fn owners(plot: &Plot) -> Message {
    if plot.is_of_server() {
        return Message::new("arrival.title.server");
    }
    let mut owners: Vec<u128> = plot.lots().iter().map(Lot::owner).collect();
    owners.sort_unstable();
    owners.dedup();
    let names = owners.into_iter().map(|id| {
        let name = who::name(id);
        KnownPlayer { id, name }.shown().tone(Tone::Value)
    });
    Message::new("arrival.title.owner").arg(Message::listed(names))
}

/// What a player has written, with the placeholders of other plugins filled in unless the settings
/// say otherwise.
fn filled(player: u128, text: &str, settings: &Settings) -> Message {
    let filled = || services::resolve_placeholders(Some(Uuid::from_u128(player)), text).ok();
    let is_filled = settings.enabled_components.external_placeholders && text.contains('%');
    let filled = is_filled.then(filled).flatten();
    Message::colored(filled.unwrap_or_else(|| text.to_owned()))
}
