//! What Ramure drives (docs/architecture.md): each folder or file is an adapter, which knows the
//! domain and no other adapter.

pub mod keyring;
#[cfg(test)]
pub mod memory;
pub mod openssh;
pub mod sqlite;
pub mod system;
