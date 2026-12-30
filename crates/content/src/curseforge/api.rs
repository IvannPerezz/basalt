//! What the API answers, as its documentation describes it, and what it means here.

use serde::Deserialize;

use super::{Classes, identifier};
use crate::{
    Author, Channel, Dependency, DependencyKind, File, Hit, License, Link, LinkKind, Picture,
    Project, ProjectKind, Source, Version, markup::allowed_picture,
};

/// Loaders by their number in the API.
const LOADERS: &[(u32, &str, &str)] = &[
    (1, "forge", "Forge"),
    (4, "fabric", "Fabric"),
    (5, "quilt", "Quilt"),
    (6, "neoforge", "NeoForge"),
];

pub(super) fn loader_label(id: &str) -> Option<&'static str> {
    let found = LOADERS.iter().find(|(_, name, _)| *name == id);
    found.map(|(_, _, label)| *label)
}

pub(super) fn loader_number(id: &str) -> Option<u32> {
    let found = LOADERS.iter().find(|(_, name, _)| *name == id);
    found.map(|(number, _, _)| *number)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiCategory {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub slug: String,
    pub is_class: Option<bool>,
    pub class_id: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiMod {
    pub id: u32,
    name: String,
    links: Option<ApiLinks>,
    #[serde(default)]
    summary: String,
    // The documentation says that it is an integer, but others have received decimals.
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    categories: Vec<ApiCategory>,
    pub class_id: Option<u32>,
    #[serde(default)]
    authors: Vec<ApiAuthor>,
    logo: Option<ApiAsset>,
    #[serde(default)]
    screenshots: Vec<ApiAsset>,
    #[serde(default)]
    latest_files_indexes: Vec<ApiIndex>,
    date_created: String,
    date_modified: String,
    allow_mod_distribution: Option<bool>,
    #[serde(default)]
    thumbs_up_count: u64,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiLinks {
    website_url: Option<String>,
    wiki_url: Option<String>,
    issues_url: Option<String>,
    source_url: Option<String>,
}

#[derive(Deserialize)]
struct ApiAuthor {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiAsset {
    title: Option<String>,
    description: Option<String>,
    thumbnail_url: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiIndex {
    game_version: String,
    mod_loader: Option<u32>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiFile {
    pub id: u32,
    pub mod_id: u32,
    pub is_available: bool,
    display_name: String,
    file_name: String,
    release_type: u32,
    #[serde(default)]
    hashes: Vec<ApiHash>,
    file_date: String,
    file_length: u64,
    #[serde(default)]
    download_count: f64,
    download_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    dependencies: Vec<ApiDependency>,
    pub is_server_pack: Option<bool>,
    #[serde(default)]
    pub file_fingerprint: u64,
}

#[derive(Clone, Deserialize)]
struct ApiHash {
    value: String,
    algo: u32,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiDependency {
    mod_id: u32,
    relation_type: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiPagination {
    pub total_count: u32,
}

/// Counts are never negative, and the ones with decimals are only shown.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn count(value: f64) -> u64 {
    value.max(0.0) as u64
}

fn picture(url: Option<String>) -> Option<String> {
    url.filter(|url| allowed_picture(url))
}

/// Only pages: an address of a stranger must never open anything else.
fn page(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with("https://") || url.starts_with("http://"))
}

/// The names that the rest of the app uses for what a file works with.
fn loaders(kind: ProjectKind, named: impl Iterator<Item = &'static str>) -> Vec<String> {
    let only = |name: &str| vec![name.to_owned()];
    match kind {
        ProjectKind::ResourcePack => only("minecraft"),
        ProjectKind::DataPack => only("datapack"),
        ProjectKind::Shader => only("iris"),
        ProjectKind::Plugin => only("bukkit"),
        ProjectKind::Mod | ProjectKind::Modpack => {
            let mut found: Vec<String> = named.map(Into::into).collect();
            found.dedup();
            if found.is_empty() && kind == ProjectKind::Mod {
                // Files older than the other loaders do not name any.
                found.push("forge".into());
            }
            found
        }
    }
}

impl ApiMod {
    pub fn kind(&self, classes: &Classes) -> Option<ProjectKind> {
        classes.kind(self.class_id?)
    }

    /// Its author lets other apps download it. Without an answer, each file says it.
    pub fn distributable(&self) -> bool {
        self.allow_mod_distribution != Some(false)
    }

    pub fn hit(self) -> Hit {
        Hit {
            source: Source::CurseForge,
            id: identifier(self.id),
            title: self.name,
            author: self
                .authors
                .into_iter()
                .next()
                .map_or_else(String::new, |author| author.name),
            description: self.summary,
            icon_url: picture(self.logo.and_then(|logo| logo.thumbnail_url)),
            downloads: count(self.download_count),
            follows: self.thumbs_up_count,
            updated: self.date_modified,
            categories: self.categories.into_iter().map(|one| one.name).collect(),
        }
    }

    pub fn project(self, classes: &Classes, body: String) -> Project {
        let kind = self.kind(classes);
        let (mut games, mut named) = (Vec::new(), Vec::new());
        for index in &self.latest_files_indexes {
            if !games.contains(&index.game_version) {
                games.push(index.game_version.clone());
            }
            let loader = LOADERS
                .iter()
                .find(|(number, _, _)| Some(*number) == index.mod_loader);
            if let Some((_, name, _)) = loader
                && !named.contains(name)
            {
                named.push(*name);
            }
        }
        let links = self.links.unwrap_or_default();
        let links = [
            (LinkKind::Page, links.website_url),
            (LinkKind::Source, links.source_url),
            (LinkKind::Issues, links.issues_url),
            (LinkKind::Wiki, links.wiki_url),
        ];
        Project {
            source: Source::CurseForge,
            id: identifier(self.id),
            title: self.name,
            description: self.summary,
            body,
            icon_url: picture(self.logo.and_then(|logo| logo.thumbnail_url)),
            authors: self
                .authors
                .into_iter()
                .map(|author| Author {
                    name: author.name,
                    role: None,
                    owner: false,
                    picture: None,
                })
                .collect(),
            // Nor where it works.
            environments: Vec::new(),
            downloads: count(self.download_count),
            follows: self.thumbs_up_count,
            published: self.date_created,
            updated: self.date_modified,
            // The API does not tell the license.
            license: License {
                name: String::new(),
                url: None,
            },
            categories: self.categories.into_iter().map(|one| one.name).collect(),
            loaders: kind.map_or_else(Vec::new, |kind| loaders(kind, named.into_iter())),
            kinds: kind.into_iter().collect(),
            games,
            gallery: self
                .screenshots
                .into_iter()
                .filter_map(|one| {
                    let full_url = picture(one.url)?;
                    Some(Picture {
                        url: picture(one.thumbnail_url).unwrap_or_else(|| full_url.clone()),
                        full_url,
                        title: one.title.filter(|text| !text.is_empty()),
                        description: one.description.filter(|text| !text.is_empty()),
                    })
                })
                .collect(),
            links: links
                .into_iter()
                .filter_map(|(kind, url)| {
                    Some(Link {
                        kind,
                        url: page(url)?,
                    })
                })
                .collect(),
        }
    }
}

impl ApiFile {
    /// `distributable` is what the project says about all its files.
    pub fn version(self, kind: ProjectKind, distributable: bool) -> Version {
        let label = |text: &String| {
            let found = LOADERS.iter().find(|(_, _, label)| label == text);
            found.map(|(_, name, _)| *name)
        };
        let named: Vec<&str> = self.game_versions.iter().filter_map(label).collect();
        // The list also has loaders, sides ("Client") and Java versions.
        let games = self
            .game_versions
            .iter()
            .filter(|text| text.starts_with(|c: char| c.is_ascii_digit()))
            .cloned()
            .collect();
        let sha1 = self.hashes.into_iter().find(|hash| hash.algo == 1);
        Version {
            id: identifier(self.id),
            project: identifier(self.mod_id),
            number: self
                .display_name
                .strip_suffix(".jar")
                .or_else(|| self.display_name.strip_suffix(".zip"))
                .unwrap_or(&self.display_name)
                .to_owned(),
            name: self.display_name,
            channel: match self.release_type {
                1 => Channel::Release,
                2 => Channel::Beta,
                _ => Channel::Alpha,
            },
            games,
            loaders: loaders(kind, named.into_iter()),
            published: self.file_date,
            downloads: count(self.download_count),
            changelog: None,
            files: vec![File {
                name: self.file_name,
                // Without one the author wants people to visit the page. Nothing guesses it.
                url: self.download_url.filter(|_| distributable),
                size: self.file_length,
                sha1: sha1.map(|hash| hash.value.to_lowercase()),
                sha512: None,
                primary: true,
            }],
            dependencies: self
                .dependencies
                .into_iter()
                .filter_map(|one| {
                    let kind = match one.relation_type {
                        1 | 6 => DependencyKind::Embedded,
                        2 => DependencyKind::Optional,
                        3 => DependencyKind::Required,
                        5 => DependencyKind::Incompatible,
                        _ => return None,
                    };
                    Some(Dependency {
                        kind,
                        project: Some(identifier(one.mod_id)),
                        version: None,
                        file: None,
                    })
                })
                .collect(),
        }
    }
}
