//! One line of `plots.log`: things with their new content, all of it or nothing.
//!
//! ```text
//! 5f0c1a2b {"plots":{"plotworld;1;1":{…},"plotworld;2;1":null}}
//! ```
//!
//! In front stands a checksum of what follows. Things have a kind and a name; the last line that
//! names one counts, and `null` takes it away. Kinds and fields nobody knows here stay as they are,
//! so a later version finds them again. A line an admin has written has no checksum.

use std::borrow::Cow;
use std::fmt::{self, Write as _};

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::error::Category;
use serde_json::value::RawValue;

/// Digits of the checksum.
const SUM: usize = 8;

/// The new content of one thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry<'a> {
    pub kind: Cow<'a, str>,
    pub name: Cow<'a, str>,
    /// JSON on one line; `None`: it is gone.
    pub content: Option<&'a str>,
}

/// Why a line cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BadLine {
    /// It ends too early or was never written to the disk: the server stopped meanwhile.
    Torn,
    /// Somebody has changed it.
    Changed,
    /// It is no JSON of the kind expected here.
    Form(String),
}

/// A line that is being put together.
#[derive(Debug, Default)]
pub(super) struct Line {
    /// The kinds with what is between their braces.
    kinds: Vec<(Cow<'static, str>, String)>,
    /// How many things are in it.
    pub count: usize,
}

impl Line {
    /// Adds the new content of something; `None`: it is gone.
    pub fn put(&mut self, kind: impl Into<Cow<'static, str>>, name: &str, content: Option<&str>) {
        let kind = kind.into();
        let at = self.kinds.iter().position(|known| known.0 == kind);
        let at = at.unwrap_or_else(|| {
            self.kinds.push((kind, String::new()));
            self.kinds.len() - 1
        });
        let text = &mut self.kinds[at].1;
        if !text.is_empty() {
            text.push(',');
        }
        text.push_str(&quoted(name));
        text.push(':');
        text.push_str(content.unwrap_or("null"));
        self.count += 1;
    }

    /// Adds everything of another line behind what is in this one.
    pub fn add(&mut self, other: Self) {
        for (kind, more) in other.kinds {
            match self.kinds.iter_mut().find(|known| known.0 == kind) {
                Some((_, text)) => {
                    text.push(',');
                    text.push_str(&more);
                }
                None => self.kinds.push((kind, more)),
            }
        }
        self.count += other.count;
    }

