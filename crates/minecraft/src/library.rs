//! Maven coordinates and library selection.

use std::{fmt, path::Path, str::FromStr};

use basalt_core::{error::AppError, paths::safe_join};
use basalt_net::{Download, Hash};
use serde::Deserialize;

use crate::{
    rules::{self, Arch, Features, Os, Platform, Rule},
    version::Artifact,
};

const DEFAULT_REPOSITORY: &str = "https://libraries.minecraft.net/";

/// `group:artifact:version[:classifier][@extension]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coordinate {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub extension: String,
}

impl FromStr for Coordinate {
    type Err = AppError;

    fn from_str(text: &str) -> Result<Self, AppError> {
        let (main, extension) = text.split_once('@').unwrap_or((text, "jar"));
        let parts: Vec<&str> = main.split(':').collect();
        let (group, artifact, version, classifier) = match parts[..] {
            [g, a, v] => (g, a, v, None),
            [g, a, v, c] => (g, a, v, Some(c)),
            _ => return Err(AppError::InvalidData(format!("Maven coordinate {text:?}"))),
        };
        if parts.iter().any(|p| p.is_empty()) || extension.is_empty() {
            return Err(AppError::InvalidData(format!("Maven coordinate {text:?}")));
        }
        Ok(Self {
            group: group.into(),
            artifact: artifact.into(),
            version: version.into(),
            classifier: classifier.map(Into::into),
            extension: extension.into(),
        })
    }
}

impl fmt::Display for Coordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.group, self.artifact, self.version)?;
        if let Some(classifier) = &self.classifier {
            write!(f, ":{classifier}")?;
        }
        if self.extension != "jar" {
            write!(f, "@{}", self.extension)?;
        }
        Ok(())
    }
}

impl Coordinate {
    /// Path inside a Maven repository, with `/` separators.
    #[must_use]
    pub fn path(&self) -> String {
        let classifier = self
            .classifier
            .as_ref()
            .map(|c| format!("-{c}"))
            .unwrap_or_default();
        format!(
            "{}/{a}/{v}/{a}-{v}{classifier}.{}",
            self.group.replace('.', "/"),
            self.extension,
            a = self.artifact,
            v = self.version,
        )
    }

