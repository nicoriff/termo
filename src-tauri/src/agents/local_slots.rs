//! Runs on local models take turns. They share one machine's memory and
//! graphics card: two at once each go slower than one after the other, and
//! two big models may not fit at all. How many may go together is the
//! user's (AppConfig's `local_max_concurrent`, 1 unless changed).
//!
//! A slot is taken when a run starts (runner.rs) and given back when it
//! ends. Whoever would start one while they're all taken waits for its turn
//! instead: the scheduler keeps the request, an orchestration keeps the task
//! pending (see `full`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

static LIMIT: AtomicU32 = AtomicU32::new(1);

fn taken() -> &'static Mutex<HashSet<String>> {
    static TAKEN: std::sync::OnceLock<Mutex<HashSet<String>>> = std::sync::OnceLock::new();
    TAKEN.get_or_init(Default::default)
}

/// From the config, at startup and on each save.
pub fn set_limit(limit: u32) {
    LIMIT.store(limit.clamp(1, 8), Ordering::Relaxed);
}

/// A slot while a run is being started: given back if the start fails
/// (dropped), the run's once it's running (`keep`).
pub struct Slot(Option<String>);

impl Slot {
    pub fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(agent_id) = self.0.take() {
            give_back(&agent_id);
        }
    }
}

/// A slot for `agent_id`'s run, or None when they're all taken.
pub fn take(agent_id: &str) -> Option<Slot> {
    let mut taken = taken().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if taken.len() as u32 >= LIMIT.load(Ordering::Relaxed) {
        return None;
    }
    taken.insert(agent_id.to_string());
    Some(Slot(Some(agent_id.to_string())))
}

/// The run of `agent_id` ended (a no-op for runs that held none).
pub fn give_back(agent_id: &str) {
    taken().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(agent_id);
}

/// How many more local runs may start now.
pub fn free() -> u32 {
    let taken = taken().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).len() as u32;
    LIMIT.load(Ordering::Relaxed).saturating_sub(taken)
}

pub fn full() -> bool {
    free() == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the slots are process-wide.
    #[test]
    fn runs_take_turns() {
        set_limit(1);
        let first = take("a").expect("a free slot");
        assert!(full());
        assert!(take("b").is_none());
        // A start that fails gives it back.
        drop(first);
        assert_eq!(free(), 1);

        take("a").expect("free again").keep();
        assert!(full());
        give_back("a");
        assert!(!full());

        set_limit(2);
        take("a").unwrap().keep();
        take("b").unwrap().keep();
        assert!(take("c").is_none());
        give_back("a");
        give_back("b");
        set_limit(1);
    }
}
