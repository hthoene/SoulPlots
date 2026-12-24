//! What is said when somebody comes or goes.

use super::at::{At, Ground};
use crate::flag::{self, Value};
use crate::plot::{Plot, Standing};
use crate::settings::Titles;
use crate::view::{AreaNo, View};

/// What a player reads on the way from one place to another, and who else hears of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said<'a> {
    /// The farewell of the plot they leave, with that plot.
    pub farewell: Option<(&'a Plot, &'a str)>,
    /// The greeting of the plot they come to, with that plot.
    pub greeting: Option<(&'a Plot, &'a str)>,
    /// The title they see.
    pub title: Option<Title<'a>>,
    /// The plot they leave, if its owners want to know.
    pub left: Option<(AreaNo, &'a Plot)>,
    /// The plot they come to, if its owners want to know.
    pub entered: Option<(AreaNo, &'a Plot)>,
}

/// A title and the line below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Title<'a> {
    /// What the flag `plot-title` says.
    Own(&'a [Box<str>; 2]),
    /// The name of the plot and its owner.
    Usual(&'a Plot),
}

/// What is said when a player has got from one place to another that is not
/// [alike](At::is_alike). Whether the player wants to see titles, only the caller knows.
pub fn said<'a>(
    view: &'a View,
    from: Option<At>,
    to: At,
    player: u128,
    titles: &Titles,
) -> Said<'a> {
    let from = from.and_then(|from| Ground::of(view, &from));
    let to = Ground::of(view, &to);
    let line = |ground: Option<Ground<'a>>, flag| {
        let (_, plot) = ground?.plot?;
        Some((plot, ground?.text(flag)?)).filter(|(_, text)| !text.trim().is_empty())
    };
    let told = |ground: Option<Ground<'a>>, flag| {
        let ground = ground.filter(|ground| ground.is_on(flag))?;
        let (_, plot) = ground.plot?;
        (ground.standing(player) != Standing::Owner).then_some((ground.here.area, plot))
    };
    Said {
        farewell: line(from, flag::FAREWELL),
        greeting: line(to, flag::GREETING),
        title: to.and_then(|to| title(&to, titles)),
        left: told(from, flag::NOTIFY_LEAVE),
        entered: told(to, flag::NOTIFY_ENTER),
    }
}

/// The title of a plot, if it shows one. A plot without an owner never does.
fn title<'a>(there: &Ground<'a>, titles: &Titles) -> Option<Title<'a>> {
    let (_, plot) = there.plot?;
    let is_shown = match there.choice(flag::TITLES) {
        Some("true") => true,
        Some("false") => false,
        _ => titles.display_titles,
    };
    if !is_shown {
        return None;
    }
    if let Some(Value::TwoTexts(own)) = there.value(flag::PLOT_TITLE) {
        return Some(Title::Own(own));
    }
    let is_usual = !plot.is_of_server() || titles.display_default_on_server_plot;
    is_usual.then_some(Title::Usual(plot))
}