    /// Libraries with the same key replace each other when versions are combined.
    pub(crate) fn key(&self) -> (&str, &str, Option<&str>) {
        (&self.group, &self.artifact, self.classifier.as_deref())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    /// Maven repository, used by mod loaders instead of `downloads`.
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Classifier with the native code of each system, in versions before 1.19.
    #[serde(default)]
    pub natives: Option<std::collections::HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: std::collections::HashMap<String, Artifact>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Libraries that apply to one system.
#[derive(Debug, Default)]
pub struct Selection {
    pub classpath: Vec<Download>,
    pub natives: Vec<NativeArchive>,
}

/// JAR whose content must be extracted before launching.
#[derive(Debug)]
pub struct NativeArchive {
    pub file: Download,
    pub exclude: Vec<String>,
}

/// Picks the libraries for `platform` and resolves where they are stored.
///
/// # Errors
/// Fails on malformed coordinates or unsafe paths.
pub fn select(
    libraries: &[Library],
    platform: &Platform,
    root: &Path,
) -> Result<Selection, AppError> {
    let mut selection = Selection::default();
    for library in libraries {
        if !rules::allowed(&library.rules, platform, Features::default()) {
            continue;
        }
        let coordinate: Coordinate = library.name.parse()?;
        let downloads = library.downloads.as_ref();

        if let Some(pattern) = library
            .natives
            .as_ref()
            .and_then(|n| n.get(platform.os.mojang()))
        {
            let classifier = pattern.replace("${arch}", "64");
            let artifact = downloads
                .and_then(|d| d.classifiers.get(&classifier))
                .ok_or_else(|| {
                    AppError::InvalidData(format!("{} has no {classifier}", library.name))
                })?;
            let coordinate = Coordinate {
                classifier: Some(classifier),
                ..coordinate.clone()
            };
            selection.natives.push(NativeArchive {
                file: artifact.download(root, &coordinate.path())?,
                exclude: library.extract.clone().unwrap_or_default().exclude,
            });
        }

        let file = match downloads {
            Some(LibraryDownloads {
                artifact: Some(artifact),
                ..
            }) => artifact.download(root, &coordinate.path())?,
            // Only native code, nothing for the classpath.
            Some(_) => continue,
            None if library.natives.is_some() => continue,
            None => {
                let repository = library.url.as_deref().unwrap_or(DEFAULT_REPOSITORY);
                let path = coordinate.path();
                Download {
                    url: format!("{}/{path}", repository.trim_end_matches('/')),
                    path: safe_join(root, &path)?,
                    size: library.size,
                    hash: library.sha1.clone().map(Hash::Sha1),
                }
            }
        };
        if !selection.classpath.iter().any(|f| f.path == file.path) {
            selection.classpath.push(file);
        }
    }
    Ok(selection)
}

/// Whether the native code of these libraries includes Apple silicon.
#[must_use]
pub fn supports_macos_arm64(libraries: &[Library]) -> bool {
    libraries.iter().any(|library| {
        let arm = |c: &str| c.contains("macos-arm64") || c.contains("osx-arm64");
        library.name.parse::<Coordinate>().is_ok_and(|c| {
            c.classifier.as_deref().is_some_and(arm) && c.group.starts_with("org.lwjgl")
        })
    })
}

/// System the game's own files must target. Old versions run through Rosetta on Apple silicon.
#[must_use]
pub fn game_platform(libraries: &[Library], platform: &Platform) -> Platform {
    let mut target = platform.clone();
    if platform.os == Os::Macos && platform.arch == Arch::Arm64 && !supports_macos_arm64(libraries)
    {
        target.arch = Arch::X64;
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rules::tests::platform, version::VersionJson};

    fn version(json: &str) -> VersionJson {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn coordinates_become_repository_paths() {
        for (text, path) in [
            (
                "com.mojang:brigadier:1.1.8",
                "com/mojang/brigadier/1.1.8/brigadier-1.1.8.jar",
            ),
            (
                "org.lwjgl:lwjgl:3.3.1:natives-windows",
                "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar",
            ),
            (
                "de.oceanlabs.mcp:mcp_config:1.20.1@zip",
                "de/oceanlabs/mcp/mcp_config/1.20.1/mcp_config-1.20.1.zip",
            ),
            ("a.b:c:1:mappings@txt", "a/b/c/1/c-1-mappings.txt"),
        ] {
            let coordinate: Coordinate = text.parse().unwrap();
            assert_eq!(coordinate.path(), path);
            assert_eq!(coordinate.to_string(), text);
        }
        for bad in ["", "a:b", "a:b:c:d:e", "a::c", "a:b:c@"] {
            assert!(bad.parse::<Coordinate>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn hostile_coordinates_cannot_escape() {
        let library: Library =
            serde_json::from_str(r#"{"name":"..:..:..","url":"https://example.com"}"#).unwrap();
        let result = select(&[library], &Platform::current(), Path::new("libs"));
        assert!(matches!(result, Err(AppError::UnsafePath(_))));
    }

    #[test]
    fn old_versions_extract_natives_for_each_system() {
        let v = version(include_str!("../../../fixtures/mojang/1.8.9.json"));
        for (os, suffix) in [
            (Os::Windows, "windows"),
            (Os::Linux, "linux"),
            (Os::Macos, "osx"),
        ] {
            let s = select(
                &v.libraries,
                &platform(os, Arch::X64, "10.0"),
                Path::new("l"),
            )
            .unwrap();
            assert!(!s.natives.is_empty());
            for native in &s.natives {
                assert!(
                    native.file.url.contains(&format!("natives-{suffix}")),
                    "{}",
                    native.file.url
                );
                assert_eq!(native.exclude, ["META-INF/"]);
            }
        }
    }

    #[test]
    fn modern_versions_have_natives_on_the_classpath() {
        let v = version(include_str!("../../../fixtures/mojang/26.4.1.json"));
        let p = platform(Os::Windows, Arch::X64, "10.0.26200");
        let s = select(&v.libraries, &p, Path::new("l")).unwrap();
        assert!(s.natives.is_empty());
        assert!(
            s.classpath
                .iter()
                .any(|f| f.url.contains("natives-windows"))
        );
        assert!(!s.classpath.iter().any(|f| f.url.contains("natives-linux")));
        assert!(
            s.classpath
                .iter()
                .all(|f| f.hash.is_some() && f.size.is_some())
        );
    }

    #[test]
    fn apple_silicon_uses_rosetta_only_for_old_versions() {
        let mac = platform(Os::Macos, Arch::Arm64, "15.0");
        for (json, arch) in [
            (
                include_str!("../../../fixtures/mojang/1.8.9.json"),
                Arch::X64,
            ),
            (
                include_str!("../../../fixtures/mojang/1.20.1.json"),
                Arch::Arm64,
            ),
            (
                include_str!("../../../fixtures/mojang/26.4.1.json"),
                Arch::Arm64,
            ),
        ] {
            assert_eq!(game_platform(&version(json).libraries, &mac).arch, arch);
        }
    }
}
