//! What a plot has besides, read only by commands.

use std::sync::Arc;

use crate::flag::{ForeignFlags, MAX_BYTES, Unread};

/// Comments in one box of a plot. The oldest one goes.
pub const MAX_COMMENTS: usize = 1000;

/// Letters of a name.
const MAX_NAME: usize = 49;

/// Everything of a plot that no decision reads. Apart from the plot, so that plots without any of
/// it stay small. The description is the flag [`DESCRIPTION`](crate::flag::DESCRIPTION).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    /// Its name, which is unique in its area. [`Plot::set_alias`](super::Plot::set_alias) checks
    /// and sets it.
    pub(super) alias: Option<Arc<str>>,
    /// Where visitors arrive; `None`: where the area says.
    pub home: Option<Home>,
    /// At most one per player.
    pub ratings: Vec<Rating>,
    /// All boxes together, the oldest first.
    pub comments: Vec<Comment>,
    /// The values of flags this version does not know, most of them those of other plugins. Each
    /// name once.
    pub(super) foreign: Vec<Unread>,
}

/// All values of other plugins' flags of a plot together have more than [`MAX_BYTES`] then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

/// A place in a plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    /// x and z from the first block of the base plot, y of the world.
    pub at: [f64; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
}

/// What a player thinks of a plot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rating {
    /// Who.
    pub player: u128,
    /// One number, or one for each category, in the order of the settings.
    pub points: Box<[u8]>,
}

/// Something written about a plot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// For whom.
    pub inbox: Inbox,
    /// Who wrote it; `None` for imported ones, of which only the name is known.
    pub player: Option<u128>,
    /// The name they had.
    pub name: Arc<str>,
    /// When, in milliseconds since 1970.
    pub at_ms: i64,
    /// What.
    pub text: Arc<str>,
}

/// For whom a comment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Inbox {
    /// The owners.
    Owner,
    /// Everybody.
    Public,
    /// The staff.
    Report,
}

/// Why a text cannot be the name of a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    /// It has 1 to 49 characters.
    Length,
    /// It has a space in it.
    Space,
    /// Commands read a number, or `*`, as something else.
    Reserved,
}

impl Home {
    /// The same place, counted from another block than before.
    #[must_use]
    pub(crate) fn moved(self, from: [i32; 2], to: [i32; 2]) -> Self {
        let [x, y, z] = self.at;
        let way = |at: usize| f64::from(from[at]) - f64::from(to[at]);
        Self {
            at: [x + way(0), y, z + way(1)],
            ..self
        }
    }
}

impl More {
    /// Whether there is nothing in it.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The sum of what each player gives on average, and how many they are.
    pub fn points(&self) -> (f64, u32) {
        let mut all = (0.0, 0);
        for rating in &self.ratings {
            let count = u32::try_from(rating.points.len()).unwrap_or(u32::MAX);
            if count > 0 {
                let points: u32 = rating.points.iter().map(|&point| u32::from(point)).sum();
                all.0 += f64::from(points) / f64::from(count);
                all.1 += 1;
            }
        }
        all
    }

    /// Adds a comment; the oldest ones of a box with more than so many go. No box holds more than
    /// [`MAX_COMMENTS`].
    pub fn comment(&mut self, comment: Comment, most: usize) {
        let inbox = comment.inbox;
        self.comments.push(comment);
        let is_same = |one: &Comment| one.inbox == inbox;
        let count = self.comments.iter().filter(|one| is_same(one)).count();
        let mut surplus = count.saturating_sub(most.min(MAX_COMMENTS));
        self.comments.retain(|one| {
            let goes = surplus > 0 && is_same(one);
            surplus -= usize::from(goes);
            !goes
        });
    }

    /// The values of flags this version does not know.
    pub fn foreign(&self) -> &[Unread] {
        &self.foreign
    }

    /// The same of one flag.
    pub fn foreign_text(&self, name: &str) -> Option<&str> {
        let mut all = self.foreign.iter();
        all.find(|one| one.is(name)).map(|one| &*one.text)
    }

