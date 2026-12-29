//! Modpack import and export: `.mrpack` and the ZIP files of `CurseForge`.

mod curseforge;
mod mrpack;
mod write;

pub use curseforge::Listed;
pub use mrpack::{Origin, Pack, PackFile, is_allowed, read};
pub use write::{Export, RemoteFile, write};

/// Description of the pack, at the root of the file.
const INDEX: &str = "modrinth.index.json";
/// The same in the packs of `CurseForge`.
const MANIFEST: &str = "manifest.json";

/// The loaders ignore files with this ending.
const DISABLED: &str = ".disabled";
