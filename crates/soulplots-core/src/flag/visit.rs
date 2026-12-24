//! Coming, going and being there. Section 7.4.

use super::Kind;
use super::list::{About, flags};

const GAME_MODES: Kind = Kind::Choice(&[
    &["survival", "0"],
    &["creative", "1"],
    &["adventure", "2"],
    &["spectator", "3"],
]);

flags! {
    after super::everybody::END;
    /// A message on entering.
    GREETING = About::new("greeting", Kind::Text);
    /// A message on leaving.
    FAREWELL = About::new("farewell", Kind::Text);
    /// The title and the line below it on entering, both in quotes.
    PLOT_TITLE = About::new("plot-title", Kind::TwoTexts);
    /// Whether a title is shown on entering; none: as the server's settings say.
    TITLES = About::new("titles", Kind::Choice(&[&["none"], &["true"], &["false"]]));
    /// Owners are told who comes.
    NOTIFY_ENTER = About::off("notify-enter");
    /// Owners are told who goes.
    NOTIFY_LEAVE = About::off("notify-leave");
    /// The game mode of everybody here.
    GAMEMODE = About::new("gamemode", GAME_MODES);
    /// The game mode of strangers here.
    GUEST_GAMEMODE = About::new("guest-gamemode", GAME_MODES).guests();
    /// Whether one can fly.
    FLY = About::new("fly", Kind::Choice(&[
        &["default"], &["enabled", "true"], &["disabled", "false"],
    ]));
    /// The time of day players see.
    TIME = About::new("time", Kind::Whole);
    /// The weather players see.
    WEATHER = About::new("weather", Kind::Choice(&[&["clear"], &["rain"]]));
    /// The disc that is played.
    MUSIC = About::new("music", Kind::Item);
    /// Food every so many seconds.
    FEED = About::new("feed", Kind::Interval);
    /// Health every so many seconds.
    HEAL = About::new("heal", Kind::Interval);
    /// Nobody but owners can leave.
    DENY_EXIT = About::off("deny-exit");
    /// Strangers near an owner or a member are pushed away.
    FORCEFIELD = About::off("forcefield");
    /// Strangers may visit by command.
    UNTRUSTED_VISIT = About::on("untrusted-visit").guests();
    /// Who cannot teleport here.
    DENY_TELEPORT = About::new("deny-teleport", Kind::Choice(&[
        &["members"], &["nonmembers"], &["trusted"], &["nontrusted"], &["nonowners"],
    ]));
    /// No portals are made.
    DENY_PORTALS = About::off("deny-portals");
    /// Nobody travels through portals.
    DENY_PORTAL_TRAVEL = About::off("deny-portal-travel");
    /// Commands strangers cannot use here.
    BLOCKED_CMDS = About::new("blocked-cmds", Kind::Words).guests();
    /// Plot chat is allowed.
    CHAT = About::on("chat");
}
