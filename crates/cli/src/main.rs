//! Development binary to exercise the launcher core without the UI.

mod account;
mod instance;

use std::{
    collections::BTreeMap,
    io::{IsTerminal, Write, stderr},
    path::PathBuf,
    process::ExitCode,
    sync::Mutex,
    time::Instant,
};

use basalt_core::{
    error::AppError,
    identity,
    paths::DataDirs,
    secret::Secret,
    task::{EventSink, TaskEvent, TaskReporter, TaskState},
};
use basalt_loaders::{Catalog, Loader, LoaderInstaller, preselected};
use basalt_minecraft::{
    install::{Installed, Installer},
    java,
    launch::{LaunchCommand, LaunchOptions, Session},
    manifest::{VersionKind, VersionManifest},
    process::{self, GameProcess},
    rules::Platform,
};
use basalt_net::{Client, NetConfig, Verify};
use clap::{Args, Parser, Subcommand};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Folder for all the launcher data.
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the app identity used across the project.
    Identity,
    /// List the versions published by Mojang, newest first.
    Versions {
        /// Include snapshots, betas and alphas.
        #[arg(long)]
        all: bool,
    },
    /// List the versions of a mod loader, or the games it supports.
    Loaders {
        loader: Loader,
        game: Option<String>,
    },
    /// Download everything a version needs.
    Install(Target),
    /// Install a version and print its launch command, with placeholder account data.
    #[command(name = "command")]
    ShowLaunch(Target),
    /// Install a version and check that Java can load it, without an account.
    Check(Target),
    /// Install a version and play with the active account.
    Launch(Target),
    /// Manage the accounts.
    #[command(subcommand)]
    Account(account::Command),
    /// Manage the instances, as the desktop app does.
    #[command(subcommand)]
    Instance(instance::Command),
    /// List the Java installations of this system.
    Java,
    /// Install Java from Adoptium.
    InstallJava { major: u32 },
}

#[derive(Args)]
struct Target {
    /// Version id, `release` or `snapshot`.
    version: String,
    /// Mod loader: fabric, quilt, forge or neoforge.
    #[arg(long)]
    loader: Option<Loader>,
    /// Version of the mod loader. By default, the recommended or the newest stable one.
    #[arg(long, requires = "loader")]
    loader_version: Option<String>,
    /// Java executable to use instead of the one from Mojang.
    #[arg(long)]
    java: Option<PathBuf>,
    /// Compare the hash of every file and replace the damaged ones.
    #[arg(long)]
    repair: bool,
    /// Maximum memory for the game, in MiB.
    #[arg(long)]
    memory: Option<u32>,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(stderr)
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .init();
    let cancel = CancellationToken::new();
    let on_interrupt = cancel.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            on_interrupt.cancel();
        }
    });
    match run(Cli::parse(), &cancel).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error [{:?}]: {error}", error.code());
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli, cancel: &CancellationToken) -> Result<(), AppError> {
    let dirs = match cli.data_dir {
        Some(path) => DataDirs::new(std::path::absolute(path)?),
        None => basalt_launcher::locate(&DataDirs::default_location()?)?,
    };
    if let Command::Instance(command) = cli.command {
        return instance::run(command, &dirs, cancel).await;
    }
    // The rest writes in the same folder without going through the launcher.
    let _claim = basalt_launcher::claim(&dirs)?;
    let net = Client::new(NetConfig::default())?;
    match cli.command {
        Command::Identity => {
            println!("name:       {}", identity::NAME);
            println!("version:    {}", identity::VERSION);
            println!("identifier: {}", identity::IDENTIFIER);
            println!("deep link:  {}://", identity::DEEP_LINK_SCHEME);
            println!("user agent: {}", identity::user_agent());
            println!("data:       {}", dirs.root().display());
        }
        Command::Versions { all } => {
            let manifest = VersionManifest::load(&net, &dirs, cancel).await?;
            for version in manifest.versions {
                if all || version.kind == VersionKind::Release {
                    println!("{:<20} {}", version.id, version.release_time);
                }
            }
        }
        Command::Loaders { loader, game } => {
            let catalog = Catalog {
                net: &net,
                dirs: &dirs,
                cancel,
            };
            let Some(game) = game else {
                println!("{}", catalog.games(loader).await?.join("\n"));
                return Ok(());
            };
            let versions = catalog.versions(loader, &game).await?;
            let default = preselected(&versions).map(|v| v.version.clone());
            for v in versions {
                let mark = if Some(&v.version) == default.as_ref() {
                    '*'
                } else {
                    ' '
                };
                print!("{mark} {:<28} {:?}", v.version, v.channel);
                if v.recommended {
                    print!(" recommended");
                }
                if v.latest {
                    print!(" latest");
                }
                if let Some(reason) = v.unavailable {
                    print!(" unavailable: {reason:?}");
                }
                println!();
            }
        }
        Command::Install(target) => {
            install(&net, &dirs, &target, cancel).await?;
        }
        Command::ShowLaunch(target) => {
            let installed = install(&net, &dirs, &target, cancel).await?;
            println!(
                "{}",
                command(&dirs, &installed, &target, nobody())?.redacted()
            );
        }
        Command::Check(target) => {
            let installed = install(&net, &dirs, &target, cancel).await?;
            process::check_loads(&command(&dirs, &installed, &target, nobody())?).await?;
            println!("{}: Java loads the game", installed.version.id);
        }
        Command::Launch(target) => launch(&net, &dirs, &target, cancel).await?,
        Command::Account(command) => {
            account::run(command, &account::manager(&net, &dirs)?, cancel).await?;
        }
        Command::Instance(_) => {}
        Command::Java => {
            for java in java::detect().await {
                println!("{} ({}) {}", java.version, java.arch, java.path.display());
            }
        }
        Command::InstallJava { major } => {
            let path = with_progress(async |progress| {
                java::install_adoptium(&net, &dirs, major, &Platform::current(), cancel, progress)
                    .await
            })
            .await?;
            let java = java::probe(&path).await?;
            println!("{} ({}) {}", java.version, java.arch, java.path.display());
        }
    }
    Ok(())
}

