//! `components.toml`: what players can choose in the menu of `/plot components`.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use soulkit::config::{self, Choice, Decimal, Id, List, Named, Section as _, Text};
use soulkit::files::{self, Problem};
use soulkit::message::Message;
use soulkit::settings;

use crate::work::Component;

/// The name of the file.
const FILE: &str = "components.toml";
/// Lines below the name of a preset.
const LINES: usize = 20;

const COMPONENT: Choice<Component> = Choice(&[
    ("main", Component::Main),
    ("floor", Component::Floor),
    ("air", Component::Air),
    ("all", Component::All),
    ("border", Component::Border),
    ("wall", Component::Wall),
    ("outline", Component::Outline),
    ("middle", Component::Middle),
]);

settings! {
    pub struct Preset {
        /// The part of the plot that gets other blocks: main, floor, air, all, border, wall, outline or
        /// middle. Nobody needs the permission for the part itself.
        component: Component = Component::Border => COMPONENT,
        /// The blocks, as behind /plot set.
        pattern: String = "stone_slab".to_owned() => Text,
        /// What it costs. Only with an economy, and where plots cost something.
        cost: f64 = 0.0 => Decimal(0.0, 1e12),
        /// The permission one needs to see and use it; empty for none.
        permission: String = String::new() => Text,
        /// What it is called in the menu.
        name: String = String::new() => Text,
        /// The item in the menu.
        icon: String = "minecraft:stone_slab".to_owned() => Id,
        /// What stands below the name.
        description: Vec<String> = Vec::new() => List(Text, LINES),
    }
}

settings! {
    /// What /plot components offers: a section for each entry, [presets.oak]. Colours in names and
    /// descriptions are written as in chat, such as <green>.
    pub struct Presets {
        presets: Named<Preset>,
    }
}

impl FromIterator<(String, Preset)> for Presets {
    fn from_iter<I: IntoIterator<Item = (String, Preset)>>(entries: I) -> Self {
        let mut all = Self::default();
        for (name, preset) in entries {
            all.presets.change(&name, |own| *own = preset);
        }
        all
    }
}

impl Presets {
    /// Reads the file in the plugin's folder, with what is wrong in it. If there is none, one with
    /// an example is written. Touches files.
    pub fn load(folder: &Path) -> (Self, Vec<Problem>) {
        let path = folder.join(FILE);
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(FILE, &text),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let example = Self::example();
                let written = files::write(&path, example.text().as_bytes());
                let problem = written.err().map(|error| Problem::failed(FILE, &error));
                (example, problem.into_iter().collect())
            }
            Err(error) => (Self::default(), vec![Problem::failed(FILE, &error)]),
        }
    }

    /// The entries by name, in the order of the menu.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Preset)> {
        self.presets.iter()
    }

    /// An entry by its name; upper and lower case do not matter.
    pub fn find(&self, name: &str) -> Option<(&str, &Preset)> {
        let mut all = self.iter();
        all.find(|(own, _)| own.eq_ignore_ascii_case(name))
    }

    /// These with others behind them, where the names are free.
    #[must_use]
    pub fn with(&self, others: &Self) -> Self {
        let mut all = self.clone();
        for (name, preset) in others.iter() {
            if self.find(name).is_none() {
                all.presets.change(name, |own| own.clone_from(preset));
            }
        }
        all
    }

    /// Those somebody has chosen: none if they are the example.
    #[must_use]
    pub fn chosen(&self) -> Self {
        if *self == Self::example() {
            Self::default()
        } else {
            self.clone()
        }
    }

    /// Adds entries to the file in the plugin's folder. The example gives way to them. Answers what
    /// went wrong. Touches files.
    pub fn add(folder: &Path, others: &Self) -> Vec<Problem> {
        let (now, problems) = Self::load(folder);
        if problems.iter().any(|problem| problem.key.is_empty()) {
            return problems;
        }
        let (file, chosen) = (folder.join(FILE), now.chosen());
        let next = chosen.with(others);
        let written = if chosen == now {
            config::change(&file, &now, &next)
        } else {
            files::write(&file, next.text().as_bytes()).map(|()| Vec::new())
        };
        match written {
            Ok(left) => left
                .into_iter()
                .map(|key| Problem {
                    key,
                    ..Problem::of(FILE, Message::new("common.config.no-place"))
                })
                .collect(),
            Err(error) => vec![Problem::failed(FILE, &error)],
        }
    }

    /// Writes a file with only these. Touches files.
    pub fn write(&self, folder: &Path) -> Result<(), Box<Problem>> {
        let written = files::write(&folder.join(FILE), self.text().as_bytes());
        written.map_err(|error| Box::new(Problem::failed(FILE, &error)))
    }

    /// The entries of a file [`write`](Self::write) has made; none without it. Touches files.
    pub fn written(folder: &Path) -> Self {
        let text = fs::read_to_string(folder.join(FILE));
        text.map_or_else(|_| Self::default(), |text| Self::parse(FILE, &text).0)
    }

    fn example() -> Self {
        let mut all = Self::default();
        all.presets.change("oak", |preset| {
            *preset = Preset {
                component: Component::Wall,
                pattern: "oak_planks".to_owned(),
                cost: 100.0,
                permission: String::new(),
                name: "<gold>Oak wall".to_owned(),
                icon: "minecraft:oak_planks".to_owned(),
                description: vec!["Wood around your plot.".to_owned()],
            };
        });
        all
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_settings, folder};

    use super::*;

    #[test]
    fn a_new_file_has_an_example_that_can_be_read() {
        check_settings::<Preset>();
        let folder = folder("presets");
        let (written, problems) = Presets::load(&folder);
        assert_eq!(problems, []);
        assert_eq!(Presets::load(&folder), (written.clone(), vec![]));
        let (name, oak) = written.find("OAK").unwrap();
        assert_eq!((name, oak.component), ("oak", Component::Wall));
        let text = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(
            text.contains("[presets.oak]") && text.contains("cost = 100"),
            "{text}"
        );
    }

    #[test]
    fn a_mistake_is_named_with_its_line() {
        let (presets, problems) = Presets::parse(FILE, "[presets.a]\ncomponent = \"roof\"");
        assert_eq!(presets.iter().count(), 1);
        assert_eq!(problems[0].line, Some(2));
    }
}
