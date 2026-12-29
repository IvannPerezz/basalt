//! Running game processes.

use std::{
    fs::{self, File},
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};

use basalt_core::error::AppError;
use tokio::process::{Child, Command};

use crate::launch::LaunchCommand;

/// Stops Windows from opening a console window for `java.exe`.
pub(crate) fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// A game started by the launcher. Dropping it does not stop the game.
#[derive(Debug)]
pub struct GameProcess {
    child: Child,
    started: Instant,
    /// File that receives everything the game prints.
    pub output: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    /// `None` if a signal ended the process.
    pub code: Option<i32>,
    pub played: Duration,
}

impl GameProcess {
    /// Starts the game.
    ///
    /// The output goes to a file instead of a pipe: a pipe would break when the launcher closes
    /// and the game has to outlive it.
    ///
    /// # Errors
    /// I/O errors, for example if Java is missing.
    pub fn start(launch: &LaunchCommand, output: PathBuf) -> Result<Self, AppError> {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let log = File::create(&output)?;
        let mut command = command(launch)?;
        command.stdout(log.try_clone()?).stderr(log);
        // Its own group: Ctrl+C in the terminal of the launcher does not reach the game.
        #[cfg(unix)]
        command.process_group(0);
        Ok(Self {
            child: command.spawn()?,
            started: Instant::now(),
            output,
        })
    }

    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    /// Waits until the game closes.
    ///
    /// # Errors
    /// I/O errors of the operating system.
    pub async fn wait(&mut self) -> Result<Exit, AppError> {
        let status = self.child.wait().await?;
        Ok(Exit {
            code: status.code(),
            played: self.started.elapsed(),
        })
    }

    /// Ends the game without giving it time to save.
    ///
    /// # Errors
    /// I/O errors of the operating system.
    pub async fn kill(&mut self) -> Result<(), AppError> {
        Ok(self.child.kill().await?)
    }
}

/// Checks that Java accepts the arguments and can load the game, without an account.
///
/// Runs the main class with no game arguments. It must load all its libraries to parse them and
/// then stops because the required ones are missing.
///
/// # Errors
/// [`AppError::InvalidInput`] for versions before 1.6: they need no account data, so they would
/// start for real. [`AppError::Internal`] with the output of Java if anything else happens.
pub async fn check_loads(launch: &LaunchCommand) -> Result<(), AppError> {
    if !launch.game.iter().any(|arg| arg == "--accessToken") {
        return Err(AppError::InvalidInput(
            "this version is too old to be checked without starting it".into(),
        ));
    }
    let mut launch = launch.clone();
    launch.game.clear();
    let mut command = command(&launch)?;
    command.kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(60), command.output())
        .await
        .map_err(|_| AppError::Internal("the game did not stop on its own".into()))??;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    if text.contains("Missing required option") && text.contains("accessToken") {
        return Ok(());
    }
    Err(AppError::Internal(format!(
        "unexpected output (exit code {:?}):\n{text}",
        output.status.code()
    )))
}

fn command(launch: &LaunchCommand) -> Result<Command, AppError> {
    fs::create_dir_all(&launch.game_dir)?;
    launch.write_argfile()?;
    let mut command = Command::new(&launch.java);
    match &launch.argfile {
        Some(path) => {
            let mut arg = std::ffi::OsString::from("@");
            arg.push(path);
            command.arg(arg);
        }
        None => {
            command.args(&launch.jvm);
        }
    }
    command
        .args(&launch.game)
        .envs(launch.env.iter().map(|(k, v)| (k, v)))
        .current_dir(&launch.game_dir)
        .stdin(Stdio::null());
    // Settings of other Java programs that would change or break the game.
    for name in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"] {
        if !launch.env.iter().any(|(key, _)| key == name) {
            command.env_remove(name);
        }
    }
    hide_console(&mut command);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shell stands in for Java, so these tests need no downloads.
    fn shell(script: &str, dir: &std::path::Path) -> LaunchCommand {
        let (program, flag) = if cfg!(windows) {
            ("cmd.exe", "/c")
        } else {
            ("sh", "-c")
        };
        LaunchCommand::for_tests(program, vec![flag.into(), script.into()], dir)
    }

    #[tokio::test]
    async fn reports_the_exit_code_and_stores_the_output() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("logs/game.log");
        let launch = shell("echo hello&& exit 3", dir.path());
        let mut game = GameProcess::start(&launch, log.clone()).unwrap();
        assert_eq!(game.wait().await.unwrap().code, Some(3));
        assert_eq!(fs::read_to_string(log).unwrap().trim(), "hello");
    }

    #[tokio::test]
    async fn kill_stops_a_running_game() {
        let dir = tempfile::tempdir().unwrap();
        // No shell in between: killing a shell would leave its child running.
        let (program, args) = if cfg!(windows) {
            ("ping", vec!["-n", "60", "127.0.0.1"])
        } else {
            ("sleep", vec!["60"])
        };
        let args = args.into_iter().map(Into::into).collect();
        let launch = LaunchCommand::for_tests(program, args, dir.path());
        let mut game = GameProcess::start(&launch, dir.path().join("log")).unwrap();
        assert!(game.pid().is_some());
        game.kill().await.unwrap();
        let exit = game.wait().await.unwrap();
        assert_ne!(exit.code, Some(0));
        assert!(exit.played < Duration::from_secs(30));
    }

    #[tokio::test]
    async fn the_game_outlives_its_handle() {
        let dir = tempfile::tempdir().unwrap();
        let script = if cfg!(windows) {
            "ping -n 2 127.0.0.1 >nul& echo done"
        } else {
            "sleep 1; echo done"
        };
        let log = dir.path().join("log");
        drop(GameProcess::start(&shell(script, dir.path()), log.clone()).unwrap());
        for _ in 0..100 {
            if fs::read_to_string(&log).unwrap().contains("done") {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the process stopped with its handle");
    }

    #[tokio::test]
    async fn versions_that_start_without_an_account_are_not_checked() {
        let launch = shell("exit 0", std::path::Path::new("."));
        let result = check_loads(&launch).await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
    }
}
