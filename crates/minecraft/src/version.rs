//! Version JSON files and how mod loader versions build on top of the vanilla ones.

use std::path::Path;

use basalt_core::{error::AppError, paths::safe_join};
use basalt_net::{Download, Hash};
use serde::Deserialize;

use crate::{
    library::{Coordinate, Library},
    rules::Rule,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default)]
    pub inherits_from: Option<String>,
    /// Version whose client JAR is used, when it is not this one.
    #[serde(default)]
    pub jar: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub logging: Option<Logging>,
    /// Since 1.13.
    #[serde(default)]
    pub arguments: Option<Arguments>,
    /// Up to 1.12.2.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

impl Artifact {
    pub(crate) fn download(&self, root: &Path, default_path: &str) -> Result<Download, AppError> {
        Ok(Download {
            url: self.url.clone(),
            path: safe_join(root, self.path.as_deref().unwrap_or(default_path))?,
            size: Some(self.size),
            hash: Some(Hash::Sha1(self.sha1.clone())),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionDownloads {
    pub client: Option<Artifact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
    /// Tuning flags to use unless the user sets their own.
    #[serde(default)]
    pub default_user_jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: OneOrMany,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl VersionJson {
    /// Applies `self` (for example a Fabric profile) on top of the version it inherits from.
    ///
    /// The child replaces single values and libraries with the same `group:artifact[:classifier]`,
    /// and adds its arguments after those of the parent.
    #[must_use]
    pub fn on_top_of(self, parent: Self) -> Self {
        let keys: Vec<Coordinate> = self
            .libraries
            .iter()
            .filter_map(|l| l.name.parse().ok())
            .collect();
        let inherited = parent.libraries.into_iter().filter(|library| {
            library
                .name
                .parse::<Coordinate>()
                .map_or(true, |c| keys.iter().all(|k| k.key() != c.key()))
        });
        // The child goes first: mod loaders expect their libraries to win on the classpath.
        let libraries = self.libraries.iter().cloned().chain(inherited).collect();
        let arguments = match (parent.arguments, self.arguments) {
            (Some(mut base), Some(own)) => {
                base.game.extend(own.game);
                base.jvm.extend(own.jvm);
                base.default_user_jvm.extend(own.default_user_jvm);
                Some(base)
            }
            (base, own) => own.or(base),
        };
        Self {
            jar: self.jar.or(parent.jar).or(Some(parent.id)),
            id: self.id,
            inherits_from: parent.inherits_from,
            main_class: self.main_class.or(parent.main_class),
            kind: self.kind.or(parent.kind),
            asset_index: self.asset_index.or(parent.asset_index),
            downloads: self.downloads.or(parent.downloads),
            java_version: self.java_version.or(parent.java_version),
            libraries,
            // Forge declares an empty one. Losing the settings of Mojang would bring back Log4Shell.
            logging: self
                .logging
                .filter(|l| l.client.is_some())
                .or(parent.logging),
            arguments,
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
        }
    }

    /// Java required by the game. Versions that do not say it predate Java 9.
    #[must_use]
    pub fn java(&self) -> JavaVersion {
        self.java_version.clone().unwrap_or_else(|| JavaVersion {
            component: "jre-legacy".into(),
            major_version: 8,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> VersionJson {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn combines_the_real_fabric_profile_with_a_vanilla_version() {
        let vanilla = parse(include_str!("../../../fixtures/mojang/26.4.1.json"));
        let count = vanilla.libraries.len();
        let jvm = vanilla.arguments.as_ref().unwrap().jvm.len();
        let fabric = parse(include_str!(
            "../../../fixtures/fabric/profile_26.1_0.20.1.json"
        ));
        let own = fabric.libraries.len();
        let v = fabric.on_top_of(vanilla);

        assert_eq!(v.id, "fabric-loader-0.20.1-26.1");
        assert_eq!(v.jar.as_deref(), Some("26.4.1"));
        assert_eq!(v.java().major_version, 25);
        assert!(v.main_class.as_deref().unwrap().contains("KnotClient"));
        assert_eq!(v.libraries.len(), count + own);
        assert_eq!(v.arguments.unwrap().jvm.len(), jvm + 3);
        assert!(v.asset_index.is_some() && v.logging.is_some() && v.inherits_from.is_none());
    }

    #[test]
    fn an_empty_logging_block_keeps_the_log4j_settings_of_mojang() {
        let forge = parse(include_str!("../../../fixtures/forge/version_1.12.2.json"));
        assert!(forge.logging.as_ref().is_some_and(|l| l.client.is_none()));
        let vanilla = parse(include_str!("../../../fixtures/mojang/1.8.9.json"));
        assert!(forge.on_top_of(vanilla).logging.unwrap().client.is_some());
    }

    #[test]
    fn child_libraries_replace_those_with_the_same_key() {
        let parent = parse(
            r#"{"id":"p","libraries":[{"name":"g:a:1"},{"name":"g:a:1:natives"},{"name":"g:b:1"}]}"#,
        );
        let child = parse(r#"{"id":"c","inheritsFrom":"p","libraries":[{"name":"g:a:2"}]}"#);
        let names: Vec<_> = child
            .on_top_of(parent)
            .libraries
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, ["g:a:2", "g:a:1:natives", "g:b:1"]);
    }
}
