//! Downloads everything a version needs.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use basalt_core::{
    archive::{self, Limits},
    error::AppError,
    paths::{DataDirs, safe_join},
};
use basalt_net::{Client, Download, Hash, Summary, Verify};
use serde::de::DeserializeOwned;
use tokio_util::sync::CancellationToken;

use crate::{
    assets::AssetIndex,
    java::{self, MojangRuntime},
    library::{self, NativeArchive},
    manifest::VersionManifest,
    rules::Platform,
    version::VersionJson,
};

/// Longest accepted chain of `inheritsFrom`.
pub(crate) const MAX_PARENTS: usize = 4;

pub struct Installer<'a> {
    pub net: &'a Client,
    pub dirs: &'a DataDirs,
    pub platform: Platform,
    /// [`Verify::Hash`] repairs damaged files.
    pub verify: Verify,
    /// Java chosen by the user for each major version, instead of the runtimes of Mojang.
    pub java_by_major: &'a BTreeMap<u32, PathBuf>,
    pub cancel: &'a CancellationToken,
    /// Receives bytes done and total.
    pub progress: &'a (dyn Fn(u64, u64) + Sync),
}

/// A version whose files are all on disk.
#[derive(Debug)]
pub struct Installed {
    pub version: VersionJson,
    /// System the game runs on. Differs from the real one under Rosetta.
    pub platform: Platform,
    pub java: PathBuf,
    pub java_major: u32,
    /// Libraries followed by the client JAR.
    pub classpath: Vec<PathBuf>,
    pub natives: Vec<NativeArchive>,
    pub assets_root: PathBuf,
    pub libraries_root: PathBuf,
    pub log_config: Option<PathBuf>,
    pub asset_index: Option<AssetIndex>,
    /// The game will be translated from x64 on Apple silicon; the user should know.
    pub rosetta: bool,
    pub summary: Summary,
}

