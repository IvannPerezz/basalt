//! Builds the command that starts the game.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use basalt_core::{error::AppError, identity, secret::Secret};
use uuid::Uuid;

use crate::{
    install::Installed,
    native_text::encode,
    rules::{self, Features, Os, Platform},
    version::{Argument, OneOrMany},
};

const PATH_SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };
/// Flags of Mojang that decide the memory; they give way when the user picks an amount.
const MEMORY_FLAGS: [&str; 2] = ["-XX:MaxRAMPercentage", "-XX:ErgoHeapSizeLimit"];

/// Player identity passed to the game.
#[derive(Debug, Clone)]
pub struct Session {
    pub name: String,
    pub uuid: Uuid,
    pub access_token: Secret,
    pub xuid: String,
    pub client_id: String,
}

#[derive(Debug, Clone)]
pub enum QuickPlay {
    /// Folder name of the world.
    World(String),
    Server {
        host: String,
        port: Option<u16>,
    },
}

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub session: Session,
    /// Working directory of the game.
    pub game_dir: PathBuf,
    /// Folder for generated files, see [`DataDirs::run`](basalt_core::paths::DataDirs::run).
    pub run_dir: PathBuf,
    pub memory_mb: Option<u32>,
    /// `None` uses the tuning flags recommended by Mojang.
    pub jvm_args: Option<Vec<String>>,
    pub env: Vec<(String, String)>,
    pub resolution: Option<(u32, u32)>,
    pub fullscreen: bool,
    /// Program, and its arguments, that starts Java. Empty to start it directly.
    pub wrapper: Vec<String>,
    pub quick_play: Option<QuickPlay>,
}

/// Everything needed to start the process. Arguments are kept apart: never join them in a string
/// for a shell.
#[derive(Debug, Clone)]
pub struct LaunchCommand {
    pub java: PathBuf,
    /// JVM arguments and main class.
    pub jvm: Vec<String>,
    pub game: Vec<String>,
    pub env: Vec<(String, String)>,
    pub wrapper: Vec<String>,
    pub game_dir: PathBuf,
    /// Java 9+ reads `jvm` from this file, which avoids the length limit of Windows.
    pub argfile: Option<PathBuf>,
    secret: Secret,
}

