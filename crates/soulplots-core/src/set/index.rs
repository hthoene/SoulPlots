//! Plots by owner and by name.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use super::cells::{part, spread};
use super::tree::Tree;

/// What plots are found by: a UUID, or the hash of a name.
type Key = [u32; 4];

/// Entries in ascending order.
type Part = Arc<[(Key, u32)]>;

/// The numbers of plots by a key, several for one key too.
#[derive(Clone, Debug, Default)]
pub(super) struct Index(Tree<Option<Part>>);

/// The key of an owner.
#[allow(clippy::cast_possible_truncation, reason = "cut into pieces")]
pub(super) const fn owner(uuid: u128) -> Key {
    [
        (uuid >> 96) as u32,
        (uuid >> 64) as u32,
        (uuid >> 32) as u32,
        uuid as u32,
    ]
}

/// The key of a name; upper and lower case are the same. Two names can have the same one.
pub(super) fn name(name: &str) -> Key {
    let mut hasher = DefaultHasher::new();
    name.to_lowercase().hash(&mut hasher);
    owner(hasher.finish().into())
}

fn place(key: Key) -> usize {
    let [a, b, c, d] = key.map(u64::from);
    part(spread((a << 32 | b) ^ spread(c << 32 | d)))
}

impl Index {
    /// The plots of a key, by their numbers.
    pub(super) fn get(&self, key: Key) -> impl Iterator<Item = u32> {
        let part = self.0.get(place(key)).and_then(Option::as_deref);
        let part = part.unwrap_or_default();
        let from = part.partition_point(|entry| entry.0 < key);
        let same = part[from..].iter().take_while(move |entry| entry.0 == key);
        same.map(|entry| entry.1)
    }

    pub(super) fn put(&mut self, key: Key, plot: u32, is_in: bool) {
        let part = self.0.entry(place(key));
        let mut entries = part.as_deref().unwrap_or_default().to_vec();
        match entries.binary_search(&(key, plot)) {
            Ok(at) if !is_in => drop(entries.remove(at)),
            Err(at) if is_in => entries.insert(at, (key, plot)),
            _ => return,
        }
        *part = (!entries.is_empty()).then(|| entries.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_has_all_of_their_plots() {
        let mut index = Index::default();
        for plot in 0..3000 {
            index.put(owner(u128::from(plot % 1000) << 64), plot, true);
        }
        let of = |index: &Index, player: u128| index.get(owner(player << 64)).collect::<Vec<_>>();
        assert_eq!(of(&index, 7), [7, 1007, 2007]);
        index.put(owner(7 << 64), 1007, false);
        assert_eq!(of(&index, 7), [7, 2007]);
        assert_eq!(of(&index, 1000), [0; 0]);
        assert_eq!(name("Castle"), name("castle"));
    }
}
