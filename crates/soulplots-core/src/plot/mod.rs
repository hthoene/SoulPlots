//! A plot: one record, also for a merged one.
//!
//! | File | For |
//! |---|---|
//! | `record` | [`Plot`], and [`Lot`]: one id of it with its own owner |
//! | `shape` | which ids and joins make one plot, and joining two of them |
//! | `members` | [`Members`]: who is added, trusted, denied, and [`Online`] |
//! | `more` | [`More`]: what is rarely read, such as the name, home, ratings, comments |
//! | `any` | [`AnyFlag`]: a flag of ours or of another plugin |
//!
//! ```
//! use soulplots_core::grid::PlotId;
//! use soulplots_core::plot::{Plot, Role, Standing};
//!
//! let mut plot = Plot::new(PlotId::new(1, 1), 7, 0);
//! plot.members.put(8, Role::Added).unwrap();
//! assert_eq!(plot.standing(7), Standing::Owner);
//! assert_eq!(plot.standing(8), Standing::Added);
//! // Added players build only while an owner is online.
//! assert!(plot.may_build(8, &|player| player == 7));
//! assert!(!plot.may_build(8, &|_| false));
//! ```

mod any;
mod members;
mod more;
mod record;
mod shape;

pub use any::{AnyFlag, NotSet, Whose};
pub use members::{MAX_MEMBERS, Members, Online, Role, Standing, TooManyMembers};
pub(crate) use more::check_name;
pub use more::{Comment, Home, Inbox, MAX_COMMENTS, More, NameError, Rating, TooLarge};
pub use record::{Lot, Plot};
pub use shape::ShapeError;
