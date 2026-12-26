//! What the buttons of a plot do: commands of `/plot`, by the person who has pressed them. Work on the
//! ground goes on after that, under the number of the request, and is over once that is on the disk.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulkit_api::panel::{Block, Choice, End, Mark, Order, Press, Pressed, Progress, Shape};
use soulkit_api::{Reason, Refused};
use soulkit_server::panel::{Asker, Did, No};
use soulkit_server::sdk::calls::Data;
use soulplots_commands::foreign::{Behalf, Standing, Stopped, standing};
use soulplots_core::view::View;
use soulplots_core::work::Ordered;

use super::blocks::only;
use super::object::{self, Place, typed};
use super::plots::Plots;
use super::{Ground, quoted};

/// The field with the player who gets a plot.
pub const NEW_OWNER: &str = "owner-new";

/// A button, and the command behind it.
pub struct Deed {
    pub id: &'static str,
    /// Its name behind `/plot`, and what always stands behind that.
    command: [&'static str; 2],
    /// The field whose value stands behind that.
    field: Option<&'static str>,
    title: &'static str,
    help: &'static str,
    mark: Mark,
    /// What is asked before, for a command that begins without a question. What asks by itself says so
    /// better.
    question: Option<&'static str>,
}

/// All of them, in the order of the page.
pub static DEEDS: [Deed; 14] = [
    Deed::new("clear", ["clear", ""], "Clear", Mark::Careful)
        .help("Puts the untouched ground back. What is built is lost; owners, members and flags stay."),
    Deed::new("merge", ["merge", ""], "Join", Mark::Careful)
        .with("merge-way")
        .help("Joins it with the plots of the same owner beside it. The road between them goes.")
        .asks("The road between the plots goes, with everything that is built on it."),
    Deed::new("unlink", ["unlink", ""], "Take apart", Mark::Careful)
        .help("Makes single plots of the parts again. What is built where the roads come back is lost."),
    Deed::new("set", ["set", ""], "Fill a part", Mark::Careful)
        .with("set-blocks")
        .help("Puts blocks into a part of the plot, such as the wall or the border.")
        .asks("What is there now is replaced and lost."),
    Deed::new("biome", ["setbiome", ""], "Set the biome", Mark::Careful)
        .with("biome-name")
        .help("Gives the whole plot another biome.")
        .asks("The whole plot gets another biome."),
    Deed::new("paste", ["schematic paste", ""], "Paste a schematic", Mark::Careful)
        .with("paste-name")
        .help("Puts a schematic of the server onto the plot.")
        .asks("What is there now is replaced and lost."),
    Deed::new("copy", ["copy", ""], "Copy", Mark::Careful)
        .with("copy-to")
        .help("Puts ground, flags and members onto a free plot, which gets the same owners.")
        .asks("The other plot is claimed, and what is built there is lost."),
    Deed::new("move", ["move", ""], "Move", Mark::Careful)
        .with("move-to")
        .help("The plot goes to another place that is free, with everything on it.")
        .asks("The plot is at the other place then, and what is built there is lost."),
    Deed::new("swap", ["swap", ""], "Swap", Mark::Careful)
        .with("swap-to")
        .help("Changes places with another plot.")
        .asks("The two plots change places, with everything on them."),
    Deed::new("finish", ["done", ""], "Mark as finished", Mark::Normal)
        .help("Says that the plot is finished, as /plot done does."),
    Deed::new("continue", ["continue", ""], "Not finished after all", Mark::Normal)
        .help("Takes the mark away again."),
    Deed::new("owner", ["setowner", ""], "Give away", Mark::Power)
        .with(NEW_OWNER)
        .help("Gives the whole plot to another player."),
    Deed::new("disown", ["setowner", "none"], "Take the owners away", Mark::Power)
        .help("Nobody owns the plot any more, and anybody can claim it. What is built stays."),
    Deed::new("delete", ["delete", ""], "Delete", Mark::Careful)
        .help(
            "Takes the plot away from its owners and puts the untouched ground back. Everything about it \
             is lost, and anybody can claim it.",
        ),
];

impl Deed {
    const fn new(
        id: &'static str,
        command: [&'static str; 2],
        title: &'static str,
        mark: Mark,
    ) -> Self {
        Self {
            id,
            command,
            field: None,
            title,
            help: "",
            mark,
            question: None,
        }
    }

    const fn with(mut self, field: &'static str) -> Self {
        self.field = Some(field);
        self
    }

    const fn help(mut self, help: &'static str) -> Self {
        self.help = help;
        self
    }

    const fn asks(mut self, question: &'static str) -> Self {
        self.question = Some(question);
        self
    }

    fn button(&self) -> Block {
        let button = Block::button(self.id, self.title).help(self.help);
        let button = button.mark(self.mark.clone());
        let button = if self.always_asks() {
            button.with("asks", true)
        } else {
            button
        };
        match self.id {
            "unlink" => button.when(only("merged", true)),
            "finish" => button.when(only("finished", false)),
            "continue" => button.when(only("finished", true)),
            _ => button,
        }
    }

    /// Whether nothing is ever done before a question: its own, or that of the command, which nobody
    /// is spared who asks through a page.
    fn always_asks(&self) -> bool {
        !matches!(self.id, "finish" | "continue")
    }

    /// What stands behind the command.
    fn behind(&self, values: &BTreeMap<String, Data>) -> Result<String, Refused> {
        let value = |path: &str| values.get(path).map(typed).unwrap_or_default();
        let mut words = vec![self.command[1].to_owned()];
        if self.id == "set" {
            words.push(value("set-part"));
        }
        words.extend(self.field.map(value));
        let line = words.join(" ").trim().to_owned();
        if line.contains(char::is_control) {
            let text = "it has to be one line";
            return Err(Refused::new(Reason::Invalid, text));
        }
        Ok(line)
    }
}

/// The buttons, with what is typed before.
pub fn buttons(view: &View) -> Vec<Block> {
    let fields = |deed: &Deed| {
        let field = |title: &str, shape| {
            let field = Block::field(deed.field.unwrap_or_default(), title, shape);
            field.mark(Mark::Normal)
        };
        let goal = || {
            let several = view.areas().nth(1).is_some();
            field("Where to", Shape::text(1, Some(100))).help(if several {
                "The id of the other plot, such as 3;4, with its area in front if that is another \
                 one: plots;3;4."
            } else {
                "The id of the other plot, such as 3;4."
            })
        };
        let words = |words: &[(&str, &str)]| {
            Shape::word(
                words
                    .iter()
                    .map(|(word, title)| Choice::new(*word).title(*title)),
            )
        };
        match deed.id {
            "merge" => vec![field(
                "Which way",
                words(&[
                    ("north", "To the north"),
                    ("east", "To the east"),
                    ("south", "To the south"),
                    ("west", "To the west"),
                    ("all", "All around"),
                ]),
            )],
            "set" => vec![
                Block::field(
                    "set-part",
                    "Part",
                    words(&[
                        ("floor", "Floor"),
                        ("main", "Below the floor"),
                        ("air", "Above the floor"),
                        ("all", "Everything"),
                        ("border", "Border"),
                        ("wall", "Wall"),
                        ("outline", "Outline"),
                        ("middle", "Middle"),
                    ]),
                )
                .mark(Mark::Normal),
                field("Blocks", Shape::text(1, Some(500)))
                    .help("Such as stone, or 70%stone,30%dirt."),
            ],
            "biome" => vec![
                field("Biome", Shape::id(Some("worldgen/biome"))).help("Such as minecraft:plains."),
            ],
            "paste" => vec![
                field("Schematic", Shape::text(1, Some(200)))
                    .help("Its name, as /plot schematic list shows it."),
            ],
            "copy" | "move" | "swap" => vec![goal()],
            "owner" => vec![field("Player", Shape::player().or_names()).options()],
            _ => Vec::new(),
        }
    };
    let button = |deed: &Deed| {
        let fields = fields(deed);
        if fields.is_empty() {
            deed.button()
        } else {
            deed.button().with("blocks", fields)
        }
    };
    DEEDS.iter().map(button).collect()
}

/// The number of a request as the plots note it, which is one of 128 bits. The same for ever, since
/// the file has it.
pub fn number(id: &str) -> u128 {
    // FNV-1a.
    let step = |sum: u128, letter: u8| {
        (sum ^ u128::from(letter)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
    };
    let start = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    id.bytes().fold(start, step)
}

fn order(plugin: &str, id: &str) -> Ordered {
    Ordered {
        id: number(id),
        plugin: plugin.into(),
    }
}

impl<G: Ground> Plots<G> {
    /// Does what a button says, or asks before.
    pub fn press(&self, deed: &Deed, press: &Press, who: &Asker) -> Result<Did, No> {
        let person = self.person(who)?;
        let name = press.object.as_deref().unwrap_or_default();
        let missing = || Refused::not_found(&format!("plot {name}"));
        let view = self.ground.view();
        let (spot, place) = object::find(&view, name).ok_or_else(missing)?;
        let behind = deed.behind(&press.values)?;
        if let Some(question) = deed.question.filter(|_| !press.asked) {
            return Err(No::Ask(format!("{} {question}", self.whose(&place))));
        }
        let open = self.ground.open_orders(&view, &who.plugin);
        let most = self.ground.most_orders();
        if open >= most {
            let text = format!("{open} works are open, at most {most} may be");
            return Err(Refused::new(Reason::Limit, text).into());
        }
        let order = Arc::new(order(&who.plugin, &press.id));
        let typed = quoted(&view, spot)?;
        let said = self.ground.with(&who.plugin, |caller| {
            let own = Behalf::person(caller, &who.plugin.as_str().into(), person);
            let own = own.ordering(Arc::clone(&order));
            own.run([&typed, deed.command[0], &behind], press.asked)
        });
        let said = said.map_err(|why| match why {
            Stopped::Ask(what) => {
                No::Ask(format!("{} {}", self.whose(&place), self.ground.say(&what)))
            }
            Stopped::Refused(why) => self.refused(&why).into(),
        })?;
        let lines: Vec<_> = said
            .lines
            .iter()
            .map(|line| self.ground.say(line))
            .collect();
        self.ground.follow_up(person, said);
        if standing(&self.ground.view(), &order).is_some() {
            return Ok(Did::Begun);
        }
        Ok(Pressed::text(lines.join(" ")).into())
    }

    /// Which plot it is, for a question.
    fn whose(&self, place: &Place<'_>) -> String {
        let owners = place.plot.owners();
        let owners: Vec<_> = owners
            .map(|owner| {
                self.ground
                    .name(owner)
                    .unwrap_or_else(|| object::uuid(owner))
            })
            .collect();
        let owners = if owners.is_empty() {
            "the server".to_owned()
        } else {
            owners.join(", ")
        };
        let (id, area) = (place.plot.id(), &place.area.name);
        format!("The plot {id} in {area} belongs to {owners}.")
    }

    /// How far the work of a request is; `None` if it has never begun any, or that is long ago. None of
    /// it can be stopped: that would leave a plot half done.
    pub fn far(&self, plugin: &str, asked: &Order) -> Option<Progress> {
        let order = order(plugin, &asked.id);
        let goes_on = |text: String| Some(Progress::going_on().text(text).can_stop(false));
        // First: what is on the disk in it counts in the newer one as well.
        let written = self.ground.written();
        let is_read = self.ground.is_read();
        let Some(standing_now) = standing(&self.ground.view(), &order) else {
            // Whoever asks right after a crash would take the work for lost.
            if is_read {
                return None;
            }
            return goes_on("the plots are not read yet".to_owned());
        };
        let ended = match standing_now {
            Standing::Open(work) => {
                return goes_on(self.ground.stage(work));
            }
            Standing::Ended(ended) => ended,
        };
        if !matches!(standing(&written.view, &order), Some(Standing::Ended(_))) {
            let text = match written.problem {
                Some(why) => format!("done, but it cannot be written to the disk yet: {why}"),
                None => "done, and will be on the disk in a moment".to_owned(),
            };
            return goes_on(text);
        }
        let (id, area) = (ended.plot, &ended.area);
        if let Some(why) = &ended.problem {
            return Some(Progress::over(End::Failed, None).text(why.to_string()));
        }
        let text = format!("Done: {} of the plot {id} in {area}.", ended.work);
        Some(Progress::over(End::Done, None).text(text))
    }
}
