//! The payments of version 0.1, which had no numbers of their own.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;
use soulkit::price::{FILE, OPEN};
use soulkit::uuid;

/// A payment that was under way when the server stopped. Nobody can say whether the money had moved.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Before {
    /// Who paid, as a UUID; `None` if the server did.
    #[serde(default)]
    from: Option<String>,
    /// Who was to get it; `None` if nobody was.
    #[serde(default)]
    to: Option<String>,
    /// How much.
    pub amount: f64,
    /// The command, such as `claim`.
    pub command: String,
    /// The name of the area.
    pub area: String,
    /// The plot, if it was known.
    #[serde(default)]
    pub plot: Option<String>,
}

impl Before {
    /// Who paid, and who was to get it.
    pub fn players(&self) -> [Option<u128>; 2] {
        [&self.from, &self.to].map(|player| uuid::read(player.as_deref()?))
    }
}

/// Takes the file of version 0.1 away, if there is one, and answers with what was open in it. That
/// is added to the file for such payments before, where an admin finds it.
pub fn take(folder: &Path) -> io::Result<Vec<Before>> {
    let path = folder.join(FILE);
    let text = match fs::read(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut open = BTreeMap::new();
    let mut is_old = false;
    for text in String::from_utf8_lossy(&text).lines() {
        // A line torn by a crash had not begun.
        let Ok(line) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        let Some(number) = line.get("number").and_then(Value::as_u64) else {
            continue;
        };
        if let Ok(payment) = serde_json::from_value::<Before>(line) {
            is_old = true;
            open.insert(number, (payment, text.to_owned()));
        } else {
            open.remove(&number);
        }
    }
    if !is_old {
        return Ok(Vec::new());
    }
    if !open.is_empty() {
        let kept = folder.join(OPEN);
        let mut kept = OpenOptions::new().create(true).append(true).open(kept)?;
        for (_, text) in open.values() {
            writeln!(kept, "{text}")?;
        }
        kept.sync_all()?;
    }
    fs::remove_file(path)?;
    Ok(open.into_values().map(|(payment, _)| payment).collect())
}

#[cfg(test)]
mod tests {
    use soulkit::testing::folder;

    use super::*;

    #[test]
    fn what_was_open_is_kept_and_the_file_goes() {
        let folder = folder("payments");
        let path = folder.join(FILE);
        let anna = uuid::write(1);
        let open = format!(
            r#"{{"number":2,"at_ms":5,"from":"{anna}","amount":2.5,"command":"claim","area":"world"}}"#
        );
        let over = open.replace(":2,", ":1,");
        fs::write(&path, format!("{over}\n{open}\n{{\"number\":1}}\n{{\"num")).unwrap();
        let found = take(&folder).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].amount, found[0].players()),
            (2.5, [Some(1), None])
        );
        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(folder.join(OPEN)).unwrap(),
            format!("{open}\n")
        );
        // What a later version writes stays.
        fs::write(&path, r#"{"number":7,"what":"claim","amount":1.0}"#).unwrap();
        assert_eq!(take(&folder).unwrap(), []);
        assert!(path.exists());
    }
}
