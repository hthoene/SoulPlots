//! What was found out about a plot or a chunk a moment ago and is not worth finding out again.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Nothing is kept longer.
const LONGEST: Duration = Duration::from_secs(60);

/// One value per plot or chunk, with the time it was found out. Worlds tick on threads of their own.
#[derive(Debug)]
pub struct Lately<K, V>(Mutex<HashMap<K, (Instant, V)>>);

impl<K, V> Default for Lately<K, V> {
    fn default() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

impl<K: Copy + Eq + Hash, V: Copy> Lately<K, V> {
    /// The value, if it is not older than this.
    pub fn get(&self, here: K, age: Duration) -> Option<V> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, value) = all.get(&here)?;
        (since.elapsed() <= age).then_some(*value)
    }

    /// Changes a value without making it younger.
    pub fn change(&self, here: K, edit: impl FnOnce(&mut V)) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, value)) = all.get_mut(&here) {
            edit(value);
        }
    }

    /// Keeps a value that has just been found out, and forgets old ones.
    pub fn put(&self, here: K, value: V) {
        let now = Instant::now();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() == all.capacity() {
            all.retain(|_, (since, _)| now.saturating_duration_since(*since) < LONGEST);
        }
        all.insert(here, (now, value));
    }
}
