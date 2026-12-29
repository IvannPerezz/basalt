//! Changes of content, against an invented source.

use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
};

use basalt_content::{Modrinth, ProjectKind};
use basalt_core::{error::AppError, paths::DataDirs};
use basalt_loaders::Loader;
use basalt_net::{NetConfig, sha1_file};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use tempfile::TempDir;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{ChangeKind, Chosen, ContentList, ContentRequest, PlanProblem};
use crate::{
    Launcher, LoaderVersionId, NewInstance,
    tests::{NoKeys, Seen},
};

pub(super) fn jar(id: &str, version: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("fabric.mod.json", SimpleFileOptions::default())
        .unwrap();
    let text = json!({ "id": id, "name": id, "version": version }).to_string();
    zip.write_all(text.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

pub(super) fn sha1(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), bytes).unwrap();
    sha1_file(file.path()).unwrap()
}

type Stock = (Vec<Value>, HashMap<String, Vec<u8>>);

/// Versions as the API gives them, and the files.
#[derive(Clone, Default)]
pub(super) struct Shelf(Arc<Mutex<Stock>>);

impl Shelf {
    /// `sodium-2` for the game `game`, that needs `needs`.
    fn add(&self, url: &str, id: &str, game: &str, needs: &[&str]) {
        let (project, number) = id.split_once('-').unwrap();
        self.stock(url, id, game, "fabric", needs, jar(project, number));
    }

    pub fn stock(
        &self,
        url: &str,
        id: &str,
        game: &str,
        loader: &str,
        needs: &[&str],
        bytes: Vec<u8>,
    ) {
        let (project, number) = id.split_once('-').unwrap();
        let sha512: String = Sha512::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let version = json!({
            "id": id, "project_id": project, "name": id, "version_number": number,
            "version_type": "release", "game_versions": [game], "loaders": [loader],
            "date_published": format!("2026-01-0{number}T00:00:00Z"), "downloads": 1,
            "files": [{
                "hashes": { "sha1": sha1(&bytes), "sha512": sha512 },
                "url": format!("{url}/files/{id}"), "filename": format!("{id}.jar"),
                "primary": true, "size": bytes.len(),
            }],
            "dependencies": needs.iter().map(|need| json!({
                "project_id": need.split('-').next(),
                "version_id": need.contains('-').then_some(need),
                "file_name": null, "dependency_type": "required",
            })).collect::<Vec<_>>(),
        });
        let mut shelf = self.0.lock().unwrap();
        shelf.0.push(version);
        shelf.1.insert(id.into(), bytes);
    }

    pub fn version(&self, id: &str) -> Value {
        let shelf = self.0.lock().unwrap();
        shelf.0.iter().find(|v| v["id"] == id).unwrap().clone()
    }

    /// The file arrives damaged.
    pub fn damage(&self, id: &str) {
        let mut shelf = self.0.lock().unwrap();
        shelf.1.get_mut(id).unwrap()[0] ^= 1;
    }
}

fn has(list: &Value, one: &Value) -> bool {
    list.as_array().unwrap().contains(one)
}

fn shares(wanted: &Value, found: &Value) -> bool {
    wanted.as_array().unwrap().iter().any(|one| has(found, one))
}

impl Respond for Shelf {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let shelf = self.0.lock().unwrap();
        let path = request.url.path();
        let query: HashMap<_, _> = request.url.query_pairs().into_owned().collect();
        let list = |name: &str| -> Option<Value> { serde_json::from_str(query.get(name)?).ok() };
        if let Some(id) = path.strip_prefix("/files/") {
            return ResponseTemplate::new(200).set_body_bytes(shelf.1[id].clone());
        }
        if path.starts_with("/data/") {
            let id = path.split('/').nth(4).unwrap();
            return ResponseTemplate::new(200).set_body_bytes(shelf.1[id].clone());
        }
        let hash = |v: &Value| v["files"][0]["hashes"]["sha1"].clone();
        let mut newest = shelf.0.clone();
        newest.sort_by_key(|v| std::cmp::Reverse(v["date_published"].to_string()));
        let answer = match path {
            "/versions" => {
                let ids = list("ids").unwrap();
                newest.retain(|v| has(&ids, &v["id"]));
                json!(newest)
            }
            "/projects" => {
                let ids = list("ids").unwrap();
                let projects: Vec<Value> = ids.as_array().unwrap().iter().map(project).collect();
                json!(projects)
            }
            "/version_files" => {
                let body: Value = request.body_json().unwrap();
                newest.retain(|v| has(&body["hashes"], &hash(v)));
                let found: HashMap<String, Value> = newest
                    .into_iter()
                    .map(|v| (hash(&v).as_str().unwrap().into(), v))
                    .collect();
                json!(found)
            }
            "/version_files/update" => {
                let body: Value = request.body_json().unwrap();
                let mut found = HashMap::new();
                for one in body["hashes"].as_array().unwrap() {
                    let Some(now) = newest.iter().find(|v| hash(v) == *one) else {
                        continue;
                    };
                    let new = newest.iter().find(|v| {
                        v["project_id"] == now["project_id"]
                            && shares(&body["game_versions"], &v["game_versions"])
                            && shares(&body["loaders"], &v["loaders"])
                            && has(&body["version_types"], &v["version_type"])
                    });
                    if let Some(new) = new {
                        found.insert(one.as_str().unwrap().to_owned(), new.clone());
                    }
                }
                json!(found)
            }
            _ => {
                let project = path.split('/').nth(2).unwrap();
                newest.retain(|v| {
                    v["project_id"] == project
                        && list("game_versions").is_none_or(|g| shares(&g, &v["game_versions"]))
                        && list("loaders").is_none_or(|l| shares(&l, &v["loaders"]))
                });
                json!(newest)
            }
        };
        ResponseTemplate::new(200).set_body_json(answer)
    }
}

