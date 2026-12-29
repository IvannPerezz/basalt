//! Installers of Forge and `NeoForge`.
//!
//! Recent ones patch the game on this computer with small Java programs ("processors"). Those of
//! 1.12.2 and older only carry one library.

use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use basalt_core::{
    archive::{Limits, extract_zip},
    error::AppError,
    paths::safe_join,
};
use basalt_minecraft::{
    install::Installed,
    library::{self, Coordinate, Library},
    process::run_tool,
};
use basalt_net::{Download, Hash, Summary, sha1_file};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    Loader, LoaderInstaller,
    install::Generated,
    profile::{local_library, published_sha1},
};

const FORGE: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE: &str = "https://maven.neoforged.net/releases/net/neoforged";
const SIDE: &str = "client";

#[derive(Deserialize)]
#[serde(untagged)]
enum Profile {
    Modern(Modern),
    Legacy(Legacy),
}

#[derive(Deserialize)]
struct Modern {
    minecraft: String,
    json: String,
    #[serde(default)]
    data: HashMap<String, Sided>,
    #[serde(default)]
    processors: Vec<Processor>,
    #[serde(default)]
    libraries: Vec<Library>,
}

#[derive(Deserialize)]
struct Sided {
    client: String,
}

#[derive(Deserialize)]
struct Processor {
    /// Both sides if missing.
    #[serde(default)]
    sides: Option<Vec<String>>,
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
    /// File to its SHA-1.
    #[serde(default)]
    outputs: HashMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Legacy {
    install: LegacyInstall,
    version_info: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyInstall {
    minecraft: String,
    /// Coordinate of the library inside the installer.
    path: String,
    file_path: String,
}

fn installer_url(loader: Loader, game: &str, version: &str) -> String {
    let (base, artifact, full) = match loader {
        Loader::NeoForge if game == "1.20.1" => (
            format!("{NEOFORGE}/forge"),
            "forge",
            format!("{game}-{version}"),
        ),
        Loader::NeoForge => (format!("{NEOFORGE}/neoforge"), "neoforge", version.into()),
        _ => {
            // The only two games Forge names differently and has installers for.
            let game = game.replace("-pre", "_pre");
            (FORGE.into(), "forge", format!("{game}-{version}"))
        }
    };
    format!("{base}/{full}/{artifact}-{full}-installer.jar")
}

impl LoaderInstaller<'_> {
    pub(crate) async fn install_forge(
        &self,
        loader: Loader,
        game: &str,
        version: &str,
        java: Option<&Path>,
        folder: &Path,
        id: &str,
    ) -> Result<Summary, AppError> {
        let dirs = self.game.dirs;
        let cache = dirs.cache().join("installers");
        fs::create_dir_all(&cache)?;
        let url = installer_url(loader, game, version);
        let archive = safe_join(&cache, &format!("{id}.jar"))?;
        let digest = published_sha1(self.game.net, &url, self.game.cancel).await?;
        let file = Download {
            url,
            path: archive.clone(),
            size: None,
            hash: digest.map(Hash::Sha1),
        };
        let mut summary = self.download(vec![file]).await?;

        let unpacked = tempfile::tempdir_in(&cache)?;
        let root = unpacked.path().to_owned();
        let profile: Profile = {
            let (archive, root) = (archive.clone(), root.clone());
            blocking(move || {
                extract_zip(&archive, &root, Limits::default(), |name| {
                    // Classes of the installer itself are not needed.
                    !name.ends_with(".class") && !name.starts_with("META-INF/")
                })?;
                read_json(&root.join("install_profile.json"))
            })
            .await?
        };
        let declared = match &profile {
            Profile::Modern(p) => &p.minecraft,
            Profile::Legacy(p) => &p.install.minecraft,
        };
        if declared != game && declared.replace("_pre", "-pre") != game {
            return Err(AppError::InvalidData(format!(
                "{loader} {version} is for Minecraft {declared}, not {game}"
            )));
        }

        let (version_json, generated) = match profile {
            Profile::Legacy(profile) => self.legacy(profile, &root)?,
            Profile::Modern(profile) => {
                // The patches need the original game, and Java to run.
                let vanilla = self.game.install(game, java).await?;
                summary.add(vanilla.summary);
                let (json, files, downloaded) =
                    self.modern(&profile, &vanilla, &root, &archive).await?;
                summary.add(downloaded);
                (json, files)
            }
        };
        self.save(version_json, folder, id, game, &generated)
            .await?;
        // Only needed again to repair.
        fs::remove_file(&archive)?;
        Ok(summary)
    }

    async fn download(&self, files: Vec<Download>) -> Result<Summary, AppError> {
        let game = self.game;
        game.net
            .download_all(files, game.verify, game.cancel, game.progress)
            .await
    }

    fn legacy(
        &self,
        profile: Legacy,
        unpacked: &Path,
    ) -> Result<(Value, Vec<Generated>), AppError> {
        let coordinate: Coordinate = profile.install.path.parse()?;
        let source = safe_join(unpacked, &profile.install.file_path)?;
        let file = self.place(&source, &coordinate.path())?;
        let mut version = profile.version_info;
        let libraries = version
            .get_mut("libraries")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| AppError::InvalidData("installer without libraries".into()))?;
        for library in libraries {
            if library.get("name").and_then(Value::as_str) == Some(&profile.install.path) {
                *library = local_library(&profile.install.path, &file.sha1, file.size)?;
            }
        }
        Ok((version, vec![file]))
    }

