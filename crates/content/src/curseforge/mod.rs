//! CurseForge. Its terms forbid storing what the API answers, so nothing of it goes to the disk.

mod api;
mod fingerprint;
mod transport;

use std::collections::{HashMap, HashSet};

use basalt_core::{error::AppError, secret::Secret};
use basalt_net::Client;
use futures::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

use self::api::{ApiCategory, ApiFile, ApiMod, ApiPagination, loader_label, loader_number};
use crate::{
    Category, Channel, ContentProvider, Hit, LocalFile, Project, ProjectKind, SearchPage,
    SearchQuery, Sort, Version, VersionFilter, markup::clean,
};

pub use fingerprint::fingerprint;
pub use transport::{CurseForgeTransport, Direct};

/// Minecraft, among the games of the site.
const GAME: u32 = 432;
const NAME: &str = "CurseForge";
/// Most results of one page.
const PAGE: u32 = 50;
/// Nothing beyond this can be asked for.
const REACH: u32 = 10_000;
/// Most files that are listed of a project. The newest ones come first.
const FILES: u32 = 500;
const PER_BODY: usize = 500;
/// Requests at the same time, when there must be one for each project.
const TOGETHER: usize = 6;

pub struct CurseForge<T = Direct> {
    transport: T,
    /// Kept only while the app is open. Everything else is asked for again.
    classes: OnceCell<Classes>,
}

/// The sections of the site: their numbers are not documented, so they are asked for.
pub(crate) struct Classes {
    kinds: HashMap<u32, ProjectKind>,
    categories: Vec<ApiCategory>,
}

impl Classes {
    fn new(all: Vec<ApiCategory>) -> Self {
        let (classes, categories): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|one| one.is_class.unwrap_or_default());
        let kinds = classes.iter().filter_map(|one| {
            let kind = match one.slug.as_str() {
                "mc-mods" => ProjectKind::Mod,
                "texture-packs" => ProjectKind::ResourcePack,
                "data-packs" => ProjectKind::DataPack,
                "shaders" => ProjectKind::Shader,
                "modpacks" => ProjectKind::Modpack,
                "bukkit-plugins" => ProjectKind::Plugin,
                _ => return None,
            };
            Some((one.id, kind))
        });
        Self {
            kinds: kinds.collect(),
            categories,
        }
    }

    fn kind(&self, class: u32) -> Option<ProjectKind> {
        self.kinds.get(&class).copied()
    }

    fn number(&self, kind: ProjectKind) -> Result<u32, AppError> {
        let found = self.kinds.iter().find(|(_, one)| **one == kind);
        found
            .map(|(number, _)| *number)
            .ok_or_else(|| AppError::NotFound(format!("{kind:?} in {NAME}")))
    }
}

/// Every answer of the API comes inside one of these.
#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    pagination: ApiPagination,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiMatches {
    exact_matches: Vec<ApiMatch>,
}

#[derive(Deserialize)]
struct ApiMatch {
    file: ApiFile,
}

/// What tells its identifiers from the ones of Modrinth, which never have this character.
pub(crate) const PREFIX: &str = "curseforge:";

fn identifier(number: u32) -> String {
    format!("{PREFIX}{number}")
}

fn number(id: &str) -> Result<u32, AppError> {
    let plain = id.strip_prefix(PREFIX).unwrap_or_default();
    plain
        .parse()
        .map_err(|_| AppError::InvalidInput(format!("{NAME} identifier {id:?}")))
}

fn numbers(ids: &[String]) -> Result<Vec<u32>, AppError> {
    ids.iter().map(|id| number(id)).collect()
}

#[derive(Deserialize)]
struct ApiGame {
    id: u32,
}

impl CurseForge {
    /// # Errors
    /// [`AppError::InvalidInput`] if the key has characters that no key has.
    pub fn new(net: &Client, key: &Secret) -> Result<Self, AppError> {
        Ok(Self::over(Direct::new(net, key)?))
    }

    /// The same API in another place, for tests.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn at(net: &Client, key: &Secret, api: &str) -> Result<Self, AppError> {
        Ok(Self::over(Direct::at(net, key, api)?))
    }
}

impl<T: CurseForgeTransport> CurseForge<T> {
    #[must_use]
    pub fn over(transport: T) -> Self {
        Self {
            transport,
            classes: OnceCell::new(),
        }
    }

