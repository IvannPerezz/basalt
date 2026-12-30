//! Modrinth, API version 2.

use std::{collections::HashMap, time::Duration};

use basalt_core::{error::AppError, paths::DataDirs};
use basalt_net::Client;
use futures::future::try_join;
use reqwest::RequestBuilder;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::{
    Author, Category, Channel, ContentProvider, Dependency, DependencyKind, Environment, File, Hit,
    License, Link, LinkKind, LocalFile, Picture, Project, ProjectKind, SearchPage, SearchQuery,
    Sort, Source, Version, VersionFilter,
    markup::{allowed_picture, render},
};

const API: &str = "https://api.modrinth.com/v2";
/// Identifiers in one address, far below the limits of its length.
const PER_ADDRESS: usize = 100;
const PER_BODY: usize = 500;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Modrinth {
    net: Client,
    api: String,
}

#[derive(Deserialize)]
struct ApiPage {
    hits: Vec<ApiHit>,
    total_hits: u32,
}

#[derive(Deserialize)]
struct ApiHit {
    project_id: String,
    title: String,
    author: String,
    organization: Option<String>,
    description: String,
    icon_url: Option<String>,
    downloads: u64,
    follows: u64,
    date_modified: String,
    #[serde(default)]
    display_categories: Vec<String>,
}

#[derive(Deserialize)]
struct ApiProject {
    id: String,
    title: String,
    description: String,
    #[serde(default)]
    body: String,
    project_type: String,
    icon_url: Option<String>,
    downloads: u64,
    followers: u64,
    published: String,
    updated: String,
    license: ApiLicense,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    additional_categories: Vec<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    environment: Vec<String>,
    #[serde(default)]
    client_side: String,
    #[serde(default)]
    server_side: String,
    #[serde(default)]
    gallery: Vec<ApiPicture>,
    issues_url: Option<String>,
    source_url: Option<String>,
    wiki_url: Option<String>,
    discord_url: Option<String>,
    #[serde(default)]
    donation_urls: Vec<ApiDonation>,
}

#[derive(Deserialize)]
struct ApiLicense {
    id: String,
    #[serde(default)]
    name: String,
    url: Option<String>,
}

#[derive(Deserialize)]
struct ApiPicture {
    url: String,
    raw_url: Option<String>,
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    ordering: i64,
}

#[derive(Deserialize)]
struct ApiDonation {
    url: String,
}

#[derive(Deserialize)]
struct ApiMember {
    #[serde(default)]
    role: String,
    #[serde(default)]
    ordering: i64,
    user: ApiUser,
}
#[derive(Deserialize)]
struct ApiUser {
    username: String,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct ApiVersion {
    id: String,
    project_id: String,
    name: String,
    version_number: String,
    version_type: Channel,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    date_published: String,
    downloads: u64,
    changelog: Option<String>,
    files: Vec<ApiFile>,
    #[serde(default)]
    dependencies: Vec<ApiDependency>,
}

#[derive(Deserialize)]
struct ApiFile {
    hashes: ApiHashes,
    url: String,
    filename: String,
    primary: bool,
    size: u64,
}
#[derive(Deserialize)]
struct ApiHashes {
    sha1: String,
    sha512: String,
}

#[derive(Deserialize)]
struct ApiDependency {
    version_id: Option<String>,
    project_id: Option<String>,
    file_name: Option<String>,
    dependency_type: DependencyKind,
}

#[derive(Deserialize)]
struct ApiCategory {
    name: String,
    project_type: String,
    header: String,
}

/// Only pages: an address of a stranger must never open anything else.
fn page(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with("https://") || url.starts_with("http://"))
}

fn picture(url: Option<String>) -> Option<String> {
    url.filter(|url| allowed_picture(url))
}

