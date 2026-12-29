//! Shortcuts on the desktop that open an instance, one of its worlds or a server.
//!
//! They call the app with arguments, not with a link: pages can open links, and those never start a
//! game.

use std::{
    fs,
    path::{Path, PathBuf},
};

use basalt_core::error::AppError;

use crate::{Launcher, PlayTarget, blocking};

const PLAY: &str = "--play";
const WORLD: &str = "--world";
const SERVER: &str = "--server";

#[cfg(windows)]
const ENDING: &str = "lnk";
#[cfg(target_os = "macos")]
const ENDING: &str = "app";
#[cfg(all(unix, not(target_os = "macos")))]
const ENDING: &str = "desktop";

struct Shortcut {
    name: String,
    program: PathBuf,
    arguments: Vec<String>,
    icon: Option<PathBuf>,
}

fn arguments(id: &str, target: Option<PlayTarget>) -> Vec<String> {
    let mut all = vec![PLAY.into(), id.into()];
    match target {
        Some(PlayTarget::World { folder }) => all.extend([WORLD.into(), folder]),
        Some(PlayTarget::Server { address }) => all.extend([SERVER.into(), address]),
        None => {}
    }
    all
}

/// The instance and the place that a shortcut opens. Any other form of the arguments is refused, so
/// a link that manages to add some is not a shortcut.
#[must_use]
pub fn read_shortcut(arguments: &[String]) -> Option<(String, Option<PlayTarget>)> {
    let all: Vec<_> = arguments.iter().map(String::as_str).collect();
    let (id, target) = match all[..] {
        [PLAY, id] => (id, None),
        [PLAY, id, WORLD, folder] => {
            let folder = folder.into();
            (id, Some(PlayTarget::World { folder }))
        }
        [PLAY, id, SERVER, address] => {
            let address = address.into();
            (id, Some(PlayTarget::Server { address }))
        }
        _ => return None,
    };
    Some((id.into(), target))
}

/// Name for a file, without what some system does not accept.
fn file_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let plain = plain.trim_matches([' ', '.']);
    let safe = basalt_core::paths::safe_join(Path::new("."), plain).is_ok();
    if safe { plain } else { "Minecraft" }.into()
}

fn free_place(folder: &Path, name: &str) -> Result<PathBuf, AppError> {
    let name = file_name(name);
    (1..1000)
        .map(|number| match number {
            1 => folder.join(format!("{name}.{ENDING}")),
            _ => folder.join(format!("{name} ({number}).{ENDING}")),
        })
        .find(|path| fs::symlink_metadata(path).is_err())
        .ok_or(AppError::Conflict(name.clone()))
}

/// An icon file of Windows with one PNG inside.
#[cfg(any(windows, test))]
fn ico(png: &[u8]) -> Result<Vec<u8>, AppError> {
    let bad = || AppError::InvalidData("icon".into());
    let reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .map_err(|_| bad())?;
    // 256 is written as 0.
    let side = |pixels: u32| u8::try_from(pixels).unwrap_or(0);
    let (width, height) = (side(reader.info().width), side(reader.info().height));
    let length = u32::try_from(png.len()).map_err(|_| bad())?;
    let mut out = vec![0, 0, 1, 0, 1, 0, width, height, 0, 0, 1, 0, 32, 0];
    out.extend(length.to_le_bytes());
    out.extend(22_u32.to_le_bytes());
    out.extend(png);
    Ok(out)
}

/// Arguments for a Windows program. They have no quotes: neither names of files nor addresses can.
#[cfg(any(windows, test))]
fn command_line(arguments: &[String]) -> Result<String, AppError> {
    let mut quoted = Vec::new();
    for one in arguments {
        if one.contains('"') || one.ends_with('\\') {
            return Err(AppError::InvalidInput(format!("argument {one:?}")));
        }
        quoted.push(format!("\"{one}\""));
    }
    Ok(quoted.join(" "))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn write(file: &Path, shortcut: &Shortcut) -> Result<(), AppError> {
    use windows::{
        Win32::{
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, IPersistFile,
            },
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{HSTRING, Interface, Result as Outcome},
    };

    let line = HSTRING::from(command_line(&shortcut.arguments)?);
    let work = || -> Outcome<()> {
        // SAFETY: COM is ready in this thread, and every text lives until its call returns.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(shortcut.program.as_path()))?;
            link.SetArguments(&line)?;
            link.SetDescription(&HSTRING::from(&shortcut.name))?;
            if let Some(folder) = shortcut.program.parent() {
                link.SetWorkingDirectory(&HSTRING::from(folder))?;
            }
            let icon = shortcut.icon.as_ref().unwrap_or(&shortcut.program);
            link.SetIconLocation(&HSTRING::from(icon.as_path()), 0)?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(file), true)
        }
    };
    // SAFETY: each start that works has its end, in the same thread and after the last use.
    let result = unsafe {
        let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = started.ok().and_then(|()| work());
        if started.is_ok() {
            CoUninitialize();
        }
        result
    };
    result.map_err(|error| AppError::Io(std::io::Error::other(error.message())))
}

