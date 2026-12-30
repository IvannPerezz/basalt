//! What every source has in common.

use basalt_net::Hash;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Modrinth,
    CurseForge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    Mod,
    ResourcePack,
    DataPack,
    Shader,
    Modpack,
    /// For servers. It does nothing in the game.
    Plugin,
}

const SHADER_LOADERS: &[&str] = &["iris", "optifine", "canvas", "vanilla"];
const PLUGIN_LOADERS: &[&str] = &[
    "bukkit",
    "bungeecord",
    "folia",
    "geyser",
    "paper",
    "purpur",
    "spigot",
    "sponge",
    "velocity",
    "waterfall",
];

impl ProjectKind {
    /// What a list of loaders means. Some projects are several things at the same time.
    #[must_use]
    pub fn of_loaders(loaders: &[String]) -> Vec<Self> {
        let mut kinds = Vec::new();
        for loader in loaders {
            let kind = match loader.as_str() {
                "minecraft" => Self::ResourcePack,
                "datapack" => Self::DataPack,
                "mrpack" => Self::Modpack,
                name if SHADER_LOADERS.contains(&name) => Self::Shader,
                name if PLUGIN_LOADERS.contains(&name) => Self::Plugin,
                _ => Self::Mod,
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        kinds
    }

    /// Loaders that can use this kind of content in an instance with the loader `loader`. For plugins
    /// it is the software of the server.
    #[must_use]
    pub fn loaders(self, loader: Option<&str>, game: &str) -> Vec<String> {
        let names: &[&str] = match (self, loader) {
            (Self::ResourcePack, _) => &["minecraft"],
            (Self::DataPack, _) => &["datapack"],
            (Self::Shader, _) => SHADER_LOADERS,
            // Quilt loads Fabric mods, and the first NeoForge was still compatible with Forge.
            (Self::Mod, Some("quilt")) => &["quilt", "fabric"],
            (Self::Mod, Some("neoforge")) if game == "1.20.1" => &["neoforge", "forge"],
            (Self::Mod, Some(loader)) => return vec![loader.into()],
            // Paper runs what was made for Spigot, and Spigot what was made for Bukkit. Folia only runs
            // what says that it is ready for it.
            (Self::Plugin, Some("purpur")) => &["purpur", "paper", "spigot", "bukkit"],
            (Self::Plugin, Some("paper")) => &["paper", "spigot", "bukkit"],
            (Self::Plugin, Some("spigot")) => &["spigot", "bukkit"],
            (Self::Plugin, Some("waterfall")) => &["waterfall", "bungeecord"],
            (Self::Plugin, Some(software)) => return vec![software.into()],
            (Self::Mod | Self::Modpack | Self::Plugin, _) => &[],
        };
        names.iter().map(|&name| name.into()).collect()
    }
}

/// How finished a version is, according to its author.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
// The generated types already have another `Channel`.
#[serde(rename = "VersionChannel", rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Release,
    Beta,
    Alpha,
}

impl Channel {
    /// This channel and the more finished ones.
    #[must_use]
    pub fn and_better(self) -> Vec<Self> {
        [Self::Release, Self::Beta, Self::Alpha]
            .into_iter()
            .filter(|&channel| channel <= self)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Relevance,
    Downloads,
    Follows,
    Newest,
    Updated,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SearchQuery {
    pub text: String,
    pub kind: ProjectKind,
    pub sort: Sort,
    pub offset: u32,
    pub limit: u32,
    /// Any of them.
    pub games: Vec<String>,
    /// Any of them.
    pub loaders: Vec<String>,
    /// All of them.
    pub categories: Vec<String>,
    /// Only what works without installing it on the server.
    pub client_only: bool,
    pub open_source: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SearchPage {
    pub hits: Vec<Hit>,
    pub total: u32,
    /// It did not answer, so only the results of the others are here.
    pub failed: Option<Source>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Hit {
    pub source: Source,
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub follows: u64,
    /// RFC 3339.
    pub updated: String,
    pub categories: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Category {
    pub name: String,
    pub kind: ProjectKind,
    /// Group of categories, such as `resolutions`.
    pub group: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "ContentProject")]
pub struct Project {
    pub source: Source,
    pub id: String,
    pub title: String,
    pub description: String,
    /// HTML that is safe to show.
    pub body: String,
    pub icon_url: Option<String>,
    pub authors: Vec<Author>,
    pub downloads: u64,
    pub follows: u64,
    pub published: String,
    pub updated: String,
    pub license: License,
    pub categories: Vec<String>,
    pub kinds: Vec<ProjectKind>,
    pub games: Vec<String>,
    pub loaders: Vec<String>,
    /// Empty if the source does not tell.
    pub environments: Vec<Environment>,
    pub gallery: Vec<Picture>,
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "ContentAuthor")]
pub struct Author {
    pub name: String,
    /// Written by them, such as `Artist`.
    pub role: Option<String>,
    pub owner: bool,
    /// `None` also if it is in a host that would learn who looks at the project.
    pub picture: Option<String>,
}

/// Where a project has to be to do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Client,
    Server,
    /// In the client and in the server at the same time.
    Both,
    Singleplayer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct License {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Picture {
    pub url: String,
    /// The same picture without reducing it.
    pub full_url: String,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Page,
    Issues,
    Source,
    Wiki,
    Discord,
    Donate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Link {
    pub kind: LinkKind,
    pub url: String,
}

/// Empty lists do not filter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionFilter {
    pub games: Vec<String>,
    pub loaders: Vec<String>,
}

impl VersionFilter {
    #[must_use]
    pub fn allows(&self, version: &Version) -> bool {
        let any = |wanted: &[String], has: &[String]| {
            wanted.is_empty() || wanted.iter().any(|one| has.contains(one))
        };
        any(&self.games, &version.games) && any(&self.loaders, &version.loaders)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "ContentVersion")]
pub struct Version {
    pub id: String,
    pub project: String,
    pub name: String,
    pub number: String,
    pub channel: Channel,
    pub games: Vec<String>,
    pub loaders: Vec<String>,
    /// RFC 3339, always in UTC, so it can be compared as text.
    pub published: String,
    pub downloads: u64,
    /// HTML that is safe to show, when it was asked for.
    pub changelog: Option<String>,
    pub files: Vec<File>,
    pub dependencies: Vec<Dependency>,
}

impl Version {
    /// The file to install.
    #[must_use]
    pub fn file(&self) -> Option<&File> {
        self.files
            .iter()
            .find(|file| file.primary)
            .or_else(|| self.files.first())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "ContentFile")]
pub struct File {
    pub name: String,
    /// `None` if the author wants it to be downloaded from its page.
    pub url: Option<String>,
    pub size: u64,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
    pub primary: bool,
}

impl File {
    /// The best proof of its content that the source gives.
    #[must_use]
    pub fn hash(&self) -> Option<Hash> {
        let sha512 = self.sha512.clone().map(Hash::Sha512);
        sha512.or_else(|| self.sha1.clone().map(Hash::Sha1))
    }
}

/// A file of the user, with what each source needs to recognize it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalFile {
    pub sha1: String,
    /// See [`crate::fingerprint`].
    pub fingerprint: Option<u32>,
    /// Project that it is already known to be.
    pub project: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum DependencyKind {
    Required,
    Optional,
    Incompatible,
    /// It is already inside the file.
    Embedded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "ContentDependency")]
pub struct Dependency {
    pub kind: DependencyKind,
    pub project: Option<String>,
    pub version: Option<String>,
    /// Something that is not in this source.
    pub file: Option<String>,
}
