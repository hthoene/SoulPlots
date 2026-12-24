//! `/plot debugallowunsafe`: lets an admin act on plots while work is running there.

use soulkit::message::Message;

use crate::{Command, PLOT, look};

pub const COMMAND: Command = Command::new(
    &["debugallowunsafe"],
    "soulplots.debugallowunsafe",
    |_, call| {
        let is_on = call.own().server.toggle_unsafe(call.player()?);
        Ok(look::done(Message::new(if is_on {
            "admin.unsafely.on"
        } else {
            "admin.unsafely.off"
        }))
        .into())
    },
)
.within(&PLOT)
.player()
.text("admin.unsafely");

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn it_goes_on_and_off() {
        let anna = Town::new().anna();
        let line = "/plot debugallowunsafe";
        assert!(lines(line, &anna)[0].starts_with("You can now change plots"));
        assert!(lines(line, &anna)[0].starts_with("Plots with work on them are closed"));
    }
}
