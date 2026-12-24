//! Containers: the region files of a world, and the archive around all files.
//!
//! Both are written from public descriptions of their formats: the page on the region file format
//! of the Minecraft Wiki and PKWARE's APPNOTE.

use std::io::{self, Write};

use flate2::Compression;
use flate2::write::ZlibEncoder;

/// What a region file counts in.
const SECTOR: usize = 1 << 12;
/// The chunks of a region along one side.
const SIDE: i32 = 32;
/// So many sectors one chunk can take; a larger one gets a file of its own.
const MOST_SECTORS: usize = 255;
/// Says that a chunk is packed with zlib.
const ZLIB: u8 = 2;
/// Says that a chunk lies in a file of its own.
const ELSEWHERE: u8 = 0x80;

/// Chunks on their way into a region file.
#[derive(Debug)]
pub struct Region {
    /// Where the chunks are, then when they were written, then the chunks.
    bytes: Vec<u8>,
    seconds: u32,
}

impl Region {
    /// An empty one, written so many seconds after 1970.
    pub fn new(seconds: u32) -> Self {
        let bytes = vec![0; 2 * SECTOR];
        Self { bytes, seconds }
    }

    /// Whether there is no chunk in it.
    pub fn is_empty(&self) -> bool {
        self.bytes.len() == 2 * SECTOR
    }

    /// Adds a chunk by its coordinates in the world. Answers what has to become a file of its own
    /// since it is too large.
    pub fn add(&mut self, [x, z]: [i32; 2], content: &[u8]) -> io::Result<Option<Vec<u8>>> {
        let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(content)?;
        let packed = packed.finish()?;
        let too_large = || io::Error::from(io::ErrorKind::FileTooLarge);
        let is_large = (packed.len() + 5).div_ceil(SECTOR) > MOST_SECTORS;
        let (kind, inside) = if is_large {
            (ZLIB | ELSEWHERE, &[][..])
        } else {
            (ZLIB, &packed[..])
        };
        let first = self.bytes.len() / SECTOR;
        let length = u32::try_from(inside.len() + 1).map_err(|_| too_large())?;
        self.bytes.extend(length.to_be_bytes());
        self.bytes.push(kind);
        self.bytes.extend(inside);
        self.bytes
            .resize(self.bytes.len().next_multiple_of(SECTOR), 0);
        let count = self.bytes.len() / SECTOR - first;
        let place = u32::try_from(first << 8 | count).map_err(|_| too_large())?;
        // Both are below 32.
        let number = (x.rem_euclid(SIDE) + z.rem_euclid(SIDE) * SIDE).unsigned_abs() as usize * 4;
        self.bytes[number..number + 4].copy_from_slice(&place.to_be_bytes());
        self.bytes[SECTOR + number..SECTOR + number + 4]
            .copy_from_slice(&self.seconds.to_be_bytes());
        Ok(is_large.then_some(packed))
    }

    /// The file.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// An archive that is written from the front to the end. Its files are packed already, so it only
/// puts them one behind the other.
#[derive(Debug)]
pub struct Archive<W> {
    into: W,
    at: u64,
    count: u16,
    /// The list of all files, for the end.
    list: Vec<u8>,
}

/// The version of the format that knows folders.
const VERSION: u16 = 20;
/// Names are in UTF-8.
const UTF_8: u16 = 1 << 11;
/// The first of January 1980, midnight: the format knows no earlier day.
const TIME: [u16; 2] = [0, 0x21];

impl<W: Write> Archive<W> {
    /// Begins an archive.
    pub const fn new(into: W) -> Self {
        Self {
            into,
            at: 0,
            count: 0,
            list: Vec::new(),
        }
    }

