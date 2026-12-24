//! Plot chat, and commands that do not work on a plot.

use super::at::{At, Ground};
use crate::flag::{self, Value};
use crate::plot::{Online, Plot};
use crate::view::{Here, View};

/// The plot in which alone a player's words are heard; `None`: everybody hears them. `wants` is
/// whether they have turned plot chat on, `is_free` whether they need not obey `chat.forced`.
pub fn room(
    view: &View,
    at: At,
    wants: bool,
    is_free: impl FnOnce() -> bool,
) -> Option<(Here, &Plot)> {
    let here = Ground::of(view, &at)?;
    let chat = here.area.rules.chat;
    if !chat.is_enabled || !here.is_on(flag::CHAT) {
        return None;
    }
    let is_kept = wants || chat.is_forced && !is_free();
    let plot = here.plot.filter(|_| is_kept);
    plot.map(|(_, plot)| (here.here, plot))
}

/// Whether a command does not work where a player is. `names` are all names of the command that was
/// typed, without a slash. Whoever may build there can use every command.
pub fn is_blocked(
    view: &View,
    at: At,
    player: u128,
    typed: &str,
    names: &[&str],
    online: &dyn Online,
) -> bool {
    let Some(here) = Ground::of(view, &at) else {
        return false;
    };
    let Some(Value::Words(blocked)) = here.value(flag::BLOCKED_CMDS) else {
        return false;
    };
    let may_build = here
        .plot
        .is_some_and(|(_, plot)| plot.may_build(player, online));
    !may_build && blocked.iter().any(|entry| begins_with(typed, names, entry))
}

/// Whether a typed line runs what the entry of a list names: a command, or one of several words.
fn begins_with(typed: &str, names: &[&str], entry: &str) -> bool {
    let bare = |word: &str| {
        let word = word.trim_start_matches('/');
        word.rsplit(':').next().unwrap_or(word).to_lowercase()
    };
    let mut entry = entry.split_whitespace();
    let mut typed = typed.split_whitespace();
    let (Some(command), Some(first)) = (entry.next().map(bare), typed.next().map(bare)) else {
        return false;
    };
    let is_it = command == first || names.iter().any(|name| bare(name) == command);
    is_it
        && entry.all(|word| {
            typed
                .next()
                .is_some_and(|own| own.eq_ignore_ascii_case(word))
        })
}