impl LaunchCommand {
    /// # Errors
    /// Fails if the version lacks a main class or a feature that was asked for, or if Java could
    /// not read one of the arguments.
    pub fn build(installed: &Installed, options: &LaunchOptions) -> Result<Self, AppError> {
        let version = &installed.version;
        let platform = &installed.platform;
        let main_class = version
            .main_class
            .clone()
            .ok_or_else(|| AppError::InvalidData(format!("{} has no main class", version.id)))?;
        let modern_quick_play = version.arguments.as_ref().is_some_and(|a| {
            a.game.iter().any(|arg| {
                matches!(arg, Argument::Conditional { value, .. }
                    if value.iter().any(|v| v.starts_with("--quickPlay")))
            })
        });
        let features = Features {
            custom_resolution: options.resolution.is_some(),
            quick_play_singleplayer: matches!(options.quick_play, Some(QuickPlay::World(_))),
            quick_play_multiplayer: matches!(options.quick_play, Some(QuickPlay::Server { .. })),
        };

        let classpath = installed
            .classpath
            .iter()
            .map(|p| text(p))
            .collect::<Result<Vec<_>, _>>()?
            .join(PATH_SEPARATOR);
        let values = placeholders(installed, options, &classpath)?;
        let fill = |arg: &str| substitute(arg, &values);
        // Forge uses this name to tell the game JAR apart from the libraries.
        let mut jvm_values = values.clone();
        if let Some(name) = installed.classpath.last().and_then(|p| p.file_stem()) {
            jvm_values.insert("version_name", name.to_string_lossy().into_owned());
        }
        let fill_jvm = |arg: &str| substitute(arg, &jvm_values);

        let mut env = options.env.clone();
        let modern_java = installed.java_major >= 9;
        let mut jvm = Vec::new();
        if let Some(memory) = options.memory_mb {
            jvm.push(format!("-Xmx{memory}M"));
        }
        match (&options.jvm_args, &version.arguments) {
            (Some(own), _) => jvm.extend(own.iter().cloned()),
            (None, Some(arguments)) => jvm.extend(
                resolve(&arguments.default_user_jvm, platform, features)
                    .filter(|flag| {
                        options.memory_mb.is_none()
                            || !MEMORY_FLAGS.iter().any(|f| flag.starts_with(f))
                    })
                    .map(fill_jvm),
            ),
            (None, None) => {}
        }
        match &version.arguments {
            Some(arguments) if !arguments.jvm.is_empty() => {
                jvm.extend(resolve(&arguments.jvm, platform, features).map(fill_jvm));
            }
            _ => jvm.extend(legacy_jvm_args(platform).iter().map(|a| fill_jvm(a))),
        }
        if !modern_java {
            // Java 8 has no argument files. The environment has room for the class path.
            if let Some(at) = jvm.iter().position(|a| a == "-cp") {
                jvm.drain(at..(at + 2).min(jvm.len()));
            }
            env.push(("CLASSPATH".into(), classpath));
        }
        if let (Some(logging), Some(config)) = (
            version.logging.as_ref().and_then(|l| l.client.as_ref()),
            &installed.log_config,
        ) {
            jvm.push(logging.argument.replace("${path}", &text(config)?));
        }
        jvm.push(main_class);

        let mut game: Vec<String> = Vec::new();
        if let Some(line) = &version.minecraft_arguments {
            game.extend(line.split_whitespace().map(fill));
            if let Some((width, height)) = options.resolution {
                game.extend(["--width".into(), width.to_string()]);
                game.extend(["--height".into(), height.to_string()]);
            }
        }
        if let Some(arguments) = &version.arguments {
            game.extend(resolve(&arguments.game, platform, features).map(fill));
        }
        // Versions before 1.6 have no options: they take anything as the name of the player.
        if options.fullscreen && game.iter().any(|arg| arg == "--gameDir") {
            game.push("--fullscreen".into());
        }
        if !modern_quick_play {
            match &options.quick_play {
                Some(QuickPlay::Server { host, port }) => {
                    game.extend(["--server".into(), host.clone()]);
                    game.extend(["--port".into(), port.unwrap_or(25565).to_string()]);
                }
                Some(QuickPlay::World(_)) => {
                    return Err(AppError::InvalidInput(format!(
                        "{} cannot open a world directly",
                        version.id
                    )));
                }
                None => {}
            }
        }

        for arg in jvm.iter().chain(&game) {
            encode(arg)?;
        }
        Ok(Self {
            java: installed.java.clone(),
            jvm,
            game,
            env,
            wrapper: options.wrapper.clone(),
            game_dir: options.game_dir.clone(),
            argfile: modern_java.then(|| options.run_dir.join("java.args")),
            secret: options.session.access_token.clone(),
        })
    }

    /// Any program instead of the game, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn raw(program: &str, args: Vec<String>, dir: &Path) -> Self {
        Self {
            java: program.into(),
            jvm: args,
            game: Vec::new(),
            env: Vec::new(),
            wrapper: Vec::new(),
            game_dir: dir.into(),
            argfile: None,
            secret: Secret::new(""),
        }
    }

    /// Writes the argument file. It never contains the access token, only JVM arguments.
    pub(crate) fn write_argfile(&self) -> Result<(), AppError> {
        let Some(path) = &self.argfile else {
            return Ok(());
        };
        let mut content = Vec::new();
        for arg in &self.jvm {
            content.extend(encode(&quote(arg))?);
            content.push(b'\n');
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
        Ok(())
    }

    /// Readable form for logs, one argument per line, with the access token hidden.
    #[must_use]
    pub fn redacted(&self) -> String {
        let mut out = self.java.display().to_string();
        for arg in self.jvm.iter().chain(&self.game) {
            let _ = write!(out, "\n  {arg}");
        }
        for (key, value) in &self.env {
            let _ = write!(out, "\n  [env] {key}={value}");
        }
        match self.secret.expose() {
            "" => out,
            secret => out.replace(secret, "<redacted>"),
        }
    }
}

