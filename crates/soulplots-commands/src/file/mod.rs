//! Plots as files: schematics and downloads.

use std::sync::Arc;

use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::Message;
use soulkit::uuid;
use soulplots_core::plot::Plot;
use soulplots_core::schematic::{Losses, Name};

use crate::access::Spot;
use crate::{Asker, Command, Effect, SoulPlots, look};

pub(crate) use paste::paste;

soulkit::area! { Command: overview, save, paste, list, saveall, download }

/// The files with schematics. The plugin implements it, and tests do.
pub trait Schematics: Send + Sync {
    /// The names a moment ago, to suggest them. Never waits.
    fn known(&self) -> Arc<Vec<Name>>;

    /// The names now. Touches files, so only off the tick.
    fn all(&self) -> Result<Vec<Name>, Message>;

    /// Reads a schematic, whose ending may be missing, to see whether it can be used. Only off the
    /// tick.
    fn look_at(&self, name: &Name) -> Result<Found, Message>;
}

/// A schematic that can be used.
#[derive(Clone, Debug)]
pub struct Found {
    /// Its name with the ending.
    pub name: Name,
    /// Its blocks in x, y and z.
    pub size: [u32; 3],
    /// What does not come along.
    pub losses: Losses,
}

/// Something that becomes a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Export {
    /// A plot becomes a schematic of this name.
    Schematic(Spot, Name),
    /// A plot becomes a file to download.
    Download(Spot),
    /// A plot becomes a world of its own to download.
    World(Spot),
    /// The road west of a plot and the crossing beside it become those of its area.
    Roads(Spot),
}

/// Files to be written one after another, and what is said then.
pub struct Exports {
    /// Said at once.
    pub lines: Vec<Message>,
    /// The files.
    pub files: Vec<Export>,
    /// Makes the answer.
    pub answer: ExportAnswer,
}

/// Makes an answer from the names of the files, or why they could not be written.
pub type ExportAnswer = Box<dyn FnOnce(Vec<Result<String, Message>>) -> Vec<Message> + Send>;

impl Exports {
    /// One file, said before and after.
    pub fn one(
        line: Message,
        file: Export,
        answer: impl FnOnce(String) -> Vec<Message> + Send + 'static,
    ) -> Effect {
        Effect::Export(Self {
            lines: vec![line],
            files: vec![file],
            answer: Box::new(|files| match files.into_iter().next() {
                Some(Ok(file)) => answer(file),
                Some(Err(why)) => vec![look::error(Message::new("file.not-written").arg(why))],
                None => Vec::new(),
            }),
        })
    }
}

impl std::fmt::Debug for Exports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Exports")
            .field("lines", &self.lines)
            .field("files", &self.files)
            .finish_non_exhaustive()
    }
}

/// A schematic by its name, with or without the ending.
#[derive(Clone, Copy, Debug)]
struct OneSchematic;

impl Kind<SoulPlots> for OneSchematic {
    type Value = Name;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<Name, Fault> {
        Name::parse(text).map_err(|why| Fault::all(text, why))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for name in &*caller.own().server.schematics().known() {
            offers.add(name.text());
        }
    }

    fn explain(&self) -> Message {
        Message::new("file.kind.schematic")
    }
}

/// The name a plot's schematic gets if nobody says another.
fn own_name(caller: Asker<'_>, area: &str, plot: &Plot) -> Name {
    let owner = plot.owners().next().unwrap_or_default();
    let name = caller.player_name(owner);
    let owner = name.unwrap_or_else(|| uuid::write(owner));
    Name::of(&format!("{area}-{}-{owner}", plot.id())).written()
}

#[cfg(test)]
mod tests {
    use soulplots_core::schematic::{Losses, Name};
    use soulplots_core::work::Order;

    use super::{Export, Found};
    use crate::testing::{ANNA, BEN, Town, exports, lines};

    fn found(name: &str, size: [u32; 3], unknown: u64) -> Found {
        let name = Name::parse(name).unwrap();
        Found {
            name,
            size,
            losses: Losses {
                unknown,
                not_upgraded: 0,
            },
        }
    }

    #[test]
    fn a_plot_becomes_a_schematic_with_its_name() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let told = lines("/plot schematic save", &town.ordinary(1));
        assert_eq!(
            told,
            [
                "Plot 1;1 is being written into a schematic.",
                "Plot 1;1 is saved as world-1;1-Anna.schem."
            ]
        );
        let [Export::Schematic(_, name)] = &exports("/plot sch save", &town.anna())[..] else {
            panic!();
        };
        assert_eq!(name.text(), "world-1;1-Anna.schem");
        town.plot(2, 1, BEN);
        let told = lines("/plot 2;1 schem save", &town.ordinary(1));
        assert!(told[0].starts_with("Plot 2;1 is not yours."), "{told:?}");
        let all = exports("/plot schematic saveall world", &town.console());
        assert_eq!(all.len(), 2);
        let told = lines("/plot exportall world", &town.console());
        assert_eq!(told.last().unwrap(), "Plots saved as schematics: 2");
    }

    #[test]
    fn a_schematic_is_put_on_a_plot() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.schematics(vec![
            found("house.schem", [10, 5, 10], 0),
            found("large.schem", [30, 5, 10], 3),
        ]);
        assert_eq!(
            lines("/plot schematic paste house", &town.ordinary(1)),
            ["The schematic house.schem is being put on plot 1;1."]
        );
        let [Order::Paste { file, .. }] = &town.done()[..] else {
            panic!();
        };
        assert_eq!(&**file, "house.schem");
        assert_eq!(
            lines("/plot schematic paste large.schem", &town.anna()),
            [
                "The schematic large.schem is being put on plot 1;1.",
                "This server does not know 3 of its blocks. There is air instead."
            ]
        );
        town.done();
        town.settings(|settings| settings.schematics.paste_mismatches = false);
        assert_eq!(
            lines("/plot schematic paste large", &town.anna()),
            ["This schematic is 30 x 10 blocks wide, but the plot 10 x 10."]
        );
        assert_eq!(
            lines("/plot schematic paste barn", &town.anna()),
            ["The schematic barn cannot be used: there is no such file"]
        );
        let told = lines("/plot schematic paste ../plots", &town.anna());
        assert_eq!(told[0], "This cannot be the name of a schematic.");
        assert_eq!(town.done(), []);
        let all = lines("/plot schematic", &town.anna());
        assert_eq!(all.len(), 3, "{all:?}");
    }

    #[test]
    fn a_download_is_told_with_its_address() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let told = lines("/plot download", &town.ordinary(1));
        assert_eq!(told[1], "Plot 1;1 lies on the server as plot-1.schem.");
        town.settings(|settings| {
            settings.downloads.address = "https://example.org/p/".to_owned();
            settings.done.required_for_download = true;
        });
        let told = lines("/plot dl", &town.ordinary(1));
        assert!(told[0].starts_with("Plot 1;1 is not done yet."), "{told:?}");
        assert_eq!(exports("/plot dl schematic", &town.anna()).len(), 1);
        lines("/plot done", &town.anna());
        let told = lines("/plot dl", &town.ordinary(1));
        assert_eq!(
            told[1],
            "Plot 1;1 is ready: https://example.org/p/plot-1.schem"
        );
        let [Export::World(spot)] = &exports("/plot download world", &town.anna())[..] else {
            panic!()
        };
        assert_eq!(spot.id, soulplots_core::grid::PlotId::new(1, 1));
    }
}