/// What the site says for each answer. The older pair is only for projects that have not been reviewed.
fn environments(found: &ApiProject) -> Vec<Environment> {
    use Environment::{Both, Client, Server, Singleplayer};
    let places: &[Environment] = match found.environment.first().map_or("", String::as_str) {
        "client_and_server" => &[Both],
        "client_only" => &[Client],
        "client_only_server_optional" => &[Client, Both],
        "singleplayer_only" => &[Singleplayer],
        "server_only" => &[Server, Singleplayer],
        "server_only_client_optional" => &[Server, Both],
        "dedicated_server_only" => &[Server],
        "client_or_server" => &[Client, Server],
        "client_or_server_prefers_both" => &[Client, Server, Both],
        _ => match (found.client_side.as_str(), found.server_side.as_str()) {
            ("required", "required") => &[Both],
            ("required" | "optional", "unsupported") => &[Client],
            ("unsupported", "required" | "optional") => &[Server],
            ("required", "optional") => &[Client, Both],
            ("optional", "required") => &[Server, Both],
            ("optional", "optional") => &[Client, Server, Both],
            _ => &[],
        },
    };
    places.to_vec()
}

impl From<ApiMember> for Author {
    fn from(member: ApiMember) -> Self {
        Self {
            owner: member.role == "Owner",
            role: Some(member.role).filter(|role| !role.is_empty()),
            name: member.user.username,
            picture: picture(member.user.avatar_url),
        }
    }
}

fn kind_name(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::Mod => "mod",
        ProjectKind::ResourcePack => "resourcepack",
        ProjectKind::DataPack => "datapack",
        ProjectKind::Shader => "shader",
        ProjectKind::Modpack => "modpack",
        ProjectKind::Plugin => "plugin",
    }
}

impl From<ApiHit> for Hit {
    fn from(hit: ApiHit) -> Self {
        Self {
            source: Source::Modrinth,
            id: hit.project_id,
            title: hit.title,
            author: hit.organization.unwrap_or(hit.author),
            description: hit.description,
            icon_url: picture(hit.icon_url),
            downloads: hit.downloads,
            follows: hit.follows,
            updated: hit.date_modified,
            categories: hit.display_categories,
        }
    }
}

impl From<ApiProject> for Project {
    fn from(found: ApiProject) -> Self {
        let environments = environments(&found);
        let mut gallery = found.gallery;
        gallery.sort_by_key(|picture| picture.ordering);
        let own = format!("https://modrinth.com/project/{}", found.id);
        let links = [
            (LinkKind::Page, Some(own)),
            (LinkKind::Source, found.source_url),
            (LinkKind::Issues, found.issues_url),
            (LinkKind::Wiki, found.wiki_url),
            (LinkKind::Discord, found.discord_url),
        ];
        let donations = found
            .donation_urls
            .into_iter()
            .map(|donation| (LinkKind::Donate, Some(donation.url)));
        Self {
            source: Source::Modrinth,
            // A modpack also lists the loaders of its mods.
            kinds: if found.project_type == "modpack" {
                vec![ProjectKind::Modpack]
            } else {
                ProjectKind::of_loaders(&found.loaders)
            },
            title: found.title,
            description: found.description,
            body: render(&found.body),
            icon_url: picture(found.icon_url),
            authors: Vec::new(),
            downloads: found.downloads,
            follows: found.followers,
            published: found.published,
            updated: found.updated,
            license: License {
                name: Some(found.license.name)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| {
                        let id = found.license.id;
                        id.strip_prefix("LicenseRef-")
                            .unwrap_or(&id)
                            .replace('-', " ")
                    }),
                url: page(found.license.url),
            },
            categories: [found.categories, found.additional_categories].concat(),
            games: found.game_versions,
            loaders: found.loaders,
            environments,
            gallery: gallery
                .into_iter()
                .filter(|one| allowed_picture(&one.url))
                .map(|one| Picture {
                    full_url: picture(one.raw_url).unwrap_or_else(|| one.url.clone()),
                    url: one.url,
                    title: one.title,
                    description: one.description,
                })
                .collect(),
            links: links
                .into_iter()
                .chain(donations)
                .filter_map(|(kind, url)| {
                    Some(Link {
                        kind,
                        url: page(url)?,
                    })
                })
                .collect(),
            id: found.id,
        }
    }
}

