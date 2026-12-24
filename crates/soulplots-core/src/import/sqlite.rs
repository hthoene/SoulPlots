//! Reads whole tables of an `SQLite` file, as its published format describes them: one page at a time,
//! never writing, and with bounds on everything the file says about itself.

use std::io::{self, Read, Seek, SeekFrom};

use soulkit::message::Message;

/// The bytes at the beginning of each file.
const MAGIC: &[u8; 16] = b"SQLite format 3\0";
/// Bytes of the header in front of the first page's own.
const HEADER: usize = 100;
/// The longest row that is read.
const MAX_ROW: usize = 4 << 20;
/// Columns of one table.
const MAX_COLUMNS: usize = 200;

/// An open file.
#[derive(Debug)]
pub struct Database<R> {
    file: R,
    /// Bytes of a page.
    page: usize,
    /// Those that hold something.
    usable: usize,
    pages: u32,
    tables: Vec<Table>,
}

#[derive(Clone, Debug)]
struct Table {
    name: String,
    /// Its first page.
    root: u32,
    columns: Vec<String>,
    /// The column that is the number of the row, which stands apart.
    number: Option<usize>,
}

/// What stands in a column of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell<'a> {
    /// Nothing, or nothing that can be read.
    Nothing,
    /// A whole number.
    Whole(i64),
    /// A number with a point.
    Decimal(f64),
    /// A text.
    Text(&'a str),
    /// Anything else.
    Bytes(&'a [u8]),
}

impl<'a> Cell<'a> {
    /// The whole number, also from a text.
    pub fn whole(self) -> Option<i64> {
        match self {
            Self::Whole(number) => Some(number),
            Self::Text(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    /// The text.
    pub const fn text(self) -> Option<&'a str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

fn damaged(what: &'static str) -> Message {
    Message::new("import.database.damaged").arg(what)
}

#[allow(clippy::needless_pass_by_value, reason = "for map_err")]
fn failed(error: io::Error) -> Message {
    Message::new("import.database.failed").arg(error.to_string())
}

fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk().copied()
}

fn short(bytes: &[u8], at: usize) -> Option<usize> {
    number(bytes, at).map(|two| u16::from_be_bytes(two).into())
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    number(bytes, at).map(u32::from_be_bytes)
}

/// Takes a number of 1 to 9 bytes from the front.
fn varint(bytes: &mut &[u8]) -> Option<i64> {
    let mut value = 0_u64;
    for at in 0..9 {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        if at == 8 {
            value = value << 8 | u64::from(byte);
        } else {
            value = value << 7 | u64::from(byte & 0x7F);
            if byte < 0x80 {
                break;
            }
        }
    }
    Some(value.cast_signed())
}

fn length(bytes: &mut &[u8]) -> Option<usize> {
    varint(bytes).and_then(|length| usize::try_from(length).ok())
}

impl<R: Read + Seek> Database<R> {
    /// Reads which tables there are.
    pub fn open(mut file: R) -> Result<Self, Message> {
        let len = file.seek(SeekFrom::End(0)).map_err(failed)?;
        let mut header = [0; HEADER];
        file.rewind().map_err(failed)?;
        file.read_exact(&mut header)
            .map_err(|_| Message::new("import.database.other"))?;
        if !header.starts_with(MAGIC) {
            return Err(Message::new("import.database.other"));
        }
        let page = match short(&header, 16) {
            Some(1) => 65536,
            Some(size @ 512..) if size.is_power_of_two() => size,
            _ => return Err(damaged("page size")),
        };
        // 0 in a file without any table, 1 for UTF-8.
        if long(&header, 56).is_none_or(|encoding| encoding > 1) {
            return Err(Message::new("import.database.encoding"));
        }
        let pages = len / page as u64;
        let mut database = Self {
            file,
            page,
            usable: page - usize::from(header[20]),
            pages: u32::try_from(pages).map_err(|_| damaged("length"))?,
            tables: Vec::new(),
        };
        if database.usable < 480 {
            return Err(damaged("page size"));
        }
        let columns = ["type", "name", "rootpage", "sql"];
        let schema = Table {
            name: String::new(),
            root: 1,
            columns: ["type", "name", "tbl_name", "rootpage", "sql"]
                .map(str::to_owned)
                .into(),
            number: None,
        };
        let mut tables = Vec::new();
        database.rows(&schema, columns, |[kind, name, root, sql]| {
            let root = root.whole().and_then(|root| u32::try_from(root).ok());
            if let (Some("table"), Some(name), Some(root), Some(sql)) =
                (kind.text(), name.text(), root, sql.text())
            {
                tables.extend(Table::read(name, root, sql));
            }
        })?;
        database.tables = tables;
        Ok(database)
    }

    /// Whether there is this table.
    pub fn has(&self, table: &str) -> bool {
        self.table(table).is_some()
    }

    fn table(&self, name: &str) -> Option<&Table> {
        let mut tables = self.tables.iter();
        tables.find(|table| table.name.eq_ignore_ascii_case(name))
    }

    /// Goes through all rows of a table in the order of their numbers. A column it does not have, and
    /// the whole table if there is none, has nothing in it.
    pub fn read<const N: usize>(
        &mut self,
        table: &str,
        columns: [&str; N],
        each: impl FnMut([Cell<'_>; N]),
    ) -> Result<(), Message> {
        match self.table(table).cloned() {
            Some(table) => self.rows(&table, columns, each),
            None => Ok(()),
        }
    }

    fn rows<const N: usize>(
        &mut self,
        table: &Table,
        columns: [&str; N],
        mut each: impl FnMut([Cell<'_>; N]),
    ) -> Result<(), Message> {
        let places = columns.map(|column| {
            let mut columns = table.columns.iter();
            columns.position(|own| own.eq_ignore_ascii_case(column))
        });
        let mut open = vec![table.root];
        let (mut page, mut row) = (Vec::new(), Vec::new());
        // No page is needed twice, so more of them are a ring.
        let mut left = self.pages;
        while let Some(next) = open.pop() {
            self.load(next, &mut left, &mut page)?;
            let start = if next == 1 { HEADER } else { 0 };
            let kind = page.get(start).copied();
            let count = short(&page, start + 3).ok_or_else(|| damaged("page"))?;
            let is_leaf = match kind {
                Some(13) => true,
                Some(5) => false,
                _ => return Err(damaged("kind of page")),
            };
            let list = start + if is_leaf { 8 } else { 12 };
            if !is_leaf {
                open.extend(long(&page, start + 8));
            }
            let places_of_cells = (0..count).map(|cell| short(&page, list + 2 * cell));
            if !is_leaf {
                let children: Option<Vec<_>> =
                    places_of_cells.rev().map(|at| long(&page, at?)).collect();
                open.extend(children.ok_or_else(|| damaged("page"))?);
                continue;
            }
            for at in places_of_cells {
                let cell = at.and_then(|at| page.get(at..self.usable));
                let mut cell = cell.ok_or_else(|| damaged("row"))?;
                let len = length(&mut cell).ok_or_else(|| damaged("row"))?;
                let own = varint(&mut cell).ok_or_else(|| damaged("row"))?;
                if len > MAX_ROW {
                    return Err(damaged("length of a row"));
                }
                self.whole_row(cell, len, &mut left, &mut row)?;
                let cells = split(&row, table.columns.len()).ok_or_else(|| damaged("row"))?;
                each(places.map(|place| match place {
                    Some(place) if Some(place) == table.number => Cell::Whole(own),
                    Some(place) => cells.get(place).copied().unwrap_or(Cell::Nothing),
                    None => Cell::Nothing,
                }));
            }
        }
        Ok(())
    }

    /// Reads one page.
    fn load(&mut self, page: u32, left: &mut u32, into: &mut Vec<u8>) -> Result<(), Message> {
        *left = left
            .checked_sub(1)
            .ok_or_else(|| damaged("order of pages"))?;
        if page == 0 || page > self.pages {
            return Err(damaged("number of a page"));
        }
        into.resize(self.page, 0);
        let at = u64::from(page - 1) * self.page as u64;
        self.file.seek(SeekFrom::Start(at)).map_err(failed)?;
        self.file.read_exact(into).map_err(failed)
    }

    /// Puts together a row that may go on on pages of its own.
    fn whole_row(
        &mut self,
        cell: &[u8],
        len: usize,
        left: &mut u32,
        row: &mut Vec<u8>,
    ) -> Result<(), Message> {
        let most = self.usable - 35;
        let here = if len <= most {
            len
        } else {
            let least = (self.usable - 12) * 32 / 255 - 23;
            let fitting = least + (len - least) % (self.usable - 4);
            if fitting <= most { fitting } else { least }
        };
        row.clear();
        row.extend_from_slice(cell.get(..here).ok_or_else(|| damaged("row"))?);
        if here == len {
            return Ok(());
        }
        let mut next = long(cell, here).ok_or_else(|| damaged("row"))?;
        let mut page = Vec::new();
        while row.len() < len {
            self.load(next, left, &mut page)?;
            next = long(&page, 0).unwrap_or_default();
            let part = (len - row.len()).min(self.usable - 4);
            row.extend_from_slice(&page[4..4 + part]);
        }
        Ok(())
    }
}

/// The columns of a row.
fn split(row: &[u8], count: usize) -> Option<Vec<Cell<'_>>> {
    let mut cells = Vec::with_capacity(count);
    let mut kinds = row;
    let header = length(&mut kinds)?;
    let used = row.len() - kinds.len();
    let mut kinds = kinds.get(..header.checked_sub(used)?)?;
    let mut rest = row.get(header..)?;
    while !kinds.is_empty() && cells.len() < count {
        let kind = length(&mut kinds)?;
        let len = match kind {
            0 | 8 | 9 => 0,
            1..=4 => kind,
            5 => 6,
            6 | 7 => 8,
            10 | 11 => return None,
            _ => (kind - 12) / 2,
        };
        let (own, others) = rest.split_at_checked(len)?;
        rest = others;
        cells.push(match kind {
            0 => Cell::Nothing,
            8 => Cell::Whole(0),
            9 => Cell::Whole(1),
            7 => Cell::Decimal(f64::from_be_bytes(own.try_into().ok()?)),
            1..=6 => {
                let first = if own[0] < 0x80 { 0 } else { -1 };
                let whole = own
                    .iter()
                    .fold(first, |all, &byte| all << 8 | i64::from(byte));
                Cell::Whole(whole)
            }
            _ if kind % 2 == 1 => std::str::from_utf8(own).map_or(Cell::Bytes(own), Cell::Text),
            _ => Cell::Bytes(own),
        });
    }
    Some(cells)
}

impl Table {
    /// What its description says about its columns; `None` for a kind of table that is stored in
    /// another way.
    fn read(name: &str, root: u32, sql: &str) -> Option<Self> {
        let (_, inside) = sql.split_once('(')?;
        let mut table = Self {
            name: name.to_owned(),
            root,
            columns: Vec::new(),
            number: None,
        };
        let (mut depth, mut quote, mut start) = (0, None, 0);
        let mut end = None;
        for (at, letter) in inside.char_indices() {
            match (quote, letter) {
                (Some(closing), _) if letter == closing => quote = None,
                (None, '\'' | '"' | '`') => quote = Some(letter),
                (None, '[') => quote = Some(']'),
                (None, '(') => depth += 1,
                (None, ')') if depth > 0 => depth -= 1,
                (None, ',') if depth == 0 => {
                    table.column(&inside[start..at]);
                    start = at + 1;
                }
                (None, ')') => {
                    table.column(&inside[start..at]);
                    end = Some(at);
                    break;
                }
                _ => {}
            }
        }
        let after = inside[end?..].to_ascii_uppercase();
        (!after.contains("WITHOUT") && table.columns.len() <= MAX_COLUMNS).then_some(table)
    }

    fn column(&mut self, text: &str) {
        let text = text.trim();
        let closing = match text.chars().next() {
            Some('[') => ']',
            Some(quote @ ('`' | '"' | '\'')) => quote,
            _ => {
                let end = text.find(|letter: char| letter.is_whitespace() || letter == '(');
                let (name, kind) = text.split_at(end.unwrap_or(text.len()));
                let rules = ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"];
                if !rules.iter().any(|rule| name.eq_ignore_ascii_case(rule)) {
                    self.add(name, kind);
                }
                return;
            }
        };
        if let Some((name, kind)) = text[1..].split_once(closing) {
            self.add(name, kind);
        }
    }

    fn add(&mut self, name: &str, kind: &str) {
        let kind = kind.trim_start().to_ascii_uppercase();
        let is_number = kind
            .strip_prefix("INTEGER")
            .is_some_and(|rest| rest.starts_with(' ') && rest.contains("PRIMARY KEY"));
        if is_number {
            self.number = Some(self.columns.len());
        }
        self.columns.push(name.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use souledit_core::common::testing::side_by_side;

    use super::*;

    /// Made by the usual library: pages of 512 bytes, 300 rows, one of 5000 letters.
    const FILE: &[u8] = include_bytes!("tests/tree.db");

    #[test]
    fn a_table_of_many_pages_is_read_in_order() {
        let mut database = Database::open(Cursor::new(FILE)).unwrap();
        assert!(database.has("MANY") && !database.has("few"));
        let mut rows = Vec::new();
        database
            .read(
                "many",
                ["id", "text", "number", "none"],
                |[id, text, number, none]| {
                    assert_eq!(none, Cell::Nothing);
                    let len = text.text().map_or(0, str::len);
                    rows.push((id.whole().unwrap(), len, number.whole()));
                },
            )
            .unwrap();
        let expected = |at: i64| {
            let len = if at == 150 {
                5000
            } else {
                at.to_string().len()
            };
            let sign = if at % 2 == 0 { 1 } else { -1 };
            (at, len, (at != 7).then_some(sign * at.pow(3) * 1000))
        };
        assert_eq!(rows, (1..=300).map(expected).collect::<Vec<_>>());
    }

    #[test]
    fn columns_are_found_in_any_description() {
        let sql = "CREATE TABLE `a` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, [b c] INT(11), \
                   \"d,(\" VARCHAR(40) DEFAULT 'x,)', e, PRIMARY KEY (`id`), UNIQUE (e, `id`))";
        let table = Table::read("a", 2, sql).unwrap();
        assert_eq!(table.columns, ["id", "b c", "d,(", "e"]);
        assert_eq!(table.number, Some(0));
        assert!(Table::read("a", 2, "CREATE TABLE a (b TEXT PRIMARY KEY) WITHOUT ROWID").is_none());
    }

    #[test]
    fn a_damaged_file_ends_with_an_answer() {
        side_by_side(0..FILE.len(), |at| {
            for byte in [0, 0xFF] {
                let mut file = FILE.to_vec();
                file[at] = byte;
                if let Ok(mut database) = Database::open(Cursor::new(file)) {
                    let _ = database.read("many", ["text"], |_| ());
                }
            }
        });
        let cut = Database::open(Cursor::new(&FILE[..700])).unwrap();
        assert!(cut.tables.len() <= 1);
        assert!(Database::open(Cursor::new(b"worlds: {}")).is_err());
    }
}
