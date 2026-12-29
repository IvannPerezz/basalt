//! Modpacks, against an invented source.

use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};

use basalt_core::{error::AppError, task::TaskId};
use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{
    ChangeKind, PackAction, PackPlan, PackSource,
    tests::{World, fabric, jar, open, sha1},
};
use crate::NewInstance;

/// `(version, client side)` of each mod, and the files inside.
fn pack(
    world: &World,
    number: &str,
    game: &str,
    mods: &[(&str, &str)],
    inside: &[(&str, &str)],
) -> PathBuf {
    let files: Vec<Value> = mods
        .iter()
        .map(|(id, client)| {
            let version = world.shelf.version(id);
            let file = &version["files"][0];
            let project = id.split('-').next().unwrap();
            json!({
                "path": format!("mods/{id}.jar"),
                "hashes": file["hashes"],
                "env": { "client": client, "server": "required" },
                "downloads": [format!("{}/data/{project}/versions/{id}/{id}.jar", world.server.uri())],
                "fileSize": file["size"],
            })
        })
        .collect();
    let index = json!({
        "formatVersion": 1, "game": "minecraft", "versionId": number, "name": "Pack",
        "files": files, "dependencies": { "minecraft": game, "fabric-loader": "0.1" },
    });
    let path = world.dir.path().join(format!("{number}.mrpack"));
    let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
    let options = SimpleFileOptions::default();
    zip.start_file("modrinth.index.json", options).unwrap();
    zip.write_all(index.to_string().as_bytes()).unwrap();
    for (name, text) in inside {
        zip.start_file(format!("overrides/{name}"), options)
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path
}

const FIRST: &[(&str, &str)] = &[
    ("config/same.txt", "1"),
    ("config/mine.txt", "1"),
    ("config/old.txt", "1"),
    ("options.txt", "fov:1"),
    ("saves/Demo/level.dat", "demo 1"),
];
const SECOND: &[(&str, &str)] = &[
    ("config/same.txt", "2"),
    ("config/mine.txt", "2"),
    ("config/new.txt", "2"),
    ("options.txt", "fov:1"),
    ("saves/Demo/level.dat", "demo 2"),
    ("saves/Demo/region/r.mca", "demo 2"),
    ("saves/Extra/level.dat", "extra"),
];

impl World {
    async fn plan(&self, file: PathBuf, id: Option<&str>) -> Result<PackPlan, AppError> {
        let source = PackSource::File(file);
        self.launcher.plan_pack(source, id, TaskId::new()).await
    }

    async fn first(&self) -> String {
        let mods = [
            ("sodium-1", "required"),
            ("iris-1", "optional"),
            ("api-1", "required"),
        ];
        let plan = self.plan(pack(self, "1", "1", &mods, FIRST), None);
        let plan = plan.await.unwrap();
        self.launcher
            .create_pack(&plan.id, "Pack".into(), None, Vec::new())
            .await
            .unwrap()
            .id
    }

    /// Waits until the game, which does not exist here, fails to download.
    async fn quiet(&self, id: &str) {
        while self
            .launcher
            .view(self.launcher.store.get(id).unwrap())
            .activity
            .is_some()
        {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }

    fn game(&self, id: &str) -> PathBuf {
        self.dir.path().join("instances").join(id)
    }

    /// Every file of an instance with a mark of what it has.
    fn tree(&self, id: &str) -> BTreeMap<String, String> {
        fn walk(root: &std::path::Path, dir: &std::path::Path, all: &mut BTreeMap<String, String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, all);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                    all.insert(name.replace('\\', "/"), sha1(&fs::read(&path).unwrap()));
                }
            }
        }
        let mut all = BTreeMap::new();
        walk(&self.game(id), &self.game(id), &mut all);
        all
    }
}

