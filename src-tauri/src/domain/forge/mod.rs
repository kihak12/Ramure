//! The server that repositories are pushed to, such as a self-hosted GitLab: its instances, and who
//! is signed in there. Nothing here asks which server it is (docs/architecture.md).

pub mod model;
pub mod ports;
pub mod use_cases;