    /// The client that can download its files.
    #[must_use]
    pub fn downloads(&self) -> &Client {
        self.transport.downloads()
    }

    async fn ask<D: DeserializeOwned>(
        &self,
        place: &str,
        values: &[(&str, String)],
        body: Option<&Value>,
        cancel: &CancellationToken,
    ) -> Result<D, AppError> {
        let reply = self.transport.send(place, values, body, cancel).await?;
        match reply.status {
            200 => serde_json::from_slice(&reply.body)
                .map_err(|e| AppError::InvalidData(format!("{NAME} {place}: {e}"))),
            401 | 403 => Err(AppError::KeyRefused(NAME.into())),
            404 => Err(AppError::NotFound(format!("{NAME} {place}"))),
            status => Err(AppError::Network {
                message: format!("{status} from {NAME} {place}"),
                retryable: false,
            }),
        }
    }

    /// Asks for something small, to know whether the key works.
    ///
    /// # Errors
    /// [`AppError::KeyRefused`] if it does not, network errors or cancellation.
    pub async fn check(&self, cancel: &CancellationToken) -> Result<(), AppError> {
        let found: Envelope<ApiGame> = self
            .ask(&format!("v1/games/{GAME}"), &[], None, cancel)
            .await?;
        if found.data.id == GAME {
            Ok(())
        } else {
            Err(AppError::InvalidData(format!("{NAME} has another game")))
        }
    }

    async fn classes(&self, cancel: &CancellationToken) -> Result<&Classes, AppError> {
        self.classes
            .get_or_try_init(|| async {
                let values = [("gameId", GAME.to_string())];
                let all: Envelope<Vec<ApiCategory>> =
                    self.ask("v1/categories", &values, None, cancel).await?;
                Ok(Classes::new(all.data))
            })
            .await
    }

    /// Categories of every kind of project. Their names are already for people.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn categories(&self, cancel: &CancellationToken) -> Result<Vec<Category>, AppError> {
        let classes = self.classes(cancel).await?;
        let found = classes.categories.iter().filter_map(|one| {
            Some(Category {
                name: one.name.clone(),
                kind: classes.kind(one.class_id?)?,
                group: "categories".into(),
            })
        });
        Ok(found.collect())
    }

    async fn mods(&self, ids: &[u32], cancel: &CancellationToken) -> Result<Vec<ApiMod>, AppError> {
        let mut all = Vec::new();
        for part in ids.chunks(PER_BODY) {
            let body = json!({ "modIds": part });
            let found: Envelope<Vec<ApiMod>> =
                self.ask("v1/mods", &[], Some(&body), cancel).await?;
            all.extend(found.data);
        }
        Ok(all)
    }

    /// A file does not say what it is nor whether its author allows it: its project does.
    async fn complete(
        &self,
        files: Vec<ApiFile>,
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let ids: HashSet<u32> = files.iter().map(|file| file.mod_id).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<u32> = ids.into_iter().collect();
        let classes = self.classes(cancel).await?;
        let known: HashMap<u32, (ProjectKind, bool)> = self
            .mods(&ids, cancel)
            .await?
            .into_iter()
            .filter_map(|one| Some((one.id, (one.kind(classes)?, one.distributable()))))
            .collect();
        Ok(files
            .into_iter()
            .filter_map(|file| {
                let (kind, allowed) = known.get(&file.mod_id)?;
                Some(file.version(*kind, *allowed))
            })
            .collect())
    }

    async fn files(
        &self,
        project: u32,
        filter: &VersionFilter,
        cancel: &CancellationToken,
    ) -> Result<Vec<ApiFile>, AppError> {
        let mut values = Vec::new();
        if let [game] = filter.games.as_slice() {
            values.push(("gameVersion", game.clone()));
            // It only works together with a game.
            if let [loader] = filter.loaders.as_slice()
                // Old files for Forge do not say it.
                && loader != "forge"
                && let Some(number) = loader_number(loader)
            {
                values.push(("modLoaderType", number.to_string()));
            }
        }
        let mut files = Vec::new();
        for index in (0..FILES).step_by(PAGE as usize) {
            let mut values = values.clone();
            values.push(("index", index.to_string()));
            values.push(("pageSize", PAGE.to_string()));
            let place = format!("v1/mods/{project}/files");
            let page: Page<ApiFile> = self.ask(&place, &values, None, cancel).await?;
            files.extend(page.data);
            if index + PAGE >= page.pagination.total_count {
                break;
            }
        }
        Ok(files)
    }

    /// One version with its changes.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn version(&self, id: &str, cancel: &CancellationToken) -> Result<Version, AppError> {
        let found = self.versions_by_id(&[id.to_owned()], cancel).await?;
        let version = found.into_iter().next();
        let mut version = version.ok_or_else(|| AppError::NotFound(format!("{NAME} file {id}")))?;
        let (project, file) = (number(&version.project)?, number(id)?);
        let place = format!("v1/mods/{project}/files/{file}/changelog");
        let changes: Envelope<String> = self.ask(&place, &[], None, cancel).await?;
        version.changelog = Some(clean(&changes.data)).filter(|text| !text.trim().is_empty());
        Ok(version)
    }
}