impl Installer<'_> {
    /// Installs `id`, or checks it if it is already there. `java` overrides the runtime.
    ///
    /// # Errors
    /// Unknown version, network, disk or verification errors, or cancellation.
    pub async fn install(&self, id: &str, java: Option<&Path>) -> Result<Installed, AppError> {
        let mut summary = Summary::default();
        let version = self.version(id, &mut summary).await?;
        let platform = library::game_platform(&version.libraries, &self.platform);
        let libraries_root = self.dirs.libraries();
        let assets_root = self.dirs.assets();
        let mut selection = library::select(&version.libraries, &platform, &libraries_root)?;

        let mut classpath: Vec<PathBuf> =
            selection.classpath.iter().map(|f| f.path.clone()).collect();
        // Files without address come from the installer of a mod loader, not from the network.
        let (mut files, generated): (Vec<_>, Vec<_>) = std::mem::take(&mut selection.classpath)
            .into_iter()
            .partition(|f| !f.url.is_empty());
        if let Some(missing) = generated.iter().find(|f| !f.path.is_file()) {
            return Err(AppError::NotFound(format!(
                "{}, install the mod loader again",
                missing.path.display()
            )));
        }
        files.extend(selection.natives.iter().map(|n| n.file.clone()));

        let jar_id = version.jar.as_deref().unwrap_or(&version.id);
        let client = version
            .downloads
            .as_ref()
            .and_then(|d| d.client.as_ref())
            .ok_or_else(|| AppError::InvalidData(format!("{} has no client", version.id)))?;
        let client = Download {
            url: client.url.clone(),
            path: safe_join(&self.dirs.versions(), &format!("{jar_id}/{jar_id}.jar"))?,
            size: Some(client.size),
            hash: Some(Hash::Sha1(client.sha1.clone())),
        };
        classpath.push(client.path.clone());
        files.push(client);

        let log_config = match version.logging.as_ref().and_then(|l| l.client.as_ref()) {
            Some(logging) => {
                let path = safe_join(&assets_root.join("log_configs"), &logging.file.id)?;
                files.push(Download {
                    url: logging.file.url.clone(),
                    path: path.clone(),
                    size: Some(logging.file.size),
                    hash: Some(Hash::Sha1(logging.file.sha1.clone())),
                });
                Some(path)
            }
            None => None,
        };

        let asset_index = match &version.asset_index {
            Some(reference) => {
                let name = format!("{}.json", reference.id);
                let file = Download {
                    url: reference.url.clone(),
                    path: safe_join(&assets_root.join("indexes"), &name)?,
                    // Mojang updates indexes in place: without a size, the hash is checked.
                    size: None,
                    hash: Some(Hash::Sha1(reference.sha1.clone())),
                };
                let index: AssetIndex = self.metadata(file, &mut summary).await?;
                files.extend(index.downloads(&assets_root)?);
                Some(index)
            }
            None => None,
        };

        let required = version.java();
        let mut runtime = None;
        let mut java_major = required.major_version;
        let java = java.or_else(|| Some(self.java_by_major.get(&java_major)?.as_path()));
        let java = if let Some(path) = java {
            let install = java::probe(path).await?;
            java::check_compatible(&install, &required)?;
            java_major = install.major;
            install.path
        } else if let Some(found) = MojangRuntime::find(
            self.net,
            self.dirs,
            &required.component,
            &platform,
            self.cancel,
        )
        .await?
        {
            files.extend(found.downloads.iter().cloned());
            runtime.insert(found).java.clone()
        } else {
            java::install_adoptium(
                self.net,
                self.dirs,
                required.major_version,
                &platform,
                self.cancel,
                &|_, _| {},
            )
            .await?
        };

        let result = self
            .net
            .download_all(files, self.verify, self.cancel, self.progress)
            .await?;
        summary.add(result);
        if let Some(runtime) = runtime {
            runtime.finish()?;
        }

        Ok(Installed {
            rosetta: platform.arch != self.platform.arch,
            platform,
            java,
            java_major,
            classpath,
            natives: selection.natives,
            assets_root,
            libraries_root,
            log_config,
            asset_index,
            version,
            summary,
        })
    }

    /// Loads a version and those it inherits from. Ids unknown to Mojang must exist on disk.
    async fn version(&self, id: &str, summary: &mut Summary) -> Result<VersionJson, AppError> {
        let manifest = VersionManifest::load(self.net, self.dirs, self.cancel).await?;
        let mut result: Option<VersionJson> = None;
        let mut next = Some(id.to_owned());
        let mut loaded = 0;
        while let Some(id) = next.take() {
            loaded += 1;
            if loaded > MAX_PARENTS {
                return Err(AppError::InvalidData(format!(
                    "{id}: too many inherited versions"
                )));
            }
            let versions = self.dirs.versions();
            let version: VersionJson = match manifest.find(&id) {
                Ok(entry) => {
                    let file = Download {
                        url: entry.url.clone(),
                        path: safe_join(&versions, &format!("{0}/{0}.json", entry.id))?,
                        size: None,
                        hash: Some(Hash::Sha1(entry.sha1.clone())),
                    };
                    self.metadata(file, summary).await?
                }
                Err(error) => {
                    let path = safe_join(&versions, &format!("{id}/{id}.json"))?;
                    let bytes = tokio::fs::read(&path).await.map_err(|_| error)?;
                    parse(&bytes, &path)?
                }
            };
            next.clone_from(&version.inherits_from);
            result = Some(match result {
                Some(child) => child.on_top_of(version),
                None => version,
            });
        }
        result.ok_or_else(|| AppError::Internal("no version loaded".into()))
    }

    async fn metadata<T: DeserializeOwned>(
        &self,
        file: Download,
        summary: &mut Summary,
    ) -> Result<T, AppError> {
        let path = file.path.clone();
        let result = self
            .net
            .download_all(vec![file], Verify::Hash, self.cancel, &|_, _| {})
            .await?;
        summary.add(result);
        parse(&tokio::fs::read(&path).await?, &path)
    }
}

fn parse<T: DeserializeOwned>(bytes: &[u8], path: &Path) -> Result<T, AppError> {
    serde_json::from_slice(bytes)
        .map_err(|e| AppError::InvalidData(format!("{}: {e}", path.display())))
}

impl Installed {
    /// Where versions before 1.7.3 look for assets by name; the shared folder for the rest.
    #[must_use]
    pub fn named_assets(&self, game_dir: &Path) -> PathBuf {
        match (&self.asset_index, &self.version.asset_index) {
            (Some(index), _) if index.map_to_resources => game_dir.join("resources"),
            (Some(index), Some(reference)) if index.is_virtual => {
                self.assets_root.join("virtual").join(&reference.id)
            }
            _ => self.assets_root.clone(),
        }
    }

    /// Creates the files of one instance: extracted natives and, in old versions, named assets.
    /// Blocks while it works.
    ///
    /// # Errors
    /// Extraction or I/O errors.
    pub fn prepare(&self, game_dir: &Path, run_dir: &Path) -> Result<(), AppError> {
        fs::create_dir_all(game_dir)?;
        let natives = run_dir.join("natives");
        // Folders that recent versions expect to exist.
        for name in ["java", "jna", "lwjgl", "netty"] {
            fs::create_dir_all(natives.join(name))?;
        }
        for native in &self.natives {
            archive::extract_zip(&native.file.path, &natives, Limits::default(), |name| {
                !native.exclude.iter().any(|prefix| name.starts_with(prefix))
            })?;
        }
        if let Some(index) = &self.asset_index
            && (index.map_to_resources || index.is_virtual)
        {
            index.copy_by_name(&self.assets_root, &self.named_assets(game_dir))?;
        }
        Ok(())
    }
}