    /// Adds a file by its name with folders.
    pub fn add(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        let too_large = |_| io::Error::from(io::ErrorKind::FileTooLarge);
        let begin = u32::try_from(self.at).map_err(too_large)?;
        let length = u32::try_from(content.len()).map_err(too_large)?;
        let mut head = Vec::with_capacity(26 + name.len());
        for number in [VERSION, UTF_8, 0, TIME[0], TIME[1]] {
            head.extend(number.to_le_bytes());
        }
        for number in [crc32fast::hash(content), length, length] {
            head.extend(number.to_le_bytes());
        }
        let bytes = u16::try_from(name.len()).map_err(too_large)?;
        head.extend(bytes.to_le_bytes());
        head.extend([0; 2]);
        for part in [&b"PK\x03\x04"[..], &head, name.as_bytes(), content] {
            self.into.write_all(part)?;
            self.at += part.len() as u64;
        }

        self.list.extend(b"PK\x01\x02");
        self.list.extend(VERSION.to_le_bytes());
        self.list.extend(&head);
        // No remark, the first disk, no attributes.
        self.list.extend([0; 10]);
        self.list.extend(begin.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count = self
            .count
            .checked_add(1)
            .ok_or(io::ErrorKind::FileTooLarge)?;
        Ok(())
    }

    /// Writes the list of the files and answers what all was written to.
    pub fn finish(mut self) -> io::Result<W> {
        let too_large = |_| io::Error::from(io::ErrorKind::FileTooLarge);
        let begin = u32::try_from(self.at).map_err(too_large)?;
        let length = u32::try_from(self.list.len()).map_err(too_large)?;
        let mut end = b"PK\x05\x06".to_vec();
        end.extend([0; 4]);
        end.extend(self.count.to_le_bytes());
        end.extend(self.count.to_le_bytes());
        end.extend(length.to_le_bytes());
        end.extend(begin.to_le_bytes());
        end.extend([0; 2]);
        self.into.write_all(&self.list)?;
        self.into.write_all(&end)?;
        Ok(self.into)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use flate2::read::ZlibDecoder;

    use super::*;

    fn number(bytes: &[u8]) -> usize {
        bytes
            .iter()
            .fold(0, |all, &byte| all << 8 | usize::from(byte))
    }

    #[test]
    fn chunks_are_found_by_the_table_of_their_region() {
        let mut region = Region::new(7);
        assert!(region.is_empty());
        // Nothing that could be packed well.
        let mut random = soulkit::testing::Rng::new(134);
        let large: Vec<u8> = (0..1 << 21)
            .map(|_| u8::try_from(random.next_u64() % 256).unwrap())
            .collect();
        assert_eq!(region.add([-1, 33], b"one").unwrap(), None);
        let alone = region.add([0, 0], &large).unwrap().unwrap();
        assert_eq!(region.add([5, 0], b"three").unwrap(), None);
        let mut unpacked = Vec::new();
        ZlibDecoder::new(&alone[..])
            .read_to_end(&mut unpacked)
            .unwrap();
        assert_eq!(unpacked, large);

        let bytes = region.into_bytes();
        assert_eq!(bytes.len(), 5 * SECTOR);
        let chunk = |place: usize| {
            let at = number(&bytes[place * 4..place * 4 + 3]) * SECTOR;
            assert_eq!(bytes[place * 4 + 3], 1);
            assert_eq!(number(&bytes[SECTOR + place * 4..][..4]), 7);
            let length = number(&bytes[at..at + 4]);
            (bytes[at + 4], &bytes[at + 5..at + 4 + length])
        };
        for (place, content) in [(31 + 32, "one"), (5, "three")] {
            let (kind, packed) = chunk(place);
            let mut text = String::new();
            ZlibDecoder::new(packed).read_to_string(&mut text).unwrap();
            assert_eq!((kind, &*text), (ZLIB, content));
        }
        assert_eq!(chunk(0), (ZLIB | ELSEWHERE, &[][..]));
    }

    #[test]
    fn an_archive_lists_its_files() {
        let mut archive = Archive::new(Vec::new());
        archive.add("a/ü.txt", b"content").unwrap();
        archive.add("b", b"").unwrap();
        let bytes = archive.finish().unwrap();
        // A local head has 30 bytes, one of the list 46, the end 22.
        let files = (30 + 8 + 7) + (30 + 1);
        assert_eq!(bytes.len(), files + (46 + 8) + (46 + 1) + 22);
        assert_eq!(&bytes[files..files + 4], b"PK\x01\x02");
        assert_eq!(&bytes[30..45], "a/ü.txtcontent".as_bytes());
        let end = &bytes[bytes.len() - 22..];
        assert_eq!((end[8], end[10]), (2, 2));
        assert_eq!(usize::from(end[16]), files);
    }
}