#[cfg(unix)]
fn write_program(file: &Path, text: &str) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::write(file, text)?;
    Ok(fs::set_permissions(
        file,
        fs::Permissions::from_mode(0o755),
    )?)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write(file: &Path, shortcut: &Shortcut) -> Result<(), AppError> {
    let mut command = vec![shortcut.program.display().to_string()];
    command.extend(shortcut.arguments.clone());
    let icon = shortcut.icon.as_ref();
    let icon = icon.map_or_else(String::new, |icon| {
        format!("Icon={}\n", plain_value(&icon.display().to_string()))
    });
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={}\n{icon}Categories=Game;\n",
        plain_value(&shortcut.name),
        desktop_command(&command),
    );
    write_program(file, &text)
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn plain_value(text: &str) -> String {
    text.replace('\\', "\\\\").replace(['\n', '\r'], " ")
}

/// `Exec` of a desktop entry: quoted for the command, and then escaped as any other value.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn desktop_command(command: &[String]) -> String {
    let quoted = command.iter().map(|one| {
        let mut text = String::from("\"");
        for c in one.chars() {
            match c {
                '"' | '`' | '$' | '\\' => text.extend(['\\', c]),
                '%' => text.push_str("%%"),
                _ => text.push(c),
            }
        }
        text + "\""
    });
    plain_value(&quoted.collect::<Vec<_>>().join(" "))
}

/// An icon file of macOS with one PNG of 128 px inside, which is the size of our icons.
#[cfg(any(test, target_os = "macos"))]
fn icns(png: &[u8]) -> Result<Vec<u8>, AppError> {
    let length = u32::try_from(png.len() + 16).map_err(|_| AppError::InvalidData("icon".into()))?;
    let mut out = b"icns".to_vec();
    out.extend(length.to_be_bytes());
    out.extend(b"ic07");
    out.extend((length - 8).to_be_bytes());
    out.extend(png);
    Ok(out)
}