impl<T: CurseForgeTransport> ContentProvider for CurseForge<T> {
    async fn search(
        &self,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> Result<SearchPage, AppError> {
        let classes = self.classes(cancel).await?;
        let class = classes.number(query.kind)?;
        let sort = match query.sort {
            Sort::Relevance => 2,
            Sort::Downloads => 6,
            Sort::Follows => 12,
            Sort::Newest => 11,
            Sort::Updated => 3,
        };
        let size = query.limit.min(PAGE);
        let mut values = vec![
            ("gameId", GAME.to_string()),
            ("classId", class.to_string()),
            ("searchFilter", query.text.trim().to_owned()),
            ("sortField", format!("{sort}")),
            ("sortOrder", "desc".into()),
            ("index", query.offset.min(REACH - size).to_string()),
            ("pageSize", size.to_string()),
        ];
        if !query.games.is_empty() {
            values.push(("gameVersions", json!(query.games).to_string()));
            let loaders: Vec<_> = query
                .loaders
                .iter()
                .filter_map(|one| loader_label(one))
                .collect();
            if !loaders.is_empty() {
                values.push(("modLoaderTypes", json!(loaders).to_string()));
            }
        }
        let wanted: Vec<u32> = classes
            .categories
            .iter()
            .filter(|one| one.class_id == Some(class) && query.categories.contains(&one.name))
            .map(|one| one.id)
            .collect();
        if wanted.len() < query.categories.len() {
            // One of the chosen categories is only of another source.
            return Ok(SearchPage {
                hits: Vec::new(),
                total: 0,
                failed: None,
            });
        }
        if !wanted.is_empty() {
            values.push(("categoryIds", json!(wanted).to_string()));
        }
        let page: Page<ApiMod> = self.ask("v1/mods/search", &values, None, cancel).await?;
        Ok(SearchPage {
            hits: page.data.into_iter().map(ApiMod::hit).collect::<Vec<Hit>>(),
            total: page.pagination.total_count.min(REACH),
            failed: None,
        })
    }

    async fn project(&self, id: &str, cancel: &CancellationToken) -> Result<Project, AppError> {
        let id = number(id)?;
        let classes = self.classes(cancel).await?;
        let (place, text) = (format!("v1/mods/{id}"), format!("v1/mods/{id}/description"));
        let (found, body) = futures::future::try_join(
            self.ask::<Envelope<ApiMod>>(&place, &[], None, cancel),
            self.ask::<Envelope<String>>(&text, &[], None, cancel),
        )
        .await?;
        Ok(found.data.project(classes, clean(&body.data)))
    }

    async fn projects(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Project>, AppError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let classes = self.classes(cancel).await?;
        let found = self.mods(&numbers(ids)?, cancel).await?.into_iter();
        Ok(found
            .map(|one| one.project(classes, String::new()))
            .collect())
    }

    async fn versions(
        &self,
        project: &str,
        filter: &VersionFilter,
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let mut files = self.files(number(project)?, filter, cancel).await?;
        // An old modpack can still ask for one that is no longer offered.
        files.retain(|file| file.is_available && file.is_server_pack != Some(true));
        let mut versions = self.complete(files, cancel).await?;
        versions.retain(|version| filter.allows(version));
        versions.sort_by(|a, b| b.published.cmp(&a.published));
        Ok(versions)
    }

    async fn versions_by_id(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let mut files = Vec::new();
        for part in numbers(ids)?.chunks(PER_BODY) {
            let body = json!({ "fileIds": part });
            let found: Envelope<Vec<ApiFile>> =
                self.ask("v1/mods/files", &[], Some(&body), cancel).await?;
            files.extend(found.data);
        }
        self.complete(files, cancel).await
    }

    async fn identify(
        &self,
        files: &[LocalFile],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let known: HashMap<u64, &str> = files
            .iter()
            .filter_map(|file| Some((u64::from(file.fingerprint?), file.sha1.as_str())))
            .collect();
        let prints: Vec<u64> = known.keys().copied().collect();
        let (mut found, mut hashes) = (Vec::new(), HashMap::new());
        for part in prints.chunks(PER_BODY) {
            let body = json!({ "fingerprints": part });
            let matches: Envelope<ApiMatches> = self
                .ask(&format!("v1/fingerprints/{GAME}"), &[], Some(&body), cancel)
                .await?;
            for one in matches.data.exact_matches {
                if let Some(sha1) = known.get(&one.file.file_fingerprint) {
                    hashes.insert(identifier(one.file.id), (*sha1).to_owned());
                    found.push(one.file);
                }
            }
        }
        let versions = self.complete(found, cancel).await?.into_iter();
        Ok(versions
            .filter_map(|version| Some((hashes.remove(&version.id)?, version)))
            // The fingerprint is short, so different files can share it.
            .filter(|(sha1, version)| {
                let real = version.file().and_then(|file| file.sha1.as_ref());
                real.is_none_or(|real| real == sha1)
            })
            .collect())
    }

    async fn newest(
        &self,
        files: &[LocalFile],
        filter: &VersionFilter,
        channels: &[Channel],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let projects: HashSet<String> = files.iter().filter_map(|f| f.project.clone()).collect();
        let newest: HashMap<String, Version> = stream::iter(projects)
            .map(|project| async move {
                let versions = self.versions(&project, filter, cancel).await?;
                let best = versions
                    .into_iter()
                    .find(|version| channels.contains(&version.channel));
                Ok::<_, AppError>(best.map(|version| (project, version)))
            })
            .buffer_unordered(TOGETHER)
            .try_filter_map(|found| async move { Ok(found) })
            .try_collect()
            .await?;
        Ok(files
            .iter()
            .filter_map(|file| {
                let version = newest.get(file.project.as_ref()?)?;
                Some((file.sha1.clone(), version.clone()))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use basalt_net::NetConfig;
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, path},
    };

    use super::*;

    async fn check(key: &str) -> Result<(), AppError> {
        let server = MockServer::start().await;
        let game = json!({ "data": { "id": GAME, "name": "Minecraft" } });
        Mock::given(path("/v1/games/432"))
            .and(header("x-api-key", "good$2a"))
            .respond_with(ResponseTemplate::new(200).set_body_json(game))
            .mount(&server)
            .await;
        Mock::given(path("/v1/games/432"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let config = NetConfig {
            https_only: false,
            ..NetConfig::default()
        };
        let net = Client::new(config)?;
        CurseForge::at(&net, &Secret::new(key), &server.uri())?
            .check(&CancellationToken::new())
            .await
    }

    #[tokio::test]
    async fn knows_whether_a_key_works() {
        check("good$2a").await.unwrap();
        assert!(matches!(check("bad").await, Err(AppError::KeyRefused(_))));
        let broken = check("two\nlines").await.unwrap_err();
        assert!(matches!(broken, AppError::InvalidInput(_)));
        assert!(!broken.to_string().contains("lines"));
    }

    /// With the shape of the examples of the documentation.
    fn project(id: u32, class: u32, distribution: Option<bool>) -> Value {
        json!({
            "id": id, "gameId": GAME, "name": format!("Project {id}"), "slug": "project",
            "links": { "websiteUrl": "https://www.curseforge.com/a", "wikiUrl": "",
                "issuesUrl": null, "sourceUrl": "javascript:x()" },
            "summary": "Text", "status": 4, "downloadCount": 12.0, "categories": [],
            "classId": class, "authors": [{ "id": 1, "name": "Someone", "url": "" }],
            "logo": { "id": 1, "modId": id, "title": "", "description": "",
                "thumbnailUrl": "https://media.forgecdn.net/a.png", "url": "https://evil.com/a.png" },
            "screenshots": [], "latestFiles": [], "latestFilesIndexes": [
                { "gameVersion": "1.20.1", "fileId": 1, "filename": "a", "releaseType": 1,
                  "gameVersionTypeId": 1, "modLoader": 4 }],
            "dateCreated": "2024-01-01T00:00:00Z", "dateModified": "2024-02-01T00:00:00Z",
            "dateReleased": "2024-02-01T00:00:00Z", "allowModDistribution": distribution,
            "thumbsUpCount": 3
        })
    }

    fn file(id: u32, project: u32, games: &[&str], url: Option<&str>) -> Value {
        json!({
            "id": id, "gameId": GAME, "modId": project, "isAvailable": true,
            "displayName": format!("mod-{id}.jar"), "fileName": format!("mod-{id}.jar"),
            "releaseType": if id == 12 { 2 } else { 1 }, "fileStatus": 4,
            "hashes": [{ "value": "AB", "algo": 1 }, { "value": "cd", "algo": 2 }],
            "fileDate": format!("2024-01-{id}T00:00:00Z"), "fileLength": 5, "downloadCount": 1,
            "downloadUrl": url, "gameVersions": games, "fileFingerprint": 4_000_000_000_u32,
            "dependencies": [{ "modId": 7, "relationType": 3 }, { "modId": 8, "relationType": 4 }],
            "isServerPack": null, "modules": []
        })
    }

    async fn site(server: &MockServer) -> CurseForge {
        let class = |id: u32, slug: &str| json!({ "id": id, "gameId": GAME, "name": slug, "slug": slug, "isClass": true });
        let categories = json!({ "data": [
            class(6, "mc-mods"), class(12, "texture-packs"), class(99, "something-new"),
            { "id": 420, "gameId": GAME, "name": "Storage", "slug": "storage", "classId": 6 }] });
        let pages = |data: Value| {
            json!({ "data": data,
            "pagination": { "index": 0, "pageSize": 50, "resultCount": 1, "totalCount": 20_000 } })
        };
        let files = json!([
            file(
                12,
                1,
                &["1.20.1", "Fabric", "Client"],
                Some("https://edge.forgecdn.net/12")
            ),
            file(
                11,
                1,
                &["1.20.1", "Fabric"],
                Some("https://edge.forgecdn.net/11")
            ),
            file(10, 1, &["1.7.10"], None)
        ]);
        let one_page = json!({ "data": files,
            "pagination": { "index": 0, "pageSize": 50, "resultCount": 3, "totalCount": 3 } });
        let matches = json!({ "data": { "isCacheBuilt": true, "exactMatches": [
            { "id": 1, "file": file(11, 1, &["1.20.1", "Fabric"], None), "latestFiles": [] }] } });
        for (verb, place, body) in [
            ("GET", "/v1/categories", categories),
            (
                "GET",
                "/v1/mods/search",
                pages(json!([project(1, 6, None)])),
            ),
            (
                "POST",
                "/v1/mods",
                json!({ "data": [project(1, 6, None), project(2, 6, Some(false))] }),
            ),
            ("GET", "/v1/mods/1", json!({ "data": project(1, 6, None) })),
            (
                "GET",
                "/v1/mods/1/description",
                json!({ "data": "<p>Hi<script>x</script></p>" }),
            ),
            ("GET", "/v1/mods/1/files", one_page),
            (
                "POST",
                "/v1/mods/files",
                json!({ "data": [
                file(20, 2, &["1.20.1", "Quilt", "Fabric"], Some("https://edge.forgecdn.net/20"))] }),
            ),
            ("POST", "/v1/fingerprints/432", matches),
        ] {
            Mock::given(wiremock::matchers::method(verb))
                .and(path(place))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .mount(server)
                .await;
        }
        let config = NetConfig {
            https_only: false,
            ..NetConfig::default()
        };
        let net = Client::new(config).unwrap();
        CurseForge::at(&net, &Secret::new("key"), &server.uri()).unwrap()
    }

    #[tokio::test]
    async fn searches_with_the_numbers_of_the_site() {
        let server = MockServer::start().await;
        let (site, never) = (site(&server).await, CancellationToken::new());
        let mut query = SearchQuery {
            text: " chests ".into(),
            kind: ProjectKind::Mod,
            sort: Sort::Updated,
            offset: 0,
            limit: 20,
            games: vec!["1.20.1".into()],
            loaders: vec!["fabric".into()],
            categories: vec!["Storage".into()],
            client_only: false,
            open_source: false,
        };
        let page = site.search(&query, &never).await.unwrap();
        assert_eq!(page.total, REACH);
        assert_eq!(
            page.hits[0].icon_url.as_deref(),
            Some("https://media.forgecdn.net/a.png")
        );
        let requests = server.received_requests().await.unwrap();
        let asked: HashMap<_, _> = requests[1].url.query_pairs().collect();
        for (name, value) in [
            ("classId", "6"),
            ("searchFilter", "chests"),
            ("sortField", "3"),
            ("gameVersions", "[\"1.20.1\"]"),
            ("modLoaderTypes", "[\"Fabric\"]"),
            ("categoryIds", "[420]"),
        ] {
            assert_eq!(asked[name], value, "{name}");
        }
        query.categories = vec!["only-in-modrinth".into()];
        assert_eq!(site.search(&query, &never).await.unwrap().total, 0);
        query.kind = ProjectKind::Shader;
        assert!(matches!(
            site.search(&query, &never).await,
            Err(AppError::NotFound(_))
        ));
        // The sections are asked for only once.
        let requests = server.received_requests().await.unwrap();
        assert_eq!(
            requests
                .iter()
                .filter(|r| r.url.path() == "/v1/categories")
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn reads_projects_and_versions() {
        let server = MockServer::start().await;
        let (site, never) = (site(&server).await, CancellationToken::new());
        let project = site.project("curseforge:1", &never).await.unwrap();
        assert_eq!(project.body, "<p>Hi</p>");
        assert_eq!(
            (project.links.len(), project.loaders),
            (1, vec!["fabric".to_owned()])
        );
        assert!(site.project("../games", &never).await.is_err());

        let filter = VersionFilter {
            games: vec!["1.20.1".into()],
            loaders: vec!["fabric".into()],
        };
        let versions = site
            .versions("curseforge:1", &filter, &never)
            .await
            .unwrap();
        let ids: Vec<_> = versions.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["curseforge:12", "curseforge:11"]);
        assert_eq!(versions[0].games, ["1.20.1"]);
        assert_eq!(versions[0].dependencies.len(), 1);
        assert_eq!(versions[0].file().unwrap().sha1.as_deref(), Some("ab"));
        let all = site
            .versions("curseforge:1", &VersionFilter::default(), &never)
            .await
            .unwrap();
        assert_eq!(all[2].loaders, ["forge"], "old files do not name a loader");
    }

    #[tokio::test]
    async fn respects_authors_that_do_not_allow_downloads() {
        let server = MockServer::start().await;
        let (site, never) = (site(&server).await, CancellationToken::new());
        let found = site
            .versions_by_id(&["curseforge:20".into()], &never)
            .await
            .unwrap();
        // The API gave an address, but the project says no.
        assert_eq!(found[0].file().unwrap().url, None);
        assert_eq!(found[0].loaders, ["quilt", "fabric"]);
    }

    #[tokio::test]
    async fn recognizes_files_and_finds_newer_ones() {
        let server = MockServer::start().await;
        let (site, never) = (site(&server).await, CancellationToken::new());
        let local = |sha1: &str| LocalFile {
            sha1: sha1.into(),
            fingerprint: Some(4_000_000_000),
            project: Some("curseforge:1".into()),
        };
        let found = site.identify(&[local("ab")], &never).await.unwrap();
        assert_eq!(found["ab"].id, "curseforge:11");
        let other = site.identify(&[local("ff")], &never).await.unwrap();
        assert!(other.is_empty(), "the same fingerprint but another file");

        let filter = VersionFilter {
            games: vec!["1.20.1".into()],
            loaders: vec!["fabric".into()],
        };
        for (channels, wanted) in [
            (vec![Channel::Release], "curseforge:11"),
            (vec![Channel::Release, Channel::Beta], "curseforge:12"),
        ] {
            let found = site
                .newest(&[local("ab")], &filter, &channels, &never)
                .await
                .unwrap();
            assert_eq!(found["ab"].id, wanted);
        }
    }
}
