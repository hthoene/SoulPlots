//! Flags of a plugin's own, which SoulPlots treats like its own ones.

use std::fmt;
use std::marker::PhantomData;

use soulkit_api::extension::{Description, extend};
use soulkit_api::sdk::{BlockPos, Ctx, Error, Load, Result as SdkResult};
use soulkit_api::{Fault, Threading, record, words};

use crate::here::{flag_at, flag_of};

/// The version of the interface `<your id>:soulplots`, by which plugins add flags.
pub const FLAGS_VERSION: (u32, u32) = (1, 0);

words! {
    /// What values a flag has.
    pub enum FlagKind {
        /// `true` or `false`.
        Switch = "switch",
        /// A whole number from 0 on.
        Whole = "whole",
        /// A number from 0 on, `0.5`.
        Decimal = "decimal",
        /// Any text.
        Text = "text",
        /// Words with commas between them, kept in lower case and each once. Those of two plots that
        /// are joined are taken together.
        Words = "words",
        /// Blocks, states of blocks and tags with commas between them: `stone,oak_door[open=true],#logs`.
        /// Those of two plots that are joined are taken together.
        Blocks = "blocks",
    }
}

record! {
    /// A flag another plugin adds. [`Flag`] makes one.
    pub struct NewFlag {
        /// Its name: 1 to 64 small ASCII letters, digits, `-` and `_`. Begin it with the name of your
        /// plugin.
        name: String,
        /// What values it has.
        kind: FlagKind,
        /// What holds where neither the plot nor its area says anything, as players type it.
        default: Option<String>,
        /// What it is about, in one sentence for players, at most 256 letters.
        help: String = String::new(),
        /// Whether your plugin only keeps something in it. Then no command shows or sets it and no
        /// event tells it; `flags.at` and `plot.change` know it by its name.
        hidden: bool = false,
    }
}

record! {
    /// The flags a plugin adds.
    pub struct NewFlags {
        /// The flags, at most 256.
        flags: Vec<NewFlag>,
    }
}

impl Description for NewFlags {
    fn names(&self) -> Vec<&str> {
        self.flags.iter().map(|flag| flag.name.as_str()).collect()
    }
}

/// Adds flags to SoulPlots, from the plugin with this id, which is the one that calls. In `load`;
/// works without SoulPlots as well, and whichever of the two starts first.
pub fn add_flags<P: Send + 'static, M: Threading<P>>(
    load: &mut Load<P, M>,
    plugin: &str,
    flags: impl IntoIterator<Item = NewFlag>,
) -> SdkResult<()> {
    let flags = flags.into_iter().collect();
    extend(load, plugin, "soulplots", FLAGS_VERSION, NewFlags { flags }).register()?;
    Ok(())
}

/// The value of a flag with blocks: each entry as players type it, `oak_door[open=true]` or `#logs`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blocks(pub Vec<String>);

/// What a flag can hold: `bool`, `u32`, `f64`, `String`, words as `Vec<String>` and [`Blocks`].
pub trait FlagValue: Sized {
    /// The word for it.
    const KIND: FlagKind;

    /// Reads what [`FLAGS_AT`](crate::FLAGS_AT) answers.
    fn of_text(text: &str) -> Option<Self>;
}

