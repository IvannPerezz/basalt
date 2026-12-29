//! Domain types shared by every crate: identity, errors and task events.
//!
//! This crate must never depend on Tauri.

pub mod archive;
pub mod error;
pub mod identity;
pub mod paths;
pub mod secret;
pub mod task;
