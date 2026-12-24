//! About the plot itself. Section 7.5.

use super::Kind;
use super::list::{About, flags};

flags! {
    after super::visit::END;
    /// Shown by the command info.
    DESCRIPTION = About::new("description", Kind::Text);
    /// The plot is for sale.
    PRICE = About::new("price", Kind::Decimal);
    /// Strangers learn nothing from the command info.
    HIDE_INFO = About::off("hide-info").guests();
    /// Nobody edits with SoulEdit.
    NO_WORLDEDIT = About::off("no-worldedit");
    /// The plot belongs to the server.
    SERVER_PLOT = About::off("server-plot");
    /// The plot does not expire, for a time or forever.
    KEEP = About::new("keep", Kind::Until);
    /// Since when the plot is marked as done.
    DONE = About::new("done", Kind::Moment).internal();
    /// What an analysis of the plot has found.
    ANALYSIS = About::new("analysis", Kind::Text).internal();
}
