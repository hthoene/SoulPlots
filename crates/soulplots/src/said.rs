//! What is remembered of a player: what they were told last, so that the same text does not follow
//! itself, and where they are going.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use soulkit::message::Message;

use crate::travel::Latest;

/// What SoulPlots remembers of a player as long as they are online.
#[derive(Debug, Default)]
pub struct Own {
    /// The last text, and when it came.
    last: Mutex<Option<(Message, Instant)>>,
    /// Where they are being taken.
    pub trip: Latest,
}

impl Own {
    /// Whether a player is to read this now: another text at once, the same one only after so long.
    /// If so, it is remembered.
    pub fn is_news(&self, text: &Message, now: Instant, after: Duration) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let is_repeated = last.as_ref().is_some_and(|(before, at)| {
            before == text && now.saturating_duration_since(*at) < after
        });
        if !is_repeated {
            *last = Some((text.clone(), now));
        }
        !is_repeated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_text_waits() {
        let (own, start) = (Own::default(), Instant::now());
        let tell = |text: &str, ms| {
            let now = start + Duration::from_millis(ms);
            own.is_news(&Message::text(text), now, Duration::from_secs(5))
        };
        assert!(tell("road", 0) && !tell("road", 4000));
        // What was not told does not put it off.
        assert!(tell("road", 5000));
        assert!(tell("other", 5100) && tell("road", 5200) && !tell("road", 5300));
    }
}
