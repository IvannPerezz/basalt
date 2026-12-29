//! Modpack import and export: `.mrpack` and, later, CurseForge ZIP files.

mod mrpack;
mod write;

pub use mrpack::{Origin, Pack, PackFile, is_allowed, read};
pub use write::{Export, RemoteFile, write};

/// Description of the pack, at the root of the file.
const INDEX: &str = "modrinth.index.json";

/// The loaders ignore files with this ending.
const DISABLED: &str = ".disabled";