/// Quotes one argument for a Java argument file.
fn quote(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    for c in arg.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn text(path: &Path) -> Result<String, AppError> {
    path.to_str()
        .map(Into::into)
        .ok_or_else(|| AppError::InvalidInput(format!("path is not valid text: {path:?}")))
}

fn resolve<'a>(
    arguments: &'a [Argument],
    platform: &'a Platform,
    features: Features,
) -> impl Iterator<Item = &'a str> {
    arguments.iter().flat_map(move |arg| match arg {
        Argument::Plain(value) => vec![value.as_str()],
        Argument::Conditional { rules, value } if rules::allowed(rules, platform, features) => {
            value.iter().collect()
        }
        Argument::Conditional { .. } => Vec::new(),
    })
}

impl OneOrMany {
    fn iter(&self) -> impl Iterator<Item = &str> {
        match self {
            Self::One(value) => std::slice::from_ref(value),
            Self::Many(values) => values,
        }
        .iter()
        .map(String::as_str)
    }
}

/// JVM arguments for versions whose JSON does not list them (up to 1.12.2).
fn legacy_jvm_args(platform: &Platform) -> &'static [&'static str] {
    const COMMON: [&str; 5] = [
        "-Djava.library.path=${natives_directory}",
        "-Dminecraft.launcher.brand=${launcher_name}",
        "-Dminecraft.launcher.version=${launcher_version}",
        "-cp",
        "${classpath}",
    ];
    // The name makes Intel drivers apply their fixes for the game.
    const WINDOWS: [&str; 6] = [
        "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump",
        COMMON[0],
        COMMON[1],
        COMMON[2],
        COMMON[3],
        COMMON[4],
    ];
    if platform.os == Os::Windows {
        &WINDOWS
    } else {
        &COMMON
    }
}

fn placeholders(
    installed: &Installed,
    options: &LaunchOptions,
    classpath: &str,
) -> Result<HashMap<&'static str, String>, AppError> {
    let session = &options.session;
    let token = session.access_token.expose().to_owned();
    let uuid = session.uuid.simple().to_string();
    let version = &installed.version;
    let index = version.asset_index.as_ref().map(|i| i.id.clone());
    let mut values = HashMap::from([
        ("auth_player_name", session.name.clone()),
        ("auth_session", format!("token:{token}:{uuid}")),
        ("auth_access_token", token),
        ("auth_uuid", uuid),
        ("auth_xuid", session.xuid.clone()),
        ("clientid", session.client_id.clone()),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("version_name", version.id.clone()),
        ("version_type", version.kind.clone().unwrap_or_default()),
        ("game_directory", text(&options.game_dir)?),
        ("assets_root", text(&installed.assets_root)?),
        (
            "game_assets",
            text(&installed.named_assets(&options.game_dir))?,
        ),
        ("assets_index_name", index.unwrap_or_default()),
        ("natives_directory", text(&options.run_dir.join("natives"))?),
        ("library_directory", text(&installed.libraries_root)?),
        ("classpath_separator", PATH_SEPARATOR.into()),
        ("classpath", classpath.into()),
        ("launcher_name", identity::NAME.into()),
        ("launcher_version", identity::VERSION.into()),
        (
            "quickPlayPath",
            text(&options.run_dir.join("quickplay.json"))?,
        ),
    ]);
    if let Some((width, height)) = options.resolution {
        values.insert("resolution_width", width.to_string());
        values.insert("resolution_height", height.to_string());
    }
    match &options.quick_play {
        Some(QuickPlay::World(name)) => {
            values.insert("quickPlaySingleplayer", name.clone());
        }
        Some(QuickPlay::Server { host, port }) => {
            let address = port.map_or_else(|| host.clone(), |port| format!("{host}:{port}"));
            values.insert("quickPlayMultiplayer", address);
        }
        None => {}
    }
    Ok(values)
}

