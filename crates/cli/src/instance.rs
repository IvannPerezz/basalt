//! Commands for instances, the same ones the desktop app uses.

use std::io::{IsTerminal, Write, stderr};

use basalt_auth::SystemKeyStore;
use basalt_core::{error::AppError, paths::DataDirs, task::TaskState};
use basalt_launcher::{Activity, Event, Events, Launcher, LoaderVersionId, NewInstance};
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
        Command::Delete { id } => return launcher.delete(&id).await,
        Command::Install { id, repair } => {
            launcher.install(&id, repair)?;
            (id, false)
        }
        Command::Play { id } => {
            launcher.play(&id)?;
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
