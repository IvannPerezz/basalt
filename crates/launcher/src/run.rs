//! Installing, starting and following games.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, UNIX_EPOCH},
};

use basalt_core::{
    error::{AppError, IpcError},
    task::{EventSink, TaskEvent, TaskId, TaskReporter},
};
use basalt_loaders::LoaderInstaller;
use basalt_minecraft::{
    install::{Installed, Installer},
    launch::{LaunchCommand, LaunchOptions, QuickPlay, Session},
    process::{GameProcess, run_hook, split_command},
    rules::Platform,
};
use basalt_net::Verify;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    Activity, Event, Events, Launcher, Reserved, blocking, instance::Instance, now,
    settings::GameOptions, store::Process,
};

/// Time for the last command of the user, so a stuck one does not block the instance forever.
const AFTER_HOOK: Duration = Duration::from_secs(300);

pub(crate) struct Sink<'a>(pub &'a dyn Events);

impl EventSink for Sink<'_> {
    fn emit(&self, event: TaskEvent) {
        self.0.emit(Event::Task(event));
    }
}

/// Everything about a game that is about to start.
pub(crate) struct Game {
    pub id: String,
    pub command: LaunchCommand,
    pub output: PathBuf,
    pub offline: bool,
    pub rosetta: bool,
    pub after: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Launcher {
    pub(crate) async fn install_task(
        self: Arc<Self>,
        instance: Instance,
        task: TaskId,
        repair: bool,
        stop: CancellationToken,
    ) {
        let verify = if repair { Verify::Hash } else { Verify::Size };
        let result = {
            let _reserved = Reserved(&self, instance.id.clone());
            let _ = self.announce(&instance.id);
            self.files(&instance, task, verify, &stop).await.map(|_| ())
        };
        self.end(&instance.id, result);
    }

    pub(crate) async fn play_task(
        self: Arc<Self>,
        instance: Instance,
        account: Uuid,
        target: Option<QuickPlay>,
        task: TaskId,
        stop: CancellationToken,
    ) {
        let result = {
            let _reserved = Reserved(&self, instance.id.clone());
            let _ = self.announce(&instance.id);
            match self.prepare(&instance, account, target, task, &stop).await {
                Ok(game) => self.follow(game, &stop).await,
                Err(error) => Err(error),
            }
        };
        self.end(&instance.id, result);
    }

    /// Tells the result once the instance is free again.
    fn end(&self, id: &str, result: Result<(), AppError>) {
        if let Err(error) = result
            && !matches!(error, AppError::Cancelled)
        {
            tracing::warn!(id, %error, "the instance could not be prepared");
            self.events.emit(Event::Problem {
                instance: id.into(),
                error: self.private(error),
            });
        }
        if let Err(error) = self.announce(id) {
            tracing::warn!(id, %error, "the instance is no longer there");
        }
    }

    /// Error for the UI, without the user folder.
    fn private(&self, error: AppError) -> IpcError {
        let mut error = IpcError::from(error);
        error.message = self.redactor.clean(&error.message);
        error
    }

    /// Downloads or checks the files of the game and its loader.
    async fn files(
        &self,
        instance: &Instance,
        task: TaskId,
        verify: Verify,
        stop: &CancellationToken,
    ) -> Result<Installed, AppError> {
        let sink = Sink(&*self.events);
        let reporter = Mutex::new(TaskReporter::resume(task, &sink));
        let progress = |done, total| crate::lock(&reporter).progress(done, Some(total));
        let result = self.download(instance, verify, stop, &progress).await;
        let reporter = reporter
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        reporter.end(match &result {
            Ok(_) => Ok(()),
            Err(AppError::Cancelled) => Err(AppError::Cancelled),
            // Reported once, as a problem of the instance.
            Err(error) => Err(AppError::Internal(self.redactor.clean(&error.to_string()))),
        });
        if result.is_ok() != instance.installed {
            // A failed repair or an interrupted download leaves files missing.
            self.store.set_installed(&instance.id, result.is_ok())?;
        }
        result
    }

    async fn download(
        &self,
        instance: &Instance,
        verify: Verify,
        cancel: &CancellationToken,
        progress: &(dyn Fn(u64, u64) + Sync),
    ) -> Result<Installed, AppError> {
        let chosen = self.store.settings()?.java;
        let chosen = chosen.into_iter().map(|(v, p)| (v, p.into())).collect();
        let game = Installer {
            net: &self.net,
            dirs: &self.dirs,
            platform: Platform::current(),
            verify,
            java_by_major: &chosen,
            cancel,
            progress,
        };
        let java = instance.options.java.as_ref().map(PathBuf::from);
        let java = java.as_deref();
        match &instance.loader {
            None => game.install(&instance.game, java).await,
            Some(loader) => {
                LoaderInstaller { game: &game }
                    .install(loader.kind, &instance.game, &loader.version, java)
                    .await
            }
        }
    }

    async fn prepare(
        &self,
        instance: &Instance,
        account: Uuid,
        target: Option<QuickPlay>,
        task: TaskId,
        stop: &CancellationToken,
    ) -> Result<Game, AppError> {
        let general = self.store.settings()?.game;
        let options: GameOptions = instance.options.clone().over(&general);
        // Before the downloads: an account that cannot play should not wait for them.
        let player = self.accounts.session(account, stop).await?;
        let installed = self.files(instance, task, Verify::Size, stop).await?;

        let target = match target {
            Some(target) => Some(self.find_port(&instance.game, target).await),
            None => None,
        };
        let (game_dir, run_dir) = (
            self.dirs.instance(&instance.id)?,
            self.dirs.run(&instance.id)?,
        );
        let hooks = options.hooks.unwrap_or_default();
        let env: Vec<_> = options
            .env
            .unwrap_or_default()
            .into_iter()
            .map(|v| (v.name, v.value))
            .collect();
        let mut hook_env = env.clone();
        for (name, value) in [
            ("INST_NAME", instance.name.clone()),
            ("INST_ID", instance.id.clone()),
            ("INST_DIR", game_dir.display().to_string()),
            ("INST_JAVA", installed.java.display().to_string()),
        ] {
            hook_env.push((name.into(), value));
        }
        let launch = LaunchOptions {
            session: Session {
                name: player.name,
                uuid: player.id,
                access_token: player.access_token,
                // Only used for telemetry. The game accepts them empty.
                xuid: String::new(),
                client_id: String::new(),
            },
            game_dir: game_dir.clone(),
            run_dir: run_dir.clone(),
            memory_mb: options.memory_mb,
            jvm_args: options.jvm_args.as_deref().map(split_command).transpose()?,
            env,
            resolution: options.resolution.map(|r| (r.width, r.height)),
            fullscreen: options.fullscreen.unwrap_or(false),
            wrapper: split_command(&hooks.wrapper)?,
            quick_play: target,
        };
        let rosetta = installed.rosetta;
        let (game, run) = (game_dir.clone(), run_dir.clone());
        let command = blocking(move || {
            installed.prepare(&game, &run)?;
            LaunchCommand::build(&installed, &launch)
        })
        .await?;
        self.share_into(instance).await;
        self.share_lists_into(instance).await;
        run_hook(&split_command(&hooks.before)?, &game_dir, &hook_env, stop).await?;
        self.remember_options(instance).await;
        if stop.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        Ok(Game {
            id: instance.id.clone(),
            command,
            output: run_dir.join("game.log"),
            offline: player.offline,
            rosetta,
            after: split_command(&hooks.after)?,
            env: hook_env,
        })
    }

    /// Starts the game and waits until it closes.
    pub(crate) async fn follow(
        &self,
        game: Game,
        stop: &CancellationToken,
    ) -> Result<(), AppError> {
        let since = now();
        let dir = game.command.game_dir.clone();
        let mut process = GameProcess::start(&game.command, game.output)?;
        let pid = process.pid();
        // From here on the game is open, so a database error must not lose sight of it.
        if let Err(error) = self.store.started(&game.id, since, pid.and_then(identify)) {
            tracing::error!(%error, "the start of the game was not saved");
        }
        self.set_activity(
            &game.id,
            Activity::Running {
                since,
                offline: game.offline,
                rosetta: game.rosetta,
            },
        );
        let _ = self.announce(&game.id);

        let mut stopped = false;
        let exit = tokio::select! {
            exit = process.wait() => exit?,
            () = stop.cancelled() => {
                stopped = true;
                if let Some(pid) = pid {
                    blocking(move || { kill_tree(pid); Ok(()) }).await?;
                }
                process.kill().await?;
                process.wait().await?
            }
        };
        let crash = (!stopped && exit.code != Some(0))
            .then(|| self.explain(&game.id, since, exit.code))
            .flatten();
        self.store
            .ended(&game.id, exit.played.as_secs(), crash.as_ref())?;
        self.share_from(&game.id).await;
        self.share_lists_from(&game.id).await;
        self.remember_servers(&game.id, now()).await;
        // Stopping the game does not stop what comes after it.
        let never = CancellationToken::new();
        let after = run_hook(&game.after, &dir, &game.env, &never);
        tokio::time::timeout(AFTER_HOOK, after)
            .await
            .map_err(|_| AppError::Hook("it did not end in time".into()))?
    }

    /// Finds the games that were left open the last time. Call it once, after opening.
    ///
    /// # Errors
    /// Database errors.
    pub fn resume(self: &Arc<Self>) -> Result<(), AppError> {
        for (id, process) in self.store.processes()? {
            if identify(process.pid) == Some(process) {
                let running = Activity::Running {
                    since: process.started,
                    offline: false,
                    rosetta: false,
                };
                let stop = self.reserve(&id, Some(running))?;
                self.announce(&id)?;
                let this = Arc::clone(self);
                tokio::spawn(async move { this.follow_again(&id, process, stop).await });
            } else {
                // The last thing it wrote tells when it closed.
                let output = self.dirs.run(&id)?.join("game.log");
                let end = std::fs::metadata(output)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(process.started, |d| d.as_secs());
                self.store
                    .ended(&id, end.saturating_sub(process.started), None)?;
            }
        }
        Ok(())
    }

    async fn follow_again(&self, id: &str, process: Process, stop: CancellationToken) {
        let (sender, closed) = tokio::sync::oneshot::channel();
        // Not a thread of tokio: it would keep the launcher from closing.
        std::thread::spawn(move || {
            let system = system(process.pid);
            let pid = Pid::from_u32(process.pid);
            if let Some(found) = system.as_ref().and_then(|s| s.process(pid)) {
                found.wait();
            }
            let _ = sender.send(());
        });
        let reserved = Reserved(self, id.into());
        tokio::select! {
            _ = closed => {}
            () = stop.cancelled() => {
                let _ = blocking(move || { kill_tree(process.pid); Ok(()) }).await;
            }
        }
        let played = now().saturating_sub(process.started);
        self.share_from(id).await;
        self.share_lists_from(id).await;
        self.remember_servers(id, now()).await;
        drop(reserved);
        let ended = self.store.ended(id, played, None);
        self.end(id, ended);
    }
}

fn system(pid: u32) -> Option<System> {
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
        true,
        ProcessRefreshKind::nothing(),
    );
    Some(system)
}

