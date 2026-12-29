//! Content of `CurseForge`, against invented answers with the shape of its documentation.

use std::{collections::HashMap, fs, io::Write, path::PathBuf, sync::Arc};

use basalt_content::{CurseForge, ProjectKind, SearchQuery, Sort, Source};
use basalt_core::{error::AppError, secret::Secret, task::TaskId};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{
    Chosen, ContentRequest, PackSource,
    tests::{World, jar, open, sha1},
};
use crate::{CurseForgeKey, Launcher, curseforge::Access, lock};

/// Files of the project 1, which anyone can download, and 2, whose author does not allow it.
#[derive(Clone)]
struct Site {
    url: String,
    files: Vec<(u32, u32, Vec<u8>)>,
}

impl Site {
    fn file(&self, id: u32) -> Value {
        let (_, project, bytes) = self.files.iter().find(|(one, _, _)| *one == id).unwrap();
        json!({
            "id": id, "gameId": 432, "modId": project, "isAvailable": true,
            "displayName": format!("Secret name {id}"), "fileName": format!("cf-{id}.jar"),
            "releaseType": 1, "hashes": [{ "value": sha1(bytes), "algo": 1 }],
            "fileDate": format!("2026-01-{id}T00:00:00Z"), "fileLength": bytes.len(),
            "downloadCount": 1, "gameVersions": ["1", "Fabric"], "dependencies": [],
            "downloadUrl": (*project == 1).then(|| format!("{}/get/{id}", self.url)),
        })
    }

    fn project(id: &Value) -> Value {
        json!({
            "id": id, "name": format!("Secret title {id}"), "summary": "", "categories": [],
            "links": { "websiteUrl": format!("https://www.curseforge.com/minecraft/mc-mods/p{id}") },
            "classId": 6, "authors": [], "dateCreated": "", "dateModified": "",
            "allowModDistribution": id != 2,
        })
    }
}

impl Respond for Site {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        if request
            .headers
            .get("x-api-key")
            .is_none_or(|key| key != "key")
        {
            return ResponseTemplate::new(403);
        }
        let path = request.url.path();
        if let Some(id) = path.strip_prefix("/get/") {
            let id: u32 = id.parse().unwrap();
            let (_, _, bytes) = self.files.iter().find(|(one, _, _)| *one == id).unwrap();
            return ResponseTemplate::new(200).set_body_bytes(bytes.clone());
        }
        let body: Value = request.body_json().unwrap_or_default();
        let list = |name: &str| body[name].as_array().unwrap().clone();
        let all = || self.files.iter().map(|(id, _, _)| self.file(*id));
        let answer = match path {
            "/v1/categories" => {
                json!([{ "id": 6, "name": "Mods", "slug": "mc-mods", "isClass": true }])
            }
            "/v1/mods" => list("modIds").iter().map(Self::project).collect(),
            "/v1/mods/files" => {
                let wanted = list("fileIds");
                all().filter(|one| wanted.contains(&one["id"])).collect()
            }
            "/v1/mods/search" => json!([Self::project(&json!(1))]),
            "/v1/fingerprints/432" => json!({ "exactMatches": [] }),
            _ => {
                let project: u32 = path.split('/').nth(3).unwrap().parse().unwrap();
                all().filter(|one| one["modId"] == project).collect()
            }
        };
        let page = json!({ "totalCount": 3 });
        ResponseTemplate::new(200).set_body_json(json!({ "data": answer, "pagination": page }))
    }
}

struct Shop {
    world: World,
    server: MockServer,
    restricted: Vec<u8>,
}

fn connect(launcher: &Launcher, server: &MockServer) {
    let site = CurseForge::at(&launcher.net, &Secret::new("key"), &server.uri()).unwrap();
    *lock(&launcher.curseforge) = Access {
        from: CurseForgeKey::Saved,
        site: Some(Arc::new(site)),
    };
}

impl Shop {
    async fn new() -> Self {
        let (world, server) = (World::new().await, MockServer::start().await);
        let restricted = jar("closed", "1");
        let site = Site {
            url: server.uri(),
            files: vec![
                (11, 1, jar("chests", "1")),
                (12, 1, jar("chests", "2")),
                (20, 2, restricted.clone()),
            ],
        };
        Mock::given(any()).respond_with(site).mount(&server).await;
        connect(&world.launcher, &server);
        Self {
            world,
            server,
            restricted,
        }
    }

    fn downloads(&self) -> PathBuf {
        let folder = self.world.dir.path().join("downloads");
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn put_restricted(&self) {
        // Browsers change the name if there is another one.
        fs::write(self.downloads().join("cf-20 (1).jar"), &self.restricted).unwrap();
    }
}

fn chosen(id: u32) -> Vec<Chosen> {
    vec![Chosen {
        kind: ProjectKind::Mod,
        version: format!("curseforge:{id}"),
        needed: false,
    }]
}

#[tokio::test]
async fn saves_only_identifiers_and_finds_updates() {
    let shop = Shop::new().await;
    let (launcher, id) = (&shop.world.launcher, shop.world.id.clone());
    let list = launcher.install_content(&id, chosen(11), None).await;
    let list = list.unwrap();
    assert_eq!(list.items[0].title, "Secret title 1");
    assert_eq!(list.items[0].version.as_deref(), Some("Secret name 11"));

    let updates = launcher.check_updates(&id).await.unwrap();
    assert_eq!(updates[0].version, "curseforge:12");
    launcher
        .install_content(&id, chosen(12), None)
        .await
        .unwrap();

    let World {
        dir,
        server,
        launcher,
        ..
    } = shop.world;
    drop(launcher);
    for name in ["launcher.db", "launcher.db-wal"] {
        let bytes = fs::read(dir.path().join(name)).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("Secret"), "{name} has an answer of the API");
    }
    // The names of the files are used until it can be asked again.
    let launcher = open(dir.path(), &server);
    let list = launcher.content(&id).await.unwrap();
    assert_eq!(
        (list.items[0].title.as_str(), list.unknown),
        ("chests", false)
    );
    connect(&launcher, &shop.server);
    assert!(launcher.content(&id).await.unwrap().unknown);
    let list = launcher.identify_content(&id).await.unwrap();
    assert_eq!(
        (list.items[0].title.as_str(), list.unknown),
        ("Secret title 1", false)
    );
}

