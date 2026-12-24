//! What the menu of `/plot components` offers, as the original's `components.yml` has it: a list
//! without names. Ours have one, which players can type.

use std::collections::BTreeSet;

use soulkit::config::{Rule as _, Text};
use soulkit::files::Problem;
use soulkit::foreign::{Entry, Foreign, Value, with};
use soulkit::message::Message;

use crate::settings::Preset;
use crate::work::{Tables, parse_blocks};

/// Without these an entry would do something else.
const NEEDED: [&str; 2] = ["component", "pattern"];

/// The entries that can be used here, with a name for each.
pub(super) fn read(
    old: &Foreign,
    tables: &Tables,
    lost: &mut Vec<Problem>,
) -> Vec<(String, Preset)> {
    let list = old.entries().iter().find(|entry| entry.key == "presets");
    let Some((Value::List(list), line)) = list.map(|entry| (&entry.value, entry.line)) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (value, number) in list.iter().zip(1..) {
        let key = format!("presets.{number}");
        let entries = match value {
            Value::Map(entries) => &**entries,
            _ => &[],
        };
        let line = entries.first().map_or(line, |entry| entry.line);
        let mut tell = |key: &str, line, what| lost.push(old.problem(key, line, what));
        let preset = preset(entries, |entry, what| {
            tell(&format!("{key}.{}", entry.key), entry.line, what);
        });
        let Some(preset) = preset else {
            tell(&key, line, Message::new("import.preset.unusable"));
            continue;
        };
        if let Err(wrong) = parse_blocks(&preset.pattern, 0, tables, None) {
            let what = Message::new("import.preset.blocks").arg(wrong.0);
            tell(&key, line, what);
            continue;
        }
        found.push(preset);
    }
    let names = names(&found);
    names.into_iter().zip(found).collect()
}

/// One entry; `None` if it does not say what it does.
fn preset(entries: &[Entry], mut wrong: impl FnMut(&Entry, Message)) -> Option<Preset> {
    let mut preset = Preset::default();
    let mut needed = NEEDED.to_vec();
    for entry in entries {
        let written = match &entry.value {
            Value::Nothing => continue,
            Value::List(lines) => {
                let lines = lines.iter().filter_map(Value::text);
                let lines: Vec<_> = lines.map(|line| Text.write(&line.to_owned())).collect();
                vec![format!("[{}]", lines.join(", "))]
            }
            value => {
                let text = value.shown();
                let quoted = |text: String| Text.write(&text);
                vec![quoted(text.clone()), quoted(text.to_lowercase()), text]
            }
        };
        let next = written
            .iter()
            .find_map(|value| with(&preset, &entry.key, value));
        if let Some(next) = next {
            preset = next;
            needed.retain(|key| *key != entry.key);
        } else {
            let what = Message::new("common.foreign.wrong").arg(entry.value.shown());
            wrong(entry, what);
        }
    }
    // As with all permissions of the original.
    if let Some(rest) = preset.permission.strip_prefix("plots.") {
        preset.permission = format!("soulplots.{rest}");
    }
    needed.is_empty().then_some(preset)
}

/// Names from what the entries are called in the menu. They stand there in the order of their names,
/// so numbers in front keep the order of the list if it is another one.
fn names(presets: &[Preset]) -> Vec<String> {
    let mut used = BTreeSet::new();
    let mut names = Vec::new();
    for preset in presets {
        let plain = plain(&preset.name);
        let plain = if plain.is_empty() {
            preset.component.name().to_owned()
        } else {
            plain
        };
        let more = (2..).map(|number| format!("{plain}-{number}"));
        let mut free = std::iter::once(plain.clone()).chain(more);
        let name = free.find(|name| used.insert(name.clone()));
        names.extend(name);
    }
    if names.is_sorted() {
        return names;
    }
    let wide = names.len().to_string().len();
    let names = names.iter().zip(1..);
    let names = names.map(|(name, number): (_, usize)| format!("{number:0wide$}-{name}"));
    names.collect()
}

/// The letters of a text without its markup, with `-` between the words.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '<' => drop(letters.find(|letter| *letter == '>')),
            '&' => drop(letters.next()),
            letter if letter.is_ascii_alphanumeric() => plain.push(letter.to_ascii_lowercase()),
            _ if !plain.is_empty() && !plain.ends_with('-') => plain.push('-'),
            _ => {}
        }
    }
    plain.trim_end_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blank;
    use crate::work::Component;

    /// The first entry is the one the original writes by itself.
    const FILE: &str = "\
presets:
- component: floor
  cost: 0.0
  pattern: 'andesite'
  name: <rainbow:2>Disco Floor</rainbow>
  icon: yellow_wool
  description:
  - <gold>Spice up your plot floor</gold>
  permission: ''
- {component: WALL, pattern: STONE, cost: 12.5, name: '&6Bare!', permission: plots.vip}
- {component: roof, pattern: stone}
- {component: wall, pattern: no_such_block}
";

    #[test]
    fn entries_get_names_and_keep_their_order() {
        let old = Foreign::read("components.yml", FILE).unwrap();
        let mut lost = Vec::new();
        let presets = read(&old, &blank::tables(), &mut lost);
        let names: Vec<_> = presets.iter().map(|(name, _)| &**name).collect();
        assert_eq!(names, ["1-disco-floor", "2-bare"]);
        let [(_, disco), (_, bare)] = &presets[..] else {
            panic!("{presets:?}")
        };
        assert_eq!(
            (disco.component, &*disco.pattern),
            (Component::Floor, "andesite")
        );
        assert_eq!(disco.name, "<rainbow:2>Disco Floor</rainbow>");
        assert_eq!(disco.description, ["<gold>Spice up your plot floor</gold>"]);
        assert_eq!((bare.component, bare.cost), (Component::Wall, 12.5));
        assert_eq!(bare.permission, "soulplots.vip");
        let keys: Vec<_> = lost.iter().map(|problem| &*problem.key).collect();
        assert_eq!(keys, ["presets.3.component", "presets.3", "presets.4"]);
    }
}
