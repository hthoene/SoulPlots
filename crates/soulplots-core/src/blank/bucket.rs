//! Texts that name blocks: `stone,grass_block` in equal parts, `stone:50,grass_block:30` by
//! weight, `50%stone,30%##wool` as in patterns of SoulEdit.

use souledit_core::parse::Context;
use souledit_core::pattern::{self, Pattern};

/// The blocks of a text. They depend on nothing but the place. An error is the text from the
/// mistake on.
pub fn parse(text: &str, context: &Context) -> Result<Box<dyn Pattern>, String> {
    let entries = entries(text);
    let is_alone = entries.len() == 1;
    let mut pattern = String::with_capacity(text.len());
    // Where each entry begins, in the pattern and in the text.
    let mut starts = Vec::with_capacity(entries.len());
    for (at, entry) in entries {
        let (blocks, weight) = split_weight(entry);
        // Everything else a pattern can be asks for the world, a player or a selection.
        let first = without_share(blocks).trim_start();
        if !first.starts_with("##") && !first.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            return Err(text[at..].to_owned());
        }
        if !starts.is_empty() {
            pattern.push(',');
        }
        starts.push((pattern.len(), at));
        if let Some(weight) = weight.filter(|_| !is_alone) {
            pattern.push_str(weight);
            pattern.push('%');
        }
        pattern.push_str(blocks.trim());
    }
    pattern::parse(&pattern, context).map_err(|error| {
        let before = starts
            .iter()
            .rev()
            .find(|(start, _)| *start <= error.at.start);
        text[before.map_or(0, |&(_, at)| at)..]
            .trim_start()
            .to_owned()
    })
}

/// The parts between commas, except those inside brackets, each with its place.
fn entries(text: &str) -> Vec<(usize, &str)> {
    let (mut entries, mut start, mut depth) = (Vec::new(), 0, 0_u32);
    for (at, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                entries.push((start, &text[start..at]));
                start = at + 1;
            }
            _ => {}
        }
    }
    entries.push((start, &text[start..]));
    entries
}

/// The blocks and, if it ends like `:50`, the weight.
fn split_weight(entry: &str) -> (&str, Option<&str>) {
    let split = entry.trim_end().rsplit_once(':');
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    match split {
        Some((blocks, weight)) if is_number(weight) => (blocks, Some(weight)),
        _ => (entry, None),
    }
}

/// An entry without the `50%` in front of it.
fn without_share(entry: &str) -> &str {
    let end = entry.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ' '));
    let rest = &entry[end.unwrap_or(0)..];
    rest.strip_prefix('%').unwrap_or(entry)
}
