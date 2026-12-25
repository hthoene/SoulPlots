//! The flags of one plot, and what an area says for all of its plots.

use std::sync::Arc;

use soulkit_protect::BlockState;

use super::{BlockList, Flag, FlagSet, Kind, StateTable, Value};

/// The flags somebody has set. A copy shares the content until one of them changes; without flags
/// it needs no memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flags(Option<Arc<Table>>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Table {
    /// Has a value.
    set: FlagSet,
    /// Has one that is [on](Value::is_on).
    on: FlagSet,
    rest: Option<Box<Rest>>,
}

/// What is no switch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Rest {
    /// Ascending.
    values: Vec<(Flag, Value)>,
    unread: Vec<Unread>,
}

/// A value kept as it stands in a file: that of a flag this version does not know, which may be
/// another plugin's, or one it cannot use.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Unread {
    /// The name of the flag.
    pub name: Arc<str>,
    /// Its value.
    pub text: Arc<str>,
}

impl Flags {
    /// Whether there is nothing at all, not even something unread.
    pub const fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// The flags that have a value.
    #[inline]
    pub fn all(&self) -> FlagSet {
        self.0.as_ref().map_or(FlagSet::EMPTY, |table| table.set)
    }

    /// Whether the flag has a value.
    #[inline]
    pub fn has(&self, flag: Flag) -> bool {
        self.0.as_ref().is_some_and(|table| table.set.has(flag))
    }

    /// Whether the flag has a value here that is [on](Value::is_on).
    #[inline]
    pub fn is_on(&self, flag: Flag) -> bool {
        self.0.as_ref().is_some_and(|table| table.on.has(flag))
    }

    /// The value of a flag.
    pub fn get(&self, flag: Flag) -> Option<Value> {
        if !self.has(flag) {
            None
        } else if flag.kind() == Kind::Switch {
            Some(Value::Switch(self.is_on(flag)))
        } else {
            self.value(flag).cloned()
        }
    }

    /// The value of a flag that is no switch.
    #[inline]
    pub fn value(&self, flag: Flag) -> Option<&Value> {
        let table = self.0.as_ref().filter(|table| table.set.has(flag))?;
        let values = &table.rest.as_ref()?.values;
        let at = values.binary_search_by_key(&flag, |entry| entry.0).ok()?;
        Some(&values[at].1)
    }

    /// All flags with their values, in the order of the list.
    pub fn iter(&self) -> impl Iterator<Item = (Flag, Value)> {
        let all = self.all().iter();
        all.filter_map(|flag| Some((flag, self.get(flag)?)))
    }

    /// Gives a flag a value. `false`, and nothing changes, if the value is of another kind.
    #[must_use]
    pub fn set(&mut self, flag: Flag, value: Value) -> bool {
        let is_fine = value.is(flag.kind());
        if is_fine {
            self.put(flag, Some(value));
        }
        is_fine
    }

    /// Takes a flag's value away.
    pub fn remove(&mut self, flag: Flag) {
        if self.has(flag) {
            self.put(flag, None);
        }
    }

    /// Adds the flags that only the other one has.
    pub fn fill(&mut self, other: &Self) {
        if self.is_empty() {
            self.clone_from(other);
            return;
        }
        for (flag, value) in other.iter() {
            if !self.has(flag) {
                self.put(flag, Some(value));
            }
        }
        let mut unread = self.unread().to_vec();
        let is_new = |one: &&Unread| self.unread().iter().all(|own| own.name != one.name);
        unread.extend(other.unread().iter().filter(is_new).cloned());
        self.set_unread(unread);
    }

    /// The same flags with the blocks the tags in them have in this table; `None` if nothing is
    /// different.
    pub(crate) fn renewed(&self, table: &StateTable) -> Option<Self> {
        let mut new = None::<Self>;
        for (flag, list) in self.lists() {
            if let Some(list) = list.renewed(table) {
                let new = new.get_or_insert_with(|| self.clone());
                new.put(flag, Some(Value::Blocks(list.into())));
            }
        }
        new
    }

    /// The names of the tags in them.
    pub(crate) fn tags(&self) -> impl Iterator<Item = &str> {
        self.lists().flat_map(|(_, list)| list.tags())
    }

    fn lists(&self) -> impl Iterator<Item = (Flag, &BlockList)> {
        let rest = self.0.as_ref().and_then(|table| table.rest.as_ref());
        let values = rest.map_or(&[][..], |rest| &rest.values).iter();
        values.filter_map(|(flag, value)| match value {
            Value::Blocks(list) => Some((*flag, &**list)),
            _ => None,
        })
    }

    /// What a file has that could not be used.
    pub fn unread(&self) -> &[Unread] {
        let rest = self.0.as_ref().and_then(|table| table.rest.as_ref());
        rest.map_or(&[], |rest| &rest.unread)
    }

    /// Replaces what is kept unread.
    pub fn set_unread(&mut self, unread: Vec<Unread>) {
        if self.unread() != unread {
            self.edit(|table| table.rest.get_or_insert_default().unread = unread);
        }
    }

