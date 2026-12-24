//! Who is added, trusted and denied.

use std::sync::Arc;

/// Names in the three lists of a plot together.
pub const MAX_MEMBERS: usize = 16_384;

/// The list somebody stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// Builds while an owner is online.
    Added,
    /// Builds always.
    Trusted,
    /// Stays outside.
    Denied,
}

/// How somebody belongs to a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    /// One of its owners.
    Owner,
    /// Builds always.
    Trusted,
    /// Builds while an owner is online.
    Added,
    /// Nothing in particular.
    Guest,
    /// Stays outside.
    Denied,
}

/// Knows who is on the server.
pub trait Online {
    /// Whether the player with this UUID is online anywhere on the server. Asked on hot paths and
    /// from any thread.
    fn is_online(&self, player: u128) -> bool;
}

impl<F: Fn(u128) -> bool> Online for F {
    fn is_online(&self, player: u128) -> bool {
        self(player)
    }
}

/// The three lists of a plot, in which each player stands at most once. A copy shares them.
/// Owners do not belong in here; whoever adds somebody checks that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Members {
    /// The added, then the trusted, then the denied, each in ascending order. UUIDs are kept as
    /// halves, whose smaller alignment saves room.
    list: Option<Arc<[[u64; 2]]>>,
    /// How many of them are added.
    added: u16,
    /// How many are trusted.
    trusted: u16,
    /// What `*` stands in.
    everybody: Option<Role>,
}

/// The lists already have [`MAX_MEMBERS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyMembers;

/// Below so many entries looking at each one is faster than searching.
const FEW: usize = 16;

#[allow(clippy::cast_possible_truncation, reason = "the lower half is meant")]
pub(super) const fn halves(uuid: u128) -> [u64; 2] {
    [(uuid >> 64) as u64, uuid as u64]
}

pub(super) const fn whole([high, low]: [u64; 2]) -> u128 {
    (high as u128) << 64 | low as u128
}

impl Role {
    /// All of them, in the order of the lists.
    pub const ALL: [Self; 3] = [Self::Added, Self::Trusted, Self::Denied];
}

impl Members {
    /// Whether the lists are empty and `*` stands nowhere.
    pub const fn is_empty(&self) -> bool {
        self.list.is_none() && self.everybody.is_none()
    }

    /// The list a player stands in by name, or else `*`.
    #[inline]
    pub fn role(&self, player: u128) -> Option<Role> {
        self.named(player).or(self.everybody)
    }

    /// The list a player stands in by name.
    #[inline]
    pub fn named(&self, player: u128) -> Option<Role> {
        let list = self.list.as_deref()?;
        let player = halves(player);
        let at = if list.len() <= FEW {
            list.iter().position(|entry| *entry == player)?
        } else {
            let mut parts = Role::ALL
                .into_iter()
                .map(|role| (self.start(role), self.part(role)));
            parts.find_map(|(start, part)| Some(start + part.binary_search(&player).ok()?))?
        };
        Some(match at {
            _ if at < self.start(Role::Trusted) => Role::Added,
            _ if at < self.start(Role::Denied) => Role::Trusted,
            _ => Role::Denied,
        })
    }

    /// The list `*` stands in.
    pub const fn everybody(&self) -> Option<Role> {
        self.everybody
    }

    /// Puts `*` into a list, and so takes it out of any other; `None`: into none. Names stay.
    pub const fn set_everybody(&mut self, role: Option<Role>) {
        self.everybody = role;
    }

    /// The players of a list by name, in ascending order.
    pub fn list(&self, role: Role) -> impl ExactSizeIterator<Item = u128> {
        self.part(role).iter().map(|&player| whole(player))
    }

    /// Whether somebody is denied, by name or as `*`.
    pub fn denies(&self) -> bool {
        self.everybody == Some(Role::Denied) || !self.part(Role::Denied).is_empty()
    }

    /// Puts a player into a list and takes them out of any other. `false` if they are there
    /// already.
    pub fn put(&mut self, player: u128, role: Role) -> Result<bool, TooManyMembers> {
        let old = self.named(player);
        if old == Some(role) {
            return Ok(false);
        }
        if old.is_none()
            && self
                .list
                .as_ref()
                .is_some_and(|list| list.len() >= MAX_MEMBERS)
        {
            return Err(TooManyMembers);
        }
        self.edit(player, Some(role));
        Ok(true)
    }