impl From<ApiVersion> for Version {
    fn from(found: ApiVersion) -> Self {
        Self {
            id: found.id,
            project: found.project_id,
            name: found.name,
            number: found.version_number,
            channel: found.version_type,
            games: found.game_versions,
            loaders: found.loaders,
            published: found.date_published,
            downloads: found.downloads,
            changelog: found
                .changelog
                .filter(|text| !text.trim().is_empty())
                .map(|text| render(&text)),
            files: found
                .files
                .into_iter()
                .map(|file| File {
                    name: file.filename,
                    url: Some(file.url),
                    size: file.size,
                    sha1: Some(file.hashes.sha1),
                    sha512: Some(file.hashes.sha512),
                    primary: file.primary,
                })
                .collect(),
            dependencies: found
                .dependencies
                .into_iter()
                .map(|one| Dependency {
                    kind: one.dependency_type,
                    project: one.project_id,
                    version: one.version_id,
                    file: one.file_name,
                })
                .collect(),
        }
    }
}

/// Every group is required, and any of its values is enough.
fn facets(query: &SearchQuery) -> String {
    let any = |name: &str, values: &[String]| -> Vec<String> {
        values.iter().map(|v| format!("{name}:{v}")).collect()
    };
    let mut groups = vec![
        vec![format!("project_type:{}", kind_name(query.kind))],
        any("versions", &query.games),
        any("categories", &query.loaders),
    ];
    groups.extend(
        query
            .categories
            .iter()
            .map(|c| vec![format!("categories:{c}")]),
    );
    if query.client_only {
        groups.push(vec![
            "client_side:optional".into(),
            "client_side:required".into(),
        ]);
        groups.push(vec![
            "server_side:optional".into(),
            "server_side:unsupported".into(),
        ]);
    }
    if query.open_source {
        groups.push(vec!["open_source:true".into()]);
    }
    groups.retain(|group| !group.is_empty());
    json!(groups).to_string()
}

/// Project names go in the path of the address.
fn check(id: &str) -> Result<&str, AppError> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "!@$()`.+,\"-_'".contains(c);
    if id.is_empty() || id.len() > 64 || id.starts_with('.') || !id.chars().all(plain) {
        return Err(AppError::InvalidInput(format!("project {id:?}")));
    }
    Ok(id)
}

impl Modrinth {
    #[must_use]
    pub fn new(net: Client) -> Self {
        Self::at(net, API)
    }

    /// The same API in another place, for tests.
    #[must_use]
    pub fn at(net: Client, api: impl Into<String>) -> Self {
        Self {
            net,
            api: api.into(),
        }
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        cancel: &CancellationToken,
        place: &str,
        build: impl Fn(&reqwest::Client, String) -> RequestBuilder,
    ) -> Result<T, AppError> {
        let url = format!("{}/{place}", self.api);
        let reply = self
            .net
            .call(cancel, |http| build(http, url.clone()))
            .await?;
        match reply.status {
            200 => serde_json::from_slice(&reply.body)
                .map_err(|e| AppError::InvalidData(format!("{url}: {e}"))),
            404 | 410 => Err(AppError::NotFound(url)),
            status => Err(AppError::Network {
                message: format!("{status} from {url}"),
                retryable: false,
            }),
        }
    }

    async fn get<T: DeserializeOwned>(
        &self,
        place: &str,
        values: &[(&str, String)],
        cancel: &CancellationToken,
    ) -> Result<T, AppError> {
        self.ask(cancel, place, |http, url| http.get(url).query(values))
            .await
    }

