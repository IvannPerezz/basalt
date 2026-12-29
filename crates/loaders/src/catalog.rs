//! Which versions of each loader exist for each version of the game.

use std::{collections::HashMap, time::Duration};

use basalt_core::{
    error::AppError,
    paths::{DataDirs, safe_join},
};
use basalt_minecraft::manifest::VersionManifest;
use basalt_net::{Client, Url};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio_util::sync::CancellationToken;

use crate::{Loader, order::compare};

const MAX_AGE: Duration = Duration::from_secs(60 * 60);
const FABRIC: &str = "https://meta.fabricmc.net/v2/versions";
const QUILT: &str = "https://meta.quiltmc.org/v3/versions";
const FORGE: &str = "https://files.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LoaderVersion {
    pub version: String,
    pub channel: ReleaseChannel,
    pub recommended: bool,
    pub latest: bool,
    /// Shown but disabled, with the reason.
    pub unavailable: Option<Unavailable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    Stable,
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum Unavailable {
    /// Published before Forge had installers.
    NoInstaller,
    /// Needs a modified game JAR, which this launcher does not make.
    ModifiedGame,
}

/// Version to offer by default: the recommended one, the newest stable one or the newest one.
#[must_use]
pub fn preselected(versions: &[LoaderVersion]) -> Option<&LoaderVersion> {
    let usable = || versions.iter().filter(|v| v.unavailable.is_none());
    usable()
        .find(|v| v.recommended)
        .or_else(|| usable().find(|v| v.channel == ReleaseChannel::Stable))
        .or_else(|| usable().next())
}

/// Reads the version lists, which are kept for an hour.
pub struct Catalog<'a> {
    pub net: &'a Client,
    pub dirs: &'a DataDirs,
    pub cancel: &'a CancellationToken,
}

#[derive(Deserialize)]
struct MetaGame {
    version: String,
}

#[derive(Deserialize)]
struct MetaEntry {
    loader: MetaLoader,
}

#[derive(Deserialize)]
struct MetaLoader {
    version: String,
    #[serde(default)]
    stable: bool,
}

/// Game version, as Forge writes it, to full versions, oldest first.
type ForgeVersions = HashMap<String, Vec<String>>;

#[derive(Deserialize)]
struct Promotions {
    promos: HashMap<String, String>,
}

#[derive(Deserialize)]
struct MavenVersions {
    versions: Vec<String>,
}

impl Catalog<'_> {
    /// Game versions that `loader` supports, newest first.
    ///
    /// # Errors
    /// Network errors when nothing is stored.
    pub async fn games(&self, loader: Loader) -> Result<Vec<String>, AppError> {
        let supported: Vec<String> = match loader {
            Loader::Fabric | Loader::Quilt => {
                let url = format!("{}/game", meta(loader));
                let games: Vec<MetaGame> = self.get(&url, &format!("{loader}-games")).await?;
                games.into_iter().map(|g| g.version).collect()
            }
            Loader::Forge => {
                let versions = self.forge().await?;
                versions.keys().map(|k| forge_game(k)).collect()
            }
            Loader::NeoForge => {
                let versions = self.neoforge().await?;
                versions.iter().filter_map(|v| neoforge_game(v)).collect()
            }
        };
        // The Mojang list gives the order and leaves out variants that cannot be installed.
        let manifest = VersionManifest::load(self.net, self.dirs, self.cancel).await?;
        Ok(manifest
            .versions
            .into_iter()
            .map(|v| v.id)
            .filter(|id| supported.contains(id))
            .collect())
    }

    /// Every published version of `loader` for `game`, newest first. Empty if there are none.
    ///
    /// # Errors
    /// Network errors when nothing is stored.
    pub async fn versions(
        &self,
        loader: Loader,
        game: &str,
    ) -> Result<Vec<LoaderVersion>, AppError> {
        match loader {
            Loader::Fabric | Loader::Quilt => {
                // Asking for an unknown game is an error for these services.
                if !self.games(loader).await?.iter().any(|g| g == game) {
                    return Ok(Vec::new());
                }
                let url = url(meta(loader), &["loader", game])?;
                let entries = self.get(&url, &format!("{loader}-{game}")).await?;
                Ok(meta_versions(entries))
            }
            Loader::Forge => {
                let url = format!("{FORGE}/promotions_slim.json");
                let promotions = self.get(&url, "forge-promotions").await?;
                Ok(forge_versions(&self.forge().await?, &promotions, game))
            }
            Loader::NeoForge => Ok(neoforge_versions(self.neoforge().await?, game)),
        }
    }

    async fn forge(&self) -> Result<ForgeVersions, AppError> {
        let url = format!("{FORGE}/maven-metadata.json");
        self.get(&url, "forge-versions").await
    }

    /// Both artifacts together: 1.20.1 was published under the old name.
    async fn neoforge(&self) -> Result<Vec<String>, AppError> {
        let current = format!("{NEOFORGE}/neoforge");
        let legacy = format!("{NEOFORGE}/forge");
        let (current, legacy) = tokio::try_join!(
            self.get::<MavenVersions>(&current, "neoforge-versions"),
            self.get::<MavenVersions>(&legacy, "neoforge-legacy-versions"),
        )?;
        Ok([current.versions, legacy.versions].concat())
    }

    async fn get<T: DeserializeOwned>(&self, url: &str, name: &str) -> Result<T, AppError> {
        let folder = self.dirs.cache().join("loaders");
        let cache = safe_join(&folder, &format!("{name}.json"))?;
        self.net
            .get_json_cached(url, &cache, MAX_AGE, self.cancel)
            .await
    }
}