    fn put(&mut self, flag: Flag, value: Option<Value>) {
        self.edit(|table| {
            table.set.put(flag, value.is_some());
            table.on.put(flag, value.as_ref().is_some_and(Value::is_on));
            if flag.kind() == Kind::Switch {
                return;
            }
            let values = &mut table.rest.get_or_insert_default().values;
            let place = values.binary_search_by_key(&flag, |entry| entry.0);
            match (place, value) {
                (Ok(at), Some(value)) => values[at].1 = value,
                (Err(at), Some(value)) => {
                    values.reserve_exact(1);
                    values.insert(at, (flag, value));
                }
                (Ok(at), None) => drop(values.remove(at)),
                (Err(_), None) => {}
            }
        });
    }

    fn edit(&mut self, change: impl FnOnce(&mut Table)) {
        let table = Arc::make_mut(self.0.get_or_insert_default());
        change(table);
        let is_idle = |rest: &mut Box<Rest>| rest.values.is_empty() && rest.unread.is_empty();
        table.rest.take_if(is_idle);
        if *table == Table::default() {
            self.0 = None;
        }
    }
}

/// What holds where a plot says nothing: the flags of its area, and behind them what each flag
/// does by itself. A plot's flags are never mixed with them, so changing them changes no plot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defaults {
    flags: Flags,
    /// The flags that are on, by the area or by themselves.
    on: FlagSet,
}

impl Default for Defaults {
    fn default() -> Self {
        Self::new(Flags::default())
    }
}

impl Defaults {
    /// The flags an area sets for all of its plots, or for its roads.
    pub fn new(flags: Flags) -> Self {
        let is_on = |flag: &Flag| {
            if flags.has(*flag) {
                flags.is_on(*flag)
            } else {
                flag.is_on_by_default()
            }
        };
        Self {
            on: Flag::all().filter(is_on).collect(),
            flags,
        }
    }

    /// The flags of the area.
    pub const fn flags(&self) -> &Flags {
        &self.flags
    }

    /// Whether a flag is on at a plot with these flags.
    #[inline]
    pub fn is_on(&self, own: &Flags, flag: Flag) -> bool {
        if own.has(flag) {
            own.is_on(flag)
        } else {
            self.on.has(flag)
        }
    }

    /// The value of a flag that is no switch, at a plot with these flags.
    #[inline]
    pub fn value<'a>(&'a self, own: &'a Flags, flag: Flag) -> Option<&'a Value> {
        own.value(flag).or_else(|| self.flags.value(flag))
    }

    /// Whether a list of blocks has this one, at a plot with these flags.
    #[inline]
    pub fn has_block(&self, own: &Flags, flag: Flag, block: BlockState) -> bool {
        matches!(self.value(own, flag), Some(Value::Blocks(list)) if list.has(block))
    }

    /// The same for a block of which only the name is known, without `minecraft:`.
    pub fn names_block(&self, own: &Flags, flag: Flag, block: &str) -> bool {
        matches!(self.value(own, flag), Some(Value::Blocks(list)) if list.names(block))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag;

    fn text(text: &str) -> Value {
        Value::Text(text.into())
    }

    #[test]
    fn flags_keep_what_is_set_until_it_is_removed() {
        let mut flags = Flags::default();
        assert!(flags.set(flag::PVP, Value::Switch(false)));
        assert!(flags.set(flag::GREETING, text("Hi")));
        assert!(!flags.set(flag::GREETING, Value::Switch(true)));
        let shared = flags.clone();
        assert_eq!(flags.get(flag::PVP), Some(Value::Switch(false)));
        assert!(flags.has(flag::PVP) && !flags.is_on(flag::PVP));
        flags.remove(flag::PVP);
        let left: Vec<_> = flags.iter().collect();
        assert_eq!(left, [(flag::GREETING, text("Hi"))]);
        flags.remove(flag::GREETING);
        assert!(flags.is_empty() && shared.has(flag::PVP));
    }

    #[test]
    fn a_plot_comes_before_its_area_and_the_area_before_the_flag() {
        let mut area = Flags::default();
        assert!(area.set(flag::PVP, Value::Switch(true)));
        assert!(area.set(flag::LIQUID_FLOW, Value::Choice("disabled")));
        let area = Defaults::new(area);
        let mut plot = Flags::default();
        assert!(area.is_on(&plot, flag::PVP) && !area.is_on(&plot, flag::PVE));
        assert!(!area.is_on(&plot, flag::LIQUID_FLOW) && area.is_on(&plot, flag::REDSTONE));
        assert!(plot.set(flag::PVP, Value::Switch(false)));
        assert!(plot.set(flag::LIQUID_FLOW, Value::Choice("enabled")));
        assert!(!area.is_on(&plot, flag::PVP) && area.is_on(&plot, flag::LIQUID_FLOW));
    }

    #[test]
    fn only_missing_flags_are_filled_in() {
        let mut base = Flags::default();
        assert!(base.set(flag::GREETING, text("base")));
        let mut other = Flags::default();
        assert!(other.set(flag::GREETING, text("other")) && other.set(flag::FAREWELL, text("bye")));
        other.set_unread(vec![Unread {
            name: "new".into(),
            text: "1".into(),
        }]);
        base.fill(&other);
        assert_eq!(base.get(flag::GREETING), Some(text("base")));
        assert_eq!(base.get(flag::FAREWELL), Some(text("bye")));
        assert_eq!(base.unread().len(), 1);
    }
}