#[tokio::test]
async fn creates_an_instance_with_what_was_chosen() {
    let world = World::new().await;
    let mods = [
        ("sodium-1", "required"),
        ("iris-1", "optional"),
        ("api-1", "unsupported"),
    ];
    let file = pack(&world, "1", "1", &mods, FIRST);
    let plan = world.plan(file, None).await.unwrap();
    let seen: Vec<_> = plan
        .items
        .iter()
        .map(|item| (item.title.as_str(), item.to.as_deref(), item.optional))
        .collect();
    assert_eq!(
        seen,
        [("IRIS", Some("1"), true), ("SODIUM", Some("1"), false)]
    );
    assert_eq!((plan.others, plan.link.title.as_str()), (5, "Pack"));

    let off = vec!["mods/iris-1.jar".to_owned()];
    let made = world
        .launcher
        .create_pack(&plan.id, "Mine".into(), None, off)
        .await
        .unwrap();
    assert_eq!(
        (made.name.as_str(), made.loader),
        ("Mine", Some(fabric("0.1")))
    );
    assert_eq!(made.pack.unwrap().number, "1");
    let tree = world.tree(&made.id);
    assert!(
        tree.contains_key("mods/iris-1.jar.disabled") && tree.contains_key("mods/sodium-1.jar")
    );
    assert_eq!(tree["config/same.txt"], sha1(b"1"));
    let list = world.launcher.content(&made.id).await.unwrap();
    assert!(list.last.is_none() && list.items.iter().all(|item| item.from_pack));
    // The plan was used, and its file is gone.
    let again = world
        .launcher
        .create_pack(&plan.id, "B".into(), None, Vec::new());
    assert!(matches!(again.await, Err(AppError::NotFound(_))));
    assert_eq!(
        fs::read_dir(world.dir.path().join("cache/packs"))
            .unwrap()
            .count(),
        0
    );
}

#[tokio::test]
async fn an_update_respects_the_player_and_can_be_undone() {
    let world = World::new().await;
    let id = world.first().await;
    world.quiet(&id).await;
    let game = world.game(&id);
    let write = |name: &str, text: &str| {
        let path = game.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    // The player played, changed a setting, disabled a mod, deleted another and added their own.
    write("config/mine.txt", "mine");
    write("saves/Demo/level.dat", "played");
    write("saves/Home/level.dat", "home");
    fs::write(game.join("mods/own.jar"), jar("own", "1")).unwrap();
    fs::rename(
        game.join("mods/sodium-1.jar"),
        game.join("mods/sodium-1.jar.disabled"),
    )
    .unwrap();
    fs::remove_file(game.join("mods/iris-1.jar")).unwrap();
    let before = world.tree(&id);

    let mods = [("sodium-3", "required"), ("iris-2", "required")];
    let file = pack(&world, "2", "2", &mods, SECOND);
    let plan = world.plan(file, Some(&id)).await.unwrap();
    let seen: Vec<_> = plan
        .items
        .iter()
        .map(|item| (item.title.as_str(), item.action))
        .collect();
    assert_eq!(
        seen,
        [("API", PackAction::Remove), ("SODIUM", PackAction::Update)]
    );
    assert_eq!(plan.kept, ["config/mine.txt"]);
    assert_eq!(world.tree(&id), before, "looking changes nothing");

    let list = world
        .launcher
        .update_pack(&id, &plan.id, Vec::new())
        .await
        .unwrap();
    assert_eq!(list.last.unwrap().kind, ChangeKind::Pack);
    let after = world.tree(&id);
    let names: Vec<&str> = after.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "config/mine.txt",
            "config/new.txt",
            "config/same.txt",
            "mods/own.jar",
            "mods/sodium-3.jar.disabled",
            "options.txt",
            "saves/Demo/level.dat",
            "saves/Extra/level.dat",
            "saves/Home/level.dat",
        ]
    );
    assert_eq!(after["config/mine.txt"], sha1(b"mine"));
    assert_eq!(after["config/same.txt"], sha1(b"2"));
    assert_eq!(after["saves/Demo/level.dat"], sha1(b"played"));
    let instance = world.launcher.store.get(&id).unwrap();
    assert_eq!((instance.game.as_str(), instance.installed), ("2", false));
    assert_eq!(instance.pack.unwrap().number, "2");

    // A mod wrote again a file that the update removed.
    write("config/old.txt", "again");
    world.launcher.undo_content(&id).await.unwrap();
    let mut undone = world.tree(&id);
    assert_eq!(undone.remove("config/old.txt.1.bak"), Some(sha1(b"again")));
    assert_eq!(undone, before);
    let instance = world.launcher.store.get(&id).unwrap();
    assert_eq!(instance.game, "1");
    assert_eq!(instance.pack.unwrap().number, "1");
}