/// Replaces `${name}` in one pass, so values that contain `${` are left alone.
fn substitute(template: &str, values: &HashMap<&str, String>) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("${") {
        out.push_str(before);
        let known = after
            .split_once('}')
            .and_then(|(name, tail)| Some((values.get(name)?, tail)));
        if let Some((value, tail)) = known {
            out.push_str(value);
            rest = tail;
        } else {
            tracing::warn!(template, "unknown placeholder");
            out.push_str("${");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        rules::{Arch, tests::platform},
        version::VersionJson,
    };

    const TOKEN: &str = "secret-token";

    fn installed(json: &str, java_major: u32) -> Installed {
        let version: VersionJson = serde_json::from_str(json).unwrap();
        Installed {
            version,
            platform: platform(Os::Windows, Arch::X64, "10.0.26200"),
            java: "java".into(),
            java_major,
            classpath: vec!["libs/a.jar".into(), "libs/client.jar".into()],
            natives: Vec::new(),
            assets_root: "assets".into(),
            libraries_root: "libs".into(),
            log_config: Some("log.xml".into()),
            asset_index: None,
            rosetta: false,
            summary: basalt_net::Summary::default(),
        }
    }

    fn options() -> LaunchOptions {
        LaunchOptions {
            session: Session {
                name: "Player".into(),
                uuid: Uuid::nil(),
                access_token: Secret::new(TOKEN),
                xuid: "1".into(),
                client_id: "2".into(),
            },
            game_dir: "game dir".into(),
            run_dir: "run".into(),
            memory_mb: None,
            jvm_args: None,
            env: Vec::new(),
            resolution: None,
            fullscreen: false,
            wrapper: Vec::new(),
            quick_play: None,
        }
    }

    const V1_8: &str = include_str!("../../../fixtures/mojang/1.8.9.json");
    const V1_20: &str = include_str!("../../../fixtures/mojang/1.20.1.json");
    const V26: &str = include_str!("../../../fixtures/mojang/26.4.1.json");

    fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).map(String::as_str)
    }

    #[test]
    fn fills_every_placeholder_of_the_real_versions() {
        for (json, java) in [(V1_8, 8), (V1_20, 17), (V26, 25)] {
            let mut o = options();
            o.resolution = Some((800, 600));
            let c = LaunchCommand::build(&installed(json, java), &o).unwrap();
            assert!(
                c.jvm.iter().chain(&c.game).all(|a| !a.contains("${")),
                "{c:?}"
            );
            assert_eq!(after(&c.game, "--accessToken"), Some(TOKEN));
            assert_eq!(after(&c.game, "--gameDir"), Some("game dir"));
            assert_eq!(after(&c.game, "--width"), Some("800"));
            assert_eq!(c.jvm.last().unwrap(), "net.minecraft.client.main.Main");
            assert!(
                c.jvm
                    .iter()
                    .any(|a| a.starts_with("-Dlog4j.configurationFile="))
            );
            assert!(!c.game.contains(&"--demo".to_owned()));
        }
    }

    #[test]
    fn java_8_gets_the_classpath_from_the_environment() {
        let classpath = ["libs/a.jar", "libs/client.jar"].join(PATH_SEPARATOR);
        let old = LaunchCommand::build(&installed(V1_8, 8), &options()).unwrap();
        assert!(old.argfile.is_none() && !old.jvm.contains(&"-cp".to_owned()));
        assert_eq!(old.env, [("CLASSPATH".to_owned(), classpath.clone())]);

        let new = LaunchCommand::build(&installed(V26, 25), &options()).unwrap();
        assert!(new.argfile.is_some() && new.env.is_empty());
        assert_eq!(after(&new.jvm, "-cp"), Some(classpath.as_str()));
    }

    /// The module path of Forge ignores `${version_name}.jar`, which must be the game.
    #[test]
    fn jvm_arguments_name_the_game_jar_and_not_the_loader() {
        let mut forge = installed(V1_20, 17);
        forge.version.id = "forge-1.20.1-47".into();
        let arg = "-DignoreList=${version_name}.jar";
        let arguments = forge.version.arguments.as_mut().unwrap();
        arguments
            .jvm
            .push(serde_json::from_value(arg.into()).unwrap());
        let c = LaunchCommand::build(&forge, &options()).unwrap();
        assert!(c.jvm.contains(&"-DignoreList=client.jar".to_owned()));
        assert_eq!(after(&c.game, "--version"), Some("forge-1.20.1-47"));
    }

    #[test]
    fn user_memory_replaces_the_memory_flags_of_mojang() {
        let has = |c: &LaunchCommand, flag: &str| c.jvm.iter().any(|a| a.starts_with(flag));
        let mut o = options();
        let c = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert!(has(&c, "-XX:MaxRAMPercentage") && has(&c, "-XX:+UseZGC"));
        assert!(!has(&c, "-XX:+UseG1GC"));

        o.memory_mb = Some(4096);
        let c = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert!(has(&c, "-Xmx4096M") && has(&c, "-XX:+UseZGC"));
        assert!(!has(&c, "-XX:MaxRAMPercentage") && !has(&c, "-XX:ErgoHeapSizeLimit"));

        o.jvm_args = Some(vec!["-XX:+UseG1GC".into()]);
        let c = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert!(has(&c, "-XX:+UseG1GC") && !has(&c, "-XX:+UseZGC"));
    }

    #[test]
    fn quick_play_adapts_to_the_version() {
        let mut o = options();
        o.quick_play = Some(QuickPlay::Server {
            host: "mc.example.com".into(),
            port: Some(25566),
        });
        let new = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert_eq!(
            after(&new.game, "--quickPlayMultiplayer"),
            Some("mc.example.com:25566")
        );
        let old = LaunchCommand::build(&installed(V1_8, 8), &o).unwrap();
        assert_eq!(after(&old.game, "--server"), Some("mc.example.com"));
        assert_eq!(after(&old.game, "--port"), Some("25566"));

        o.quick_play = Some(QuickPlay::World("My world".into()));
        let new = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert_eq!(
            after(&new.game, "--quickPlaySingleplayer"),
            Some("My world")
        );
        assert!(LaunchCommand::build(&installed(V1_8, 8), &o).is_err());
    }

    #[test]
    fn the_token_stays_out_of_logs_and_argument_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut o = options();
        o.run_dir = dir.path().into();
        let c = LaunchCommand::build(&installed(V26, 25), &o).unwrap();
        assert!(!c.redacted().contains(TOKEN));
        c.write_argfile().unwrap();
        let written = fs::read_to_string(dir.path().join("java.args")).unwrap();
        assert!(!written.contains(TOKEN) && written.contains("-Djava.library.path"));
    }

    #[test]
    fn argument_files_escape_special_characters() {
        assert_eq!(quote(r#"C:\a b\"x""#), r#""C:\\a b\\\"x\"""#);
        assert_eq!(quote("a\nb"), r#""a\nb""#);
    }

    #[test]
    fn values_are_not_expanded_again() {
        let values = HashMap::from([("a", "${b}".to_owned()), ("b", "x".to_owned())]);
        assert_eq!(substitute("${a}-${b}-${c}", &values), "${b}-x-${c}");
    }
}
