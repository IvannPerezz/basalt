//! Java runtimes: Mojang's own, Adoptium as a fallback, and the ones already installed.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    env, fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use basalt_core::{
    archive::{self, Limits},
    error::AppError,
    paths::{DataDirs, safe_join},
};
use basalt_net::{Client, Download, Hash, Verify};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::{
    process::hide_console,
    rules::{Arch, Os, Platform},
    version::JavaVersion,
};

const MOJANG_RUNTIMES: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const EXECUTABLE: &str = if cfg!(windows) { "java.exe" } else { "java" };

/// A Java installation that has been run to confirm it works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct JavaInstall {
    pub path: PathBuf,
    pub version: String,
    pub major: u32,
    /// As reported by Java, for example `amd64` or `aarch64`.
    pub arch: String,
}

/// Runs `path` and reads its version.
///
/// # Errors
/// Fails if it cannot run, takes too long or prints something unexpected.
pub async fn probe(path: &Path) -> Result<JavaInstall, AppError> {
    let bad = |why: String| AppError::JavaUnavailable(format!("{}: {why}", path.display()));
    let mut command = tokio::process::Command::new(path);
    command
        .args(["-XshowSettings:properties", "-version"])
        .stdin(Stdio::null())
        .kill_on_drop(true);
    hide_console(&mut command);
    let output = tokio::time::timeout(Duration::from_secs(20), command.output())
        .await
        .map_err(|_| bad("no answer".into()))?
        .map_err(|e| bad(e.to_string()))?;
    let text = String::from_utf8_lossy(&output.stderr);
    let (version, major, arch) =
        parse_settings(&text).ok_or_else(|| bad("unrecognized version".into()))?;
    Ok(JavaInstall {
        path: path.to_owned(),
        version,
        major,
        arch,
    })
}

fn parse_settings(text: &str) -> Option<(String, u32, String)> {
    let property = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name).then(|| value.trim().to_owned())
        })
    };
    let version = property("java.version")?;
    let mut numbers = version.split(['.', '-', '+', '_']);
    let mut major = numbers.next()?.parse().ok()?;
    // Java 8 and older call themselves 1.8.
    if major == 1 {
        major = numbers.next()?.parse().ok()?;
    }
    Some((version, major, property("os.arch")?))
}

/// Finds and checks the Java installations of the system.
pub async fn detect() -> Vec<JavaInstall> {
    let mut found = BTreeSet::new();
    let mut add_home = |home: &Path| {
        for relative in ["bin", "Contents/Home/bin", "jre/bin"] {
            let path = home.join(relative).join(EXECUTABLE);
            // Canonical paths remove duplicates that come from links.
            if path.is_file()
                && let Ok(path) = fs::canonicalize(path)
            {
                found.insert(strip_verbatim(path));
            }
        }
    };
    if let Some(home) = env::var_os("JAVA_HOME") {
        add_home(Path::new(&home));
    }
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if let Some(home) = dir.parent().filter(|_| dir.ends_with("bin")) {
            add_home(home);
        }
    }
    for parent in vendor_folders() {
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            add_home(&entry.path());
        }
    }
    let mut installs = Vec::new();
    for path in found {
        match probe(&path).await {
            Ok(install) => installs.push(install),
            Err(error) => tracing::debug!(%error, "ignored a Java installation"),
        }
    }
    installs
}

fn vendor_folders() -> Vec<PathBuf> {
    if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(env::var_os)
            .flat_map(|base| {
                [
                    "Java",
                    "Eclipse Adoptium",
                    "Microsoft",
                    "Zulu",
                    "BellSoft",
                    "Amazon Corretto",
                ]
                .map(|vendor| Path::new(&base).join(vendor))
            })
            .collect()
    } else if cfg!(target_os = "macos") {
        vec!["/Library/Java/JavaVirtualMachines".into()]
    } else {
        vec![
            "/usr/lib/jvm".into(),
            "/usr/java".into(),
            "/opt/java".into(),
        ]
    }
}

