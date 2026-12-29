//! Running game processes.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use basalt_core::error::AppError;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
};
use tokio_util::sync::CancellationToken;

use crate::{launch::LaunchCommand, native_text::encode};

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

/// Checks that Java accepts the arguments and the mod loader reaches the game, without an account.
///
/// Passes a window size that is not a number. The game must be fully loaded to read it, and then
/// stops before opening.
///
/// # Errors
/// [`AppError::InvalidInput`] for versions before 1.6, which have no such option and would start.
/// [`AppError::Internal`] with the output of Java if anything else happens.
pub async fn check_loads(launch: &LaunchCommand) -> Result<(), AppError> {
    if !launch
        .game
        .iter()
        .any(|arg| arg == "--gameDir" || arg == "--accessToken")
        || !launch.game.iter().any(|arg| arg == "--username")
    {
        return Err(AppError::InvalidInput(
            "this version is too old to be checked without starting it".into(),
        ));
    }
    let mut launch = launch.clone();
    // Recent versions fall back to the default of `width`; `fullscreenWidth` has none.
    for option in ["--width", "--fullscreenWidth"] {
        launch.game.extend([option.into(), CHECK_MARK.into()]);
    }
    let mut command = command(&launch)?;
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    tokio::time::timeout(Duration::from_secs(90), wait_for_refusal(command.spawn()?))
        .await
        .map_err(|_| AppError::Internal("the game did not stop on its own".into()))?
}

/// Stops the game as soon as it refuses the size: `NeoForge` would wait in an error dialog.
async fn wait_for_refusal(mut child: Child) -> Result<(), AppError> {
    let closed = || AppError::Internal("the game has no output".into());
    let mut out = BufReader::new(child.stdout.take().ok_or_else(closed)?).split(b'\n');
    let mut err = BufReader::new(child.stderr.take().ok_or_else(closed)?).split(b'\n');
    let (mut out_open, mut err_open) = (true, true);
    let mut text = String::new();
    while out_open || err_open {
        let line = tokio::select! {
            line = out.next_segment(), if out_open => {
                let line = line?;
                out_open = line.is_some();
                line
            }
            line = err.next_segment(), if err_open => {
                let line = line?;
                err_open = line.is_some();
                line
            }
        };
        let line = String::from_utf8_lossy(&line.unwrap_or_default()).into_owned();
        if line.contains(CHECK_MARK) && line.contains("argument") && line.contains("idth") {
            child.kill().await?;
            return Ok(());
        }
        text.push_str(&line);
        text.push('\n');
    }
    let status = child.wait().await?;
    Err(AppError::Internal(format!(
        "unexpected output (exit code {:?}):\n{text}",
        status.code()
    )))
}

const CHECK_MARK: &str = "basalt-check";

/// Runs a Java program that prepares files, such as those in the installer of Forge.
///
/// # Errors
/// [`AppError::Internal`] with the end of its output if it fails, or cancellation.
pub async fn run_tool(
    java: &Path,
    args: &[String],
    dir: &Path,
    cancel: &CancellationToken,
) -> Result<(), AppError> {
    for arg in args {
        encode(arg)?;
    }
    let mut command = Command::new(java);
    command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    clean_environment(&mut command, &[]);
    hide_console(&mut command);
    let output = tokio::select! {
        () = cancel.cancelled() => return Err(AppError::Cancelled),
        output = command.output() => output?,
    };
    if output.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let lines: Vec<&str> = text.lines().collect();
    Err(AppError::Internal(format!(
        "an installation step failed (exit code {:?}):\n{}",
        output.status.code(),
        lines[lines.len().saturating_sub(30)..].join("\n")
    )))
}

/// Splits a command written by the user into program and arguments. Double quotes keep spaces.
///
/// There is no shell: nothing else has a special meaning, not even `\`, common in Windows paths.
///
/// # Errors
/// [`AppError::InvalidInput`] if a quote is not closed.
pub fn split_command(text: &str) -> Result<Vec<String>, AppError> {
    let mut parts = Vec::new();
    let mut part: Option<String> = None;
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                part.get_or_insert_default();
            }
            c if c.is_whitespace() && !quoted => parts.extend(part.take()),
            c => part.get_or_insert_default().push(c),
        }
    }
    if quoted {
        return Err(AppError::InvalidInput(format!("unclosed quote: {text}")));
    }
    parts.extend(part);
    Ok(parts)
}

