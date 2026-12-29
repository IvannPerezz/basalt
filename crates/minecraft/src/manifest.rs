//! Mojang's list of game versions.

use std::time::Duration;

use basalt_core::{error::AppError, paths::DataDirs};
use basalt_net::Client;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

const URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// How long the stored list is used without asking again.
const MAX_AGE: Duration = Duration::from_secs(60 * 60);

/// Versions keep the order of the server, newest first. Never sort them by parsing the id.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionKind,
    pub url: String,
    pub sha1: String,
    pub release_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
    /// A kind added by Mojang after this version of the launcher.
    #[serde(other)]
    Unknown,
}

impl VersionManifest {
    /// Loads the list, from disk if the copy is recent or there is no connection.
    ///
    /// # Errors
    /// Network errors when nothing is stored.
    pub async fn load(
        net: &Client,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Self, AppError> {
        let cache = dirs.cache().join("version_manifest_v2.json");
        net.get_json_cached(URL, &cache, MAX_AGE, cancel).await
    }

    /// Finds a version by id. `release` and `snapshot` mean the latest of each.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if Mojang does not list it.
    pub fn find(&self, id: &str) -> Result<&VersionEntry, AppError> {
        let id = match id {
            "release" => &self.latest.release,
            "snapshot" => &self.latest.snapshot,
            other => other,
        };
        self.versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Minecraft version {id}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_real_manifest() {
        let manifest: VersionManifest = serde_json::from_str(include_str!(
            "../../../fixtures/mojang/version_manifest_v2.json"
        ))
        .unwrap();
        assert_eq!(manifest.find("release").unwrap().id, "26.4.1");
        assert_eq!(manifest.find("b1.7.3").unwrap().kind, VersionKind::OldBeta);
        assert!(matches!(manifest.find("9.9"), Err(AppError::NotFound(_))));
    }
}
