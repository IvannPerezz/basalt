//! The life of an instance, with a shell instead of the game.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use basalt_auth::KeyStore;
use basalt_core::{error::AppError, paths::DataDirs};
use basalt_minecraft::{crash::CrashCause, launch::LaunchCommand};

use crate::{Activity, Event, Events, InstanceView, Launcher, NewInstance, Reserved, run::Game};

pub(crate) struct NoKeys;

impl KeyStore for NoKeys {
    fn load(&self) -> Result<Option<[u8; 32]>, AppError> {
        Ok(None)
    }
    fn save(&self, _: &[u8; 32]) -> Result<(), AppError> {
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(crate) struct Seen(Arc<Mutex<Vec<Event>>>);

impl Events for Seen {
    fn emit(&self, event: Event) {
        self.0.lock().unwrap().push(event);
    }
}

pub(crate) fn open(dir: &std::path::Path) -> Arc<Launcher> {
    // A process that another test is starting has a copy of the lock until it runs its program.
    for _ in 0..100 {
        let dirs = DataDirs::new(dir.into());
        match Launcher::open(dirs, Box::new(NoKeys), Box::new(Seen::default())) {
            Err(AppError::AlreadyRunning) => std::thread::sleep(Duration::from_millis(20)),
            opened => return opened.unwrap(),
        }
    }
    panic!("the folder is still in use")
}

pub(crate) fn create(launcher: &Launcher, name: &str) -> InstanceView {
    let new = NewInstance {
        name: name.into(),
        icon: None,
        game: "26.4.1".into(),
        loader: None,
    };
    launcher.create(new).unwrap()
}

fn game(launcher: &Launcher, id: &str, windows: &str, unix: &str) -> Game {
    let (program, flag, script) = if cfg!(windows) {
        ("cmd.exe", "/c", windows)
    } else {
        ("sh", "-c", unix)
    };
    let dir = launcher.dirs.instance(id).unwrap();
    Game {
        id: id.into(),
        command: LaunchCommand::raw(program, vec![flag.into(), script.into()], &dir),
        output: launcher.dirs.run(id).unwrap().join("game.log"),
        offline: false,
        rosetta: false,
        after: Vec::new(),
        env: Vec::new(),
    }
}

const LONG: (&str, &str) = ("ping -n 60 127.0.0.1", "sleep 60");

#[tokio::test]
async fn a_failure_is_explained_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = open(dir.path());
    let id = create(&launcher, "A").id;
    let script = "echo java.lang.OutOfMemoryError: Java heap space&& exit 1";
    let stop = launcher.reserve(&id, None).unwrap();
    launcher
        .follow(game(&launcher, &id, script, script), &stop)
        .await
        .unwrap();
    let instance = launcher.store.get(&id).unwrap();
    let crash = instance.crash.unwrap();
    assert_eq!(crash.cause, CrashCause::OutOfMemory);
    assert_eq!(crash.code, Some(1));
    assert!(instance.last_played.is_some());

    // The next game that ends well forgets it.
    launcher
        .follow(game(&launcher, &id, "exit 0", "exit 0"), &stop)
        .await
        .unwrap();
    assert_eq!(launcher.store.get(&id).unwrap().crash, None);
    let console = launcher.console(&id, 0).await.unwrap();
    assert!(console.lines.is_empty());
}

#[tokio::test]
async fn stopping_ends_every_process_and_is_not_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = open(dir.path());
    let id = create(&launcher, "A").id;
    let stop = launcher.reserve(&id, None).unwrap();
    let running = {
        let (launcher, id) = (Arc::clone(&launcher), id.clone());
        tokio::spawn(async move {
            let _reserved = Reserved(&launcher, id.clone());
            let game = game(&launcher, &id, LONG.0, LONG.1);
            launcher.follow(game, &stop).await
        })
    };
    while launcher.running() == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let busy = |result| matches!(result, Err(AppError::Busy(_)));
    assert!(busy(launcher.install(&id, false)));
    assert!(busy(launcher.delete(&id).await));
    launcher.stop(&id);
    tokio::time::timeout(Duration::from_secs(10), running)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(launcher.running(), 0);
    assert_eq!(launcher.store.get(&id).unwrap().crash, None);
    // The files are free: nothing keeps them open.
    launcher.delete(&id).await.unwrap();
    assert!(launcher.instances().unwrap().is_empty());
    assert!(!dir.path().join("instances/a").exists());
}

#[tokio::test]
async fn a_game_left_open_is_found_again() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = open(dir.path());
    let id = create(&launcher, "A").id;
    let stop = launcher.reserve(&id, None).unwrap();
    let task = {
        let (launcher, id) = (Arc::clone(&launcher), id.clone());
        tokio::spawn(async move {
            let game = game(&launcher, &id, LONG.0, LONG.1);
            launcher.follow(game, &stop).await
        })
    };
    while launcher.running() == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // Closing the launcher does not close the game.
    task.abort();
    let _ = task.await;
    drop(launcher);

    let launcher = open(dir.path());
    launcher.resume().unwrap();
    let view = &launcher.instances().unwrap()[0];
    assert!(matches!(view.activity, Some(Activity::Running { .. })));
    launcher.stop(&id);
    while launcher.running() > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(launcher.store.processes().unwrap().is_empty());
}

#[tokio::test]
async fn only_one_launcher_uses_a_folder() {
    let dir = tempfile::tempdir().unwrap();
    let first = open(dir.path());
    let second = Launcher::open(
        DataDirs::new(dir.path().into()),
        Box::new(NoKeys),
        Box::new(Seen::default()),
    );
    assert!(matches!(second, Err(AppError::AlreadyRunning)));
    drop(first);
    open(dir.path());
}

#[tokio::test]
async fn copies_have_their_own_files() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = open(dir.path());
    let id = create(&launcher, "A").id;
    let world = launcher.folder(&id).unwrap().join("saves/world");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), "x").unwrap();
    let copy = launcher.duplicate(&id, "B").await.unwrap();
    assert_eq!((copy.id.as_str(), copy.name.as_str()), ("b", "B"));
    launcher.delete(&id).await.unwrap();
    assert!(
        launcher
            .folder("b")
            .unwrap()
            .join("saves/world/level.dat")
            .is_file()
    );
}

#[tokio::test]
async fn playing_needs_an_account_and_removing_java_a_known_name() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = open(dir.path());
    let id = create(&launcher, "A").id;
    assert!(matches!(launcher.play(&id, None), Err(AppError::NoAccount)));
    std::fs::create_dir_all(dir.path().join("java/mojang/gamma/17")).unwrap();
    for bad in ["../instances", "mojang", "mojang/gamma/../../.."] {
        assert!(launcher.remove_java(bad).await.is_err(), "{bad}");
    }
    let id = launcher.storage().await.unwrap().java[0].id.clone();
    assert_eq!(id, "mojang/gamma/17");
    launcher.remove_java(&id).await.unwrap();
    assert!(launcher.storage().await.unwrap().java.is_empty());
}