/// A small app that only calls ours.
#[cfg(target_os = "macos")]
fn write(file: &Path, shortcut: &Shortcut) -> Result<(), AppError> {
    let inside = file.join("Contents/MacOS");
    fs::create_dir_all(&inside)?;
    let pictures = file.join("Contents/Resources");
    fs::create_dir_all(&pictures)?;
    let picture = pictures.join("icon.icns");
    if let Some(icon) = &shortcut.icon {
        fs::write(picture, icns(&fs::read(icon)?)?)?;
    } else if let Some(contents) = shortcut.program.ancestors().nth(2) {
        // Only the installed app has it.
        let ours = contents.join("Resources/icon.icns");
        if ours.is_file() {
            fs::copy(ours, picture)?;
        }
    }
    fs::write(
        file.join("Contents/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>CFBundleExecutable</key><string>play</string>\
         <key>CFBundleIconFile</key><string>icon</string>\
         <key>CFBundlePackageType</key><string>APPL</string>\
         </dict></plist>\n",
    )?;
    let mut command = vec![shortcut.program.display().to_string()];
    command.extend(shortcut.arguments.clone());
    let script = format!("#!/bin/sh\nexec {}\n", shell_words(&command));
    write_program(&inside.join("play"), &script)
}

#[cfg(any(test, target_os = "macos"))]
fn shell_words(words: &[String]) -> String {
    let quoted = words
        .iter()
        .map(|word| format!("'{}'", word.replace('\'', r"'\''")));
    quoted.collect::<Vec<_>>().join(" ")
}

impl Launcher {
    fn shortcut_icon(&self, id: &str) -> Result<PathBuf, AppError> {
        // The identifier was already checked as a name of a folder.
        self.dirs.instance(id)?;
        let ending = if cfg!(windows) { "ico" } else { "png" };
        Ok(self
            .dirs
            .root()
            .join("icons")
            .join(format!("{id}.{ending}")))
    }

    pub(crate) fn remove_shortcut_icon(&self, id: &str) -> Result<(), AppError> {
        match fs::remove_file(self.shortcut_icon(id)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Leaves a shortcut in `folder` that opens an instance with `program`, which is the app. Returns
    /// the name of the file.
    ///
    /// # Errors
    /// Unknown instance or world, an address that is not valid, or I/O errors.
    pub async fn create_shortcut(
        &self,
        id: &str,
        target: Option<PlayTarget>,
        name: &str,
        program: &Path,
        folder: &Path,
    ) -> Result<String, AppError> {
        let instance = self.store.get(id)?;
        if let Some(target) = &target {
            self.quick_play(id, target.clone())?;
        }
        let place = self.shortcut_icon(id)?;
        let shortcut = Shortcut {
            name: name.into(),
            program: program.into(),
            arguments: arguments(id, target),
            icon: instance.icon.is_some().then(|| place.clone()),
        };
        let folder = folder.to_owned();
        blocking(move || {
            if let Some(png) = instance.icon {
                if let Some(icons) = place.parent() {
                    fs::create_dir_all(icons)?;
                }
                #[cfg(windows)]
                let png = ico(&png)?;
                fs::write(&place, png)?;
            }
            let file = free_place(&folder, &shortcut.name)?;
            write(&file, &shortcut)?;
            let name = file.file_name().unwrap_or_default();
            Ok(name.to_string_lossy().into_owned())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{create, open};

    fn words(all: &[&str]) -> Vec<String> {
        all.iter().map(|one| (*one).to_owned()).collect()
    }

    #[test]
    fn only_our_own_form_is_read() {
        let world = || {
            Some(PlayTarget::World {
                folder: "Mi mundo".into(),
            })
        };
        for target in [None, world()] {
            let read = read_shortcut(&arguments("a", target.clone()));
            assert_eq!(read, Some(("a".into(), target)));
        }
        for bad in [
            &["basalt://x", "--play", "a"][..],
            &["--play"],
            &["--play", "a", "--world"],
            &["--play", "a", "--other", "b"],
            &["a"],
        ] {
            assert_eq!(read_shortcut(&words(bad)), None, "{bad:?}");
        }
    }

    #[test]
    fn arguments_and_names_are_quoted() {
        let all = words(&["/a b/app", "--world", "50% $x `y` 'z'"]);
        assert_eq!(
            desktop_command(&all),
            r#""/a b/app" "--world" "50%% \\$x \\`y\\` 'z'""#
        );
        assert_eq!(
            shell_words(&all),
            r"'/a b/app' '--world' '50% $x `y` '\''z'\'''"
        );
        assert_eq!(command_line(&all[..2]).unwrap(), r#""/a b/app" "--world""#);
        assert!(command_line(&words(&["a\" --b"])).is_err());
        for (name, file) in [
            ("A/B: ñ?", "A B  ñ"),
            ("..", "Minecraft"),
            ("con", "Minecraft"),
        ] {
            assert_eq!(file_name(name), file);
        }
    }

    #[tokio::test]
    async fn shortcuts_open_the_instance() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "A").id;
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 128, 128);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&vec![0; 128 * 128]).unwrap();
        writer.finish().unwrap();
        assert_eq!(ico(&png).unwrap()[6..8], [128, 128]);
        let icon = icns(&png).unwrap();
        assert_eq!(icon[4..8], u32::try_from(icon.len()).unwrap().to_be_bytes());
        assert_eq!((&icon[8..12], &icon[16..]), (&b"ic07"[..], &png[..]));

        let desktop = dir.path().join("escritorio ñ");
        fs::create_dir_all(&desktop).unwrap();
        let program = std::env::current_exe().unwrap();
        let server = Some(PlayTarget::Server {
            address: "play.example:25566".into(),
        });
        let make = |target| launcher.create_shortcut(&id, target, "Mío", &program, &desktop);
        assert_eq!(make(None).await.unwrap(), format!("Mío.{ENDING}"));
        let second = make(server).await.unwrap();
        assert_eq!(second, format!("Mío (2).{ENDING}"));
        let gone = Some(PlayTarget::World {
            folder: "gone".into(),
        });
        assert!(make(gone).await.is_err());
        #[cfg(not(target_os = "macos"))]
        {
            let bytes = fs::read(desktop.join(second)).unwrap();
            let step = if cfg!(windows) { 2 } else { 1 };
            let found = (0..step).any(|start| {
                let text: Vec<u8> = bytes.iter().skip(start).step_by(step).copied().collect();
                String::from_utf8_lossy(&text)
                    .contains(r#""--play" "a" "--server" "play.example:25566""#)
            });
            assert!(found);
        }
    }
}