    async fn modern(
        &self,
        profile: &Modern,
        vanilla: &Installed,
        unpacked: &Path,
        archive: &Path,
    ) -> Result<(Value, Vec<Generated>, Summary), AppError> {
        let libraries = self.game.dirs.libraries();
        let mut generated = Vec::new();
        for path in files_under(&unpacked.join("maven"))? {
            generated.push(self.place(&unpacked.join("maven").join(&path), &path)?);
        }
        let tools = library::select(&profile.libraries, &vanilla.platform, &libraries)?;
        let files = tools
            .classpath
            .into_iter()
            .filter(|f| !f.url.is_empty())
            .collect();
        let summary = self.download(files).await?;

        let game_jar = vanilla
            .classpath
            .last()
            .ok_or_else(|| AppError::Internal("game without JAR".into()))?;
        let mut variables = Variables {
            values: HashMap::from([
                ("SIDE".into(), SIDE.into()),
                ("MINECRAFT_JAR".into(), text(game_jar)?),
                ("MINECRAFT_VERSION".into(), profile.minecraft.clone()),
                ("ROOT".into(), text(self.game.dirs.root())?),
                ("INSTALLER".into(), text(archive)?),
                ("LIBRARY_DIR".into(), text(&libraries)?),
            ]),
            libraries: libraries.clone(),
        };
        let mut products = Vec::new();
        for (name, value) in &profile.data {
            let resolved = if let Some(file) = value.client.strip_prefix('/') {
                text(&safe_join(unpacked, file)?)?
            } else {
                if let Some(coordinate) = coordinate_in(&value.client) {
                    products.push(coordinate.parse::<Coordinate>()?.path());
                }
                variables.literal(&value.client)?
            };
            variables.values.insert(name.clone(), resolved);
        }

        for processor in &profile.processors {
            let applies = processor
                .sides
                .as_ref()
                .is_none_or(|sides| sides.iter().any(|s| s == SIDE));
            if applies {
                self.process(processor, &variables, &vanilla.java, unpacked)
                    .await?;
            }
        }

        products.sort();
        products.dedup();
        for path in products {
            let file = safe_join(&libraries, &path)?;
            // Some are declared but only made for the server.
            if file.is_file() && generated.iter().all(|g| g.path != path) {
                generated.push(describe(&file, path)?);
            }
        }
        let version = read_json(&safe_join(unpacked, profile.json.trim_start_matches('/'))?)?;
        Ok((version, generated, summary))
    }