/// Removes the `\\?\` prefix Windows adds to canonical paths, which Java does not understand.
fn strip_verbatim(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC\\") => plain.into(),
        _ => path,
    }
}

type RuntimeList = HashMap<String, HashMap<String, Vec<RuntimeEntry>>>;

#[derive(Deserialize)]
struct RuntimeEntry {
    manifest: RemoteFile,
    version: RuntimeVersion,
}

#[derive(Deserialize)]
struct RuntimeVersion {
    name: String,
}

#[derive(Deserialize)]
struct RemoteFile {
    sha1: String,
    size: u64,
    url: String,
}

#[derive(Deserialize)]
struct RuntimeManifest {
    files: BTreeMap<String, RuntimeFile>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeFile {
    Directory,
    File {
        #[serde(default)]
        executable: bool,
        downloads: RuntimeDownloads,
    },
    Link {
        target: String,
    },
}

#[derive(Deserialize)]
struct RuntimeDownloads {
    raw: RemoteFile,
}

/// Runtime published by Mojang, ready to download together with the game.
#[derive(Debug)]
pub struct MojangRuntime {
    pub java: PathBuf,
    pub downloads: Vec<Download>,
    executables: Vec<PathBuf>,
    links: Vec<(PathBuf, String)>,
}

impl MojangRuntime {
    /// Looks up `component`. Returns `None` if Mojang does not publish it for `platform`.
    ///
    /// # Errors
    /// Network errors, or invalid data from the server.
    pub async fn find(
        net: &Client,
        dirs: &DataDirs,
        component: &str,
        platform: &Platform,
        cancel: &CancellationToken,
    ) -> Result<Option<Self>, AppError> {
        let cache = dirs.cache().join("java");
        let list: RuntimeList = net
            .get_json_cached(MOJANG_RUNTIMES, &cache.join("all.json"), MAX_AGE, cancel)
            .await?;
        let key = platform_key(platform);
        let Some(entry) = list
            .get(key)
            .and_then(|components| components.get(component))
            .and_then(|entries| entries.first())
        else {
            return Ok(None);
        };

        let manifest_file = Download {
            url: entry.manifest.url.clone(),
            path: safe_join(&cache, &format!("{}.json", entry.manifest.sha1))?,
            size: None,
            hash: Some(Hash::Sha1(entry.manifest.sha1.clone())),
        };
        let path = manifest_file.path.clone();
        net.download_all(vec![manifest_file], Verify::Hash, cancel, &|_, _| {})
            .await?;
        let manifest: RuntimeManifest = serde_json::from_slice(&tokio::fs::read(path).await?)
            .map_err(|e| AppError::InvalidData(format!("Java runtime manifest: {e}")))?;

        // One folder per release: an update never mixes files of two versions.
        let folder = format!("mojang/{component}/{}-{key}", entry.version.name);
        Self::from_manifest(manifest, &safe_join(&dirs.java(), &folder)?).map(Some)
    }

    fn from_manifest(manifest: RuntimeManifest, root: &Path) -> Result<Self, AppError> {
        let mut runtime = Self {
            java: PathBuf::new(),
            downloads: Vec::new(),
            executables: Vec::new(),
            links: Vec::new(),
        };
        for (name, file) in manifest.files {
            let path = safe_join(root, &name)?;
            match file {
                RuntimeFile::Directory => {}
                RuntimeFile::File {
                    executable,
                    downloads: RuntimeDownloads { raw },
                } => {
                    if name.ends_with(&format!("bin/{EXECUTABLE}")) {
                        runtime.java.clone_from(&path);
                    }
                    if executable {
                        runtime.executables.push(path.clone());
                    }
                    runtime.downloads.push(Download {
                        url: raw.url,
                        path,
                        size: Some(raw.size),
                        hash: Some(Hash::Sha1(raw.sha1)),
                    });
                }
                RuntimeFile::Link { target } => {
                    if !link_stays_inside(&name, &target) {
                        return Err(AppError::UnsafePath(format!("link {name} -> {target}")));
                    }
                    runtime.links.push((path, target));
                }
            }
        }
        if runtime.java.as_os_str().is_empty() {
            return Err(AppError::InvalidData("Java runtime without java".into()));
        }
        Ok(runtime)
    }