fn project(id: &Value) -> Value {
    json!({
        "id": id, "title": id.as_str().unwrap().to_uppercase(), "description": "", "body": "",
        "project_type": "mod", "downloads": 1, "followers": 1, "published": "", "updated": "",
        "license": { "id": "MIT" }, "loaders": ["fabric"],
    })
}

pub(super) struct World {
    pub dir: TempDir,
    pub server: MockServer,
    pub shelf: Shelf,
    pub launcher: Arc<Launcher>,
    pub id: String,
}

pub(super) fn open(dir: &Path, server: &MockServer) -> Arc<Launcher> {
    let config = NetConfig {
        https_only: false,
        attempts: 1,
        ..NetConfig::default()
    };
    let api = server.uri();
    Launcher::open_with(
        DataDirs::new(dir.into()),
        Box::new(NoKeys),
        Box::new(Seen::default()),
        config,
        |net| Modrinth::at(net, api),
    )
    .unwrap()
}

pub(super) fn fabric(version: &str) -> LoaderVersionId {
    LoaderVersionId {
        kind: Loader::Fabric,
        version: version.into(),
    }
}

impl World {
    pub async fn new() -> Self {
        let (dir, server, shelf) = (
            tempfile::tempdir().unwrap(),
            MockServer::start().await,
            Shelf::default(),
        );
        Mock::given(any())
            .respond_with(shelf.clone())
            .mount(&server)
            .await;
        let url = server.uri();
        shelf.add(&url, "sodium-1", "1", &[]);
        shelf.add(&url, "sodium-2", "1", &[]);
        shelf.add(&url, "iris-1", "1", &["sodium-1"]);
        shelf.add(&url, "iris-2", "1", &["sodium-2", "api"]);
        shelf.add(&url, "api-1", "1", &[]);
        shelf.add(&url, "sodium-3", "2", &[]);
        let launcher = open(dir.path(), &server);
        let new = NewInstance {
            name: "A".into(),
            icon: None,
            game: "1".into(),
            loader: Some(fabric("0.1")),
        };
        let id = launcher.create(new).unwrap().id;
        Self {
            dir,
            server,
            shelf,
            launcher,
            id,
        }
    }

    fn mods(&self) -> Vec<String> {
        let folder = self
            .dir
            .path()
            .join("instances")
            .join(&self.id)
            .join("mods");
        let mut names: Vec<String> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        let folder = self
            .dir
            .path()
            .join("instances")
            .join(&self.id)
            .join("mods");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(name), bytes).unwrap();
    }

    /// Folders with the files of changes that can be undone.
    fn kept(&self) -> usize {
        let folder = self.dir.path().join("previous").join(&self.id);
        fs::read_dir(folder).into_iter().flatten().count()
    }

    async fn install(&self, versions: &[&str]) -> Result<ContentList, AppError> {
        let chosen = versions.iter().map(|id| chosen(id)).collect();
        self.launcher.install_content(&self.id, chosen, None).await
    }
}

fn chosen(id: &str) -> Chosen {
    Chosen {
        kind: ProjectKind::Mod,
        version: id.into(),
        needed: false,
    }
}

fn request(project: &str, version: Option<&str>) -> ContentRequest {
    ContentRequest {
        project: project.into(),
        kind: ProjectKind::Mod,
        version: version.map(Into::into),
    }
}

