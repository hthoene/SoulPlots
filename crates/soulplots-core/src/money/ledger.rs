//! Payments under way.
//!
//! Money lies with another plugin, which saves it whenever it wants. So that nothing is lost
//! silently in a crash, a payment is on disk before the money moves, and is done as soon as the
//! change it was for is on disk as well. What is still open at the next start an admin has to look
//! at: nobody can say whether the money had moved.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// The file with the payments of this run.
pub const FILE: &str = "payments.log";
/// The file with those that were open when the server crashed.
pub const OPEN: &str = "payments-open.log";
/// From how many bytes on the file begins anew as soon as nothing is open.
const FULL: u64 = 1 << 20;

/// Money that goes from somebody to somebody for something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Payment {
    /// When, in milliseconds since 1970.
    pub at_ms: i64,
    /// Who pays; `None` if the server does.
    #[serde(with = "id", default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u128>,
    /// Who gets it; `None` if nobody does.
    #[serde(with = "id", default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u128>,
    /// How much.
    pub amount: f64,
    /// The command: `claim`, `auto`, `merge`, `buy`, `delete`.
    pub command: String,
    /// The name of the area.
    pub area: String,
    /// The plot, if it is known before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plot: Option<String>,
}

/// A line of the file: a payment begins, or ends.
#[derive(Serialize, Deserialize)]
struct Line {
    number: u64,
    /// `None` when it ends.
    #[serde(flatten)]
    payment: Option<Payment>,
}

/// A payment that was under way when the server stopped, with the line that says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    /// Which.
    pub payment: Payment,
    /// As it is kept in [`OPEN`].
    pub line: String,
}

/// The payments of this run. All of it touches files, so only off the tick.
#[derive(Debug)]
pub struct Ledger {
    path: PathBuf,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    file: File,
    bytes: u64,
    next: u64,
    /// How many have begun and not ended.
    open: u64,
}

impl Ledger {
    /// Opens the file in the plugin's folder and empties it. Answers with what was open: it is
    /// written to another file before, where it stays.
    pub fn load(folder: &Path) -> io::Result<(Self, Vec<Open>)> {
        let path = folder.join(FILE);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)?;
        let mut text = Vec::new();
        file.read_to_end(&mut text)?;
        let open = open_in(&String::from_utf8_lossy(&text));
        if !open.is_empty() {
            let kept = folder.join(OPEN);
            let mut kept = OpenOptions::new().create(true).append(true).open(kept)?;
            for open in &open {
                writeln!(kept, "{}", open.line)?;
            }
            kept.sync_all()?;
        }
        drop(file);
        let file = empty(&path)?;
        let state = State {
            file,
            bytes: 0,
            next: 1,
            open: 0,
        };
        let state = Mutex::new(state);
        Ok((Self { path, state }, open))
    }

    /// Writes down that money is about to move. Afterwards it is on disk.
    pub fn begin(&self, payment: &Payment) -> io::Result<u64> {
        let mut state = self.lock();
        if state.open == 0 && state.bytes >= FULL {
            state.file = empty(&self.path)?;
            state.bytes = 0;
        }
        let number = state.next;
        state.write(&Line {
            number,
            payment: Some(payment.clone()),
        })?;
        state.file.sync_data()?;
        state.next += 1;
        state.open += 1;
        Ok(number)
    }

    /// The payment and what it was for are safe, or the money went back.
    pub fn end(&self, number: u64) -> io::Result<()> {
        let mut state = self.lock();
        state.open = state.open.saturating_sub(1);
        state.write(&Line {
            number,
            payment: None,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn write(&mut self, line: &Line) -> io::Result<()> {
        let mut text = serde_json::to_string(line)?;
        text.push('\n');
        self.bytes += text.len() as u64;
        self.file.write_all(text.as_bytes())
    }
}

/// The file without content. It is written from its end on.
fn empty(path: &Path) -> io::Result<File> {
    File::create(path)
}

/// The payments of a file that have no end. A line torn by a crash had not begun.
fn open_in(text: &str) -> Vec<Open> {
    let mut open = BTreeMap::new();
    for text in text.lines() {
        let Ok(line) = serde_json::from_str::<Line>(text) else {
            continue;
        };
        if let Some(payment) = line.payment {
            let line_text = text.to_owned();
            open.insert(
                line.number,
                Open {
                    payment,
                    line: line_text,
                },
            );
        } else {
            open.remove(&line.number);
        }
    }
    open.into_values().collect()
}

/// Players as UUIDs.
mod id {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use soulkit::uuid;

    #[allow(clippy::ref_option, reason = "serde calls it like this")]
    pub fn serialize<S: Serializer>(id: &Option<u128>, to: S) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => to.serialize_str(&uuid::write(*id)),
            None => to.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<u128>, D::Error> {
        let Some(text) = Option::<String>::deserialize(from)? else {
            return Ok(None);
        };
        let id = uuid::read(&text);
        id.map(Some).ok_or_else(|| D::Error::custom("no UUID"))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;

    use super::*;

    #[test]
    fn what_was_open_in_a_crash_is_kept() {
        let folder = folder("payments");
        let payment = |amount| Payment {
            at_ms: 5,
            from: Some(1),
            to: None,
            amount,
            command: "claim".to_owned(),
            area: "world".to_owned(),
            plot: Some("1;1".to_owned()),
        };
        let (ledger, open) = Ledger::load(&folder).unwrap();
        assert_eq!(open.len(), 0);
        let numbers = [1.5, 2.5, 3.5].map(|amount| ledger.begin(&payment(amount)).unwrap());
        ledger.end(numbers[1]).unwrap();
        drop(ledger);
        let path = folder.join(FILE);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(r#"{"number":4,"at_ms":5,"am"#);
        fs::write(&path, text).unwrap();

        let (ledger, open) = Ledger::load(&folder).unwrap();
        let amounts: Vec<_> = open.iter().map(|open| open.payment.amount).collect();
        assert_eq!(amounts, [1.5, 3.5]);
        assert_eq!(open[0].payment, payment(1.5));
        assert_eq!(
            fs::read_to_string(folder.join(OPEN))
                .unwrap()
                .lines()
                .count(),
            2
        );
        let number = ledger.begin(&payment(1.0)).unwrap();
        ledger.end(number).unwrap();
        drop(ledger);
        assert_eq!(Ledger::load(&folder).unwrap().1.len(), 0);
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
    }
}