async fn install(
    net: &Client,
    dirs: &DataDirs,
    target: &Target,
    cancel: &CancellationToken,
) -> Result<Installed, AppError> {
    let start = Instant::now();
    let installed = with_progress(async |progress| {
        let installer = Installer {
            net,
            dirs,
            platform: Platform::current(),
            verify: if target.repair {
                Verify::Hash
            } else {
                Verify::Size
            },
            java_by_major: &BTreeMap::new(),
            cancel,
            progress,
        };
        let java = target.java.as_deref();
        let Some(loader) = target.loader else {
            return installer.install(&target.version, java).await;
        };
        let manifest = VersionManifest::load(net, dirs, cancel).await?;
        let game = &manifest.find(&target.version)?.id;
        let version = if let Some(version) = &target.loader_version {
            version.clone()
        } else {
            let catalog = Catalog { net, dirs, cancel };
            let versions = catalog.versions(loader, game).await?;
            preselected(&versions)
                .map(|v| v.version.clone())
                .ok_or_else(|| AppError::NotFound(format!("{loader} for Minecraft {game}")))?
        };
        LoaderInstaller { game: &installer }
            .install(loader, game, &version, java)
            .await
    })
    .await?;
    let s = installed.summary;
    println!(
        "{}: {} files downloaded ({:.1} MiB), {} reused, {} requests, {:.1} s",
        installed.version.id,
        s.downloaded,
        mib(s.bytes),
        s.reused,
        net.requests_sent(),
        start.elapsed().as_secs_f32()
    );
    if installed.rosetta {
        println!("this version has no Apple silicon support and will run through Rosetta");
    }
    Ok(installed)
}

async fn launch(
    net: &Client,
    dirs: &DataDirs,
    target: &Target,
    cancel: &CancellationToken,
) -> Result<(), AppError> {
    // First of all, so an account that cannot play does not wait for the downloads.
    let manager = account::manager(net, dirs)?;
    let player = manager
        .session(account::active(&manager)?.id, cancel)
        .await?;
    if player.offline {
        println!("no connection to the Minecraft services: playing offline");
    }
    let installed = install(net, dirs, target, cancel).await?;
    let session = Session {
        name: player.name,
        uuid: player.id,
        access_token: player.access_token,
        // Only used for telemetry. The game accepts them empty.
        xuid: String::new(),
        client_id: String::new(),
    };
    let command = command(dirs, &installed, target, session)?;
    let output = dirs.run(&installed.version.id)?.join("game.log");
    let mut game = GameProcess::start(&command, output)?;
    println!("playing; output in {}", game.output.display());
    // Ctrl+C closes the launcher and leaves the game open.
    let exit = tokio::select! {
        exit = game.wait() => exit?,
        () = cancel.cancelled() => return Ok(()),
    };
    println!(
        "the game closed with code {:?} after {} s",
        exit.code,
        exit.played.as_secs()
    );
    Ok(())
}

/// Placeholder identity to inspect a command. It cannot start a game.
fn nobody() -> Session {
    Session {
        name: "<player>".into(),
        uuid: Uuid::nil(),
        access_token: Secret::new("<token>"),
        xuid: String::new(),
        client_id: String::new(),
    }
}

fn command(
    dirs: &DataDirs,
    installed: &Installed,
    target: &Target,
    session: Session,
) -> Result<LaunchCommand, AppError> {
    let id = &installed.version.id;
    let (game_dir, run_dir) = (dirs.instance(id)?, dirs.run(id)?);
    installed.prepare(&game_dir, &run_dir)?;
    LaunchCommand::build(
        installed,
        &LaunchOptions {
            session,
            game_dir,
            run_dir,
            memory_mb: target.memory,
            jvm_args: None,
            env: Vec::new(),
            resolution: None,
            fullscreen: false,
            wrapper: Vec::new(),
            quick_play: None,
        },
    )
}

/// Runs a task while showing its progress in the terminal.
async fn with_progress<T>(
    task: impl AsyncFnOnce(&(dyn Fn(u64, u64) + Sync)) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let reporter = Mutex::new(TaskReporter::start(&Terminal));
    let result = task(&|done, total| {
        if let Ok(mut reporter) = reporter.lock() {
            reporter.progress(done, Some(total));
        }
    })
    .await;
    if stderr().is_terminal() {
        eprint!("\r{:40}\r", "");
    }
    result
}

struct Terminal;

impl EventSink for Terminal {
    fn emit(&self, event: TaskEvent) {
        if let TaskState::Progress {
            done,
            total: Some(total),
        } = event.state
            && stderr().is_terminal()
        {
            eprint!("\r{:.1} / {:.1} MiB   ", mib(done), mib(total));
            let _ = stderr().flush();
        }
    }
}

#[allow(clippy::cast_precision_loss)] // Only for display.
fn mib(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1 << 20)
}