fn identify(pid: u32) -> Option<Process> {
    let started = system(pid)?.process(Pid::from_u32(pid))?.start_time();
    Some(Process { pid, started })
}

/// Ends a process and those it started: with a wrapper, Java is one of them.
fn kill_tree(pid: u32) {
    let root = Pid::from_u32(pid);
    let Ok(mut system) = System::new() else {
        return;
    };
    let mut family = HashSet::from([root]);
    let mut oldest = None;
    // Again until there is nobody left: a process can start another while it is being ended.
    for _ in 0..20 {
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let oldest = *oldest.get_or_insert_with(|| {
            system
                .process(root)
                .map_or(u64::MAX, sysinfo::Process::start_time)
        });
        while let Some(child) = system.processes().iter().find_map(|(id, process)| {
            let is_child = !family.contains(id)
                && process.parent().is_some_and(|p| family.contains(&p))
                // Windows reuses the numbers of processes that ended: an older process is not a
                // child.
                && process.start_time() >= oldest;
            is_child.then_some(*id)
        }) {
            family.insert(child);
        }
        let alive: Vec<_> = family.iter().filter_map(|id| system.process(*id)).collect();
        if alive.is_empty() {
            return;
        }
        for process in &alive {
            process.kill();
        }
        // They keep their files open until they really end. The first one may be our child, and
        // then its result belongs to whoever started it.
        for process in alive.iter().filter(|p| p.pid() != root) {
            process.wait();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