/// Runs a command of the user before or after the game and waits for it.
///
/// # Errors
/// [`AppError::Hook`] if it cannot start or reports a failure, or cancellation.
pub async fn run_hook(
    command: &[String],
    dir: &Path,
    env: &[(String, String)],
    cancel: &CancellationToken,
) -> Result<(), AppError> {
    let Some((program, args)) = command.split_first() else {
        return Ok(());
    };
    let failed = |why: String| AppError::Hook(format!("{program}: {why}"));
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(dir)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    hide_console(&mut command);
    let status = tokio::select! {
        () = cancel.cancelled() => return Err(AppError::Cancelled),
        status = command.status() => status.map_err(|e| failed(e.to_string()))?,
    };
    if status.success() {
        return Ok(());
    }
    Err(failed(format!("exit code {:?}", status.code())))
}

/// Removes settings of other Java programs that would change or break this one.
fn clean_environment(command: &mut Command, keep: &[(String, String)]) {
    for name in ["JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"] {
        if !keep.iter().any(|(key, _)| key == name) {
            command.env_remove(name);
        }
    }
}

fn command(launch: &LaunchCommand) -> Result<Command, AppError> {
    fs::create_dir_all(&launch.game_dir)?;
    launch.write_argfile()?;
    let mut command = match launch.wrapper.split_first() {
        Some((program, args)) => {
            let mut command = Command::new(program);
            command.args(args).arg(&launch.java);
            command
        }
        None => Command::new(&launch.java),
    };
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
    clean_environment(&mut command, &launch.env);
    hide_console(&mut command);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shell stands in for Java, so these tests need no downloads.
    fn shell(script: &str, dir: &Path) -> LaunchCommand {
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

    #[test]
    fn splits_commands_without_a_shell() {
        let split = |text| split_command(text).unwrap();
        assert_eq!(
            split(r#"  "C:\My Tools\a.exe" -x  "" b"c d" "#),
            [r"C:\My Tools\a.exe", "-x", "", "bc d"]
        );
        assert_eq!(split("a; b $HOME & c"), ["a;", "b", "$HOME", "&", "c"]);
        assert!(split("  ").is_empty());
        assert!(split_command("\"a").is_err());
    }

    #[tokio::test]
    async fn the_wrapper_starts_java() {
        let dir = tempfile::tempdir().unwrap();
        let mut launch = shell("unused", dir.path());
        // The wrapper prints the command it was given instead of running it.
        launch.wrapper = if cfg!(windows) {
            vec!["cmd.exe".into(), "/c".into(), "echo".into()]
        } else {
            vec!["echo".into()]
        };
        let log = dir.path().join("log");
        let mut game = GameProcess::start(&launch, log.clone()).unwrap();
        game.wait().await.unwrap();
        let text = fs::read_to_string(log).unwrap();
        assert!(text.contains(&launch.java.display().to_string()) && text.contains("unused"));
    }

    #[tokio::test]
    async fn a_failed_hook_is_reported() {
        let run = async |code: &str| {
            let command = if cfg!(windows) {
                ["cmd.exe", "/c", "exit", code].map(String::from).to_vec()
            } else {
                ["sh", "-c", &format!("exit {code}")]
                    .map(String::from)
                    .to_vec()
            };
            run_hook(&command, Path::new("."), &[], &CancellationToken::new()).await
        };
        run("0").await.unwrap();
        assert!(matches!(run("3").await, Err(AppError::Hook(_))));
    }

    #[tokio::test]
    async fn versions_that_start_without_an_account_are_not_checked() {
        let launch = shell("exit 0", Path::new("."));
        let result = check_loads(&launch).await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
    }

    #[tokio::test]
    async fn the_check_does_not_wait_for_an_error_dialog() {
        let dir = tempfile::tempdir().unwrap();
        let started = Instant::now();
        // The pause stands in for the dialog.
        let pause = if cfg!(windows) {
            "ping -n 30 127.0.0.1 >nul"
        } else {
            "exec sleep 30 >/dev/null 2>&1"
        };
        let message = "Cannot parse argument basalt-check of option fullscreenWidth";
        let separator = if cfg!(windows) { "&" } else { ";" };
        let launch = shell(&format!("echo {message}{separator} {pause}"), dir.path());
        let mut command = command(&launch).unwrap();
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        wait_for_refusal(command.spawn().unwrap()).await.unwrap();
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[tokio::test]
    async fn the_check_reports_any_other_ending() {
        let dir = tempfile::tempdir().unwrap();
        let mut command = command(&shell("echo broken&& exit 3", dir.path())).unwrap();
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let error = wait_for_refusal(command.spawn().unwrap())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("broken") || format!("{error:?}").contains("broken"));
    }
}