    /// Sets permissions and links once the files are in place.
    ///
    /// # Errors
    /// I/O errors.
    pub fn finish(&self) -> Result<(), AppError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            for path in &self.executables {
                fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
            }
            for (path, target) in &self.links {
                if path.symlink_metadata().is_err() {
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    symlink(target, path)?;
                }
            }
        }
        #[cfg(not(unix))]
        if !self.links.is_empty() {
            tracing::debug!(count = self.links.len(), "runtime links skipped");
        }
        Ok(())
    }
}

fn platform_key(platform: &Platform) -> &'static str {
    match (platform.os, platform.arch) {
        (Os::Windows, Arch::X64) => "windows-x64",
        (Os::Windows, Arch::Arm64) => "windows-arm64",
        (Os::Macos, Arch::X64) => "mac-os",
        (Os::Macos, Arch::Arm64) => "mac-os-arm64",
        (Os::Linux, Arch::X64) => "linux",
        (Os::Linux, Arch::Arm64) => "linux-arm64",
    }
}

fn link_stays_inside(name: &str, target: &str) -> bool {
    if target.starts_with('/') || target.contains(['\\', ':', '\0']) {
        return false;
    }
    let mut depth = name.split('/').count() - 1;
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." if depth == 0 => return false,
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    true
}

#[derive(Deserialize)]
struct AdoptiumRelease {
    binary: AdoptiumBinary,
    release_name: String,
}

#[derive(Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Deserialize)]
struct AdoptiumPackage {
    checksum: String,
    link: String,
    size: u64,
}