#[tokio::test]
async fn installs_updates_and_goes_back() {
    let world = World::new().await;
    let (launcher, id) = (&world.launcher, world.id.as_str());

    let old = vec![request("iris", Some("iris-1"))];
    let plan = launcher.plan_content(id, old, None).await.unwrap();
    let ids: Vec<_> = plan.items.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(ids, ["iris-1", "sodium-1"]);
    assert_eq!(plan.items[1].needed_by.as_deref(), Some("IRIS"));
    let list = world.install(&ids).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-1.jar"]);
    assert_eq!(list.items[0].title, "IRIS");
    assert!(!list.unknown);
    assert_eq!(list.last.unwrap().kind, ChangeKind::Install);

    let updates = launcher.check_updates(id).await.unwrap();
    let found: Vec<_> = updates.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(found, ["iris-2", "sodium-2"]);
    // The new Iris asks for that Sodium.
    assert!(updates.iter().all(|one| one.held_by.is_none()));

    let newer = vec![request("iris", Some("iris-2"))];
    let plan = launcher.plan_content(id, newer, None).await.unwrap();
    let ids: Vec<_> = plan.items.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(ids, ["iris-2", "sodium-2", "api-1"]);
    assert_eq!(plan.items[1].replaces.as_deref(), Some("1"));
    let list = world.install(&ids).await.unwrap();
    assert_eq!(world.mods(), ["api-1.jar", "iris-2.jar", "sodium-2.jar"]);
    assert_eq!(list.last.unwrap().kind, ChangeKind::Update);
    assert!(launcher.check_updates(id).await.unwrap().is_empty());

    launcher.undo_content(id).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-1.jar"]);
    let list = launcher.undo_content(id).await.unwrap();
    assert!(world.mods().is_empty() && list.items.is_empty() && list.last.is_none());
    assert_eq!(world.kept(), 0);
    let nothing = launcher.undo_content(id).await;
    assert!(matches!(nothing, Err(AppError::NotFound(_))));
}

#[tokio::test]
async fn a_failed_download_changes_nothing() {
    let world = World::new().await;
    world.install(&["sodium-1"]).await.unwrap();
    world.shelf.damage("sodium-2");
    let result = world.install(&["iris-2", "sodium-2"]).await;
    assert!(result.is_err());
    assert_eq!(world.mods(), ["sodium-1.jar"]);
    assert_eq!(world.kept(), 1);
    let list = world.launcher.content(&world.id).await.unwrap();
    assert_eq!(list.items[0].version.as_deref(), Some("1"));
}

#[tokio::test]
async fn respects_disabled_and_locked_files() {
    let world = World::new().await;
    let (launcher, id) = (&world.launcher, world.id.as_str());
    world.install(&["sodium-1", "iris-1"]).await.unwrap();
    let sodium = vec!["mods/sodium-1.jar".to_owned()];
    let list = launcher.enable_content(id, &sodium, false).await.unwrap();
    assert!(!list.items[1].enabled && list.items[1].project.is_some());

    // An update stays disabled, and going back keeps it so.
    world.install(&["sodium-2"]).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-2.jar.disabled"]);
    launcher.undo_content(id).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-1.jar.disabled"]);
    // Asking for it again enables it, and that can be undone too.
    world.install(&["sodium-1"]).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-1.jar"]);
    launcher.undo_content(id).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "sodium-1.jar.disabled"]);
    launcher.enable_content(id, &sodium, true).await.unwrap();

    // What stays asks for the old version.
    launcher
        .lock_content(id, "mods/iris-1.jar", true)
        .await
        .unwrap();
    let updates = launcher.check_updates(id).await.unwrap();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].held_by.as_deref(), Some("IRIS"));

    launcher
        .lock_content(id, "mods/iris-1.jar", false)
        .await
        .unwrap();
    launcher.lock_content(id, &sodium[0], true).await.unwrap();
    let newer = vec![request("iris", None)];
    let plan = launcher.plan_content(id, newer, None).await.unwrap();
    assert!(matches!(plan.problems[..], [PlanProblem::Locked { .. }]));
}

