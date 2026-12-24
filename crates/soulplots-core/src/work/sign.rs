//! The signs of claimed plots.

use souledit_core::common::nbt::{Compound, EncodedCompound, Tag};
use souledit_core::common::section::{BlockEntity, SectionContent};
use souledit_core::common::state::StateId;
use souledit_core::world::OldWorld;
use soulkit::palette::{Color, Style};
use soulkit::pos::{BlockPos, ChunkPos};

use super::site::Columns;
use crate::blank::{Blank, Cover, columns as single, layers};

/// The lines of a sign.
pub type SignText = [SignLine; 4];

/// The most letters of a line's words, and of the value in it.
const MOST: usize = 384;

/// A line of a sign: pieces of text, each with its look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignLine(Vec<(String, Style)>);

impl SignLine {
    /// Stands in the words of a line where its value belongs.
    pub const VALUE: char = '\0';

    /// These words in one look, and the value in another wherever [`VALUE`](Self::VALUE) stands.
    pub fn new(words: &str, look: Style, value: &str, value_look: Style) -> Self {
        let cut = |text: &str| -> String { text.chars().take(MOST).collect() };
        let (words, value) = (cut(words), cut(value));
        let mut pieces = Vec::new();
        for (index, words) in words.split(Self::VALUE).enumerate() {
            if index > 0 {
                pieces.push((value.clone(), value_look));
            }
            pieces.push((words.to_owned(), look));
        }
        pieces.retain(|(text, _)| !text.is_empty());
        Self(pieces)
    }

    /// The line exactly as the game stores it. In another form it would count as changed each time
    /// it is written, and the work would wait for a chunk the server has no reason to save.
    fn into_tag(self) -> Tag {
        let mut pieces: Vec<_> = self.0.into_iter().map(piece).collect();
        match pieces.len() {
            0 => Tag::String(String::new()),
            1 => pieces.remove(0),
            _ => Tag::Compound(Compound::from_iter([
                (Box::from("text"), Tag::String(String::new())),
                (Box::from("extra"), Tag::List(pieces)),
            ])),
        }
    }
}

/// Without a look it is a plain string, and the digits of a colour are capitals.
fn piece((text, look): (String, Style)) -> Tag {
    if look == Style::NONE {
        return Tag::String(text);
    }
    let mut piece = Compound::from_iter([(Box::from("text"), Tag::String(text))]);
    if let Some(color) = look.color {
        let color = match color {
            Color::Rgb(_) => color.to_string().to_uppercase(),
            _ => color.to_string(),
        };
        piece.insert("color", Tag::String(color));
    }
    if look.is_bold {
        piece.insert("bold", Tag::Byte(1));
    }
    Tag::Compound(piece)
}

/// The places of signs, each with its text or with what belongs there without a sign.
#[derive(Debug, Default)]
pub(super) struct Signs(Vec<(BlockPos, Option<EncodedCompound>)>);

impl Signs {
    /// Hangs up a sign, or takes one down.
    pub fn put_at(&mut self, at: BlockPos, text: Option<SignText>) {
        let data = text.and_then(|text| {
            let compound = |name: &str, value| Compound::from_iter([(Box::from(name), value)]);
            let lines = Tag::List(text.into_iter().map(SignLine::into_tag).collect());
            let side = Tag::Compound(compound("messages", lines));
            // Four short texts always fit.
            EncodedCompound::new(&compound("front_text", side)).ok()
        });
        self.0.push((at, data));
    }

    pub fn chunks(&self) -> impl Iterator<Item = [i32; 2]> {
        self.0.iter().map(|(at, _)| [at.x >> 4, at.z >> 4])
    }

    /// Writes those in a chunk. A sign that has to go is taken down only if there is one.
    pub fn put(
        &self,
        at: ChunkPos,
        columns: &Columns,
        blank: &Blank,
        old: &dyn OldWorld,
        new: &mut [SectionContent],
    ) {
        let Some(sign) = blank.sign() else { return };
        for (place, data) in &self.0 {
            let section = place.section();
            if section.chunk() != at {
                continue;
            }
            let Some(new) = new.iter_mut().find(|new| new.y == section.y) else {
                continue;
            };
            let (column, block) = (columns.of(*place), place.index());
            if let Some(data) = data {
                if column.now != Cover::Plot {
                    new.blocks.set(block, sign);
                    let data = data.clone();
                    new.block_entities.push(BlockEntity { block, data });
                }
                continue;
            }
            let before = old.section(section).map(|old| old.blocks.get(block));
            if before != Some(sign) || new.blocks.get(block) != StateId::KEEP {
                continue;
            }
            // Signs hang only over roads, joined ones that are still as they were included.
            let mut only = layers(section, place.y, place.y);
            only.intersect(&single(|at| at == block.get() % 256));
            blank.fill_as(Cover::Road, section, &only, new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_of_a_line_has_its_look() {
        let (gold, gray) = (Style::of(Color::Gold), Style::of(Color::Gray));
        let part = |text: &str, color: &str| {
            Tag::Compound(Compound::from_iter([
                (Box::from("text"), Tag::String(text.to_owned())),
                (Box::from("color"), Tag::String(color.to_owned())),
            ]))
        };
        let id = SignLine::new("ID: \0", gold, "1;2", gray).into_tag();
        let parts = Tag::List(vec![part("ID: ", "gold"), part("1;2", "gray")]);
        let expected = Compound::from_iter([
            (Box::from("text"), Tag::String(String::new())),
            (Box::from("extra"), parts),
        ]);
        assert_eq!(id, Tag::Compound(expected));

        let name = SignLine::new("\0", gold, "Anna", gray).into_tag();
        assert_eq!(name, part("Anna", "gray"));

        let own = SignLine::new("Owner:", Style::of(Color::Rgb(0xff_aa_01)).bold(), "", gray);
        let Tag::Compound(mut own) = own.into_tag() else {
            panic!("no compound")
        };
        assert_eq!(own.remove("bold"), Some(Tag::Byte(1)));
        assert_eq!(Tag::Compound(own), part("Owner:", "#FFAA01"));
    }

    #[test]
    fn a_line_without_a_look_is_a_plain_string() {
        let string = |text: &str| Tag::String(text.to_owned());
        let gray = Style::of(Color::Gray);
        // Nobody knows the name of an owner who has never been here.
        let nobody = SignLine::new("\0", gray, "", gray).into_tag();
        assert_eq!(nobody, string(""));
        let plain = SignLine::new("Claimed", Style::NONE, "", gray).into_tag();
        assert_eq!(plain, string("Claimed"));
        let Tag::Compound(both) = SignLine::new("ID: \0", Style::NONE, "1;2", gray).into_tag()
        else {
            panic!("no compound")
        };
        let Some(Tag::List(parts)) = both.get("extra") else {
            panic!("no pieces")
        };
        assert_eq!(parts[0], string("ID: "));
    }
}
