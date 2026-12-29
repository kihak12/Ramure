//! This machine: its user, its clock, its files and its programs.

pub mod imports;

use std::time::{SystemTime, UNIX_EPOCH};

use ramure_domain::shared::model::user::User;
use ramure_domain::shared::ports::secondary::{Clock, Ids};

/// The user who runs Ramure.
pub fn user() -> User {
    User {
        name: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        home: std::env::home_dir(),
    }
}

pub struct System;

impl Clock for System {
    fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }
}

impl Ids for System {
    fn new_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}