#[tokio::test]
async fn waits_for_the_file_that_the_user_downloads() {
    let shop = Shop::new().await;
    let (launcher, id) = (&shop.world.launcher, shop.world.id.as_str());
    let request = ContentRequest {
        project: "curseforge:2".into(),
        kind: ProjectKind::Mod,
        version: None,
    };
    let plan = launcher
        .plan_content(id, vec![request], None)
        .await
        .unwrap();
    assert!(plan.items[0].manual);
    let early = launcher.install_content(id, chosen(20), None).await;
    assert!(matches!(early, Err(AppError::NotFound(_))));

    // The same size, but it is another file.
    let mut other = shop.restricted.clone();
    other[40] ^= 1;
    fs::write(shop.downloads().join("cf-20.jar"), other).unwrap();
    let versions = ["curseforge:20".to_owned(), "curseforge:11".to_owned()];
    let waiting = launcher.wait_for_files(&versions).await.unwrap();
    assert_eq!(waiting.len(), 1, "the other one can be downloaded");
    assert!(!waiting[0].ready);
    let page = "https://www.curseforge.com/minecraft/mc-mods/p2/files/20";
    assert_eq!(waiting[0].page.as_deref(), Some(page));

    shop.put_restricted();
    assert!(launcher.look_for_files(Vec::new()).await.unwrap()[0].ready);
    let list = launcher
        .install_content(id, chosen(20), None)
        .await
        .unwrap();
    assert_eq!(list.items[0].path, "mods/cf-20.jar");
    assert_eq!(
        fs::read_dir(shop.downloads()).unwrap().count(),
        2,
        "nothing of the user is moved"
    );
    // Nobody asked for the file with the key.
    let requests = shop.server.received_requests().await.unwrap();
    assert!(requests.iter().all(|one| one.url.path() != "/get/20"));
}

#[tokio::test]
async fn creates_a_pack_with_restricted_files() {
    let shop = Shop::new().await;
    let launcher = &shop.world.launcher;
    let file = shop.world.dir.path().join("pack.zip");
    let mut zip = ZipWriter::new(fs::File::create(&file).unwrap());
    let manifest = json!({
        "minecraft": { "version": "1", "modLoaders": [{ "id": "fabric-0.1", "primary": true }] },
        "manifestType": "minecraftModpack", "manifestVersion": 1, "name": "Pack", "version": "3",
        "files": [
            { "projectID": 1, "fileID": 11, "required": false },
            { "projectID": 2, "fileID": 20, "required": true },
        ],
        "overrides": "overrides",
    });
    for (name, text) in [
        ("manifest.json", manifest.to_string()),
        ("overrides/config/a.txt", "a".into()),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let source = PackSource::File(file);
    let plan = launcher
        .plan_pack(source, None, TaskId::new())
        .await
        .unwrap();
    let seen: HashMap<_, _> = plan
        .items
        .iter()
        .map(|one| (one.title.as_str(), one.manual.as_deref()))
        .collect();
    assert_eq!(seen["Secret title 1"], None);
    assert_eq!(seen["Secret title 2"], Some("curseforge:20"));
    assert_eq!((plan.link.number.as_str(), plan.others), ("3", 1));

    shop.put_restricted();
    let waiting = launcher
        .wait_for_files(&["curseforge:20".into()])
        .await
        .unwrap();
    assert!(waiting[0].ready);
    let made = launcher
        .create_pack(&plan.id, "Mine".into(), None, Vec::new())
        .await
        .unwrap();
    let game = shop.world.dir.path().join("instances").join(&made.id);
    for path in ["mods/cf-11.jar.disabled", "mods/cf-20.jar", "config/a.txt"] {
        assert!(game.join(path).is_file(), "{path}");
    }
}

#[tokio::test]
async fn one_source_is_enough_to_search() {
    let shop = Shop::new().await;
    let query = SearchQuery {
        text: String::new(),
        kind: ProjectKind::Mod,
        sort: Sort::Relevance,
        offset: 0,
        limit: 20,
        games: Vec::new(),
        loaders: Vec::new(),
        categories: Vec::new(),
        client_only: false,
        open_source: false,
    };
    // The invented Modrinth does not know how to search.
    shop.world.server.reset().await;
    let page = shop.world.launcher.search(None, &query).await.unwrap();
    assert_eq!(page.failed, Some(Source::Modrinth));
    assert_eq!(page.hits[0].id, "curseforge:1");
    lock(&shop.world.launcher.curseforge).site = None;
    assert!(shop.world.launcher.search(None, &query).await.is_err());
}
