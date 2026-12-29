//! What every context may need from outside.

pub trait Clock: Send + Sync {
    /// Now, in Unix milliseconds.
    fn now(&self) -> i64;
}

pub trait Ids: Send + Sync {
    /// An identifier that no other machine makes either: a future synchronization relies on it.
    fn new_id(&self) -> String;
}
