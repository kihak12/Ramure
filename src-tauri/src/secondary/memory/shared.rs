use std::sync::atomic::{AtomicI64, Ordering};

use ramure_domain::shared::ports::secondary::{Clock, Ids};

/// A clock and identifiers that count: 1, 2, 3…
#[derive(Default)]
pub struct Counter(AtomicI64);

impl Clock for Counter {
    fn now(&self) -> i64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

impl Ids for Counter {
    fn new_id(&self) -> String {
        format!("id-{}", self.now())
    }
}