pub(crate) fn meta(loader: Loader) -> &'static str {
    if loader == Loader::Quilt {
        QUILT
    } else {
        FABRIC
    }
}

/// Adds path segments to `base`, escaping them.
pub(crate) fn url(base: &str, segments: &[&str]) -> Result<String, AppError> {
    let invalid = || AppError::Internal(format!("invalid address {base}"));
    let mut url = Url::parse(base).map_err(|_| invalid())?;
    url.path_segments_mut()
        .map_err(|()| invalid())?
        .extend(segments);
    Ok(url.into())
}

fn finish(mut versions: Vec<LoaderVersion>) -> Vec<LoaderVersion> {
    if let Some(first) = versions.first_mut() {
        first.latest = true;
    }
    versions
}

fn entry(version: String) -> LoaderVersion {
    LoaderVersion {
        channel: if version.contains("-beta") || version.contains("-alpha") {
            ReleaseChannel::Beta
        } else {
            ReleaseChannel::Stable
        },
        version,
        recommended: false,
        latest: false,
        unavailable: None,
    }
}

fn meta_versions(mut entries: Vec<MetaEntry>) -> Vec<LoaderVersion> {
    // Quilt answers in publication order. The sort is stable, so Fabric keeps its own.
    entries.sort_by(|a, b| compare(&b.loader.version, &a.loader.version));
    finish(
        entries
            .into_iter()
            .map(|e| LoaderVersion {
                // Fabric marks only the version it recommends as stable.
                recommended: e.loader.stable,
                ..entry(e.loader.version)
            })
            .collect(),
    )
}

/// Forge writes two versions of the game in its own way.
fn forge_game(key: &str) -> String {
    match key {
        "1.4.0" => "1.4".into(),
        _ => key.replace("_pre", "-pre"),
    }
}

fn forge_versions(all: &ForgeVersions, promotions: &Promotions, game: &str) -> Vec<LoaderVersion> {
    let Some((key, versions)) = all.iter().find(|(key, _)| forge_game(key) == game) else {
        return Vec::new();
    };
    let recommended = promotions.promos.get(&format!("{key}-recommended"));
    let prefix = format!("{key}-");
    finish(
        versions
            .iter()
            .rev()
            .map(|full| {
                let version = full.strip_prefix(&prefix).unwrap_or(full);
                // Some versions repeat the game or a branch at the end.
                let number = version.split('-').next().unwrap_or(version);
                LoaderVersion {
                    recommended: recommended.is_some_and(|r| r == number),
                    unavailable: forge_problem(number),
                    ..entry(version.into())
                }
            })
            .collect(),
    )
}

/// Checked against the Maven repository: there are no installers before 1.5.2, nor in the first
/// builds for 1.6.1.
pub(crate) fn forge_problem(number: &str) -> Option<Unavailable> {
    let mut parts = number.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (major, minor) = (parts.next()?, parts.next()?);
    let build = parts.next_back()?;
    match (major, minor) {
        (7, 8) => Some(Unavailable::ModifiedGame),
        (..=7, _) => Some(Unavailable::NoInstaller),
        (8, _) if build < 753 => Some(Unavailable::NoInstaller),
        _ => None,
    }
}

/// Game version a `NeoForge` version is for.
fn neoforge_game(version: &str) -> Option<String> {
    // Published as a fork of Forge, with its same scheme.
    if let Some((game @ "1.20.1", _)) = version.split_once('-') {
        return Some(game.into());
    }
    let (main, build) = version.split_once('+').unwrap_or((version, ""));
    let numbers: Vec<&str> = main.split('-').next()?.split('.').collect();
    match numbers[..] {
        // April Fools' versions: 0.25w14craftmine.3
        ["0", game, _] => Some(game.into()),
        [minor @ ("20" | "21"), "0", _] => Some(format!("1.{minor}")),
        [minor @ ("20" | "21"), patch, _] => Some(format!("1.{minor}.{patch}")),
        [year, drop, patch, _] => {
            let mut game = format!("{year}.{drop}");
            if patch != "0" {
                game = format!("{game}.{patch}");
            }
            if !build.is_empty() {
                game = format!("{game}-{build}");
            }
            Some(game)
        }
        _ => None,
    }
}

