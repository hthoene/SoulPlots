//! Asks SoulPlots for plots and flags from another plugin, claims plots, changes them and adds flags.
//!
//! ```no_run
//! use soulplots_api::sdk::{BlockPos, prelude::*};
//! use soulplots_api::{ASK, Change, Claim, Fault, Size, change, claim, plot_at};
//!
//! struct Shops;
//!
//! impl Plugin for Shops {
//!     fn load(load: &mut Load<Self>) -> Result<Self> {
//!         // Works without SoulPlots as well: then nobody asks.
//!         ASK.listen(load, |_, _, asked| {
//!             if asked.what == "delete" && asked.plot.as_deref() == Some("1;1") {
//!                 // The market stays.
//!                 asked.cancel();
//!             }
//!             Ok(())
//!         })?;
//!         Ok(Self)
//!     }
//! }
//!
//! /// A plot for a new shop, where the usual limit and price count, and its keeper may be hit.
//! fn open_shop(ctx: &Ctx<'_>, player: Uuid) -> Result<String, Fault> {
//!     let got = claim(ctx, Claim::next(player, "plots", Size { x: 1, z: 1 }))?;
//!     if !got.paying {
//!         change(ctx, Change::of("plots", &*got.plot).flag("pvp", "true"))?;
//!     }
//!     Ok(got.plot)
//! }
//!
//! /// Whether a block lies on the plot of somebody. Without SoulPlots it does not.
//! fn is_owned(ctx: &Ctx<'_>, at: BlockPos) -> Result<bool, Fault> {
//!     match plot_at(ctx, "minecraft:plots", at) {
//!         Ok(place) => Ok(place.is_some_and(|place| place.owned)),
//!         Err(Fault::Missing(_)) => Ok(false),
//!         Err(fault) => Err(fault),
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! | | |
//! |---|---|
//! | [`plot_at`], [`PLOTS_AT`] | which plot a block belongs to, or each of many |
//! | [`flag_at`], [`flag_of`], [`FLAGS_AT`] | what flags come to at a block or on a plot |
//! | [`Flag`], [`add_flags`] | flags of your own, which players set like all others, or which only keep something for you |
//! | [`areas`] | the areas |
//! | [`plot()`], [`plots`], [`List`] | plots with everything they have |
//! | [`limit`] | how many plots a player has and may have |
//! | [`change()`], [`Change`] | flags, people, name, home and owner of a plot |
//! | [`Change::expect`], [`Refused::conflicts`] | changing only what is still as you have seen it |
//! | [`ARE_SAVED`], [`SAVED`] | whether a change is on the disk |
//! | [`claim`], [`Claim`] | a plot for a player |
//! | [`Work`], [`progress`], [`WORKS`] | orders that change the ground: clear, delete, merge, paste… |
//! | [`ASK`], [`PLOT`], [`CLUSTER`], [`GROUND`], [`CROSSED`] | events |
//! | [`SOULPLOTS`] | calls the functions, and says whether SoulPlots is there |
//!
//! **Whether a player may build, use, hit or enter** asks [`sdk::services::may`], for whole boxes
//! `may_area`: whichever protection plugins there are answer it.
//!
//! **When a call goes wrong,** the [`Fault`] says how: [`Missing`](Fault::Missing) without SoulPlots,
//! [`Refused`](Fault::Refused) with the reason if the matter does not allow it, and
//! [`Failed`](Fault::Failed) for a mistake in the call. Nothing has changed in any of these cases,
//! unless the error [is unclear](Fault::is_unclear): then [`plot()`] says who owns the plot. The same
//! change can be made again without harm.
//!
//! **A handler of [`ASK`]** can ask SoulPlots about the plot, but not change anything: SoulPlots is
//! in the middle of a change. If SoulPlots is the WASM build, its questions fail there as well, with
//! `Busy`.
//!
//! **A WASM plugin** needs the consent of the operator for everything but [`PLOTS_AT`] and
//! [`FLAGS_AT`]: `/wasm grant <plugin> plugins.call.soulplots`.
//!
//! The crate has no logic: SoulPlots uses the same descriptions. `docs/api.md` in its repository is
//! made from them, for authors who use another language.

#![forbid(unsafe_code)]

mod change;
mod events;
mod flag;
mod here;
mod plot;
mod work;

use soulkit_api::Api;