#[tokio::test]
async fn recognizes_files_of_the_user() {
    let world = World::new().await;
    let (launcher, id) = (&world.launcher, world.id.as_str());
    world.put("renamed.jar", &jar("sodium", "1"));
    world.put("mine.jar", &jar("mine", "7"));
    world.put("broken.jar", b"no");
    let list = launcher.content(id).await.unwrap();
    assert!(list.unknown);
    let titles: Vec<_> = list.items.iter().map(|one| one.title.as_str()).collect();
    assert_eq!(titles, ["broken.jar", "mine", "sodium"]);
    let list = launcher.identify_content(id).await.unwrap();
    assert!(!list.unknown);
    assert_eq!(list.items[2].version_id.as_deref(), Some("sodium-1"));

    // The same mod with another name, and something that is not content.
    let outside = world.dir.path().join("other.jar");
    fs::write(&outside, jar("mine", "8")).unwrap();
    let result = launcher
        .import_content(id, vec![outside.clone()], None)
        .await;
    assert!(matches!(result, Err(AppError::Conflict(_))));
    let text = world.dir.path().join("a.txt");
    fs::write(&text, "a").unwrap();
    let result = launcher.import_content(id, vec![text], None).await;
    assert!(matches!(result, Err(AppError::InvalidInput(_))));

    launcher
        .remove_content(id, vec!["mods/mine.jar".into()])
        .await
        .unwrap();
    launcher
        .import_content(id, vec![outside.clone()], None)
        .await
        .unwrap();
    assert_eq!(world.mods(), ["broken.jar", "other.jar", "renamed.jar"]);
    assert!(outside.exists());

    // Another file took its place: nothing is overwritten.
    launcher.undo_content(id).await.unwrap();
    world.put("mine.jar", b"new");
    assert!(matches!(
        launcher.undo_content(id).await,
        Err(AppError::Conflict(_))
    ));
    let list = launcher.content(id).await.unwrap();
    assert_eq!(list.last.unwrap().kind, ChangeKind::Remove);
}

#[tokio::test]
async fn changes_the_game_and_goes_back() {
    let world = World::new().await;
    let (launcher, id) = (&world.launcher, world.id.as_str());
    world.install(&["sodium-1", "iris-1"]).await.unwrap();
    world.put("mine.jar", &jar("mine", "7"));

    let new = fabric("0.2");
    let same = launcher.plan_game(id, "1", Some(&new)).await.unwrap();
    assert_eq!((same.kept.len(), same.plan.items.len()), (2, 0));

    let change = launcher.plan_game(id, "2", Some(&new)).await.unwrap();
    assert_eq!(change.plan.items[0].version, "sodium-3");
    assert_eq!(change.plan.items[0].replaces.as_deref(), Some("1"));
    assert_eq!(change.incompatible[0].title, "IRIS");
    assert_eq!(change.unknown, ["mine"]);
    let disable = vec![change.incompatible[0].path.clone()];
    launcher
        .change_game(id, "2", Some(new), vec![chosen("sodium-3")], disable)
        .await
        .unwrap();
    assert_eq!(
        world.mods(),
        ["iris-1.jar.disabled", "mine.jar", "sodium-3.jar"]
    );
    let instance = launcher.store.get(id).unwrap();
    assert_eq!(
        (instance.game.as_str(), instance.loader),
        ("2", Some(fabric("0.2")))
    );

    launcher.undo_content(id).await.unwrap();
    assert_eq!(world.mods(), ["iris-1.jar", "mine.jar", "sodium-1.jar"]);
    let instance = launcher.store.get(id).unwrap();
    assert_eq!(
        (instance.game.as_str(), instance.loader),
        ("1", Some(fabric("0.1")))
    );

    // Without a loader no mod works.
    let vanilla = launcher.plan_game(id, "1", None).await.unwrap();
    assert_eq!(vanilla.incompatible.len(), 2);
}

#[tokio::test]
async fn an_interrupted_change_is_taken_back() {
    let world = World::new().await;
    let id = world.id.clone();
    world.install(&["sodium-1"]).await.unwrap();
    world.install(&["sodium-2"]).await.unwrap();
    // As if the power went off before writing down that it ended.
    let (number, _) = world.launcher.store.changes(&id).unwrap().remove(0);
    world.launcher.store.reopen_change(number).unwrap();
    let World {
        dir,
        server,
        launcher,
        ..
    } = world;
    drop(launcher);
    let launcher = open(dir.path(), &server);
    let list = launcher.content(&id).await.unwrap();
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].version_id.as_deref(), Some("sodium-1"));
    assert!(dir.path().join("instances/a/mods/sodium-1.jar").exists());

    let place = [list.items[0].path.clone()];
    let list = launcher.group_content(&id, &place, Some(" Rápidos "));
    assert_eq!(
        list.await.unwrap().items[0].group.as_deref(),
        Some("Rápidos")
    );

    // A copy knows where its files come from, and deleting it leaves nothing.
    let copy = launcher.duplicate(&id, "B").await.unwrap().id;
    let list = launcher.content(&copy).await.unwrap();
    assert_eq!(list.items[0].group.as_deref(), Some("Rápidos"));
    let list = launcher.group_content(&copy, &place, None).await.unwrap();
    assert_eq!(list.items[0].group, None);
    assert!(!list.unknown && list.items[0].project.is_some());
    launcher.delete(&id).await.unwrap();
    assert!(!dir.path().join("previous").join(&id).exists());
}