    async fn process(
        &self,
        processor: &Processor,
        variables: &Variables,
        java: &Path,
        dir: &Path,
    ) -> Result<(), AppError> {
        let mut outputs = Vec::new();
        for (file, digest) in &processor.outputs {
            let file = PathBuf::from(variables.argument(file)?);
            outputs.push((file, Hash::Sha1(variables.argument(digest)?)));
        }
        let all_good = |outputs: &[(PathBuf, Hash)]| {
            outputs
                .iter()
                .all(|(file, hash)| hash.verify_file(file).unwrap_or(false))
        };
        if !outputs.is_empty() && all_good(&outputs) {
            return Ok(());
        }
        let jar = variables.library(&processor.jar)?;
        let mut classpath = vec![text(&jar)?];
        for library in &processor.classpath {
            classpath.push(text(&variables.library(library)?)?);
        }
        let mut args = vec![
            "-cp".to_owned(),
            classpath.join(if cfg!(windows) { ";" } else { ":" }),
            main_class(&jar)?,
        ];
        for arg in &processor.args {
            args.push(variables.argument(arg)?);
        }
        tracing::info!(tool = processor.jar, "running an installation step");
        run_tool(java, &args, dir, self.game.cancel).await?;
        if all_good(&outputs) {
            Ok(())
        } else {
            Err(AppError::InvalidData(format!(
                "{} did not produce the expected files",
                processor.jar
            )))
        }
    }

    /// Copies a file of the installer to the shared libraries.
    fn place(&self, source: &Path, path: &str) -> Result<Generated, AppError> {
        let target = safe_join(&self.game.dirs.libraries(), path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut temp = target.clone().into_os_string();
        temp.push(".part");
        fs::copy(source, &temp)?;
        fs::rename(&temp, &target)?;
        describe(&target, path.into())
    }
}

/// Values that processors refer to as `{NAME}`.
struct Variables {
    values: HashMap<String, String>,
    libraries: PathBuf,
}

/// `[group:artifact:version]` means the path of that library.
fn coordinate_in(value: &str) -> Option<&str> {
    value.strip_prefix('[')?.strip_suffix(']')
}

impl Variables {
    fn library(&self, coordinate: &str) -> Result<PathBuf, AppError> {
        safe_join(&self.libraries, &coordinate.parse::<Coordinate>()?.path())
    }

    /// Value of a `data` entry: a library or a quoted text.
    fn literal(&self, value: &str) -> Result<String, AppError> {
        if let Some(coordinate) = coordinate_in(value) {
            return text(&self.library(coordinate)?);
        }
        Ok(value
            .strip_prefix('\'')
            .and_then(|v| v.strip_suffix('\''))
            .unwrap_or(value)
            .into())
    }

    fn argument(&self, arg: &str) -> Result<String, AppError> {
        if coordinate_in(arg).is_some() {
            return self.literal(arg);
        }
        let mut out = String::new();
        let mut rest = arg;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, tail) = after
                .split_once('}')
                .ok_or_else(|| AppError::InvalidData(format!("installer argument {arg:?}")))?;
            let value = self.values.get(name).ok_or_else(|| {
                AppError::InvalidData(format!("unknown installer variable {name:?}"))
            })?;
            out.push_str(before);
            out.push_str(value);
            rest = tail;
        }
        out.push_str(rest);
        // Digests are written between quotes.
        self.literal(&out)
    }
}

fn describe(file: &Path, path: String) -> Result<Generated, AppError> {
    Ok(Generated {
        path,
        sha1: sha1_file(file)?,
        size: fs::metadata(file)?.len(),
    })
}