pub use change::{
    ARE_SAVED, CHANGE, CLAIM, Change, Changed, Claim, Claimed, Kept, MOST_SEEN, Seen, Size, Unsure,
    change, claim,
};
pub use events::{
    ASK, Arrival, Asked, CLUSTER, CROSSED, ClusterChanged, Crossing, GROUND, PLOT, PlotChanged,
    SAVED, Saved, Spot, Way, What, Worked,
};
pub use flag::{Blocks, FLAGS_VERSION, Flag, FlagKind, FlagValue, NewFlag, NewFlags, add_flags};
pub use here::{
    At, FLAGS_AT, Flags, MOST_PLACES, On, PLOTS_AT, Place, Places, Values, flag_at, flag_of,
    plot_at,
};
pub use plot::{
    AREAS, Area, Areas, GET, Ground, Heights, Home, Kind, LIMIT, LIST, Limit, Limited, List, Part,
    Plot, Which, Who, areas, limit, plot, plots,
};
pub use soulkit_api::{
    By, Conflict, Fault, Outcome, Page, Reason, Refused, Stored, Taken, Version, Versions, Wrong,
    sdk, world_id,
};
pub use work::{
    Component, DONE, Deed, Done, End, Goal, Order, PROGRESS, Progress, Side, State, WORK, WORKS,
    Work, progress,
};

/// The version of the interface, not that of the plugin.
pub const VERSION: (u32, u32) = (1, 2);

/// The functions of SoulPlots.
pub static SOULPLOTS: Api = Api::new("soulplots", VERSION);

#[cfg(test)]
mod tests {
    use soulkit::testing::Reference;
    use soulkit_api::extension::describe;
    use soulkit_api::sdk::calls::Data;
    use soulkit_api::sdk::{Uuid, data};
    use soulkit_api::testing::Interface as _;
    use soulkit_api::{Unknown, Value};

    use super::*;

