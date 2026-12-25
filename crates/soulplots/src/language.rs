//! Finished texts in a player's language, for what the server does not translate: the names and
//! descriptions of items.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use soulkit::message::Message;
use soulkit_server::Texts;
use soulkit_server::sdk::{Text, Uuid, translations};

/// The language of players who have not said theirs.
const LOCALE: &str = "en_us";

/// What the clients of the players online show, such as `en_gb`. A client says it before its player
/// has joined.
#[derive(Debug, Default)]
pub struct Languages(Mutex<HashMap<u128, Box<str>>>);

impl Languages {
    fn all(&self) -> MutexGuard<'_, HashMap<u128, Box<str>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set(&self, player: Uuid, locale: &str) {
        self.all().insert(player.to_u128(), locale.into());
    }

    pub fn forget(&self, player: Uuid) {
        self.all().remove(&player.to_u128());
    }

    /// The message as it is in chat, but with the words themselves instead of keys.
    pub fn finished(&self, texts: &Texts, message: &Message, player: Uuid) -> Text {
        let text = texts.text(message, Some(player));
        let Ok(mut component) = serde_json::from_str(text.as_str()) else {
            return text;
        };
        let locale = self.all().get(&player.to_u128()).cloned();
        let locale = locale.as_deref().unwrap_or(LOCALE);
        finish(&mut component, &|key| {
            translations::pattern(key, locale).ok()
        });
        if let Value::Object(fields) = &mut component {
            // Clients slant the texts of items that do not say otherwise.
            fields.entry("italic").or_insert_with(|| false.into());
        }
        Text::json(component.to_string())
    }
}

/// Puts patterns in place of their keys. Keys without one are Minecraft's, which clients know.
fn finish(component: &mut Value, pattern: &impl Fn(&str) -> Option<String>) {
    let fields = match component {
        Value::Array(parts) => return parts.iter_mut().for_each(|part| finish(part, pattern)),
        Value::Object(fields) => fields,
        _ => return,
    };
    for parts in ["with", "extra"] {
        if let Some(parts) = fields.get_mut(parts) {
            finish(parts, pattern);
        }
    }
    let key = fields.get("translate").and_then(Value::as_str);
    let Some(pattern) = key.and_then(pattern) else {
        return;
    };
    fields.remove("translate");
    let mut list = |name| match fields.remove(name) {
        Some(Value::Array(parts)) => parts,
        _ => Vec::new(),
    };
    let (args, behind) = (list("with"), list("extra"));
    let mut parts = filled(&pattern, &args).unwrap_or_else(|| vec![json!(pattern)]);
    parts.extend(behind);
    fields.insert("text".to_owned(), "".into());
    if !parts.is_empty() {
        fields.insert("extra".to_owned(), parts.into());
    }
}

/// A pattern with its arguments, as Minecraft reads it: `%s` is the next one, `%1$s` the first and
/// `%%` a percent sign. `None` if it has any other `%` or lacks an argument: then it is shown as it
/// is written.
fn filled(pattern: &str, args: &[Value]) -> Option<Vec<Value>> {
    let mut parts = Vec::new();
    let mut words = String::new();
    let mut next = 0;
    let mut rest = pattern;
    while let Some((before, behind)) = rest.split_once('%') {
        words.push_str(before);
        if let Some(behind) = behind.strip_prefix('%') {
            words.push('%');
            rest = behind;
            continue;
        }
        let at = if let Some(behind) = behind.strip_prefix('s') {
            rest = behind;
            next += 1;
            next - 1
        } else {
            let (number, behind) = behind.split_once("$s")?;
            rest = behind;
            number.parse::<usize>().ok()?.checked_sub(1)?
        };
        let arg = args.get(at)?;
        if !words.is_empty() {
            parts.push(std::mem::take(&mut words).into());
        }
        parts.push(arg.clone());
    }
    words.push_str(rest);
    if !words.is_empty() {
        parts.push(words.into());
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_take_the_place_of_keys_and_looks_stay() {
        let pattern = |key: &str| match key {
            "price" => Some("%2$s: 5%% of %s".to_owned()),
            "wrong" => Some("100% of %s".to_owned()),
            "none" => Some("Nothing".to_owned()),
            _ => None,
        };
        let finished = |mut component: Value| {
            finish(&mut component, &pattern);
            component
        };
        let none = json!({ "translate": "none", "color": "white" });
        let price = json!({ "translate": "price", "with": ["$9", none], "extra": ["!"] });
        let none = json!({ "text": "", "extra": ["Nothing"], "color": "white" });
        let words = json!({ "text": "", "extra": [none, ": 5% of ", "$9", "!"] });
        assert_eq!(finished(price), words);
        let written = json!({ "text": "", "extra": ["100% of %s"] });
        assert_eq!(
            finished(json!({ "translate": "wrong", "with": [1] })),
            written
        );
        let known = json!({ "translate": "block.minecraft.stone" });
        assert_eq!(finished(known.clone()), known);
    }
}
