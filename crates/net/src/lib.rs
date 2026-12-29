//! Download manager: concurrency, retries, resume and hash verification.

mod client;
mod download;
mod hash;

pub use client::{Client, NetConfig};
pub use download::{Download, Summary, Verify};
pub use hash::Hash;