#[tokio::test]
async fn versions_that_the_player_chose() {
    let world = World::new().await;
    let id = world.first().await;
    world.quiet(&id).await;
    world.launcher.identify_content(&id).await.unwrap();
    // Sodium is changed by the player: first freely, and then locked.
    let chosen = vec![super::Chosen {
        kind: basalt_content::ProjectKind::Mod,
        version: "sodium-2".into(),
        needed: false,
    }];
    let list = world.launcher.install_content(&id, chosen, None).await;
    let list = list.unwrap();
    let own = list.items.iter().find(|i| i.path == "mods/sodium-2.jar");
    assert!(!own.unwrap().from_pack);
    let mods = [("sodium-3", "required"), ("api-1", "required")];
    let file = pack(&world, "2", "1", &mods, &[]);
    let plan = world.plan(file.clone(), Some(&id)).await.unwrap();
    let sodium = plan.items.iter().find(|item| item.title == "SODIUM");
    assert_eq!(sodium.unwrap().from.as_deref(), Some("2"));

    let locked = world.launcher.lock_content(&id, "mods/sodium-2.jar", true);
    locked.await.unwrap();
    let plan = world.plan(file, Some(&id)).await.unwrap();
    assert!(plan.kept.contains(&"mods/sodium-2.jar".to_owned()));
    world
        .launcher
        .update_pack(&id, &plan.id, Vec::new())
        .await
        .unwrap();
    let tree = world.tree(&id);
    let mods: Vec<_> = tree
        .keys()
        .filter(|name| name.starts_with("mods/"))
        .collect();
    assert_eq!(mods, ["mods/api-1.jar", "mods/sodium-2.jar"]);

    // Without its pack the instance is like any other.
    let changed = world
        .launcher
        .change_game(&id, "2", None, Vec::new(), Vec::new());
    assert!(matches!(changed.await, Err(AppError::InvalidInput(_))));
    let view = world.launcher.unlink_pack(&id).unwrap();
    assert!(view.pack.is_none() && view.game == "1");
    assert!(world.launcher.pack_update(&id).await.unwrap().is_none());
}

#[tokio::test]
async fn failures_leave_nothing_behind() {
    let world = World::new().await;
    let file = pack(&world, "1", "1", &[("sodium-1", "required")], FIRST);
    let plan = world.plan(file, None).await.unwrap();
    world.shelf.damage("sodium-1");
    let made = world
        .launcher
        .create_pack(&plan.id, "Pack".into(), None, Vec::new())
        .await;
    assert!(matches!(made, Err(AppError::HashMismatch { .. })));
    assert_eq!(world.launcher.instances().unwrap().len(), 1);
    assert!(!world.game("pack").exists());

    // The computer turned off while an instance was being created.
    let new = NewInstance {
        name: "Half".into(),
        icon: None,
        game: "1".into(),
        loader: None,
    };
    let half = world.launcher.create_unfinished(new).unwrap().id;
    fs::write(world.game(&half).join("a.txt"), "a").unwrap();
    let World {
        dir,
        server,
        launcher,
        ..
    } = world;
    drop(launcher);
    let launcher = open(dir.path(), &server);
    assert_eq!(launcher.instances().unwrap().len(), 1);
    assert!(!dir.path().join("instances").join(half).exists());
}

#[tokio::test]
async fn an_instance_becomes_a_pack() {
    let world = World::new().await;
    let id = world.first().await;
    world.quiet(&id).await;
    let game = world.game(&id);
    fs::write(game.join("mods/own.jar"), jar("own", "1")).unwrap();
    fs::create_dir_all(game.join("logs")).unwrap();
    fs::rename(
        game.join("mods/api-1.jar"),
        game.join("mods/api-1.jar.disabled"),
    )
    .unwrap();
    let choices = world.launcher.export_choices(&id).await.unwrap();
    assert_eq!(choices.copied, ["own"]);
    let usual: Vec<_> = choices
        .entries
        .iter()
        .map(|one| (one.name.as_str(), one.usual))
        .collect();
    assert_eq!(
        usual,
        [
            ("config", true),
            ("mods", true),
            ("saves", false),
            ("options.txt", false)
        ]
    );
    let to = world.dir.path().join("out.mrpack");
    let request = |entries: &[&str]| super::ExportRequest {
        name: "Mine".into(),
        version: "1".into(),
        summary: None,
        entries: entries.iter().map(|&name| name.into()).collect(),
    };
    for bad in ["logs", "..", "mods/own.jar"] {
        let result = world.launcher.export_pack(&id, request(&[bad]), to.clone());
        assert!(
            matches!(result.await, Err(AppError::UnsafePath(_))),
            "{bad}"
        );
    }
    let made = world
        .launcher
        .export_pack(&id, request(&["mods", "config"]), to.clone());
    made.await.unwrap();

    let plan = world.plan(to, None).await.unwrap();
    let seen: Vec<_> = plan
        .items
        .iter()
        .map(|item| (item.path.as_str(), item.inside))
        .collect();
    assert_eq!(
        seen,
        [
            ("mods/iris-1.jar", false),
            ("mods/own.jar", true),
            ("mods/sodium-1.jar", false),
        ]
    );
    assert_eq!(plan.others, 3);
}
