//! Commands for instances, the same ones the desktop app uses.

use std::{
    io::{IsTerminal, Write, stderr},
    path::{Path, PathBuf},
};

use basalt_auth::SystemKeyStore;
use basalt_core::{
    error::AppError,
    paths::DataDirs,
    task::{TaskId, TaskState},
};
use basalt_launcher::{
    Activity, Chosen, ContentList, ContentRequest, Event, Events, ExportRequest, Launcher,
    LoaderVersionId, NewInstance, PackPlan, PackSource,
};
use basalt_loaders::{Loader, preselected};
use clap::Subcommand;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::mib;

#[derive(Subcommand)]
pub enum Command {
    List,
    /// Create an instance without downloading it.
    Create {
        name: String,
        game: String,
        #[arg(long)]
        loader: Option<Loader>,
        /// By default, the recommended or the newest stable one.
        #[arg(long, requires = "loader")]
        loader_version: Option<String>,
    },
    /// Download the files of an instance.
    Install {
        id: String,
        /// Compare the hash of every file and replace the damaged ones.
        #[arg(long)]
        repair: bool,
    },
    /// Play with the active account. Ctrl+C leaves the game open.
    Play {
        id: String,
    },
    /// Mods, packs and shaders of an instance.
    Content {
        id: String,
    },
    /// Install projects of Modrinth with everything they need.
    Add {
        id: String,
        /// Short names or identifiers. `name@version` chooses a version by its identifier.
        #[arg(required = true)]
        projects: Vec<String>,
        /// World for the data packs.
        #[arg(long)]
        world: Option<String>,
    },
    /// Update the content of an instance.
    Update {
        id: String,
    },
    /// Take back the last change of the content.
    Undo {
        id: String,
    },
    /// Create an instance with a modpack: a `.mrpack` file or the identifier of a version.
    Pack {
        source: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Change the version of the modpack of an instance, by default to the newest one.
    PackUpdate {
        id: String,
        source: Option<String>,
        /// Only show what would change.
        #[arg(long)]
        dry_run: bool,
    },
    /// Save an instance as a `.mrpack` file, with what modpacks usually have.
    Export {
        id: String,
        to: PathBuf,
    },
    /// List the instances of other launchers.
    Others {
        /// By default, the usual places.
        folder: Option<PathBuf>,
    },
    /// Copy an instance of another launcher.
    Import {
        folder: PathBuf,
        name: String,
    },
    /// Delete an instance with its worlds.
    Delete {
        id: String,
    },
}

struct Channel(mpsc::UnboundedSender<Event>);

impl Events for Channel {
    fn emit(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

fn print(list: &ContentList) {
    for one in &list.items {
        let state = if one.enabled { "" } else { " (disabled)" };
        let version = one.version.as_deref().unwrap_or("?");
        println!("{:<40} {} {version}{state}", one.path, one.title);
    }
}

fn pack_source(text: String) -> PackSource {
    if Path::new(&text).is_file() {
        PackSource::File(text.into())
    } else {
        PackSource::Version(text)
    }
}

fn show(plan: &PackPlan) {
    println!("{} {}", plan.link.title, plan.link.number);
    for one in &plan.items {
        let from = one.from.as_deref().unwrap_or_default();
        let to = one.to.as_deref().unwrap_or_default();
        println!("{:?} {} {from} > {to}", one.action, one.title);
    }
    println!(
        "{} mods and packs, {} other files, {:.1} MiB to download",
        plan.items.len(),
        plan.others,
        mib(plan.download)
    );
    for path in &plan.kept {
        println!("yours, stays as it is: {path}");
    }
}

async fn install(
    launcher: &Launcher,
    id: &str,
    requests: Vec<ContentRequest>,
    world: Option<String>,
) -> Result<(), AppError> {
    let plan = launcher
        .plan_content(id, requests, world.as_deref())
        .await?;
    for one in &plan.items {
        let why = one
            .needed_by
            .as_ref()
            .map(|by| format!(" (needed by {by})"));
        println!(
            "+ {} {}{}",
            one.project.title,
            one.number,
            why.unwrap_or_default()
        );
    }
    for one in &plan.optional {
        println!("? {} goes well with {}", one.project.title, one.wanted_by);
    }
    for problem in &plan.problems {
        println!("! {problem:?}");
    }
    let chosen = plan.items.into_iter().map(|one| Chosen {
        kind: one.kind,
        version: one.version,
        needed: one.needed_by.is_some(),
    });
    let list = launcher
        .install_content(id, chosen.collect(), world)
        .await?;
    print(&list);
    Ok(())
}

pub async fn run(
    command: Command,
    dirs: &DataDirs,
    cancel: &CancellationToken,
) -> Result<(), AppError> {
    let (sender, mut events) = mpsc::unbounded_channel();
    let launcher = Launcher::open(
        dirs.clone(),
        Box::new(SystemKeyStore),
        Box::new(Channel(sender)),
    )?;
    launcher.resume()?;
    let (id, playing) = match command {
        Command::List => {
            for i in launcher.instances()? {
                let loader = i
                    .loader
                    .map_or("vanilla".into(), |l| format!("{} {}", l.kind, l.version));
                let state = match i.activity {
                    Some(Activity::Running { .. }) => "running",
                    _ if i.installed => "installed",
                    _ => "not installed",
                };
                println!("{:<24} {} {loader} ({state})", i.id, i.game);
            }
            return Ok(());
        }
        Command::Create {
            name,
            game,
            loader,
            loader_version,
        } => {
            let loader = match (loader, loader_version) {
                (None, _) => None,
                (Some(kind), Some(version)) => Some(LoaderVersionId { kind, version }),
                (Some(kind), None) => {
                    let versions = launcher.loader_versions(kind, &game).await?;
                    let version = preselected(&versions).map(|v| v.version.clone());
                    let version = version.ok_or_else(|| {
                        AppError::NotFound(format!("{kind} for Minecraft {game}"))
                    })?;
                    Some(LoaderVersionId { kind, version })
                }
            };
            let new = NewInstance {
                name,
                icon: None,
                game,
                loader,
            };
            println!("{}", launcher.create(new)?.id);
            return Ok(());
        }
        Command::Content { id } => {
            print(&launcher.identify_content(&id).await?);
            return Ok(());
        }
        Command::Add {
            id,
            projects,
            world,
        } => {
            let mut requests = Vec::new();
            for text in projects {
                let (name, version) = match text.split_once('@') {
                    Some((name, version)) => (name, Some(version.to_owned())),
                    None => (text.as_str(), None),
                };
                let project = launcher.project(name).await?;
                let kind = project.kinds.first().copied();
                requests.push(ContentRequest {
                    kind: kind.ok_or_else(|| AppError::NotFound(format!("files of {name}")))?,
                    project: project.id,
                    version,
                });
            }
            return install(&launcher, &id, requests, world).await;
        }
        Command::Update { id } => {
            let updates = launcher.check_updates(&id).await?;
            let mut requests = Vec::new();
            for one in updates {
                println!("{}: {} -> {}", one.project.title, one.from, one.number);
                if let Some(by) = one.held_by {
                    println!("  left as it is: {by} needs another version");
                } else if one.world.is_none() {
                    requests.push(ContentRequest {
                        project: one.project.id,
                        kind: one.kind,
                        version: Some(one.version),
                    });
                }
            }
            if requests.is_empty() {
                println!("nothing to update");
                return Ok(());
            }
            return install(&launcher, &id, requests, None).await;
        }
        Command::Undo { id } => {
            print(&launcher.undo_content(&id).await?);
            return Ok(());
        }
        Command::Pack { source, name } => {
            let plan = launcher
                .plan_pack(pack_source(source), None, TaskId::new())
                .await?;
            show(&plan);
            let name = name.unwrap_or_else(|| plan.link.title.clone());
            let made = launcher.create_pack(&plan.id, name, None, Vec::new());
            let made = tokio::select! {
                made = made => made?,
                () = cancel.cancelled() => return Err(AppError::Cancelled),
            };
            println!("{}", made.id);
            // What was reported until now is about the files of the pack.
            while events.try_recv().is_ok() {}
            if made.activity.is_none() {
                return Ok(());
            }
            (made.id, false)
        }
        Command::PackUpdate {
            id,
            source,
            dry_run,
        } => {
            let source = match source {
                Some(source) => pack_source(source),
                None => match launcher.pack_update(&id).await? {
                    Some(version) => PackSource::Version(version.id),
                    None => {
                        println!("nothing to update");
                        return Ok(());
                    }
                },
            };
            let plan = launcher.plan_pack(source, Some(&id), TaskId::new()).await?;
            show(&plan);
            if !dry_run {
                launcher.update_pack(&id, &plan.id, Vec::new()).await?;
                println!("done");
            }
            return Ok(());
        }
        Command::Export { id, to } => {
            let choices = launcher.export_choices(&id).await?;
            for name in &choices.copied {
                println!("copied into the pack: {name}");
            }
            let usual = choices.entries.into_iter().filter(|one| one.usual);
            let request = ExportRequest {
                name: id.clone(),
                version: "1.0.0".into(),
                summary: None,
                entries: usual.map(|one| one.name).collect(),
            };
            return launcher.export_pack(&id, request, to).await;
        }
        Command::Others { folder } => {
            let found = match folder {
                Some(folder) => vec![launcher.other_instances(folder).await?],
                None => launcher.other_launchers().await,
            };
            for one in found {
                println!("{:?}: {}", one.launcher, one.folder.display());
                for i in one.items {
                    let loader = i.loader.map(|l| format!("{} {}", l.kind, l.version));
                    let loader = loader.unwrap_or_else(|| "vanilla".into());
                    println!("  {:<24} {} {} {loader}", i.id, i.name, i.game);
                }
            }
            return Ok(());
        }
        Command::Import { folder, name } => {
            let made = launcher.import_instance(folder, &name, None, false).await?;
            println!("{}", made.id);
            while events.try_recv().is_ok() {}
            if made.activity.is_none() {
                return Ok(());
            }
            (made.id, false)
        }
        Command::Delete { id } => return launcher.delete(&id).await,
        Command::Install { id, repair } => {
            launcher.install(&id, repair)?;
            (id, false)
        }
        Command::Play { id } => {
            launcher.play(&id, None)?;
            (id, true)
        }
    };
    let mut running = false;
    loop {
        let event = tokio::select! {
            event = events.recv() => event,
            () = cancel.cancelled(), if running => return Ok(()),
            () = cancel.cancelled(), if !running => {
                launcher.stop(&id);
                return Err(AppError::Cancelled);
            }
        };
        match event {
            None => return Ok(()),
            Some(Event::Problem { error, .. }) => {
                eprintln!("error [{:?}]: {}", error.code, error.message);
                return Err(AppError::Internal("the instance did not start".into()));
            }
            Some(Event::Instance(view)) => match view.activity {
                Some(Activity::Running { .. }) => {
                    running = true;
                    println!("playing");
                }
                None if running || !playing || !view.installed => {
                    if let Some(crash) = view.crash {
                        println!("the game failed: {:?}", crash.cause);
                    }
                    println!(
                        "{}",
                        if view.installed {
                            "done"
                        } else {
                            "not installed"
                        }
                    );
                    return Ok(());
                }
                _ => {}
            },
            Some(Event::Task(task)) => {
                if let TaskState::Progress {
                    done,
                    total: Some(total),
                } = task.state
                    && stderr().is_terminal()
                {
                    eprint!("\r{:.1} / {:.1} MiB   ", mib(done), mib(total));
                    let _ = stderr().flush();
                }
            }
            Some(Event::Removed(_)) => {}
        }
    }
}