fn neoforge_versions(all: Vec<String>, game: &str) -> Vec<LoaderVersion> {
    let mut versions: Vec<String> = all
        .into_iter()
        .filter(|v| neoforge_game(v).as_deref() == Some(game))
        .map(|v| v.strip_prefix("1.20.1-").map(Into::into).unwrap_or(v))
        .collect();
    versions.sort_by(|a, b| compare(b, a));
    finish(versions.into_iter().map(entry).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read<T: DeserializeOwned>(json: &str) -> T {
        serde_json::from_str(json).unwrap()
    }

    fn forge(game: &str) -> Vec<LoaderVersion> {
        forge_versions(
            &read(include_str!("../../../fixtures/forge/maven-metadata.json")),
            &read(include_str!("../../../fixtures/forge/promotions_slim.json")),
            game,
        )
    }

    #[test]
    fn neoforge_versions_map_to_the_game() {
        for (version, game) in [
            ("20.2.3-beta", "1.20.2"),
            ("21.0.3-beta", "1.21"),
            ("21.1.77", "1.21.1"),
            ("21.10.0-beta", "1.21.10"),
            ("1.20.1-47.1.106", "1.20.1"),
            ("0.25w14craftmine.3-beta", "25w14craftmine"),
            ("26.1.0.10-beta", "26.1"),
            ("26.4.1.7-beta", "26.4.1"),
            ("26.1.0.0-alpha.10+snapshot-6", "26.1-snapshot-6"),
            ("26.1.0.0-alpha.15+pre-3", "26.1-pre-3"),
        ] {
            assert_eq!(neoforge_game(version).as_deref(), Some(game), "{version}");
        }
        assert_eq!(neoforge_game("nonsense"), None);
    }

    #[test]
    fn quilt_is_sorted_and_prefers_a_stable_version() {
        let entries = read(include_str!("../../../fixtures/quilt/loader_1.21.1.json"));
        let versions = meta_versions(entries);
        assert!(versions.is_sorted_by(|a, b| compare(&a.version, &b.version).is_ge()));
        assert!(versions[0].latest && !versions[1].latest);
        let chosen = preselected(&versions).unwrap();
        let any_stable = versions.iter().any(|v| v.channel == ReleaseChannel::Stable);
        assert_eq!(chosen.channel == ReleaseChannel::Stable, any_stable);
    }

    #[test]
    fn fabric_recommends_the_version_it_marks_as_stable() {
        let entries = read(include_str!("../../../fixtures/fabric/loader_26.1.json"));
        let versions = meta_versions(entries);
        assert_eq!(preselected(&versions).unwrap().version, "0.20.1");
        assert_eq!(versions.iter().filter(|v| v.recommended).count(), 1);
    }

    #[test]
    fn forge_is_newest_first_with_its_recommended_version() {
        let versions = forge("1.12.2");
        assert_eq!(versions[0].version, "14.23.5.2864");
        assert!(versions[0].latest);
        assert_eq!(forge("1.7.10")[0].version, "10.13.4.1614-1.7.10");
        assert!(preselected(&forge("1.7.10")).unwrap().recommended);
        assert_eq!(forge("1.7.10-pre4").len(), 6);
        assert!(forge("9.9").is_empty());
    }

    #[test]
    fn old_forge_versions_are_shown_but_disabled() {
        let versions = forge("1.1");
        assert!(!versions.is_empty() && preselected(&versions).is_none());
        for (number, expected) in [
            ("6.6.2.534", Some(Unavailable::NoInstaller)),
            ("7.7.0.598", Some(Unavailable::NoInstaller)),
            ("7.8.1.738", Some(Unavailable::ModifiedGame)),
            ("8.9.0.751", Some(Unavailable::NoInstaller)),
            ("8.9.0.753", None),
            ("9.10.0.776", None),
            ("68.0.2", None),
        ] {
            assert_eq!(forge_problem(number), expected, "{number}");
        }
    }

    #[test]
    fn neoforge_lists_only_the_versions_of_the_game() {
        let mut all: MavenVersions = read(include_str!("../../../fixtures/neoforge/versions.json"));
        let legacy: MavenVersions = read(include_str!(
            "../../../fixtures/neoforge/versions_legacy_forge.json"
        ));
        all.versions.extend(legacy.versions);
        let versions = neoforge_versions(all.versions.clone(), "1.21.1");
        assert_eq!(versions[0].version, "21.1.4");
        assert!(versions.iter().all(|v| v.version.starts_with("21.1.")));
        let old = neoforge_versions(all.versions, "1.20.1");
        assert!(old[0].version.starts_with("47.1."));
    }

    #[test]
    fn addresses_escape_the_game_version() {
        let url = url(FABRIC, &["loader", "1.14 Pre/1"]).unwrap();
        assert!(url.ends_with("/versions/loader/1.14%20Pre%2F1"));
    }
}