    const ABOUT: &str = "\
What other plugins can do with SoulPlots, for authors in any language. Plugins in Rust use the crate \
`soulplots-api`, whose documentation has an example; `examples/market` is a whole plugin. What works \
without these functions, such as asking whether a player may build, is in \
[SoulPlots for other plugins](for-developers.md).

Version 1.2. A plugin calls the functions of the interface `soulplots` as Soulshale's guide for calls \
between plugins describes it.

- **A plot is named by `area` and `plot`,** its id such as `3;-2`. Any part of a merged plot stands for \
  the whole, and answers name the lowest one.
- **Everything answers at once,** from any thread, and what was changed is seen by the next call. Two \
  things end later: a claim that costs money, which says so with `paying`, and [works](#works) on the \
  ground.
- **A refusal** is an answer with the fields `refused` (a word), `text` (one sentence for a log) and \
  sometimes more. Nothing has changed then. `not-found`: there is no such area, plot or flag, or nobody \
  owns the plot that is to be changed. `not-loaded`: the world is not loaded. `closed`: the plots of \
  the area are not read yet or have a mistake. `limit`: more than allowed. `offline`: the player is not \
  in the game. `off`: the operator does not want it. For changes also `refused-by-plugin`: a handler of \
  `soulplots:ask` has cancelled it; `exists`: the plot has an owner, or another plot has the name; \
  `unreadable`: a value cannot be read; `busy`: work is running on the plot; `changed`: somebody else \
  was faster, try again; `no-money`; `not-invited`: the plot lies in a closed cluster; `no-room`: no \
  plot is free; `not-ready`: the server is still reading its blocks; `unfit`: it is not possible there; \
  `failed`: something went wrong on the server; `conflict`: see \
  [Changing only what you have seen](#changing-only-what-you-have-seen). If one field of a change is to \
  blame, `field` names it, such as `flags.pvp`.
- **Unknown fields and wrong values** are mistakes in the calling plugin: the call fails, and its text \
  names the field.
- **An answer has at most about 512 KiB.** `plots.list` has parts anyway.
- **A WASM plugin** needs the consent of the operator for the restricted functions: \
  `/wasm grant <plugin> plugins.call.soulplots`.
- **A handler of `soulplots:ask`** can call the functions that change nothing, to look at the plot in \
  question. Those that change something answer `BUSY` there, because SoulPlots is in the middle of a \
  change. **If SoulPlots is the WASM build, all of them answer `BUSY` in such a handler:** the sandbox \
  lets nobody in a second time. Use what the event says, or what was asked before.";

    const SEEING: &str = "\
Two plugins, or two people who use one, can change the same plot. So that none of them overwrites the \
other unnoticed, say what you have seen:

1. `plot.get` or `plots.list` with `versions: true` gives each value a version: \
   `\"versions\": { \"owners\": \"…\", \"flags\": \"…\", \"flags.pvp\": \"…\" }`.
2. `plot.change` takes them back in `expects`, for the values that matter to you: \
   `{ \"area\": \"plots\", \"plot\": \"3;-2\", \"flags\": { \"pvp\": \"true\" }, \"expects\": { \"flags.pvp\": \"…\" } }`. \
   Somebody else may have changed another flag of the plot meanwhile: that is no conflict.
3. With `versions: true` the answer has the new versions in `plots`, which holds the one plot. Keep them \
   for the next change, and for `plots.saved`.

- **Names of values:** `owners`, `trusted`, `added`, `denied`, `alias`, `home`, `flags` for all flags \
  together as `plot.get` tells them, and `flags.<name>` for a single one, also for a hidden one.
- **Versions are only compared.** They are made of the content, so they stay the same after a restart, and \
  a value that was changed and changed back has the version it had. `none` is the version of what is not \
  there: a flag that is not set, or every value of a plot nobody owns.
- **Putting somebody into one list** takes them out of the others, and a new owner leaves all three. \
  Expect the lists that matter to you.
- **They are compared right before the change,** and before `soulplots:ask` asks anybody.
- **The refusal `conflict`** has a list `conflicts`, with `field`, `value` (missing if there is none, or \
  if it is too long to be told), `version` and `by` for each value that is another one. `by` says who has \
  changed it last, if that is known: `kind` is `plugin`, `player` or `console`, and `id` the plugin or the \
  UUID of the player. What SoulPlots does by itself, such as giving up plots nobody uses, is told as the \
  plugin `soulplots`. `left-out` says how many more there are if they are too many for an answer.

A change counts at once, and the file follows half a second later. `plots.saved` says of the versions a \
change has answered whether they are on the disk: `saved`, `waiting`, `failed` or `different`. The event \
`soulplots:saved` tells when it is worth asking. After `failed` SoulPlots goes on trying. If SoulPlots was \
loaded anew or the server has crashed, ask again with the same versions: `different` means that the \
change is lost, or that somebody has changed the value since. Flags of plugins that are not on the server \
at that moment do not count for `flags`, so ask for single ones.";

    const WORKS_ABOUT: &str = "\
What changes the ground takes longer than a call. It is an **order**: the call answers at once, and the \
event `soulplots:done` tells the end.

- **The plugin that orders makes up the id,** a random UUID, and notes it if the end matters to it. The \
  same id again begins nothing: the answer has `end` if the order is over, otherwise the event follows. \
  So whoever does not know whether a call has arrived makes it once more.
- **The server may stop or crash at any time.** The work goes on after the start, nothing is there \
  twice and nothing is lost, and the end is told once. A plugin that was not there when it was told asks \
  `work.get` at its own start. If that answers `not-found`, the crash came before the order was on the \
  disk, within about a second, and nothing has changed: order it once more with the same id.
- **How many orders of a plugin can be open** says `api.max-open-orders`; one more is refused with \
  `limit`.";

    const ADDING: &str = "\
A plugin adds flags by offering a small interface itself: `<its id>:soulplots`, version 1.0, with the one \
function below. SoulPlots finds it, whichever of the two starts first and whichever is loaded anew, and \
asks once each time. In Rust `add_flags` does that.

- **They are flags like all others:** `/plot flag` with suggestions, `/plot info`, the permissions \
  `soulplots.set.flag.<flag>`, defaults of an area in `worlds.toml`, `soulplots:plot` and \
  `%soulplots_currentplot_flag_<flag>%`.
- **SoulPlots does nothing with them.** Ask with `flags.at` when it matters.
- **`hidden` flags** only keep something for your plugin. `plot.change` sets them and `flags.at` reads \
  them; they go with the plot when somebody gives it up.
- **All values of such flags of a plot** together have at most 32 KiB. More is refused.
- **What is wrong with a flag** is a line on the console, and the others count all the same: a name that \
  is none, is one of SoulPlots' own or belongs to another plugin with another kind; a kind there is \
  not; a default that does not fit.
- **Two plugins with the same flag** share it if the kind is the same. Default and help are those of \
  whoever came first.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds and yours has \
  the grant `plugins.call.soulplots`, SoulPlots needs one in return: \
  `/wasm grant soulplots plugins.call.<plugin>`, and then `/plot reload`.";

    const EVENTS: &str = "\
Each of these events but `soulplots:saved` has two names, and a plugin listens to one of them. `soulplots:ask-fields`, \
`soulplots:plot-fields`, `soulplots:cluster-fields`, `soulplots:ground-fields` and \
`soulplots:crossed-fields` have the fields below, for every language. `soulplots:ask`, `soulplots:plot`, \
`soulplots:cluster`, `soulplots:ground` and `soulplots:crossed` say the same as lines of `key=value`; \
[SoulPlots for other plugins](for-developers.md#events) describes them. The crate `soulplots-api` reads \
the lines and hands over the same fields.

- **Only SoulPlots can publish them.** A plugin can still fire an event with such a name, so look at \
  the source the server names, or subscribe with the flag `GENUINE`. The crate `soulplots-api` does it, \
  and so does the library for Java.
- **SoulPlots prepares them only while somebody listens.**
- **Who listens to the lines comes first.** If one of them cancels `soulplots:ask`, it is decided, and \
  those who listen to the fields do not hear of it.
- **`by` is the id of the plugin** whose call has caused it. A plugin hears of its own changes, too, but \
  is not asked about them.
- **The interface has the names with fields since 1.1, and `soulplots:saved` since 1.2.** An older SoulPlots never tells them.";

    const AGENTS: &str = "\
The interface `soulplots:tools` has functions for AI agents, by the agreement `tools.md` of SoulKit: a \
plugin that lets agents onto the server finds them there with their descriptions and schemas. They do \
what the functions above do.

- **Only reading:** `areas`, `plot`, `plots` and `flags`. `plot` and `plots` name people, so they refuse \
  with `not-allowed` if no agent is named in `_by.agent`.
- **Changing:** `claim`, `change` and `merge`. **What destroys something** is of the class `danger`: \
  `clear`, `delete` and `unlink`. Without `_by.confirmed` they answer with a question for a person, and with `_by.preview` with the same as `text`.
- **`clear`, `delete`, `merge` and `unlink` are orders.** They count for `api.max-open-orders`, go on after \
  a restart, and cannot be stopped. `soulplots:done` tells their end, too.
- **For a player** (`_by.player`) the command itself runs with their permissions, limits and prices. \
  Permissions that begin with `soulplots.admin` or end with `.bypass` do not count, nor those for the \
  plots of others; with `op-permissions = true` an operator is refused altogether. A change of several \
  things is one command after the other: `failed` says what was refused.
- **Within an area** (`_by.area`) a plot is changed only if it lies in there with the roads around it, for \
  works from the lowest to the highest block. `claim` and `merge` do not know this bound, and only \
  `change` knows that of `_by.blocks`.";

    #[test]
    fn the_reference_is_up_to_date() {
        let mut page = Reference::plain("The interface of SoulPlots", ABOUT);
        page.section("Questions about a place", "");
        page.function(&PLOTS_AT);
        page.function(&FLAGS_AT);
        page.section("Areas and plots", "");
        page.function(&AREAS);
        page.function(&GET);
        page.function(&LIST);
        page.function(&LIMIT);
        page.section("Changes", "");
        page.function(&CHANGE);
        page.function(&CLAIM);
        page.section("Changing only what you have seen", SEEING);
        page.function(&ARE_SAVED);
        page.section("Works", WORKS_ABOUT);
        page.function(&WORK);
        page.function(&PROGRESS);
        page.event(&DONE);
        page.section("Flags of your own", ADDING);
        page.function(&describe::<NewFlags>());
        page.section("Other events", EVENTS);
        page.event(&ASK);
        page.event(&PLOT);
        page.event(&CLUSTER);
        page.event(&GROUND);
        page.event(&CROSSED);
        page.event(&SAVED);
        page.section("For AI agents", AGENTS);
        page.check(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/api.md"));
    }

    #[test]
    fn a_change_says_only_what_is_to_change() {
        let change = Change::of("plots", "1;2").no_alias().no_flag("pvp");
        let sent = change.trust(Who::Everybody).into_data();
        let said = data!({
            "area": "plots", "plot": "1;2", "alias": (), "flags": data!({ "pvp": () }),
            "trust": data!(["*"])
        });
        assert_eq!(sent, said);
        let read = |data: Data| Change::read(&data, Unknown::Refused);
        let change = read(said).unwrap();
        assert!(matches!(change.alias, Some(None)) && change.home.is_none());
        let wrong = data!({ "area": "plots", "plot": "1;2", "deny": data!(["Kim"]) });
        assert_eq!(read(wrong).unwrap_err().field(), "deny[0]");
    }

    #[test]
    fn places_outside_are_null() {
        let places = vec![Some(Place::road("plots".to_owned())), None];
        let data = Places::of_places(places).into_data();
        let read = Places::read(&data, Unknown::Skipped).unwrap();
        let places = read.places.unwrap();
        assert!(places[0].is_some() && places[1].is_none());
    }

    #[test]
    fn a_claim_for_the_next_plot_needs_no_size() {
        let player = "00000000-0000-0000-0000-000000000001";
        let claim = data!({ "player": player, "area": "plots", "auto": data!({}) });
        let claim = Claim::read(&claim, Unknown::Refused).unwrap();
        let Size { x, z } = claim.auto.unwrap();
        assert!((x, z) == (1, 1) && !claim.free);
        assert_eq!(Who::from(Uuid::from_u128(1)).to_string(), player);
    }
}