impl FlagValue for bool {
    const KIND: FlagKind = FlagKind::Switch;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for u32 {
    const KIND: FlagKind = FlagKind::Whole;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for f64 {
    const KIND: FlagKind = FlagKind::Decimal;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for String {
    const KIND: FlagKind = FlagKind::Text;

    fn of_text(text: &str) -> Option<Self> {
        Some(text.to_owned())
    }
}

impl FlagValue for Vec<String> {
    const KIND: FlagKind = FlagKind::Words;

    fn of_text(text: &str) -> Option<Self> {
        Some(entries(text, |letter| letter == ','))
    }
}

impl FlagValue for Blocks {
    const KIND: FlagKind = FlagKind::Blocks;

    fn of_text(text: &str) -> Option<Self> {
        let mut is_state = false;
        // A comma in brackets belongs to the states of a block.
        let entries = entries(text, |letter| {
            is_state = letter == '[' || is_state && letter != ']';
            letter == ',' && !is_state
        });
        Some(Self(entries))
    }
}

fn entries(text: &str, ends: impl FnMut(char) -> bool) -> Vec<String> {
    let entries = text.split(ends).map(str::trim);
    let entries = entries.filter(|entry| !entry.is_empty());
    entries.map(str::to_owned).collect()
}

/// A flag of this plugin, with the kind of values it has.
///
/// ```no_run
/// use soulplots_api::sdk::{BlockPos, prelude::*};
/// use soulplots_api::{Change, Fault, Flag, add_flags, change};
///
/// const TAX: Flag<u32> = Flag::new("shops-tax", "What a sale on this plot costs.").default("5");
/// const SOLD: Flag<u32> = Flag::new("shops-sold", "How much was sold here.").hidden();
///
/// struct Shops;
///
/// impl Plugin for Shops {
///     fn load(load: &mut Load<Self>) -> Result<Self> {
///         add_flags(load, "shops", [TAX.describe(), SOLD.describe()])?;
///         Ok(Self)
///     }
/// }
///
/// /// What the owner of a shop has to pay. Without SoulPlots nothing.
/// fn tax(ctx: &Ctx<'_>, at: BlockPos) -> Result<u32, Fault> {
///     match TAX.at(ctx, "minecraft:plots", at) {
///         Ok(tax) => Ok(tax.unwrap_or(0)),
///         Err(Fault::Missing(_)) => Ok(0),
///         Err(fault) => Err(fault),
///     }
/// }
///
/// /// Counts a sale with the plot, where it stays until the plot is given up.
/// fn count(ctx: &Ctx<'_>, plot: &str) -> Result<(), Fault> {
///     let sold = SOLD.of(ctx, "plots", plot)?.unwrap_or(0);
///     change(ctx, Change::of("plots", plot).flag(SOLD.name(), (sold + 1).to_string()))?;
///     Ok(())
/// }
/// # fn main() {}
/// ```
pub struct Flag<T> {
    name: &'static str,
    help: &'static str,
    default: Option<&'static str>,
    is_hidden: bool,
    holds: PhantomData<fn() -> T>,
}

impl<T> Flag<T> {
    /// A flag with this name; `help` says in one sentence what it is about.
    pub const fn new(name: &'static str, help: &'static str) -> Self {
        Self {
            name,
            help,
            default: None,
            is_hidden: false,
            holds: PhantomData,
        }
    }

    /// What holds where neither the plot nor its area says anything, as players type it.
    #[must_use]
    pub const fn default(mut self, typed: &'static str) -> Self {
        self.default = Some(typed);
        self
    }

    /// Only this plugin keeps something in it: players neither see nor set it.
    #[must_use]
    pub const fn hidden(mut self) -> Self {
        self.is_hidden = true;
        self
    }

    /// Its name.
    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<T: FlagValue> Flag<T> {
    /// For [`add_flags`].
    pub fn describe(&self) -> NewFlag {
        NewFlag {
            name: self.name.to_owned(),
            kind: T::KIND,
            default: self.default.map(str::to_owned),
            help: self.help.to_owned(),
            hidden: self.is_hidden,
        }
    }

    /// What it comes to at a block: the value of the plot, or that of the area, or the default. `None`
    /// if there is none of them, and outside of all areas. [Refused](Fault::Refused) with
    /// `not-found` if SoulPlots has not taken it in.
    pub fn at(&self, ctx: &Ctx<'_>, world: &str, at: BlockPos) -> Result<Option<T>, Fault> {
        self.read(flag_at(ctx, self.name, world, at)?)
    }

    /// The same for a plot, which need not have an owner.
    pub fn of(&self, ctx: &Ctx<'_>, area: &str, plot: &str) -> Result<Option<T>, Fault> {
        self.read(flag_of(ctx, self.name, area, plot)?)
    }

    fn read(&self, text: Option<String>) -> Result<Option<T>, Fault> {
        let Some(text) = text else {
            return Ok(None);
        };
        let value = T::of_text(&text).ok_or_else(|| {
            // Another plugin was first with this name.
            let (name, kind) = (self.name, T::KIND);
            let kind = kind.word();
            Error::msg(format!("the flag {name} holds {text:?}, not a {kind}"))
        })?;
        Ok(Some(value))
    }
}

impl<T> Clone for Flag<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Flag<T> {}

impl<T> fmt::Debug for Flag<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Flag").field(&self.name).finish()
    }
}

#[cfg(test)]
mod tests {
    use soulkit_api::sdk::data;
    use soulkit_api::{Unknown, Value as _};

    use super::*;

    #[test]
    fn a_flag_says_what_is_known_of_it() {
        let note: Flag<String> = Flag::new("shops-note", "A note.").hidden();
        let sent = data!({
            "name": "shops-note", "kind": "text", "help": "A note.", "hidden": true
        });
        assert_eq!(note.describe().into_data(), sent);
        // What a later version of this crate sends is the matter of the plugin that reads it.
        let later = data!({ "name": "shops-day", "kind": "weekday", "colour": "red" });
        let later = NewFlag::read(&later, Unknown::Skipped).unwrap();
        assert_eq!(later.kind, FlagKind::Other("weekday".to_owned()));
        assert!(!later.hidden && later.default.is_none());
    }

    #[test]
    fn values_are_read_as_players_type_them() {
        assert_eq!(
            (bool::of_text("true"), bool::of_text("7")),
            (Some(true), None)
        );
        assert_eq!((u32::of_text("3"), u32::of_text("-3")), (Some(3), None));
        assert_eq!(f64::of_text("2.5"), Some(2.5));
        assert_eq!(Vec::of_text("axe,hoe").unwrap(), ["axe", "hoe"]);
        assert_eq!(Vec::<String>::of_text("").unwrap(), [""; 0]);
        let blocks = Blocks::of_text("stone, oak_door[half=lower,open=true],#logs").unwrap();
        assert_eq!(
            blocks.0,
            ["stone", "oak_door[half=lower,open=true]", "#logs"]
        );
        let tax: Flag<u32> = Flag::new("tax", "");
        assert!(tax.read(Some("many".to_owned())).is_err());
        assert!(matches!(tax.read(Some("7".to_owned())), Ok(Some(7))));
    }
}