    /// Takes a player out of all lists. `false` if they are in none.
    pub fn remove(&mut self, player: u128) -> bool {
        let is_in = self.named(player).is_some();
        if is_in {
            self.edit(player, None);
        }
        is_in
    }

    /// Takes in everybody of another plot. Whoever stands in two lists is denied, or else trusted;
    /// so is `*`.
    pub fn join(&mut self, other: &Self) -> Result<(), TooManyMembers> {
        self.everybody = self.everybody.max(other.everybody);
        for role in Role::ALL {
            for player in other.list(role) {
                if self.named(player) < Some(role) {
                    self.put(player, role)?;
                }
            }
        }
        Ok(())
    }

    /// Where a list begins.
    #[inline]
    fn start(&self, role: Role) -> usize {
        match role {
            Role::Added => 0,
            Role::Trusted => self.added.into(),
            Role::Denied => usize::from(self.added) + usize::from(self.trusted),
        }
    }

    fn part(&self, role: Role) -> &[[u64; 2]] {
        let list = self.list.as_deref().unwrap_or_default();
        let end = match role {
            Role::Added => self.start(Role::Trusted),
            Role::Trusted => self.start(Role::Denied),
            Role::Denied => list.len(),
        };
        &list[self.start(role)..end]
    }

    #[allow(clippy::cast_possible_truncation, reason = "bounded by MAX_MEMBERS")]
    fn edit(&mut self, player: u128, role: Option<Role>) {
        let player = halves(player);
        let mut parts = Role::ALL.map(|role| self.part(role).to_vec());
        for part in &mut parts {
            if let Ok(at) = part.binary_search(&player) {
                part.remove(at);
            }
        }
        if let Some(role) = role {
            let part = &mut parts[role as usize];
            if let Err(at) = part.binary_search(&player) {
                part.insert(at, player);
            }
        }
        self.added = parts[0].len() as u16;
        self.trusted = parts[1].len() as u16;
        let all = parts.concat();
        self.list = (!all.is_empty()).then(|| all.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_stands_in_one_list() {
        let mut members = Members::default();
        for player in 0..40 {
            let role = Role::ALL[player as usize % 3];
            assert_eq!(members.put(player, role), Ok(true));
            assert_eq!(members.put(player, role), Ok(false));
        }
        for player in 0..40 {
            assert_eq!(members.named(player), Some(Role::ALL[player as usize % 3]));
        }
        assert_eq!(members.named(40), None);
        assert_eq!(members.put(0, Role::Denied), Ok(true));
        assert_eq!(members.named(0), Some(Role::Denied));
        assert_eq!(members.list(Role::Added).next(), Some(3));
        for player in 0..40 {
            assert!(members.remove(player) && !members.remove(player));
        }
        assert_eq!(members, Members::default());
    }

    #[test]
    fn a_name_beats_everybody() {
        let mut members = Members::default();
        assert_eq!(members.put(1, Role::Denied), Ok(true));
        members.set_everybody(Some(Role::Trusted));
        assert_eq!(members.role(1), Some(Role::Denied));
        assert_eq!(members.role(2), Some(Role::Trusted));
        members.set_everybody(Some(Role::Denied));
        assert_eq!(members.put(1, Role::Trusted), Ok(true));
        assert_eq!(members.role(1), Some(Role::Trusted));
        assert_eq!(members.role(2), Some(Role::Denied));
    }

    #[test]
    fn who_stands_in_two_lists_after_joining_is_denied() {
        let of = |list: &[(u128, Role)]| {
            let mut members = Members::default();
            for &(player, role) in list {
                assert_eq!(members.put(player, role), Ok(true));
            }
            members
        };
        let mut one = of(&[(1, Role::Trusted), (2, Role::Denied)]);
        let other = of(&[(1, Role::Denied), (2, Role::Added), (3, Role::Added)]);
        assert_eq!(one.join(&other), Ok(()));
        let roles = [1, 2, 3].map(|player| one.named(player));
        assert_eq!(roles, [Role::Denied, Role::Denied, Role::Added].map(Some));
    }

    #[test]
    fn the_lists_have_a_limit() {
        let mut members = Members {
            list: Some((0..MAX_MEMBERS as u64).map(|n| [0, n]).collect()),
            ..Members::default()
        };
        assert_eq!(members.put(u128::MAX, Role::Added), Err(TooManyMembers));
        assert_eq!(members.put(5, Role::Added), Ok(true));
    }
}
