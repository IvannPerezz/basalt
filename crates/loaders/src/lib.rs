//! Mod loaders: Fabric, Quilt, Forge and NeoForge.

mod catalog;
mod forge;
mod install;
mod order;
mod profile;

use std::{fmt, str::FromStr};

pub use catalog::{Catalog, LoaderVersion, ReleaseChannel, Unavailable, preselected};
pub use install::{LoaderInstaller, generated_files};

use basalt_core::error::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl Loader {
    pub const ALL: [Self; 4] = [Self::Fabric, Self::Quilt, Self::Forge, Self::NeoForge];

    /// Stable identifier, used in file names.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
        }
    }

    /// How people write it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fabric => "Fabric",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::Quilt => "Quilt",
        }
    }
}

impl fmt::Display for Loader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for Loader {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        Self::ALL
            .into_iter()
            .find(|l| l.id() == text)
            .ok_or_else(|| AppError::InvalidInput(format!("unknown mod loader {text:?}")))
    }
}
