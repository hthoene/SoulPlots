//! What the page of a plot shows.

use soulkit_api::panel::{Block, Choice, LEGACY, Mark, Noun, Shape, When};
use soulkit_server::sdk::calls::Data;
use soulplots_core::flag::{self, Flag, FlagSet, Kind, MAX_ENTRIES};
use soulplots_core::plot::{AnyFlag, MAX_MEMBERS};
use soulplots_core::view::View;

/// Every panel takes so many blocks of a page.
const MOST_BLOCKS: usize = 400;
/// So many of them are none of flags, at most.
const OTHERS: usize = 60;

/// Those that change more for a player than what is allowed at a place, or hold money or time.
const CAREFUL: FlagSet = FlagSet::of(&[
    flag::GAMEMODE,
    flag::GUEST_GAMEMODE,
    flag::FLY,
    flag::DENY_EXIT,
    flag::BLOCKED_CMDS,
    flag::PRICE,
    flag::SERVER_PLOT,
    flag::KEEP,
    flag::EXPLOSION,
    flag::BLOCK_BURN,
]);

/// The whole page.
pub fn all(view: &View) -> Vec<Block> {
    let own = Flag::all().map(AnyFlag::Own);
    let foreign = view.foreign().visible().cloned().map(AnyFlag::Foreign);
    let flags = own.chain(foreign).filter(|flag| !flag.is_internal());
    let flags: Vec<_> = flags
        .take(MOST_BLOCKS - OTHERS)
        .map(|flag| value(&flag))
        .collect();
    let names = Shape::word(flags.iter().map(|flag| Choice::new(flag.id())));
    let names = Shape::list(names, flags.len());
    // At the start panels ask before the areas are read, and one of no words is no shape.
    let areas = match view.areas().next() {
        Some(_) => Shape::word(view.areas().map(|(_, area)| Choice::new(&*area.name))),
        None => Shape::text(1, None),
    };
    let shown =
        |path: &str, title: &str, shape| Block::field(path, title, shape).mark(Mark::Locked);
    vec![
        Block::flags("flags", "Flags", Noun::new("flag", "flags"), flags),
        Block::section(
            "people",
            "People",
            [
                people("trusted", "Trusted", "May build here at any time."),
                people(
                    "added",
                    "Added",
                    "May build here while an owner is in the game.",
                ),
                people(
                    "denied",
                    "Denied",
                    "May not come here. Whoever is there is brought out.",
                ),
            ],
        ),
        Block::section(
            "about",
            "Plot",
            [
                Block::field("alias", "Name", Shape::text(1, Some(49)))
                    .help("A name of its own, one word, for /plot visit and lists.")
                    .optional()
                    .mark(Mark::Normal),
                shown(
                    "owners",
                    "Owners",
                    Shape::list(Shape::player(), MAX_MEMBERS),
                )
                .help("Without any it belongs to the server."),
                shown("area", "Area", areas),
                shown("plot", "Plot", Shape::text(1, None)),
                shown("parts", "Parts", Shape::whole(1, i64::MAX))
                    .help("From how many plots it was joined."),
                shown("merged", "Joined", Shape::yes_no()),
                shown("claimed", "Claimed", Shape::text(1, None)).help("By UTC."),
                shown("finished", "Finished", Shape::yes_no()),
                shown("home", "Home", Shape::text(1, None))
                    .help(
                        "Where one arrives, counted from the first corner. In the game /plot \
                         sethome sets it.",
                    )
                    .optional(),
                shown("busy", "Work on the ground", Shape::yes_no())
                    .help("While it goes on nothing else about the plot can be changed."),
                shown("set-flags", "Flags that are set", names),
            ],
        ),
        Block::section("works", "What can be done", super::works::buttons()),
    ]
}

fn people(path: &str, title: &str, help: &str) -> Block {
    let list = Shape::list(Shape::player().or_names(), MAX_MEMBERS);
    Block::field(path, title, list)
        .help(format!("{help} The entry n:* stands for everybody."))
        .options()
        .mark(Mark::Normal)
}

/// A flag, which is missing as long as nobody has set it.
fn value(flag: &AnyFlag) -> Block {
    let name = flag.name();
    let mut block = Block::field(format!("flags.{name}"), name, shape(flag.kind()));
    if flag.kind() == Kind::Text {
        block = block.with("kind", "long-text".to_owned());
    }
    let help = match flag {
        AnyFlag::Own(flag) => flag.help().to_owned(),
        AnyFlag::Foreign(flag) => flag.help.to_string(),
    };
    let more = match flag.kind() {
        Kind::TwoTexts => " Written \"title\" \"line below\", both in quotes.",
        Kind::Interval => " Written as seconds and how much, such as 5 2.",
        Kind::Until => {
            " true: for ever. Or a time from now on, such as 5w3h, or milliseconds since 1970."
        }
        Kind::Moment => " Milliseconds since 1970.",
        Kind::Item => " The name of the disc, such as music_disc_cat.",
        _ => "",
    };
    let grant = match flag {
        AnyFlag::Own(flag) if *flag == flag::BLOCKED_CMDS => {
            " In the WASM build only with /wasm grant soulplots commands.watch."
        }
        _ => "",
    };
    let help = format!("{help}{more}{grant}");
    let default: Option<Data> = match flag {
        AnyFlag::Own(flag) if flag.kind() == Kind::Switch => Some(flag.is_on_by_default().into()),
        AnyFlag::Own(_) => None,
        AnyFlag::Foreign(flag) => {
            let text = flag.default.as_deref().and_then(|text| flag.shown(text));
            text.map(|text| super::object::told(flag.kind, &text))
        }
    };
    if let Some(default) = default {
        block = block.default(default);
    }
    if !help.trim().is_empty() {
        block = block.help(help.trim());
    }
    let mark = match flag {
        AnyFlag::Own(flag) if CAREFUL.has(*flag) => Mark::Careful,
        AnyFlag::Own(_) => Mark::Normal,
        // What such a flag does, only its plugin knows.
        AnyFlag::Foreign(_) => Mark::Power,
    };
    block.above_title("the area").optional().mark(mark)
}

fn shape(kind: Kind) -> Shape {
    match kind {
        Kind::Switch => Shape::yes_no(),
        Kind::Whole => Shape::whole(0, u32::MAX.into()),
        Kind::Decimal => Shape::decimal(0.0, f64::MAX),
        Kind::Choice(names) => Shape::word(names.iter().map(|names| Choice::new(names[0]))),
        Kind::Text => Shape::text(1, None).markup(LEGACY),
        Kind::Blocks | Kind::Words => Shape::list(Shape::text(1, None), MAX_ENTRIES),
        Kind::TwoTexts | Kind::Item | Kind::Interval | Kind::Until | Kind::Moment => {
            Shape::checked()
        }
    }
}

/// Only for a plot that is joined, or finished, or not.
pub fn only(path: &str, is: bool) -> When {
    When::is(path, [is])
}