    /// One version with its changes.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn version(&self, id: &str, cancel: &CancellationToken) -> Result<Version, AppError> {
        let found: ApiVersion = self
            .get(&format!("version/{}", check(id)?), &[], cancel)
            .await?;
        Ok(found.into())
    }

    /// Categories of every kind of project. They change very little, so they are stored for a day.
    ///
    /// # Errors
    /// Network errors when nothing is stored, or cancellation.
    pub async fn categories(
        &self,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Vec<Category>, AppError> {
        let url = format!("{}/tag/category", self.api);
        let cache = dirs.cache().join("modrinth").join("categories.json");
        let list: Vec<ApiCategory> = self.net.get_json_cached(&url, &cache, DAY, cancel).await?;
        let mut categories = Vec::new();
        for one in list {
            let kinds: &[ProjectKind] = match one.project_type.as_str() {
                // Data packs and plugins use the categories of the mods.
                "mod" => &[ProjectKind::Mod, ProjectKind::DataPack, ProjectKind::Plugin],
                "resourcepack" => &[ProjectKind::ResourcePack],
                "shader" => &[ProjectKind::Shader],
                "modpack" => &[ProjectKind::Modpack],
                _ => &[],
            };
            categories.extend(kinds.iter().map(|&kind| Category {
                name: one.name.clone(),
                kind,
                group: one.header.clone(),
            }));
        }
        Ok(categories)
    }
}

