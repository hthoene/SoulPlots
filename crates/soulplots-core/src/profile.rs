//! What SoulPlots keeps for each player, whether they are in the game or not.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use soulkit::records::Record;

use crate::grid::PlotId;
use crate::plot::{Inbox, Plot};

/// How many plots are remembered whose comments somebody has read. The one read longest ago goes.
const MAX_READ: usize = 200;

/// The data of a player. Only what differs from the default is written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// How many plots they may still claim beyond their limit.
    #[serde(skip_serializing_if = "is_zero")]
    pub grants: u32,
    /// The switches that are not as they come, by name. Unknown ones stay.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    switches: BTreeMap<String, bool>,
    /// Up to when they have read the comments for the owner, by area and plot.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    read: BTreeMap<String, i64>,
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde calls it this way")]
const fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// Something players turn on and off for themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Personal {
    /// What they write goes only to players in the same plot.
    Chat,
    /// They read what is written in all plots.
    ChatSpy,
    /// They are asked before their plot runs out.
    ClearConfirmation,
    /// Plots change their time and weather.
    Time,
    /// They see a title when they enter a plot.
    Titles,
    /// They edit with `SoulEdit` wherever they may build by hand.
    WorldEdit,
}

impl Personal {
    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::Chat,
        Self::ChatSpy,
        Self::ClearConfirmation,
        Self::Time,
        Self::Titles,
        Self::WorldEdit,
    ];

    /// Its name in commands and files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::ChatSpy => "chatspy",
            Self::ClearConfirmation => "clear-confirmation",
            Self::Time => "time",
            Self::Titles => "titles",
            Self::WorldEdit => "worldedit",
        }
    }

    /// Whether it is on for somebody who has never touched it.
    pub const fn is_on_by_itself(self) -> bool {
        matches!(self, Self::ClearConfirmation | Self::Time | Self::Titles)
    }
}

impl Profile {
    /// Whether something is on.
    pub fn is_on(&self, switch: Personal) -> bool {
        let own = self.switches.get(switch.name()).copied();
        own.unwrap_or(switch.is_on_by_itself())
    }

    /// Turns something over and answers whether it is on now.
    pub fn toggle(&mut self, switch: Personal) -> bool {
        let is_on = !self.is_on(switch);
        if is_on == switch.is_on_by_itself() {
            self.switches.remove(switch.name());
        } else {
            self.switches.insert(switch.name().to_owned(), is_on);
        }
        is_on
    }

    /// Adds what another plugin has kept of them; what they have turned over here stays. Doing it
    /// twice changes nothing more.
    pub fn take_over(&mut self, old: &Self) {
        self.grants = self.grants.max(old.grants);
        for (switch, is_on) in &old.switches {
            self.switches.entry(switch.clone()).or_insert(*is_on);
        }
    }

    /// Uses up grants; `false` if there are fewer, then none is.
    pub const fn take(&mut self, grants: u32) -> bool {
        let left = self.grants.checked_sub(grants);
        if let Some(left) = left {
            self.grants = left;
        }
        left.is_some()
    }

    /// Up to when they have read the comments for the owner of a plot, in milliseconds since 1970.
    pub fn read_until(&self, area: &str, plot: PlotId) -> i64 {
        let read = self.read.get(&key(area, plot));
        read.copied().unwrap_or(i64::MIN)
    }

    /// How many comments for the owner of a plot they have not read yet.
    pub fn unread(&self, area: &str, plot: &Plot) -> usize {
        let comments = plot.more().map_or(&[][..], |more| &more.comments);
        let mut own = comments.iter().filter(|one| one.inbox == Inbox::Owner);
        // Nothing is looked up for the many plots without any.
        let Some(first) = own.next() else {
            return 0;
        };
        let until = self.read_until(area, plot.id());
        let new = std::iter::once(first).chain(own);
        new.filter(|comment| comment.at_ms > until).count()
    }

    /// They have just read them.
    pub fn has_read(&mut self, area: &str, plot: PlotId, now_ms: i64) {
        self.read.insert(key(area, plot), now_ms);
        while self.read.len() > MAX_READ {
            let oldest = self.read.iter().min_by_key(|(_, at)| **at);
            let Some(oldest) = oldest.map(|(plot, _)| plot.clone()) else {
                return;
            };
            self.read.remove(&oldest);
        }
    }
}

fn key(area: &str, plot: PlotId) -> String {
    format!("{area};{plot}")
}

impl Record for Profile {
    fn read(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }

    fn write(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_differs_is_written() {
        let mut profile = Profile::default();
        assert_eq!(profile.write().unwrap(), "{}");
        assert!(profile.toggle(Personal::Chat) && !profile.toggle(Personal::Titles));
        profile.grants = 2;
        assert!(!profile.take(3) && profile.take(1));
        profile.has_read("w:one", PlotId::new(-1, 2), 5);
        let json = profile.write().unwrap();
        assert_eq!(
            json,
            r#"{"grants":1,"switches":{"chat":true,"titles":false},"read":{"w:one;-1;2":5}}"#
        );
        let mut read = Profile::read(&json).unwrap();
        assert_eq!(read, profile);
        assert_eq!(read.read_until("w:one", PlotId::new(-1, 2)), 5);
        assert!(!read.toggle(Personal::Chat) && read.toggle(Personal::Titles) && read.take(1));
        assert!(!read.write().unwrap().contains("switches"));
    }

    #[test]
    fn the_plot_read_longest_ago_is_forgotten() {
        let mut profile = Profile::default();
        for x in 0..=200 {
            profile.has_read("w", PlotId::new(x, 0), i64::from(x));
        }
        assert_eq!(profile.read_until("w", PlotId::new(0, 0)), i64::MIN);
        assert_eq!(profile.read_until("w", PlotId::new(1, 0)), 1);
        assert_eq!(profile.read.len(), MAX_READ);
    }
}
