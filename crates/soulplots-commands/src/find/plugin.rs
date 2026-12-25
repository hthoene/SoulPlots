//! `/plot plugin`: which build of the plugin runs on which server, and what it is.

use soulkit::message::{Click, Message, Tone};

use crate::{Command, PLOT};

const LINK: &str = env!("CARGO_PKG_REPOSITORY");

pub const COMMAND: Command = Command::new(&["plugin", "version"], "soulplots.use", |_, call| {
    let value = |text: String| Message::text(text).tone(Tone::Value);
    let about = call.about();
    let version = Message::new("find.plugin.version")
        .arg(value(about.version))
        .arg(value(about.format.to_string()))
        .arg(value(about.server));
    let link = Message::text(LINK).tone(Tone::Accent).click(Click::Copy(LINK.to_owned()));
    Ok(vec![
        version,
        Message::new("find.plugin.about"),
        Message::new("find.plugin.link").arg(link),
    ]
    .into())
})
.within(&PLOT)
.text("find.plugin");

#[cfg(test)]
mod tests {
    use soulkit::testing::type_line;

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_names_version_build_and_server_to_those_with_the_permission() {
        let mut anna = Town::new().anna();
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        for line in ["/plot plugin", "/soulplots version", "/p plugin", "/plots version"] {
            let told = typed(line, &anna);
            assert_eq!(
                told[0],
                "SoulPlots 1.2.3 (native) on Soulshale 0.1.0 for Minecraft 26.4.1"
            );
            assert_eq!(told[2], "Source and guides: https://github.com/hthoene/SoulPlots");
        }
        anna = anna.without("soulplots.use");
        assert_eq!(typed("/plot plugin", &anna), ["Unknown command."]);
    }
}
