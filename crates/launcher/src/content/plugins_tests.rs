//! Plugins of an invented server, against an invented source.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use basalt_content::ProjectKind;
use basalt_core::error::AppError;
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{
    ChangeKind, Chosen, ContentRequest, ServerForm, Software,
    tests::{World, open},
};

fn plugin(name: &str, version: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("plugin.yml", SimpleFileOptions::default())
        .unwrap();
    write!(zip, "name: {name}\nversion: '{version}'\nmain: a.B\n").unwrap();
    zip.finish().unwrap().into_inner()
}

struct Place {
    world: World,
    home: tempfile::TempDir,
    id: String,
}

fn form(folder: &Path, software: Software, game: Option<&str>) -> ServerForm {
    ServerForm {
        name: " Survival ".into(),
        folder: folder.into(),
        plugins: folder.join("plugins"),
        software,
        game: game.map(Into::into),
    }
}

impl Place {
    async fn new() -> Self {
        let world = World::new().await;
        let url = world.server.uri();
        for (id, game, loader, needs) in [
            ("homes-1", "1", "bukkit", &["vault"][..]),
            ("homes-2", "1", "spigot", &["vault"]),
            ("homes-3", "2", "paper", &[]),
            ("homes-4", "1", "folia", &[]),
            ("vault-1", "1", "bukkit", &[]),
            ("proxy-1", "2", "velocity", &[]),
        ] {
            let (name, number) = id.split_once('-').unwrap();
            world
                .shelf
                .stock(&url, id, game, loader, needs, plugin(name, number));
        }
        let home = tempfile::tempdir().unwrap();
        let form = form(home.path(), Software::Paper, Some("1"));
        let id = world.launcher.save_plugin_server(None, form).unwrap().id;
        Self { world, home, id }
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.plugins())
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn plugins(&self) -> PathBuf {
        self.home.path().join("plugins")
    }

    async fn install(&self, versions: &[&str]) -> Result<super::ContentList, AppError> {
        let chosen = versions.iter().map(|id| chosen(id)).collect();
        self.world.launcher.install_plugins(&self.id, chosen).await
    }
}

fn chosen(id: &str) -> Chosen {
    Chosen {
        kind: ProjectKind::Plugin,
        version: id.into(),
        needed: false,
    }
}

fn request(project: &str, version: Option<&str>) -> ContentRequest {
    ContentRequest {
        project: project.into(),
        kind: ProjectKind::Plugin,
        version: version.map(Into::into),
    }
}

#[tokio::test]
async fn plugins_are_installed_updated_and_undone() {
    let place = Place::new().await;
    let (launcher, id) = (&place.world.launcher, place.id.as_str());

    let wanted = vec![request("homes", Some("homes-1"))];
    let plan = launcher.plan_plugins(id, wanted).await.unwrap();
    let ids: Vec<_> = plan.items.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(ids, ["homes-1", "vault-1"]);
    assert!(plan.items.iter().all(|one| one.kind == ProjectKind::Plugin));
    assert!(place.files().is_empty());
    let list = place.install(&ids).await.unwrap();
    assert_eq!(place.files(), ["homes-1.jar", "vault-1.jar"]);
    assert_eq!(list.items[0].title, "HOMES");
    assert!(!list.unknown);

    // Neither the one for another version nor the one for Folia.
    let updates = launcher.plugin_updates(id).await.unwrap();
    let found: Vec<_> = updates.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(found, ["homes-2"]);
    fs::create_dir(place.plugins().join("homes")).unwrap();
    let list = place.install(&["homes-2"]).await.unwrap();
    assert_eq!(list.last.unwrap().kind, ChangeKind::Update);
    assert_eq!(place.files(), ["homes", "homes-2.jar", "vault-1.jar"]);

    let list = launcher.undo_plugins(id).await.unwrap();
    assert_eq!(place.files(), ["homes", "homes-1.jar", "vault-1.jar"]);
    assert!(list.last.is_none());
    assert!(launcher.undo_plugins(id).await.is_err());
}

#[tokio::test]
async fn a_damaged_download_changes_nothing() {
    let place = Place::new().await;
    place.install(&["homes-1"]).await.unwrap();
    place.world.shelf.damage("homes-2");
    assert!(place.install(&["vault-1", "homes-2"]).await.is_err());
    assert_eq!(place.files(), ["homes-1.jar"]);
    // The change before is still there.
    place.world.launcher.undo_plugins(&place.id).await.unwrap();
    assert!(place.files().is_empty());
}

#[tokio::test]
async fn plugins_are_disabled_and_removed() {
    let place = Place::new().await;
    let (launcher, id) = (&place.world.launcher, place.id.as_str());
    place.install(&["homes-1", "vault-1"]).await.unwrap();
    let homes = ["plugins/homes-1.jar".to_owned()];
    launcher.enable_plugins(id, &homes, false).await.unwrap();
    assert_eq!(place.files(), ["homes-1.jar.disabled", "vault-1.jar"]);
    // A new version of a disabled one is disabled too.
    place.install(&["homes-2"]).await.unwrap();
    assert_eq!(place.files(), ["homes-2.jar.disabled", "vault-1.jar"]);
    launcher.undo_plugins(id).await.unwrap();
    launcher.identify_plugins(id).await.unwrap();
    let list = launcher.remove_plugins(id, &homes).await.unwrap();
    assert_eq!(list.last.unwrap().titles, ["HOMES"]);
    assert_eq!(place.files(), ["vault-1.jar"]);
    launcher.undo_plugins(id).await.unwrap();
    let list = launcher.enable_plugins(id, &homes, true).await.unwrap();
    assert_eq!(place.files(), ["homes-1.jar", "vault-1.jar"]);
    assert!(list.items.iter().all(|one| one.enabled));
    let outside = ["../server.jar".to_owned()];
    assert!(launcher.remove_plugins(id, &outside).await.is_err());
    assert!(launcher.enable_plugins(id, &outside, false).await.is_err());
}