fn text(path: &Path) -> Result<String, AppError> {
    path.to_str()
        .map(Into::into)
        .ok_or_else(|| AppError::InvalidInput(format!("path is not valid text: {path:?}")))
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, AppError> {
    let bytes = fs::read(path).map_err(|_| {
        AppError::InvalidData(format!(
            "the installer has no {}",
            path.file_name().unwrap_or_default().display()
        ))
    })?;
    serde_json::from_slice(&bytes).map_err(|e| AppError::InvalidData(format!("installer: {e}")))
}

/// Relative paths with `/`, or nothing if `root` does not exist.
fn files_under(root: &Path) -> Result<Vec<String>, AppError> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                pending.push((entry.path(), format!("{name}/")));
            } else {
                found.push(name);
            }
        }
    }
    Ok(found)
}

fn main_class(jar: &Path) -> Result<String, AppError> {
    let invalid = || AppError::InvalidData(format!("{} cannot be run", jar.display()));
    let mut zip = zip::ZipArchive::new(fs::File::open(jar)?).map_err(|_| invalid())?;
    let entry = zip.by_name("META-INF/MANIFEST.MF").map_err(|_| invalid())?;
    let mut manifest = String::new();
    entry.take(1 << 20).read_to_string(&mut manifest)?;
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("Main-Class:"))
        .map(|class| class.trim().to_owned())
        .ok_or_else(invalid)
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> Variables {
        Variables {
            values: HashMap::from([
                ("SIDE".into(), "client".into()),
                ("SHA".into(), "'abc'".into()),
                ("ROOT".into(), "/data".into()),
            ]),
            libraries: "libs".into(),
        }
    }

    #[test]
    fn reads_the_profile_of_each_era() {
        let old = include_str!("../../../fixtures/forge/install_1.7.10.json");
        let Profile::Legacy(old) = serde_json::from_str(old).unwrap() else {
            panic!("1.7.10 uses the old format");
        };
        assert_eq!(old.install.minecraft, "1.7.10");

        for (json, steps) in [
            (
                include_str!("../../../fixtures/forge/install_1.16.5.json"),
                4,
            ),
            (
                include_str!("../../../fixtures/neoforge/install_26.4.1.7-beta.json"),
                2,
            ),
        ] {
            let Profile::Modern(p) = serde_json::from_str(json).unwrap() else {
                panic!("recent versions use the new format");
            };
            assert_eq!(p.processors.len(), steps);
            assert_eq!(p.json, "/version.json");
        }
    }

    #[test]
    fn arguments_resolve_variables_and_libraries() {
        let v = variables();
        let library = v.argument("[g.h:a:1:c@txt]").unwrap();
        assert_eq!(library.replace('\\', "/"), "libs/g/h/a/1/a-1-c.txt");
        assert_eq!(v.argument("{ROOT}/libraries/").unwrap(), "/data/libraries/");
        assert_eq!(v.argument("{SHA}").unwrap(), "abc");
        assert_eq!(v.argument("--side={SIDE}").unwrap(), "--side=client");
        assert!(v.argument("{UNKNOWN}").is_err());
        assert!(v.argument("[g:../../a:1]").is_err());
    }

    #[test]
    fn each_loader_has_its_own_address() {
        for (loader, game, version, end) in [
            (
                Loader::Forge,
                "1.20.1",
                "47.4.32",
                "/forge/1.20.1-47.4.32/forge-1.20.1-47.4.32-installer.jar",
            ),
            (
                Loader::Forge,
                "1.7.10-pre4",
                "10.12.2.1149-prerelease",
                "/forge/1.7.10_pre4-10.12.2.1149-prerelease/forge-1.7.10_pre4-10.12.2.1149-prerelease-installer.jar",
            ),
            (
                Loader::NeoForge,
                "1.20.1",
                "47.1.106",
                "/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar",
            ),
            (
                Loader::NeoForge,
                "26.4.1",
                "26.4.1.7-beta",
                "/neoforged/neoforge/26.4.1.7-beta/neoforge-26.4.1.7-beta-installer.jar",
            ),
        ] {
            assert!(installer_url(loader, game, version).ends_with(end), "{end}");
        }
    }
}
