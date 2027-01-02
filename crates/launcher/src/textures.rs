//! Textures of the game for the icons of the instances. They are read from an installed version,
//! because they are not ours to distribute.

use std::{collections::HashSet, fs, io::Read, path::Path};

use basalt_core::{
    archive::{Limits, read_zip},
    error::AppError,
    paths::safe_join,
};
use basalt_minecraft::manifest::VersionManifest;
use basalt_net::{Download, Hash, Verify};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::{
    Launcher, blocking,
    skins::{data_url, newest_games},
};

/// Where the versions since 1.13 have their pictures.
const TEXTURES: &str = "assets/minecraft/textures/";
/// Much more than what any of them needs.
const MAX_FILE: u64 = 1 << 20;
const MAX_NAMES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameTexture {
    /// Without the folder that all of them share, nor `.png`.
    pub name: String,
    /// `data:` address of a PNG.
    pub picture: String,
}

/// From the last version that was installed and has at least half of them.
fn read(versions: &Path, names: &HashSet<String>) -> Vec<GameTexture> {
    let name_of = |entry: &str| {
        let name = entry.strip_prefix(TEXTURES)?.strip_suffix(".png")?;
        names.contains(name).then(|| name.to_owned())
    };
    for jar in newest_games(versions) {
        let mut found = Vec::new();
        let read = read_zip(
            &jar,
            Limits::default(),
            |entry| name_of(entry).is_some(),
            |entry, reader| {
                let mut bytes = Vec::new();
                reader.take(MAX_FILE).read_to_end(&mut bytes)?;
                found.extend(name_of(entry).map(|name| GameTexture {
                    name,
                    picture: data_url(&bytes),
                }));
                Ok(())
            },
        );
        if let Err(error) = read {
            tracing::warn!(%error, "the textures of the game were not read");
        } else if !found.is_empty() && found.len() * 2 >= names.len() {
            return found;
        }
    }
    Vec::new()
}

impl Launcher {
    /// Textures of the game with these names. Empty if no version that has them is installed, unless
    /// `download` asks for the last one.
    ///
    /// # Errors
    /// Too many names, or network errors while downloading.
    pub async fn game_textures(
        &self,
        names: Vec<String>,
        download: bool,
    ) -> Result<Vec<GameTexture>, AppError> {
        if names.len() > MAX_NAMES {
            return Err(AppError::InvalidInput("too many textures".into()));
        }
        let (versions, names) = (self.dirs.versions(), names.into_iter().collect());
        let (found, names) = blocking(move || Ok((read(&versions, &names), names))).await?;
        if !found.is_empty() || !download {
            return Ok(found);
        }
        self.download_game().await?;
        let versions = self.dirs.versions();
        blocking(move || Ok(read(&versions, &names))).await
    }

    /// The program of the last version, in its place, so installing that version does not download it again.
    async fn download_game(&self) -> Result<(), AppError> {
        let cancel = CancellationToken::new();
        let manifest = VersionManifest::load(&self.net, &self.dirs, &cancel).await?;
        let entry = manifest.find("release")?;
        let place = |name: &str| safe_join(&self.dirs.versions(), &format!("{}/{name}", entry.id));
        let details = place(&format!("{}.json", entry.id))?;
        self.fetch_game(Download {
            url: entry.url.clone(),
            path: details.clone(),
            size: None,
            hash: Some(Hash::Sha1(entry.sha1.clone())),
        })
        .await?;
        let version: basalt_minecraft::version::VersionJson =
            serde_json::from_slice(&tokio::fs::read(&details).await?)
                .map_err(|e| AppError::InvalidData(e.to_string()))?;
        let client = version
            .downloads
            .and_then(|d| d.client)
            .ok_or_else(|| AppError::InvalidData(format!("{} has no client", entry.id)))?;
        // With another name meanwhile: the same version may be being installed.
        let (ours, jar) = (place("textures.jar")?, place(&format!("{}.jar", entry.id))?);
        self.fetch_game(Download {
            url: client.url,
            path: ours.clone(),
            size: Some(client.size),
            hash: Some(Hash::Sha1(client.sha1)),
        })
        .await?;
        if jar.exists() {
            fs::remove_file(ours)?;
        } else {
            fs::rename(ours, jar)?;
        }
        Ok(())
    }

    async fn fetch_game(&self, file: Download) -> Result<(), AppError> {
        let cancel = CancellationToken::new();
        self.net
            .download_all(vec![file], Verify::Size, &cancel, &|_, _| {})
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn jar(versions: &Path, version: &str, files: &[&str]) {
        let folder = versions.join(version);
        fs::create_dir_all(&folder).unwrap();
        let file = fs::File::create(folder.join(format!("{version}.jar"))).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        for name in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"picture").unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn only_the_textures_that_were_asked_for_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let names = ["block/stone", "block/new", "../secret"]
            .map(String::from)
            .into_iter()
            .collect();
        assert!(read(dir.path(), &names).is_empty());
        let texture = |name: &str| format!("{TEXTURES}{name}.png");
        // Before 1.13 they were in other folders.
        jar(dir.path(), "1.8.9", &[&texture("blocks/stone")]);
        assert!(read(dir.path(), &names).is_empty());
        jar(
            dir.path(),
            "1.21.4",
            &[
                &texture("block/stone"),
                &texture("block/new"),
                &texture("block/dirt"),
                "block/stone.png",
            ],
        );
        let found: Vec<_> = read(dir.path(), &names)
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(found, ["block/stone", "block/new"]);
    }
}