    /// The line with its end; `None` if nothing is in it.
    pub fn finish(self) -> Option<String> {
        let mut json = String::from("{");
        for (kind, text) in &self.kinds {
            let comma = if json.len() > 1 { "," } else { "" };
            // Writing to a string cannot fail.
            let _ = write!(json, "{comma}{}:{{{text}}}", quoted(kind));
        }
        json.push('}');
        let sum = crc32fast::hash(json.as_bytes());
        (self.count > 0).then(|| format!("{sum:08x} {json}\n"))
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Reads a line without its end. An empty one has nothing in it.
pub(super) fn read(line: &[u8]) -> Result<Vec<Entry<'_>>, BadLine> {
    // What a crash leaves of a file that has grown before it was written.
    if line.contains(&0) {
        return Err(BadLine::Torn);
    }
    let text = str::from_utf8(line).map_err(|error| match error.error_len() {
        None => BadLine::Torn,
        Some(_) => BadLine::Form(error.to_string()),
    })?;
    let text = text.trim_end_matches('\r');
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let (sum, json) = match text.split_at_checked(SUM) {
        _ if text.starts_with('{') => (None, text),
        Some((sum, rest)) if is_sum(sum) => match rest.strip_prefix(' ') {
            Some(json) => (Some(sum), json),
            None if rest.is_empty() => return Err(BadLine::Torn),
            None => return Err(BadLine::Changed),
        },
        None if is_sum(text) => return Err(BadLine::Torn),
        _ => return Err(BadLine::Changed),
    };
    let entries = serde_json::from_str::<Entries<'_>>(json);
    let entries = entries.map_err(|error| match error.classify() {
        Category::Eof => BadLine::Torn,
        _ => BadLine::Form(error.to_string()),
    })?;
    let is_as_written = |sum| {
        let own = crc32fast::hash(json.as_bytes());
        u32::from_str_radix(sum, 16) == Ok(own)
    };
    if sum.is_none_or(is_as_written) {
        Ok(entries.0)
    } else {
        Err(BadLine::Changed)
    }
}

fn is_sum(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Everything in a line, in its order.
struct Entries<'a>(Vec<Entry<'a>>);

/// The things of one kind.
struct Things<'a>(Vec<(Name<'a>, Option<&'a RawValue>)>);

/// Without a copy unless there are strokes in it.
#[derive(serde::Deserialize)]
struct Name<'a>(#[serde(borrow)] Cow<'a, str>);

impl<'de: 'a, 'a> Deserialize<'de> for Entries<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Entries<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("kinds of things in braces")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some((kind, things)) = map.next_entry::<Name<'de>, Things<'de>>()? {
                    entries.extend(things.0.into_iter().map(|(name, content)| Entry {
                        kind: kind.0.clone(),
                        name: name.0,
                        content: content.map(RawValue::get),
                    }));
                }
                Ok(Entries(entries))
            }
        }
        from.deserialize_map(All)
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for Things<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Things<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("things by their names in braces")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut things = Vec::new();
                while let Some(thing) = map.next_entry()? {
                    things.push(thing);
                }
                Ok(Things(things))
            }
        }
        from.deserialize_map(All)
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;

    fn line() -> String {
        let mut line = Line::default();
        line.put("plots", "a \"b\";1;1", Some(r#"{"owner":"é"}"#));
        line.put("later", "x", Some("[1,2]"));
        line.put("plots", "a;2;1", None);
        line.finish().unwrap()
    }

    #[test]
    fn a_line_is_read_as_it_was_written() {
        let line = line();
        let json = r#"{"plots":{"a \"b\";1;1":{"owner":"é"},"a;2;1":null},"later":{"x":[1,2]}}"#;
        assert_eq!(&line[9..], format!("{json}\n"));
        let entry = |kind: &'static str, name: &'static str, content| Entry {
            kind: kind.into(),
            name: name.into(),
            content,
        };
        let expected = vec![
            entry("plots", "a \"b\";1;1", Some(r#"{"owner":"é"}"#)),
            entry("plots", "a;2;1", None),
            entry("later", "x", Some("[1,2]")),
        ];
        let line = line.trim_end();
        assert_eq!(read(line.as_bytes()), Ok(expected.clone()));
        // An admin has written it.
        assert_eq!(read(json.as_bytes()), Ok(expected));
        assert_eq!(read(b""), Ok(vec![]));
        assert_eq!(Line::default().finish(), None);
    }

    #[test]
    fn a_torn_line_is_told_from_a_changed_one() {
        let line = line();
        let line = line.trim_end().as_bytes();
        for end in 1..line.len() {
            assert_eq!(read(&line[..end]), Err(BadLine::Torn), "{end}");
        }
        let mut lost = line.to_vec();
        lost[20..].fill(0);
        assert_eq!(read(&lost), Err(BadLine::Torn));
        let text = str::from_utf8(line).unwrap();
        for changed in [
            text.replace("[1,2]", "[1,3]"),
            text.replacen(' ', "", 1),
            format!("x{text}"),
            "nonsense".to_owned(),
        ] {
            assert_eq!(read(changed.as_bytes()), Err(BadLine::Changed), "{changed}");
        }
        for wrong in [text.replace("null", "nil"), text.replace("[1,2]}", "]")] {
            let read = read(wrong.as_bytes());
            assert!(matches!(read, Err(BadLine::Form(_))), "{wrong}: {read:?}");
        }
    }

    #[test]
    fn a_line_with_anything_changed_is_never_taken_for_a_good_one() {
        let good = line();
        let good = good.trim_end().as_bytes();
        let expected = read(good).unwrap();
        let mut random = Rng::new(11);
        for _ in 0..5000 {
            let mut bad = good.to_vec();
            for _ in 0..=random.below(3) {
                let at = random.below(u32::try_from(bad.len()).unwrap()) as usize;
                bad[at] = u8::try_from(random.below(256)).unwrap();
            }
            if let Ok(entries) = read(&bad) {
                assert_eq!(entries, expected, "{}", String::from_utf8_lossy(&bad));
            }
        }
    }
}
