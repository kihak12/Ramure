//! The commands that the interface calls, one file per context. A command calls a primary port and
//! holds no rule: it says on which thread the work is done.

pub mod desktop;
pub mod dropped;
pub mod files;
pub mod forge;
pub mod git;
pub mod hosts;
pub mod sessions;