    /// Gives such a flag a value, or takes it away. A plot that has too much already, because two
    /// have become one, can still get less.
    pub fn set_foreign(&mut self, name: &str, text: Option<&str>) -> Result<(), TooLarge> {
        if let Some(text) = text {
            let old = self.foreign_text(name).map_or(0, str::len);
            let all: usize = self.foreign.iter().map(|one| one.text.len()).sum();
            if text.len() > old && all - old + text.len() > MAX_BYTES {
                return Err(TooLarge);
            }
        }
        self.keep_foreign(name, text);
        Ok(())
    }

    /// The same for what is there already, such as in a file, however much it is.
    pub(crate) fn keep_foreign(&mut self, name: &str, text: Option<&str>) {
        let at = self.foreign.iter().position(|one| one.is(name));
        match (at, text) {
            (Some(at), Some(text)) => self.foreign[at].text = text.into(),
            (Some(at), None) => drop(self.foreign.remove(at)),
            (None, Some(text)) => self.foreign.push(Unread {
                name: name.into(),
                text: text.into(),
            }),
            (None, None) => {}
        }
    }

    /// What goes with a copy of the plot, or with a part of it: only the flags.
    pub(crate) fn keep_flags(&mut self) {
        *self = Self {
            foreign: std::mem::take(&mut self.foreign),
            ..Self::default()
        };
    }

    /// Takes in what another plot has: ratings, comments, flags of other plugins, and a name or
    /// home where there is none.
    pub(crate) fn join(&mut self, other: &Self, home: Option<Home>, flags: &ForeignFlags) {
        if self.alias.is_none() {
            self.alias.clone_from(&other.alias);
        }
        self.home = self.home.or(home);
        for rating in &other.ratings {
            if self.ratings.iter().all(|own| own.player != rating.player) {
                self.ratings.push(rating.clone());
            }
        }
        for comment in &other.comments {
            self.comment(comment.clone(), MAX_COMMENTS);
        }
        self.comments.sort_by_key(|comment| comment.at_ms);
        flags.join(&mut self.foreign, &other.foreign);
    }
}

/// Whether a plot or a cluster can be called so.
pub(crate) fn check_name(name: &str) -> Result<(), NameError> {
    if !(1..=MAX_NAME).contains(&name.chars().count()) {
        Err(NameError::Length)
    } else if name.contains(char::is_whitespace) {
        Err(NameError::Space)
    } else if name == "*" || name.bytes().all(|letter| letter.is_ascii_digit()) {
        Err(NameError::Reserved)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_none_that_commands_read_otherwise() {
        for (name, answer) in [
            ("castle", Ok(())),
            ("3;4", Ok(())),
            ("12a", Ok(())),
            ("", Err(NameError::Length)),
            (&"a".repeat(50), Err(NameError::Length)),
            ("my castle", Err(NameError::Space)),
            ("12", Err(NameError::Reserved)),
            ("*", Err(NameError::Reserved)),
        ] {
            assert_eq!(check_name(name), answer, "{name}");
        }
    }

    #[test]
    fn flags_of_other_plugins_have_a_limit_together() {
        let mut more = More::default();
        let text = "a".repeat(MAX_BYTES - 1);
        assert_eq!(more.set_foreign("one", Some(&text)), Ok(()));
        assert_eq!(more.set_foreign("two", Some("b")), Ok(()));
        assert_eq!(more.set_foreign("two", Some("bb")), Err(TooLarge));
        assert_eq!(more.set_foreign("three", Some("c")), Err(TooLarge));
        assert_eq!(more.foreign_text("TWO"), Some("b"));
        // What a file has, or two plots together, is kept, and can only shrink then.
        more.keep_foreign("two", Some("bbb"));
        assert_eq!(more.set_foreign("two", Some("dd")), Ok(()));
        assert_eq!(more.set_foreign("two", Some("ddd")), Err(TooLarge));
        for name in ["one", "two"] {
            assert_eq!(more.set_foreign(name, None), Ok(()));
        }
        assert!(more.is_empty());
    }

    #[test]
    fn a_full_box_loses_its_oldest_comment() {
        let mut more = More::default();
        let comment = |inbox, at_ms| Comment {
            inbox,
            player: None,
            name: "Kim".into(),
            at_ms,
            text: "Hi".into(),
        };
        more.comment(comment(Inbox::Report, 0), 100);
        for at in 0..=100 {
            more.comment(comment(Inbox::Public, at), 100);
        }
        assert_eq!(more.comments.len(), 100 + 1);
        assert_eq!(more.comments[1].at_ms, 1);
    }
}
