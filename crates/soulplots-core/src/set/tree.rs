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

    /// All entries of the leaves there are from a number on, which is found at once, with theirs.
    pub(super) fn iter_from(&self, mut number: usize) -> impl Iterator<Item = (usize, &T)> {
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

impl<T> Tree<T> {
    /// Whether both share everything.
    pub(super) fn is_same(&self, other: &Self) -> bool {
        match (&self.root, &other.root) {
            (Some(one), Some(two)) => Arc::ptr_eq(one, two),
            (None, None) => true,
            _ => false,
        }
    }

    /// Shows the entries of this list and an earlier one, by number, except where both share
    /// them.
    pub(super) fn compare<'a>(
        &'a self,
        old: Option<&'a Self>,
        show: &mut impl FnMut(Option<&'a T>, Option<&'a T>),
    ) {
        let (mut one, mut one_levels) = (self.root.as_ref(), self.levels);
        let (mut two, mut two_levels) =
            old.map_or((None, one_levels), |old| (old.root.as_ref(), old.levels));
        // Beside the lower one the higher one has more branches behind its first. Their entries
        // come last, so they wait.
        let mut behind = Vec::new();
        while one_levels != two_levels {
            let is_new = one_levels > two_levels;
            let (place, levels) = if is_new {
                (&mut one, &mut one_levels)
            } else {
                (&mut two, &mut two_levels)
            };
            *levels -= 1;
            let nodes = inner(*place);
            *place = nodes.and_then(|nodes| nodes[0].as_ref());
            behind.push((nodes, is_new));
        }
        compare(one, two, show);
        for (nodes, is_new) in behind.into_iter().rev() {
            for node in nodes.into_iter().flat_map(|nodes| &nodes[1..]) {
                if is_new {
                    compare(node.as_ref(), None, show);
                } else {
                    compare(None, node.as_ref(), show);
                }
            }
        }
    }
}

fn inner<T>(node: Option<&Arc<Node<T>>>) -> Option<&[Option<Arc<Node<T>>>; WIDE]> {
    match node.map(AsRef::as_ref) {
        Some(Node::Inner(nodes)) => Some(nodes),
        _ => None,
    }
}

fn compare<'a, T>(
    one: Option<&'a Arc<Node<T>>>,
    two: Option<&'a Arc<Node<T>>>,
    show: &mut impl FnMut(Option<&'a T>, Option<&'a T>),
) {
    let is_shared = match (one, two) {
        (Some(one), Some(two)) => Arc::ptr_eq(one, two),
        (one, two) => one.is_none() && two.is_none(),
    };
    if is_shared {
        return;
    }
    let (nodes, others) = (inner(one), inner(two));
    if nodes.is_some() || others.is_some() {
        for at in 0..WIDE {
            let [one, two] = [nodes, others].map(|nodes| nodes.and_then(|n| n[at].as_ref()));
            compare(one, two, show);
        }
        return;
    }
    let entries = |node: Option<&'a Arc<Node<T>>>| match node.map(AsRef::as_ref) {
        Some(Node::Leaf(entries)) => Some(entries),
        _ => None,
    };
    let (one, two) = (entries(one), entries(two));
    for at in 0..LEAF {
        show(one.map(|e| &e[at]), two.map(|e| &e[at]));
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
        let filled = tree.iter_from(0).filter(|(_, value)| **value > 0);
        assert!(filled.map(|(number, _)| number).eq(numbers));
        for number in numbers {
            *tree.entry(number) = 0;
            tree.tidy(number, |&value| value == 0);
        }
        assert_eq!(tree.iter_from(0).count(), 0);
        assert_eq!(copies[3].get(16), Some(&3));
    }
}