impl ContentProvider for Modrinth {
    async fn search(
        &self,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> Result<SearchPage, AppError> {
        let index = match query.sort {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
            Sort::Updated => "updated",
        };
        let values = [
            ("query", query.text.trim().to_owned()),
            ("facets", facets(query)),
            ("index", index.into()),
            ("offset", query.offset.to_string()),
            ("limit", query.limit.min(100).to_string()),
        ];
        let page: ApiPage = self.get("search", &values, cancel).await?;
        Ok(SearchPage {
            hits: page.hits.into_iter().map(Into::into).collect(),
            failed: None,
            total: page.total_hits,
        })
    }

    async fn project(&self, id: &str, cancel: &CancellationToken) -> Result<Project, AppError> {
        let id = check(id)?;
        let (project, members) = (format!("project/{id}"), format!("project/{id}/members"));
        let (found, mut team) = try_join(
            self.get::<ApiProject>(&project, &[], cancel),
            self.get::<Vec<ApiMember>>(&members, &[], cancel),
        )
        .await?;
        let mut project = Project::from(found);
        team.sort_by_key(|member| (member.role != "Owner", member.ordering));
        project.authors = team.into_iter().map(Author::from).collect();
        Ok(project)
    }

    async fn projects(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Project>, AppError> {
        let mut projects = Vec::new();
        for part in ids.chunks(PER_ADDRESS) {
            let ids = [("ids", json!(part).to_string())];
            let found: Vec<ApiProject> = self.get("projects", &ids, cancel).await?;
            projects.extend(found.into_iter().map(|mut one| {
                // Preparing long texts takes time, and nobody reads them in a list.
                one.body.clear();
                Project::from(one)
            }));
        }
        Ok(projects)
    }

    async fn versions(
        &self,
        project: &str,
        filter: &VersionFilter,
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let mut values = vec![("include_changelog", "false".to_owned())];
        if !filter.games.is_empty() {
            values.push(("game_versions", json!(filter.games).to_string()));
        }
        if !filter.loaders.is_empty() {
            values.push(("loaders", json!(filter.loaders).to_string()));
        }
        let place = format!("project/{}/version", check(project)?);
        let found: Vec<ApiVersion> = self.get(&place, &values, cancel).await?;
        let mut versions: Vec<_> = found.into_iter().map(Version::from).collect();
        versions.sort_by(|a, b| b.published.cmp(&a.published));
        Ok(versions)
    }

    async fn versions_by_id(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let mut versions = Vec::new();
        for part in ids.chunks(PER_ADDRESS) {
            let ids = [("ids", json!(part).to_string())];
            let found: Vec<ApiVersion> = self.get("versions", &ids, cancel).await?;
            versions.extend(found.into_iter().map(Version::from));
        }
        Ok(versions)
    }

    async fn identify(
        &self,
        files: &[LocalFile],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let mut all = HashMap::new();
        for part in files.chunks(PER_BODY) {
            let part: Vec<&str> = part.iter().map(|file| file.sha1.as_str()).collect();
            let body = json!({ "hashes": part, "algorithm": "sha1" });
            let found: HashMap<String, ApiVersion> = self
                .ask(cancel, "version_files", |http, url| {
                    http.post(url).json(&body)
                })
                .await?;
            all.extend(found.into_iter().map(|(hash, v)| (hash, v.into())));
        }
        Ok(all)
    }

    async fn newest(
        &self,
        files: &[LocalFile],
        filter: &VersionFilter,
        channels: &[Channel],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let mut all = HashMap::new();
        for part in files.chunks(PER_BODY) {
            let part: Vec<&str> = part.iter().map(|file| file.sha1.as_str()).collect();
            let body = json!({
                "hashes": part,
                "algorithm": "sha1",
                "game_versions": filter.games,
                "loaders": filter.loaders,
                "version_types": channels,
            });
            let found: HashMap<String, ApiVersion> = self
                .ask(cancel, "version_files/update", |http, url| {
                    http.post(url).json(&body)
                })
                .await?;
            all.extend(found.into_iter().map(|(hash, v)| (hash, v.into())));
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use basalt_net::NetConfig;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, method, path, query_param},
    };

    fn fixture(name: &str) -> String {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/modrinth");
        std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap()
    }

    fn modrinth(server: &MockServer) -> Modrinth {
        let config = NetConfig {
            https_only: false,
            attempts: 1,
            ..NetConfig::default()
        };
        Modrinth::at(Client::new(config).unwrap(), server.uri())
    }

    fn query(kind: ProjectKind) -> SearchQuery {
        SearchQuery {
            text: " sodium ".into(),
            kind,
            sort: Sort::Downloads,
            offset: 20,
            limit: 20,
            games: vec!["26.4.1".into()],
            loaders: vec!["quilt".into(), "fabric".into()],
            categories: vec!["optimization".into(), "utility".into()],
            client_only: true,
            open_source: true,
        }
    }

    #[test]
    fn filters_are_groups_that_must_all_match() {
        let groups: Vec<Vec<String>> =
            serde_json::from_str(&facets(&query(ProjectKind::Mod))).unwrap();
        assert_eq!(
            groups,
            [
                vec!["project_type:mod"],
                vec!["versions:26.4.1"],
                vec!["categories:quilt", "categories:fabric"],
                vec!["categories:optimization"],
                vec!["categories:utility"],
                vec!["client_side:optional", "client_side:required"],
                vec!["server_side:optional", "server_side:unsupported"],
                vec!["open_source:true"],
            ]
        );
    }

    #[tokio::test]
    async fn the_owner_is_first_and_pictures_of_other_sites_are_left_out() {
        let server = MockServer::start().await;
        let member = |role: &str, name: &str, avatar: &str| json!({ "role": role, "ordering": 0, "user": { "username": name, "avatar_url": avatar } });
        let team = json!([
            member("Artist", "b", "https://cdn.modrinth.com/b.webp"),
            member("Owner", "a", "https://avatars.example/a.png"),
        ]);
        let mut project: serde_json::Value =
            serde_json::from_str(&fixture("project_sodium")).unwrap();
        // A project without the newer value.
        project["environment"] = json!([]);
        project["client_side"] = json!("optional");
        project["server_side"] = json!("required");
        for (place, answer) in [("/project/x", project), ("/project/x/members", team)] {
            Mock::given(path(place))
                .respond_with(ResponseTemplate::new(200).set_body_json(answer))
                .mount(&server)
                .await;
        }
        let found = modrinth(&server)
            .project("x", &CancellationToken::new())
            .await
            .unwrap();
        let [owner, artist] = &found.authors[..] else {
            panic!("{:?}", found.authors)
        };
        assert!(owner.owner && owner.name == "a" && owner.picture.is_none());
        assert!(!artist.owner && artist.picture.is_some());
        assert_eq!(found.environments, [Environment::Server, Environment::Both]);
    }

    #[tokio::test]
    async fn reads_real_answers() {
        let server = MockServer::start().await;
        let answer =
            |name: &str| ResponseTemplate::new(200).set_body_raw(fixture(name), "application/json");
        for (place, name) in [
            ("/project/sodium", "project_sodium"),
            ("/project/sodium/members", "members_sodium"),
            ("/project/iris/version", "versions_iris_1.21.1"),
            ("/tag/category", "tag_category"),
        ] {
            Mock::given(method("GET"))
                .and(path(place))
                .respond_with(answer(name))
                .mount(&server)
                .await;
        }
        Mock::given(path("/search"))
            .and(query_param("query", "sodium"))
            .and(query_param("index", "downloads"))
            .and(query_param("offset", "20"))
            .respond_with(answer("search_mod"))
            .mount(&server)
            .await;
        let (api, cancel) = (modrinth(&server), CancellationToken::new());

        let page = api.search(&query(ProjectKind::Mod), &cancel).await.unwrap();
        assert!(page.total > 100 && !page.hits.is_empty());

        let sodium = api.project("sodium", &cancel).await.unwrap();
        assert_eq!(
            (sodium.id.as_str(), sodium.title.as_str()),
            ("AANobbMI", "Sodium")
        );
        assert_eq!(sodium.kinds, [ProjectKind::Mod]);
        assert_eq!(sodium.license.name, "Polyform Shield 1.0.0");
        assert_eq!(sodium.authors[0].role.as_deref(), Some("Maintainer"));
        assert_eq!(sodium.environments, [Environment::Client]);
        assert!(!sodium.gallery.is_empty());
        assert_eq!(sodium.links[0].kind, LinkKind::Page);
        assert!(sodium.body.contains("<p>"));

        let versions = api
            .versions("iris", &VersionFilter::default(), &cancel)
            .await
            .unwrap();
        let newest = &versions[0];
        assert!(versions.iter().all(|v| v.published <= newest.published));
        assert_eq!(newest.file().unwrap().sha512.as_ref().unwrap().len(), 128);
        assert!(versions.iter().any(|v| {
            v.dependencies
                .iter()
                .any(|d| d.kind == DependencyKind::Required && d.project.is_some())
        }));

        let dir = tempfile::tempdir().unwrap();
        let categories = api
            .categories(&DataDirs::new(dir.path().into()), &cancel)
            .await
            .unwrap();
        for kind in [
            ProjectKind::Mod,
            ProjectKind::DataPack,
            ProjectKind::ResourcePack,
            ProjectKind::Shader,
        ] {
            assert!(categories.iter().any(|c| c.kind == kind), "{kind:?}");
        }
    }

    #[tokio::test]
    async fn asks_for_updates_in_one_request() {
        let server = MockServer::start().await;
        let versions: Vec<serde_json::Value> =
            serde_json::from_str(&fixture("versions_sodium_26.4.1")).unwrap();
        Mock::given(method("POST"))
            .and(path("/version_files/update"))
            .and(body_partial_json(json!({
                "algorithm": "sha1", "hashes": ["aa", "bb"], "loaders": ["fabric"],
                "game_versions": ["26.4.1"], "version_types": ["release", "beta"],
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "aa": versions[0] })))
            .expect(1)
            .mount(&server)
            .await;
        let filter = VersionFilter {
            games: vec!["26.4.1".into()],
            loaders: vec!["fabric".into()],
        };
        let found = modrinth(&server)
            .newest(
                &["aa", "bb"].map(|sha1| LocalFile {
                    sha1: sha1.into(),
                    ..LocalFile::default()
                }),
                &filter,
                &Channel::Beta.and_better(),
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found["aa"].project, "AANobbMI");
    }

    #[tokio::test]
    async fn strange_names_never_reach_the_network() {
        let server = MockServer::start().await;
        let (api, cancel) = (modrinth(&server), CancellationToken::new());
        for bad in ["", "..", "a/b", "a?b", "a#b", "%2e%2e"] {
            assert!(
                matches!(
                    api.project(bad, &cancel).await,
                    Err(AppError::InvalidInput(_))
                ),
                "{bad}"
            );
        }
        assert!(matches!(
            api.project("missing", &cancel).await,
            Err(AppError::NotFound(_))
        ));
    }
}