#[tokio::test]
async fn files_of_the_user_are_copied() {
    let place = Place::new().await;
    let (launcher, id) = (&place.world.launcher, place.id.as_str());
    place.install(&["homes-1"]).await.unwrap();
    let from = tempfile::tempdir().unwrap();
    let put = |name: &str, bytes: &[u8]| {
        let path = from.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    // The same plugin with another file name takes its place.
    let mine = put("My Homes.jar", &plugin("homes", "9"));
    let list = launcher.import_plugins(id, vec![mine.clone()]).await;
    assert_eq!(list.unwrap().items[0].version.as_deref(), Some("9"));
    assert_eq!(place.files(), ["My Homes.jar"]);
    assert!(mine.exists());
    for (name, bytes) in [("a.txt", &plugin("a", "1")[..]), ("mod.jar", b"no")] {
        let bad = launcher.import_plugins(id, vec![put(name, bytes)]).await;
        assert!(bad.is_err(), "{name}");
    }
    assert_eq!(place.files(), ["My Homes.jar"]);
}

#[tokio::test]
async fn an_interrupted_change_is_finished() {
    let place = Place::new().await;
    fs::create_dir(place.plugins()).unwrap();
    let put = |name: &str| fs::write(place.plugins().join(name), plugin("a", "1")).unwrap();
    // One lost its new version, and the other already has it.
    put("lost.jar.replaced");
    put("done.jar.replaced");
    put("done.jar");
    let list = place.world.launcher.plugins(&place.id).await.unwrap();
    assert_eq!(list.items.len(), 2);
    assert_eq!(place.files(), ["done.jar", "lost.jar"]);
}

#[tokio::test]
async fn servers_are_remembered_and_forgotten() {
    let place = Place::new().await;
    place.install(&["homes-1"]).await.unwrap();
    let (dir, launcher) = (&place.world.dir, &place.world.launcher);
    let wrong = |folder: &Path| form(folder, Software::Paper, Some("1"));
    // Plugins do nothing in an instance.
    let inside = dir.path().join("instances").join(&place.world.id);
    fs::create_dir_all(&inside).unwrap();
    assert!(launcher.save_plugin_server(None, wrong(&inside)).is_err());
    let missing = place.home.path().join("nothing");
    assert!(launcher.save_plugin_server(None, wrong(&missing)).is_err());
    let no_game = form(place.home.path(), Software::Paper, None);
    assert!(launcher.save_plugin_server(None, no_game).is_err());
    let mods = vec![Chosen {
        kind: ProjectKind::Mod,
        ..chosen("sodium-1")
    }];
    assert!(launcher.install_plugins(&place.id, mods).await.is_err());

    // The version of the game does not matter in a proxy.
    let proxy = form(place.home.path(), Software::Velocity, Some("1"));
    let proxy = launcher.save_plugin_server(None, proxy).unwrap();
    assert_eq!((&*proxy.name, &proxy.game), ("Survival", &None));
    let wanted = vec![request("proxy", None)];
    let plan = launcher.plan_plugins(&proxy.id, wanted).await.unwrap();
    assert_eq!(plan.items[0].version, "proxy-1");
    launcher.forget_plugin_server(&proxy.id).unwrap();

    let place = {
        let Place { world, home, id } = place;
        let World {
            dir,
            server,
            launcher,
            ..
        } = world;
        drop(launcher);
        (open(dir.path(), &server), dir, home, id)
    };
    let (launcher, dir, home, id) = place;
    assert_eq!(launcher.plugin_servers().unwrap().len(), 1);
    assert!(launcher.plugins(&id).await.unwrap().last.is_some());
    launcher.forget_plugin_server(&id).unwrap();
    assert!(launcher.plugin_servers().unwrap().is_empty());
    assert!(home.path().join("plugins/homes-1.jar").exists());
    assert!(!dir.path().join("previous").join(&id).exists());
}

#[tokio::test]
async fn a_folder_says_what_it_is() {
    let place = Place::new().await;
    let looks = async |files: &[(&str, &str)]| {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let guess = place.world.launcher.guess_server(dir.path().into()).await;
        let guess = guess.unwrap();
        (guess.software, guess.game)
    };
    let history = r#"{"currentVersion":"1.21.4-232-12d8fe0 (MC: 1.21.4)"}"#;
    let game = |text: &str| Some(text.to_owned());
    let paper = [
        ("bukkit.yml", ""),
        ("spigot.yml", ""),
        ("config/paper-global.yml", ""),
        ("version_history.json", history),
        ("server.jar", ""),
    ];
    assert_eq!(looks(&paper).await, (Some(Software::Paper), game("1.21.4")));
    let new = [("purpur-1.20.1-2062.jar", "")];
    assert_eq!(looks(&new).await, (Some(Software::Purpur), game("1.20.1")));
    let proxy = [("velocity.toml", ""), ("velocity-3.4.0.jar", "")];
    assert_eq!(looks(&proxy).await, (Some(Software::Velocity), None));
    assert_eq!(looks(&[("notes.txt", "")]).await, (None, None));
}
