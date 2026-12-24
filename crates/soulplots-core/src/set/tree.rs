//! A list whose copies share everything but what is changed.

use std::array;
use std::sync::Arc;

/// Entries of a leaf. A change copies one leaf, so it is small.
const LEAF_BITS: u32 = 4;
const LEAF: usize = 1 << LEAF_BITS;
/// Branches of a node.
const WIDE_BITS: u32 = 5;
const WIDE: usize = 1 << WIDE_BITS;

/// Entries by number. Those never written have no memory of their own as long as no other one of
/// their leaf has.
#[derive(Clone, Debug)]
pub(super) struct Tree<T> {
    root: Option<Arc<Node<T>>>,
    /// Nodes between the root and a leaf, the root included.
    levels: u32,
}

#[derive(Clone, Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "one in 32 nodes at most is no leaf"
)]
enum Node<T> {
    Leaf([T; LEAF]),
    Inner([Option<Arc<Self>>; WIDE]),
}

impl<T> Default for Tree<T> {
    fn default() -> Self {
        Self {
            root: None,
            levels: 0,
        }
    }
}

/// How far to shift a number for its branch at a level, or behind the root's last entry.
const fn shift(level: u32) -> u32 {
    LEAF_BITS + WIDE_BITS * level
}

impl<T> Tree<T> {
    #[inline]
    pub(super) fn get(&self, number: usize) -> Option<&T> {
        self.seek(number).ok()
    }

    /// The entry, or the next number that could have one.
    #[inline]
    fn seek(&self, number: usize) -> Result<&T, usize> {
        if number >> shift(self.levels) != 0 {
            return Err(usize::MAX);
        }
        let mut level = self.levels;
        let mut node = self.root.as_deref();
        loop {
            match node {
                None => return Err(((number >> shift(level)) + 1) << shift(level)),
                Some(Node::Leaf(entries)) => return Ok(&entries[number % LEAF]),
                Some(Node::Inner(nodes)) => {
                    level -= 1;
                    node = nodes[(number >> shift(level)) % WIDE].as_deref();
                }
            }
        }
    }

    /// All entries of the leaves there are, with their numbers.
    pub(super) fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        let mut number = 0;
        std::iter::from_fn(move || {
            loop {
                match self.seek(number) {
                    Ok(entry) => {
                        number += 1;
                        return Some((number - 1, entry));
                    }
                    Err(usize::MAX) => return None,
                    Err(next) => number = next,
                }
            }
        })
    }
}

impl<T: Clone + Default> Tree<T> {
    /// The entry to change it. Makes room for it.
    pub(super) fn entry(&mut self, number: usize) -> &mut T {
        while number >> shift(self.levels) != 0 {
            if let Some(old) = self.root.take() {
                let mut nodes = [const { None }; WIDE];
                nodes[0] = Some(old);
                self.root = Some(Arc::new(Node::Inner(nodes)));
            }
            self.levels += 1;
        }
        let mut level = self.levels;
        let mut place = &mut self.root;
        loop {
            let node = place.get_or_insert_with(|| {
                Arc::new(if level == 0 {
                    Node::Leaf(array::from_fn(|_| T::default()))
                } else {
                    Node::Inner([const { None }; WIDE])
                })
            });
            match Arc::make_mut(node) {
                Node::Leaf(entries) => return &mut entries[number % LEAF],
                Node::Inner(nodes) => {
                    level -= 1;
                    place = &mut nodes[(number >> shift(level)) % WIDE];
                }
            }
        }
    }

    /// Gives back the leaf of an entry if there is nothing left in it.
    pub(super) fn tidy(&mut self, number: usize, is_empty: impl Fn(&T) -> bool) {
        tidy(&mut self.root, self.levels, number, &is_empty);
    }
}

fn tidy<T: Clone>(
    place: &mut Option<Arc<Node<T>>>,
    level: u32,
    number: usize,
    is_empty: &impl Fn(&T) -> bool,
) {
    let is_gone = match place.as_mut().map(Arc::make_mut) {
        None => return,
        Some(Node::Leaf(entries)) => entries.iter().all(is_empty),
        Some(Node::Inner(nodes)) => {
            let level = level - 1;
            tidy(
                &mut nodes[(number >> shift(level)) % WIDE],
                level,
                number,
                is_empty,
            );
            false
        }
    };
    if is_gone {
        *place = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_do_not_see_changes() {
        let mut tree = Tree::default();
        let numbers = [0, 15, 16, 511, 512, 100_000, 16_000_000];
        let mut copies = Vec::new();
        for (value, number) in (1..).zip(numbers) {
            copies.push(tree.clone());
            *tree.entry(number) = value;
        }
        for (count, copy) in copies.iter().chain([&tree]).enumerate() {
            for (at, number) in numbers.into_iter().enumerate() {
                let value = copy.get(number).copied().unwrap_or(0);
                assert_eq!(value, if at < count { at + 1 } else { 0 });
            }
        }
        let filled = tree.iter().filter(|(_, value)| **value > 0);
        assert!(filled.map(|(number, _)| number).eq(numbers));
        for number in numbers {
            *tree.entry(number) = 0;
            tree.tidy(number, |&value| value == 0);
        }
        assert_eq!(tree.iter().count(), 0);
        assert_eq!(copies[3].get(16), Some(&3));
    }
}
