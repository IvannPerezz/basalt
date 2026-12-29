//! Development binary to exercise the launcher core without the UI.

use std::{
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
use basalt_minecraft::{
    install::{Installed, Installer},
    java,
    launch::{LaunchCommand, LaunchOptions, Session},
    manifest::{VersionKind, VersionManifest},
    process,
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
    /// Download everything a version needs.
    Install(Target),
    /// Install a version and print its launch command, with placeholder account data.
    #[command(name = "command")]
    ShowLaunch(Target),
    /// Install a version and check that Java can load it, without an account.
    Check(Target),
    /// List the Java installations of this system.
    Java,
    /// Install Java from Adoptium.
    InstallJava { major: u32 },
}

#[derive(Args)]
struct Target {
    /// Version id, `release` or `snapshot`.
    version: String,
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
        None => DataDirs::default_location()?,
    };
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
        Command::Install(target) => {
            install(&net, &dirs, &target, cancel).await?;
        }
        Command::ShowLaunch(target) => {
            let installed = install(&net, &dirs, &target, cancel).await?;
            println!("{}", command(&dirs, &installed, &target)?.redacted());
        }
        Command::Check(target) => {
            let installed = install(&net, &dirs, &target, cancel).await?;
            process::check_loads(&command(&dirs, &installed, &target)?).await?;
            println!("{}: Java loads the game", installed.version.id);
        }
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
            cancel,
            progress,
        };
        installer
            .install(&target.version, target.java.as_deref())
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

fn command(
    dirs: &DataDirs,
    installed: &Installed,
    target: &Target,
) -> Result<LaunchCommand, AppError> {
    let id = &installed.version.id;
    let (game_dir, run_dir) = (dirs.instance(id)?, dirs.run(id)?);
    installed.prepare(&game_dir, &run_dir)?;
    LaunchCommand::build(
        installed,
        &LaunchOptions {
            // Real accounts arrive with phase 2. These values cannot start a game.
            session: Session {
                name: "<player>".into(),
                uuid: Uuid::nil(),
                access_token: Secret::new("<token>"),
                xuid: String::new(),
                client_id: String::new(),
            },
            game_dir,
            run_dir,
            memory_mb: target.memory,
            jvm_args: None,
            env: Vec::new(),
            resolution: None,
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