/// Installs the latest Eclipse Temurin of `major` and returns its executable.
///
/// # Errors
/// [`AppError::JavaUnavailable`] if there is no build for the platform; otherwise network,
/// extraction or I/O errors.
pub async fn install_adoptium(
    net: &Client,
    dirs: &DataDirs,
    major: u32,
    platform: &Platform,
    cancel: &CancellationToken,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<PathBuf, AppError> {
    let os = match platform.os {
        Os::Windows => "windows",
        Os::Linux => "linux",
        Os::Macos => "mac",
    };
    let arch = match platform.arch {
        Arch::X64 => "x64",
        Arch::Arm64 => "aarch64",
    };
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?os={os}&architecture={arch}&image_type=jre"
    );
    let cache = dirs.cache().join("java");
    let releases: Vec<AdoptiumRelease> = net
        .get_json_cached(
            &url,
            &cache.join(format!("adoptium-{major}-{os}-{arch}.json")),
            MAX_AGE,
            cancel,
        )
        .await?;
    let release = releases.into_iter().next().ok_or_else(|| {
        AppError::JavaUnavailable(format!("no Java {major} build for {os} {arch}"))
    })?;

    let adoptium = dirs.java().join("adoptium");
    let target = safe_join(&adoptium, &format!("{}-{arch}", release.release_name))?;
    if let Some(java) = find_java(&target) {
        return Ok(java);
    }

    let package = release.binary.package;
    let is_zip = package.link.ends_with(".zip");
    let archive = safe_join(&cache, &format!("{}.archive", package.checksum))?;
    let file = Download {
        url: package.link,
        path: archive.clone(),
        size: Some(package.size),
        hash: Some(Hash::Sha256(package.checksum)),
    };
    net.download_all(vec![file], Verify::Size, cancel, progress)
        .await?;
    tokio::task::spawn_blocking(move || {
        // Extract aside and rename, so an interrupted extraction never looks installed.
        let mut temp = target.clone().into_os_string();
        temp.push(".part");
        let temp = PathBuf::from(temp);
        if temp.exists() {
            fs::remove_dir_all(&temp)?;
        }
        if is_zip {
            archive::extract_zip(&archive, &temp, Limits::default(), |_| true)?;
        } else {
            archive::extract_tar_gz(&archive, &temp, Limits::default())?;
        }
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
        fs::rename(&temp, &target)?;
        fs::remove_file(&archive)?;
        find_java(&target)
            .ok_or_else(|| AppError::InvalidData("the Java package has no java executable".into()))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

/// The packages contain a single folder whose name changes with every release.
fn find_java(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root).ok()?.flatten().find_map(|entry| {
        ["bin", "Contents/Home/bin"]
            .iter()
            .map(|bin| entry.path().join(bin).join(EXECUTABLE))
            .find(|java| java.is_file())
    })
}

/// Checks that an installation chosen by the user can run a version of the game.
///
/// # Errors
/// [`AppError::JavaUnavailable`] if it is too old, or not Java 8 when the game needs exactly that.
pub fn check_compatible(install: &JavaInstall, required: &JavaVersion) -> Result<(), AppError> {
    let needed = required.major_version;
    // The Java 8 era code breaks on later versions; from 16 on, newer versions are accepted.
    let fits = if needed <= 8 {
        install.major == needed
    } else {
        install.major >= needed
    };
    if fits {
        return Ok(());
    }
    Err(AppError::JavaUnavailable(format!(
        "{} is Java {}, but this version needs Java {needed}",
        install.path.display(),
        install.major
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_of_old_and_new_java() {
        for (version, major) in [
            ("1.8.0_202", 8),
            ("21.0.13.1", 21),
            ("25-ea", 25),
            ("17", 17),
        ] {
            let text = format!(
                "Property settings:\n    java.version = {version}\n    os.arch = amd64\n\nopenjdk"
            );
            assert_eq!(
                parse_settings(&text),
                Some((version.into(), major, "amd64".into()))
            );
        }
        assert_eq!(parse_settings("garbage"), None);
    }

    #[test]
    fn runtime_list_covers_every_supported_platform() {
        let list: RuntimeList =
            serde_json::from_str(include_str!("../../../fixtures/mojang/java_runtimes.json"))
                .unwrap();
        for key in ["windows-x64", "linux", "mac-os"] {
            for component in ["jre-legacy", "java-runtime-gamma", "java-runtime-epsilon"] {
                assert!(!list[key][component].is_empty(), "{key} {component}");
            }
        }
        // Old versions need Rosetta: there is no native Java 8 for Apple silicon.
        assert!(list["mac-os-arm64"]["jre-legacy"].is_empty());
    }

    #[test]
    fn links_must_stay_inside_the_runtime() {
        assert!(link_stays_inside("a/b/c", "../../x"));
        assert!(!link_stays_inside("a/b/c", "../../../x"));
        assert!(!link_stays_inside("a/b", "/etc/passwd"));
        assert!(!link_stays_inside("a", "b/../../x"));
    }

    #[test]
    fn hostile_runtime_manifests_are_rejected() {
        let file = r#"{"type":"file","downloads":{"raw":{"sha1":"0","size":1,"url":"u"}}}"#;
        for name in ["../evil", "C:/evil"] {
            let json = format!(r#"{{"files":{{"{name}":{file}}}}}"#);
            let manifest = serde_json::from_str(&json).unwrap();
            assert!(matches!(
                MojangRuntime::from_manifest(manifest, Path::new("root")),
                Err(AppError::UnsafePath(_))
            ));
        }
    }

    #[test]
    fn java_8_games_only_accept_java_8() {
        let install = |major| JavaInstall {
            path: "java".into(),
            version: String::new(),
            major,
            arch: "amd64".into(),
        };
        let needs = |major_version| JavaVersion {
            component: String::new(),
            major_version,
        };
        assert!(check_compatible(&install(8), &needs(8)).is_ok());
        assert!(check_compatible(&install(17), &needs(8)).is_err());
        assert!(check_compatible(&install(21), &needs(17)).is_ok());
        assert!(check_compatible(&install(21), &needs(25)).is_err());
    }
}
